//! A tiny 2D grid game used to test the multiplayer client/server by hand.
//!
//! Every connected player is a coloured square on a grid. Move with the arrow
//! keys or WASD, quit with Esc or by closing the window (both send `Leave`).
//!
//! Run the server first, then start as many game windows as you like:
//!     cargo run -p server
//!     cargo run -p grid-game

use client::Client;
use macroquad::prelude::*;
use shared::Position;
use std::time::{Duration, Instant};

const GRID_W: i32 = 20;
const GRID_H: i32 = 15;
const CELL: f32 = 32.0;
const HUD_HEIGHT: f32 = 48.0;

/// How long `join` may block waiting for the server's `Hello`.
const JOIN_TIMEOUT: Duration = Duration::from_secs(2);

/// UDP can drop packets, so re-send our position now and then even when we
/// haven't moved. Otherwise a single lost `UpdatePosition` would leave the
/// server with a stale position forever.
const RESEND_INTERVAL: Duration = Duration::from_millis(250);

fn window_conf() -> Conf {
    Conf {
        window_title: "grid game".to_owned(),
        window_width: (GRID_W as f32 * CELL) as i32,
        window_height: (GRID_H as f32 * CELL + HUD_HEIGHT) as i32,
        window_resizable: false,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("grid-game error: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Port 0: let the OS pick a free local port, so several windows can run
    // on the same machine.
    let mut client = Client::new("0.0.0.0:0", JOIN_TIMEOUT)?;
    let server_addr = shared::get_server_addr()?;
    client.join().map_err(|e| {
        format!(
            "could not join server at {} ({e}). Is it running?",
            server_addr
        )
    })?;
    let my_id = client
        .id()
        .ok_or("joined, but the server did not give us an id")?;

    // Local copy of our own cell. We draw ourselves from this instead of
    // waiting for the server's echo, so movement feels instant
    // (a very simple form of client-side prediction).
    let mut me = spawn_cell(my_id);
    client.update_position(cell_to_position(me))?;
    let mut last_sent = Instant::now();

    // Let us send `Leave` before the window closes.
    prevent_quit();

    loop {
        if is_quit_requested() || is_key_pressed(KeyCode::Escape) {
            client.leave()?;
            return Ok(());
        }

        // Network: read everything that arrived, send heartbeat if due.
        client.poll()?;

        // Input: one cell per key press.
        let step = read_step();
        let target = (
            (me.0 + step.0).clamp(0, GRID_W - 1),
            (me.1 + step.1).clamp(0, GRID_H - 1),
        );
        if target != me {
            me = target;
            client.update_position(cell_to_position(me))?;
            last_sent = Instant::now();
        } else if last_sent.elapsed() >= RESEND_INTERVAL {
            client.update_position(cell_to_position(me))?;
            last_sent = Instant::now();
        }

        draw(&client, my_id, me);
        next_frame().await;
    }
}

fn read_step() -> (i32, i32) {
    let pressed = |a, b| is_key_pressed(a) || is_key_pressed(b);
    let mut step = (0, 0);
    if pressed(KeyCode::Left, KeyCode::A) {
        step.0 -= 1;
    }
    if pressed(KeyCode::Right, KeyCode::D) {
        step.0 += 1;
    }
    if pressed(KeyCode::Up, KeyCode::W) {
        step.1 -= 1;
    }
    if pressed(KeyCode::Down, KeyCode::S) {
        step.1 += 1;
    }
    step
}

fn draw(client: &Client, my_id: u64, me: (i32, i32)) {
    clear_background(Color::from_rgba(24, 24, 32, 255));

    // Grid lines.
    let grid_color = Color::from_rgba(50, 50, 64, 255);
    for x in 0..=GRID_W {
        let px = x as f32 * CELL;
        draw_line(px, 0.0, px, GRID_H as f32 * CELL, 1.0, grid_color);
    }
    for y in 0..=GRID_H {
        let py = y as f32 * CELL;
        draw_line(0.0, py, GRID_W as f32 * CELL, py, 1.0, grid_color);
    }

    // Other players, as last reported by the server.
    let state = client.read_state();
    for player in state.players().iter().filter(|p| p.id() != my_id) {
        let cell = position_to_cell(player.pos());
        draw_player(cell, player.id(), false);
    }

    // Ourselves, from the local (predicted) position, drawn on top.
    draw_player(me, my_id, true);

    // HUD.
    let hud_y = GRID_H as f32 * CELL;
    draw_rectangle(
        0.0,
        hud_y,
        GRID_W as f32 * CELL,
        HUD_HEIGHT,
        Color::from_rgba(16, 16, 22, 255),
    );
    let others = state.players().iter().filter(|p| p.id() != my_id).count();
    draw_text(
        &format!(
            "you: player {my_id} at ({}, {})   other players: {others}",
            me.0, me.1
        ),
        10.0,
        hud_y + 20.0,
        20.0,
        WHITE,
    );
    draw_text(
        "move: arrows / WASD    quit: Esc",
        10.0,
        hud_y + 40.0,
        18.0,
        GRAY,
    );
}

fn draw_player(cell: (i32, i32), id: u64, is_me: bool) {
    let pad = 3.0;
    let x = cell.0 as f32 * CELL + pad;
    let y = cell.1 as f32 * CELL + pad;
    let size = CELL - 2.0 * pad;

    draw_rectangle(x, y, size, size, color_for(id));
    if is_me {
        draw_rectangle_lines(x - 2.0, y - 2.0, size + 4.0, size + 4.0, 3.0, WHITE);
    }
    let label = id.to_string();
    draw_text(&label, x + 4.0, y + size - 6.0, 16.0, BLACK);
}

/// A stable, well-spread colour per player id (golden-ratio hue stepping).
fn color_for(id: u64) -> Color {
    let hue = (id as f32 * 0.618_034).fract();
    macroquad::color::hsl_to_rgb(hue, 0.65, 0.55)
}

/// Deterministic spawn point so players don't all start stacked at (0, 0).
fn spawn_cell(id: u64) -> (i32, i32) {
    let id = id as i32;
    (
        (id * 7 + 3).rem_euclid(GRID_W),
        (id * 5 + 2).rem_euclid(GRID_H),
    )
}

// The protocol uses 3D float positions; the grid uses x/y cells and z = 0.
fn cell_to_position(cell: (i32, i32)) -> Position {
    Position::new(cell.0 as f32, cell.1 as f32, 0.0)
}

fn position_to_cell(pos: Position) -> (i32, i32) {
    (
        (pos.x().round() as i32).clamp(0, GRID_W - 1),
        (pos.y().round() as i32).clamp(0, GRID_H - 1),
    )
}
