//! Kinds of policies and versions on their way into the trash and back.

use std::{future::Future, pin::Pin};

use sea_orm::{ActiveModelTrait, DatabaseTransaction, EntityTrait, IntoActiveModel};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use yeollin_plugin::{
    names::{self, unreadable},
    yeollin_core::{
        content_trash_kind, find_in_trash, normalize_slug, numbered_slug, own_part_in_trash, rename_entry,
        restore_content, take_parts, ContentCollections, ContentLanguages, Images,
    },
    Blocked, Discarded, EventTransaction, PluginResult, Restored, Restoring, TrashKind, WidgetText,
};

use crate::{
    audit::KindRestored,
    kind::{called, kind_named, last_place, Versions},
    models::{kinds, versions as version_rows},
    policy::{content, title},
};

const KIND: &str = "policies";

pub(crate) fn kinds() -> TrashKind {
    TrashKind::new(KIND, WidgetText::new("Kinds of policies", "약관·방침 종류"), restore_kind)
        .with_slug_note(WidgetText::new(
            "Another policy uses the slug {slug}. Choose a new one to restore this one.",
            "'{slug}' 주소 이름을 다른 약관이 쓰고 있습니다. 새 주소 이름으로 복원하세요.",
        ))
}

/// The name of the kind is the one that content of this collection has, so that the
/// languages of the site also count the versions in the trash.
pub(crate) fn versions() -> TrashKind {
    let kind = content_trash_kind(content().shape().name);
    TrashKind::new(kind, WidgetText::new("Policies", "약관·방침"), restore_version)
        .with_restored_note(WidgetText::new(
            "Restored {name} as a draft. Set the day when it takes effect.",
            "{name} 버전을 작성 중으로 복원했습니다. 시행일을 다시 정하세요.",
        ))
        .with_several_note(WidgetText::new(
            "Versions of policies came back as drafts. Set the days when they take effect.",
            "약관 버전은 작성 중으로 돌아왔습니다. 시행일을 다시 정하세요.",
        ))
}

/// A kind in the trash, where its names do not follow the default language of the site.
#[derive(Serialize, Deserialize)]
struct Kept {
    kind: kinds::Model,
    /// The default language when someone deleted it.
    default_locale: String,
}

pub(crate) fn discarded_kind(
    kind: &kinds::Model,
    name: &str,
    languages: &ContentLanguages,
) -> PluginResult<Discarded> {
    let kept = Kept {
        kind: kind.clone(),
        default_locale: languages.default.clone(),
    };
    Ok(Discarded {
        id: kind.id.clone(),
        kind: KIND.to_string(),
        name: name.to_string(),
        storage: None,
        size_bytes: 0,
        data: serde_json::to_value(kept).map_err(unreadable)?,
        parent: None,
    })
}

/// What the trash keeps of a version besides its text.
pub(crate) fn own_part(own: &version_rows::Model) -> PluginResult<Value> {
    serde_json::to_value(own).map_err(unreadable)
}

fn collections() -> ContentCollections {
    ContentCollections::new([content().shape()], Images::Served)
}

/// Write a version back without its day, so that it does not take effect by itself.
async fn write_back(
    transaction: &mut EventTransaction,
    actor: &str,
    item: &Discarded,
    kind: &str,
    number: i32,
) -> PluginResult<()> {
    let mut own: version_rows::Model =
        serde_json::from_value(own_part_in_trash(item)).map_err(unreadable)?;
    own.number = number;
    own.effective_on = None;
    restore_content(transaction, &collections(), actor, item, None).await?;
    let db = transaction.connection();
    rename_entry(db, &own.entry_id, &title(kind, number)).await?;
    own.into_active_model().reset_all().insert(db).await?;
    Ok(())
}

/// It comes back behind the other kinds, with the version that was deleted with it.
fn restore_kind<'a>(
    transaction: &'a mut EventTransaction,
    Restoring { item, actor, slug }: Restoring,
) -> Pin<Box<dyn Future<Output = PluginResult<Restored>> + Send + 'a>> {
    Box::pin(async move {
        let db = transaction.connection();
        let Kept { mut kind, default_locale } =
            serde_json::from_value(item.data).map_err(unreadable)?;
        if let Some(slug) = slug {
            kind.slug = normalize_slug(&slug)?;
        }
        if kind_named(db, &kind.slug).await?.is_some() {
            return Ok(Restored::SlugTaken {
                suggestion: suggest_slug(db, &kind.slug).await?,
                slug: kind.slug,
            });
        }
        let languages = ContentLanguages::load(db).await?;
        let mut names = names::read(&kind.names)?;
        if names::take_over(&mut names, &default_locale, &languages.default) {
            kind.names = serde_json::to_value(names).map_err(unreadable)?;
        }
        kind.place = last_place(db).await?;
        kind.clone().into_active_model().reset_all().insert(db).await?;
        let name = called(&kind, &languages)?;
        for part in take_parts(db, &kind.id).await? {
            write_back(transaction, &actor, &part, &name, 1).await?;
        }
        transaction.emit(&KindRestored { actor, id: kind.id, name }).await?;
        Ok(Restored::Done)
    })
}

/// The slug with the first number that is free, such as `terms-2`.
async fn suggest_slug(db: &DatabaseTransaction, slug: &str) -> PluginResult<String> {
    let mut number = 2;
    loop {
        let suggestion = numbered_slug(slug, number);
        if kind_named(db, &suggestion).await?.is_none() {
            return Ok(suggestion);
        }
        number += 1;
    }
}

/// It comes back as a draft, unless there is another version that is not in force yet.
fn restore_version<'a>(
    transaction: &'a mut EventTransaction,
    Restoring { item, actor, .. }: Restoring,
) -> Pin<Box<dyn Future<Output = PluginResult<Restored>> + Send + 'a>> {
    Box::pin(async move {
        let own: version_rows::Model =
            serde_json::from_value(own_part_in_trash(&item)).map_err(unreadable)?;
        let db = transaction.connection();
        let Some(kind) = kinds::Entity::find_by_id(&own.kind_id).one(db).await? else {
            return Ok(Restored::Blocked(without_kind(db, &own.kind_id).await?));
        };
        let name = called(&kind, &ContentLanguages::load(db).await?)?;
        let versions = Versions::load(db, &kind.id).await?;
        if let Some(next) = versions.next {
            return Ok(Restored::Blocked(in_the_way(&name, &next)));
        }
        write_back(transaction, &actor, &item, &name, versions.next_number()).await?;
        Ok(Restored::Done)
    })
}

fn in_the_way(name: &str, next: &version_rows::Model) -> Blocked {
    let number = next.number;
    // How the last digit ends when it is read: v3을, v4를.
    let particle = if matches!(number % 10, 2 | 4 | 5 | 9) { "를" } else { "을" };
    Blocked {
        title: WidgetText::new("This version cannot be restored", "이 버전은 복원할 수 없습니다"),
        note: WidgetText::new(
            format!(
                "{name} already has a version that is not in force yet (v{number}). Delete v{number}, or wait until it is in force."
            ),
            format!(
                "'{name}'에 시행 전인 버전(v{number})이 이미 있습니다. v{number}{particle} 지우거나 시행된 뒤에 복원하세요."
            ),
        ),
        first: None,
        open: Some((
            format!("/policies?edit={}", next.entry_id),
            WidgetText::new(format!("Open v{number}"), format!("v{number} 열기")),
        )),
    }
}

/// Why a version cannot come back, whose kind is gone.
async fn without_kind(db: &DatabaseTransaction, kind: &str) -> PluginResult<Blocked> {
    let Some(kind) = find_in_trash(db, kind).await? else {
        return Ok(Blocked {
            title: WidgetText::new(
                "This version cannot be restored",
                "이 버전은 복원할 수 없습니다",
            ),
            note: WidgetText::new(
                "The policy of this version has been deleted for good.",
                "이 버전이 있던 종류가 영구 삭제되었습니다.",
            ),
            first: None,
            open: None,
        });
    };
    Ok(Blocked {
        title: WidgetText::new("Restore the policy first", "종류를 먼저 복원하세요"),
        note: WidgetText::new(
            format!(
                "{} is in the trash as well. The version that was deleted with it comes back too.",
                kind.name
            ),
            format!(
                "이 버전이 있던 '{}' 종류도 휴지통에 있습니다. 종류를 복원하면 함께 지워진 버전도 돌아옵니다.",
                kind.name
            ),
        ),
        first: Some((kind.id, WidgetText::new("Restore the policy", "종류 복원"))),
        open: None,
    })
}
