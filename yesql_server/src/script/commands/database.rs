use crate::engine::data::Data;
use crate::engine::{database::Database, DATA_FOLDER, LOADED_DATABASES};
use crate::script::commands::database;
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use std::fs;
use std::sync::{Arc, Mutex};
use send_wrapper::SendWrapper;

pub fn create_database(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("create_database takes exactly one argument"));
    }
    if let Data::String(Some(dbname)) = args.first().unwrap() {
        let mut ctx_lock = context.lock().expect("Mutex error");
        if ctx_lock.active_transaction.is_some() {
            if let Ok(tranx) = Arc::try_unwrap(ctx_lock.active_transaction.take().unwrap()) {
                SendWrapper::take(tranx).commit()?;
            } else {
                return Err(anyhow!("The requested operation cannot be made with an uncommitted transaction still floating around in the parent scope."));
            }
        }
        let file = DATA_FOLDER.join(dbname.to_string());
        let db = Database::new(&file)?;
        LOADED_DATABASES
            .lock()
            .expect("Mutex error")
            .insert(dbname.to_string(), db);
    } else {
        return Err(anyhow!("use_database: no name specified"));
    }
    Ok(Data::Integer(Some(0)))
}

pub fn use_database(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("use_database takes exactly one argument"));
    }

    if let Data::String(Some(dbname)) = args.first().unwrap() {
        let mut ctx_lock = context.lock().expect("Mutex error");
        if ctx_lock.active_transaction.is_some() {
            if let Ok(tranx) = Arc::try_unwrap(ctx_lock.active_transaction.take().unwrap()) {
                SendWrapper::take(tranx).commit()?;
            } else {
                return Err(anyhow!("The requested operation cannot be made with an uncommitted transaction still floating around in the parent scope."));
            }
        }
        if !LOADED_DATABASES.lock().unwrap().contains_key(dbname) {
            let file = DATA_FOLDER.join(dbname.to_string());
            if file.exists() {
                let db = Database::load(&file)?;
                LOADED_DATABASES
                    .lock()
                    .expect("Mutex error")
                    .insert(dbname.to_string(), db);
            } else {
                return Err(anyhow!("Database {} does not exist", dbname));
            }
        }
        ctx_lock
            .active_database.replace(dbname.to_string());
    } else {
        return Err(anyhow!("use_database: no name specified"));
    }
    Ok(Data::Integer(Some(0)))
}

pub fn delete_database(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("use_database takes exactly one argument"));
    }
    if let Data::String(Some(dbname)) = args.first().unwrap() {
        let mut ctx_lock = context.lock().expect("Mutex error");
        if ctx_lock.active_transaction.is_some() {
            if let Ok(tranx) = Arc::try_unwrap(ctx_lock.active_transaction.take().unwrap()) {
                SendWrapper::take(tranx).commit()?;
            } else {
                return Err(anyhow!("The requested operation cannot be made with an uncommitted transaction still floating around in the parent scope."));
            }
        }
        let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
        if db_lock.contains_key(dbname) {
            db_lock.remove(dbname);
        }
        let file = DATA_FOLDER.join(dbname.to_string());
        fs::remove_dir_all(&file)?;
        ctx_lock
            .active_database.take();
    } else {
        return Err(anyhow!("use_database: no name specified"));
    }
    Ok(Data::Integer(Some(0)))
}

pub fn get_databases(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 0 {
        return Err(anyhow!("get_databases ain't taking no arguments"));
    }
    Ok(Data::List(Some(Box::new(
        fs::read_dir(&*DATA_FOLDER)?
            .filter(|dir| dir.is_ok())
            .filter(|dir| dir.as_ref().unwrap().path().is_dir())
            .map(|dir| dir.unwrap().file_name().to_str().unwrap().to_string())
            .map(|tab| Data::String(Some(tab.clone())))
            .collect::<Vec<_>>(),
    ))))
}

pub fn dump(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 0 {
        return Err(anyhow!("dump ain't taking no arguments"));
    }
    if let Some(dbname) = context.lock().unwrap().active_database.as_deref() {
        let mut db_lock = database::LOADED_DATABASES.lock().expect("Mutex error");
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!("read: database {} does not exist", dbname));
        }
        db_lock.get_mut(dbname).unwrap().dump()?;
        Ok(Data::Integer(Some(0)))
    } else {
        Err(anyhow!("read: no active database"))
    }
}
