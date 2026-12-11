// shared contract between clients and server
//
// clients send messages to the server that follow the contract of ClientMessage
//
// server sends messages to the client that follow the contract of ServerMessage
//
// both of them use the GameState, PlayerState, and Position structs to communicate
//
// the client should handle all of the ServerMessage types on their code, and vice-versa

pub const SERVER_ADDR: &str = "127.0.0.1:9999";
pub const HEARTBEAT_TIMEOUT_LIMIT_SECONDS: u64 = 5;
pub const HEARTBEAT_TIME_SECONDS: u64 = 1;
mod packet;
mod state;

pub use packet::Serializable;
pub use state::{
    ClientMessage, ClientMessageType, GameState, PlayerState, Position, ServerMessage,
    ServerMessageType,
};
