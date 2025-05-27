use crate::engine;
use crate::engine::data::Data;
use crate::engine::lock_loaded_databases;
use crate::script::commands;
use crate::script::commands::database;
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use std::sync::{Arc, Mutex};

pub fn yank(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 2 {
        return Err(anyhow!("yank: takes exactly 2 arguments"));
    }
    if let (Data::String(Some(tablename)), keyval) = (args.first().unwrap(), args.last().unwrap()) {
        let mut db_lock = lock_loaded_databases();
        let (db, tran) = commands::get_database_and_tranx(context, &mut db_lock)?;
        let _ = db.yank(
            &tran,
            tablename.as_str(),
            keyval.clone(),
        )?;
        Ok(Data::Integer(Some(0)))
    } else {
        Err(anyhow!("yank: no active database"))
    }
}
