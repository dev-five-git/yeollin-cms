use sea_orm::entity::prelude::*;

/// The server that sends the mails, in one row
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "mail_servers")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    /// Empty for the name of the site
    pub from_name: String,
    pub from_address: String,
    /// Empty for the address of the sender
    pub reply_to: String,
    /// Where links to the admin lead
    pub admin_url: String,
    pub host: String,
    pub port: i32,
    pub security: String,
    /// Empty to connect without an account
    pub username: String,
    pub password: String,
    #[sea_orm(default_value = "NOW()")]
    pub updated_at: DateTimeWithTimeZone,
    pub updated_by: String,
}

vespera::schema_type!(Schema from Model, name = "ServersSchema");
impl ActiveModelBehavior for ActiveModel {}
