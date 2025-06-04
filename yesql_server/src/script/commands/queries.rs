use crate::engine;
use crate::engine::data::{Data, Opaque};
use crate::engine::lock_loaded_databases;
use crate::script::commands;
use crate::script::commands::database;
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use std::sync::{Arc, Mutex};

pub fn select(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() < 1 || args.len() > 2 {
        return Err(anyhow!("select: takes exactly 1 or 2 arguments"));
    }
    if let Data::String(Some(tablename)) = &args[0] {
        let mut db_lock = lock_loaded_databases();
        let (db, tran) = commands::get_database_and_tranx(context.clone(), &mut db_lock)?;
        let result = db.create_select(
            &tran,
            context.clone(),
            tablename.as_str(),
            args.get(1).cloned(),
        )?;
        Ok(Data::Opaque(Some(Opaque::QueryPipeline(result))))
    } else {
        Err(anyhow!("select: no active database"))
    }
}

pub fn join(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    println!("join: {:?}", args);
    if args.len() != 3 {
        return Err(anyhow!("join: takes exactly 3 arguments"));
    }
    if let (
        Data::Opaque(Some(Opaque::QueryPipeline(left))),
        Data::String(Some(tablename)),
        join_filter,
    ) = (&args[0], &args[1], &args[2])
    {
        let mut db_lock = lock_loaded_databases();
        let (db, tran) = commands::get_database_and_tranx(context.clone(), &mut db_lock)?;
        let result = db.create_join(
            &tran,
            context.clone(),
            left.clone(),
            tablename.as_str(),
            join_filter.clone(),
            false,
            false,
        )?;
        Ok(Data::Opaque(Some(Opaque::QueryPipeline(result))))
    } else {
        Err(anyhow!("join: no active database"))
    }
}

pub fn left_join(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    println!("join: {:?}", args);
    if args.len() != 3 {
        return Err(anyhow!("join: takes exactly 3 arguments"));
    }
    if let (
        Data::Opaque(Some(Opaque::QueryPipeline(left))),
        Data::String(Some(tablename)),
        join_filter,
    ) = (&args[0], &args[1], &args[2])
    {
        let mut db_lock = lock_loaded_databases();
        let (db, tran) = commands::get_database_and_tranx(context.clone(), &mut db_lock)?;
        let result = db.create_join(
            &tran,
            context.clone(),
            left.clone(),
            tablename.as_str(),
            join_filter.clone(),
            true,
            false,
        )?;
        Ok(Data::Opaque(Some(Opaque::QueryPipeline(result))))
    } else {
        Err(anyhow!("join: no active database"))
    }
}


pub fn reduce(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    println!("reduce: {:?}", args);
    if args.len() != 2 {
        return Err(anyhow!("reduce: takes exactly 2 arguments"));
    }
    if let (
        Data::Opaque(Some(Opaque::QueryPipeline(left))),
        reduction_proc,
    ) = (&args[0], &args[1])
    {
        let mut db_lock = lock_loaded_databases();
        let (db, tran) = commands::get_database_and_tranx(context.clone(), &mut db_lock)?;
        let result = db.create_reduce(
            left.clone(),
            reduction_proc.clone(),
        )?;
        Ok(Data::Opaque(Some(Opaque::QueryPipeline(result))))
    } else {
        Err(anyhow!("reduce: no active database"))
    }
}

pub fn sort(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    println!("sort: {:?}", args);
    if args.len() != 2 {
        return Err(anyhow!("reduce: takes exactly 2 arguments"));
    }
    if let (
        Data::Opaque(Some(Opaque::QueryPipeline(left))),
        sort_proc,
    ) = (&args[0], &args[1])
    {
        let mut db_lock = lock_loaded_databases();
        let (db, tran) = commands::get_database_and_tranx(context.clone(), &mut db_lock)?;
        let result = db.create_sort(
            left.clone(),
            sort_proc.clone(),
        )?;
        Ok(Data::Opaque(Some(Opaque::QueryPipeline(result))))
    } else {
        Err(anyhow!("sort: no active database"))
    }
}

pub fn filter(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    println!("filter: {:?}", args);
    if args.len() != 2 {
        return Err(anyhow!("reduce: takes exactly 2 arguments"));
    }
    if let (
        Data::Opaque(Some(Opaque::QueryPipeline(left))),
        filter_proc,
    ) = (&args[0], &args[1])
    {
        let mut db_lock = lock_loaded_databases();
        let (db, tran) = commands::get_database_and_tranx(context.clone(), &mut db_lock)?;
        let result = db.create_filter(
            context.clone(),
            left.clone(),
            filter_proc.clone(),
        )?;
        Ok(Data::Opaque(Some(Opaque::QueryPipeline(result))))
    } else {
        Err(anyhow!("filter: no active database"))
    }
}

pub fn collect(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("colelct: takes exactly 1 argument"));
    }
    if let Data::Opaque(Some(Opaque::QueryPipeline(pipeline))) = &args[0] {
        let mut db_lock = lock_loaded_databases();
        let (db, tran) = commands::get_database_and_tranx(context.clone(), &mut db_lock)?;
        let result = db.run_query(&tran, pipeline.clone())?;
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
