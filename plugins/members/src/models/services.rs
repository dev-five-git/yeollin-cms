use sea_orm::entity::prelude::*;

/// The site at other services that members sign in with
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, serde::Serialize, serde::Deserialize)]
#[sea_orm(table_name = "members_services")]
pub struct Model {
    /// kakao, naver, google, or apple
    #[sea_orm(primary_key, auto_increment = false)]
    pub service: String,
    pub client_id: String,
    /// Only for Apple
    pub team_id: Option<String>,
    /// Only for Apple
    pub key_id: Option<String>,
    /// Encrypted. The private key for Apple
    pub secret: String,
    /// Address of this server, as the service knows it
    pub origin: String,
    #[sea_orm(default_value = "NOW()")]
    pub saved_at: DateTimeWithTimeZone,
    pub saved_by: String,
}

impl ActiveModelBehavior for ActiveModel {}
