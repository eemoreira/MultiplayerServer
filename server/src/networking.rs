use shared::{ClientMessage, Position, Serializable};
use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::time;

const TICK_TIME: time::Duration = time::Duration::from_millis(1000);

struct ClientInfo {
    last_seen: time::Instant,
    current_position: Position,
    id: usize,
}

impl ClientInfo {
    pub fn new(last_seen: time::Instant, id: usize) -> Self {
        ClientInfo {
            last_seen,
            id,
            current_position: Position::new(0.0, 0.0, 0.0),
        }
    }
}

pub struct Server {
    clients: HashMap<SocketAddr, ClientInfo>,
    socket: UdpSocket,
}

impl Server {
    pub fn new() -> Result<Server, Box<dyn std::error::Error>> {
        let socket = UdpSocket::bind(shared::SERVER_ADDR)?;
        Ok(Server {
            clients: HashMap::new(),
            socket,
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

    pub fn process_tick(
        &mut self,
        next_tick: time::Instant,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut rec_buf = [0; 1000];
        while let Some(remaining) = next_tick.checked_duration_since(time::Instant::now()) {
            self.socket.set_read_timeout(Some(remaining))?;
            let (size, addr) = match self.socket.recv_from(&mut rec_buf) {
                Err(e) => match e.kind() {
                    std::io::ErrorKind::WouldBlock => {
                        continue;
                    }
                    std::io::ErrorKind::TimedOut => {
                        continue;
                    }
                    _ => return Err(e.into()),
                },
                Ok((size, addr)) => (size, addr),
            };
            let mut payload = &rec_buf[..size];
            match ClientMessage::deserialize(&mut payload) {
                Ok(client_msg) => {
                    if let Err(e) = self.process_message(addr, client_msg) {
                        println!("Error processing message {}", e);
                        continue;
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
        Ok(())
    }

    pub fn process_message(
        &mut self,
        client_addr: SocketAddr,
        msg: shared::ClientMessage,
    ) -> Result<(), Box<dyn std::error::Error>> {
        match msg {
            ClientMessage::Join() => self.on_join(client_addr)?,
            ClientMessage::Leave() => self.on_leave(client_addr)?,
            ClientMessage::HeartBeat() => self.on_heartbeat(client_addr)?,
            ClientMessage::UpdatePosition(pos) => self.on_update_position(client_addr, pos)?,
        }
        Ok(())
    }

    fn on_join(&mut self, addr: SocketAddr) -> Result<(), Box<dyn std::error::Error>> {
        println!("TODO: client {} joined", addr);
        self.clients
            .entry(addr)
            .or_insert(ClientInfo::new(time::Instant::now(), 0));

        let msg = shared::ServerMessage::Hello(0);
        let mut buf: Vec<u8> = Vec::new();
        msg.serialize(&mut buf);
        self.socket.send_to(&buf, addr)?;

        Ok(())
    }

    fn on_leave(&mut self, addr: SocketAddr) -> Result<(), Box<dyn std::error::Error>> {
        println!("TODO: client {} left", addr);
        self.clients.remove(&addr);
        Ok(())
    }

    fn on_heartbeat(&mut self, addr: SocketAddr) -> Result<(), Box<dyn std::error::Error>> {
        println!("TODO: client {} heartbeat", addr);
        if let Some(info) = self.clients.get_mut(&addr) {
            info.last_seen = time::Instant::now();
        }
        Ok(())
    }

    fn on_update_position(
        &mut self,
        addr: SocketAddr,
        pos: shared::Position,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(info) = self.clients.get_mut(&addr) {
            if !pos.is_valid() {
                let id = info.id;
                return Err(
                    format!("ERROR: invalid position request from client with id '{id}'").into(),
                );
            }

            println!(
                "TODO: move the client {} with id {} from old position ({}, {}, {}) to new position = ({}, {}, {})",
                addr,
                info.id,
                info.current_position.x(),
                info.current_position.y(),
                info.current_position.z(),
                pos.x(),
                pos.y(),
                pos.z()
            );
        }
        Ok(())
    }
}
