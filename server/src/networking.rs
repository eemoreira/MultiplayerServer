use shared::{ClientMessage, Position, Serializable};
use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::time;

const TICK_TIME: time::Duration = time::Duration::from_millis(50);

struct ClientInfo {
    last_seen: time::Instant,
    current_position: Position,
    id: u64,
}

impl ClientInfo {
    pub fn new(last_seen: time::Instant, id: u64) -> Self {
        ClientInfo {
            last_seen,
            id,
            current_position: Position::new(0.0, 0.0, 0.0),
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
        let _ = self.clients.extract_if(|_, info| Self::timed_out(info));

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
            msg: shared::ServerMessage::Hello(client_info.id),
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
                info.id,
                info.current_position.x(),
                info.current_position.y(),
                info.current_position.z(),
                pos.x(),
                pos.y(),
                pos.z()
            );
            info.current_position = pos;
        }
        None
    }

    fn on_end_tick(&mut self) -> Option<OutgoingMsg> {
        let players: Vec<shared::PlayerState> = self
            .clients
            .iter()
            .map(|(_, info)| shared::PlayerState::new(info.current_position, info.id))
            .collect();

        Some(OutgoingMsg {
            msg: shared::ServerMessage::WorldState(shared::GameState::new(players)),
            destination: OutgoingDestination::All(),
        })
    }
}
