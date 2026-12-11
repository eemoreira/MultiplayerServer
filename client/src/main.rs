use std::time::Duration;

pub mod networking;
use crate::networking::Client;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args();
    args.next();
    let addr = args.next().unwrap();
    let port = args.next().unwrap();
    let address = format!("{}:{}", addr, port);

    let timeout = Duration::from_millis(100);
    let mut client = Client::new(&address, timeout)?;
    client.simulate()?;
    println!("left!");
    Ok(())
}
