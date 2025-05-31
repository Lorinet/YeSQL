use crate::engine;
use crate::engine::data::Data;
use crate::engine::transaction::{Transaction, TransactionType};
use crate::script::commands::database;
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use send_wrapper::SendWrapper;
use std::sync::{Arc, Mutex};

pub fn read_transaction(
    context: Arc<Mutex<ProgramContext>>,
    args: &[Data],
) -> anyhow::Result<Data> {
    if args.len() != 0 {
        return Err(anyhow!("read_transaction ain't taking no arguments"));
    }
    let mut context_lock = context.lock().expect("Mutex error");
    let dbname = context_lock.active_database.clone();
    if let Some(dbname) = dbname.as_deref() {
        let mut db_lock = engine::LOADED_DATABASES.lock().expect("Mutex error");
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!(
                "read_transaction: database {} does not exist",
                dbname
            ));
        }
        let active_tranx = &mut context_lock.active_transaction;
        active_tranx.replace(Arc::new(SendWrapper::new(
            db_lock.get(dbname).unwrap().read_transaction()?,
        )));
        Ok(Data::Integer(Some(0)))
    } else {
        Err(anyhow!("read_transaction: no active database"))
    }
}

pub fn write_transaction(
    context: Arc<Mutex<ProgramContext>>,
    args: &[Data],
) -> anyhow::Result<Data> {
    if args.len() != 0 {
        return Err(anyhow!("read_transaction ain't taking no arguments"));
    }
    let mut context_lock = context.lock().expect("Mutex error");
    let dbname = context_lock.active_database.clone();
    if let Some(dbname) = dbname.as_deref() {
        println!("A");
        let mut db_lock = engine::LOADED_DATABASES.lock().expect("Mutex error");
        println!("B");
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!(
                "read_transaction: database {} does not exist",
                dbname
            ));
        }
        let active_tranx = &mut context_lock.active_transaction;

        println!("C");
        active_tranx.replace(Arc::new(SendWrapper::new(
            db_lock.get(dbname).unwrap().write_transaction()?,
        )));

        println!("D");
        Ok(Data::Integer(Some(0)))
    } else {
        Err(anyhow!("read: no active database"))
    }
}

pub fn commit(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 0 {
        return Err(anyhow!("read_transaction ain't taking no arguments"));
    }
    let mut context_lock = context.lock().expect("Mutex error");
    let dbname = context_lock.active_database.clone();
    if let Some(dbname) = dbname.as_deref() {
        let mut db_lock = engine::LOADED_DATABASES.lock().expect("Mutex error");
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!(
                "read_transaction: database {} does not exist",
                dbname
            ));
        }
        if let Some(tranx) = context_lock.active_transaction.take() {
            let tranx = Arc::try_unwrap(tranx).or(Err(anyhow!(
                "Transaction can still be accessed from parent scope."
            )))?;
            println!("Committing");
            drop(db_lock);
            tranx.take().commit()?;
            println!("Committed");
        }
        Ok(Data::Integer(Some(0)))
    } else {
        Err(anyhow!("read: no active database"))
    }
}

pub fn revert(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 0 {
        return Err(anyhow!("revert ain't taking no arguments"));
    }
    let mut context_lock = context.lock().expect("Mutex error");
    let dbname = context_lock.active_database.clone();
    if let Some(dbname) = dbname.as_deref() {
        let mut db_lock = engine::LOADED_DATABASES.lock().expect("Mutex error");
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!("revert: database {} does not exist", dbname));
        }
        if let Some(tranx) = context_lock.active_transaction.take() {
            let tranx = Arc::try_unwrap(tranx).or(Err(anyhow!(
                "Transaction can still be accessed from parent scope."
            )))?;
            println!("Reverting");
            drop(db_lock);
            tranx.take().revert()?;
            println!("Reverted");
        }
        Ok(Data::Integer(Some(0)))
    } else {
        Err(anyhow!("revert: no active database"))
    }
}
