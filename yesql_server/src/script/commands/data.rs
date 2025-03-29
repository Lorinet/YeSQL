use std::sync::{Arc, Mutex};
use anyhow::anyhow;
use crate::database::data::Data;
use crate::script::executor::ProgramContext;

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
