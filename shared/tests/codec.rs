//! Tests for the wire format defined in `shared/src/packet.rs`.
//!
//! These are integration tests: they only use the crate's public API, exactly
//! like the client and server do. Run them with `cargo test -p shared`.
//!
//! Sections:
//!   1. golden bytes   – encoded output must match the layout table byte-for-byte
//!   2. round trips    – encode -> decode gives back the same value
//!   3. hostile input  – broken / malicious bytes return Err and never panic
//!   4. validation     – Position::is_valid and the tag enums

use shared::{
    ClientMessage, ClientMessageType, GameState, PlayerState, Position, Serializable,
    ServerMessage, ServerMessageType,
};

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

fn encode<T: Serializable>(value: &T) -> Vec<u8> {
    let mut bytes = Vec::new();
    value.serialize(&mut bytes);
    bytes
}

/// Decodes `bytes` and also returns how many bytes were left unread.
fn decode<T: Serializable>(bytes: &[u8]) -> (std::io::Result<T>, usize) {
    let mut cursor = bytes;
    let result = T::deserialize(&mut cursor);
    (result, cursor.len())
}

/// Decodes and asserts that the whole buffer was consumed.
fn decode_all<T: Serializable>(bytes: &[u8]) -> T {
    let (result, remaining) = decode::<T>(bytes);
    let value = result.expect("decoding valid bytes should succeed");
    assert_eq!(remaining, 0, "decoder left {remaining} unread bytes");
    value
}

/// Compares floats bit-for-bit, so NaN == NaN and 0.0 != -0.0.
/// The codec should reproduce the exact bits, not just a "close" value.
fn assert_same_position(a: Position, b: Position) {
    assert_eq!(
        a.x().to_bits(),
        b.x().to_bits(),
        "x differs: {} vs {}",
        a.x(),
        b.x()
    );
    assert_eq!(
        a.y().to_bits(),
        b.y().to_bits(),
        "y differs: {} vs {}",
        a.y(),
        b.y()
    );
    assert_eq!(
        a.z().to_bits(),
        b.z().to_bits(),
        "z differs: {} vs {}",
        a.z(),
        b.z()
    );
}

/// Compares every field of two players; floats bit-for-bit (see above).
fn assert_same_player(got: &PlayerState, want: &PlayerState) {
    assert_eq!(got.id(), want.id(), "id differs");
    assert_same_position(got.pos(), want.pos());
    assert_eq!(
        got.yaw().to_bits(),
        want.yaw().to_bits(),
        "yaw differs: {} vs {}",
        got.yaw(),
        want.yaw()
    );
    assert_eq!(
        got.pitch().to_bits(),
        want.pitch().to_bits(),
        "pitch differs: {} vs {}",
        got.pitch(),
        want.pitch()
    );
    assert_eq!(got.model_id(), want.model_id(), "model_id differs");
}

fn position_bytes(x: f32, y: f32, z: f32) -> Vec<u8> {
    [x.to_le_bytes(), y.to_le_bytes(), z.to_le_bytes()].concat()
}

/// Size of one encoded PlayerState:
/// position (3 x f32 = 12) + yaw (f32 = 4) + pitch (f32 = 4) + id (u64 = 8) + model_id (u8 = 1)
const PLAYER_STATE_BYTES: usize = 12 + 4 + 4 + 8 + 1;

/// A player with every field at its default except the id.
fn player(id: u64) -> PlayerState {
    PlayerState::new(Position::new(0.0, 0.0, 0.0), 0.0, 0.0, id, 0)
}

fn sample_players() -> Vec<PlayerState> {
    vec![
        PlayerState::new(Position::new(0.0, 0.0, 0.0), 0.0, 0.0, 0, 0),
        // typical values, matching the engine's camera (yaw -90, pitch in [-89, 89])
        PlayerState::new(Position::new(1.5, -2.25, 1000.125), -90.0, 45.5, 42, 3),
        // edge values for every field
        PlayerState::new(
            Position::new(f32::MAX, f32::MIN, -0.0),
            359.999,
            -89.0,
            u64::MAX,
            u8::MAX,
        ),
    ]
}

/// Tiny deterministic pseudo-random generator (xorshift), so the
/// "random garbage" test needs no extra dependency and is reproducible.
struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

// ---------------------------------------------------------------------------
// 1. golden bytes: must match the layout table in packet.rs
// ---------------------------------------------------------------------------

#[test]
fn golden_client_messages_without_payload() {
    assert_eq!(encode(&ClientMessage::Join()), vec![0]);
    assert_eq!(encode(&ClientMessage::Leave()), vec![1]);
    assert_eq!(encode(&ClientMessage::HeartBeat()), vec![2]);
}

#[test]
fn golden_update_position_is_13_bytes() {
    let msg = ClientMessage::UpdatePosition(Position::new(1.0, -2.5, 0.0));

    let mut expected = vec![3];
    expected.extend(position_bytes(1.0, -2.5, 0.0));

    let bytes = encode(&msg);
    assert_eq!(bytes.len(), 13);
    assert_eq!(bytes, expected);
}

#[test]
fn golden_transform_position_is_21_bytes() {
    let msg = ClientMessage::TransformPosition(Position::new(1.0, -2.5, 0.0), -90.0, 30.0);

    let mut expected = vec![4];
    expected.extend(position_bytes(1.0, -2.5, 0.0));
    expected.extend((-90.0f32).to_le_bytes()); // yaw
    expected.extend(30.0f32.to_le_bytes()); // pitch

    let bytes = encode(&msg);
    assert_eq!(bytes.len(), 21);
    assert_eq!(bytes, expected);
}

#[test]
fn golden_set_model_is_2_bytes() {
    assert_eq!(encode(&ClientMessage::SetModel(0)), vec![5, 0]);
    assert_eq!(encode(&ClientMessage::SetModel(7)), vec![5, 7]);
    assert_eq!(encode(&ClientMessage::SetModel(u8::MAX)), vec![5, 255]);
}

#[test]
fn golden_hello_is_9_bytes_little_endian() {
    // id = 0x0807060504030201 -> little endian puts the lowest byte first
    let bytes = encode(&ServerMessage::Hello(0x0807_0605_0403_0201));
    assert_eq!(bytes.len(), 9);
    assert_eq!(
        bytes,
        vec![0, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
    );
}

#[test]
fn golden_empty_world_state() {
    let msg = ServerMessage::WorldState(GameState::new(vec![]));
    assert_eq!(encode(&msg), vec![1, 0]);
}

#[test]
fn golden_world_state_with_one_player() {
    let player = PlayerState::new(Position::new(1.0, 2.0, 3.0), -90.0, 12.5, 7, 4);
    let msg = ServerMessage::WorldState(GameState::new(vec![player]));

    // tag + count + PlayerState (position, yaw, pitch, id, model_id)
    let mut expected = vec![1, 1];
    expected.extend(position_bytes(1.0, 2.0, 3.0));
    expected.extend((-90.0f32).to_le_bytes());
    expected.extend(12.5f32.to_le_bytes());
    expected.extend(7u64.to_le_bytes());
    expected.push(4);

    let bytes = encode(&msg);
    assert_eq!(bytes.len(), 2 + PLAYER_STATE_BYTES);
    assert_eq!(bytes, expected);
}

#[test]
fn golden_player_state_is_29_bytes() {
    assert_eq!(PLAYER_STATE_BYTES, 29);
    assert_eq!(encode(&player(0)).len(), PLAYER_STATE_BYTES);
}

#[test]
fn golden_player_state_field_order() {
    // Every field gets a different value, so swapping any two fields in
    // serialize (e.g. yaw and pitch) changes the bytes and fails this test.
    let player = PlayerState::new(Position::new(1.0, 2.0, 3.0), 4.0, 5.0, 6, 7);

    let mut expected = position_bytes(1.0, 2.0, 3.0);
    expected.extend(4.0f32.to_le_bytes()); // yaw
    expected.extend(5.0f32.to_le_bytes()); // pitch
    expected.extend(6u64.to_le_bytes()); // id
    expected.push(7); // model_id

    assert_eq!(encode(&player), expected);
}

// ---------------------------------------------------------------------------
// 2. round trips
// ---------------------------------------------------------------------------

#[test]
fn round_trip_primitives() {
    for v in [0u8, 1, 127, 255] {
        assert_eq!(decode_all::<u8>(&encode(&v)), v);
    }
    for v in [0u32, 1, 0xDEAD_BEEF, u32::MAX] {
        assert_eq!(decode_all::<u32>(&encode(&v)), v);
    }
    for v in [0u64, 1, 0xDEAD_BEEF_CAFE_F00D, u64::MAX] {
        assert_eq!(decode_all::<u64>(&encode(&v)), v);
    }
    for v in [0.0f32, -0.0, 1.5, -3.25, f32::MIN, f32::MAX, f32::EPSILON] {
        assert_eq!(decode_all::<f32>(&encode(&v)).to_bits(), v.to_bits());
    }
}

#[test]
fn round_trip_join_leave_heartbeat() {
    assert!(matches!(
        decode_all::<ClientMessage>(&encode(&ClientMessage::Join())),
        ClientMessage::Join()
    ));
    assert!(matches!(
        decode_all::<ClientMessage>(&encode(&ClientMessage::Leave())),
        ClientMessage::Leave()
    ));
    assert!(matches!(
        decode_all::<ClientMessage>(&encode(&ClientMessage::HeartBeat())),
        ClientMessage::HeartBeat()
    ));
}

#[test]
fn round_trip_update_position() {
    let positions = [
        Position::new(0.0, 0.0, 0.0),
        Position::new(1.2, 3.1, -0.4),
        Position::new(-0.0, f32::MAX, f32::MIN_POSITIVE),
    ];
    for pos in positions {
        let decoded = decode_all::<ClientMessage>(&encode(&ClientMessage::UpdatePosition(pos)));
        match decoded {
            ClientMessage::UpdatePosition(got) => assert_same_position(got, pos),
            _ => panic!("decoded into the wrong variant"),
        }
    }
}

#[test]
fn round_trip_transform_position() {
    let cases = [
        (Position::new(0.0, 0.0, 0.0), 0.0f32, 0.0f32),
        (Position::new(1.2, 3.1, -0.4), -90.0, 45.5),
        (Position::new(-0.0, f32::MAX, f32::MIN_POSITIVE), 359.999, -89.0),
    ];
    for (pos, yaw, pitch) in cases {
        let bytes = encode(&ClientMessage::TransformPosition(pos, yaw, pitch));
        match decode_all::<ClientMessage>(&bytes) {
            ClientMessage::TransformPosition(got_pos, got_yaw, got_pitch) => {
                assert_same_position(got_pos, pos);
                assert_eq!(got_yaw.to_bits(), yaw.to_bits(), "yaw differs");
                assert_eq!(got_pitch.to_bits(), pitch.to_bits(), "pitch differs");
            }
            _ => panic!("decoded into the wrong variant"),
        }
    }
}

#[test]
fn round_trip_set_model() {
    for model_id in [0u8, 1, 42, u8::MAX] {
        match decode_all::<ClientMessage>(&encode(&ClientMessage::SetModel(model_id))) {
            ClientMessage::SetModel(got) => assert_eq!(got, model_id),
            _ => panic!("decoded into the wrong variant"),
        }
    }
}

#[test]
fn round_trip_hello() {
    for id in [0u64, 1, 12345, u64::MAX] {
        match decode_all::<ServerMessage>(&encode(&ServerMessage::Hello(id))) {
            ServerMessage::Hello(got) => assert_eq!(got, id),
            _ => panic!("decoded into the wrong variant"),
        }
    }
}

#[test]
fn round_trip_world_state() {
    let original = sample_players();
    let bytes = encode(&ServerMessage::WorldState(GameState::new(sample_players())));

    match decode_all::<ServerMessage>(&bytes) {
        ServerMessage::WorldState(state) => {
            let decoded = state.players();
            assert_eq!(decoded.len(), original.len());
            for (got, want) in decoded.iter().zip(&original) {
                assert_same_player(got, want);
            }
        }
        _ => panic!("decoded into the wrong variant"),
    }
}

#[test]
fn round_trip_world_state_with_max_count() {
    // the count is a u8, so 255 players is the largest valid WorldState
    let players: Vec<PlayerState> = (0..255u64)
        .map(|i| {
            PlayerState::new(
                Position::new(i as f32, 0.0, 0.0),
                i as f32,
                -(i as f32),
                i,
                i as u8,
            )
        })
        .collect();
    let bytes = encode(&GameState::new(players));
    assert_eq!(bytes.len(), 1 + 255 * PLAYER_STATE_BYTES);

    let decoded = decode_all::<GameState>(&bytes);
    assert_eq!(decoded.players().len(), 255);
    let last = &decoded.players()[254];
    assert_eq!(last.id(), 254);
    assert_eq!(last.yaw(), 254.0);
    assert_eq!(last.pitch(), -254.0);
    assert_eq!(last.model_id(), 254);
}

#[test]
fn round_trip_single_player_state() {
    for want in sample_players() {
        let got = decode_all::<PlayerState>(&encode(&want));
        assert_same_player(&got, &want);
    }
}

#[test]
fn decoding_consumes_only_one_message() {
    // The decoder must stop exactly at the end of a message and leave the rest
    // untouched. Rejecting leftovers is the caller's job (see process_tick).
    let mut bytes = encode(&ClientMessage::HeartBeat());
    bytes.extend([0xAA, 0xBB]);

    let (result, remaining) = decode::<ClientMessage>(&bytes);
    assert!(matches!(result, Ok(ClientMessage::HeartBeat())));
    assert_eq!(remaining, 2);
}

// ---------------------------------------------------------------------------
// 3. hostile input: must return Err, never panic
// ---------------------------------------------------------------------------

#[test]
fn empty_buffer_is_an_error() {
    assert!(decode::<ClientMessage>(&[]).0.is_err());
    assert!(decode::<ServerMessage>(&[]).0.is_err());
    assert!(decode::<GameState>(&[]).0.is_err());
    assert!(decode::<Position>(&[]).0.is_err());
}

#[test]
fn unknown_client_tags_are_errors() {
    // Pad with enough zero bytes for the biggest message (TransformPosition,
    // 20 bytes of payload), so a rejection can only mean "unknown tag" and
    // not "payload too short".
    for tag in 6..=u8::MAX {
        let mut bytes = vec![tag];
        bytes.extend([0u8; 20]);
        let (result, _) = decode::<ClientMessage>(&bytes);
        assert!(result.is_err(), "tag {tag} should be rejected");
    }
    // the bare tag on its own too
    for tag in 6..=u8::MAX {
        let (result, _) = decode::<ClientMessage>(&[tag]);
        assert!(result.is_err(), "tag {tag} should be rejected");
    }
}

#[test]
fn unknown_server_tags_are_errors() {
    for tag in 2..=u8::MAX {
        let (result, _) = decode::<ServerMessage>(&[tag, 0, 0, 0, 0]);
        assert!(result.is_err(), "tag {tag} should be rejected");
    }
}

#[test]
fn every_truncation_of_update_position_is_an_error() {
    let bytes = encode(&ClientMessage::UpdatePosition(Position::new(1.0, 2.0, 3.0)));
    // tag alone, tag + 1 byte, ... up to one byte short of complete
    for len in 1..bytes.len() {
        let (result, _) = decode::<ClientMessage>(&bytes[..len]);
        assert!(
            result.is_err(),
            "{len} of {} bytes should be rejected",
            bytes.len()
        );
    }
}

#[test]
fn every_truncation_of_transform_position_is_an_error() {
    let msg = ClientMessage::TransformPosition(Position::new(1.0, 2.0, 3.0), 4.0, 5.0);
    let bytes = encode(&msg);
    for len in 1..bytes.len() {
        let (result, _) = decode::<ClientMessage>(&bytes[..len]);
        assert!(
            result.is_err(),
            "{len} of {} bytes should be rejected",
            bytes.len()
        );
    }
}

#[test]
fn set_model_without_payload_is_an_error() {
    assert!(decode::<ClientMessage>(&[5]).0.is_err());
}

#[test]
fn every_truncation_of_hello_is_an_error() {
    let bytes = encode(&ServerMessage::Hello(99));
    for len in 1..bytes.len() {
        assert!(decode::<ServerMessage>(&bytes[..len]).0.is_err());
    }
}

#[test]
fn every_truncation_of_world_state_is_an_error() {
    let bytes = encode(&ServerMessage::WorldState(GameState::new(sample_players())));
    for len in 1..bytes.len() {
        assert!(
            decode::<ServerMessage>(&bytes[..len]).0.is_err(),
            "{len} of {} bytes should be rejected",
            bytes.len()
        );
    }
}

#[test]
fn world_state_count_larger_than_data_is_an_error() {
    // says 3 players, but only contains 1
    let mut bytes = vec![3];
    bytes.extend(encode(&player(1)));
    assert!(decode::<GameState>(&bytes).0.is_err());

    // says 2 players, but the second one is missing its last byte (model_id)
    let mut bytes = vec![2];
    bytes.extend(encode(&player(1)));
    bytes.extend(encode(&player(2)));
    bytes.pop();
    assert!(decode::<GameState>(&bytes).0.is_err());

    // says 255 players, contains none
    assert!(decode::<GameState>(&[255]).0.is_err());
}

#[test]
fn single_bytes_never_panic() {
    for b in 0..=u8::MAX {
        let _ = decode::<ClientMessage>(&[b]);
        let _ = decode::<ServerMessage>(&[b]);
        let _ = decode::<GameState>(&[b]);
    }
}

#[test]
fn random_garbage_never_panics() {
    // A poor man's fuzzer: decode lots of random buffers.
    // The test only fails if the decoder panics.
    let mut rng = XorShift(0x9E37_79B9_7F4A_7C15);
    let mut buf = Vec::new();
    for _ in 0..20_000 {
        let len = (rng.next() % 64) as usize;
        buf.clear();
        buf.extend((0..len).map(|_| rng.next() as u8));

        let _ = decode::<ClientMessage>(&buf);
        let _ = decode::<ServerMessage>(&buf);
    }
}

// ---------------------------------------------------------------------------
// 4. validation helpers and tag enums
// ---------------------------------------------------------------------------

#[test]
fn finite_positions_are_valid() {
    assert!(Position::new(0.0, 0.0, 0.0).is_valid());
    assert!(Position::new(-1.5, 2.0, 1e30).is_valid());
    assert!(Position::new(f32::MAX, f32::MIN, -0.0).is_valid());
}

#[test]
fn non_finite_positions_are_invalid() {
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for v in bad {
        assert!(!Position::new(v, 0.0, 0.0).is_valid(), "x = {v}");
        assert!(!Position::new(0.0, v, 0.0).is_valid(), "y = {v}");
        assert!(!Position::new(0.0, 0.0, v).is_valid(), "z = {v}");
    }
}

#[test]
fn nan_survives_the_wire_and_is_caught_by_is_valid() {
    // The codec accepts any 4 bytes as an f32, so NaN from the network decodes
    // successfully. It's up to the server to reject it with is_valid().
    let mut bytes = vec![3];
    bytes.extend(position_bytes(f32::NAN, 0.0, 0.0));

    match decode_all::<ClientMessage>(&bytes) {
        ClientMessage::UpdatePosition(pos) => {
            assert!(pos.x().is_nan());
            assert!(!pos.is_valid());
        }
        _ => panic!("decoded into the wrong variant"),
    }
}

#[test]
fn client_tag_enum_matches_wire_values() {
    assert!(matches!(
        ClientMessageType::n(0),
        Some(ClientMessageType::Join)
    ));
    assert!(matches!(
        ClientMessageType::n(1),
        Some(ClientMessageType::Leave)
    ));
    assert!(matches!(
        ClientMessageType::n(2),
        Some(ClientMessageType::HeartBeat)
    ));
    assert!(matches!(
        ClientMessageType::n(3),
        Some(ClientMessageType::UpdatePosition)
    ));
    assert!(matches!(
        ClientMessageType::n(4),
        Some(ClientMessageType::TransformPosition)
    ));
    assert!(matches!(
        ClientMessageType::n(5),
        Some(ClientMessageType::SetModel)
    ));
    assert!(ClientMessageType::n(6).is_none());
}

#[test]
fn server_tag_enum_matches_wire_values() {
    assert!(matches!(
        ServerMessageType::n(0),
        Some(ServerMessageType::Hello)
    ));
    assert!(matches!(
        ServerMessageType::n(1),
        Some(ServerMessageType::WorldState)
    ));
    assert!(ServerMessageType::n(2).is_none());
}
