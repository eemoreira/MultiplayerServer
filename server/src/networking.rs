use shared::{ClientMessage, PlayerState, Position, Serializable};
use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::time;

const TICK_TIME: time::Duration = time::Duration::from_millis(50);
const MAX_YAW: f32 = 89.0;
const MIN_YAW: f32 = -89.0;
const MAX_PITCH: f32 = 89.0;
const MIN_PITCH: f32 = -89.0;

struct ClientInfo {
    last_seen: time::Instant,
    current_state: PlayerState,
}

impl ClientInfo {
    pub fn new(last_seen: time::Instant, id: u64) -> Self {
        ClientInfo {
            last_seen,
            current_state: PlayerState::new(Position::new(0.0, 0.0, 0.0), 0.0, 0.0, id, 0),
        }
    }
}

pub enum OutgoingDestination {
    Single(SocketAddr),
    All(),
}

pub struct OutgoingMsg {
    msg: shared::ServerMessage,
    destination: OutgoingDestination,
}

pub struct Server {
    clients: HashMap<SocketAddr, ClientInfo>,
    socket: UdpSocket,
    id_counter: u64,
}

impl Server {
    pub fn new() -> Result<Server, Box<dyn std::error::Error>> {
        let addr = shared::get_server_addr()?;
        let socket = UdpSocket::bind(addr)?;
        Ok(Server {
            clients: HashMap::new(),
            socket,
            id_counter: 0,
        })
    }

    pub fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let mut next_tick = time::Instant::now() + TICK_TIME;
        loop {
            if let Err(e) = self.process_tick(next_tick) {
                println!("FATAL ERROR ON SERVER, SHUTTING DOWN: {}", e);
                return Err(e);
            }
            next_tick += TICK_TIME;
        }
    }

    fn receive(
        &mut self,
        next_tick: time::Instant,
    ) -> Vec<Result<OutgoingMsg, Box<dyn std::error::Error>>> {
        let mut msgs: Vec<Result<OutgoingMsg, Box<dyn std::error::Error>>> = Vec::new();
        let mut rec_buf = [0; 1000];
        while let Some(remaining) = next_tick.checked_duration_since(time::Instant::now()) {
            if let Err(e) = self.socket.set_read_timeout(Some(remaining)) {
                msgs.push(Err(e.into()));
                continue;
            }
            let (size, addr) = match self.socket.recv_from(&mut rec_buf) {
                Err(e) => match e.kind() {
                    std::io::ErrorKind::WouldBlock => {
                        continue;
                    }
                    std::io::ErrorKind::TimedOut => {
                        continue;
                    }
                    std::io::ErrorKind::ConnectionRefused => {
                        continue;
                    }
                    std::io::ErrorKind::ConnectionReset => {
                        continue;
                    }
                    _ => {
                        msgs.push(Err(e.into()));
                        continue;
                    }
                },
                Ok((size, addr)) => (size, addr),
            };

            let mut payload = &rec_buf[..size];
            match ClientMessage::deserialize(&mut payload) {
                Ok(client_msg) => {
                    if let Some(server_msg) = self.process_message(addr, client_msg) {
                        msgs.push(Ok(server_msg));
                    }
                }
                Err(e) => {
                    println!("Error deserializing client message: {}", e);
                    continue;
                }
            }
            if !payload.is_empty() {
                println!("WARNING: paylaod not empty after deserialize");
            }
        }

        if let Some(server_msg) = self.on_end_tick() {
            msgs.push(Ok(server_msg));
        }
        msgs
    }

    fn timed_out(info: &ClientInfo) -> bool {
        if let Some(delta) = time::Instant::now().checked_duration_since(info.last_seen) {
            delta > time::Duration::from_secs(shared::HEARTBEAT_TIMEOUT_LIMIT_SECONDS)
        } else {
            true
        }
    }

    fn send_all(&mut self, msg: shared::ServerMessage) {
        let mut buf: Vec<u8> = Vec::new();
        msg.serialize(&mut buf);
        for (addr, _) in self.clients.iter() {
            if let Err(e) = self.socket.send_to(&buf, addr) {
                println!(
                    "{}: ERROR sending server msg to client with address {}",
                    e, addr,
                );
            }
        }
    }

    fn send_single(&mut self, addr: SocketAddr, msg: shared::ServerMessage) {
        let mut buf: Vec<u8> = Vec::new();
        msg.serialize(&mut buf);
        if let Err(e) = self.socket.send_to(&buf, addr) {
            println!(
                "{}: ERROR sending server msg to client with addr {}",
                e, addr
            );
        }
    }

    pub fn process_tick(
        &mut self,
        next_tick: time::Instant,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let msgs = self.receive(next_tick);
        self.clients.retain(|_, info| !Self::timed_out(info));

        for outgoing in msgs {
            match outgoing {
                Ok(outgoing) => match outgoing.destination {
                    OutgoingDestination::All() => self.send_all(outgoing.msg),
                    OutgoingDestination::Single(addr) => self.send_single(addr, outgoing.msg),
                },
                Err(e) => return Err(e), // server error
            };
        }

        Ok(())
    }

    pub fn process_message(
        &mut self,
        client_addr: SocketAddr,
        msg: shared::ClientMessage,
    ) -> Option<OutgoingMsg> {
        match msg {
            ClientMessage::Join() => self.on_join(client_addr),
            ClientMessage::Leave() => self.on_leave(client_addr),
            ClientMessage::HeartBeat() => self.on_heartbeat(client_addr),
            ClientMessage::UpdatePosition(pos) => self.on_update_position(client_addr, pos),
            ClientMessage::TransformPosition(pos, yaw, pitch) => {
                self.on_transform_position(client_addr, pos, yaw, pitch)
            }
            ClientMessage::SetModel(model_id) => self.on_set_model(client_addr, model_id),
        }
    }

    fn on_join(&mut self, addr: SocketAddr) -> Option<OutgoingMsg> {
        println!("TODO: client {} joined", addr);
        let client_info = self.clients.entry(addr).or_insert_with(|| {
            let nxt_id = self.id_counter;
            self.id_counter += 1;
            ClientInfo::new(time::Instant::now(), nxt_id)
        });

        Some(OutgoingMsg {
            msg: shared::ServerMessage::Hello(client_info.current_state.id()),
            destination: OutgoingDestination::Single(addr),
        })
    }

    fn on_leave(&mut self, addr: SocketAddr) -> Option<OutgoingMsg> {
        println!("TODO: client {} left", addr);
        self.clients.remove(&addr);
        None
    }

    fn on_heartbeat(&mut self, addr: SocketAddr) -> Option<OutgoingMsg> {
        println!(
            "client {} heartbeat at timestamp: {:#?}",
            addr,
            time::Instant::now()
        );
        if let Some(info) = self.clients.get_mut(&addr) {
            info.last_seen = time::Instant::now();
        }
        None
    }

    fn on_update_position(
        &mut self,
        addr: SocketAddr,
        pos: shared::Position,
    ) -> Option<OutgoingMsg> {
        if let Some(info) = self.clients.get_mut(&addr)
            && pos.is_valid()
        {
            println!(
                "moving the client {} with id {} from old position ({}, {}, {}) to new position = ({}, {}, {})",
                addr,
                info.current_state.id(),
                info.current_state.pos().x(),
                info.current_state.pos().y(),
                info.current_state.pos().z(),
                pos.x(),
                pos.y(),
                pos.z()
            );
            info.current_state.set_pos(pos);
        }
        None
    }

    fn on_transform_position(
        &mut self,
        addr: SocketAddr,
        pos: shared::Position,
        yaw: f32,
        pitch: f32,
    ) -> Option<OutgoingMsg> {
        if let Some(info) = self.clients.get_mut(&addr)
            && pos.is_valid()
            && shared::is_f32_valid(yaw)
            && shared::is_f32_valid(pitch)
        {
            let yaw = f32::clamp(yaw, MIN_YAW, MAX_YAW);
            let pitch = f32::clamp(pitch, MIN_PITCH, MAX_PITCH);
            println!(
                "transforming the client {} with id {} from old position ({}, {}, {}) yaw ({}) and pitch ({})
                to new position = ({}, {}, {}) yaw ({}) and pitch ({})",
                addr,
                info.current_state.id(),
                info.current_state.pos().x(),
                info.current_state.pos().y(),
                info.current_state.pos().z(),
                info.current_state.yaw(),
                info.current_state.pitch(),
                pos.x(),
                pos.y(),
                pos.z(),
                yaw,
                pitch,
            );
            info.current_state.set_pos(pos);
            info.current_state.set_yaw(yaw);
            info.current_state.set_pitch(pitch);
        }
        None
    }

    fn on_set_model(&mut self, addr: SocketAddr, model_id: u8) -> Option<OutgoingMsg> {
        if let Some(info) = self.clients.get_mut(&addr) {
            info.current_state.set_model_id(model_id);
        }
        None
    }

    fn on_end_tick(&mut self) -> Option<OutgoingMsg> {
        let players: Vec<shared::PlayerState> = self
            .clients
            .iter()
            .map(|(_, info)| info.current_state.clone())
            .collect();

        Some(OutgoingMsg {
            msg: shared::ServerMessage::WorldState(shared::GameState::new(players)),
            destination: OutgoingDestination::All(),
        })
    }
}
