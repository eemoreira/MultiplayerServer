// serialization and deserialization

// no bitpacking yet!
//
// ClientMessage
// ┌────────────────┬─────────────────────────────────────────────────────────────┐
// │    Variant     │                       Bytes                                 │
// ├────────────────┼─────────────────────────────────────────────────────────────┤
// │ Join           │ [0]: 1 byte                                                 │
// ├────────────────┼─────────────────────────────────────────────────────────────┤
// │ Leave          │ [1]: 1 byte                                                 │
// ├────────────────┼─────────────────────────────────────────────────────────────│
// │ HeartBeat      │ [2]: 1 byte                                                 │
// ├────────────────┼─────────────────────────────────────────────────────────────┤
// │ UpdatePosition │ ([3], 1 byte) + x (i64, 8 bytes) + y (8) + z (8) = 25 bytes │
// └────────────────┴─────────────────────────────────────────────────────────────┘
//
// ServerMessage
//
// ┌────────────┬─────────────────────────────────────────┐
// │  Variant   │                  Bytes                  │
// ├────────────┼─────────────────────────────────────────┤
// │ Hello      │ [0] + id (u32, 4 bytes) = 5 bytes       │
// ├────────────┼─────────────────────────────────────────┤
// │ WorldState │ [1] + count (u16) + count × PlayerState │
// └────────────┴─────────────────────────────────────────┘

use crate::ClientMessage;
use crate::GameState;
use crate::PlayerState;
use crate::Position;
use crate::ServerMessage;

use std::io::{Read, Write};

pub trait Serializable {
    fn serialize(&self, bytes: &mut Vec<u8>) -> std::io::Result<usize>;
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<Self>
    where
        Self: Sized;
}

impl Serializable for u8 {
    fn serialize(&self, bytes: &mut Vec<u8>) -> std::io::Result<usize> {
        bytes.write(&self.to_le_bytes())
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<u8> {
        let mut buf = [0; 1];
        bytes.read_exact(&mut buf)?;
        let result = u8::from_le_bytes(buf);
        Ok(result)
    }
}

impl Serializable for i64 {
    fn serialize(&self, bytes: &mut Vec<u8>) -> std::io::Result<usize> {
        bytes.write(&self.to_le_bytes())
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<i64> {
        let mut buf = [0; 8];
        bytes.read_exact(&mut buf)?;
        let result = i64::from_le_bytes(buf);
        Ok(result)
    }
}

impl Serializable for u32 {
    fn serialize(&self, bytes: &mut Vec<u8>) -> std::io::Result<usize> {
        bytes.write(&self.to_le_bytes())
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<u32> {
        let mut buf = [0; 4];
        bytes.read_exact(&mut buf)?;
        let result = u32::from_le_bytes(buf);
        Ok(result)
    }
}

impl Serializable for Position {
    fn serialize(&self, bytes: &mut Vec<u8>) -> std::io::Result<usize> {
        [
            bytes.write(&self.x().to_le_bytes()),
            bytes.write(&self.y().to_le_bytes()),
            bytes.write(&self.z().to_le_bytes()),
        ]
        .into_iter()
        .sum()
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<Position> {
        let x = i64::deserialize(bytes)?;
        let y = i64::deserialize(bytes)?;
        let z = i64::deserialize(bytes)?;
        Ok(Position::new(x, y, z))
    }
}

impl Serializable for PlayerState {
    fn serialize(&self, bytes: &mut Vec<u8>) -> std::io::Result<usize> {
        let pos_bytes = self.pos().serialize(bytes)?;
        let id_bytes = self.id().serialize(bytes)?;
        Ok(pos_bytes + id_bytes)
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<PlayerState> {
        let pos = Position::deserialize(bytes)?;
        let id = u32::deserialize(bytes)?;
        Ok(PlayerState::new(pos, id))
    }
}

impl Serializable for GameState {
    fn serialize(&self, bytes: &mut Vec<u8>) -> std::io::Result<usize> {
        let length = self.players().len() as u32;
        let length_bytes = length.serialize(bytes)?;
        let players_bytes = self
            .players()
            .into_iter()
            .map(|player| player.serialize(bytes))
            .sum::<std::io::Result<usize>>()?;
        Ok(length_bytes + players_bytes)
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<GameState> {
        let length = u32::deserialize(bytes)?;
        let players = (0..length)
            .map(|_| PlayerState::deserialize(bytes))
            .collect::<std::io::Result<Vec<PlayerState>>>()?;

        Ok(GameState::new(players))
    }
}

impl Serializable for ClientMessage {
    fn serialize(&self, bytes: &mut Vec<u8>) -> std::io::Result<usize> {
        match self {
            ClientMessage::Join() => (0 as u8).serialize(bytes),
            ClientMessage::Leave() => (1 as u8).serialize(bytes),
            ClientMessage::HeartBeat() => (2 as u8).serialize(bytes),
            ClientMessage::UpdatePosition(pos) => {
                let one_byte = (3 as u8).serialize(bytes)?;
                let pos_bytes = pos.serialize(bytes)?;
                Ok(one_byte + pos_bytes)
            }
        }
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<ClientMessage> {
        let msg_type = u8::deserialize(bytes)?;
        match msg_type {
            0 => Ok(ClientMessage::Join()),
            1 => Ok(ClientMessage::Leave()),
            2 => Ok(ClientMessage::HeartBeat()),
            3 => {
                let pos = Position::deserialize(bytes)?;
                Ok(ClientMessage::UpdatePosition(pos))
            }
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "unexpected client message type",
            )),
        }
    }
}

impl Serializable for ServerMessage {
    fn serialize(&self, bytes: &mut Vec<u8>) -> std::io::Result<usize> {
        match self {
            ServerMessage::WorldState(game_state) => {
                let one_byte = (0 as u8).serialize(bytes)?;
                let game_state_bytes = game_state.serialize(bytes)?;

                Ok(one_byte + game_state_bytes)
            }
            ServerMessage::Hello(id) => {
                let one_byte = (1 as u8).serialize(bytes)?;
                let id_bytes = id.serialize(bytes)?;
                Ok(one_byte + id_bytes)
            }
        }
    }

    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<ServerMessage> {
        let msg_type = u8::deserialize(bytes)?;
        match msg_type {
            0 => {
                let game_state = GameState::deserialize(bytes)?;
                Ok(ServerMessage::WorldState(game_state))
            }
            1 => {
                let id = u32::deserialize(bytes)?;
                Ok(ServerMessage::Hello(id))
            }
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "unexpected server message type",
            )),
        }
    }
}
