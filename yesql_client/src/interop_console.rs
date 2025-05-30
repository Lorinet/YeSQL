use std::io::{stdin, stdout, BufRead, BufReader, Write};
pub fn read_line() -> String {
        let mut out = Vec::new();
        let mut bufread = BufReader::new(stdin());
        bufread.read_until(b'\n', &mut out).unwrap();
        str::from_utf8(&out[..out.len() - 1]).unwrap().to_string()
    }

    pub fn respond(data: String) {
        stdout().write_all(data.as_bytes()).unwrap();
        stdout().write_all(b"\0").unwrap();
        stdout().flush().unwrap();
    }