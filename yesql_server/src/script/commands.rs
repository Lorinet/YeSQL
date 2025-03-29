use crate::database;
use crate::database::data::Data;
use crate::database::{Database, DATA_FOLDER, LOADED_DATABASES};
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use std::fs;
use std::sync::{Arc, Mutex};

pub fn message(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    for arg in args {
        println!("{}", arg.as_string().unwrap_or(format!("{:?}", arg)));
    }
    println!();
    Ok(Data::Integer(Some(0)))
}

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
        Ok(Data::Array {
            prototype: Box::new(args[0].clone()),
            value: Some(Box::new(args.iter().cloned().collect::<Vec<_>>())),
        })
    }
}

pub fn default(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 2 {
        return Err(anyhow!("default: expected 2 arguments"));
    }
    if let Data::Signature(Some(sig)) = &args[0] {
        let mut sig = sig.as_ref().clone();
        sig.data = args[1].clone();
        Ok(Data::Signature(Some(Box::new(sig))))
    } else {
        Err(anyhow!("default: expected signature"))
    }
}

pub fn create_database(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("create_database takes exactly one argument"));
    }
    if let Data::String(Some(dbname)) = args.first().unwrap() {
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
            columns.push(database::Column {
                signature: sig.as_ref().clone(),
                foreign_key: None,
            });
        } else {
            return Err(anyhow!("invalid column signature"));
        }
    }
    println!("cols: {:#?}", columns);
    let table = database::Table {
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

pub fn use_database(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("use_database takes exactly one argument"));
    }
    if let Data::String(Some(dbname)) = args.first().unwrap() {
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
        context
            .lock()
            .expect("Nutex error")
            .set_active_database(Some(dbname))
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
        let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
        if db_lock.contains_key(dbname) {
            db_lock.remove(dbname);
            let file = DATA_FOLDER
                .join(dbname.to_string())
                .join(dbname.to_string() + ".ysd");
            fs::remove_file(&file)?;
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

pub fn get_databases(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 0 {
        return Err(anyhow!("get_databases ain't taking no arguments"));
    }
    Ok(Data::Array {
        prototype: Box::new(Data::String(None)),
        value: Some(Box::new(
            fs::read_dir(&*DATA_FOLDER)?
                .filter(|dir| dir.is_ok())
                .filter(|dir| dir.as_ref().unwrap().path().is_dir())
                .map(|dir| dir.unwrap().file_name().to_str().unwrap().to_string())
                .map(|tab| Data::String(Some(tab.clone())))
                .collect::<Vec<_>>(),
        )),
    })
}

pub fn insert(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 2 {
        return Err(anyhow!("insert: takes exactly 2 arguments"));
    }
    let values = match &args[1] {
        Data::Array { prototype, value } => value
            .as_ref()
            .map(|v| {
                v.iter()
                    .map(|bx| {
                        if let Data::Array {
                            prototype,
                            value: Some(row),
                        } = bx
                        {
                            row.iter().cloned().collect::<Vec<Data>>()
                        } else {
                            vec![bx.clone()]
                        }
                    })
                    .collect::<Vec<Vec<Data>>>()
            })
            .unwrap_or_default(),
        _ => vec![vec![args[1].clone()]],
    };
    if let (Some(dbname), Data::String(Some(tablename))) = (
        context.lock().unwrap().get_active_database(),
        args.first().unwrap(),
    ) {
        let mut db_lock = database::LOADED_DATABASES.lock().expect("Mutex error");
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!("insert: database {} does not exist", dbname));
        }
        let db = db_lock.get_mut(dbname).unwrap();
        db.insert(tablename.as_ref(), values)?;
        Ok(args[1].clone())
    } else {
        Err(anyhow!("insert: no active database"))
    }
}

pub fn select(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("read: takes exactly 1 argument"));
    }
    if let (Some(dbname), Data::String(Some(tablename))) = (
        context.lock().unwrap().get_active_database(),
        args.first().unwrap(),
    ) {
        let mut db_lock = database::LOADED_DATABASES.lock().expect("Mutex error");
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!("read: database {} does not exist", dbname));
        }
        let db = db_lock.get_mut(dbname).unwrap();
        let result = db.select(tablename.as_str())?;
        Ok(Data::Array {
            prototype: Box::new(Data::Integer(None)),
            value: Some(Box::new(
                result
                    .iter()
                    .map(|row| Data::Array {
                        prototype: Box::new(row[0].clone()),
                        value: Some(Box::new(row.iter().cloned().collect())),
                    })
                    .collect(),
            )),
        })
    } else {
        Err(anyhow!("read: no active database"))
    }
}
