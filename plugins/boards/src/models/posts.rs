use sea_orm::entity::prelude::*;

/// What a post has besides its content
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "boards_posts")]
pub struct Model {
    /// How the site finds it. Never used again
    #[sea_orm(primary_key)]
    pub number: i32,
    /// The content entry with its texts
    #[sea_orm(unique)]
    pub entry_id: String,
    #[sea_orm(indexed)]
    pub board_id: String,
    #[sea_orm(indexed)]
    pub category_id: Option<String>,
    #[sea_orm(default_value = false)]
    pub pinned: bool,
    /// When to publish it, instead of at once
    pub publish_at: Option<DateTimeWithTimeZone>,
    /// Last day on the site
    pub ends_on: Option<Date>,
    /// Whether others were told that visitors can see it
    #[sea_orm(default_value = false)]
    pub seen: bool,
    /// Goes up when someone changes the category or the pin
    #[sea_orm(default_value = 0)]
    pub options_edit: i32,
    pub options_edited_at: Option<DateTimeWithTimeZone>,
    pub options_edited_by: Option<String>,
    /// requested or rejected. Null while it waits for nobody
    #[sea_orm(indexed)]
    pub review: Option<String>,
    pub review_requested_by: Option<String>,
    pub review_requested_at: Option<DateTimeWithTimeZone>,
    /// Who rejected it
    pub review_decided_by: Option<String>,
    pub review_decided_at: Option<DateTimeWithTimeZone>,
    /// Why it was rejected
    pub review_reason: Option<String>,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [board_id]
// (unnamed) on [category_id]
// (unnamed) on [review]
vespera::schema_type!(Schema from Model, name = "PostsSchema");
impl ActiveModelBehavior for ActiveModel {}
