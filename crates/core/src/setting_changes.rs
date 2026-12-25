//! Saving only the settings that someone changed.
//!
//! Two administrators may have the same settings open. Whoever saves last must not
//! undo what the other one did, so a request names what is different, and the rest
//! stays as it is stored by then.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;

use crate::SettingsError;

/// What someone did to a list whose items have a name of their own.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ListChanges {
    /// Items that are new or different, each as a whole.
    set: Vec<Value>,
    /// Names of the items that are gone.
    remove: Vec<String>,
    /// Names of the items in their new order, if someone moved any.
    order: Vec<String>,
}

/// The `stored` settings with `changes`, checked by their type.
///
/// `changes` is an object with the settings that are different. A setting that is
/// one of `lists`, which pairs it with the property that names its items, takes
/// `{ "set": [items], "remove": [names], "order": [names] }`, so that items others
/// changed stay as well. An array replaces a list as a whole. In a setting that is an
/// object, what `changes` does not name stays too, however deep it is.
pub fn change_settings<T>(
    stored: &T,
    changes: Value,
    lists: &[(&str, &str)],
) -> Result<T, SettingsError>
where
    T: Serialize + DeserializeOwned,
{
    let mut settings = serde_json::to_value(stored).map_err(SettingsError::Serialize)?;
    let Value::Object(changes) = changes else {
        return Err(SettingsError::Invalid("send an object".to_string()));
    };
    for (name, change) in changes {
        let Some(setting) = settings.get_mut(&name) else {
            return Err(SettingsError::Invalid(format!("there is no setting `{name}`")));
        };
        let list = lists.iter().find(|(list, _)| *list == name);
        match (list, setting, change) {
            (Some((_, property)), Value::Array(items), change @ Value::Object(_)) => {
                change_list(items, serde_json::from_value(change).map_err(invalid)?, property)?;
            }
            (_, setting, change) => merge(setting, change),
        }
    }
    serde_json::from_value(settings).map_err(invalid)
}

fn merge(setting: &mut Value, change: Value) {
    match (setting, change) {
        (Value::Object(setting), Value::Object(changes)) => {
            for (name, change) in changes {
                merge(setting.entry(name).or_insert(Value::Null), change);
            }
        }
        (setting, change) => *setting = change,
    }
}

fn change_list(
    items: &mut Vec<Value>,
    changes: ListChanges,
    property: &str,
) -> Result<(), SettingsError> {
    let ListChanges { set, remove, order } = changes;
    let place = |names: &[String], item: &Value| {
        let name = name_of(item, property)?;
        names.iter().position(|other| other == name)
    };
    items.retain(|item| place(&remove, item).is_none());
    for item in set {
        let Some(name) = name_of(&item, property) else {
            return Err(SettingsError::Invalid(format!("an item has no `{property}`")));
        };
        match items.iter().position(|other| name_of(other, property) == Some(name)) {
            Some(index) => items[index] = item,
            None => items.push(item),
        }
    }
    // Items that someone else added in the meantime stay at the end.
    items.sort_by_key(|item| place(&order, item).unwrap_or(usize::MAX));
    Ok(())
}

fn name_of<'a>(item: &'a Value, property: &str) -> Option<&'a str> {
    item.get(property)?.as_str()
}

fn invalid(error: serde_json::Error) -> SettingsError {
    SettingsError::Invalid(error.to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use rstest::rstest;
    use serde_json::json;

    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Example {
        idle_minutes: u32,
        languages: Vec<Language>,
        tags: Vec<String>,
        /// By language.
        #[serde(default)]
        texts: BTreeMap<String, BTreeMap<String, String>>,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Language {
        code: String,
        public: bool,
    }

    /// Settings that someone else saved after the page was opened.
    fn stored() -> Example {
        serde_json::from_value(json!({
            "idleMinutes": 30,
            "languages": [
                { "code": "en", "public": false },
                { "code": "ja", "public": true },
                { "code": "zh", "public": true },
            ],
            "tags": ["a"],
            "texts": { "ko": { "name": "한빛", "address": "서울" }, "en": { "name": "Hanbit" } },
        }))
        .unwrap()
    }

    fn changed(changes: Value) -> Result<Example, SettingsError> {
        change_settings(&stored(), changes, &[("languages", "code")])
    }

    #[rstest]
    #[case::nothing(json!({}), 30, "en- ja+ zh+")]
    #[case::another_setting(json!({ "idleMinutes": 60 }), 60, "en- ja+ zh+")]
    #[case::one_item(json!({ "languages": { "set": [{ "code": "ja", "public": false }] } }), 30, "en- ja- zh+")]
    #[case::a_new_item(json!({ "languages": { "set": [{ "code": "fr", "public": true }] } }), 30, "en- ja+ zh+ fr+")]
    #[case::gone(json!({ "languages": { "remove": ["ja", "de"] } }), 30, "en- zh+")]
    #[case::moved(json!({ "languages": { "order": ["ja", "de", "en"] } }), 30, "ja+ en- zh+")]
    #[case::all_at_once(
        json!({ "languages": {
            "set": [{ "code": "fr", "public": true }], "remove": ["en"], "order": ["fr", "ja"],
        } }),
        30,
        "fr+ ja+ zh+"
    )]
    #[case::as_a_whole(json!({ "languages": [{ "code": "de", "public": true }] }), 30, "de+")]
    fn what_nobody_named_stays(
        #[case] changes: Value,
        #[case] idle_minutes: u32,
        #[case] languages: &str,
    ) {
        let settings = changed(changes).unwrap();
        let shown: Vec<_> = settings
            .languages
            .iter()
            .map(|Language { code, public }| format!("{code}{}", if *public { "+" } else { "-" }))
            .collect();
        assert_eq!((settings.idle_minutes, shown.join(" ").as_str()), (idle_minutes, languages));
        assert_eq!(settings.tags, ["a"]);
    }

    #[rstest]
    #[case::one_of_them(json!({ "ko": { "address": "부산" } }), "부산", Some("Hanbit"), 2)]
    #[case::another_language(json!({ "ja": { "name": "ハンビッ" } }), "서울", Some("Hanbit"), 3)]
    #[case::emptied(json!({ "en": { "name": "" } }), "서울", Some(""), 2)]
    fn what_nobody_named_stays_in_objects(
        #[case] texts: Value,
        #[case] address: &str,
        #[case] english: Option<&str>,
        #[case] languages: usize,
    ) {
        let texts = changed(json!({ "texts": texts })).unwrap().texts;
        assert_eq!((texts["ko"]["name"].as_str(), texts["ko"]["address"].as_str()), ("한빛", address));
        assert_eq!(texts["en"].get("name").map(String::as_str), english);
        assert_eq!(texts.len(), languages);
    }

    #[rstest]
    #[case::no_object(json!([]))]
    #[case::a_name_that_does_not_exist(json!({ "idleMinute": 60 }))]
    #[case::another_type(json!({ "idleMinutes": "long" }))]
    #[case::an_item_without_a_name(json!({ "languages": { "set": [{ "public": true }] } }))]
    #[case::an_unknown_step(json!({ "languages": { "add": [] } }))]
    #[case::a_list_without_names(json!({ "tags": { "set": [] } }))]
    fn mistakes_are_refused(#[case] changes: Value) {
        assert!(matches!(changed(changes), Err(SettingsError::Invalid(_))));
    }
}
