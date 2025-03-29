use std::sync::{Arc, Mutex};
use anyhow::anyhow;
use crate::database::data::Data;
use crate::script::commands::database;
use crate::script::executor::ProgramContext;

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
