// shared contract between clients and server
//
// clients send messages to the server that follow the contract of ClientMessage
//
// server sends messages to the client that follow the contract of ServerMessage
//
// both of them use the GameState, PlayerState, and Position structs to communicate
//
// the client should handle all of the ServerMessage types on their code, and vice-versa

use std::net::{SocketAddr, ToSocketAddrs};
use std::time;
mod packet;
mod state;

//pub const SERVER_ADDR_NAME: &str = "eduardos-macbook-air.taildae696.ts.net:9999";
//pub const SERVER_ADDR_NAME: &str = "127.0.0.1:9999";
pub const HEARTBEAT_TIMEOUT_LIMIT_SECONDS: u64 = 5;
pub const HEARTBEAT_TIME_SECONDS: u64 = 1;
pub const SERVER_ADDRESS: Option<&'static str> = option_env!("SERVER_ADDRESS");
pub const TICK_TIME: time::Duration = time::Duration::from_millis(50);

pub fn get_server_addr() -> Result<SocketAddr, Box<dyn std::error::Error>> {
    let server_addr_name = if let Some(name) = SERVER_ADDRESS {
        name.trim().to_owned()
    } else {
        std::env::var("SERVER_BIND_ADDR")?
    };

    match server_addr_name
        .to_socket_addrs()?
        .find(|addr| addr.is_ipv4())
    {
        Some(server_addr) => Ok(server_addr),
        None => Err("unable to resolve server name".into()),
    }
}

pub fn is_f32_valid(x: f32) -> bool {
    !x.is_nan() && !x.is_infinite()
}

pub use packet::Serializable;
pub use state::{
    ClientMessage, ClientMessageType, GameState, PlayerState, Position, ServerMessage,
    ServerMessageType,
};
