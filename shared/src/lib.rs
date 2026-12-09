// shared contract between clients and server
//
// clients send messages to the server that follow the contract of ClientMessage
//
// server sends messages to the client that follow the contract of ServerMessage
//
// both of them use the Event enum as well as GameState, PlayerState, and Position structs to communicate
//
// the client should handle all of the ServerMessage types on their code, and vice-versa

pub const SERVER_ADDR: &str = "127.0.0.1:9999";
mod packet;
mod state;

pub use packet::Serializable;
pub use state::{ClientMessage, ClientMessageType, ServerMessageType, GameState, PlayerState, Position, ServerMessage};
