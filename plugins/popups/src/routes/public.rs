//! What the site of a customer reads, mounted at `/api/popups/public`. Nobody signs in for
//! it, so it only has what visitors may see now.

use axum::{extract::Query, Extension, Json};
use sea_orm::{DatabaseConnection, EntityTrait, Order, QueryFilter, QueryOrder};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{ContentLanguages, Images, MissingTranslation, PublishedContent, RichText},
    ContentFields, PluginError, SettingsStore, Showing,
};

use super::read_all;
use crate::{
    models::popups,
    popup::{repository, PopupKind},
    visibility::only,
    PopupsSettings, PLUGIN_NAME,
};

#[derive(Debug, Deserialize, Schema)]
pub struct PublicPopupsQuery {
    /// Language code. The default language when left out.
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, Schema)]
pub struct PublicPopupsResponse {
    /// How to show them.
    pub display: PopupsSettings,
    /// In the order that administrators chose.
    pub popups: Vec<PublicPopup>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicPopup {
    pub id: String,
    pub title: String,
    /// Whether to show `body` or `image`. Languages can differ.
    pub kind: PopupKind,
    /// Empty if it shows an image.
    pub body: RichText,
    /// Nothing if it shows a text.
    pub image: Option<String>,
    /// Describes the image. Empty if the site allows images without it.
    pub alt: String,
    /// Where the image leads. Empty for nowhere.
    pub link: String,
    pub new_window: bool,
    /// Language of the popup.
    pub locale: String,
    /// False when the default language stands in for the one asked for.
    pub translated: bool,
}

/// List the popups that the site shows today, and how to show them.
///
/// Popups without a translation are left out if the site leaves them empty.
#[vespera::route(get, tags = ["popups"])]
pub async fn public_popups(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Query(query): Query<PublicPopupsQuery>,
) -> Result<Json<PublicPopupsResponse>, PluginError> {
    let display = SettingsStore::read_persisted(&db, PLUGIN_NAME).await?;
    let clock = Clock::read(&db).await?;
    let shown = popups::Entity::find()
        .filter(only(Showing::Shown, clock.today()))
        .order_by(popups::Column::Place, Order::Asc)
        .order_by(popups::Column::EntryId, Order::Asc)
        .all(&db)
        .await?;
    let languages = ContentLanguages::load(&db).await?;
    let repository = repository(db, images);
    let mut records = read_all(&repository, &shown).await?;
    let records = shown.iter().filter_map(|own| records.remove(&own.entry_id)).collect();
    let shown = repository.shown_in(records, query.locale.as_deref()).await?;
    let needs_translation = languages.missing_translation == MissingTranslation::Empty;
    Ok(Json(PublicPopupsResponse {
        display,
        popups: shown
            .into_iter()
            .filter(|popup| popup.translated || !needs_translation)
            // An application without a media library has nothing to show for a popup that
            // was an image before. Visitors would see an empty window.
            .filter(|popup| popup.record.fields.missing_text().is_empty())
            .map(|PublishedContent { record, locale, translated }| PublicPopup {
                id: record.id,
                title: record.title,
                kind: record.fields.kind,
                body: record.fields.body,
                image: record.fields.image,
                alt: record.fields.alt,
                link: record.fields.link,
                new_window: record.fields.new_window,
                locale,
                translated,
            })
            .collect(),
    }))
}

#[cfg(test)]
mod tests {
    use sea_orm::{ActiveModelTrait, Database, Set};
    use yeollin_plugin::{
        yeollin_core::{migrate_core, random_id},
        EventBus, NewContent,
    };

    use super::*;
    use crate::{initialize, PopupFields};

    #[tokio::test]
    async fn popups_with_an_image_need_a_library_that_serves_it() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        migrate_core(&db).await.unwrap();
        initialize(db.clone()).await.unwrap();
        let events = EventBus::new(db.clone(), std::iter::empty()).unwrap();
        let image = PopupFields {
            kind: PopupKind::Image,
            image: Some("media:0123456789abcdef0123456789abcdef".to_string()),
            alt: "주차 안내".to_string(),
            ..PopupFields::default()
        };
        let text = PopupFields {
            body: RichText::from_plain("휴관합니다"),
            ..PopupFields::default()
        };
        for (place, (title, fields)) in (0..).zip([("그림", image), ("글", text)]) {
            let input = NewContent {
                title: title.to_string(),
                slug: random_id(),
                fields,
            };
            let popups = repository(db.clone(), Images::Served);
            let record = popups.create(&events, "admin", input).await.unwrap();
            let own = popups::ActiveModel {
                entry_id: Set(record.id),
                place: Set(place),
                starts_on: Set("2026-01-01".parse().unwrap()),
                ..Default::default()
            };
            own.insert(&db).await.unwrap();
        }
        let on_site = async |images: Images| {
            let query = PublicPopupsQuery { locale: None };
            let answer = public_popups(Extension(db.clone()), Extension(images), Query(query));
            let popups = answer.await.unwrap().0.popups.into_iter();
            popups.map(|popup| popup.title).collect::<Vec<_>>()
        };
        assert_eq!(on_site(Images::Served).await, ["그림", "글"]);
        assert_eq!(on_site(Images::Missing).await, ["글"]);
        assert_eq!(on_site(Images::Served).await, ["그림", "글"], "it was still there");
    }
}
