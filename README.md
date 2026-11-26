*This project has been created as part of the 42 curriculum by tlaranje, igomes-d, and febraga-.*

# TAP — The Answer Protocol

## Description

TAP is a multiplayer, text-based adventure built around a TCP server and two clients: a command-line client and a graphical client. Players share a world of connected rooms where they can explore, collect items, talk to NPCs, complete quests, fight enemies, chat, and form groups.

The server is written in Rust and uses Tokio for asynchronous networking. The world is loaded from YAML. The protocol is line-oriented UTF-8 text based on RFC 42TAP.

## Features

- TCP server supporting concurrent player connections.
- CLI client for sending protocol commands and viewing server messages.
- Native GUI client built with `eframe`/`egui`.
- Shared world data in `data/world.yaml`, with runtime validation of room exits and world references.
- Room, global, and group chat; player presence and group events.
- Items, NPC interactions, combat, healing, quests, and respawning.
- Text and JSON server log formats.

## Instructions

Install Rust and Cargo with a toolchain that supports the Rust 2024 edition (Rust 1.85 or newer). The GUI also requires the platform libraries needed by `eframe`/`egui`.

Fetch dependencies and compile the project:

```bash
cargo fetch
cargo build --bins
```

The server defaults to `127.0.0.2:4242` and loads `data/world.yaml`. Start it from the repository root:

```bash
cargo run --bin server
```

Server options can be passed after Cargo's `--` separator:

```bash
cargo run --bin server -- --host 127.0.0.2 --port 4242
```

The server also accepts `--world PATH` and `--log-format text|json`. The same values can be supplied through `TAP_WORLD`, `TAP_HOST`, `TAP_PORT`, and `TAP_LOG_FORMAT`; command-line options take precedence over environment variables, which take precedence over defaults. The address and port must be available on the host.

Run the CLI client in another terminal. It reads its connection address from `TAP_HOST` and `TAP_PORT`:

```bash
TAP_HOST=127.0.0.2 TAP_PORT=4242 cargo run --bin cli
```

Run the GUI client in another terminal:

```bash
cargo run --bin gui
```

The GUI's connection bar lets the user enter the server address and player name before connecting. The CLI asks for a player name after it connects.

The default server address is a loopback address and is intended for clients running on the same machine. To accept connections through another interface, bind the server to an appropriate local address (for example, `--host 0.0.0.0`) and connect clients to the server machine's reachable address.

## Architecture

The server uses Tokio and an actor-style design. The listener accepts TCP connections and starts player handling tasks. Separate asynchronous actors manage authentication, the global player registry and chat, and each room's players, resources, and NPC state. Actors communicate through Tokio message channels; this keeps room-level state changes coordinated while allowing clients to act concurrently.

The CLI uses an asynchronous select loop to handle terminal input and server messages. The GUI is built with `eframe`/`egui`; its network worker handles the TCP stream while the UI processes incoming messages and queues player actions.

## Protocol Implementation

The project implements the TAP line protocol over TCP using UTF-8 and newline-delimited messages. The server sends `OK hello proto=1` on connection, then clients authenticate with `CONNECT <username>`. The command-line and graphical clients support asynchronous server messages as well as command responses.

The core protocol commands implemented by the server include `CONNECT`, `LOOK`, `MOVE`, `QUIT`, `CHAT`, `WHO`, `GROUP`, `TAKE`, `DROP`, `INVENTORY`, `TALK`, `ATTACK`, `STATUS`, `QUEST`, and `QUESTS`.

The implementation adds commands beyond those in RFC 42TAP to support the selected game mechanics and clients:

- `PLAYERS` returns the online player list.
- `SOULS` displays defeated NPC counts used for quest objectives.
- `HEAL <item>` consumes a healing item.
- `DEFEND` and `FLEE` provide additional combat actions.
- `ACTIVATE_QUEST <quest-id> <npc>`, `COMPLETE_QUEST <quest-id>`, and `FORGET_QUEST <quest-id>` manage quest progression.

It also emits additional events for resource changes, respawns, combat, healing, player deaths, and group membership. These are extensions to the event set in the RFC and are used by the clients to keep their views synchronized. Server error messages include RFC codes where applicable and additional implementation-specific errors such as `BAD_COMMAND`, `INSUFFICIENT`, `TOO_MANY_REQUESTS`, and `TIMEOUT`.

The RFC leaves details such as combat and quest progression to each implementation. Those choices are described below. Any further protocol differences discovered during interoperability testing should be documented here.

## Combat System

Players start with the configured maximum health (100 HP in the sample world). The sample world sets base player damage to 8. An attack adds the damage bonuses of items in the player's inventory, then subtracts the target NPC's defense; the resulting damage is at least 1.

Combat is resolved when a player sends `ATTACK <npc>`. If the NPC survives, it counterattacks in the same resolution. NPC damage is its configured attack value, reduced by half (integer division) if the player previously used `DEFEND`. The defending stance applies to the next attack resolution and is then cleared. `FLEE` ends the stance and emits a room event; movement also clears the stance.

When an enemy's HP reaches zero, it is removed from the room and may respawn after its configured delay. When a player's HP reaches zero, the player respawns in the configured safe room with the configured fraction of maximum HP (50% in the sample world). `STATUS` reports current and maximum HP and the current defending/healthy status. `HEAL <item>` consumes a healing item and restores its configured amount, up to maximum HP.

This is a simple command-driven combat system rather than a timed initiative queue: each `ATTACK` request is one exchange, and a surviving enemy counterattacks immediately. The world file defines NPC HP, attack, and defense values, as well as item damage/healing values.

## Quest System

Quest definitions in the YAML world describe objectives, rewards, and optional prerequisites. NPCs can offer quests. Players activate an offered quest with `ACTIVATE_QUEST`; prerequisite quests must already be completed.

Objectives are checked when the player requests `COMPLETE_QUEST`. Item objectives are checked against inventory, while NPC defeat objectives are checked against the player's recorded defeated-NPC counts. If the objectives are met, required items or defeat counts are consumed, the quest is marked complete, and configured item rewards are added to inventory. `QUESTS` lists active and completed quests, and `FORGET_QUEST` abandons an active or completed quest record.

The sample world includes fetch, delivery, and enemy-defeat quests, including a prerequisite quest chain. Quest progress is not persisted across server restarts.

## World Design

The default world is defined in [`data/world.yaml`](./data/world.yaml). It contains ten rooms linked into a navigable map with loops and optional paths, seven item definitions, six NPC definitions, and four quests.

The NPC roles include dialogue characters, quest givers, a merchant, and hostile enemies. Obtainable items include healing herbs, bread, ale, a sword, and gold coins; the sword adds combat damage, while bread and ale restore HP. Other items are decorative and cannot be taken.

At startup, the server validates the world data, including required room/item/quest counts, room exits, references between rooms and resources, and quest references. `data/world_min.yaml` is a small example and does not meet the project's required world size. `data/world_broken.yaml` is intentionally invalid and can be used to inspect validation errors.

## Server Logging

The server supports human-readable text logging and structured JSON logging. Each log record includes a timestamp, severity level, category, message, and, where provided, structured fields. Informational and warning messages are written to standard output; error-level messages are written to standard error.

Logs cover server startup, connections and disconnections, player commands, world changes, chat, quests, combat, and abuse-related events such as rapid connections. Choose a format when starting the server:

```bash
cargo run --bin server -- --log-format json
```

The default is `text`. Set `TAP_LOG_FORMAT=json` to select JSON through the environment instead. Logs are written to the server process's terminal; redirect or collect that output with the shell or process manager used to run the server.

## Group Contributions

The repository history and team contributions cover the GUI, server, and CLI components:

- **tlaranje** — Implemented and refined the native GUI, including the world and room views, item and inventory actions, quest and group panels, chat and protocol logs, and the connection interface. Integrated the UI with the server so player actions and incoming updates are reflected in the interface.
- **igomes-d** — Refactored the server to use Tokio asynchronous networking and an actor-based design. Contributed to server-side connection handling, command processing, shared room and player state, and the systems supporting world interactions.
- **febrag-** — Implemented the interactive CLI client, including TCP connection and player authentication, terminal input for sending game commands, and real-time display and formatting of server responses and events. Added a built-in `HELP` command to explain the available player commands.

Verify that these login names match the team's official 42 logins before submission.

## Building and Running

Cargo is the Rust build and dependency-management tool for this repository. From the project root:

| Purpose | Command |
| --- | --- |
| Build all binaries | `cargo build --bins` |
| Run the server | `cargo run --bin server -- --host 127.0.0.2 --port 4242` |
| Run the CLI client | `TAP_HOST=127.0.0.2 TAP_PORT=4242 cargo run --bin cli` |
| Run the GUI client | `cargo run --bin gui` |
| Format check | `cargo fmt --all -- --check` |
| Lint | `cargo clippy --all-targets --all-features -- -D warnings` |
| Remove build artifacts | `cargo clean` |

No separate Makefile is currently provided; these Cargo commands are the build, run, lint, test, and clean commands for the project.

## Testing

Run formatting, lint, and test checks from the repository root:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

The repository currently has no dedicated automated integration-test suite. Test multiplayer behavior manually by running one server and at least two clients:

1. Connect both clients with different player names and confirm that room presence and `WHO`/`PLAYERS` information update.
2. Use `CHAT GLOBAL`, `CHAT ROOM`, and group commands; verify that messages and membership events reach the appropriate clients.
3. Explore the map with `LOOK` and `MOVE`; check that invalid exits return an error.
4. Take and drop items from two clients and confirm that room contents update without duplicating an item.
5. Accept and complete a collection quest; also try completing it before its objectives are met and confirm the server rejects it.
6. Fight a hostile NPC with and without `DEFEND`; check `STATUS`, healing, death, respawn, and NPC respawn behavior.
7. Try invalid item/NPC names, duplicate usernames, and a malformed command to check error handling.

## Resources

- [RFC 42TAP — The Answer Protocol](./RFC_42TAP_Protocol.md), the protocol specification included with this project.
- [The Rust Programming Language](https://doc.rust-lang.org/book/).
- [The Rust Standard Library documentation](https://doc.rust-lang.org/std/).
- [Tokio documentation](https://docs.rs/tokio/), for asynchronous networking and runtime APIs.
- [Clap documentation](https://docs.rs/clap/), for server command-line argument parsing.
- [egui documentation](https://docs.rs/egui/) and [eframe documentation](https://docs.rs/eframe/), for the graphical client.

### AI Usage

AI assistance was used to explain Rust command-line argument handling and TCP connection behavior, help diagnose why a client can wait after a TCP connection succeeds, compare the repository with the assignment requirements, and draft this README. The project code and runtime behavior should be validated by the team using the build, lint, and manual testing instructions above.
