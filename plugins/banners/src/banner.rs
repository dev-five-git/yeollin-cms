//! What a banner is.
//!
//! Its images, their description, and the link are content, so that the languages of the
//! site and the trash treat them like pages. A table of this plugin has the rest.

use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction, EntityTrait,
    IntoActiveModel,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{
        is_link, is_media_reference, ContentEdit, ContentSnapshot, Images, OwnContentState,
    },
    ContentFields, ContentRecord, ContentRepository, OwnContent, Period, PluginError,
    PluginResult, Showing,
};

use crate::{
    models::{banners, positions},
    position::find_position,
    visibility::state,
    PLUGIN_NAME,
};

const MAX_ALT_LETTERS: usize = 240;
const MAX_LINK_LETTERS: usize = 2000;

/// What a banner shows in one language.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase", default)]
pub struct BannerFields {
    /// For wide screens, such as `media:0123…`. If there is only one image, sites show it
    /// on every screen, cut around its middle.
    pub image: Option<String>,
    /// For phones.
    pub mobile_image: Option<String>,
    /// Describes the images to people who cannot see them.
    pub alt: String,
    /// Where it leads, such as `/news` or `https://example.com`. Empty for nowhere.
    pub link: String,
    pub new_window: bool,
}

impl BannerFields {
    fn images(&self) -> impl Iterator<Item = &String> {
        [&self.image, &self.mobile_image].into_iter().flatten()
    }
}

impl ContentFields for BannerFields {
    /// Visitors never see the name.
    fn has_title() -> bool {
        false
    }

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
        if self.images().any(|image| !is_media_reference(image)) {
            return Err("images must be canonical media references".to_string());
        }
        Ok(())
    }

    fn missing_text(&self) -> Vec<&'static str> {
        let missing = self.images().next().is_none();
        missing.then_some("image").into_iter().collect()
    }

    fn missing_media_text(&self) -> Vec<&'static str> {
        let missing = self.images().next().is_some() && self.alt.trim().is_empty();
        missing.then_some("alt").into_iter().collect()
    }

    /// Languages may have images of their own, so [`Self::media`] stays empty.
    fn text(&self) -> Result<Value, serde_json::Error> {
        Ok(json!([self.image, self.mobile_image, self.alt, self.link]))
    }

    fn clear_media_text(&mut self) {
        self.alt.clear();
    }
}

pub(crate) fn content() -> OwnContent {
    OwnContent::new::<BannerFields>(PLUGIN_NAME, "Banners", "/banners", state).with_label_ko("배너")
}

pub(crate) fn repository(
    db: DatabaseConnection,
    images: Images,
) -> ContentRepository<BannerFields> {
    ContentRepository::new(db, PLUGIN_NAME).with_images(images)
}

/// What a banner has besides its content.
pub(crate) struct Banner {
    pub own: banners::Model,
    pub position: positions::Model,
}

impl Banner {
    /// A banner with its content. Tells who deleted it if it is gone.
    pub async fn open(
        db: &DatabaseTransaction,
        repository: &ContentRepository<BannerFields>,
        id: &str,
    ) -> PluginResult<(Self, ContentRecord<BannerFields>)> {
        let record = repository.get_in(db, id).await?;
        let own = banners::Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or_else(|| PluginError::not_found("Banner not found"))?;
        let position = find_position(db, &own.position_id).await?;
        Ok((Self { own, position }, record))
    }

    /// Put it on the site as of its first day, or now if that has come. Fails if
    /// something is missing that visitors need.
    pub async fn publish(
        &self,
        db: &DatabaseTransaction,
        repository: &ContentRepository<BannerFields>,
        clock: &Clock,
        actor: &str,
    ) -> PluginResult<ContentRecord<BannerFields>> {
        let time = clock.start_of(self.own.starts_on).max(clock.now);
        let (record, _) = repository.publish_from(db, actor, &self.own.entry_id, time).await?;
        Ok(record)
    }

    /// The content for events, with what webhooks tell of it. Save the banner afterwards.
    pub fn tell(&mut self, content: ContentSnapshot, seen: bool) -> ContentSnapshot {
        ContentSnapshot {
            own: Some(OwnContentState {
                seen_before: std::mem::replace(&mut self.own.seen, seen),
                seen,
                address: address(&self.position),
            }),
            ..content
        }
    }

    pub async fn save(&self, db: &impl ConnectionTrait) -> PluginResult<()> {
        self.own.clone().into_active_model().reset_all().update(db).await?;
        Ok(())
    }
}

/// What the public API finds a banner by.
pub(crate) fn address(position: &positions::Model) -> Map<String, Value> {
    Map::from_iter([("position".to_string(), position.slug.clone().into())])
}

pub(crate) fn period(own: &banners::Model) -> Period {
    Period {
        starts_on: own.starts_on,
        ends_on: own.ends_on,
    }
}

pub(crate) fn showing(own: &banners::Model, clock: &Clock) -> Showing {
    period(own).showing(own.stopped_at.is_some(), clock.today())
}

/// Last edit of the position or the days.
pub(crate) fn options_edit(own: &banners::Model) -> ContentEdit {
    ContentEdit {
        revision: own.options_edit,
        edited_at: own.options_edited_at.map(|time| time.to_rfc3339()),
        edited_by: own.options_edited_by.clone(),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    const IMAGE: &str = "media:0123456789abcdef0123456789abcdef";

    #[rstest]
    #[case::nowhere("", true)]
    #[case::page("/news/festival-2026", true)]
    #[case::other_site("https://example.com/?a=1", true)]
    #[case::script("javascript:alert(1)", false)]
    #[case::other_site_in_disguise("//example.com", false)]
    #[case::no_address("news", false)]
    fn leads_only_to_addresses(#[case] link: &str, #[case] expected: bool) {
        let fields = BannerFields {
            link: link.to_string(),
            ..BannerFields::default()
        };
        assert_eq!(fields.validate().is_ok(), expected);
    }

    #[rstest]
    #[case::nothing(None, None, "", &["image"], &[])]
    #[case::one_is_enough(None, Some(IMAGE), "축제", &[], &[])]
    #[case::undescribed(Some(IMAGE), None, " ", &[], &["alt"])]
    fn needs_an_image_and_its_description(
        #[case] image: Option<&str>,
        #[case] mobile_image: Option<&str>,
        #[case] alt: &str,
        #[case] text: &[&str],
        #[case] media_text: &[&str],
    ) {
        let fields = BannerFields {
            image: image.map(str::to_string),
            mobile_image: mobile_image.map(str::to_string),
            alt: alt.to_string(),
            ..BannerFields::default()
        };
        assert!(fields.validate().is_ok());
        assert_eq!(fields.missing_text(), text);
        assert_eq!(fields.missing_media_text(), media_text);
    }

    #[test]
    fn only_knows_images_of_the_library() {
        let fields = BannerFields {
            image: Some("https://example.com/a.png".to_string()),
            ..BannerFields::default()
        };
        assert!(fields.validate().is_err());
    }
}
