use crate::database::data::{Data, Variable};
use crate::script::commands::database;
use crate::script::executor::ProgramContext;
use anyhow::anyhow;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub fn insert(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    if args.len() != 2 {
        return Err(anyhow!("insert: takes exactly 2 arguments"));
    }

    if let (Some(dbname), Data::String(Some(tablename))) = (
        context.lock().unwrap().get_active_database(),
        args.first().unwrap(),
    ) {
        let mut db_lock = database::LOADED_DATABASES.lock().expect("Mutex error");
        if !db_lock.contains_key(dbname) {
            return Err(anyhow!("insert: database {} does not exist", dbname));
        }
        let db = db_lock.get_mut(dbname).unwrap();
        let cap = db.get_max_key(tablename)?.map(|key| key + 1);
        let signature = db
            .get_table(tablename)?
            .columns
            .iter()
            .cloned()
            .map(|col| col.signature)
            .collect::<Vec<_>>();
        let values = vec![typecheck_row(signature.as_slice(), args[1].clone(), cap)?];
        db.insert(tablename.as_ref(), values)?;
        Ok(args[1].clone())
    } else {
        Err(anyhow!("insert: no active database"))
    }
}

fn typecheck_row(
    signature: &[Variable],
    row: Data,
    autoincrement: Option<i64>,
) -> anyhow::Result<Vec<Data>> {
    //println!("{:?} {:?}", signature, row);
    let mut autoexcrement = autoincrement.unwrap_or(
        signature
            .iter()
            .filter(|sig| sig.attributes.key)
            .next()
            .map(|sig| sig.attributes.default.as_ref().map(|def| def.as_i64()))
            .flatten()
            .flatten()
            .unwrap_or(0),
    );
    match row {
        Data::List(Some(array)) => {
            todo!("typecheck_row: list to map & use the same conditions because spaghetti");
            if array.len() != signature.len() {
                return Err(anyhow!(
                    "typecheck_row: record length does not match table signature"
                ));
            }
            let mut result = vec![];
            for (index, v) in array.iter().enumerate() {
                if v.is(&signature[index].data) {
                    result.push(v.clone());
                } else {
                    return Err(anyhow!(
                        "typecheck_row: row type mismatch (expected {:?}, got {:?})",
                        &signature[index].data,
                        v
                    ));
                }
            }
            Ok(result)
        }
        Data::Map(Some(map)) => {
            let mut result = vec![];
            for sig in signature {
                if let Some(value) = map.get(&Data::String(Some(sig.name.clone()))) {
                    if !sig.attributes.nullable && !value.has_value() {
                        return Err(anyhow!(
                            "typecheck_row: non nullable value {} is explicitly null",
                            sig.name
                        ));
                    }
                    result.push(value.clone());
                } else if sig.attributes.nullable {
                    result.push(Data::none_cast(&sig.data))
                } else if sig.attributes.autoincrement {
                    result.push(Data::Integer(Some(autoexcrement)));
                    autoexcrement += 1;
                } else if let Some(default) = &sig.attributes.default {
                    result.push(default.clone());
                } else {
                    return Err(anyhow!(
                        "typecheck_row: missing value for column {}",
                        sig.name
                    ));
                }
            }
            Ok(result)
        }
        single => {
            if signature.len() != 1 {
                Err(anyhow!("typecheck_row: expected a map or list of values"))
            } else {
                let sig = &signature[0];
                Ok(vec![if single.has_value() {
                    single
                } else if sig.attributes.nullable || sig.data.has_value() {
                    sig.data.clone()
                } else {
                    return Err(anyhow!(
                        "typecheck_row: non nullable column {} is explicitly null",
                        sig.name
                    ));
                }])
            }
        }
    }
}
