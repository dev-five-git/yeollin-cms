//! Typed plugin settings registration and persistence.

use std::{any::TypeId, collections::HashMap, sync::Arc};

use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseConnection, EntityTrait, Set,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

use crate::{events::begin_write, models::settings, Event, PluginSettingsInfo};

type NormalizeFn = fn(Value) -> Result<Value, SettingsError>;

/// A plugin's compile-time settings contract.
#[derive(Clone, Debug)]
pub struct SettingsRegistration {
    pub plugin_name: &'static str,
    pub schema: Value,
    pub default_value: Value,
    pub api_path: &'static str,
    pub page_path: &'static str,
    pub custom_page: bool,
    type_id: TypeId,
    normalize: NormalizeFn,
}

impl SettingsRegistration {
    /// Register a serializable, deserializable, schema-bearing settings type.
    pub fn new<T>(
        plugin_name: &'static str,
        schema: Value,
        api_path: &'static str,
        page_path: &'static str,
        custom_page: bool,
    ) -> Self
    where
        T: Serialize + DeserializeOwned + Default + vespera::Schema + Send + Sync + 'static,
    {
        let default_value = serde_json::to_value(T::default())
            .expect("plugin settings Default must serialize as JSON");

        Self {
            plugin_name,
            schema,
            default_value,
            api_path,
            page_path,
            custom_page,
            type_id: TypeId::of::<T>(),
            normalize: normalize::<T>,
        }
    }

    pub fn export_info(&self) -> PluginSettingsInfo {
        PluginSettingsInfo {
            schema: self.schema.clone(),
            default_value: self.default_value.clone(),
            api_path: self.api_path.to_string(),
            page_path: self.page_path.to_string(),
            custom_page: self.custom_page,
        }
    }
}

fn normalize<T>(value: Value) -> Result<Value, SettingsError>
where
    T: Serialize + DeserializeOwned,
{
    let typed: T =
        serde_json::from_value(value).map_err(|error| SettingsError::Invalid(error.to_string()))?;
    serde_json::to_value(typed).map_err(SettingsError::Serialize)
}

/// Errors returned by the settings extension point.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("plugin `{0}` has no registered settings type")]
    UnknownPlugin(String),
    #[error("requested settings type does not match plugin `{0}`")]
    TypeMismatch(String),
    #[error("settings are invalid: {0}")]
    Invalid(String),
    #[error("settings could not be serialized: {0}")]
    Serialize(serde_json::Error),
    #[error(transparent)]
    Database(#[from] sea_orm::DbErr),
}

/// Cloneable Axum extension used by plugin handlers to read typed settings.
#[derive(Clone)]
pub struct SettingsStore {
    db: DatabaseConnection,
    registrations: Arc<HashMap<&'static str, SettingsRegistration>>,
}

impl SettingsStore {
    pub fn new(
        db: DatabaseConnection,
        registrations: impl IntoIterator<Item = SettingsRegistration>,
    ) -> Result<Self, SettingsError> {
        let mut by_name = HashMap::new();
        for registration in registrations {
            if by_name
                .insert(registration.plugin_name, registration.clone())
                .is_some()
            {
                return Err(SettingsError::Invalid(format!(
                    "duplicate settings registration for `{}`",
                    registration.plugin_name
                )));
            }
        }

        Ok(Self {
            db,
            registrations: Arc::new(by_name),
        })
    }

    /// Insert defaults for newly installed plugins without overwriting existing values.
    pub async fn initialize(&self) -> Result<(), SettingsError> {
        let transaction = begin_write(&self.db).await?;
        for registration in self.registrations.values() {
            if settings::Entity::find_by_id(registration.plugin_name)
                .one(&transaction)
                .await?
                .is_none()
            {
                settings::ActiveModel {
                    plugin_name: Set(registration.plugin_name.to_string()),
                    value: Set(registration.default_value.clone()),
                    updated_at: Set(chrono::Utc::now().into()),
                }
                .insert(&transaction)
                .await?;
            }
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Read and deserialize one plugin's settings.
    pub async fn get<T>(&self, plugin_name: &str) -> Result<T, SettingsError>
    where
        T: DeserializeOwned + 'static,
    {
        let registration = self.registration(plugin_name)?;
        if registration.type_id != TypeId::of::<T>() {
            return Err(SettingsError::TypeMismatch(plugin_name.to_string()));
        }

        serde_json::from_value(self.get_json(plugin_name).await?)
            .map_err(|error| SettingsError::Invalid(error.to_string()))
    }

    /// Validate, serialize, and persist one plugin's typed settings.
    pub async fn set<T>(&self, plugin_name: &str, value: T) -> Result<T, SettingsError>
    where
        T: Serialize + DeserializeOwned + 'static,
    {
        let transaction = begin_write(&self.db).await?;
        let stored = self.set_in(&transaction, plugin_name, value).await?;
        transaction.commit().await?;
        Ok(stored)
    }

    /// Save as part of a transaction that the caller commits.
    pub async fn set_in<T>(
        &self,
        connection: &impl ConnectionTrait,
        plugin_name: &str,
        value: T,
    ) -> Result<T, SettingsError>
    where
        T: Serialize + DeserializeOwned + 'static,
    {
        let registration = self.registration(plugin_name)?;
        if registration.type_id != TypeId::of::<T>() {
            return Err(SettingsError::TypeMismatch(plugin_name.to_string()));
        }

        let value = serde_json::to_value(&value).map_err(SettingsError::Serialize)?;
        let stored = write(connection, registration, plugin_name, value).await?;
        serde_json::from_value(stored).map_err(|error| SettingsError::Invalid(error.to_string()))
    }

    pub async fn get_json(&self, plugin_name: &str) -> Result<Value, SettingsError> {
        let registration = self.registration(plugin_name)?;
        Ok(settings::Entity::find_by_id(plugin_name)
            .one(&self.db)
            .await?
            .map_or_else(|| registration.default_value.clone(), |row| row.value))
    }

    /// Read a plugin's validated persisted type when only a database handle is available.
    ///
    /// Deferred subscribers use this after startup has seeded and validated the
    /// registered settings row. A missing row falls back to `Default`.
    pub async fn read_persisted<T>(
        db: &impl ConnectionTrait,
        plugin_name: &str,
    ) -> Result<T, SettingsError>
    where
        T: DeserializeOwned + Default,
    {
        let Some(row) = settings::Entity::find_by_id(plugin_name).one(db).await? else {
            return Ok(T::default());
        };
        serde_json::from_value(row.value).map_err(|error| SettingsError::Invalid(error.to_string()))
    }

    /// Store settings that a plugin checks and serves itself, without registering
    /// them. [`Self::read_persisted`] reads them.
    pub async fn write_persisted<T>(
        db: &impl ConnectionTrait,
        plugin_name: &str,
        value: &T,
    ) -> Result<(), SettingsError>
    where
        T: Serialize,
    {
        let known = settings::Entity::find_by_id(plugin_name).one(db).await?;
        let row = settings::ActiveModel {
            plugin_name: Set(plugin_name.to_string()),
            value: Set(serde_json::to_value(value).map_err(SettingsError::Serialize)?),
            updated_at: Set(chrono::Utc::now().into()),
        };
        match known {
            Some(_) => row.update(db).await?,
            None => row.insert(db).await?,
        };
        Ok(())
    }

    pub async fn set_json(&self, plugin_name: &str, value: Value) -> Result<Value, SettingsError> {
        let registration = self.registration(plugin_name)?;
        let transaction = begin_write(&self.db).await?;
        let value = write(&transaction, registration, plugin_name, value).await?;
        transaction.commit().await?;
        Ok(value)
    }

    fn registration(&self, plugin_name: &str) -> Result<&SettingsRegistration, SettingsError> {
        self.registrations
            .get(plugin_name)
            .ok_or_else(|| SettingsError::UnknownPlugin(plugin_name.to_string()))
    }
}

/// Someone saved the settings of a plugin.
#[derive(Clone, Debug, Serialize)]
pub struct SettingsChanged {
    pub plugin: String,
    /// What people call the plugin, to search for. Not kept in the payload.
    #[serde(skip)]
    pub titles: Vec<String>,
    pub by: String,
    pub changes: Vec<SettingChange>,
}

/// One setting that has another value now.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SettingChange {
    pub key: String,
    pub before: Value,
    pub after: Value,
}

impl SettingsChanged {
    /// What a save changed, or `None` if everything stayed as it was.
    pub fn between<T: Serialize>(
        plugin: &str,
        titles: &[&str],
        by: String,
        before: &T,
        after: &T,
    ) -> Result<Option<Self>, SettingsError> {
        let before = serde_json::to_value(before).map_err(SettingsError::Serialize)?;
        let after = serde_json::to_value(after).map_err(SettingsError::Serialize)?;
        let changes = SettingChange::once(SettingChange::deep(&before, &after));
        Ok((!changes.is_empty()).then(|| Self {
            plugin: plugin.to_string(),
            titles: titles.iter().map(|title| (*title).to_string()).collect(),
            by,
            changes,
        }))
    }
}

impl SettingChange {
    /// Every key of an object that has another value than before.
    pub fn all(before: &Value, after: &Value) -> Vec<Self> {
        let value = |settings: &Value, key: &str| settings.get(key).cloned().unwrap_or_default();
        let keys_of = |settings: &'_ Value| -> Vec<String> {
            settings.as_object().into_iter().flatten().map(|(key, _)| key.clone()).collect()
        };
        let mut keys = keys_of(after);
        keys.extend(keys_of(before).into_iter().filter(|key| after.get(key).is_none()));
        let keys = keys.iter();
        keys.map(|key| Self {
            key: key.clone(),
            before: value(before, key),
            after: value(after, key),
        })
        .filter(|change| change.before != change.after)
        .collect()
    }

    /// The same, but of an object it only has what is different in it, with a key such as
    /// `texts.en.address`.
    fn deep(before: &Value, after: &Value) -> Vec<Self> {
        let is_open = |value: &Value| value.is_object() || value.is_null();
        let changes = Self::all(before, after).into_iter();
        changes
            .flat_map(|change| {
                if !is_open(&change.before) || !is_open(&change.after) {
                    return vec![change];
                }
                let inside = Self::deep(&change.before, &change.after).into_iter();
                inside
                    .map(|own| own.inside(&change.key))
                    .filter(|own| own.before != own.after)
                    .collect()
            })
            .collect()
    }

    /// As part of an object, which may not have been there at all. A text was empty then.
    fn inside(self, object: &str) -> Self {
        let text = |value: Value, other: &Value| match value {
            Value::Null if other.is_string() => Value::from(""),
            value => value,
        };
        let before = text(self.before, &self.after);
        Self {
            key: format!("{object}.{}", self.key),
            after: text(self.after, &before),
            before,
        }
    }

    /// Without the one inside of an object that only repeats a setting of the same name,
    /// such as the name of the site in its default language.
    fn once(mut changes: Vec<Self>) -> Vec<Self> {
        let settings: Vec<_> =
            changes.iter().filter(|change| !change.key.contains('.')).cloned().collect();
        for setting in settings {
            let repeats = |change: &Self| {
                let name = change.key.rsplit_once('.').map(|(_, name)| name);
                name == Some(setting.key.as_str())
                    && (&change.before, &change.after) == (&setting.before, &setting.after)
            };
            // Someone may have changed several of them in the same way.
            if changes.iter().filter(|change| repeats(change)).count() == 1 {
                changes.retain(|change| !repeats(change));
            }
        }
        changes
    }
}

impl Event for SettingsChanged {
    const NAME: &'static str = "settings.changed";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.by.clone())
    }

    fn subject(&self) -> Option<String> {
        // 미디어 설정, Media settings, and media all find it.
        let titles = self.titles.iter().flat_map(|title| {
            let title = title.trim_end_matches(" 설정");
            [format!("{title} 설정"), format!("{title} settings")]
        });
        let words: Vec<_> = titles.chain([self.plugin.clone()]).collect();
        Some(words.join(" · "))
    }
}

async fn write(
    connection: &impl ConnectionTrait,
    registration: &SettingsRegistration,
    plugin_name: &str,
    value: Value,
) -> Result<Value, SettingsError> {
    let value = (registration.normalize)(value)?;
    let now = chrono::Utc::now();

    if let Some(existing) = settings::Entity::find_by_id(plugin_name)
        .one(connection)
        .await?
    {
        let mut active: settings::ActiveModel = existing.into();
        active.value = Set(value.clone());
        active.updated_at = Set(now.into());
        active.update(connection).await?;
    } else {
        settings::ActiveModel {
            plugin_name: Set(plugin_name.to_string()),
            value: Set(value.clone()),
            updated_at: Set(now.into()),
        }
        .insert(connection)
        .await?;
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use serde::{Deserialize, Serialize};
    use serde_json::json;
    use vespera::Schema;

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Schema)]
    struct ExampleSettings {
        enabled: bool,
        label: String,
    }

    #[test]
    fn a_change_tells_only_the_settings_that_differ() {
        let settings = |enabled: bool, label: &str| ExampleSettings {
            enabled,
            label: label.to_string(),
        };
        let between = |before, after| {
            let titles = ["Example", "예제"];
            SettingsChanged::between("example", &titles, "haneul".to_string(), &before, &after)
                .unwrap()
        };
        assert!(between(settings(true, "a"), settings(true, "a")).is_none());
        let changed = between(settings(true, "a"), settings(true, "b")).unwrap();
        let label = SettingChange {
            key: "label".to_string(),
            before: "a".into(),
            after: "b".into(),
        };
        assert_eq!(changed.changes, [label]);
        assert!(changed.subject().unwrap().contains("예제 설정"));
    }

    #[rstest]
    #[case::one_text(json!({ "en": { "name": "Hanbit", "note": "Open" } }), &["texts.en.name"])]
    #[case::all_of_a_language(json!({}), &["texts.en.name", "texts.en.note"])]
    #[case::another_language(
        json!({ "en": { "name": "Site", "note": "Open" }, "ja": { "name": "サイト", "note": "" } }),
        &["texts.ja.name"]
    )]
    fn a_change_in_an_object_tells_what_differs_there(
        #[case] after: Value,
        #[case] expected: &[&str],
    ) {
        let before = json!({ "texts": { "en": { "name": "Site", "note": "Open" } } });
        let changes = SettingChange::deep(&before, &json!({ "texts": after }));
        let mut keys: Vec<_> = changes.iter().map(|change| change.key.as_str()).collect();
        keys.sort_unstable();
        assert_eq!(keys, expected);
        assert!(changes.iter().all(|change| change.before.is_string() && change.after.is_string()));
    }

    #[rstest]
    #[case::repeated(json!({ "ko": { "name": "한빛" } }), &["name"])]
    #[case::another_value(json!({ "en": { "name": "Hanbit" } }), &["name", "texts.en.name"])]
    #[case::several(
        json!({ "en": { "name": "한빛" }, "ko": { "name": "한빛" } }),
        &["name", "texts.en.name", "texts.ko.name"]
    )]
    fn a_change_is_told_once(#[case] texts: Value, #[case] expected: &[&str]) {
        let before = json!({ "name": "", "texts": {} });
        let after = json!({ "name": "한빛", "texts": texts });
        let changes = SettingChange::once(SettingChange::deep(&before, &after));
        let mut keys: Vec<_> = changes.iter().map(|change| change.key.as_str()).collect();
        keys.sort_unstable();
        assert_eq!(keys, expected);
    }

    fn registration() -> SettingsRegistration {
        SettingsRegistration::new::<ExampleSettings>(
            "example",
            serde_json::to_value(vespera::schema!(ExampleSettings)).unwrap(),
            "/api/example/settings",
            "/example/settings",
            false,
        )
    }

    async fn store() -> SettingsStore {
        let db = sea_orm::Database::connect("sqlite::memory:").await.unwrap();
        crate::migrate_core(&db).await.unwrap();
        let store = SettingsStore::new(db, [registration()]).unwrap();
        store.initialize().await.unwrap();
        store
    }

    #[tokio::test]
    async fn initializes_and_reads_the_typed_default() {
        let store = store().await;

        assert_eq!(
            store.get::<ExampleSettings>("example").await.unwrap(),
            ExampleSettings::default()
        );
    }

    #[tokio::test]
    async fn validates_and_persists_typed_updates() {
        let store = store().await;
        let expected = ExampleSettings {
            enabled: true,
            label: "Ready".to_string(),
        };

        store.set("example", expected.clone()).await.unwrap();

        assert_eq!(
            store.get::<ExampleSettings>("example").await.unwrap(),
            expected
        );
    }

    #[tokio::test]
    async fn rejects_unknown_plugins_and_wrong_types() {
        let store = store().await;

        assert!(matches!(
            store.get::<ExampleSettings>("missing").await,
            Err(SettingsError::UnknownPlugin(_))
        ));
        assert!(matches!(
            store.get::<String>("example").await,
            Err(SettingsError::TypeMismatch(_))
        ));
    }

    #[tokio::test]
    async fn reads_a_persisted_type_without_the_registration_map() {
        let store = store().await;
        let expected = ExampleSettings {
            enabled: true,
            label: "Deferred".to_string(),
        };
        store.set("example", expected.clone()).await.unwrap();

        let actual = SettingsStore::read_persisted::<ExampleSettings>(&store.db, "example")
            .await
            .unwrap();

        assert_eq!(actual, expected);
    }
}
