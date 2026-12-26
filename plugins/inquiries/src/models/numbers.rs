use sea_orm::entity::prelude::*;

/// The last number that an inquiry got, also if that one is gone
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "inquiries_numbers")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: String,
    pub last: i32,
}

vespera::schema_type!(Schema from Model, name = "NumbersSchema");
impl ActiveModelBehavior for ActiveModel {}
