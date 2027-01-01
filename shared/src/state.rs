use crate::is_f32_valid;
use enumn::N;

#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct Position {
    x: f32,
    y: f32,
    z: f32,
}

impl Position {
    pub fn is_valid(&self) -> bool {
        is_f32_valid(self.x) && is_f32_valid(self.y) && is_f32_valid(self.z)
    }
}

#[derive(Debug, Clone)]
#[repr(C)]
pub struct PlayerState {
    pos: Position,
    yaw: f32,
    pitch: f32,
    id: u64,
    model_id: u8,
}

#[derive(Debug, Clone)]
#[repr(C)]
pub struct GameState {
    players: Vec<PlayerState>,
}

impl Position {
    pub fn new(x: f32, y: f32, z: f32) -> Position {
        Position { x, y, z }
    }
    pub fn x(&self) -> f32 {
        self.x
    }
    pub fn y(&self) -> f32 {
        self.y
    }
    pub fn z(&self) -> f32 {
        self.z
    }
}

impl PlayerState {
    pub fn new(pos: Position, yaw: f32, pitch: f32, id: u64, model_id: u8) -> PlayerState {
        PlayerState {
            pos,
            yaw,
            pitch,
            id,
            model_id,
        }
    }
    pub fn pos(&self) -> Position {
        self.pos
    }
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn yaw(&self) -> f32 {
        self.yaw
    }
    pub fn pitch(&self) -> f32 {
        self.pitch
    }
    pub fn model_id(&self) -> u8 {
        self.model_id
    }

    pub fn set_pos(&mut self, pos: Position) {
        self.pos = pos;
    }
    pub fn set_yaw(&mut self, yaw: f32) {
        self.yaw = yaw;
    }
    pub fn set_pitch(&mut self, pitch: f32) {
        self.pitch = pitch;
    }
    pub fn set_model_id(&mut self, model_id: u8) {
        self.model_id = model_id;
    }
}

impl GameState {
    pub fn new(players: Vec<PlayerState>) -> GameState {
        GameState { players }
    }
    pub fn players(&self) -> &Vec<PlayerState> {
        &self.players
    }
}

pub enum ClientMessage {
    Join(),
    Leave(),
    HeartBeat(),
    UpdatePosition(Position),
    TransformPosition(Position, f32, f32), // position, yaw, pitch
    SetModel(u8),
}

#[repr(u8)]
#[derive(N)]
pub enum ClientMessageType {
    Join = 0,
    Leave = 1,
    HeartBeat = 2,
    UpdatePosition = 3,
    TransformPosition = 4,
    SetModel = 5,
}

pub enum ServerMessage {
    // sends the whole state of the world, its the only form of communicating for now
    // but in the future it should happen only once per client connection.
    WorldState(GameState),

    // sends the client its id
    Hello(u64),
}

#[repr(u8)]
#[derive(N)]
pub enum ServerMessageType {
    Hello = 0,
    WorldState = 1,
}
