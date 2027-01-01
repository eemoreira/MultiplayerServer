//! A tiny 3D test game for the multiplayer server.
//!
//! Every player is a sphere flying around a small world. It exercises the
//! whole new protocol: position + yaw + pitch (`TransformPosition`) and the
//! player's model (`SetModel`, shown here as the sphere's colour).
//!
//! The camera follows the same conventions as OmgEngine's `renderer::Camera`:
//! Y is up, yaw starts at -90 degrees (looking down -Z), pitch is clamped to
//! +-89 degrees, and the front vector is computed exactly like
//! `Camera::update_vectors`. So what you see here is what the engine will see.
//!
//! Run the server first, then as many game windows as you like:
//!     SERVER_BIND_ADDR=0.0.0.0:9999   cargo run -p server
//!     SERVER_BIND_ADDR=127.0.0.1:9999 cargo run -p sphere-game
//!
//! Controls: mouse to look, WASD to move, Space / Q to go up / down,
//! Shift to sprint, 1-5 to pick a model, V to toggle first / third person,
//! I to toggle interpolation of other players (to compare with raw
//! snapshots), Tab to release / grab the mouse, Esc or closing the window
//! to leave.

use client::Client;
use macroquad::prelude::*;
use shared::{PlayerState, Position};
use std::time::{Duration, Instant};

/// How long `join` may block waiting for the server's `Hello`.
const JOIN_TIMEOUT: Duration = Duration::from_secs(2);

/// Don't send transforms faster than the server ticks (50 ms): anything in
/// between would be overwritten before the server sends the next WorldState.
const SEND_INTERVAL: Duration = shared::TICK_TIME;
/// UDP can drop packets, so re-send even when nothing changed.
const RESEND_INTERVAL: Duration = Duration::from_millis(250);

// Same values as OmgEngine's camera.h (where they make sense here).
const DEFAULT_YAW: f32 = -90.0;
const DEFAULT_PITCH: f32 = 0.0;
const MAX_PITCH: f32 = 89.0;
const MIN_PITCH: f32 = -89.0;
const SENSITIVITY: f32 = 0.1; // degrees per pixel of mouse movement
const SPEED: f32 = 8.0; // units per second
const SPRINT_MULTIPLIER: f32 = 2.0;
const FOV_DEGREES: f32 = 70.0;

const WORLD_UP: Vec3 = Vec3::Y;
/// The world is the square [-WORLD_HALF, WORLD_HALF] on X and Z.
const WORLD_HALF: f32 = 25.0;
const MAX_HEIGHT: f32 = 20.0;
const SPHERE_RADIUS: f32 = 0.6;

/// "Models" for now are just sphere colours. The index is the model id that
/// goes over the wire with `SetModel`.
const MODEL_COLORS: [Color; 5] = [
    Color::new(0.95, 0.35, 0.35, 1.0), // 0 red
    Color::new(0.35, 0.80, 0.45, 1.0), // 1 green
    Color::new(0.35, 0.55, 0.95, 1.0), // 2 blue
    Color::new(0.95, 0.80, 0.30, 1.0), // 3 yellow
    Color::new(0.75, 0.45, 0.90, 1.0), // 4 purple
];
/// For model ids this client doesn't know (e.g. a newer client picked one).
const UNKNOWN_MODEL_COLOR: Color = GRAY;

fn window_conf() -> Conf {
    Conf {
        window_title: "sphere game".to_owned(),
        window_width: 1280,
        window_height: 720,
        sample_count: 4, // anti-aliasing, makes the grid lines much nicer
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("sphere-game error: {e}");
        std::process::exit(1);
    }
}

/// The local player's own state: the source of truth for what we send.
struct LocalPlayer {
    pos: Vec3,
    yaw: f32,
    pitch: f32,
    model_id: u8,
}

/// What we last sent, so we only send when something changed.
struct SendState {
    last_sent_at: Instant,
    pos: Vec3,
    yaw: f32,
    pitch: f32,
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Port 0: let the OS pick a free local port, so several windows can run
    // on the same machine.
    let mut client = Client::new("0.0.0.0:0", JOIN_TIMEOUT)?;
    client.join().map_err(|e| {
        format!("could not join the server ({e}). Is it running, and is SERVER_BIND_ADDR set?")
    })?;
    let my_id = client
        .id()
        .ok_or("joined, but the server did not give us an id")?;

    let mut me = LocalPlayer {
        pos: spawn_point(my_id),
        yaw: DEFAULT_YAW,
        pitch: DEFAULT_PITCH,
        model_id: (my_id % MODEL_COLORS.len() as u64) as u8,
    };
    client.set_model_id(me.model_id)?;
    client.transform_position(to_position(me.pos), me.yaw, me.pitch)?;
    let mut sent = SendState {
        last_sent_at: Instant::now(),
        pos: me.pos,
        yaw: me.yaw,
        pitch: me.pitch,
    };

    // Let us send `Leave` before the window closes.
    prevent_quit();

    // Whatever happens inside the loop (quit, or a network error), always try
    // to tell the server we're leaving, so we don't linger as a ghost.
    let result = game_loop(&mut client, my_id, &mut me, &mut sent).await;
    set_cursor_grab(false);
    show_mouse(true);
    let leave_result = client.leave();
    result?;
    leave_result?;
    Ok(())
}

async fn game_loop(
    client: &mut Client,
    my_id: u64,
    me: &mut LocalPlayer,
    sent: &mut SendState,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut mouse_grabbed = true;
    set_cursor_grab(true);
    show_mouse(false);
    let mut last_mouse: Vec2 = mouse_position().into();
    let mut third_person = false;
    let mut interpolate = true;

    loop {
        if is_quit_requested() || is_key_pressed(KeyCode::Escape) {
            return Ok(());
        }
        let dt = get_frame_time();

        // ---- input: mouse look (same math as Camera::look_to) ------------
        if is_key_pressed(KeyCode::Tab) {
            mouse_grabbed = !mouse_grabbed;
            set_cursor_grab(mouse_grabbed);
            show_mouse(!mouse_grabbed);
        }
        let mouse: Vec2 = mouse_position().into();
        let mouse_delta = mouse - last_mouse;
        last_mouse = mouse;
        if mouse_grabbed {
            me.yaw = (me.yaw + mouse_delta.x * SENSITIVITY).rem_euclid(360.0);
            // screen y grows downwards, so moving the mouse up looks up
            me.pitch = (me.pitch - mouse_delta.y * SENSITIVITY).clamp(MIN_PITCH, MAX_PITCH);
        }

        // ---- input: movement (fly camera, like the engine) ---------------
        let (front, right) = camera_vectors(me.yaw, me.pitch);
        let mut dir = Vec3::ZERO;
        if is_key_down(KeyCode::W) {
            dir += front;
        }
        if is_key_down(KeyCode::S) {
            dir -= front;
        }
        if is_key_down(KeyCode::D) {
            dir += right;
        }
        if is_key_down(KeyCode::A) {
            dir -= right;
        }
        if is_key_down(KeyCode::Space) {
            dir += WORLD_UP;
        }
        if is_key_down(KeyCode::Q) {
            dir -= WORLD_UP;
        }
        if dir != Vec3::ZERO {
            let sprint = if is_key_down(KeyCode::LeftShift) {
                SPRINT_MULTIPLIER
            } else {
                1.0
            };
            me.pos += dir.normalize() * SPEED * sprint * dt;
            me.pos = clamp_to_world(me.pos);
        }

        if is_key_pressed(KeyCode::V) {
            third_person = !third_person;
        }
        if is_key_pressed(KeyCode::I) {
            interpolate = !interpolate;
        }

        // ---- input: model selection -------------------------------------
        let model_keys = [
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
        ];
        for (model_id, key) in model_keys.iter().enumerate() {
            if is_key_pressed(*key) && me.model_id != model_id as u8 {
                me.model_id = model_id as u8;
                client.set_model_id(me.model_id)?;
            }
        }

        // ---- network ----------------------------------------------------
        client.poll()?;

        // SetModel is sent once, and UDP may drop it. If the server's copy of
        // us shows a different model, it never arrived: send it again.
        if let Some(server_me) = find_player(client, my_id)
            && server_me.model_id() != me.model_id
            && sent.last_sent_at.elapsed() >= RESEND_INTERVAL
        {
            client.set_model_id(me.model_id)?;
        }

        let changed = me.pos != sent.pos || me.yaw != sent.yaw || me.pitch != sent.pitch;
        let since_last = sent.last_sent_at.elapsed();
        if (changed && since_last >= SEND_INTERVAL) || since_last >= RESEND_INTERVAL {
            client.transform_position(to_position(me.pos), me.yaw, me.pitch)?;
            *sent = SendState {
                last_sent_at: Instant::now(),
                pos: me.pos,
                yaw: me.yaw,
                pitch: me.pitch,
            };
        }

        // ---- draw -------------------------------------------------------
        let camera = make_camera(me, third_person);
        draw_world(client, my_id, me, &camera, third_person, interpolate);
        draw_hud(client, my_id, me, third_person, mouse_grabbed, interpolate);

        next_frame().await;
    }
}

// ---------------------------------------------------------------- math ------

/// Front and right vectors from yaw/pitch, exactly like the engine's
/// `Camera::update_vectors` (angles in degrees).
fn camera_vectors(yaw: f32, pitch: f32) -> (Vec3, Vec3) {
    let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
    let front = vec3(
        yaw.cos() * pitch.cos(),
        pitch.sin(),
        yaw.sin() * pitch.cos(),
    )
    .normalize();
    let right = front.cross(WORLD_UP).normalize();
    (front, right)
}

fn clamp_to_world(p: Vec3) -> Vec3 {
    vec3(
        p.x.clamp(-WORLD_HALF, WORLD_HALF),
        p.y.clamp(SPHERE_RADIUS, MAX_HEIGHT),
        p.z.clamp(-WORLD_HALF, WORLD_HALF),
    )
}

/// Deterministic spawn on a ring, so players don't start inside each other.
fn spawn_point(id: u64) -> Vec3 {
    let angle = id as f32 * 2.399_963; // golden angle, spreads ids out evenly
    let radius = 4.0 + (id % 4) as f32 * 2.0;
    vec3(angle.cos() * radius, 1.5, angle.sin() * radius + 8.0)
}

fn to_position(v: Vec3) -> Position {
    Position::new(v.x, v.y, v.z)
}

fn to_vec3(p: Position) -> Vec3 {
    vec3(p.x(), p.y(), p.z())
}

fn model_color(model_id: u8) -> Color {
    MODEL_COLORS
        .get(model_id as usize)
        .copied()
        .unwrap_or(UNKNOWN_MODEL_COLOR)
}

/// The server's latest raw (not interpolated) copy of a player.
/// `read_state` returns an owned GameState, so this returns an owned player.
fn find_player(client: &Client, id: u64) -> Option<PlayerState> {
    client
        .read_state()
        .players()
        .iter()
        .find(|p| p.id() == id)
        .cloned()
}

// --------------------------------------------------------------- drawing ----

fn make_camera(me: &LocalPlayer, third_person: bool) -> Camera3D {
    let (front, _) = camera_vectors(me.yaw, me.pitch);
    let eye = if third_person {
        // behind and a bit above our own sphere, looking the same way
        me.pos - front * 6.0 + WORLD_UP * 2.0
    } else {
        me.pos
    };
    Camera3D {
        position: eye,
        target: eye + front,
        up: WORLD_UP,
        fovy: FOV_DEGREES.to_radians(),
        ..Default::default()
    }
}

fn draw_world(
    client: &Client,
    my_id: u64,
    me: &LocalPlayer,
    camera: &Camera3D,
    third_person: bool,
    interpolate: bool,
) {
    clear_background(Color::from_rgba(20, 22, 30, 255));
    set_camera(camera);

    // Ground and grid.
    draw_plane(
        vec3(0.0, 0.0, 0.0),
        vec2(WORLD_HALF, WORLD_HALF),
        None,
        Color::from_rgba(32, 36, 48, 255),
    );
    draw_grid_ex(
        (WORLD_HALF * 2.0) as u32,
        1.0,
        Color::from_rgba(90, 90, 110, 255),
        Color::from_rgba(50, 54, 70, 255),
        vec3(0.0, 0.01, 0.0), // slightly above the plane to avoid flickering
        Quat::IDENTITY,
    );

    // A few landmarks so you can tell where you are and that you're moving.
    for (i, (x, z)) in [(-12.0, -12.0), (12.0, -12.0), (-12.0, 12.0), (12.0, 12.0), (0.0, -20.0)]
        .into_iter()
        .enumerate()
    {
        let height = 2.0 + i as f32 * 1.5;
        let center = vec3(x, height / 2.0, z);
        let size = vec3(2.0, height, 2.0);
        draw_cube(center, size, None, Color::from_rgba(70, 76, 98, 255));
        draw_cube_wires(center, size, Color::from_rgba(120, 128, 160, 255));
    }

    // Axes at the origin: X red, Y green, Z blue.
    draw_line_3d(Vec3::ZERO, vec3(3.0, 0.0, 0.0), RED);
    draw_line_3d(Vec3::ZERO, vec3(0.0, 3.0, 0.0), GREEN);
    draw_line_3d(Vec3::ZERO, vec3(0.0, 0.0, 3.0), BLUE);

    // Other players: smoothed between the last two server snapshots, or the
    // raw latest snapshot (press I to compare). Taken once per frame, so the
    // spheres and their labels use exactly the same positions.
    let state = if interpolate {
        client.get_interpolated_state()
    } else {
        client.read_state()
    };
    let others: Vec<&PlayerState> = state.players().iter().filter(|p| p.id() != my_id).collect();
    for player in &others {
        draw_player(to_vec3(player.pos()), player.yaw(), player.pitch(), player.model_id());
    }

    // Ourselves, from the local position (instant, no waiting for the
    // server). In first person we'd only see the inside of the sphere.
    if third_person {
        draw_player(me.pos, me.yaw, me.pitch, me.model_id);
    }

    // Labels need screen coordinates, so draw them after leaving 3D mode.
    let view_proj = camera.matrix();
    set_default_camera();
    for player in &others {
        let above = to_vec3(player.pos()) + WORLD_UP * (SPHERE_RADIUS + 0.4);
        if let Some(screen) = world_to_screen(view_proj, above) {
            let label = format!("player {}", player.id());
            let size = measure_text(&label, None, 18, 1.0);
            draw_text(&label, screen.x - size.width / 2.0, screen.y, 18.0, WHITE);
        }
    }
}

/// A player is a sphere in its model's colour, plus a "nose" pointing where
/// it's looking, so you can see yaw and pitch from the outside.
fn draw_player(pos: Vec3, yaw: f32, pitch: f32, model_id: u8) {
    let color = model_color(model_id);
    draw_sphere(pos, SPHERE_RADIUS, None, color);
    // macroquad has no lighting, so a darker wireframe helps show the shape
    let mut wire = color;
    wire.r *= 0.6;
    wire.g *= 0.6;
    wire.b *= 0.6;
    draw_sphere_wires(pos, SPHERE_RADIUS * 1.01, None, wire);

    let (front, _) = camera_vectors(yaw, pitch);
    let tip = pos + front * (SPHERE_RADIUS + 0.6);
    draw_line_3d(pos, tip, WHITE);
    draw_sphere(tip, 0.12, None, WHITE);
}

/// Projects a world point to pixel coordinates. None if it's behind the camera.
fn world_to_screen(view_proj: Mat4, point: Vec3) -> Option<Vec2> {
    let clip = view_proj * point.extend(1.0);
    if clip.w <= 0.0 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if ndc.x.abs() > 1.0 || ndc.y.abs() > 1.0 {
        return None;
    }
    Some(vec2(
        (ndc.x + 1.0) / 2.0 * screen_width(),
        (1.0 - ndc.y) / 2.0 * screen_height(),
    ))
}

fn draw_hud(
    client: &Client,
    my_id: u64,
    me: &LocalPlayer,
    third_person: bool,
    mouse_grabbed: bool,
    interpolate: bool,
) {
    let players = client.read_state().players().len();
    let lines = [
        format!(
            "you: player {my_id}   model {} (1-5 to change)   players on server: {players}",
            me.model_id
        ),
        format!(
            "pos ({:.1}, {:.1}, {:.1})   yaw {:.1}   pitch {:.1}   {} fps   interpolation: {} (I)",
            me.pos.x,
            me.pos.y,
            me.pos.z,
            me.yaw,
            me.pitch,
            get_fps(),
            if interpolate { "on" } else { "off" },
        ),
        format!(
            "mouse: look   WASD: move   Space/Q: up/down   Shift: sprint   V: {}   Tab: {}   Esc: quit",
            if third_person { "first person" } else { "third person" },
            if mouse_grabbed { "free mouse" } else { "grab mouse" },
        ),
    ];
    draw_rectangle(0.0, 0.0, screen_width(), 72.0, Color::new(0.0, 0.0, 0.0, 0.55));
    for (i, line) in lines.iter().enumerate() {
        draw_text(line, 10.0, 20.0 + i as f32 * 22.0, 20.0, WHITE);
    }

    // Crosshair in first person.
    if !third_person {
        let (cx, cy) = (screen_width() / 2.0, screen_height() / 2.0);
        draw_line(cx - 8.0, cy, cx + 8.0, cy, 2.0, WHITE);
        draw_line(cx, cy - 8.0, cx, cy + 8.0, 2.0, WHITE);
    }
}
