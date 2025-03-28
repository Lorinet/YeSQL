use crate::database::{Database, Table};
use anyhow::anyhow;
use lazy_static::lazy_static;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use chrono::format::Fixed::LongMonthName;

lazy_static! {
    pub static ref DATA_FOLDER: PathBuf = PathBuf::from("data");
    pub static ref LOADED_DATABASES: Arc<Mutex<BTreeMap<String, Database>>> =
        Arc::new(Mutex::new(BTreeMap::new()));
}

pub fn create_database(name: &str) -> anyhow::Result<()> {
    let file = DATA_FOLDER
        .join(name.to_string());
    let db = Database::new(&file)?;
    LOADED_DATABASES
        .lock()
        .expect("Mutex error")
        .insert(name.to_string(), db);
    Ok(())
}

pub fn load_database(name: &str) -> anyhow::Result<()> {
    if !LOADED_DATABASES.lock().unwrap().contains_key(name) {
        let file = DATA_FOLDER
            .join(name.to_string());
        if file.exists() {
            let db = Database::load(&file)?;
            LOADED_DATABASES
                .lock()
                .expect("Mutex error")
                .insert(name.to_string(), db);
            Ok(())
        } else {
            Err(anyhow!("Database {} does not exist", name))
        }
    } else {
        Ok(())
    }
}

pub fn delete_database(name: &str) -> anyhow::Result<()> {
    let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
    if db_lock.contains_key(name) {
        db_lock.remove(name);
        let file = DATA_FOLDER
            .join(name.to_string())
            .join(name.to_string() + ".ysd");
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

pub fn get_tables(database: &str) -> anyhow::Result<Vec<Table>> {
    let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
    if db_lock.contains_key(database) {
        Ok(db_lock.get(database).unwrap().tables.clone())
    } else {
        Err(anyhow!("Database {} does not exist", database))
    }
}

pub fn get_databases() -> anyhow::Result<Vec<String>> {
    let dbs = fs::read_dir(&*DATA_FOLDER)?
        .filter(|dir| dir.is_ok())
        .filter(|dir| dir.as_ref().unwrap().path().is_dir())
        .map(|dir| dir.unwrap().file_name().to_str().unwrap().to_string())
        .collect::<Vec<_>>();
    Ok(dbs)
}