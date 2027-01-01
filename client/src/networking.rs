use lerp::Lerp;
use shared::{Position, Serializable, ServerMessage};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::net::UdpSocket;
use std::time;
use std::time::Duration;

pub struct Client {
    socket: UdpSocket,
    id: Option<u64>,
    last_heartbeat: Option<time::Instant>,

    last_tick_state: shared::GameState,
    last_tick_state_instant: time::Instant,

    state: HashMap<u64, shared::PlayerState>,
    state_instant: time::Instant,

    server_addr: SocketAddr,
}

impl Client {
    pub fn new(addr: &str, timeout: Duration) -> Result<Client, Box<dyn std::error::Error>> {
        let socket = UdpSocket::bind(addr)?;
        socket.set_read_timeout(Some(timeout))?;
        let server_addr = shared::get_server_addr()?;
        Ok(Client {
            socket,
            last_tick_state: shared::GameState::new(Vec::new()),
            last_tick_state_instant: time::Instant::now(),
            state: HashMap::new(),
            state_instant: time::Instant::now(),
            last_heartbeat: None,
            id: None,
            server_addr,
        })
    }

    pub fn set_id(&mut self, id: u64) {
        self.id = Some(id);
    }

    pub fn set_state(&mut self, state: shared::GameState) {
        let last_players: Vec<shared::PlayerState> = self
            .state
            .iter()
            .map(|(_, player)| player.clone())
            .collect();

        self.last_tick_state = shared::GameState::new(last_players);
        self.last_tick_state_instant = self.state_instant;
        self.state.clear();
        for player in state.players() {
            self.state.insert(player.id(), player.clone());
        }
        self.state_instant = time::Instant::now();
    }

    pub fn get_interpolated_state(&self) -> shared::GameState {
        if let Some(delta) = time::Instant::now().checked_duration_since(self.state_instant) {
            let t = f32::clamp(delta.div_duration_f32(shared::TICK_TIME), 0.0, 1.0);
            let interpolated_players: Vec<shared::PlayerState> = self
                .last_tick_state
                .players()
                .iter()
                .map(|player| {
                    if let Some(oth_player) = self.state.get(&player.id()) {
                        let x = player.pos().x().lerp(oth_player.pos().x(), t);
                        let y = player.pos().y().lerp(oth_player.pos().y(), t);
                        let z = player.pos().z().lerp(oth_player.pos().z(), t);
                        let pos = Position::new(x, y, z);
                        let yaw = player.yaw().lerp(oth_player.yaw(), t);
                        let pitch = player.pitch().lerp(oth_player.pitch(), t);
                        let id = player.id();
                        let model_id = player.model_id();
                        shared::PlayerState::new(pos, yaw, pitch, id, model_id)
                    } else {
                        player.clone()
                    }
                })
                .collect();
            shared::GameState::new(interpolated_players)
        } else {
            self.read_state()
        }
    }

    pub fn set_model_id(&mut self, model_id: u8) -> std::io::Result<()> {
        let msg = shared::ClientMessage::SetModel(model_id);
        let mut buf: Vec<u8> = Vec::new();
        msg.serialize(&mut buf);
        self.socket.send_to(&buf, self.server_addr)?;
        Ok(())
    }

    pub fn transform_position(
        &mut self,
        pos: shared::Position,
        yaw: f32,
        pitch: f32,
    ) -> std::io::Result<()> {
        let msg = shared::ClientMessage::TransformPosition(pos, yaw, pitch);
        let mut buf: Vec<u8> = Vec::new();
        msg.serialize(&mut buf);
        self.socket.send_to(&buf, self.server_addr)?;
        Ok(())
    }

    pub fn join(&mut self) -> std::io::Result<()> {
        let msg = shared::ClientMessage::Join();
        let mut buf: Vec<u8> = Vec::new();
        msg.serialize(&mut buf);
        self.socket.send_to(&buf, self.server_addr)?;

        let mut rec_buf = [0; 1000];
        let (size, _) = self.socket.recv_from(&mut rec_buf)?;
        let mut payload = &rec_buf[..size];
        let my_id = ServerMessage::deserialize(&mut payload)?;
        if let shared::ServerMessage::Hello(id) = my_id {
            self.set_id(id);
            Ok(())
        } else {
            Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "expected hello from server",
            ))
        }
    }

    pub fn leave(&self) -> std::io::Result<()> {
        let msg = shared::ClientMessage::Leave();
        let mut buf: Vec<u8> = Vec::new();
        msg.serialize(&mut buf);
        self.socket.send_to(&buf, self.server_addr)?;
        Ok(())
    }

    pub fn update_position(&self, pos: Position) -> std::io::Result<()> {
        let msg = shared::ClientMessage::UpdatePosition(pos);
        let mut buf: Vec<u8> = Vec::new();
        msg.serialize(&mut buf);
        self.socket.send_to(&buf, self.server_addr)?;
        Ok(())
    }

    pub fn read_state(&self) -> shared::GameState {
        shared::GameState::new(
            self.state
                .iter()
                .map(|(_, player)| player.clone())
                .collect(),
        )
    }

    pub fn poll(&mut self) -> std::io::Result<()> {
        self.socket.set_nonblocking(true)?;
        let mut rec_buf = [0; 1000];
        loop {
            let (size, _) = match self.socket.recv_from(&mut rec_buf) {
                Err(e) => match e.kind() {
                    std::io::ErrorKind::WouldBlock => return Ok(()),
                    std::io::ErrorKind::TimedOut => return Ok(()),
                    std::io::ErrorKind::ConnectionRefused => return Ok(()),
                    std::io::ErrorKind::ConnectionReset => return Ok(()),
                    _ => return Err(e),
                },
                Ok((size, addr)) => (size, addr),
            };
            let mut payload = &rec_buf[..size];
            match ServerMessage::deserialize(&mut payload) {
                Ok(server_msg) => match server_msg {
                    ServerMessage::Hello(id) => self.set_id(id),
                    ServerMessage::WorldState(state) => self.set_state(state),
                },
                Err(e) => {
                    println!("{}: Error deserializing servers message", e);
                }
            };
            if let Some(last_heartbeat) = self.last_heartbeat {
                if let Some(delta) = time::Instant::now().checked_duration_since(last_heartbeat) {
                    if delta >= time::Duration::from_secs(shared::HEARTBEAT_TIME_SECONDS) {
                        self.heartbeat()?;
                    }
                }
            } else {
                self.heartbeat()?;
            };
        }
    }

    pub fn heartbeat(&mut self) -> std::io::Result<()> {
        let msg = shared::ClientMessage::HeartBeat();
        let mut buf: Vec<u8> = Vec::new();
        msg.serialize(&mut buf);

        self.socket.send_to(&mut buf, self.server_addr)?;
        self.last_heartbeat = Some(time::Instant::now());
        Ok(())
    }

    pub fn id(&self) -> Option<u64> {
        self.id
    }
}
