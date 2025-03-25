use std::fs;
use yesql_server::{script, server};

extern crate yesql_server;

fn main() -> ! {
    /*let file = fs::read_to_string("hello.yes")?;
    let script = script::dismangler::dismangle_script(&file)?;
    println!("PROGRAM CODE TREE:\n{:#?}", script);
    let program = script::executor::ProgramContext::from_dismangled_script(None, script);
    script::executor::ProgramContext::evaluate(program, &[])?;*/
    server::run_server()
}