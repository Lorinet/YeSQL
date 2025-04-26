use std::sync::{Arc, Mutex};
use anyhow::anyhow;
use crate::database::data::Data;
use crate::script::commands::database;
use crate::script::executor::ProgramContext;

pub fn yank(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 2 {
        return Err(anyhow!("yank: takes exactly 2 arguments"));
    }
    if let (Some(dbname), Data::String(Some(tablename)), keyval) = (
        context.lock().unwrap().get_active_database(),
        args.first().unwrap(),
        args.last().unwrap(),
    ) {
        let mut db_lock = database::LOADED_DATABASES.lock().expect("Mutex error");
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!("yank: database {} does not exist", dbname));
        }
        let db = db_lock.get_mut(dbname).unwrap();
        let result = db.yank(tablename.as_str(), keyval.clone())?;
        Ok(Data::Integer(Some(0)))
    } else {
        Err(anyhow!("yank: no active database"))
    }
}
