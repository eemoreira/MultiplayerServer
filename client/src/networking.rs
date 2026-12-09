use shared::{ClientMessage, Position, Serializable, ServerMessage};
use std::io;
use std::net::UdpSocket;
use std::sync::atomic;
use std::time::Duration;

pub struct Client {
    socket: UdpSocket,
    running: atomic::AtomicBool,
}

pub struct ClientGuard<'a> {
    client: &'a Client,
}

impl<'a> ClientGuard<'a> {
    pub fn new(client: &'a Client) -> Self {
        ClientGuard { client }
    }
}

impl<'a> Drop for ClientGuard<'a> {
    fn drop(&mut self) {
        self.client.stop();
    }
}

impl Client {
    pub fn new(addr: &str, timeout: Duration) -> Result<Client, Box<dyn std::error::Error>> {
        let socket = UdpSocket::bind(addr)?;
        socket.set_read_timeout(Some(timeout))?;
        Ok(Client {
            socket,
            running: atomic::AtomicBool::new(true),
        })
    }

    pub fn join(&self) -> std::io::Result<u32> {
        let msg = shared::ClientMessage::Join();
        let mut buf: Vec<u8> = Vec::new();
        msg.serialize(&mut buf);
        self.socket.send_to(&buf, shared::SERVER_ADDR)?;

        let mut rec_buf = [0; 1000];
        let (size, _) = self.socket.recv_from(&mut rec_buf)?;
        let mut payload = &rec_buf[..size];
        let my_id = ServerMessage::deserialize(&mut payload)?;
        if let shared::ServerMessage::Hello(id) = my_id {
            Ok(id)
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
        println!("leaving msg = {}", buf[0]);
        self.socket.send_to(&buf, shared::SERVER_ADDR)?;
        Ok(())
    }

    pub fn update_position(&self, pos: Position) -> std::io::Result<()> {
        let msg = shared::ClientMessage::UpdatePosition(pos);
        let mut buf: Vec<u8> = Vec::new();
        msg.serialize(&mut buf);
        self.socket.send_to(&buf, shared::SERVER_ADDR)?;
        Ok(())
    }

    pub fn send_loop(&self) -> std::io::Result<()> {
        loop {
            let mut input = String::new();
            let size = io::stdin().read_line(&mut input)?;
            if size == 0 {
                break;
            }

            let input = input.trim();
            let buf = input.as_bytes();

            if !self.is_running() {
                break;
            }

            self.socket.send_to(buf, shared::SERVER_ADDR)?;
            if input == "die" {
                break;
            }
        }
        Ok(())
    }
    pub fn listen_loop(&self) -> std::io::Result<()> {
        let mut rec_buf = [0; 100];
        while self.is_running() {
            let (size, addr) = match self.socket.recv_from(&mut rec_buf) {
                Err(e) => match e.kind() {
                    std::io::ErrorKind::WouldBlock => continue,
                    std::io::ErrorKind::TimedOut => continue,
                    _ => return Err(e),
                },
                Ok((size, addr)) => (size, addr),
            };
            let ans = &mut rec_buf[..size];
            println!(
                "got ans from server:  (size, addr, ans) = ({}, {}, {})",
                size,
                addr,
                std::str::from_utf8_mut(ans).unwrap()
            );
        }
        Ok(())
    }
    pub fn stop(&self) {
        self.running.store(false, atomic::Ordering::Relaxed);
    }
    pub fn is_running(&self) -> bool {
        self.running.load(atomic::Ordering::Relaxed)
    }
}
