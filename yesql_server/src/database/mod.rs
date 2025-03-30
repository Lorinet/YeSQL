pub mod data;

use anyhow::anyhow;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use lazy_static::lazy_static;
use crate::database::data::{Data, Variable};

type ID = u64;
type Row = Vec<Data>;

lazy_static! {
    pub static ref DATA_FOLDER: PathBuf = PathBuf::from("data");
    pub static ref LOADED_DATABASES: Arc<Mutex<BTreeMap<String, Database>>> =
        Arc::new(Mutex::new(BTreeMap::new()));
}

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
        let mut db = serde_cbor::from_slice::<Database>(&fs::read(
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
        *self = serde_cbor::from_slice(&buffer)?;
        Ok(())
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let file = DATA_FOLDER
            .join(self.name.clone())
            .join(self.name.to_string() + ".ysd");
        fs::write(&file, serde_cbor::to_vec(&self)?)?;
        Ok(())
    }
    
    pub fn get_tables(&self) -> anyhow::Result<Vec<&Table>> {
        Ok(self.tables.iter().collect())
    }

    pub fn get_table(&self, name: &str) -> anyhow::Result<&Table> {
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

