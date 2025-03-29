pub mod http;
pub mod threadpool;

use anyhow::anyhow;
use log::{error, info, warn};
use once_cell::sync::Lazy;
use std::{collections::BTreeMap, env};
use std::fs::File;
use std::path::PathBuf;
use std::{
    collections::HashMap,
    error::Error,
    fs,
    io::{prelude::*, BufReader},
    net::{TcpListener, TcpStream},
    sync::*,
    thread,
    time::Duration,
};
use crate::{database, script};
use self::http::{HttpError, ParameterValue};

static CONTENT_TYPES: Lazy<BTreeMap<&str, &str>> = Lazy::new(|| {
    BTreeMap::from([
        ("html", "text/html; charset=utf-8"),
        ("txt", "text/plain"),
        ("ttf", "font/ttf"),
        ("ico", "image/x-icon"),
        ("js", "text/javascript; charset=utf-8"),
        ("json", "application/json"),
        ("css", "text/css; charset=utf-8"),
    ])
});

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
        pool.execute(move || {
            if let Err(err) = handle_connection(stream) {
                error!("Server error: {:?}", err);
            }
        });
    }
}

fn handle_connection(mut stream: TcpStream) -> anyhow::Result<()> {
    let request = http::HttpRequest::read_from_stream(&stream)?;
    //info!("Read request: {:#?}", request);
    let mut parts = request.route.split('/');
    parts.next();

    let Ok(request_type) = parts.next().ok_or(anyhow!("Invalid request")) else {
        error_response(
            &mut stream,
            "Invalid request",
            None,
        )?;
        return Ok(());
    };

    
    if request_type == "query" {
        let res = serve_query(request.body).map_err(|err| serde_error::Error::new(&*err));
        let js = serde_json::to_vec(&res)?;
        let bin = serde_cbor::ser::to_vec(&res)?;
        println!("Binary: {:?}\nString: {}", bin, unsafe {str::from_utf8_unchecked(&bin)});
        respond(
            &mut stream,
            200,
            *CONTENT_TYPES.get("json").unwrap(),
            js.as_slice(),
        )?;
    } else {
        error_response(
            &mut stream,
            &format!("Invalid request type: {}", request_type),
            None,
        )?;
    }
    Ok(())
}

fn serve_query(body: Option<Vec<u8>>) -> anyhow::Result<database::data::Data> {
    if let Some(body) = body {
        let query = String::from_utf8(body)?;
        let result = script::executor::run_script(query.as_str());
        info!("Query complete: {:?}", result);
        result
    } else {
        Err(anyhow!("Invalid request: Body missing"))
    }
}

fn error_response(
    stream: &mut TcpStream,
    message: &str,
    backtrace: Option<String>,
) -> anyhow::Result<()> {
    respond(
        stream,
        500,
        *CONTENT_TYPES.get("txt").unwrap(),
        format!(
            "{}\n{}",
            message,
            backtrace.or(Some(String::new())).unwrap()
        )
        .as_bytes(),
    )
}

fn respond(
    stream: &mut TcpStream,
    status_code: i32,
    content_type: &str,
    contents: &[u8],
) -> anyhow::Result<()> {
    let response = if status_code == 307 {
        format!("{}\r\nLocation: {}\r\n\r\n", "HTTP/1.1 307 OK", unsafe {
            std::str::from_utf8_unchecked(contents)
        },)
    } else {
        format!(
            "{}\r\nContent-Length: {}\r\nContent-Type: {}\r\nAccess-Control-Allow-Origin: *\r\n\r\n{}",
            format!("HTTP/1.1 {} OK", status_code),
            contents.len(),
            content_type,
            unsafe { std::str::from_utf8_unchecked(contents) },
        )
    };
    stream.write_all(response.as_bytes())?;
    stream.flush()?;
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
