#include "../include/client_ffi.h"

int main() {
    const unsigned char *addr = reinterpret_cast<const unsigned char *>("0.0.0.0:0");
    Client *client = nullptr;
    Status status = new_client(addr, 9, 5, &client);
    if (status != Status::Ok) {
        printf("Failed to create client\n");
        return 1;
    }
    status = client_join(client);
    if (status != Status::Ok) {
        printf("Failed to join client\n");
        free_client(client);
        return 1;
    }
    status = client_update_position(client, Position{1.0f, 2.0f, 3.0f});
    if (status != Status::Ok) {
        printf("Failed to update position\n");
        client_leave(client);
        free_client(client);
        return 1;
    }

    client_poll(client);
    
    PlayerState *players = (PlayerState*)malloc(10 * sizeof(PlayerState));
    uint32_t size = 10;
    uintptr_t players_written = 0;
    status = client_read_state(client, players, size, &players_written);
    if (status != Status::Ok) {
        printf("Failed to set state\n");
        free(players);
        client_leave(client);
        free_client(client);
        return 1;
    }

    printf("Read %zu players\n", players_written);
    for (uintptr_t i = 0; i < players_written; ++i) {
        printf("Player %zu: ID=%llu, Position=(%f, %f, %f)\n", i, players[i].id, players[i].pos.x, players[i].pos.y, players[i].pos.z);
    }

    status = client_leave(client);
    if (status != Status::Ok) {
        printf("Failed to leave client\n");
        free_client(client);
        return 1;
    }
    free_client(client);
}
