use std::ops::DerefMut;
use crate::engine::data::Data;
use crate::engine::table::{Column, Table};
use crate::engine::{lock_loaded_databases, LOADED_DATABASES};
use crate::script::commands;
use crate::script::commands::index;
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use std::sync::{Arc, Mutex};
use send_wrapper::SendWrapper;

pub fn create_table(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 2 {
        return Err(anyhow!("create_table takes exactly 2 arguments"));
    }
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
        let mut db_lock = lock_loaded_databases();
        let db = commands::get_database_and_no_tranx(context.clone(), &mut db_lock)?;
        println!("GO");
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
        println!("GOO");
        let table = Table {
            name: table_name.clone(),
            index_to: None,
            primary_key,
            columns,
            indexes: Vec::new(),
        };
        
        let tran = db.write_transaction()?;
        db.create_table(&tran, table)?;
        drop(db_lock);
        tran.commit()?;
    }
    for index in mandatory_indexes {
        println!("AA");
        index::create_index(
            context.clone(),
            &[
                Data::String(Some(format!("{}_by_{}", &table_name, &index.name))),
                Data::String(Some(table_name.clone())),
                Data::String(Some(index.name.clone())),
            ],
        )?;
    }
    println!("BB");
    Ok(args[1].clone())
}

pub fn delete_table(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("delete_table takes exactly one argument"));
    }
    if let Data::String(Some(tablename)) = args.first().unwrap() {
        let mut db_lock = lock_loaded_databases();
        let db = commands::get_database_and_no_tranx(context, &mut db_lock)?;
        let tran = db.write_transaction()?;
        db.delete_table(&tran, tablename, true)?;
        drop(db_lock);
        tran.commit()?;
    } else {
        return Err(anyhow!("delete_table: no name specified"));
    }
    Ok(Data::Integer(Some(0)))
}

pub fn get_tables(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 0 {
        return Err(anyhow!("get_tables ain't taking no arguments"));
    }
    let mut db_lock = lock_loaded_databases();
    let db = commands::get_database(context, &mut db_lock)?;
    let tables = db.get_tables()?;
    Ok(Data::List(Some(Box::new(
        tables
            .iter()
            .map(|tab| Data::String(Some(tab.name.clone())))
            .collect::<Vec<_>>(),
    ))))
}

pub fn inspect_table(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("inspect_table requires exactly 1 argument"));
    }
    if let Data::String(Some(tablename)) = args.first().unwrap() {
        let mut db_lock = lock_loaded_databases();
        let db = commands::get_database(context, &mut db_lock)?;
        let table = db.get_table(tablename)?;

        Ok(Data::List(Some(Box::new(
            table
                .columns
                .iter()
                .map(|tab| Data::Signature(Some(Box::new(tab.signature.clone()))))
                .collect::<Vec<_>>(),
        ))))
    } else {
        Err(anyhow!("inspect_table: provide table name as argument"))
    }
}
