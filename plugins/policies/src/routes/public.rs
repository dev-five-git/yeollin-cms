//! Policies for the sites that show them, without an account.

use axum::{extract::Query, Extension, Json};
use sea_orm::{DatabaseConnection, DatabaseTransaction, TransactionTrait};
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::{
    names::{read, shown_in},
    yeollin_core::{normalize_slug, ContentLanguages, Images, MissingTranslation, RichText},
    EventBus, PluginError, PluginResult,
};

use crate::{
    kind::{all_kinds, kind_named, Versions},
    models::{kinds, versions},
    policy::{finished_in, kept_in, status_of, PolicyStatus, Texts},
    start::catch_up,
};

#[derive(Debug, Deserialize, Schema)]
pub struct PublicPoliciesQuery {
    /// Language code. The default language when left out.
    pub locale: Option<String>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct PublicPolicyQuery {
    pub slug: String,
    /// Number of another version than the one in force.
    pub version: Option<i32>,
    /// Language code. The default language when left out.
    pub locale: Option<String>,
}

/// When a version is in force.
#[derive(Clone, Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPolicyVersion {
    pub version: i32,
    /// First day in force, in the time zone of the site.
    pub effective_on: Option<String>,
    /// Last day in force. Nothing until another version takes its place.
    pub ended_on: Option<String>,
}

impl From<&versions::Model> for PublicPolicyVersion {
    fn from(own: &versions::Model) -> Self {
        Self {
            version: own.number,
            effective_on: own.effective_on.map(|day| day.to_string()),
            ended_on: own.ended_on.map(|day| day.to_string()),
        }
    }
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPolicySummary {
    pub slug: String,
    pub name: String,
    /// The version in force.
    pub current: Option<PublicPolicyVersion>,
    /// The version that takes its place, once people have set the day.
    pub next: Option<PublicPolicyVersion>,
}

#[derive(Debug, Serialize, Schema)]
pub struct PublicPoliciesResponse {
    /// Those with a version in force or a day for the first one.
    pub policies: Vec<PublicPolicySummary>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPolicyResponse {
    pub slug: String,
    pub name: String,
    pub version: i32,
    pub status: PolicyStatus,
    /// First day in force, in the time zone of the site.
    pub effective_on: Option<String>,
    /// Last day in force. Nothing until another version takes its place.
    pub ended_on: Option<String>,
    pub body: RichText,
    /// Language of the text.
    pub locale: String,
    /// Whether the text is in the language asked for.
    pub translated: bool,
    /// The version that takes the place of the one in force, once people have set the day.
    pub next: Option<PublicPolicyVersion>,
    /// Those that have taken effect, the latest first.
    pub versions: Vec<PublicPolicyVersion>,
}

/// The next version, unless someone is still writing it.
fn planned(versions: &Versions) -> Option<&versions::Model> {
    versions.next.as_ref().filter(|own| status_of(own) == PolicyStatus::Planned)
}

fn name_in(
    kind: &kinds::Model,
    languages: &ContentLanguages,
    locale: Option<&str>,
) -> PluginResult<String> {
    // Nobody outside learns of a language that is not public yet.
    let public =
        locale.filter(|code| languages.other(code).is_some_and(|language| language.public));
    Ok(shown_in(&read(&kind.names)?, languages, public).to_string())
}

/// List the policies of the site.
#[vespera::route(get, tags = ["policies"])]
pub async fn public_policies(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Query(query): Query<PublicPoliciesQuery>,
) -> Result<Json<PublicPoliciesResponse>, PluginError> {
    catch_up(&db, &events, images).await?;
    let languages = ContentLanguages::load(&db).await?;
    let mut policies = vec![];
    for kind in all_kinds(&db).await? {
        let versions = Versions::load(&db, &kind.id).await?;
        let [current, next] = [versions.in_force.as_ref(), planned(&versions)]
            .map(|own| own.map(PublicPolicyVersion::from));
        if current.is_some() || next.is_some() {
            policies.push(PublicPolicySummary {
                name: name_in(&kind, &languages, query.locale.as_deref())?,
                slug: kind.slug,
                current,
                next,
            });
        }
    }
    Ok(Json(PublicPoliciesResponse { policies }))
}

/// Read a policy: the version in force, one before it, or the one that comes next.
#[vespera::route(get, path = "/policy", tags = ["policies"])]
pub async fn public_policy(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Query(query): Query<PublicPolicyQuery>,
) -> Result<Json<PublicPolicyResponse>, PluginError> {
    catch_up(&db, &events, images).await?;
    let texts = Texts::new(db.clone(), images);
    let transaction = db.begin().await?;
    let languages = ContentLanguages::load(&transaction).await?;
    let missing = || PluginError::not_found("Policy not found");
    let slug = normalize_slug(&query.slug)?;
    let kind = kind_named(&transaction, &slug).await?.ok_or_else(missing)?;
    let versions = Versions::load(&transaction, &kind.id).await?;
    let own = match query.version {
        None => versions.in_force.as_ref(),
        Some(number) => {
            versions.started().chain(planned(&versions)).find(|own| own.number == number)
        }
    };
    let own = own.ok_or_else(missing)?;
    let text = text_in(&transaction, &texts, &languages, own, query.locale.as_deref()).await?;
    let days = PublicPolicyVersion::from(own);
    Ok(Json(PublicPolicyResponse {
        name: name_in(&kind, &languages, query.locale.as_deref())?,
        slug: kind.slug,
        version: own.number,
        status: status_of(own),
        effective_on: days.effective_on,
        ended_on: days.ended_on,
        body: text.body,
        locale: text.locale,
        translated: text.translated,
        next: planned(&versions).map(PublicPolicyVersion::from),
        versions: versions.started().map(PublicPolicyVersion::from).collect(),
    }))
}

#[derive(Default)]
struct Text {
    body: RichText,
    locale: String,
    translated: bool,
}

/// The text of a version in the language that a visitor asks for.
///
/// Unlike other content, a translation that is older than the default language does not
/// count: it could say what was in an earlier version.
async fn text_in(
    db: &DatabaseTransaction,
    texts: &Texts,
    languages: &ContentLanguages,
    own: &versions::Model,
    locale: Option<&str>,
) -> PluginResult<Text> {
    let texts = texts.of(own);
    // Versions from before the site got another default language had the one of then.
    let found = match status_of(own) {
        PolicyStatus::Past => kept_in(own)?,
        _ => finished_in(&texts.get_in(db, &own.entry_id).await?.languages),
    };
    let default = languages.default.as_str();
    let asked = locale.unwrap_or(default);
    let is_open =
        asked == default || languages.other(asked).is_some_and(|language| language.public);
    let translated = is_open && found.iter().any(|code| code == asked);
    if !translated && asked != default && languages.missing_translation == MissingTranslation::Empty
    {
        return Ok(Text {
            locale: asked.to_string(),
            ..Text::default()
        });
    }
    let instead = found.iter().find(|code| *code == default).or(found.first());
    let code = if translated { Some(asked) } else { instead.map(String::as_str) };
    if let Some(code) = code {
        if let Some(fields) = texts.finished_text(db, &own.entry_id, code).await? {
            return Ok(Text {
                body: fields.body,
                locale: code.to_string(),
                translated,
            });
        }
    }
    Ok(Text {
        locale: default.to_string(),
        ..Text::default()
    })
}
