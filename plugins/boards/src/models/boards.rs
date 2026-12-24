use sea_orm::entity::prelude::*;

/// Boards that administrators make, with what their posts can have
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "boards_boards")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: String,
    #[sea_orm(unique)]
    pub slug: String,
    /// By language
    pub names: Json,
    /// Place in the menu
    #[sea_orm(indexed, default_value = 0)]
    pub position: i32,
    #[sea_orm(default_value = true)]
    pub in_menu: bool,
    /// Whether the public API has it
    #[sea_orm(default_value = true)]
    pub public: bool,
    #[sea_orm(default_value = false)]
    pub categories_enabled: bool,
    #[sea_orm(default_value = true)]
    pub attachments_enabled: bool,
    #[sea_orm(default_value = 20)]
    pub attachment_max_mb: i32,
    #[sea_orm(default_value = true)]
    pub pinning_enabled: bool,
    #[sea_orm(default_value = false)]
    pub periods_enabled: bool,
    #[sea_orm(default_value = false)]
    pub approval_enabled: bool,
    pub created_by: String,
    #[sea_orm(default_value = "NOW()")]
    pub created_at: DateTimeWithTimeZone,
    #[sea_orm(default_value = "NOW()")]
    pub updated_at: DateTimeWithTimeZone,
}

// Index definitions (SeaORM uses Statement builders externally)
// (unnamed) on [position]
vespera::schema_type!(Schema from Model, name = "BoardsSchema");
impl ActiveModelBehavior for ActiveModel {}
