//! What the settings have to know about the consent, which only super administrators change.

use std::collections::BTreeMap;

use axum::{Extension, Json};
use sea_orm::DatabaseConnection;
use serde::Serialize;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{ContentLanguages, Period},
    Authorize, CurrentUser, PluginError,
};

use crate::{settings::Consent, state::period};

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct FirstConsentsResponse {
    /// For how many months inquiries stay once they are done. Nothing if until someone deletes
    /// them.
    pub months: Option<u32>,
    /// The text of each language until someone writes another one, by its code.
    pub first: BTreeMap<String, Consent>,
}

/// What visitors agree to until someone writes another text, and what every text has to say.
#[vespera::route(get, tags = ["inquiries"])]
pub async fn first_consents(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<FirstConsentsResponse>, PluginError> {
    current.require_role("admin")?;
    let (languages, period) = (ContentLanguages::load(&db).await?, period(&db).await?);
    let others = languages.others.iter().map(|own| &own.code);
    Ok(Json(FirstConsentsResponse {
        months: match period {
            Period::Months(months) => Some(months),
            Period::Endless => None,
        },
        first: std::iter::once(&languages.default)
            .chain(others)
            .map(|code| (code.clone(), Consent::first(code, period)))
            .collect(),
    }))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::routes::tests::Site;

    #[rstest]
    #[case::super_administrator("admin", true)]
    #[case::administrator("user", false)]
    #[tokio::test]
    async fn the_first_text_has_the_period(#[case] role: &str, #[case] allowed: bool) {
        let site = Site::new().await;
        let who = CurrentUser { sub: "kim".to_string(), role: Some(role.to_string()), data: None };
        let answer = first_consents(Extension(site.db().clone()), Extension(who)).await;
        let Ok(Json(answer)) = answer else { return assert!(!allowed) };
        assert!(allowed && answer.months == Some(36));
        assert!(answer.first["ko"].details.contains("처리를 마친 날부터 3년"), "{answer:?}");
    }
}
