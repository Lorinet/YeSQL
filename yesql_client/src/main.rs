mod console;
mod history;
mod interop_console;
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
    }

    let mut suggestion_file = Path::new("suggestions/suggestions.ycs");
    let mut file = None;
    let mut helper_file = Path::new("suggestions/tables.ycs");
    let mut h_file = None;
    let mut current_folder = env::current_dir()?;
    let mut history = None;
    let mut root_suggestions =None;
    let mut console = None;
    if fancy_output {
        suggestion_file = Path::new("suggestions/suggestions.ycs");
        file =Some(File::open(suggestion_file)?);
         helper_file = Path::new("suggestions/tables.ycs");
          h_file = Some( OpenOptions::new()
            .create(true)
            .append(true)
            .open(helper_file)?);
         current_folder = env::current_dir()?;
          history = Some(History::new(None));
         root_suggestions =Some(TokenSuggestions::from_file(&current_folder, suggestion_file)?);
          console = Some(Console::new());
    }

    loop {
        let mut query = String::from("[\n");
        loop {
            if fancy_output {
                console.as_mut().unwrap().prompt(format!("{}> ", ip).as_str());
                io::stdout().flush()?;
            }
            let input = if fancy_output {
                console.as_mut().unwrap().command_line(root_suggestions.clone().unwrap(), history.as_mut().unwrap())
            } else {
                interop_console::read_line()
            };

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
        //println!("Response raw data: {:#?}", response_data);

        match response_data {
            Ok(data) => {
                if fancy_output {
                    print_data_as_table(data)
                } else {
                    println!("{}", serde_json::to_string(&data)?);
                    stdout().write_all(b"\0")?;
                    stdout().flush()?;
                }
            }
            Err(err) => {
                println!("Error: {:?}", err);
                if !fancy_output {
                    stdout().write_all(b"\0")?;
                    stdout().flush()?;
                }
            }
        }
        if fancy_output {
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
                            writeln!(h_file.as_ref().unwrap(), "{}", name)?;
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
                            writeln!(h_file.as_ref().unwrap(), "{}", name)?;
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
