mod networking;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = networking::Server::new()?;
    server.run();
    Ok(())
}
