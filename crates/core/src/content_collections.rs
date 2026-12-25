//! What code outside of a collection can know about its entries.
//!
//! The database keeps the fields of an entry as JSON, and only the type that a plugin
//! declares knows which of them have to be filled in or which every language shares.

use std::{future::Future, pin::Pin, sync::Arc};

use sea_orm::DatabaseTransaction;
use serde_json::Value;

use crate::{
    content::{assert_valid_collection_name, is_blank, source_state},
    rich_text::is_media_reference,
    ContentError, ContentFields, Images, LanguageState, OwnContentInfo, OwnContentState, RichText,
};

/// Finds out what visitors see of an entry of [`OwnContent`], by its ID.
pub type StateOf =
    for<'a> fn(
        &'a DatabaseTransaction,
        &'a str,
    ) -> Pin<
        Box<dyn Future<Output = Result<Option<OwnContentState>, ContentError>> + Send + 'a>,
    >;

/// The parts of [`ContentFields`] that work on stored entries.
#[derive(Clone, Copy, Debug)]
pub struct ContentShape {
    pub name: &'static str,
    pub label: &'static str,
    pub label_ko: Option<&'static str>,
    /// Whether only administrators may know what it says.
    pub admin_only: bool,
    /// Whether the search finds it.
    pub searched: bool,
    /// Whether it is [`OwnContent`], and who knows its state.
    pub(crate) own: Option<StateOf>,
    /// See [`ContentFields::has_title`].
    pub(crate) has_title: bool,
    state: fn(&str, &Value) -> Result<LanguageState, ContentError>,
    is_blank: fn(&str, &Value) -> Result<bool, ContentError>,
    shared: fn(&Value, Option<&Value>) -> Result<Value, ContentError>,
    without_images: fn(&Value) -> Result<Value, ContentError>,
    text: fn(&Value) -> Result<Value, ContentError>,
}

impl ContentShape {
    pub(crate) fn new<T: ContentFields + Default>(name: &'static str, label: &'static str) -> Self {
        fn read<T: ContentFields>(fields: &Value) -> Result<T, ContentError> {
            Ok(serde_json::from_value(fields.clone())?)
        }
        Self {
            name,
            label,
            label_ko: None,
            admin_only: false,
            searched: true,
            own: None,
            has_title: T::has_title(),
            state: |title, fields| source_state(title, &read::<T>(fields)?),
            is_blank: |title, fields| Ok(is_blank(title, &read::<T>(fields)?)?),
            shared: |source, fields| {
                let mut fields = fields.map(read::<T>).transpose()?.unwrap_or_default();
                fields.share_media(&read(source)?);
                Ok(serde_json::to_value(fields)?)
            },
            without_images: |fields| Ok(serde_json::to_value(read::<T>(fields)?.without_images()?)?),
            text: |fields| Ok(read::<T>(fields)?.text()?),
        }
    }

    /// How far a text is that no other language is the source of.
    pub(crate) fn state(&self, title: &str, fields: &Value) -> Result<LanguageState, ContentError> {
        (self.state)(title, fields)
    }

    pub(crate) fn is_blank(&self, title: &str, fields: &Value) -> Result<bool, ContentError> {
        (self.is_blank)(title, fields)
    }

    /// `fields`, or empty ones, with what every language shares from `source`.
    pub(crate) fn shared(
        &self,
        source: &Value,
        fields: Option<&Value>,
    ) -> Result<Value, ContentError> {
        (self.shared)(source, fields)
    }

    /// What translators work from, as plain words.
    pub(crate) fn words(&self, fields: &Value) -> Result<String, ContentError> {
        let mut words = vec![];
        collect_words(&(self.text)(fields)?, &mut words);
        Ok(words.join(" "))
    }
}

/// Content of a plugin that brings its own screens and API for it.
///
/// The languages of the site, their progress, and the search know it like a collection.
/// Nothing is generated for it, so the plugin also tells others what happens to an entry.
#[derive(Clone, Copy, Debug)]
pub struct OwnContent {
    shape: ContentShape,
    page_path: &'static str,
}

impl OwnContent {
    /// `page_path` is the screen with the list. It opens an entry with `?edit=<id>`, in
    /// another language with `&lang=<code>`. `state` is asked when the languages of the
    /// site change what an entry says, so that webhooks can tell.
    pub fn new<T: ContentFields + Default>(
        name: &'static str,
        label: &'static str,
        page_path: &'static str,
        state: StateOf,
    ) -> Self {
        assert_valid_collection_name(name);
        assert!(page_path.starts_with('/'), "`{page_path}` is not the path of a page");
        Self {
            shape: ContentShape {
                own: Some(state),
                ..ContentShape::new::<T>(name, label)
            },
            page_path,
        }
    }

    #[must_use]
    pub fn with_label_ko(mut self, label: &'static str) -> Self {
        self.shape.label_ko = Some(label);
        self
    }

    /// Only administrators find it in the search, as nobody else can open it.
    #[must_use]
    pub fn admin_only(mut self) -> Self {
        self.shape.admin_only = true;
        self
    }

    /// The search leaves it out, as it is nothing that the site shows.
    #[must_use]
    pub fn not_searched(mut self) -> Self {
        self.shape.searched = false;
        self
    }

    pub fn shape(&self) -> ContentShape {
        self.shape
    }

    pub fn export_info(&self) -> OwnContentInfo {
        OwnContentInfo {
            name: self.shape.name.to_string(),
            label: self.shape.label.to_string(),
            label_ko: self.shape.label_ko.map(String::from),
            admin_only: self.shape.admin_only,
            searched: self.shape.searched,
            page_path: self.page_path.to_string(),
        }
    }
}

fn collect_words(value: &Value, words: &mut Vec<String>) {
    match value {
        Value::Null | Value::Bool(_) => {}
        Value::Number(number) => words.push(number.to_string()),
        // Nobody looks for a file by its reference.
        Value::String(text) if is_media_reference(text) => {}
        Value::String(text) => words.extend(text.split_whitespace().map(str::to_string)),
        Value::Array(values) => values.iter().for_each(|value| collect_words(value, words)),
        Value::Object(values) => match (values.len(), values.get("html")) {
            // Formatted text. Its tags are not words that people look for.
            (1, Some(Value::String(html))) => words.push(RichText::from_html(html).plain_text()),
            _ => values.values().for_each(|value| collect_words(value, words)),
        },
    }
}

/// Every collection of the application.
#[derive(Clone, Debug, Default)]
pub struct ContentCollections {
    shapes: Arc<Vec<ContentShape>>,
    images: Images,
}

impl ContentCollections {
    pub fn new(shapes: impl IntoIterator<Item = ContentShape>, images: Images) -> Self {
        Self {
            shapes: Arc::new(shapes.into_iter().collect()),
            images,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &ContentShape> {
        self.shapes.iter()
    }

    /// Nothing for entries whose plugin is not part of the application.
    pub fn get(&self, name: &str) -> Option<&ContentShape> {
        self.iter().find(|shape| shape.name == name)
    }

    /// The fields as visitors get them.
    pub(crate) fn shown(&self, shape: &ContentShape, fields: &Value) -> Result<Value, ContentError> {
        match self.images {
            Images::Served => Ok(fields.clone()),
            Images::Missing => (shape.without_images)(fields),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::collect_words;

    #[test]
    fn words_have_neither_tags_nor_names_of_fields_nor_files() {
        let mut words = vec![];
        let fields = json!([
            "요약\n  두 줄",
            { "html": "<p>한<strong>글</strong></p><p>다음</p>" },
            { "nested": [42, true, null, ""] },
            { "image": "media:0123456789abcdef0123456789abcdef" },
        ]);
        collect_words(&fields, &mut words);
        assert_eq!(words.join(" "), "요약 두 줄 한글 다음 42");
    }
}
