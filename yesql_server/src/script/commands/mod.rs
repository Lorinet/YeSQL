use crate::engine::database::Database;
use crate::engine::transaction::Transaction;
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use lazy_static::lazy_static;
use send_wrapper::SendWrapper;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

mod control;
mod data;
mod database;
mod index;
mod insert;
mod queries;
mod table;
mod transaction;
mod yank;

lazy_static! {
    /// Internal commands supported by shell
    pub static ref INTERNAL_COMMANDS: BTreeMap<String, ProgramContext> = {
        let mut table = BTreeMap::default();
        table.insert(String::from("let"), ProgramContext::from_function(None, "let", data::declare));
        table.insert(String::from("get"), ProgramContext::from_function(None, "get", data::get));
        table.insert(String::from("key"), ProgramContext::from_function(None, "key", data::key));
        table.insert(String::from("none"), ProgramContext::from_function(None, "none", data::none));
        table.insert(String::from("unique"), ProgramContext::from_function(None, "unique", data::unique));
        table.insert(String::from("default"), ProgramContext::from_function(None, "default", data::default));
        table.insert(String::from("reference"), ProgramContext::from_function(None, "reference", data::reference));
        table.insert(String::from("autoincrement"), ProgramContext::from_function(None, "autoincrement", data::autoincrement));
        table.insert(String::from("get_databases"), ProgramContext::from_function(None, "get_databases", database::get_databases));
        table.insert(String::from("get_tables"), ProgramContext::from_function(None, "get_tables", table::get_tables));
        table.insert(String::from("inspect_table"), ProgramContext::from_function(None, "inspect_table", table::inspect_table));
        table.insert(String::from("dump"),ProgramContext::from_function(None, "dump", database::dump));
        table.insert(String::from("message"),ProgramContext::from_function(None, "message", control::message));
        table.insert(String::from("create_database"),ProgramContext::from_function(None, "create_database", database::create_database));
        table.insert(String::from("use_database"),ProgramContext::from_function(None, "use_database", database::use_database));
        table.insert(String::from("delete_database"),ProgramContext::from_function(None, "delete_database", database::delete_database));
        table.insert(String::from("create_table"),ProgramContext::from_function(None, "create_table", table::create_table));
        table.insert(String::from("create_index"),ProgramContext::from_function(None, "create_index", index::create_index));
        table.insert(String::from("delete_table"),ProgramContext::from_function(None, "delete_table", table::delete_table));
        table.insert(String::from("delete_index"),ProgramContext::from_function(None, "delete_index", index::delete_index));
        table.insert(String::from("inspect_table"), ProgramContext::from_function(None, "inspect_table", table::inspect_table));
        table.insert(String::from("insert"), ProgramContext::from_function(None, "insert", insert::insert));
        table.insert(String::from("select"), ProgramContext::from_function(None, "select", queries::select));
        table.insert(String::from("filter"), ProgramContext::from_function(None, "filter", queries::filter));
        table.insert(String::from("join"), ProgramContext::from_function(None, "join", queries::join));
        table.insert(String::from("left_join"), ProgramContext::from_function(None, "left_join", queries::left_join));
        table.insert(String::from("reduce"), ProgramContext::from_function(None, "reduce", queries::reduce));
        table.insert(String::from("sort"), ProgramContext::from_function(None, "sort", queries::sort));
        table.insert(String::from("collect"), ProgramContext::from_function(None, "collect", queries::collect));
        table.insert(String::from("yank"), ProgramContext::from_function(None, "yank", yank::yank));

        table.insert(String::from("random"), ProgramContext::from_function(None, "random", data::random));
        table.insert(String::from("random_name"), ProgramContext::from_function(None, "random_name", data::random_name));

        table.insert(String::from("read_transaction"), ProgramContext::from_function(None, "read_transaction", transaction::read_transaction));
        table.insert(String::from("write_transaction"), ProgramContext::from_function(None, "write_transaction", transaction::write_transaction));
        table.insert(String::from("commit"), ProgramContext::from_function(None, "commit", transaction::commit));
        table.insert(String::from("revert"), ProgramContext::from_function(None, "revert", transaction::revert));
        table
    };
}

fn get_database_and_tranx<'a>(
    context: Arc<Mutex<ProgramContext>>,
    db_lock: &'a mut MutexGuard<BTreeMap<String, Database>>,
) -> anyhow::Result<(&'a mut Database, Arc<SendWrapper<Transaction>>)> {
    let mut ctx_lock = context.lock().expect("Mutex error");
    let dbname = ctx_lock.active_database.clone();
    if let Some(dbname) = dbname.as_deref() {
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!("Database {} does not exist", dbname));
        }
        let db = db_lock.get_mut(dbname).unwrap();
        if ctx_lock.active_transaction.is_none() {
            ctx_lock.active_transaction = Some(Arc::new(SendWrapper::new(db.read_transaction()?)));
        }
        Ok((
            db,
            ctx_lock.active_transaction.as_ref().unwrap().clone(),
        ))
    } else {
        Err(anyhow!("No active database"))
    }
}

fn get_database_and_no_tranx<'a>(
    context: Arc<Mutex<ProgramContext>>,
    db_lock: &'a mut MutexGuard<BTreeMap<String, Database>>,
) -> anyhow::Result<&'a mut Database> {
    let mut ctx_lock = context.lock().expect("Mutex error");
    let dbname = ctx_lock.active_database.clone();
    if let Some(dbname) = dbname.as_deref() {
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!("Database {} does not exist", dbname));
        }
        if ctx_lock.active_transaction.is_some() {
            if let Ok(tranx) = Arc::try_unwrap(ctx_lock.active_transaction.take().unwrap()) {
                SendWrapper::take(tranx).commit()?;
            } else {
                return Err(anyhow!("The requested operation cannot be made with an uncommitted transaction still floating around in the parent scope."));
            }
        }
        Ok(db_lock.get_mut(dbname).unwrap())
    } else {
        Err(anyhow!("No active database"))
    }
}

fn get_database<'a>(
    context: Arc<Mutex<ProgramContext>>,
    db_lock: &'a mut MutexGuard<BTreeMap<String, Database>>,
) -> anyhow::Result<&'a mut Database> {
    let ctx_lock = context.lock().expect("Mutex error");
    let dbname = ctx_lock.active_database.clone();
    if let Some(dbname) = dbname.as_deref() {
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!("Database {} does not exist", dbname));
        }
        Ok(db_lock.get_mut(dbname).unwrap())
    } else {
        Err(anyhow!("No active database"))
    }
}