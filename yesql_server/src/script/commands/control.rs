use std::sync::{Arc, Mutex};
use crate::database::data::Data;
use crate::script::executor::ProgramContext;

pub fn message(context: Arc<Mutex<ProgramContext>>, args: &[Data]) -> anyhow::Result<Data> {
    for arg in args {
        println!("{}", arg.as_string().unwrap_or(format!("{:?}", arg)));
    }
    println!();
    Ok(Data::Integer(Some(0)))
}
