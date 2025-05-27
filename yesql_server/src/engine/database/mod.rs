mod delete;
mod indexing;
mod insert;
mod queries;
mod tables;

use crate::engine;
use crate::engine::data::{Attributes, Data, Row, Variable, ID};
use crate::engine::query::{DataIndex, Filter, QueryCondition, QueryPipeline};
use crate::engine::table::Table;
use crate::engine::transaction::{Transaction, TransactionType};
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use canopydb::{ReadTransaction, Tree, WriteTransaction};
use fancy_regex::Regex;
use lazy_static::lazy_static;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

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
        let file = engine::DATA_FOLDER
            .join(self.name.clone())
            .join(self.name.to_string() + ".ysd");
        let buffer = fs::read(&file)?;
        *self = serde_cbor::from_slice(&buffer)?;
        Ok(())
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let file = engine::DATA_FOLDER
            .join(self.name.clone())
            .join(self.name.to_string() + ".ysd");
        fs::write(&file, serde_cbor::to_vec(&self)?)?;
        Ok(())
    }

    pub fn sync(&mut self) -> anyhow::Result<()> {
        self.record_file.as_mut().unwrap().sync()?;
        self.save()?;
        Ok(())
    }

    pub fn read_transaction(&self) -> anyhow::Result<Transaction> {
        Ok(Transaction {
            database: self.name.clone(),
            transaction: TransactionType::Read(self.record_file.as_ref().unwrap().begin_read()?),
        })
    }

    pub fn write_transaction(&self) -> anyhow::Result<Transaction> {
        Ok(Transaction {
            database: self.name.clone(),
            transaction: TransactionType::Write(self.record_file.as_ref().unwrap().begin_write()?),
        })
    }

    pub fn create_id(&mut self) -> ID {
        self.id_handout += 1;
        self.id_handout
    }
}
