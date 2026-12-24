//! What this plugin offers for the dashboard.

use sea_orm::{ColumnTrait, EntityTrait, QuerySelect};
use yeollin_plugin::{
    yeollin_core::{trash_size, Trash},
    NumberData, Widget, WidgetContext, WidgetText,
};

use crate::{models::asset, PLUGIN_NAME};

pub(crate) fn usage() -> Widget {
    Widget::number(
        "usage",
        WidgetText::new("Media storage", "미디어 사용량"),
        "/media",
        |WidgetContext { db, trash, .. }| async move {
            let bytes: Option<i64> = asset::Entity::find()
                .select_only()
                .column_as(asset::Column::SizeBytes.sum(), "bytes")
                .into_tuple::<Option<i64>>()
                .one(&db)
                .await?
                .flatten();
            // Files in the trash take up space until they are gone for good.
            let discarded = trash_size(&db, PLUGIN_NAME).await?;
            let (value, unit) = readable(bytes.unwrap_or(0) + discarded);
            Ok(NumberData {
                value,
                unit: WidgetText::new(unit, unit),
                note: in_trash(discarded, trash),
            })
        },
    )
}

/// Why the number is larger than the total of the media library.
///
/// An application that used to have a trash keeps what is in there until its time is
/// over, but has no page that would make sense of the word.
fn in_trash(bytes: i64, trash: Trash) -> Option<WidgetText> {
    if bytes == 0 || trash == Trash::Skipped {
        return None;
    }
    let (value, unit) = readable(bytes);
    Some(WidgetText::new(
        format!("Includes {value} {unit} in the trash"),
        format!("휴지통 {value}{unit} 포함"),
    ))
}

/// Size in the largest unit that keeps it at 1 or more, with one decimal.
fn readable(bytes: i64) -> (f64, &'static str) {
    if bytes == 0 {
        return (0.0, "GB");
    }
    let mut value = bytes as f64;
    let mut unit = "B";
    for larger in ["KB", "MB", "GB", "TB"] {
        if value < 1024.0 {
            break;
        }
        value /= 1024.0;
        unit = larger;
    }
    ((value * 10.0).round() / 10.0, unit)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::kept(125_829_120, Trash::Kept, Some(("휴지통 120MB 포함", "Includes 120 MB in the trash")))]
    #[case::nothing_in_there(0, Trash::Kept, None)]
    #[case::no_trash_any_more(125_829_120, Trash::Skipped, None)]
    fn the_trash_is_told_apart(
        #[case] bytes: i64,
        #[case] trash: Trash,
        #[case] told: Option<(&str, &str)>,
    ) {
        let note = in_trash(bytes, trash);
        assert_eq!(note.as_ref().map(|note| (note.ko.as_str(), note.en.as_str())), told);
    }

    #[test]
    fn sizes_use_the_unit_a_person_would() {
        assert_eq!(readable(0), (0.0, "GB"));
        assert_eq!(readable(1023), (1023.0, "B"));
        assert_eq!(readable(1536), (1.5, "KB"));
        assert_eq!(readable(1_288_490_189), (1.2, "GB"));
    }
}
