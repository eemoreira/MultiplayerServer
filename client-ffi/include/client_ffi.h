#include <cstdarg>
#include <cstdint>
#include <cstdlib>
#include <ostream>
#include <new>

enum class Status {
  Ok = 0,
  Error = 1,
  NullPtr = 2,
};

struct Client;

struct Position {
  float x;
  float y;
  float z;
};

struct PlayerState {
  Position pos;
  float yaw;
  float pitch;
  uint64_t id;
  uint8_t model_id;
};

extern "C" {

Status new_client(const uint8_t *addr, uintptr_t addr_size, uint64_t secs, Client **out);

Status free_client(Client *ptr);

Status client_join(Client *ptr);

Status client_leave(Client *ptr);

Status client_update_position(Client *ptr, Position pos);

Status client_set_state(Client *ptr, PlayerState *players_ptr, uintptr_t players_cnt);

Status client_state_size(Client *ptr, uintptr_t *size);

Status client_read_state(Client *ptr,
                         PlayerState *players_ptr,
                         uintptr_t size,
                         uintptr_t *players_written);

Status client_poll(Client *ptr);

}  // extern "C"
