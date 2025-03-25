use std::io;

fn main() -> anyhow::Result<()> {
    println!("YeSQL Client");
    loop {
        print!("> ");
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let respo = ureq::post("http://localhost:735507/query").send(input)?.body_mut().read_to_string()?;
        println!("result: {}", respo);
    }
}
