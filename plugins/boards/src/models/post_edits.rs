use sea_orm::entity::prelude::*;

/// Changes to a post on the site that somebody has yet to approve. Its texts are in a copy of the content entry
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "boards_post_edits")]
pub struct Model {
    /// The content entry of the post
    #[sea_orm(primary_key)]
    pub entry_id: String,
    pub category_id: Option<String>,
    #[sea_orm(default_value = false)]
    pub pinned: bool,
    pub publish_at: Option<DateTimeWithTimeZone>,
    pub ends_on: Option<Date>,
    /// IDs of all files, in the order in which people see them
    pub attachments: Json,
    #[sea_orm(default_value = 0)]
    pub options_edit: i32,
    pub options_edited_at: Option<DateTimeWithTimeZone>,
    pub options_edited_by: Option<String>,
}

vespera::schema_type!(Schema from Model, name = "PostEditsSchema");
impl ActiveModelBehavior for ActiveModel {}
