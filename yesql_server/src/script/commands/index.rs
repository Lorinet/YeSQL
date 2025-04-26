use std::sync::{Arc, Mutex};
use anyhow::anyhow;
use crate::database::data::{Attributes, Data, Variable};
use crate::database::{Column, Table, LOADED_DATABASES};
use crate::script::executor::ProgramContext;

pub fn create_index(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 3 {
        return Err(anyhow!("create_index takes exactly 4 arguments: index name, table name, column name"));
    }
    let context_lock = context.lock().expect("Mutex error");
    let dbname = context_lock
        .get_active_database()
        .ok_or(anyhow!("no active database"))?
        .to_string();
    drop(context_lock);
    let index_name = args[0].as_string().unwrap();
    let table_name = args[1].as_string().unwrap();
    let column_name = args[2].as_string().unwrap();

    let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
    let mut db = db_lock.get_mut(dbname.as_str()).ok_or(anyhow!("Database {} doex not exist", dbname))?;
    let mut table = db.get_table(table_name.as_str())?.clone();
    let column = table.columns.iter().find(|col| col.signature.name == column_name).ok_or(anyhow!("Column {} in table {} not found!", column_name, table_name))?;

    for index in &table.indexes {
        let possible_dupe = db.get_table(index)?;
        if let Some((_, col_id)) = &possible_dupe.columns[0].signature.attributes.reference {
            if col_id == &column.id {
                return Err(anyhow!("Index {} already exists for column {} for table {}, cannot make dupe indexes!", index, &column.signature.name, &table.name));
            }
        }
    }

    let primary_key_id = db.create_id();
    let mut columns = vec![
        Column {
            id: primary_key_id,
            signature: Variable {
                name: column.signature.name.clone(),
                data: column.signature.data.clone(),
                attributes: Attributes {
                    key: true,
                    unique: true,
                    reference: Some((table_name.clone(), column.id)),
                    ..Attributes::default()
                }
            }
        },
        Column {
            id: db.create_id(),
            signature: Variable {
                name: String::from("row_id"),
                data: Data::Integer(None),
                attributes: Attributes::default(),
            }
        }
    ];
    let index = Table {
        name: index_name.clone(),
        index_to: Some(table_name.clone()),
        primary_key: Some(primary_key_id),
        columns,
        indexes: Vec::new(),
    };
    db.create_table(index)?;
    table.indexes.push(index_name.clone());
    db.modify_table(table)?;
    db.update_indexes(table_name.as_str())?;
    Ok(args[1].clone())
}

pub fn delete_index(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 1 {
        return Err(anyhow!("delete_index takes exactly one argument"));
    }
    if let (Some(dbname), Data::String(Some(tablename))) = (
        context.lock().unwrap().get_active_database(),
        args.first().unwrap(),
    ) {
        let mut db_lock = LOADED_DATABASES.lock().expect("Mutex error");
        db_lock.get_mut(dbname).ok_or(anyhow!("Database {} does not exist", dbname))?.delete_table(tablename, false)?;
    } else {
        return Err(anyhow!("delete_index: no name specified"));
    }
    Ok(Data::Integer(Some(0)))
}