use crate::database::data::Data;
use crate::database::query::QueryPipeline;
use crate::script::commands::database;
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use std::sync::{Arc, Mutex};

pub fn select(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() < 1 || args.len() > 2 {
        return Err(anyhow!("read: takes exactly 1 or 2 arguments"));
    }
    if let (Some(dbname), Data::String(Some(tablename))) = (
        context.lock().unwrap().get_active_database(),
        &args[0],
    ) {
        let mut db_lock = database::LOADED_DATABASES.lock().expect("Mutex error");
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!("read: database {} does not exist", dbname));
        }
        let db = db_lock.get_mut(dbname).unwrap();
        let result = if let Some(filter) = args.get(1) {
            db.filter(context.clone(), tablename.as_str(), filter.clone())?
        } else {
            db.select(tablename.as_str())?
        };
        Ok(Data::List(Some(Box::new(
            result
                .iter()
                .map(|row| Data::List(Some(Box::new(row.iter().cloned().collect()))))
                .collect(),
        ))))
    } else {
        Err(anyhow!("read: no active database"))
    }
}

pub fn filter_test(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    let mut db_lock = database::LOADED_DATABASES.lock().expect("Mutex error");
    let db = db_lock.get_mut("indexdb").unwrap();

    let result = db.filter(context.clone(), "Cars", args[0].clone())?;

    Ok(Data::List(Some(Box::new(
        result
            .iter()
            .map(|row| Data::List(Some(Box::new(row.iter().cloned().collect()))))
            .collect(),
    ))))
}
