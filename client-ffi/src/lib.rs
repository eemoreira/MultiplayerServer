use client::Client;
use shared::{GameState, PlayerState, Position};
use std::time;

#[repr(C)]
pub enum Status {
    Ok = 0,
    Error = 1,
    NullPtr = 2,
}

#[unsafe(no_mangle)]
pub extern "C" fn new_client(
    addr: *const u8,
    addr_size: usize,
    secs: u64,
    out: *mut *mut Client,
) -> Status {
    if addr.is_null() || out.is_null() {
        return Status::NullPtr;
    }
    let address = unsafe { std::slice::from_raw_parts(addr, addr_size) };
    if let Ok(address) = std::str::from_utf8(address) {
        let client = Client::new(address, time::Duration::from_secs(secs));
        match client {
            Err(_) => Status::Error,
            Ok(client) => {
                unsafe { *out = Box::into_raw(Box::new(client)) };
                Status::Ok
            }
        }
    } else {
        Status::Error
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn free_client(ptr: *mut Client) -> Status {
    if !ptr.is_null() {
        unsafe {
            let _ = Box::from_raw(ptr);
        }
        Status::Ok
    } else {
        Status::NullPtr
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn client_join(ptr: *mut Client) -> Status {
    if ptr.is_null() {
        return Status::NullPtr;
    }
    let client = unsafe { &mut *ptr };
    match client.join() {
        Err(e) => {
            println!("error on join {}", e);
            Status::Error
        }
        Ok(()) => Status::Ok,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn client_leave(ptr: *mut Client) -> Status {
    if ptr.is_null() {
        return Status::NullPtr;
    }
    let client = unsafe { &*ptr };
    match client.leave() {
        Err(e) => {
            println!("error on leave {}", e);
            Status::Error
        }
        Ok(()) => Status::Ok,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn client_update_position(ptr: *mut Client, pos: Position) -> Status {
    if ptr.is_null() {
        return Status::NullPtr;
    }
    let client = unsafe { &*ptr };
    match client.update_position(pos) {
        Err(e) => {
            println!("error on update position {}", e);
            Status::Error
        }
        Ok(()) => Status::Ok,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn client_set_state(
    ptr: *mut Client,
    players_ptr: *mut PlayerState,
    players_cnt: usize,
) -> Status {
    if ptr.is_null() || players_ptr.is_null() {
        return Status::NullPtr;
    }
    let client = unsafe { &mut *ptr };
    let players = unsafe { std::slice::from_raw_parts(players_ptr, players_cnt) };
    client.set_state(GameState::new(players.to_vec()));
    Status::Ok
}

#[unsafe(no_mangle)]
pub extern "C" fn client_state_size(ptr: *mut Client, size: *mut usize) -> Status {
    if ptr.is_null() {
        return Status::NullPtr;
    }
    let client = unsafe { &*ptr };
    unsafe { size.write(client.read_state().players().len()) }
    Status::Ok
}

#[unsafe(no_mangle)]
pub extern "C" fn client_read_state(
    ptr: *mut Client,
    players_ptr: *mut PlayerState,
    size: usize,
    players_written: *mut usize,
) -> Status {
    if ptr.is_null() || players_ptr.is_null() || players_written.is_null() {
        return Status::NullPtr;
    }
    let client = unsafe { &*ptr };
    let state = client.read_state();
    let state_size = state.players().len();
    if state_size > size {
        return Status::Error;
    }
    let src_ptr = state.players().as_ptr();
    unsafe {
        std::ptr::copy_nonoverlapping(src_ptr, players_ptr, state_size);
        players_written.write(state_size);
    };
    Status::Ok
}

#[unsafe(no_mangle)]
pub extern "C" fn client_poll(ptr: *mut Client) -> Status {
    if ptr.is_null() {
        return Status::NullPtr;
    }
    let client = unsafe { &mut *ptr };
    match client.poll() {
        Err(e) => {
            println!("error on poll {}", e);
            Status::Error
        }
        Ok(()) => Status::Ok,
    }
}
