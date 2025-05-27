use serde::{Deserialize, Serialize};
use crate::engine::data::{Variable, ID};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Table {
    pub name: String,
    pub index_to: Option<String>,
    pub primary_key: Option<ID>,
    pub columns: Vec<Column>,
    pub indexes: Vec<String>,
}

impl Table {}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Column {
    pub id: ID,
    pub signature: Variable,
}
