mod console;
mod history;
mod suggestions;

use crate::console::print_data_as_table;
use crate::console::Console;
use crate::history::History;
use crate::suggestions::TokenSuggestions;
use serde_error::Error;
use std::fs::{File, OpenOptions};
use std::io::{self, stdout, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::exit;
use std::{env, fs};
use std::time::{SystemTime, UNIX_EPOCH};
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

    if fancy_output {
        println!("YeSQL Client");
        println!("Type go to send query, exit to quit!");
        let mut helper_file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(Path::new("suggestions/tables.ycs"))?;
        let mut history = History::new(None);
        let mut root_suggestions = TokenSuggestions::from_file(
            &env::current_dir()?,
            Path::new("suggestions/suggestions.ycs"),
        )?;
        let mut console = Console::new();
        loop {
            let mut query = String::from("[\n");
            loop {
                console.prompt(format!("{}> ", ip).as_str());
                io::stdout().flush()?;
                let sug = root_suggestions.clone();
                let input = console.command_line(sug, &mut history);

                if input.trim() == "go" {
                    break;
                } else if input.trim() == "exit" {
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
            eprintln!("Wrote query");
            let mut length_buf = [0; 8];
            stream.read_exact(&mut length_buf)?;
            let length = u64::from_be_bytes(length_buf);
            let mut response = vec![0; length as usize];
            stream.read_exact(&mut response)?;
            let response_data =
                serde_cbor::from_slice::<Result<Data, serde_error::Error>>(&response)?;
            //println!("Response raw data: {:#?}", response_data);

            match response_data {
                Ok(data) => print_data_as_table(data),
                Err(err) => {
                    println!("Error: {:?}", err);
                }
            }
            let databases = String::from("get_databases");
            let mut query_db_bytes = databases.as_bytes().to_vec();
            query_db_bytes.push(b'\0');
            stream.write_all(&query_db_bytes)?;
            stream.flush()?;

            let mut length_buf = [0; 8];
            stream.read_exact(&mut length_buf)?;
            let length = u64::from_be_bytes(length_buf);
            println!("{}", length);
            let mut response = vec![0; length as usize];
            stream.read_exact(&mut response)?;
            let result = serde_cbor::from_slice::<Result<Data, serde_error::Error>>(&response)?;
            //println!("Response raw data: {:#?}", result);

            match result {
                Ok(Data::List(Some(list))) => {
                    //println!("Databases:");
                    for db in list.iter() {
                        if let Some(name) = db.as_string() {
                            //println!("{}", name);
                            //fs::write(suggestion_file, name+"\n")?;
                            writeln!(helper_file, "{}", name)?;
                        }
                    }
                }
                _ => {}
            }

            let mut tables = String::from("get_tables");
            let mut query_tb_bytes = tables.as_bytes().to_vec();
            query_tb_bytes.push(b'\0');
            stream.write_all(&query_tb_bytes)?;
            stream.flush()?;

            let mut length_buf = [0; 8];
            stream.read_exact(&mut length_buf)?;
            let length = u64::from_be_bytes(length_buf);
            println!("{}", length);
            let mut response = vec![0; length as usize];
            stream.read_exact(&mut response)?;
            let result = serde_cbor::from_slice::<Result<Data, serde_error::Error>>(&response)?;
            //println!("Response raw data: {:#?}", result);

            match result {
                Ok(Data::List(Some(list))) => {
                    //println!("Tables:");
                    for db in list.iter() {
                        if let Some(name) = db.as_string() {
                            //println!("{}", name);
                            //fs::write(suggestion_file, name+"\n")?;
                            writeln!(helper_file, "{}", name)?;
                        }
                    }
                }
                _ => {}
            }
        }
    } else {
        let mut buf = Vec::new();
        io::stdin().read_to_end(&mut buf)?;
        let str = str::from_utf8(&buf)?.split("\n").collect::<Vec<_>>();

        let mut query = String::from("[");
        for s in str {
            let s = s.trim();
            if !s.is_empty() && s != "go" && s != "exit" {
                query += "\n";
                query += s;
            }
        }
        query += "\n]";
        eprintln!("Running query:\n{}", query);
        let mut query_bytes = query.as_bytes().to_vec();
        query_bytes.push(b'\0');
        stream.write_all(&query_bytes)?;
        stream.flush()?;
        let start = SystemTime::now().duration_since(UNIX_EPOCH)?;
        let mut length_buf = [0; 8];
        stream.read_exact(&mut length_buf)?;
        let length = u64::from_be_bytes(length_buf);
        let mut response = vec![0; length as usize];
        stream.read_exact(&mut response)?;
        let end = SystemTime::now().duration_since(UNIX_EPOCH)?;
        let response_data = serde_cbor::from_slice::<Result<Data, serde_error::Error>>(&response)?;
        eprintln!("Query finished in {} seconds", (end - start).as_millis() as f64 / 1000.0);
        //println!("Response raw data: {:#?}", response_data);

        match response_data {
            Ok(data) => {
                print!("{}", serde_json::to_string(&data)?);
            }
            Err(err) => {
                print!("Error: {:?}", err);
            }
        }
        stdout().flush()?;
        exit(0);
    }
}
