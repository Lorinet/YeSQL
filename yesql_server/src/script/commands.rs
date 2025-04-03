use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use anyhow::anyhow;
use crate::database::{data_store, Data};
use crate::script::executor::ProgramContext;

pub fn message(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    for arg in args {
        println!("{}", arg.as_string().unwrap_or(format!("{:?}", arg)));
    }
    println!();
    Ok(Data::Integer(Some(0)))
}

pub fn create_database(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("create_database takes exactly one argument"));
    }
    if let Data::String(Some(dbname)) = args.first().unwrap() {
        data_store::create_database(dbname)?;

    } else {
        return Err(anyhow!("use_database: no name specified"));
    }
    Ok(Data::String(Some(String::from("Database created successfully!"))))
}


pub fn use_database(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("use_database takes exactly one argument"));
    }
    if let Data::String(Some(dbname)) = args.first().unwrap() {
        data_store::load_database(dbname)?;
        context.lock().expect("Nutex error").set_active_database(Some(dbname.as_str()))
        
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
        data_store::delete_database(dbname)?;
        context.lock().expect("Nutex error").set_active_database(None)

    } else {
        return Err(anyhow!("use_database: no name specified"));
    }
    Ok(Data::Integer(Some(0)))
}

pub fn delete_table(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("delete_table takes exactly one argument"));
    }
    if let (Some(dbname), Data::String(Some(tablename))) = (context.lock().unwrap().get_active_database(), args.first().unwrap()) {
        data_store::delete_table(dbname, tablename)?;
        context.lock().expect("Nutex error").set_active_database(None)

    } else {
        return Err(anyhow!("use_database: no name specified"));
    }
    Ok(Data::Integer(Some(0)))
}