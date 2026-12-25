use sea_orm::entity::prelude::*;

/// Usernames that nobody can have again, as values that tell nothing
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_retired_usernames")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub digest: String,
    #[sea_orm(default_value = "NOW()")]
    pub retired_at: DateTimeWithTimeZone,
}

impl ActiveModelBehavior for ActiveModel {}
