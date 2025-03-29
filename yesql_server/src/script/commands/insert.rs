use std::sync::{Arc, Mutex};
use anyhow::anyhow;
use crate::database::data::{Data, Variable};
use crate::script::commands::database;
use crate::script::executor::ProgramContext;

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
