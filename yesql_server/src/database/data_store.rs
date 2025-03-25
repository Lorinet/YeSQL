use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use anyhow::anyhow;
use lazy_static::lazy_static;
use crate::database::{Database, Table};


lazy_static! {
    pub static ref DATA_FOLDER: PathBuf = PathBuf::from("data");
    pub static ref LOADED_DATABASES: Arc<Mutex<BTreeMap<String, Database>>> =
        Arc::new(Mutex::new(BTreeMap::new()));
}

pub fn create_database(name: &str) -> anyhow::Result<()> {
    let file = DATA_FOLDER.join(name.to_string() + ".ysd");
    if file.exists() {
        return Err(anyhow!("Database {} already exists", name));
    }
    let db = Database {
        id: create_id(),
        name: name.to_string(),
        tables: Vec::new(),
    };
    fs::write(&file, serde_json::to_vec(&db)?)?;
    LOADED_DATABASES
        .lock()
        .expect("Mutex error")
        .insert(name.to_string(), db);
    Ok(())
}

pub fn load_database(name: &str) -> anyhow::Result<()> {
    let file = DATA_FOLDER.join(name.to_string() + ".ysd");
    if file.exists() {
        let db = serde_json::from_slice(&fs::read(&file)?)?;
        LOADED_DATABASES
            .lock()
            .expect("Mutex error")
            .insert(name.to_string(), db);
        Ok(())
    } else {
        Err(anyhow!("Database {} does not exist", name))
    }
}

pub fn delete_database(name: &str) -> anyhow::Result<()> {
    let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
    if db_lock.contains_key(name) {
        db_lock.remove(name);
        let file = DATA_FOLDER.join(name.to_string() + ".ysd");
        fs::remove_file(&file)?;
        Ok(())
    } else {
        Err(anyhow!("Database {} does not exist", name))
    }
}

pub fn create_table(database: &str, table: Table) -> anyhow::Result<()> {
    let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
    if db_lock.contains_key(database) {
        db_lock.get_mut(database).unwrap().create_table(table)
    } else {
        Err(anyhow!("Database {} does not exist", database))
    }
}

pub fn delete_table(database: &str, table: &str) -> anyhow::Result<()> {
    let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
    if db_lock.contains_key(database) {
        db_lock.get_mut(database).unwrap().delete_table(table)
    } else {
        Err(anyhow!("Database {} does not exist", database))
    }
}

pub fn create_id() -> u64 {
    0
}