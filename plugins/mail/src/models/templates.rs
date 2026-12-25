use sea_orm::entity::prelude::*;

/// Which content entry has the text of a template
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "mail_templates")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub entry_id: String,
    /// As the plugin that sends it calls it
    #[sea_orm(unique)]
    pub name: String,
}

vespera::schema_type!(Schema from Model, name = "TemplatesSchema");
impl ActiveModelBehavior for ActiveModel {}
