#[derive(Debug, Clone, Copy)]
pub struct Position {
    x: i64,
    y: i64,
    z: i64,
}

pub struct PlayerState {
    pos: Position,
    id: u32,
}

pub struct GameState {
    players: Vec<PlayerState>,
}

impl Position {
    pub fn new(x: i64, y: i64, z: i64) -> Position {
        Position { x, y, z }
    }
    pub fn x(&self) -> i64 {
        self.x
    }
    pub fn y(&self) -> i64 {
        self.y
    }
    pub fn z(&self) -> i64 {
        self.z
    }
}

impl PlayerState {
    pub fn new(pos: Position, id: u32) -> PlayerState {
        PlayerState { pos, id }
    }
    pub fn pos(&self) -> Position {
        self.pos
    }
    pub fn id(&self) -> u32 {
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

pub enum ServerMessage {
    // sends the whole state of the world, should happen only once per client connection.
    WorldState(GameState),

    // sends the client its id
    Hello(u32),
}
