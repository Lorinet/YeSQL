mod console;
mod history;
mod suggestions;
use crate::console::print_data_as_table;
use crate::console::Console;
use crate::history::History;
use crate::suggestions::TokenSuggestions;
use std::env;
use std::fs::File;
use std::io;
use std::io::{BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::exit;
use yesql_server;
use yesql_server::engine::data::Data;

fn main() -> anyhow::Result<()> {
    let args = env::args().collect::<Vec<_>>();
    if args.len() < 2 {
        println!("Usage: {} <ip:port>", args[0]);
        exit(0);
    }
    let fancy_output = !args.contains(&String::from("-r"));

    let ip = &args[1];
    let mut stream = TcpStream::connect(ip)?;

    println!("YeSQL Client");
    println!("Type go to send query, exit to quit!");

    let suggestion_file = Path::new("suggestions/suggestions.ycs");

    let mut file = File::open(suggestion_file)?;
    let reader = BufReader::new(&mut file);

    let current_folder = env::current_dir()?;
    let mut history = History::new(None);
    //let mut root_suggestions = TokenSuggestions::default();
    let root_suggestions = TokenSuggestions::from_file(&current_folder, suggestion_file)?;
    let mut console = Console::new();
    let reader = BufReader::new(file);
    loop {
        let mut query = String::from("[\n");
        loop {
            console.prompt(format!("{}> ", ip).as_str());
            io::stdout().flush()?;
            let input = console.command_line(root_suggestions.clone(), &mut history);

            if input == "go" {
                break;
            } else if input == "exit" {
                exit(0);
            }
            query += &input;
            query += "\n";
        }
        query += "]";

        let mut query_bytes = query.as_bytes().to_vec();
        query_bytes.push(b'\0');
        stream.write_all(&query_bytes)?;
        stream.flush()?;
        let mut length_buf = [0; 8];
        stream.read_exact(&mut length_buf)?;
        let length = u64::from_be_bytes(length_buf);
        let mut response = vec![0; length as usize];
        stream.read_exact(&mut response)?;
        let response_data = serde_cbor::from_slice::<Result<Data, serde_error::Error>>(&response)?;
        // println!("{:#?}", response_data);

        match response_data {
            Ok(data) => {
                if fancy_output {
                    print_data_as_table(data)
                } else {
                    println!("{:#?}", data)
                }
            }
            Err(err) => println!("Error: {:?}\nRaw response: {}", err, unsafe {
                str::from_utf8_unchecked(&response)
            }),
        }
    }
    //Ok(())
}
