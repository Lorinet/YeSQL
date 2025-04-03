use std::io;
use std::io::Write;
use std::process::exit;

fn main() -> anyhow::Result<()> {
    println!("YeSQL Client");
    println!("Type go to send query, exit to quit!");
    loop {
        let mut query = String::new();
        let mut input;
        loop {
            //print!("> ");
            io::stdout().flush()?;
            input = String::new();
            io::stdin().read_line(&mut input)?;
            input = input.trim().to_string();
            if input == "go" {
                break;
            } else if input == "exit" {
                exit(0);
            }
            query += input.as_str();
            query += "\n";
        };
        let respo = ureq::post("http://localhost:1234/query").header("content-type", "text/plain").send(query).map(|mut respo| respo.body_mut().read_to_vec())??;
        println!("{:#?}", serde_cbor::from_slice::<Result<yesql_server::database::data::Data, serde_error::Error>>(&respo)?);
    }
}
