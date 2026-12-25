//! The text of a template with its values, such as `{{form-name}}`.

use yeollin_plugin::{yeollin_core::RichText, MailText, MailValue};

/// Part of a text: what stands as it is, or what stands between two pairs of braces.
enum Piece<'a> {
    Words(&'a str),
    Value(&'a str),
}

/// A name has no braces itself. What begins like one and does not end stays among the words.
fn pieces(mut text: &str) -> Vec<Piece<'_>> {
    let mut found = vec![];
    let mut from = 0;
    while let Some(start) = text[from..].find("{{").map(|start| from + start) {
        let name = &text[start + 2..];
        let length = name.find(['{', '}']).unwrap_or(name.len());
        if name[length..].starts_with("}}") {
            found.push(Piece::Words(&text[..start]));
            found.push(Piece::Value(&name[..length]));
            text = &name[length + 2..];
            from = 0;
        } else {
            from = start + 1;
        }
    }
    found.push(Piece::Words(text));
    found
}

/// Names that begin in these words and do not end, as someone has deleted a brace.
fn open_names(words: &str) -> impl Iterator<Item = String> + '_ {
    words.split("{{").skip(1).map(|rest| {
        let end = rest.find(['{', '}', '<']).unwrap_or(rest.len());
        rest[..end].trim().to_string()
    })
}

/// Why a text cannot be saved. Has what people wrote, or the keys that they left out.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Mistake {
    Unknown(Vec<String>),
    Missing(Vec<&'static str>),
}

/// A name of which a part may be bold, and the tags that were in it.
fn without_tags(name: &str) -> (String, String) {
    let (mut plain, mut tags) = (String::new(), String::new());
    let mut in_tag = false;
    for letter in name.chars() {
        in_tag |= letter == '<';
        if in_tag { &mut tags } else { &mut plain }.push(letter);
        in_tag &= letter != '>';
    }
    (plain, tags)
}

/// The value with this key or with this name in any language. People may paste what
/// someone else has written.
fn value_named<'a>(name: &str, values: &'a [MailValue]) -> Option<&'a MailValue> {
    // The editor keeps some spaces as those that do not break.
    let name = without_tags(name).0.replace("&nbsp;", " ").replace('\u{a0}', " ");
    let name = name.trim();
    values
        .iter()
        .find(|value| [value.key(), &value.name().en, &value.name().ko].contains(&name))
}

/// A text with the key of each value instead of its name.
pub(crate) fn with_keys(text: &str, values: &[MailValue]) -> Result<String, Mistake> {
    let mut unknown = vec![];
    let mut keyed = String::with_capacity(text.len());
    for piece in pieces(text) {
        match piece {
            Piece::Words(words) => {
                unknown.extend(open_names(words));
                keyed.push_str(words);
            }
            Piece::Value(name) => match value_named(name, values) {
                Some(value) => {
                    keyed.push_str(&format!("{{{{{}}}}}", value.key()));
                    // One may end outside of the name, or begin there.
                    let tags = without_tags(name).1;
                    let ends = tags.matches("</").count();
                    let whole = tags.matches('<').count() == 2 * ends && !tags.starts_with("</");
                    if !whole {
                        keyed.push_str(&tags);
                    }
                }
                None => unknown.push(name.to_string()),
            },
        }
    }
    if unknown.is_empty() {
        Ok(keyed)
    } else {
        Err(Mistake::Unknown(unknown))
    }
}

/// Refuses a body without the values that a mail is of no use without.
pub(crate) fn check_needed(body: &str, values: &[MailValue]) -> Result<(), Mistake> {
    let used: Vec<_> = pieces(body)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Value(key) => Some(key),
            Piece::Words(_) => None,
        })
        .collect();
    let missing: Vec<_> = values
        .iter()
        .filter(|value| value.is_needed() && !used.contains(&value.key()))
        .map(MailValue::key)
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(Mistake::Missing(missing))
    }
}

/// What the values of a mail are, by their key.
pub(crate) type Filling = Vec<(String, MailText)>;

fn text_for<'a>(key: &str, filling: &'a Filling) -> Option<&'a MailText> {
    filling.iter().find(|(name, _)| name == key).map(|(_, text)| text)
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\n' => escaped.push_str("<br>"),
            '\r' => {}
            other => escaped.push(other),
        }
    }
    escaped
}

/// A subject. Values that a mail does not have are left out.
pub(crate) fn subject(text: &str, filling: &Filling, admin: &str) -> String {
    let mut subject = String::new();
    for piece in pieces(text) {
        match piece {
            Piece::Words(words) => subject.push_str(words),
            Piece::Value(key) => match text_for(key, filling) {
                Some(MailText::Plain(text) | MailText::Link(text)) => subject.push_str(text),
                Some(MailText::AdminPage(path)) => subject.push_str(&format!("{admin}{path}")),
                Some(MailText::Formatted(text)) => subject.push_str(&text.plain_text()),
                None => {}
            },
        }
    }
    // A line break would begin another header.
    let subject: String =
        subject.chars().map(|letter| if letter.is_control() { ' ' } else { letter }).collect();
    subject.trim().to_string()
}

/// A body as HTML. Values that a mail does not have are left out.
pub(crate) fn body(text: &RichText, filling: &Filling, admin: &str) -> String {
    let mut html = text.as_html().to_string();
    // Paragraphs cannot hold others, so what has some of its own takes their place.
    for (key, text) in filling {
        if let MailText::Formatted(text) = text {
            html = html.replace(&format!("<p>{{{{{key}}}}}</p>"), text.as_html());
        }
    }
    let link = |address: &str| format!("<a href=\"{0}\">{0}</a>", escape(address));
    let mut filled = String::with_capacity(html.len());
    for piece in pieces(&html) {
        match piece {
            Piece::Words(words) => filled.push_str(words),
            Piece::Value(key) => match text_for(key, filling) {
                Some(MailText::Plain(text)) => filled.push_str(&escape(text)),
                Some(MailText::Formatted(text)) => filled.push_str(&escape(&text.plain_text())),
                Some(MailText::Link(address)) => filled.push_str(&link(address)),
                Some(MailText::AdminPage(path)) => {
                    filled.push_str(&link(&format!("{admin}{path}")));
                }
                None => {}
            },
        }
    }
    filled.replace("src=\"media:", &format!("src=\"{admin}/api/media/file?reference=media:"))
}

/// The page that programs for mails show.
pub(crate) fn page(body: &str, locale: &str) -> String {
    format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"></head>\
         <body style=\"margin:0;padding:24px;font-family:sans-serif;font-size:15px;\
         line-height:1.6;color:#1a1a1a;word-break:keep-all;overflow-wrap:anywhere\">{body}</body></html>",
        escape(locale)
    )
}

/// The same without formatting, for programs that show no HTML.
pub(crate) fn plain(body: &str) -> String {
    let lines = ["</p>", "</h2>", "</h3>", "</li>", "</tr>", "<br>"]
        .iter()
        .fold(body.to_string(), |text, end| text.replace(end, &format!("{end}\n")));
    lines
        .lines()
        .map(|line| RichText::from_html(line).plain_text())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use yeollin_plugin::WidgetText;

    use super::*;

    fn values() -> Vec<MailValue> {
        let value = |key, en, ko| {
            MailValue::new(key, WidgetText::new(en, ko), WidgetText::new("Example", "예시"))
        };
        vec![value("form-name", "Form name", "폼 이름"), value("link", "Response link", "응답 링크").needed()]
    }

    #[rstest]
    #[case::korean("{{폼 이름}}에 새 응답", Ok("{{form-name}}에 새 응답"))]
    #[case::english_name_in_a_korean_text("{{Form name}}에", Ok("{{form-name}}에"))]
    #[case::key("{{form-name}}", Ok("{{form-name}}"))]
    #[case::spaces_around("{{ 폼 이름 }}", Ok("{{form-name}}"))]
    #[case::space_of_the_editor("{{폼&nbsp;이름}} {{응답\u{a0}링크}}", Ok("{{form-name}} {{link}}"))]
    #[case::other_spacing("{{폼이름}}", Err("폼이름"))]
    #[case::two_unknown("{{이름}} {{폼 이름}} {{주소}}", Err("이름, 주소"))]
    #[case::formatted_in_part("{{<strong>폼</strong> 이름}}", Ok("{{form-name}}"))]
    #[case::formatted_up_to_its_middle("<strong>{{폼 </strong>이름}} 안내", Ok("<strong>{{form-name}}</strong> 안내"))]
    #[case::open("{{폼 이름", Err("폼 이름"))]
    #[case::brace_missing("{{폼 이름}</p><p>{{응답 링크}}", Err("폼 이름"))]
    #[case::none("새 응답 {1}", Ok("새 응답 {1}"))]
    fn names_become_keys(#[case] text: &str, #[case] expected: Result<&str, &str>) {
        let expected = expected
            .map(str::to_string)
            .map_err(|names| Mistake::Unknown(names.split(", ").map(str::to_string).collect()));
        assert_eq!(with_keys(text, &values()), expected);
    }

    #[rstest]
    #[case::there("<p>{{link}}</p>", Ok(()))]
    #[case::left_out("<p>{{form-name}}</p>", Err(Mistake::Missing(vec!["link"])))]
    fn a_body_has_what_it_needs(#[case] body: &str, #[case] expected: Result<(), Mistake>) {
        assert_eq!(check_needed(body, &values()), expected);
    }

    fn filling() -> Filling {
        let formatted = RichText::from_html("<p>첫째</p><p>둘째 &amp; 셋째</p>");
        [
            ("form-name", MailText::Plain("문의 <b>\r\nBcc: x@example.com".to_string())),
            ("link", MailText::AdminPage("/forms/submissions?form=1&response=2".to_string())),
            ("answer", MailText::Formatted(formatted)),
        ]
        .map(|(key, text)| (key.to_string(), text))
        .into()
    }

    #[rstest]
    #[case::one_line("[{{form-name}}]", "[문의 <b>  Bcc: x@example.com]")]
    #[case::unknown("{{gone}} 안내", "안내")]
    #[case::formatted("{{answer}}", "첫째 둘째 & 셋째")]
    fn a_subject_stays_one_header(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(subject(text, &filling(), "https://cms.example.com"), expected);
    }

    #[rstest]
    #[case::escaped("<p>{{form-name}}</p>", "<p>문의 &lt;b&gt;<br>Bcc: x@example.com</p>")]
    #[case::admin_page(
        "<p>{{link}}</p>",
        "<p><a href=\"https://cms.example.com/forms/submissions?form=1&amp;response=2\">https://cms.example.com/forms/submissions?form=1&amp;response=2</a></p>"
    )]
    #[case::paragraphs_of_its_own("<p>답변</p><p>{{answer}}</p>", "<p>답변</p><p>첫째</p><p>둘째 &amp; 셋째</p>")]
    #[case::within_a_line("<p>답변: {{answer}}</p>", "<p>답변: 첫째 둘째 &amp; 셋째</p>")]
    fn a_body_is_safe_html(#[case] text: &str, #[case] expected: &str) {
        let text = RichText::from_html(text);
        assert_eq!(body(&text, &filling(), "https://cms.example.com"), expected);
    }

    #[test]
    fn plain_text_keeps_its_lines() {
        let html = "<p>새 응답이 들어왔습니다.</p><ul><li>하나</li><li>둘</li></ul><p>a &lt; b<br>끝</p>";
        assert_eq!(plain(html), "새 응답이 들어왔습니다.\n하나\n둘\na < b\n끝");
    }
}
