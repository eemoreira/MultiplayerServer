// serialization and deserialization

// no bitpacking yet!
//
// ClientMessage
// ┌─────────────────────┬─────────────────────────────────────────────────────────────┐
// │    Variant          │                       Bytes                                 │
// ├─────────────────────┼─────────────────────────────────────────────────────────────┤
// │ Join                │ [0]: 1 byte                                                 │
// ├─────────────────────┼─────────────────────────────────────────────────────────────┤
// │ Leave               │ [1]: 1 byte                                                 │
// ├─────────────────────┼─────────────────────────────────────────────────────────────┤
// │ HeartBeat           │ [2]: 1 byte                                                 │
// ├─────────────────────┼─────────────────────────────────────────────────────────────┤
// │ UpdatePosition      │ ([3], 1 byte) + x (f32, 4 bytes) + y (4) + z (4) = 13 bytes │
// ├─────────────────────┼─────────────────────────────────────────────────────────────┤
// │ TransformPosition   │ ([4], 1 byte) + x (f32, 4 bytes) + y (4) + z (4)            │
// │                     │   + yaw (f32, 4 bytes) + pitch (f32, 4 bytes) = 21 bytes    │
// ├─────────────────────┼─────────────────────────────────────────────────────────────┤
// │ SetModel            │ ([5], 1 byte) + model_id (u8, 1 byte) = 2 bytes             │
// └─────────────────────┴─────────────────────────────────────────────────────────────┘
//
// ServerMessage
//
// ┌────────────┬────────────────────────────────────────────────────┐
// │  Variant   │                  Bytes                             │
// ├────────────┼────────────────────────────────────────────────────┤
// │ Hello      │ [0] + id (u64, 8 bytes) = 9 bytes                  │
// ├────────────┼────────────────────────────────────────────────────┤
// │ WorldState │ [1] + count (u8) + count × PLAYER_STATE_SIZE       │
// └────────────┴────────────────────────────────────────────────────┘

use crate::ClientMessage;
use crate::ClientMessageType;
use crate::GameState;
use crate::PlayerState;
use crate::Position;
use crate::ServerMessage;
use crate::ServerMessageType;

use std::io::Read;

const PLAYER_STATE_SIZE: usize = 29;

pub trait Serializable {
    fn serialize(&self, bytes: &mut Vec<u8>);
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<Self>
    where
        Self: Sized;
}

impl Serializable for u8 {
    fn serialize(&self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(&self.to_le_bytes())
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<u8> {
        let mut buf = [0; 1];
        bytes.read_exact(&mut buf)?;
        let result = u8::from_le_bytes(buf);
        Ok(result)
    }
}

impl Serializable for f32 {
    fn serialize(&self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(&self.to_le_bytes())
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<f32> {
        let mut buf = [0; 4];
        bytes.read_exact(&mut buf)?;
        let result = f32::from_le_bytes(buf);
        Ok(result)
    }
}

impl Serializable for u32 {
    fn serialize(&self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(&self.to_le_bytes())
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<u32> {
        let mut buf = [0; 4];
        bytes.read_exact(&mut buf)?;
        let result = u32::from_le_bytes(buf);
        Ok(result)
    }
}

impl Serializable for u64 {
    fn serialize(&self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(&self.to_le_bytes())
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<u64> {
        let mut buf = [0; 8];
        bytes.read_exact(&mut buf)?;
        let result = u64::from_le_bytes(buf);
        Ok(result)
    }
}

impl Serializable for Position {
    fn serialize(&self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(&self.x().to_le_bytes());
        bytes.extend_from_slice(&self.y().to_le_bytes());
        bytes.extend_from_slice(&self.z().to_le_bytes());
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<Position> {
        let x = f32::deserialize(bytes)?;
        let y = f32::deserialize(bytes)?;
        let z = f32::deserialize(bytes)?;
        Ok(Position::new(x, y, z))
    }
}

impl Serializable for PlayerState {
    fn serialize(&self, bytes: &mut Vec<u8>) {
        self.pos().serialize(bytes);
        self.yaw().serialize(bytes);
        self.pitch().serialize(bytes);
        self.id().serialize(bytes);
        self.model_id().serialize(bytes);
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<PlayerState> {
        let pos = Position::deserialize(bytes)?;
        let yaw = f32::deserialize(bytes)?;
        let pitch = f32::deserialize(bytes)?;
        let id = u64::deserialize(bytes)?;
        let model_id = u8::deserialize(bytes)?;
        Ok(PlayerState::new(pos, yaw, pitch, id, model_id))
    }
}

impl Serializable for GameState {
    fn serialize(&self, bytes: &mut Vec<u8>) {
        let length = u8::try_from(self.players().len()).unwrap_or(0);
        length.serialize(bytes);
        self.players()
            .iter()
            .for_each(|player| player.serialize(bytes))
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<GameState> {
        let length = u8::deserialize(bytes)?;

        match (length as usize).checked_mul(PLAYER_STATE_SIZE) {
            Some(bytes_needed) => {
                let bytes_left = bytes.len();
                if bytes_needed > bytes_left {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!(
                            "unexpeced number of bytes needed '{bytes_needed}' with remaining '{bytes_left}' bytes in buffer"
                        ),
                    ));
                }
            }
            None => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "unexpeced overflow of bytes needed for deserialization",
                ));
            }
        }

        let players = (0..length)
            .map(|_| PlayerState::deserialize(bytes))
            .collect::<std::io::Result<Vec<PlayerState>>>()?;

        Ok(GameState::new(players))
    }
}

impl Serializable for ClientMessage {
    fn serialize(&self, bytes: &mut Vec<u8>) {
        match self {
            ClientMessage::Join() => (ClientMessageType::Join as u8).serialize(bytes),
            ClientMessage::Leave() => (ClientMessageType::Leave as u8).serialize(bytes),
            ClientMessage::HeartBeat() => (ClientMessageType::HeartBeat as u8).serialize(bytes),
            ClientMessage::UpdatePosition(pos) => {
                (ClientMessageType::UpdatePosition as u8).serialize(bytes);
                pos.serialize(bytes);
            }
            ClientMessage::TransformPosition(pos, yaw, pitch) => {
                (ClientMessageType::TransformPosition as u8).serialize(bytes);
                pos.serialize(bytes);
                yaw.serialize(bytes);
                pitch.serialize(bytes);
            }
            ClientMessage::SetModel(model_id) => {
                (ClientMessageType::SetModel as u8).serialize(bytes);
                model_id.serialize(bytes);
            }
        }
    }
    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<ClientMessage> {
        let msg_type = u8::deserialize(bytes)?;
        match ClientMessageType::n(msg_type) {
            Some(ClientMessageType::Join) => Ok(ClientMessage::Join()),
            Some(ClientMessageType::Leave) => Ok(ClientMessage::Leave()),
            Some(ClientMessageType::HeartBeat) => Ok(ClientMessage::HeartBeat()),
            Some(ClientMessageType::UpdatePosition) => {
                let pos = Position::deserialize(bytes)?;
                Ok(ClientMessage::UpdatePosition(pos))
            }
            Some(ClientMessageType::TransformPosition) => {
                let pos = Position::deserialize(bytes)?;
                let yaw = f32::deserialize(bytes)?;
                let pitch = f32::deserialize(bytes)?;
                Ok(ClientMessage::TransformPosition(pos, yaw, pitch))
            }
            Some(ClientMessageType::SetModel) => {
                let model_id = u8::deserialize(bytes)?;
                Ok(ClientMessage::SetModel(model_id))
            }
            None => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "unexpected client message type",
            )),
        }
    }
}

impl Serializable for ServerMessage {
    fn serialize(&self, bytes: &mut Vec<u8>) {
        match self {
            ServerMessage::Hello(id) => {
                (ServerMessageType::Hello as u8).serialize(bytes);
                id.serialize(bytes);
            }
            ServerMessage::WorldState(game_state) => {
                (ServerMessageType::WorldState as u8).serialize(bytes);
                game_state.serialize(bytes);
            }
        }
    }

    fn deserialize(bytes: &mut &[u8]) -> std::io::Result<ServerMessage> {
        let msg_type = u8::deserialize(bytes)?;
        match ServerMessageType::n(msg_type) {
            Some(ServerMessageType::Hello) => {
                let id = u64::deserialize(bytes)?;
                Ok(ServerMessage::Hello(id))
            }
            Some(ServerMessageType::WorldState) => {
                let game_state = GameState::deserialize(bytes)?;
                Ok(ServerMessage::WorldState(game_state))
            }
            None => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "unexpected server message type",
            )),
        }
    }
}
