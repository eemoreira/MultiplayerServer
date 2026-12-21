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
        Self::is_f32_valid(self.x) && Self::is_f32_valid(self.y) && Self::is_f32_valid(self.z)
    }
    fn is_f32_valid(x: f32) -> bool {
        !x.is_nan() && !x.is_infinite()
    }
}

#[derive(Debug, Clone)]
#[repr(C)]
pub struct PlayerState {
    pos: Position,
    id: u64,
}

#[derive(Debug)]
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
    pub fn new(pos: Position, id: u64) -> PlayerState {
        PlayerState { pos, id }
    }
    pub fn pos(&self) -> Position {
        self.pos
    }
    pub fn id(&self) -> u64 {
        self.id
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
}

#[repr(u8)]
#[derive(N)]
pub enum ClientMessageType {
    Join = 0,
    Leave = 1,
    HeartBeat = 2,
    UpdatePosition = 3,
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
