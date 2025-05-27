pub mod threadpool;
use crate::{database, script};
use crate::database::Database;
use anyhow::anyhow;
use local_ip_address::local_ip;
use log::{error, info, trace};
use once_cell::sync::Lazy;
use std::collections::BTreeMap;
use std::io::BufReader;
use std::sync::Mutex;
use std::sync::Arc;
use std::{
    io,
    io::prelude::*,
    net::{TcpListener, TcpStream},
};
use std::net::{Shutdown, SocketAddr};
use crate::script::executor::ProgramContext;

pub fn run_server() -> ! {
    info!("Starting YeSQL server...");
    let listener = TcpListener::bind("0.0.0.0:1234").unwrap();
    let pool = threadpool::ThreadPool::new(4);
    info!("Accepting clients");
    loop {
        let (stream, address) = match listener.accept() {
            Err(err) => {
                error!("Client connection error: {}", err);
                continue;
            }
            Ok((stream, address)) => (stream, address),
        };
        pool.execute(move || match handle_connection(stream, address) {
            Err(err) => {
                error!("Server error: {:?}", err);
            }
            Ok(..) => {}
        });
    }
}

fn handle_connection(mut stream: TcpStream, address: SocketAddr) -> anyhow::Result<()> {
    let context = Arc::new(Mutex::new(ProgramContext::default()));
    loop {
        let mut reader = BufReader::new(&stream);
        let mut query = vec![];
        let result = reader.read_until(0, &mut query);
        if let Err(err) = result {
            if let io::ErrorKind::ConnectionAborted | io::ErrorKind::NotConnected | io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionRefused | io::ErrorKind::ConnectionReset = err.kind() {
                info!("User session closed: {:?}", err.kind());
                return Ok(());
            } else {
                error!("Server error: {:#?}", err.kind());
            }
        }
        if query.len() == 0 {
            info!("User session closed");
            return Ok(());
        }
        query.pop();
        let query = String::from_utf8(query)?;
        if query.trim().len() == 0 {
            continue;
        }
        info!("{} - {}", address, query);
        let result = script::executor::run_query(context.clone(), query.as_str());
        let result = result.map_err(|err| serde_error::Error::new(&*err));
        let mut js = serde_cbor::to_vec(&result)?;
        let mut message = js.len().to_be_bytes().to_vec();
        message.append(&mut js);
        stream.write_all(&message)?;
        stream.flush()?;
    }
    Ok(())
}

#[macro_export]
macro_rules! redirect {
    ($target:expr) => {{
        use crate::server::http::HttpError;
        use anyhow::bail;
        bail!(HttpError::Redirect($target.to_string()))
    }};
}

#[macro_export]
macro_rules! database_conn {
    ($database:expr) => {
        &mut $database.clone().get().unwrap()
    };
}
