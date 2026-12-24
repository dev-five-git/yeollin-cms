//! The fields of a form, and the answers that fit them.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use vespera::Schema;
use yeollin_plugin::{PluginError, PluginResult};

const MAX_FIELDS: usize = 20;
const MAX_FIELD_ID_CHARS: usize = 64;
const MAX_LABEL_CHARS: usize = 100;
const MAX_PLACEHOLDER_CHARS: usize = 160;
const MAX_DETAILS_CHARS: usize = 5_000;
const MAX_OPTIONS: usize = 50;
const MAX_OPTION_CHARS: usize = 100;
const MAX_TEXT_CHARS: usize = 500;
const MAX_TEXTAREA_CHARS: usize = 5_000;
const MAX_EMAIL_CHARS: usize = 320;
const MAX_FILES: u32 = 3;

/// A field that public clients render and the server validates on submission.
#[derive(Clone, Debug, Deserialize, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct FormField {
    pub id: String,
    /// What is asked. In a consent field, what people agree to in one sentence.
    pub label: String,
    pub kind: FormFieldKind,
    #[serde(default)]
    pub required: bool,
    /// What people choose from in `select` and `multiselect` fields.
    #[serde(default)]
    #[schema(default = "[]")]
    pub options: Vec<String>,
    pub placeholder: Option<String>,
    /// The full text of a `consent` field: why the data is collected, which
    /// data, how long it is kept, and what follows from refusing.
    pub details: Option<String>,
    /// How many files a `file` field takes, from 1 to 3.
    pub max_files: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, Schema)]
#[serde(rename_all = "lowercase")]
pub enum FormFieldKind {
    Text,
    Textarea,
    Email,
    Phone,
    /// Answered with a JSON number.
    Number,
    /// Answered with a date such as `2026-12-24`.
    Date,
    Select,
    /// Answered with a list of options.
    Multiselect,
    /// Answered with files, which only administrators can open. The response has
    /// a list of their names.
    File,
    /// Answered with `true` or `false`. The response keeps the text that was shown.
    Consent,
    /// Only in forms that had one before there was `consent`.
    Checkbox,
}

impl FormField {
    fn refuse(&self, reason: impl std::fmt::Display) -> PluginError {
        PluginError::bad_request(format!("{} {reason}", self.label))
    }

    fn missing(&self) -> PluginError {
        self.refuse("is required")
    }

    /// The answer as it is stored, or nothing if the field was left empty.
    fn answer(&self, raw: Option<&Value>) -> PluginResult<Option<Value>> {
        let Some(raw) = raw.filter(|raw| !raw.is_null()) else {
            // People who were asked and did not agree have answered.
            let asked = matches!(self.kind, FormFieldKind::Consent | FormFieldKind::Checkbox);
            return Ok(asked.then_some(Value::Bool(false)));
        };
        match self.kind {
            FormFieldKind::Consent | FormFieldKind::Checkbox => match raw {
                Value::Bool(_) => Ok(Some(raw.clone())),
                _ => Err(self.refuse("must be a true or false value")),
            },
            FormFieldKind::Number => match raw {
                Value::Number(_) => Ok(Some(raw.clone())),
                _ => Err(self.refuse("must be a number")),
            },
            FormFieldKind::Multiselect => self.chosen(raw),
            FormFieldKind::File => Err(self.refuse("must be sent as a file")),
            FormFieldKind::Text
            | FormFieldKind::Textarea
            | FormFieldKind::Email
            | FormFieldKind::Phone
            | FormFieldKind::Date
            | FormFieldKind::Select => {
                let Some(text) = raw.as_str().map(str::trim) else {
                    return Err(self.refuse("must be a text value"));
                };
                if text.is_empty() {
                    return Ok(None);
                }
                self.text(text).map(|text| Some(Value::String(text)))
            }
        }
    }

    fn text(&self, text: &str) -> PluginResult<String> {
        let most = if self.kind == FormFieldKind::Textarea {
            MAX_TEXTAREA_CHARS
        } else {
            MAX_TEXT_CHARS
        };
        if text.chars().count() > most {
            return Err(self.refuse(format!("must be at most {most} characters")));
        }
        match self.kind {
            FormFieldKind::Email if !is_email(text) => {
                Err(self.refuse("must be a valid email address"))
            }
            FormFieldKind::Phone if !is_phone(text) => {
                Err(self.refuse("must be a valid phone number"))
            }
            FormFieldKind::Date => text
                .parse::<chrono::NaiveDate>()
                .map(|date| date.to_string())
                .map_err(|_| self.refuse("must be a date such as 2026-12-24")),
            FormFieldKind::Select if !self.options.iter().any(|option| option == text) => {
                Err(self.refuse("has an invalid selected option"))
            }
            _ => Ok(text.to_string()),
        }
    }

    /// The chosen options, in the order of the form.
    fn chosen(&self, raw: &Value) -> PluginResult<Option<Value>> {
        let chosen = raw
            .as_array()
            .and_then(|list| {
                list.iter()
                    .map(|option| option.as_str().map(str::trim))
                    .collect::<Option<HashSet<_>>>()
            })
            .ok_or_else(|| self.refuse("must be a list of options"))?;
        if chosen
            .iter()
            .any(|option| !self.options.iter().any(|known| known == option))
        {
            return Err(self.refuse("has an invalid selected option"));
        }
        let ordered: Vec<_> = self
            .options
            .iter()
            .filter(|option| chosen.contains(option.as_str()))
            .collect();
        Ok((!ordered.is_empty()).then(|| serde_json::json!(ordered)))
    }
}

/// Fit the answers to the fields. Those of empty fields are left out. `files`
/// are the names of the files that came for a field.
pub(crate) fn validate_answers(
    fields: &[FormField],
    answers: &BTreeMap<String, Value>,
    files: &BTreeMap<String, Vec<String>>,
) -> PluginResult<Value> {
    for (id, names) in files {
        file_field(fields, id, names.len())?;
    }
    if let Some(unknown) = answers
        .keys()
        .find(|id| !fields.iter().any(|field| field.id == **id))
    {
        return Err(PluginError::bad_request(format!(
            "Unknown form field `{unknown}`",
        )));
    }

    let mut stored = Map::new();
    for field in fields {
        let answer = match files.get(&field.id) {
            Some(names) => Some(serde_json::json!(names)),
            None => field.answer(answers.get(&field.id))?,
        };
        match answer {
            None | Some(Value::Bool(false)) if field.required => return Err(field.missing()),
            Some(answer) => {
                stored.insert(field.id.clone(), answer);
            }
            None => {}
        }
    }
    Ok(Value::Object(stored))
}

/// The field that takes this many files.
pub(crate) fn file_field<'a>(
    fields: &'a [FormField],
    id: &str,
    count: usize,
) -> PluginResult<&'a FormField> {
    let field = fields
        .iter()
        .find(|field| field.id == id && field.kind == FormFieldKind::File)
        .ok_or_else(|| PluginError::bad_request(format!("Unknown file field `{id}`")))?;
    let most = field.max_files.unwrap_or(1);
    if u32::try_from(count).is_ok_and(|count| count <= most) {
        Ok(field)
    } else {
        Err(field.refuse(format!("takes at most {most} files")))
    }
}

/// Check the fields of a form that is saved. `before` are those it had.
pub(crate) fn validate_fields(
    fields: Vec<FormField>,
    before: &[FormField],
) -> PluginResult<Vec<FormField>> {
    if !(1..=MAX_FIELDS).contains(&fields.len()) {
        return Err(PluginError::bad_request(format!(
            "A form must contain 1 to {MAX_FIELDS} fields",
        )));
    }
    let mut ids = HashSet::new();
    fields
        .into_iter()
        .map(|field| {
            let field = validate_field(field)?;
            if !ids.insert(field.id.clone()) {
                return Err(PluginError::bad_request(format!(
                    "Field id `{}` is duplicated",
                    field.id
                )));
            }
            let had = before
                .iter()
                .any(|old| old.id == field.id && old.kind == FormFieldKind::Checkbox);
            if field.kind == FormFieldKind::Checkbox && !had {
                return Err(PluginError::bad_request(
                    "Checkbox fields can no longer be added. Use a consent field, which keeps the text that people agreed to",
                ));
            }
            Ok(field)
        })
        .collect()
}

fn validate_field(field: FormField) -> PluginResult<FormField> {
    let id = field.id.trim().to_string();
    if !is_field_id(&id) {
        return Err(PluginError::bad_request(format!(
            "Field id `{id}` must be lowercase kebab-case",
        )));
    }
    let label = bounded_text(&field.label, "Field label", 1, MAX_LABEL_CHARS)?;
    let placeholder = field
        .placeholder
        .map(|text| bounded_text(&text, "Placeholder", 0, MAX_PLACEHOLDER_CHARS))
        .transpose()?
        .filter(|text| !text.is_empty());
    let details = field
        .details
        .map(|text| bounded_text(&text, "Consent details", 0, MAX_DETAILS_CHARS))
        .transpose()?
        .filter(|text| !text.is_empty());
    if (field.kind == FormFieldKind::Consent) != details.is_some() {
        return Err(PluginError::bad_request(
            "Consent fields need details, and other fields have none",
        ));
    }

    let max_files = match (field.kind, field.max_files) {
        (FormFieldKind::File, count) => Some(count.unwrap_or(1)),
        (_, None) => None,
        (_, Some(_)) => {
            return Err(PluginError::bad_request("Only file fields take files"));
        }
    };
    if max_files.is_some_and(|count| !(1..=MAX_FILES).contains(&count)) {
        return Err(PluginError::bad_request(format!(
            "A file field takes 1 to {MAX_FILES} files",
        )));
    }

    let options = field
        .options
        .iter()
        .map(|option| bounded_text(option, "Select option", 1, MAX_OPTION_CHARS))
        .collect::<Result<Vec<_>, _>>()?;
    if options.iter().collect::<HashSet<_>>().len() != options.len() {
        return Err(PluginError::bad_request(
            "Select options must be unique after trimming",
        ));
    }
    let choosing = matches!(
        field.kind,
        FormFieldKind::Select | FormFieldKind::Multiselect
    );
    if choosing && !(1..=MAX_OPTIONS).contains(&options.len()) {
        return Err(PluginError::bad_request(format!(
            "A select field needs 1 to {MAX_OPTIONS} options",
        )));
    }
    if !choosing && !options.is_empty() {
        return Err(PluginError::bad_request(
            "Only select fields may define options",
        ));
    }
    Ok(FormField {
        id,
        label,
        kind: field.kind,
        required: field.required,
        options,
        placeholder,
        details,
        max_files,
    })
}

pub(crate) fn bounded_text(
    text: &str,
    label: &str,
    min: usize,
    max: usize,
) -> PluginResult<String> {
    let text = text.trim();
    if !(min..=max).contains(&text.chars().count()) {
        return Err(PluginError::bad_request(format!(
            "{label} must contain {min} to {max} characters",
        )));
    }
    Ok(text.to_string())
}

fn is_field_id(id: &str) -> bool {
    id.len() <= MAX_FIELD_ID_CHARS
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

fn is_email(text: &str) -> bool {
    let Some((local, domain)) = text.rsplit_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && domain.contains('.')
        && text.chars().count() <= MAX_EMAIL_CHARS
        && !text.chars().any(char::is_whitespace)
}

/// Digits with the usual marks between them. Countries differ in the rest.
fn is_phone(text: &str) -> bool {
    let digits = text.bytes().filter(u8::is_ascii_digit).count();
    (7..=15).contains(&digits)
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || b"+-(). ".contains(&byte))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    fn field(value: Value) -> FormField {
        let mut field = json!({ "id": "answer", "label": "Answer" });
        field
            .as_object_mut()
            .unwrap()
            .extend(value.as_object().unwrap().clone());
        serde_json::from_value(field).unwrap()
    }

    #[rstest]
    #[case::text(json!({ "kind": "text" }), true)]
    #[case::several_words(json!({ "kind": "text", "id": "your-name-2" }), true)]
    #[case::capital_letters(json!({ "kind": "text", "id": "Name" }), false)]
    #[case::two_hyphens(json!({ "kind": "text", "id": "your--name" }), false)]
    #[case::no_id(json!({ "kind": "text", "id": "" }), false)]
    #[case::blank_label(json!({ "kind": "text", "label": " " }), false)]
    #[case::text_with_options(json!({ "kind": "text", "options": ["a"] }), false)]
    #[case::select(json!({ "kind": "select", "options": ["a", "b"] }), true)]
    #[case::select_without_options(json!({ "kind": "select" }), false)]
    #[case::multiselect_without_options(json!({ "kind": "multiselect" }), false)]
    #[case::same_options(json!({ "kind": "select", "options": ["a", " a"] }), false)]
    #[case::blank_option(json!({ "kind": "select", "options": ["a", " "] }), false)]
    #[case::consent(json!({ "kind": "consent", "details": "Why, what, how long" }), true)]
    #[case::consent_without_details(json!({ "kind": "consent", "details": " " }), false)]
    #[case::text_with_details(json!({ "kind": "text", "details": "Why" }), false)]
    #[case::new_checkbox(json!({ "kind": "checkbox" }), false)]
    #[case::file(json!({ "kind": "file" }), true)]
    #[case::three_files(json!({ "kind": "file", "maxFiles": 3 }), true)]
    #[case::four_files(json!({ "kind": "file", "maxFiles": 4 }), false)]
    #[case::no_file(json!({ "kind": "file", "maxFiles": 0 }), false)]
    #[case::text_with_files(json!({ "kind": "text", "maxFiles": 1 }), false)]
    fn fields_are_checked_when_a_form_is_saved(#[case] value: Value, #[case] accepted: bool) {
        assert_eq!(validate_fields(vec![field(value)], &[]).is_ok(), accepted);
    }

    #[test]
    fn a_form_has_some_fields_that_differ_in_their_id() {
        let text = || field(json!({ "kind": "text" }));
        assert!(validate_fields(vec![], &[]).is_err());
        assert!(validate_fields(vec![text(), text()], &[]).is_err());
        let many = (0..=MAX_FIELDS)
            .map(|index| field(json!({ "kind": "text", "id": format!("field-{index}") })))
            .collect();
        assert!(validate_fields(many, &[]).is_err());
    }

    #[test]
    fn a_checkbox_stays_in_the_form_that_has_it() {
        let checkbox = [field(json!({ "kind": "checkbox" }))];
        let text = [field(json!({ "kind": "text" }))];
        assert!(validate_fields(checkbox.to_vec(), &checkbox).is_ok());
        assert!(validate_fields(checkbox.to_vec(), &text).is_err());
    }

    #[rstest]
    #[case::trimmed(json!({ "kind": "text" }), json!(" Ada "), Some(json!("Ada")))]
    #[case::text_number(json!({ "kind": "text" }), json!(3), None)]
    #[case::long_text(json!({ "kind": "text" }), json!("a".repeat(501)), None)]
    #[case::long_textarea(json!({ "kind": "textarea" }), json!("a".repeat(501)), Some(json!("a".repeat(501))))]
    #[case::email(json!({ "kind": "email" }), json!("ada@example.com"), Some(json!("ada@example.com")))]
    #[case::email_without_domain(json!({ "kind": "email" }), json!("ada@example"), None)]
    #[case::phone(json!({ "kind": "phone" }), json!("010-1234-5678"), Some(json!("010-1234-5678")))]
    #[case::phone_abroad(json!({ "kind": "phone" }), json!("+82 (0)10 1234 5678"), Some(json!("+82 (0)10 1234 5678")))]
    #[case::phone_words(json!({ "kind": "phone" }), json!("call 010-1234-5678"), None)]
    #[case::short_phone(json!({ "kind": "phone" }), json!("1234"), None)]
    #[case::number(json!({ "kind": "number" }), json!(12.5), Some(json!(12.5)))]
    #[case::zero(json!({ "kind": "number", "required": true }), json!(0), Some(json!(0)))]
    #[case::number_as_text(json!({ "kind": "number" }), json!("12"), None)]
    #[case::date(json!({ "kind": "date" }), json!("2026-12-24"), Some(json!("2026-12-24")))]
    #[case::no_such_date(json!({ "kind": "date" }), json!("2026-02-30"), None)]
    #[case::select(json!({ "kind": "select", "options": ["a", "b"] }), json!("b"), Some(json!("b")))]
    #[case::unknown_option(json!({ "kind": "select", "options": ["a", "b"] }), json!("c"), None)]
    #[case::multiselect(json!({ "kind": "multiselect", "options": ["a", "b", "c"] }), json!(["c", "a", "c"]), Some(json!(["a", "c"])))]
    #[case::multiselect_unknown(json!({ "kind": "multiselect", "options": ["a"] }), json!(["a", "z"]), None)]
    #[case::multiselect_text(json!({ "kind": "multiselect", "options": ["a"] }), json!("a"), None)]
    #[case::multiselect_none(json!({ "kind": "multiselect", "options": ["a"], "required": true }), json!([]), None)]
    #[case::agreed(json!({ "kind": "consent", "required": true }), json!(true), Some(json!(true)))]
    #[case::refused(json!({ "kind": "consent", "required": true }), json!(false), None)]
    #[case::refused_optional(json!({ "kind": "consent" }), json!(false), Some(json!(false)))]
    #[case::consent_as_text(json!({ "kind": "consent" }), json!("true"), None)]
    #[case::checkbox(json!({ "kind": "checkbox", "required": true }), json!(true), Some(json!(true)))]
    fn answers_fit_their_field(
        #[case] kind: Value,
        #[case] answer: Value,
        #[case] stored: Option<Value>,
    ) {
        let answers = BTreeMap::from([("answer".to_string(), answer)]);
        let result = validate_answers(&[field(kind)], &answers, &BTreeMap::new()).ok();
        assert_eq!(result, stored.map(|stored| json!({ "answer": stored })));
    }

    #[rstest]
    #[case::not_sent(None)]
    #[case::null(Some(Value::Null))]
    #[case::blank(Some(json!("  ")))]
    fn an_empty_answer_is_left_out_unless_it_is_required(#[case] answer: Option<Value>) {
        let answers = answer
            .map(|answer| ("answer".to_string(), answer))
            .into_iter()
            .collect();
        let validate = |required: bool| {
            let field = field(json!({ "kind": "email", "required": required }));
            validate_answers(&[field], &answers, &BTreeMap::new())
        };
        assert_eq!(validate(false).unwrap(), json!({}));
        assert!(validate(true).is_err());
    }

    #[test]
    fn someone_who_was_asked_to_agree_and_did_not_is_on_record() {
        let asked = |required: bool| field(json!({ "kind": "consent", "required": required }));
        assert_eq!(
            validate_answers(&[asked(false)], &BTreeMap::new(), &BTreeMap::new()).unwrap(),
            json!({ "answer": false })
        );
        assert!(validate_answers(&[asked(true)], &BTreeMap::new(), &BTreeMap::new()).is_err());
    }

    #[test]
    fn answers_to_unknown_fields_are_refused() {
        let answers = BTreeMap::from([("other".to_string(), json!("x"))]);
        let fields = [field(json!({ "kind": "text" }))];
        assert!(validate_answers(&fields, &answers, &BTreeMap::new()).is_err());
    }

    #[rstest]
    #[case::none(json!({ "kind": "file" }), &[], Some(json!({})))]
    #[case::required(json!({ "kind": "file", "required": true }), &[], None)]
    #[case::one(json!({ "kind": "file", "required": true }), &["a.pdf"], Some(json!({ "answer": ["a.pdf"] })))]
    #[case::too_many(json!({ "kind": "file" }), &["a.pdf", "b.pdf"], None)]
    #[case::several(json!({ "kind": "file", "maxFiles": 2 }), &["a.pdf", "b.pdf"], Some(json!({ "answer": ["a.pdf", "b.pdf"] })))]
    #[case::other_kind(json!({ "kind": "text" }), &["a.pdf"], None)]
    fn responses_have_the_names_of_their_files(
        #[case] kind: Value,
        #[case] names: &[&str],
        #[case] stored: Option<Value>,
    ) {
        let names: Vec<_> = names.iter().map(ToString::to_string).collect();
        let files = (!names.is_empty())
            .then(|| ("answer".to_string(), names))
            .into_iter()
            .collect();
        let result = validate_answers(&[field(kind)], &BTreeMap::new(), &files);
        assert_eq!(result.ok(), stored);
    }

    #[test]
    fn a_file_is_not_an_answer_in_text() {
        let answers = BTreeMap::from([("answer".to_string(), json!("a.pdf"))]);
        let fields = [field(json!({ "kind": "file" }))];
        assert!(validate_answers(&fields, &answers, &BTreeMap::new()).is_err());
    }
}
