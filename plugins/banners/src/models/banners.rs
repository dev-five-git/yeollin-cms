use sea_orm::entity::prelude::*;

/// What a banner has besides its content
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "banners_banners")]
pub struct Model {
    /// The content entry with its images and links
    #[sea_orm(primary_key)]
    pub entry_id: String,
    #[sea_orm(indexed)]
    pub position_id: String,
    /// Order in the position. New ones go to the top, so it can be negative
    #[sea_orm(default_value = 0)]
    pub place: i32,
    /// First day on the site
    pub starts_on: Date,
    /// Last day on the site. Null if it stays
    pub ends_on: Option<Date>,
    /// Since when it does not show, whatever its days are
    pub stopped_at: Option<DateTimeWithTimeZone>,
    pub stopped_by: Option<String>,
    /// Whether it does not show because it came back from the trash
    #[sea_orm(default_value = false)]
    pub restored: bool,
    /// Whether others were told that visitors can see it
    #[sea_orm(default_value = false)]
    pub seen: bool,
    /// Goes up when someone changes the position or the days
    #[sea_orm(default_value = 0)]
    pub options_edit: i32,
    pub options_edited_at: Option<DateTimeWithTimeZone>,
    pub options_edited_by: Option<String>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [position_id]
vespera::schema_type!(Schema from Model, name = "BannersSchema");
impl ActiveModelBehavior for ActiveModel {}
