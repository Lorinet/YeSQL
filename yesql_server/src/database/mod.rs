pub mod data_store;

use crate::script::dismangler;
use anyhow::anyhow;
use lazy_static::lazy_static;
use mongodb::bson::DateTime;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use crate::database::data_store::DATA_FOLDER;

type Index = u64;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Database {
    pub id: Index,
    pub name: String,
    pub tables: Vec<Table>,
}

impl Database {
    pub fn reload(&mut self) -> anyhow::Result<()> {
        let file = DATA_FOLDER.join(self.name.to_string() + ".ysd");
        let buffer = fs::read(&file)?;
        *self = serde_json::from_slice(&buffer)?;
        Ok(())
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let file = DATA_FOLDER.join(self.name.to_string() + ".ysd");
        fs::write(&file, serde_json::to_vec(&self)?)?;
        Ok(())
    }

    pub fn get_table(&mut self, name: &str) -> anyhow::Result<&Table> {
        self.reload()?;
        if let Some(table) = self.tables.iter().find(|t| t.name == name) {
            Ok(table)
        } else {
            Err(anyhow!("Table {} not found", name))
        }
    }

    pub fn create_table(&mut self, table: Table) -> anyhow::Result<()> {
        self.tables.push(table);
        self.save()?;
        Ok(())
    }

    pub fn delete_table(&mut self, name: &str) -> anyhow::Result<()> {
        self.reload()?;
        self.tables.retain(|t| t.name != name);
        self.save()?;
        Ok(())
    }

    
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Table {
    pub id: Index,
    pub name: String,
    pub primary_key: Option<Index>,
    pub columns: Vec<Column>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Column {
    pub id: Index,
    pub name: String,
    pub data_type: Data,
    pub nullable: bool,
    pub foreign_key: Option<Index>,
}

#[derive(Serialize, Deserialize, PartialEq, Clone, Debug)]
pub enum Data {
    String(Option<String>),
    Integer(Option<i64>),
    Float(Option<f64>),
    Boolean(Option<bool>),
    DateTime(Option<DateTime>),
    Array {
        prototype: Box<Data>,
        value: Option<Vec<Box<Data>>>,
    },
}

impl TryFrom<&str> for Data {
    type Error = dismangler::SyntaxErrorKind;
    fn try_from(value: &str) -> Result<Self, dismangler::SyntaxErrorKind> {
        match value {
            "string" => Ok(Data::String(None)),
            "integer" => Ok(Data::Integer(None)),
            "float" => Ok(Data::Float(None)),
            "boolean" => Ok(Data::Boolean(None)),
            "datetime" => Ok(Data::DateTime(None)),
            "string()" => Ok(Data::Array {
                prototype: Box::new(Data::String(None)),
                value: None,
            }),
            "integer()" => Ok(Data::Array {
                prototype: Box::new(Data::Integer(None)),
                value: None,
            }),
            "float()" => Ok(Data::Array {
                prototype: Box::new(Data::Float(None)),
                value: None,
            }),
            "boolean()" => Ok(Data::Array {
                prototype: Box::new(Data::Boolean(None)),
                value: None,
            }),
            "datetime()" => Ok(Data::Array {
                prototype: Box::new(Data::DateTime(None)),
                value: None,
            }),
            _ => Err(dismangler::SyntaxErrorKind::InvalidTerm),
        }
    }
}

impl Data {
    /// Tries to cast the value to the type of the reference, returns None if it fails
    pub fn try_cast(reference: &Data, value: &Data) -> Option<Data> {
        match reference {
            Self::String(_) => Some(Self::String(value.as_string())),
            Self::Integer(_) => value.as_i64().map(|val| Self::Integer(Some(val))),
            Self::Float(_) => value.as_f64().map(|val| Self::Float(Some(val))),
            Self::Boolean(_) => value.as_bool().map(|val| Self::Boolean(Some(val))),
            Self::DateTime(_) => value.as_date_time().map(|val| Self::DateTime(Some(val))),
            Self::Array {
                prototype: to_prototype,
                value: to_value,
            } => {
                if let Data::Array {
                    prototype: from_prototype,
                    value: from_value,
                } = value
                {
                    if let Some(_) = Self::try_cast(to_prototype, from_prototype) {
                        Some(Self::Array {
                            prototype: to_prototype.clone(),
                            value: from_value.clone().map(|vec| {
                                vec.clone()
                                    .iter()
                                    .map(|bx| {
                                        Box::new(Self::try_cast(to_prototype, bx.as_ref()).unwrap())
                                    })
                                    .collect()
                            }),
                        })
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        }
    }

    /// Casts value to string
    pub fn as_string(&self) -> Option<String> {
        match self {
            Data::String(str) => str.clone(),
            Data::Integer(int) => int.map(|a| a.to_string()),
            Data::Float(flt) => flt.map(|a| a.to_string()),
            Data::Boolean(bool) => bool.map(|a| a.to_string()),
            Data::DateTime(dtm) => dtm.map(|a| a.to_string()),
            Data::Array { value, .. } => Some(format!("{:?}", value.as_ref().unwrap())),
        }
    }

    /// Tries to cast value to bool, returns None if fails
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Data::String(str) => str.clone().map(|a| a.parse::<bool>().ok()).flatten(),
            Data::Integer(int) => int.map(|a| a != 0),
            Data::Float(flt) => flt.map(|a| a != 0.0),
            Data::Boolean(bool) => bool.clone(),
            Data::DateTime(_) => None,
            Data::Array { value, .. } => None,
        }
    }

    /// Tries to cast value to i64, returns None if fails
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Data::String(str) => str.clone().map(|a| a.parse::<i64>().ok()).flatten(),
            Data::Integer(int) => int.clone(),
            Data::Float(flt) => flt.map(|a| a as i64),
            Data::Boolean(bool) => bool.map(|a| if a { 1 } else { 0 }),
            Data::DateTime(dtm) => dtm.map(|a| a.timestamp_millis()),
            Data::Array { value, .. } => None,
        }
    }

    /// Tries to cast value to f64, returns None if fails
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Data::String(str) => str.clone().map(|a| a.parse::<f64>().ok()).flatten(),
            Data::Integer(int) => int.map(|a| f64::from(a as i32)),
            Data::Float(flt) => flt.clone(),
            Data::Boolean(bool) => bool.map(|a| if a { 1.0 } else { 0.0 }),
            Data::DateTime(dtm) => dtm.map(|a| f64::from(a.timestamp_millis() as i32)),
            Data::Array { value, .. } => None,
        }
    }

    /// Tries to cast value to datetime, returns None if fails
    pub fn as_date_time(&self) -> Option<DateTime> {
        match self {
            Data::String(str) => str
                .clone()
                .map(|a| DateTime::parse_rfc3339_str(a.as_str()).ok())
                .flatten(),
            Data::Integer(int) => int.map(|a| DateTime::from_millis(a)),
            Data::Float(flt) => flt.map(|a| DateTime::from_millis(a as i64)),
            Data::Boolean(bool) => None,
            Data::DateTime(dtm) => dtm.clone(),
            Data::Array { value, .. } => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Variable {
    pub name: String,
    pub data: Data,
    pub nullable: bool,
}
