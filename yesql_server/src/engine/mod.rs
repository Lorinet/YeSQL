use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use lazy_static::lazy_static;
use crate::engine::database::Database;

pub mod data;
pub mod query;
pub mod transaction;
pub mod database;
pub mod table;

lazy_static! {
    pub static ref DATA_FOLDER: PathBuf = PathBuf::from("data");
    pub static ref LOADED_DATABASES: Arc<Mutex<BTreeMap<String, Database>>> =
        Arc::new(Mutex::new(BTreeMap::new()));
}

pub fn lock_loaded_databases() -> MutexGuard<'static, BTreeMap<String, Database>> {
    LOADED_DATABASES.lock().expect("Mutex error")
}