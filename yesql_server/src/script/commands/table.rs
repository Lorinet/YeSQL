use std::sync::{Arc, Mutex};
use anyhow::anyhow;
use crate::database::{data::Data, Column, Table};
use crate::database::LOADED_DATABASES;
use crate::script::commands::database;
use crate::script::executor::ProgramContext;

pub fn create_table(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 2 {
        return Err(anyhow!("create_table takes exactly 2 arguments"));
    }
    let context_lock = context.lock().expect("Mutex error");
    let dbname = context_lock
        .get_active_database()
        .ok_or(anyhow!("no active database"))?
        .to_string();
    drop(context_lock);
    let table_name = args[0].as_string().unwrap();
    let signatures = match &args[1] {
        Data::Array { prototype, value } => {
            if let Data::Signature(Some(_)) = prototype.as_ref() {
                value
                    .as_ref()
                    .map(|v| v.iter().cloned().collect::<Vec<Data>>())
                    .unwrap_or_default()
            } else {
                return Err(anyhow!("invalid column signature"));
            }
        }
        Data::Signature(Some(sig)) => vec![args[1].clone()],
        _ => return Err(anyhow!("invalid column signature")),
    };
    let mut columns = Vec::new();
    for signature in signatures {
        if let Data::Signature(Some(sig)) = signature {
            columns.push(Column {
                signature: sig.as_ref().clone(),
                foreign_key: None,
            });
        } else {
            return Err(anyhow!("invalid column signature"));
        }
    }
    println!("cols: {:#?}", columns);
    let table = Table {
        name: table_name,
        primary_key: None,
        columns,
    };
    let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
    if db_lock.contains_key(dbname.as_str()) {
        db_lock
            .get_mut(dbname.as_str())
            .unwrap()
            .create_table(table)?;
    } else {
        return Err(anyhow!("Database {} does not exist", dbname));
    }
    Ok(args[1].clone())
}


pub fn delete_table(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("delete_table takes exactly one argument"));
    }
    if let (Some(dbname), Data::String(Some(tablename))) = (
        context.lock().unwrap().get_active_database(),
        args.first().unwrap(),
    ) {
        let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
        if db_lock.contains_key(dbname) {
            db_lock.get_mut(dbname).unwrap().delete_table(tablename)?;
        } else {
            return Err(anyhow!("Database {} does not exist", dbname));
        }
        context
            .lock()
            .expect("Nutex error")
            .set_active_database(None)
    } else {
        return Err(anyhow!("use_database: no name specified"));
    }
    Ok(Data::Integer(Some(0)))
}

pub fn get_tables(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 0 {
        return Err(anyhow!("get_tables ain't taking no arguments"));
    }
    if let Some(dbname) = context.lock().unwrap().get_active_database() {
        let tables;
        let db_lock = LOADED_DATABASES.lock().expect("Mutex error");
        if db_lock.contains_key(dbname) {
            tables = db_lock.get(dbname).unwrap().get_tables()?;
        } else {
            return Err(anyhow!("Database {} does not exist", dbname));
        }
        Ok(Data::Array {
            prototype: Box::new(Data::String(None)),
            value: Some(Box::new(
                tables
                    .iter()
                    .map(|tab| Data::String(Some(tab.name.clone())))
                    .collect::<Vec<_>>(),
            )),
        })
    } else {
        Err(anyhow!("get_tables: no active database"))
    }
}

pub fn inspect_table(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("inspect_table requires exactly 1 argument"));
    }
    if let (Some(dbname), Data::String(Some(tablename))) = (
        context.lock().unwrap().get_active_database(),
        args.first().unwrap(),
    ) {
        let table;
        let db_lock = LOADED_DATABASES.lock().expect("Mutex error");
        if db_lock.contains_key(dbname) {
            table = db_lock.get(dbname).unwrap().get_table(tablename)?;
        } else {
            return Err(anyhow!("Database {} does not exist", dbname));
        }
        Ok(Data::Array {
            prototype: Box::new(Data::String(None)),
            value: Some(Box::new(
                table
                    .columns
                    .iter()
                    .map(|tab| Data::Signature(Some(Box::new(tab.signature.clone()))))
                    .collect::<Vec<_>>(),
            )),
        })
    } else {
        Err(anyhow!("inspect_table: no active database"))
    }
}