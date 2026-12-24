//! Formatted text that is safe to put on a page.

use std::{borrow::Cow, collections::HashMap, sync::LazyLock};

use ammonia::{Builder, UrlRelative};
use serde::{Deserialize, Deserializer, Serialize};
use vespera::Schema;

/// Reference to a file of the media library, as `src` of an image.
const MEDIA_PREFIX: &str = "media:";
const LINK_SCHEMES: [&str; 4] = ["https:", "http:", "mailto:", "tel:"];

/// Formatted text of the editor. It only ever holds HTML that passed the filter,
/// whatever it was made from. It is empty if there is nothing to see.
///
/// A plain string also reads as one: its characters stay as they are, and its
/// line breaks are kept. Fields that used to be a `String` can change their type
/// without a migration.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Schema)]
pub struct RichText {
    /// Allowed are `p`, `br`, `h2`, `h3`, `strong`, `em`, `u`, `ul`, `ol`,
    /// `li`, `blockquote`, `a`, `img`, and tables. Images refer to the media
    /// library with `media:` and an ID.
    html: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RichTextInput {
    Plain(String),
    Formatted { html: String },
}

// Written out, because everything that arrives has to pass the filter.
impl<'de> Deserialize<'de> for RichText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match RichTextInput::deserialize(deserializer)? {
            RichTextInput::Plain(text) => Self::from_plain(&text),
            RichTextInput::Formatted { html } => Self::from_html(&html),
        })
    }
}

impl RichText {
    /// Keep what is allowed and drop the rest.
    pub fn from_html(html: &str) -> Self {
        let html = without_broken_images(&FILTER.clean(html).to_string());
        let seen = pieces(&html).any(|piece| match piece {
            Piece::Text(text) => !decode(text).trim().is_empty(),
            Piece::Tag(tag) => matches!(tag_name(tag), "img" | "table"),
        });
        Self {
            html: if seen { html } else { String::new() },
        }
    }

    /// Every character as it is. A blank line starts a new paragraph.
    pub fn from_plain(text: &str) -> Self {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let html: String = text
            .trim_matches('\n')
            .split("\n\n")
            .map(|paragraph| {
                let lines: Vec<_> = paragraph.split('\n').map(escape).collect();
                format!("<p>{}</p>", lines.join("<br>"))
            })
            .collect();
        Self::from_html(&html)
    }

    pub fn as_html(&self) -> &str {
        &self.html
    }

    /// No text, image, or table.
    pub fn is_empty(&self) -> bool {
        self.html.is_empty()
    }

    /// The same text without its images. It is empty if there was nothing else.
    pub fn without_images(&self) -> Self {
        Self::from_html(
            &pieces(&self.html)
                .filter_map(|piece| match piece {
                    Piece::Tag(tag) if tag_name(tag) == "img" => None,
                    Piece::Tag(tag) => Some(tag),
                    Piece::Text(text) => Some(text),
                })
                .collect::<String>(),
        )
    }

    /// The words without formatting, for search and previews.
    pub fn plain_text(&self) -> String {
        let mut words = String::new();
        for piece in pieces(&self.html) {
            match piece {
                Piece::Text(text) => words.push_str(&decode(text)),
                Piece::Tag(tag) => match tag_name(tag) {
                    // Inline tags do not separate words.
                    "strong" | "em" | "u" | "a" => {}
                    "img" => {
                        words.push(' ');
                        words.push_str(&attribute(tag, "alt").unwrap_or_default());
                        words.push(' ');
                    }
                    _ => words.push(' '),
                },
            }
        }
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// References of the images, such as `media:0123…`, each one once.
    pub fn media(&self) -> Vec<String> {
        let mut found = Vec::new();
        for piece in pieces(&self.html) {
            if let Piece::Tag(tag) = piece {
                if tag_name(tag) != "img" {
                    continue;
                }
                if let Some(source) = attribute(tag, "src") {
                    if !found.contains(&source) {
                        found.push(source);
                    }
                }
            }
        }
        found
    }
}

static FILTER: LazyLock<Builder<'static>> = LazyLock::new(|| {
    let mut filter = Builder::empty();
    filter
        .add_tags([
            "p", "br", "h2", "h3", "strong", "em", "u", "ul", "ol", "li", "blockquote", "a",
            "img", "table", "thead", "tbody", "tr", "th", "td",
        ])
        .add_clean_content_tags(["script", "style"])
        .tag_attributes(HashMap::from([
            ("a", ["href", "target"].into()),
            ("img", ["src", "alt"].into()),
            ("ol", ["start"].into()),
            ("td", ["colspan", "rowspan"].into()),
            ("th", ["colspan", "rowspan", "scope"].into()),
        ]))
        .url_schemes(["https", "http", "mailto", "tel", "media"].into())
        .url_relative(UrlRelative::PassThrough)
        // A new window must not reach back into the page that opened it.
        .link_rel(Some("noopener noreferrer"))
        .attribute_filter(|tag, name, value| {
            let allowed = match (tag, name) {
                ("a", "href") => is_link(value),
                ("a", "target") => value == "_blank",
                ("img", "src") => is_media_reference(value),
                ("td" | "th", "colspan" | "rowspan") | ("ol", "start") => is_number(value),
                ("th", "scope") => matches!(value, "col" | "row"),
                _ => true,
            };
            allowed.then_some(Cow::Borrowed(value))
        });
    filter
});

/// Whether a link may lead there: a page of the site such as `/news`, another site, or someone
/// to write to or to call.
pub fn is_link(address: &str) -> bool {
    let lower = address.to_ascii_lowercase();
    LINK_SCHEMES.iter().any(|scheme| lower.starts_with(scheme))
        // Browsers read `//` and `/\` as the start of another site.
        || (address.starts_with('/') && !address.starts_with("//") && !address.starts_with("/\\"))
}

/// Whether it names a file of the media library, such as `media:0123…`.
pub fn is_media_reference(source: &str) -> bool {
    source.strip_prefix(MEDIA_PREFIX).is_some_and(|id| {
        id.len() == 32
            && id
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

fn is_number(value: &str) -> bool {
    value
        .parse::<u16>()
        .is_ok_and(|number| (1..=1000).contains(&number))
}

/// Images that lost their source would only leave a gap.
fn without_broken_images(html: &str) -> String {
    pieces(html)
        .filter_map(|piece| match piece {
            Piece::Tag(tag) if tag_name(tag) == "img" && attribute(tag, "src").is_none() => None,
            Piece::Tag(tag) => Some(tag),
            Piece::Text(text) => Some(text),
        })
        .collect()
}

enum Piece<'a> {
    /// With its brackets.
    Tag(&'a str),
    /// With its entities.
    Text(&'a str),
}

/// Splits HTML that the filter has written, which is always well-formed.
fn pieces(html: &str) -> impl Iterator<Item = Piece<'_>> {
    let mut rest = html;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        if !rest.starts_with('<') {
            let end = rest.find('<').unwrap_or(rest.len());
            let (text, after) = rest.split_at(end);
            rest = after;
            return Some(Piece::Text(text));
        }
        // A bracket inside an attribute does not end the tag.
        let mut quoted = false;
        let end = rest
            .char_indices()
            .find_map(|(index, letter)| {
                if letter == '"' {
                    quoted = !quoted;
                }
                (letter == '>' && !quoted).then_some(index + 1)
            })
            .unwrap_or(rest.len());
        let (tag, after) = rest.split_at(end);
        rest = after;
        Some(Piece::Tag(tag))
    })
}

fn tag_name(tag: &str) -> &str {
    tag.trim_start_matches(['<', '/'])
        .split([' ', '>', '/'])
        .next()
        .unwrap_or_default()
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let value = &tag[start..];
    Some(decode(&value[..value.find('"')?]))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The entities that the filter writes.
fn decode(text: &str) -> String {
    text.replace("&nbsp;", "\u{a0}")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    const IMAGE: &str = "media:0123456789abcdef0123456789abcdef";

    #[rstest]
    #[case::formatting("<h2>A</h2><p><strong>b</strong> <em>c</em><br>d</p>")]
    #[case::lists("<ul><li><p>a</p></li></ul><ol start=\"3\"><li>b</li></ol>")]
    #[case::merged_cells(
        "<table><tbody><tr><th colspan=\"2\" scope=\"col\">a</th></tr><tr><td rowspan=\"2\">b</td><td>c</td></tr></tbody></table>"
    )]
    fn keeps_what_the_editor_offers(#[case] html: &str) {
        assert_eq!(RichText::from_html(html).as_html(), html);
    }

    #[rstest]
    #[case::script("<p>a</p><script>alert(1)</script>", "<p>a</p>")]
    #[case::handler("<p onclick=\"x()\">a</p>", "<p>a</p>")]
    #[case::style("<p style=\"color:red\" class=\"x\">a</p>", "<p>a</p>")]
    #[case::strike("<p><s>a</s></p>", "<p>a</p>")]
    #[case::font("<p><font face=\"x\">a</font></p>", "<p>a</p>")]
    #[case::frame("<iframe src=\"https://a.example\"></iframe><p>a</p>", "<p>a</p>")]
    #[case::outside_image("<p>a<img src=\"https://a.example/x.png\" alt=\"b\"></p>", "<p>a</p>")]
    #[case::inline_image("<p>a<img src=\"data:image/png;base64,AA\"></p>", "<p>a</p>")]
    #[case::huge_cell(
        "<table><tbody><tr><td colspan=\"99999\">a</td></tr></tbody></table>",
        "<table><tbody><tr><td>a</td></tr></tbody></table>"
    )]
    fn drops_the_rest(#[case] html: &str, #[case] expected: &str) {
        assert_eq!(RichText::from_html(html).as_html(), expected);
    }

    #[rstest]
    #[case::https("https://a.example/?a=1", true)]
    #[case::http("http://a.example", true)]
    #[case::mail("mailto:a@a.example", true)]
    #[case::phone("tel:+82212345678", true)]
    #[case::own_page("/about", true)]
    #[case::script("javascript:alert(1)", false)]
    #[case::hidden_script("java\nscript:alert(1)", false)]
    #[case::data("data:text/html,x", false)]
    #[case::other_site("//a.example", false)]
    #[case::other_site_backslash("/\\a.example", false)]
    #[case::relative("about", false)]
    #[case::media(IMAGE, false)]
    fn links_lead_only_to_allowed_addresses(#[case] address: &str, #[case] kept: bool) {
        let text = RichText::from_html(&format!("<p><a href=\"{address}\">a</a></p>"));
        assert_eq!(text.as_html().contains("href="), kept, "{}", text.as_html());
    }

    #[rstest]
    #[case::nothing("", true)]
    #[case::empty_paragraphs("<p></p><p><br></p>", true)]
    #[case::spaces("<p> &nbsp; </p>", true)]
    #[case::refused_image("<p><img src=\"https://a.example/x.png\"></p>", true)]
    #[case::word("<p>a</p>", false)]
    #[case::image(&format!("<p><img src=\"{IMAGE}\" alt=\"\"></p>"), false)]
    #[case::table("<table><tbody><tr><td></td></tr></tbody></table>", false)]
    fn knows_when_there_is_nothing_to_see(#[case] html: &str, #[case] empty: bool) {
        assert_eq!(RichText::from_html(html).is_empty(), empty);
    }

    #[rstest]
    #[case::lines("a\nb\r\nc", "<p>a<br>b<br>c</p>")]
    #[case::paragraphs("a\n\nb", "<p>a</p><p>b</p>")]
    #[case::extra_line("a\n\n\nb", "<p>a</p><p><br>b</p>")]
    #[case::tags("1 < 2 <b>&amp;</b>", "<p>1 &lt; 2 &lt;b&gt;&amp;amp;&lt;/b&gt;</p>")]
    #[case::blank(" \n ", "")]
    fn plain_text_keeps_its_characters_and_lines(#[case] text: &str, #[case] html: &str) {
        assert_eq!(RichText::from_plain(text).as_html(), html);
    }

    #[rstest]
    #[case::stored_before(json!("a < b"), "<p>a &lt; b</p>")]
    #[case::formatted(json!({ "html": "<h3>a</h3>" }), "<h3>a</h3>")]
    #[case::filtered(json!({ "html": "<p>a<script>b</script></p>" }), "<p>a</p>")]
    fn reads_both_forms(#[case] stored: serde_json::Value, #[case] html: &str) {
        let text: RichText = serde_json::from_value(stored).unwrap();
        assert_eq!(serde_json::to_value(text).unwrap(), json!({ "html": html }));
    }

    #[rstest]
    #[case::cells("<table><tbody><tr><td>a</td><td>b</td></tr></tbody></table>", "a b")]
    #[case::inside_a_word("<p>한<strong>글</strong></p><p>&lt;c&gt;</p>", "한글 <c>")]
    #[case::image(&format!("<p>a<img src=\"{IMAGE}\" alt=\"본관 &gt; 전경\">b</p>"), "a 본관 > 전경 b")]
    fn gives_the_words_without_formatting(#[case] html: &str, #[case] words: &str) {
        assert_eq!(RichText::from_html(html).plain_text(), words);
    }

    #[test]
    fn names_every_image_once() {
        let other = "media:ffffffffffffffffffffffffffffffff";
        let html = format!("<p><img src=\"{IMAGE}\"><img src=\"{other}\"><img src=\"{IMAGE}\"></p>");
        assert_eq!(RichText::from_html(&html).media(), [IMAGE, other]);
    }
}
