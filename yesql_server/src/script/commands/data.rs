use crate::database::data::{Attributes, Data};
use crate::database::LOADED_DATABASES;
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use std::ops::Index;
use std::sync::{Arc, Mutex};

pub fn declare(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    for signature in args {
        if let Data::Signature(Some(variable)) = signature {
            let mut context_lock = context.lock().expect("Mutex error");
            if let None = context_lock.variables.get(variable.name.as_str()) {
                context_lock
                    .variables
                    .insert(variable.name.clone(), variable.as_ref().clone());
            } else {
                return Err(anyhow!("variable {} already exists", variable.name));
            }
        } else {
            return Err(anyhow!("let takes in variable signatures"));
        }
    }
    if args.len() == 1 {
        Ok(args[0].clone())
    } else {
        Ok(Data::List(Some(Box::new(
            args.iter().cloned().collect::<Vec<_>>(),
        ))))
    }
}

pub fn default(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 2 {
        return Err(anyhow!("default: expected 2 arguments"));
    }
    if let Data::Signature(Some(sig)) = &args[0] {
        let mut sig = sig.as_ref().clone();
        let default_data =
            Data::try_cast(&sig.data, &args[1]).ok_or(anyhow!("Invalid value {:?}", args[1]))?;
        sig.attributes = Attributes {
            key: sig.attributes.key,
            nullable: sig.attributes.nullable,
            unique: sig.attributes.unique,
            reference: sig.attributes.reference,
            default: Some(default_data),
        };
        Ok(Data::Signature(Some(Box::new(sig))))
    } else {
        Err(anyhow!("default: expected signature"))
    }
}

pub fn key(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("default: expected 1 argument"));
    }
    if let Data::Signature(Some(sig)) = &args[0] {
        let mut sig = sig.as_ref().clone();
        sig.attributes = Attributes {
            key: true,
            nullable: sig.attributes.nullable,
            unique: sig.attributes.unique,
            reference: sig.attributes.reference,
            default: sig.attributes.default,
        };
        Ok(Data::Signature(Some(Box::new(sig))))
    } else {
        Err(anyhow!("default: expected signature"))
    }
}

pub fn reference(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 3 {
        return Err(anyhow!("default: expected 2 arguments"));
    }
    if let (Some(dbname), Data::Signature(Some(sig)), Some(tablename), Some(columnname)) = (
        context.lock().unwrap().get_active_database(),
        &args[0],
        &args[1].as_string(),
        &args[2].as_string(),
    ) {
        let mut sig = sig.as_ref().clone();
        let table;
        let db_lock = LOADED_DATABASES.lock().expect("Mutex error");
        if db_lock.contains_key(dbname) {
            table = db_lock.get(dbname).unwrap().get_table(tablename)?;
        } else {
            return Err(anyhow!("Database {} does not exist", dbname));
        }
        let col_id = table
            .columns
            .iter()
            .find(|column| column.signature.name == sig.name)
            .ok_or(anyhow!(
                "Column {} not found in table {}",
                columnname,
                tablename
            ))?
            .id;
        sig.attributes = Attributes {
            key: sig.attributes.key,
            nullable: sig.attributes.nullable,
            unique: sig.attributes.unique,
            reference: Some((tablename.to_string(), col_id)),
            default: sig.attributes.default,
        };
        Ok(Data::Signature(Some(Box::new(sig))))
    } else {
        Err(anyhow!(
            "reference: expected signature, table name and column name"
        ))
    }
}

pub fn get(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 2 {
        return Err(anyhow!("take: expected 2 arguments"));
    }
    match (&args[0], &args[1]) {
        (Data::List(Some(array)), Data::Integer(Some(index))) => array
            .get(index.clone() as usize)
            .cloned()
            .ok_or(anyhow!("List index out of bounds")),
        (Data::Map(Some(map)), key) => map.get(key).cloned().ok_or(anyhow!("Key not found in map")),
        (Data::String(Some(string)), Data::Integer(Some(index))) => string
            .chars()
            .nth(index.clone() as usize)
            .map(|char| Data::String(Some(String::from(char))))
            .ok_or(anyhow!("String index out of bounds")),
        _ => Err(anyhow!(
            "take: expected array, map or string with valid indexes"
        )),
    }
}
