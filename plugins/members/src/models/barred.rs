use sea_orm::entity::prelude::*;

/// Who cannot join again for a while, as values that tell nothing
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_barred")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub digest: String,
    /// The same random one for every value of a person, to let them all go at once
    #[sea_orm(indexed)]
    pub person: String,
    #[sea_orm(indexed)]
    pub until: DateTimeWithTimeZone,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [person]
// (unnamed) on [until]
impl ActiveModelBehavior for ActiveModel {}
