# Multi-stage build for the game server.
#
#   docker build -t multiplayer-server .
#   docker run --rm -p 9999:9999/udp multiplayer-server
#
# Or, with Docker Compose (see compose.yaml):
#   docker compose up -d --build

# ---- build stage: full Rust toolchain ------------------------------------
# Both stages use the same Debian release (trixie) so the binary is linked
# against the same glibc it will run with.
FROM rust:1-slim-trixie AS build

WORKDIR /app

# The whole workspace is copied because Cargo needs every member's manifest
# to load the workspace, even though only `server` (and `shared`) are built.
# .dockerignore keeps target/ and other junk out.
COPY . .

# --locked: fail instead of silently changing Cargo.lock.
RUN cargo build --release --locked -p server

# ---- runtime stage: just the binary ---------------------------------------
FROM debian:trixie-slim AS runtime

# Don't run a public-facing server as root.
RUN useradd --system --no-create-home --uid 10001 gameserver

COPY --from=build /app/target/release/server /usr/local/bin/server

USER gameserver

# Inside a container the server must listen on all interfaces, otherwise
# traffic forwarded by Docker never reaches it. The server needs to read
# this variable (see the notes on the code changes).
ENV SERVER_BIND_ADDR=0.0.0.0:9999

# Documentation only: the actual forwarding is set with -p / `ports:`.
EXPOSE 9999/udp

ENTRYPOINT ["/usr/local/bin/server"]
