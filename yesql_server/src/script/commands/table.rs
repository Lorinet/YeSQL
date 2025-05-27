use crate::database::LOADED_DATABASES;
use crate::database::{data::Data, Column, Table};
use crate::script::commands::{database, index};
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use std::sync::{Arc, Mutex};
use crate::database::data::{Attributes, Variable};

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
        Data::List(value) => {
            if let Some(Data::Signature(Some(_))) = &args[1].prototype() {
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
    let mut mandatory_indexes = Vec::new();
    {
        let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
        let mut db = db_lock.get_mut(dbname.as_str()).ok_or(anyhow!("Database {} doex not exist", dbname))?;

        let mut columns = Vec::new();
        let mut primary_key = None;
        for signature in signatures {
            if let Data::Signature(Some(sig)) = signature {
                columns.push(Column {
                    id: db.create_id(),
                    signature: sig.as_ref().clone(),
                });
                if sig.attributes.key {
                    if primary_key.is_some() {
                        return Err(anyhow!("A table can only have a single primary key!"));
                    }
                    primary_key = Some(columns.last().unwrap().id);
                } else if sig.attributes.unique || sig.attributes.reference.is_some() {
                    mandatory_indexes.push(sig.as_ref().clone());
                }
            } else {
                return Err(anyhow!("invalid column signature"));
            }
        }
        let table = Table {
            name: table_name.clone(),
            index_to: None,
            primary_key,
            columns,
            indexes: Vec::new(),
        };
        db.create_table(table)?;
    }
    for index in mandatory_indexes {
        index::create_index(context.clone(), &[Data::String(Some(format!("{}_by_{}", &table_name, &index.name))), Data::String(Some(table_name.clone())), Data::String(Some(index.name.clone()))])?;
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
        db_lock.get_mut(dbname).ok_or(anyhow!("Database {} does not exist", dbname))?.delete_table(tablename, true)?;
    } else {
        return Err(anyhow!("delete_table: no name specified"));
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
        Ok(Data::List(Some(Box::new(
            tables
                .iter()
                .map(|tab| Data::String(Some(tab.name.clone())))
                .collect::<Vec<_>>(),
        ))))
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
        Ok(Data::List(Some(Box::new(
            table
                .columns
                .iter()
                .map(|tab| Data::Signature(Some(Box::new(tab.signature.clone()))))
                .collect::<Vec<_>>(),
        ))))
    } else {
        Err(anyhow!("inspect_table: no active database"))
    }
}
