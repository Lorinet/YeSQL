use crate::database::data::Data;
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
        sig.data = Data::try_cast(&sig.data, &args[1]).ok_or(anyhow!("Invalid value {:?}", args[1]))?;
        Ok(Data::Signature(Some(Box::new(sig))))
    } else {
        Err(anyhow!("default: expected signature"))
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
        _ => Err(anyhow!("take: expected array, map or string with valid indexes"))
    }
}
