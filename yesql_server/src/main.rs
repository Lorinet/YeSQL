use std::env;
use std::process::exit;
use yesql_server::database::data::Data;
use yesql_server::server;

extern crate yesql_server;

fn main() -> ! {
    /*let file = fs::read_to_string("hello.yes")?;
    let script = script::dismangler::dismangle_script(&file)?;
    println!("PROGRAM CODE TREE:\n{:#?}", script);
    let program = script::executor::ProgramContext::from_dismangled_script(None, script);
    script::executor::ProgramContext::evaluate(program, &[])?;*/
    unsafe {
        env::set_var("RUST_BACKTRACE", "1");
        env::set_var("RUST_LOG", "info");
    }
    env_logger::init();
    server::run_server()
}