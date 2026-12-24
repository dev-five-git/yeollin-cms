//! What a popup is.
//!
//! Its title and what it shows are content, so that the languages of the site, the
//! search, and the trash treat them like pages. A table of this plugin has the rest.

use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction, EntityTrait,
    IntoActiveModel, Order, QueryOrder,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        is_link, is_media_reference, ContentEdit, ContentSnapshot, Images, OwnContentState,
        RichText,
    },
    ContentFields, ContentRecord, ContentRepository, OwnContent, Period, PluginError,
    PluginResult, Showing,
};

use crate::{models::popups, visibility::state, PLUGIN_NAME};

const MAX_ALT_LETTERS: usize = 240;
const MAX_LINK_LETTERS: usize = 2000;

/// What a popup is made of. Every language chooses for itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum PopupKind {
    /// `body`.
    #[default]
    Text,
    /// `image`, with its description and a link.
    Image,
}

/// What a popup shows in one language.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase", default)]
pub struct PopupFields {
    pub kind: PopupKind,
    pub body: RichText,
    /// Such as `media:0123…`.
    pub image: Option<String>,
    /// Describes the image to people who cannot see it.
    pub alt: String,
    /// Where the image leads, such as `/news` or `https://example.com`. Empty for nowhere.
    pub link: String,
    pub new_window: bool,
}

impl PopupFields {
    /// Without what the other kind had, so that nothing stays that nobody sees anymore,
    /// such as a file that the media library would keep for it.
    pub(crate) fn tidy(self) -> Self {
        match self.kind {
            PopupKind::Text => Self {
                body: self.body,
                ..Self::default()
            },
            PopupKind::Image => Self {
                body: RichText::default(),
                ..self
            },
        }
    }

    /// What a translation begins with. Most languages share the image and the link, but
    /// everything in words has to be written.
    pub(crate) fn into_translation(self) -> Self {
        Self {
            body: RichText::default(),
            alt: String::new(),
            ..self
        }
    }
}

impl ContentFields for PopupFields {
    fn validate(&self) -> Result<(), String> {
        if self.alt.chars().count() > MAX_ALT_LETTERS {
            return Err(format!("alt must be at most {MAX_ALT_LETTERS} characters"));
        }
        if self.link.chars().count() > MAX_LINK_LETTERS {
            return Err(format!("link must be at most {MAX_LINK_LETTERS} characters"));
        }
        if !self.link.is_empty() && !is_link(&self.link) {
            return Err("link must start with / or https://".to_string());
        }
        if self.image.as_deref().is_some_and(|image| !is_media_reference(image)) {
            return Err("image must be a canonical media reference".to_string());
        }
        Ok(())
    }

    fn missing_text(&self) -> Vec<&'static str> {
        let missing = match self.kind {
            PopupKind::Text => self.body.is_empty().then_some("body"),
            PopupKind::Image => self.image.is_none().then_some("image"),
        };
        missing.into_iter().collect()
    }

    fn missing_media_text(&self) -> Vec<&'static str> {
        let missing = self.kind == PopupKind::Image
            && self.image.is_some()
            && self.alt.trim().is_empty();
        missing.then_some("alt").into_iter().collect()
    }

    /// Changing the kind also changes this. Languages may have an image of their own, so
    /// [`Self::media`] stays empty.
    fn text(&self) -> Result<Value, serde_json::Error> {
        Ok(match self.kind {
            PopupKind::Text => json!([self.body]),
            PopupKind::Image => json!([self.image, self.alt, self.link]),
        })
    }

    fn clear_media_text(&mut self) {
        self.alt.clear();
    }
}

pub(crate) fn content() -> OwnContent {
    OwnContent::new::<PopupFields>(PLUGIN_NAME, "Popups", "/popups", state).with_label_ko("팝업")
}

pub(crate) fn repository(db: DatabaseConnection, images: Images) -> ContentRepository<PopupFields> {
    ContentRepository::new(db, PLUGIN_NAME).with_images(images)
}

/// What a popup has besides its content.
pub(crate) struct Popup {
    pub own: popups::Model,
}

impl Popup {
    /// A popup with its content. Tells who deleted it if it is gone.
    pub async fn open(
        db: &DatabaseTransaction,
        repository: &ContentRepository<PopupFields>,
        id: &str,
    ) -> PluginResult<(Self, ContentRecord<PopupFields>)> {
        let record = repository.get_in(db, id).await?;
        let own = popups::Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or_else(|| PluginError::not_found("Popup not found"))?;
        Ok((Self { own }, record))
    }

    /// Put it on the site as of its first day, or now if that has come. Fails if
    /// something is missing that visitors need.
    pub async fn publish(
        &self,
        db: &DatabaseTransaction,
        repository: &ContentRepository<PopupFields>,
        clock: &Clock,
        actor: &str,
    ) -> PluginResult<ContentRecord<PopupFields>> {
        let time = clock.start_of(self.own.starts_on).max(clock.now);
        let (record, _) = repository.publish_from(db, actor, &self.own.entry_id, time).await?;
        Ok(record)
    }

    /// The content for events, with what webhooks tell of it. Save the popup afterwards.
    pub fn tell(&mut self, content: ContentSnapshot, seen: bool) -> ContentSnapshot {
        ContentSnapshot {
            own: Some(OwnContentState {
                seen_before: std::mem::replace(&mut self.own.seen, seen),
                seen,
                // Sites ask for all of them at once.
                address: Map::new(),
            }),
            ..content
        }
    }

    pub async fn save(&self, db: &impl ConnectionTrait) -> PluginResult<()> {
        self.own.clone().into_active_model().reset_all().update(db).await?;
        Ok(())
    }
}

pub(crate) fn period(own: &popups::Model) -> Period {
    Period {
        starts_on: own.starts_on,
        ends_on: own.ends_on,
    }
}

pub(crate) fn showing(own: &popups::Model, clock: &Clock) -> Showing {
    period(own).showing(own.stopped_at.is_some(), clock.today())
}

/// Last edit of the days.
pub(crate) fn options_edit(own: &popups::Model) -> ContentEdit {
    ContentEdit {
        revision: own.options_edit,
        edited_at: own.options_edited_at.map(|time| time.to_rfc3339()),
        edited_by: own.options_edited_by.clone(),
    }
}

/// In the order in which visitors see them.
pub(crate) async fn all_popups(db: &impl ConnectionTrait) -> PluginResult<Vec<popups::Model>> {
    Ok(popups::Entity::find()
        .order_by(popups::Column::Place, Order::Asc)
        .order_by(popups::Column::EntryId, Order::Asc)
        .all(db)
        .await?)
}

/// The place above or below all others.
pub(crate) async fn end(db: &impl ConnectionTrait, top: bool) -> PluginResult<i32> {
    let all = all_popups(db).await?;
    let (outermost, step) = if top { (all.first(), -1) } else { (all.last(), 1) };
    Ok(outermost.map_or(0, |popup| popup.place + step))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    const IMAGE: &str = "media:0123456789abcdef0123456789abcdef";

    fn text(body: &str) -> PopupFields {
        PopupFields {
            body: RichText::from_plain(body),
            ..PopupFields::default()
        }
    }

    fn image(image: Option<&str>, alt: &str) -> PopupFields {
        PopupFields {
            kind: PopupKind::Image,
            image: image.map(str::to_string),
            alt: alt.to_string(),
            ..PopupFields::default()
        }
    }

    #[rstest]
    #[case::text(text("휴관합니다"), &[], &[])]
    #[case::no_text(text(" "), &["body"], &[])]
    #[case::image(image(Some(IMAGE), "휴관 안내"), &[], &[])]
    #[case::no_image(image(None, ""), &["image"], &[])]
    #[case::undescribed(image(Some(IMAGE), " "), &[], &["alt"])]
    #[case::only_the_other_kind(
        PopupFields { kind: PopupKind::Image, ..text("휴관합니다") }, &["image"], &[]
    )]
    fn needs_what_its_kind_shows(
        #[case] fields: PopupFields,
        #[case] missing: &[&str],
        #[case] media_text: &[&str],
    ) {
        assert!(fields.validate().is_ok());
        assert_eq!(fields.missing_text(), missing);
        assert_eq!(fields.missing_media_text(), media_text);
    }

    #[rstest]
    #[case::text(PopupKind::Text, false)]
    #[case::image(PopupKind::Image, true)]
    fn keeps_only_what_its_kind_shows(#[case] kind: PopupKind, #[case] is_image: bool) {
        let both = PopupFields {
            kind,
            link: "/news".to_string(),
            new_window: true,
            body: RichText::from_plain("휴관합니다"),
            ..image(Some(IMAGE), "휴관 안내")
        };
        let source = both.text().unwrap();
        let tidy = both.tidy();
        assert_eq!(tidy.text().unwrap(), source, "translators see no difference");
        assert_eq!(tidy.body.is_empty(), is_image);
        assert_eq!(tidy.image.is_some(), is_image);
        assert_eq!((tidy.alt.is_empty(), tidy.link.is_empty()), (!is_image, !is_image));
        assert_eq!(tidy.new_window, is_image);
    }

    #[rstest]
    #[case::kind(text("휴관합니다"), image(Some(IMAGE), "휴관합니다"), true)]
    #[case::empty_kind(text(""), image(None, ""), true)]
    #[case::words(text("휴관합니다"), text("쉽니다"), true)]
    #[case::description(image(Some(IMAGE), "휴관"), image(Some(IMAGE), "휴무"), true)]
    #[case::window(
        image(Some(IMAGE), "휴관"),
        PopupFields { new_window: true, ..image(Some(IMAGE), "휴관") },
        false
    )]
    fn translators_look_again(
        #[case] before: PopupFields,
        #[case] after: PopupFields,
        #[case] expected: bool,
    ) {
        assert_eq!(before.text().unwrap() != after.text().unwrap(), expected);
    }

    #[rstest]
    #[case::other_file(PopupFields { image: Some("https://example.com/a.png".into()), ..image(None, "") })]
    #[case::script(PopupFields { link: "javascript:alert(1)".into(), ..image(Some(IMAGE), "") })]
    fn refuses_what_a_site_must_not_get(#[case] fields: PopupFields) {
        assert!(fields.validate().is_err());
    }

    #[rstest]
    #[case::text(text("휴관합니다"), PopupKind::Text, None)]
    #[case::image(image(Some(IMAGE), "휴관 안내"), PopupKind::Image, Some(IMAGE))]
    fn translations_begin_without_words(
        #[case] source: PopupFields,
        #[case] kind: PopupKind,
        #[case] image: Option<&str>,
    ) {
        let begun = source.into_translation();
        assert_eq!((begun.kind, begun.image.as_deref()), (kind, image));
        assert!(begun.body.is_empty() && begun.alt.is_empty());
    }

    #[test]
    fn an_image_that_nobody_serves_leaves_nothing() {
        let shown = image(Some(IMAGE), "휴관 안내").without_images().unwrap();
        assert_eq!(shown.kind, PopupKind::Image);
        assert_eq!(shown.missing_text(), ["image"]);
    }
}
