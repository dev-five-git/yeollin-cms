//! Lists that administrators put in order one step at a time.

use crate::SettingChange;

/// Where something goes that moves one place up or down. Nothing if it cannot.
pub fn neighbor(place: usize, up: bool, count: usize) -> Option<usize> {
    let to = if up { place.checked_sub(1)? } else { place + 1 };
    (to < count).then_some(to)
}

/// For the activity log, where people count the places from one.
pub fn moved(from: usize, to: usize) -> Vec<SettingChange> {
    vec![SettingChange {
        key: "place".to_string(),
        before: (from + 1).into(),
        after: (to + 1).into(),
    }]
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::neighbor;

    #[rstest]
    #[case(0, true, None)]
    #[case(1, true, Some(0))]
    #[case(1, false, Some(2))]
    #[case(2, false, None)]
    fn moves_by_one(#[case] place: usize, #[case] up: bool, #[case] expected: Option<usize>) {
        assert_eq!(neighbor(place, up, 3), expected);
    }
}
