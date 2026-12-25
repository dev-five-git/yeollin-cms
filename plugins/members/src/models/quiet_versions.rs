use sea_orm::entity::prelude::*;

/// Versions of policies that nobody has to agree to again
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_quiet_versions")]
pub struct Model {
    /// The number can go to another version if this one is deleted
    #[sea_orm(primary_key, auto_increment = false)]
    pub version_id: String,
}

impl ActiveModelBehavior for ActiveModel {}
