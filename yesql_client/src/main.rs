mod console;
mod history;
mod suggestions;
use std::io;
use std::io::{BufReader, Write};
use std::path::Path;
use std::process::exit;
use crate::console::Console;
use crate::history::History;
use crate::suggestions::TokenSuggestions;
use std::fs::File;
use std::env;
use yesql_server;

fn main() -> anyhow::Result<()> {
    println!("YeSQL Client");
    println!("Type go to send query, exit to quit!");

    let suggestion_file = Path::new("suggestions/suggestions.ycs");

    match env::current_dir() {
        Ok(path) => println!("Current directory: {}", path.display()),
        Err(e) => println!("Error getting current directory: {}", e),
    }

    if suggestion_file.exists() {
        println!("File exists.");
    } else {
        println!("File does not exist.");
    }

    match File::open(suggestion_file) {
        Ok(_) => println!("File exists and can be opened."),
        Err(err) => println!("Cannot open file: {}", err),
    }

    let mut file = File::open(suggestion_file)?;
    let reader = BufReader::new(&mut file);

    let current_folder = env::current_dir()?;
    let mut history = History::new(None);
    //let mut root_suggestions = TokenSuggestions::default();
    let root_suggestions = TokenSuggestions::from_file(&current_folder, suggestion_file)?;
    let mut console = Console::new();
    let reader = BufReader::new(file);

    loop {
        let mut query = String::new();
        loop {
            print!("> ");
            io::stdout().flush()?;
            let input = console.command_line(root_suggestions.clone(), &mut history);

            if input == "go" {
                break;
            } else if input == "exit" {
                exit(0);
            }
            query += &input;
            query += "\n";
        };
        let respo = ureq::post("http://localhost:1234/query").header("content-type", "text/plain").send(query).map(|mut respo| respo.body_mut().read_to_vec())??;
        let respo_de = serde_cbor::from_slice::<Result<yesql_server::database::data::Data, serde_error::Error>>(&respo)?;
        println!("{:#?}", respo_de);
    }
    //Ok(())
}

