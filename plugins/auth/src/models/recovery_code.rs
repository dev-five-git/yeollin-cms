use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Unused recovery codes. A row is deleted when its code is spent.
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "auth_recovery_codes")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    #[sea_orm(indexed)]
    pub user_id: i32,
    pub code_hash: String,
}

impl ActiveModelBehavior for ActiveModel {}
