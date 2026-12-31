use std::time::Duration;

pub mod networking;
use crate::networking::Client;

//pub fn simulate(&mut self) -> std::io::Result<()> {
//    let mut signals = Signals::new([SIGINT, SIGTERM])?;
//
//    self.join()?;
//
//    let mut rec_buf = [0; 1000];
//    let mut last = time::Instant::now();
//    loop {
//        for sig in signals.pending() {
//            match sig {
//                SIGINT | SIGTERM => {
//                    println!("RECEIVED KILL SIGNAL, LEAVING");
//                    self.leave()?;
//                    return Ok(());
//                }
//                _ => (),
//            }
//        }
//
//        let (size, _) = match self.socket.recv_from(&mut rec_buf) {
//            Err(e) => match e.kind() {
//                std::io::ErrorKind::WouldBlock => continue,
//                std::io::ErrorKind::TimedOut => continue,
//                std::io::ErrorKind::ConnectionRefused => return Ok(()),
//                std::io::ErrorKind::ConnectionReset => return Ok(()),
//                _ => return Err(e),
//            },
//            Ok((size, addr)) => (size, addr),
//        };
//        let mut payload = &rec_buf[..size];
//        match ServerMessage::deserialize(&mut payload) {
//            Ok(server_msg) => match server_msg {
//                ServerMessage::Hello(id) => self.set_id(id),
//                ServerMessage::WorldState(state) => self.set_state(state),
//            },
//            Err(e) => {
//                println!("{}: Error deserializing servers message", e);
//            }
//        }
//        println!("client with id {:?} with state {:?}", self.id, self.state);
//        let now = time::Instant::now();
//        if let Some(elapsed) = now.checked_duration_since(last) {
//            if elapsed >= time::Duration::from_secs(shared::HEARTBEAT_TIME_SECONDS) {
//                self.heartbeat()?;
//                last = now;
//            }
//        }
//    }
//}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args();
    args.next();
    let addr = args.next().unwrap();
    let port = args.next().unwrap();
    let address = format!("{}:{}", addr, port);

    let timeout = Duration::from_millis(100);
    let mut _client = Client::new(&address, timeout)?;
    //client.simulate()?;
    println!("left!");
    Ok(())
}
