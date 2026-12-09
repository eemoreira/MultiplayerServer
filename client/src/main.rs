use shared::Position;
use std::thread;
use std::time::Duration;

pub mod networking;
use crate::networking::{Client, ClientGuard};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args();
    args.next();
    let addr = args.next().unwrap();
    let port = args.next().unwrap();
    let address = format!("{}:{}", addr, port);

    let timeout = Duration::from_secs(5);
    let client = Client::new(&address, timeout)?;

    let my_id = client.join()?;
    println!("joined with id = {}", my_id);
    std::thread::sleep(std::time::Duration::from_secs(2));
    client.update_position(Position::new(1.2, 3.1, -0.4))?;
    std::thread::sleep(std::time::Duration::from_secs(2));
    client.leave()?;
    println!("left!");

    //thread::scope(|s| -> Result<(), Box<dyn std::error::Error>> {
    //    let server_addr = shared::SERVER_ADDR;
    //    let client = &client;

    //    let handle_send = s.spawn(move || -> std::io::Result<()> {
    //        let _guard = ClientGuard::new(client);
    //        client.send_loop(server_addr)
    //    });
    //    let handle_listen = s.spawn(move || -> std::io::Result<()> {
    //        let _guard = ClientGuard::new(client);
    //        client.listen_loop()
    //    });

    //    match handle_send.join() {
    //        Err(_panic) => return Err("thread panic".into()),
    //        Ok(result) => result?,
    //    }
    //    match handle_listen.join() {
    //        Err(_panic) => return Err("thread panic".into()),
    //        Ok(result) => result?,
    //    }

    //    Ok(())
    //})?;

    Ok(())
}
