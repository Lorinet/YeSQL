pub mod data_store;

use crate::database::data_store::DATA_FOLDER;
use crate::script::dismangler;
use anyhow::anyhow;
use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;

type ID = u64;
type Row = Vec<Data>;

#[derive(Serialize, Deserialize, Debug)]
pub struct Database {
    id_handout: ID,
    #[serde(skip)]
    record_file: Option<canopydb::Database>,
    pub name: String,
    pub tables: Vec<Table>,
}

impl Database {
    pub fn new(path: &Path) -> anyhow::Result<Database> {
        let obj_path = path.join("dbo");
        if path.exists() {
            return Err(anyhow!("Database already exists"));
        }
        fs::create_dir_all(&obj_path)?;
        let db = Database {
            id_handout: 0,
            record_file: Some(canopydb::Database::new(&obj_path)?),
            name: path
                .file_name()
                .ok_or(anyhow!("Invalid database path"))?
                .to_str()
                .unwrap()
                .to_string(),
            tables: Vec::new(),
        };
        let tx = db.record_file.as_ref().unwrap().begin_write()?;
        {
            let tree = tx.get_or_create_tree("data".as_bytes())?;
        }
        tx.commit()?;
        db.record_file.as_ref().unwrap().sync()?;
        db.save()?;
        Ok(db)
    }

    pub fn load(path: &Path) -> anyhow::Result<Database> {
        let mut db = serde_json::from_slice::<Database>(&fs::read(
            &path
                .join(&path.file_name().ok_or(anyhow!("Database not found"))?)
                .with_added_extension("ysd"),
        )?)?;
        let obj_path = path.join("dbo");
        fs::create_dir_all(&obj_path)?;
        db.record_file = Some(canopydb::Database::new(&obj_path)?);
        Ok(db)
    }

    pub fn unload(self) -> anyhow::Result<()> {
        self.record_file.unwrap().sync()?;
        Ok(())
    }

    pub fn reload(&mut self) -> anyhow::Result<()> {
        let file = DATA_FOLDER
            .join(self.name.clone())
            .join(self.name.to_string() + ".ysd");
        let buffer = fs::read(&file)?;
        *self = serde_json::from_slice(&buffer)?;
        Ok(())
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let file = DATA_FOLDER
            .join(self.name.clone())
            .join(self.name.to_string() + ".ysd");
        fs::write(&file, serde_json::to_vec(&self)?)?;
        Ok(())
    }

    pub fn get_table(&mut self, name: &str) -> anyhow::Result<&Table> {
        //self.reload()?;
        if let Some(table) = self.tables.iter().find(|t| t.name == name) {
            Ok(table)
        } else {
            Err(anyhow!("Table {} not found", name))
        }
    }

    pub fn create_table(&mut self, table: Table) -> anyhow::Result<()> {
        if self.tables.iter().find(|t| t.name == table.name).is_some() {
            return Err(anyhow!("Table {} already exists", table.name));
        }
        self.tables.push(table.clone());
        let tx = self.record_file.as_ref().unwrap().begin_write()?;
        {
            let tree =
                tx.get_or_create_tree((String::from("table_") + table.name.as_str()).as_bytes())?;
        }
        tx.commit()?;
        self.record_file.as_ref().unwrap().sync()?;
        self.save()?;
        Ok(())
    }

    pub fn delete_table(&mut self, name: &str) -> anyhow::Result<()> {
        //self.reload()?;
        let table = self
            .tables
            .iter()
            .find(|t| t.name == name)
            .ok_or(anyhow!("Table {} not found", name))?
            .clone();
        self.tables.retain(|t| t.name != name);
        let tx = self.record_file.as_ref().unwrap().begin_write()?;
        {
            tx.delete_tree((String::from("table_") + table.name.as_str()).as_bytes())?;
        }
        tx.commit()?;
        self.record_file.as_ref().unwrap().sync()?;
        self.save()?;
        Ok(())
    }

    pub fn insert(&mut self, table: &str, values: Vec<Row>) -> anyhow::Result<()> {
        //self.reload()?;
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;
        let tx = self.record_file.as_mut().unwrap().begin_write()?;
        {
            let mut table_tree =
                tx.get_or_create_tree((String::from("table_") + table.name.as_str()).as_bytes())?;
            let mut rows_tree = tx.get_or_create_tree("data".as_bytes())?;
            for value in values {
                let bson = serde_cbor::to_vec(&value)?;
                let id = self.create_id().to_be_bytes();
                table_tree.insert(&id, &id)?;
                rows_tree.insert(&id, &bson)?;
            }
        }
        tx.commit()?;
        self.record_file.as_mut().unwrap().sync()?;
        self.save()?;
        Ok(())
    }

    pub fn select(&mut self, table: &str) -> anyhow::Result<Vec<Row>> {
        //self.reload()?;
        let table = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .ok_or(anyhow!("Table {} not found", table))?;
        let mut results = Vec::new();
        let tx = self.record_file.as_mut().unwrap().begin_read()?;
        {
            let table_tree = tx
                .get_tree((String::from("table_") + table.name.as_str()).as_bytes())?
                .ok_or(anyhow!("Table records not found"))?;
            let rows_tree = tx
                .get_tree("data".as_bytes())?
                .ok_or(anyhow!("Table records not found"))?;
            for key in table_tree.iter()? {
                results.push(serde_cbor::from_slice::<Row>(
                    rows_tree.get(key?.1.as_ref())?.unwrap().as_ref(),
                )?)
            }
        }
        self.record_file.as_mut().unwrap().sync()?;
        self.save()?;
        Ok(results)
    }

    pub fn create_id(&mut self) -> ID {
        self.id_handout += 1;
        self.id_handout
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Table {
    pub name: String,
    pub primary_key: Option<ID>,
    pub columns: Vec<Column>,
}

impl Table {}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Column {
    pub signature: Variable,
    pub foreign_key: Option<ID>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum Data {
    String(Option<String>),
    Integer(Option<i64>),
    Float(Option<f64>),
    Boolean(Option<bool>),
    DateTime(Option<NaiveDateTime>),
    Array {
        #[serde(rename = "p")]
        prototype: Box<Data>,
        #[serde(rename = "v")]
        value: Option<Box<Vec<Data>>>,
    },
    Signature(Option<Box<Variable>>),
}

impl PartialEq for Data {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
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
            "signature()" => Ok(Data::Signature(None)),
            _ => Err(dismangler::SyntaxErrorKind::InvalidTerm),
        }
    }
}

impl TryInto<Vec<u8>> for Data {
    type Error = anyhow::Error;
    fn try_into(self) -> Result<Vec<u8>, Self::Error> {
        let mut bytes = match &self {
            Data::String(str) => serde_cbor::to_vec(str)?,
            Data::Integer(int) => serde_cbor::to_vec(int)?,
            Data::Float(flt) => serde_cbor::to_vec(flt)?,
            Data::Boolean(bol) => serde_cbor::to_vec(bol)?,
            Data::DateTime(dtm) => serde_cbor::to_vec(dtm)?,
            Data::Array { prototype, value } => serde_cbor::to_vec(value)?,
            Data::Signature(sig) => serde_cbor::to_vec(sig)?,
        };
        bytes.insert(0, self.get_type_id());
        Ok(bytes)
    }
}

impl TryFrom<&[u8]> for Data {
    type Error = anyhow::Error;
    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        if value.len() < 1 {
            Err(anyhow!("Invalid data"))
        } else {
            let dtid = value[0];
            let ser = &value[1..];
            Ok(match dtid {
                0 => Data::String(serde_cbor::from_slice(ser)?),
                1 => Data::Integer(serde_cbor::from_slice(ser)?),
                2 => Data::Float(serde_cbor::from_slice(ser)?),
                3 => Data::Boolean(serde_cbor::from_slice(ser)?),
                4 => Data::DateTime(serde_cbor::from_slice(ser)?),
                5 => {
                    let value = serde_cbor::from_slice::<Option<Box<Vec<Data>>>>(ser)?;
                    let prototype = Box::new(
                        value
                            .as_ref()
                            .map(|value| value.get(0))
                            .flatten()
                            .map_or(Data::String(None), |d| d.clone()),
                    );
                    Data::Array { prototype, value }
                }
                6 => Data::Signature(serde_cbor::from_slice(ser)?),
                _ => return Err(anyhow!("Invalid data")),
            })
        }
    }
}

impl Data {
    pub fn get_type_id(&self) -> u8 {
        match self {
            Data::String(_) => 0,
            Data::Integer(_) => 1,
            Data::Float(_) => 2,
            Data::Boolean(_) => 3,
            Data::DateTime(_) => 4,
            Data::Array { .. } => 5,
            Data::Signature(_) => 6,
        }
    }

    /// Tries to cast the value to the type of the reference, returns None if it fails
    pub fn try_cast(reference: &Data, value: &Data) -> Option<Data> {
        match reference {
            Self::String(_) => Some(Self::String(value.as_string())),
            Self::Integer(_) => value.as_i64().map(|val| Self::Integer(Some(val))),
            Self::Float(_) => value.as_f64().map(|val| Self::Float(Some(val))),
            Self::Boolean(_) => value.as_bool().map(|val| Self::Boolean(Some(val))),
            Self::DateTime(_) => value.as_date_time().map(|val| Self::DateTime(Some(val))),
            Self::Signature(_) => value
                .as_signature()
                .map(|val| Self::Signature(Some(Box::new(val)))),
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
                                Box::new(
                                    vec.clone()
                                        .iter()
                                        .map(|bx| Self::try_cast(to_prototype, bx).unwrap())
                                        .collect(),
                                )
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
            Data::Signature(signature) => {
                signature.as_ref().map(|sig| sig.data.as_string()).flatten()
            }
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
            Data::Signature(signature) => {
                signature.as_ref().map(|sig| sig.data.as_bool()).flatten()
            }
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
            Data::Signature(signature) => signature.as_ref().map(|sig| sig.data.as_i64()).flatten(),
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
            Data::Signature(signature) => signature.as_ref().map(|sig| sig.data.as_f64()).flatten(),
        }
    }

    /// Tries to cast value to datetime, returns None if fails
    pub fn as_date_time(&self) -> Option<NaiveDateTime> {
        match self {
            Data::String(str) => str
                .clone()
                .map(|a| {
                    let formats = vec![
                        "%Y-%m-%d %H:%M:%S",
                        "%Y-%m-%dT%H:%M:%S",
                        "%Y-%m-%dT%H:%M:%SZ",
                        "%Y-%m-%d %H:%M:%S %Z",
                        "%Y/%m/%d %H:%M:%S",
                        "%m/%d/%Y %H:%M:%S",
                        "%m-%d-%Y %H:%M:%S",
                        "%Y%m%d %H%M%S",
                        "%Y-%m-%d",
                        "%m/%d/%Y",
                        "%H:%M:%S",
                        "%Y-%m-%d %H:%M:%S.%f",
                        "%Y-%m-%dT%H:%M:%S.%fZ",
                    ];

                    for format in formats {
                        let res = chrono::DateTime::parse_from_str(a.as_str(), format);
                        if let Ok(datetime) = res {
                            return Some(datetime.naive_local());
                        } else {
                            println!("{:?}", res);
                        }
                    }

                    None
                })
                .flatten(),
            Data::Integer(int) => int
                .map(|a| DateTime::from_timestamp_millis(a).map(|dt| dt.naive_local()))
                .flatten(),
            Data::Float(flt) => flt
                .map(|a| DateTime::from_timestamp_millis(a as i64).map(|dt| dt.naive_local()))
                .flatten(),
            Data::Boolean(bool) => None,
            Data::DateTime(dtm) => dtm.clone(),
            Data::Array { value, .. } => None,
            Data::Signature(signature) => signature
                .as_ref()
                .map(|sig| sig.data.as_date_time())
                .flatten(),
        }
    }

    /// Values cannot be cast to signature
    pub fn as_signature(&self) -> Option<Variable> {
        if let Data::Signature(Some(signature)) = self {
            Some(signature.as_ref().clone())
        } else {
            None
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Variable {
    pub name: String,
    pub data: Data,
    pub nullable: bool,
}
