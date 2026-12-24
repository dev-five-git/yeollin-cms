//! The part of a text that shows why it was found.

/// Letters of an excerpt, and how many of them come before what was found.
const LENGTH: usize = 100;
const BEFORE: usize = 30;

/// In small letters, one by one, so that a letter is the same wherever it stands.
pub fn lowercase(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// Some of the text around the first of the `words`, or its beginning if it has none.
/// The words have to be in [`lowercase`].
pub fn excerpt(text: &str, words: &[String]) -> String {
    let letters: Vec<char> = text.chars().collect();
    let found = words.iter().filter_map(|word| position(&letters, word)).min();

    let mut start = found.unwrap_or_default().saturating_sub(BEFORE);
    if start > 0 {
        // Not in the middle of a word, unless it is the one that was found.
        let next = letters[start - 1..].iter().position(|letter| letter.is_whitespace());
        start = next.map_or(start, |next| start + next).min(found.unwrap_or_default());
    }
    let mut end = letters.len().min(start + LENGTH);
    if end < letters.len() {
        let last = letters[start..=end].iter().rposition(|letter| letter.is_whitespace());
        end = last.filter(|last| *last > LENGTH / 2).map_or(end, |last| start + last);
    }

    let part: String = letters[start..end].iter().collect();
    let before = if start > 0 { "…" } else { "" };
    let after = if end < letters.len() { "…" } else { "" };
    format!("{before}{}{after}", part.trim())
}

fn position(letters: &[char], word: &str) -> Option<usize> {
    (0..letters.len()).find(|start| {
        let mut small = letters[*start..].iter().flat_map(|letter| letter.to_lowercase());
        word.chars().all(|letter| small.next() == Some(letter))
    })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::whole("시민 문화축제가 열립니다.", "축제", "시민 문화축제가 열립니다.")]
    #[case::capitals("The FESTIVAL opens", "festival", "The FESTIVAL opens")]
    #[case::nothing_in_it("짧은 글", "축제", "짧은 글")]
    #[case::empty("", "축제", "")]
    fn a_short_text_stays_whole(#[case] text: &str, #[case] word: &str, #[case] shown: &str) {
        assert_eq!(excerpt(text, &[lowercase(word)]), shown);
    }

    #[test]
    fn a_long_text_is_cut_between_words_around_what_was_found() {
        let text = format!("{}가을 문화축제 {}", "앞말 ".repeat(50), "뒷말 ".repeat(50));
        let shown = excerpt(&text, &["축제".to_string()]);
        assert!(shown.starts_with("…앞말 ") && shown.ends_with(" 뒷말…"), "{shown}");
        assert!(shown.contains("가을 문화축제"), "{shown}");
        assert!(shown.chars().count() <= LENGTH + 2, "{shown}");
    }

    #[test]
    fn a_long_text_without_spaces_still_shows_what_was_found() {
        let text = format!("{}축제{}", "가".repeat(200), "나".repeat(200));
        let shown = excerpt(&text, &["축제".to_string()]);
        assert!(shown.contains("축제"), "{shown}");
        assert!(shown.chars().count() <= LENGTH + 2, "{shown}");
    }

    #[test]
    fn a_text_without_the_words_shows_its_beginning() {
        let shown = excerpt(&"처음 부분 ".repeat(40), &["축제".to_string()]);
        assert!(shown.starts_with("처음 부분") && shown.ends_with('…'), "{shown}");
    }
}
