// A tiny terminal grid game for testing the C++ bindings of the client by hand.
// It's the terminal version of grid-game/src/main.rs, written against
// client_ffi.h only.
//
// Every player is a coloured character on a grid. You are '@'. Move with the
// arrow keys or WASD; quit with q, Esc or Ctrl-C (all send Leave first).
//
// Build (from client-ffi/):
//     cargo build -p client-ffi
//     clang++ -std=c++20 examples/grid_game.cpp -I include \
//         -L ../target/debug -lclient_ffi -o grid_game
// Run the server first, then one or more ./grid_game in different terminals.
//
// NOTE: the C API has no way to ask for our own player id yet, so we can't
// tell which entry in the server state is us. We draw everyone the server
// reports, then draw ourselves ('@') from our local position on top. When
// you move, the server's (slightly older) copy of us may show for a frame
// as a trailing character. A `client_id` function would fix that.

#include "../include/client_ffi.h"

#include <chrono>
#include <cmath>
#include <cstdio>
#include <memory>
#include <string>
#include <string_view>
#include <thread>
#include <vector>

#include <termios.h>
#include <unistd.h>

namespace {

constexpr int GRID_W = 20;
constexpr int GRID_H = 15;
constexpr uint64_t JOIN_TIMEOUT_SECS = 2;

// UDP can drop packets, so re-send our position now and then even if we
// haven't moved (same idea as RESEND_INTERVAL in the Rust game).
constexpr auto RESEND_INTERVAL = std::chrono::milliseconds(250);
constexpr auto FRAME_TIME = std::chrono::milliseconds(33); // ~30 fps

const char *status_name(Status s) {
    switch (s) {
    case Status::Ok: return "Ok";
    case Status::Error: return "Error";
    case Status::NullPtr: return "NullPtr";
    }
    return "unknown";
}

// ---------------------------------------------------------------- terminal --

// Puts the terminal in "raw" mode: keys arrive immediately (no Enter needed),
// aren't echoed, and Ctrl-C arrives as a byte instead of killing us, so we
// still get to send Leave. The destructor puts everything back.
class RawTerminal {
public:
    bool enable() {
        if (tcgetattr(STDIN_FILENO, &original_) != 0) return false;
        termios raw = original_;
        raw.c_lflag &= ~(ICANON | ECHO | ISIG);
        raw.c_cc[VMIN] = 0;  // read() returns right away...
        raw.c_cc[VTIME] = 0; // ...even if no key was pressed
        if (tcsetattr(STDIN_FILENO, TCSANOW, &raw) != 0) return false;
        enabled_ = true;
        std::printf("\x1b[?25l\x1b[2J"); // hide cursor, clear screen
        return true;
    }
    ~RawTerminal() {
        if (!enabled_) return;
        tcsetattr(STDIN_FILENO, TCSANOW, &original_);
        std::printf("\x1b[?25h\n"); // show cursor again
    }

private:
    termios original_{};
    bool enabled_ = false;
};

struct Input {
    int dx = 0;
    int dy = 0;
    bool quit = false;
};

// Reads every byte that is waiting on stdin (non-blocking thanks to VMIN=0).
Input read_input() {
    Input in;
    unsigned char buf[64];
    ssize_t n = read(STDIN_FILENO, buf, sizeof buf);
    for (ssize_t i = 0; i < n; ++i) {
        unsigned char c = buf[i];
        // Arrow keys arrive as the 3-byte sequence ESC '[' A/B/C/D.
        if (c == 0x1b && i + 2 < n && buf[i + 1] == '[') {
            switch (buf[i + 2]) {
            case 'A': in.dy -= 1; break;
            case 'B': in.dy += 1; break;
            case 'C': in.dx += 1; break;
            case 'D': in.dx -= 1; break;
            }
            i += 2;
            continue;
        }
        switch (c) {
        case 'w': case 'W': in.dy -= 1; break;
        case 's': case 'S': in.dy += 1; break;
        case 'a': case 'A': in.dx -= 1; break;
        case 'd': case 'D': in.dx += 1; break;
        case 'q': case 'Q':
        case 0x1b: // lone Esc
        case 0x03: // Ctrl-C (ISIG is off, so it shows up as a byte)
            in.quit = true;
            break;
        }
    }
    return in;
}

// ------------------------------------------------------------------- game --

struct Cell {
    int x;
    int y;
    bool operator==(const Cell &) const = default;
};

int clamp(int v, int lo, int hi) { return v < lo ? lo : (v > hi ? hi : v); }

Cell position_to_cell(const Position &p) {
    return {clamp(static_cast<int>(std::lround(p.x)), 0, GRID_W - 1),
            clamp(static_cast<int>(std::lround(p.y)), 0, GRID_H - 1)};
}

Position cell_to_position(Cell c) {
    return Position{static_cast<float>(c.x), static_cast<float>(c.y), 0.0f};
}

// ANSI colour (31..36) and a label digit derived from the player id.
int color_for(uint64_t id) { return 31 + static_cast<int>(id % 6); }
char label_for(uint64_t id) { return static_cast<char>('0' + id % 10); }

// Copies the latest server state into `players`. client_read_state returns
// Error when the buffer is too small (without telling us the needed size),
// so we grow it and retry a few times.
Status read_players(Client *client, std::vector<PlayerState> &players) {
    Status s = Status::Ok;
    uintptr_t size = 0;
    s = client_state_size(client, &size);
    if (s != Status::Ok) {
        return s;
    }
    players.resize(size);
    uintptr_t written = 0;
    for (int att = 0; att < 5; att++) {
        s = client_read_state(client, players.data(), players.size(), &written);
        if (s == Status::Ok) {
            players.resize(written);
            return Status::Ok;
        }
        players.resize(players.size() * 2);
    }
    players.clear();
    return Status::Error;
}

void draw(const std::vector<PlayerState> &players, Cell me, const std::string &status_line) {
    // Build the grid as one string and print it in one go to avoid flicker.
    std::vector<std::string> cells(GRID_W * GRID_H, "\x1b[90m.\x1b[0m");

    for (const PlayerState &p : players) {
        Cell c = position_to_cell(p.pos);
        cells[c.y * GRID_W + c.x] = "\x1b[1;" + std::to_string(color_for(p.id)) + "m" +
                                    label_for(p.id) + "\x1b[0m";
    }
    cells[me.y * GRID_W + me.x] = "\x1b[1;7m@\x1b[0m"; // ourselves, on top

    std::string frame = "\x1b[H"; // cursor to top-left
    for (int y = 0; y < GRID_H; ++y) {
        for (int x = 0; x < GRID_W; ++x) {
            frame += cells[y * GRID_W + x];
            frame += ' ';
        }
        frame += "\x1b[K\r\n";
    }
    frame += "\r\nyou: @ at (" + std::to_string(me.x) + ", " + std::to_string(me.y) +
             ")   players on server: " + std::to_string(players.size()) + "\x1b[K\r\n";
    frame += "move: arrows / WASD    quit: q / Esc / Ctrl-C\x1b[K\r\n";
    frame += status_line + "\x1b[K\r\n";

    std::fwrite(frame.data(), 1, frame.size(), stdout);
    std::fflush(stdout);
}

} // namespace

int main() {
    // ---- create + join -----------------------------------------------------
    // Port 0: let the OS pick a free local port, so several games can run on
    // the same machine.
    std::string_view addr = "0.0.0.0:0";
    Client *raw_client = nullptr;
    Status s = new_client(reinterpret_cast<const uint8_t *>(addr.data()), addr.size(),
                          JOIN_TIMEOUT_SECS, &raw_client);
    if (s != Status::Ok || raw_client == nullptr) {
        std::fprintf(stderr, "new_client failed: %s\n", status_name(s));
        return 1;
    }
    // free_client runs automatically when `client` goes out of scope (RAII),
    // on every return path below.
    std::unique_ptr<Client, decltype(&free_client)> client(raw_client, &free_client);

    s = client_join(client.get());
    if (s != Status::Ok) {
        std::fprintf(stderr, "client_join failed: %s. Is the server running?\n", status_name(s));
        return 1;
    }

    RawTerminal term;
    if (!term.enable()) {
        std::fprintf(stderr, "stdin is not a terminal; run this from a real terminal\n");
        client_leave(client.get());
        return 1;
    }

    // ---- game loop ---------------------------------------------------------
    Cell me{GRID_W / 2, GRID_H / 2};
    client_update_position(client.get(), cell_to_position(me));
    auto last_sent = std::chrono::steady_clock::now();

    std::vector<PlayerState> players;
    std::string status_line;

    while (true) {
        auto frame_start = std::chrono::steady_clock::now();

        Input in = read_input();
        if (in.quit) break;

        // Network: read everything that arrived, send heartbeat if due.
        s = client_poll(client.get());
        if (s != Status::Ok) status_line = std::string("client_poll: ") + status_name(s);

        // Movement: one cell per key press, clamped to the grid.
        Cell target{clamp(me.x + in.dx, 0, GRID_W - 1), clamp(me.y + in.dy, 0, GRID_H - 1)};
        auto now = std::chrono::steady_clock::now();
        if (!(target == me) || now - last_sent >= RESEND_INTERVAL) {
            me = target;
            s = client_update_position(client.get(), cell_to_position(me));
            if (s != Status::Ok)
                status_line = std::string("client_update_position: ") + status_name(s);
            last_sent = now;
        }

        s = read_players(client.get(), players);
        if (s != Status::Ok) status_line = std::string("client_read_state: ") + status_name(s);

        draw(players, me, status_line);

        std::this_thread::sleep_until(frame_start + FRAME_TIME);
    }

    // ---- leave -------------------------------------------------------------
    s = client_leave(client.get());
    if (s != Status::Ok) std::fprintf(stderr, "client_leave failed: %s\n", status_name(s));
    return 0; // `term` restores the terminal, `client` calls free_client
}
