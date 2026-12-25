//! Policies without their text, for plugins that ask people to agree to them.

use sea_orm::DatabaseConnection;
use yeollin_plugin::{
    names::{read, Names},
    yeollin_core::Images,
    EventBus, PluginResult,
};

use crate::{
    kind::{all_kinds, Versions},
    models::versions,
    start::catch_up,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionOutline {
    pub id: String,
    /// Another version can get it if this one is deleted before its day.
    pub number: i32,
}

impl From<&versions::Model> for VersionOutline {
    fn from(own: &versions::Model) -> Self {
        Self { id: own.entry_id.clone(), number: own.number }
    }
}

/// A kind of policy with its versions.
#[derive(Clone, Debug)]
pub struct PolicyOutline {
    pub kind_id: String,
    pub slug: String,
    pub names: Names,
    /// The one that has not taken effect yet.
    pub next: Option<VersionOutline>,
    /// Those that nobody can change anymore, the one in force first.
    pub started: Vec<VersionOutline>,
}

/// Every kind, in the order of the list, as of today.
pub async fn policy_outlines(
    db: &DatabaseConnection,
    events: &EventBus,
    images: Images,
) -> PluginResult<Vec<PolicyOutline>> {
    catch_up(db, events, images).await?;
    let mut found = vec![];
    for kind in all_kinds(db).await? {
        let versions = Versions::load(db, &kind.id).await?;
        found.push(PolicyOutline {
            names: read(&kind.names)?,
            next: versions.next.as_ref().map(VersionOutline::from),
            started: versions.started().map(VersionOutline::from).collect(),
            kind_id: kind.id,
            slug: kind.slug,
        });
    }
    Ok(found)
}
