# Netcode and world generation guide

## Status

Written 2026-12-01 from a design discussion with the user. Both subjects are the open decisions in
`PORT_PLAN.md` §7, deferred on 2026-11-25 until the current work has to touch them. Netcode: **decided 2026-12-02,
rewritten with our own protocol** (Part 1). World generation: not rewritten (Part 2). This guide is not a
schedule. Netcode stays as ordered managed `SendData` services
and world generation stays managed until a later phase picks them up.

---

## Part 1: netcode

### Decision (user, 2026-12-02): rewrite the netcode with our own protocol

The netcode layer is rewritten, for two reasons:

- **The multithreaded engine.** Networking moves off the game thread: network threads own the sockets, and outgoing
  data is built in parallel per client from the tick snapshot (§ Architecture). Vanilla's `NetMessage` builds and
  sends each message on the main thread inside game code (`SendData` loops over clients per message), so it cannot
  be kept as it is; the sending side has to be redesigned around the snapshot anyway.
- **The in-engine mod system** (`PLATFORM_ARCHITECTURE.md` §10). Modded multiplayer needs things vanilla's protocol
  does not have: the mod list and a content fingerprint in the handshake, a name-to-ID map sync (mod content IDs are
  assigned at load), custom messages per mod, and mod-owned entity data in sync messages. A retail client cannot run
  modded content, so keeping vanilla's format buys nothing once mods are loaded.

Supporting reasons:

- **Cost.** Writing our own avoids migrating ~8,000 lines of `NetMessage` / `MessageBuffer` and lets us design delta
  snapshots, batching and interest areas from the start (already listed in `FUTURE_CHUNK_OPTIMIZATION_GUIDE.md`).
- **Room for 2.0.** Raised entity caps and per-NPC random streams are 2.0 ideas (1.0 keeps vanilla's caps and serial
  AI). Vanilla's packet formats fix the 200 / 1,000 / 255 slot caps; our own protocol does not.

Accepted cost: retail Terraria clients and existing tools (TShock and similar) cannot join.

What has to be kept from vanilla is **what** is synced and **when** (which state changes reach clients, and in which
order), because that is game behaviour. The rewrite changes how it is encoded and sent, not what players see.

### Architecture

```
 sockets ──► network threads (async I/O)
               decode packets ──► input commands ──► channel ──┐
                                                               ▼
                                        simulation thread (60 Hz tick)
                                          1. drain the channel
                                          2. apply commands in a fixed order
                                             (player slot, then arrival sequence)
                                          3. run the tick
                                          4. publish the snapshot
                                                               │
                   per-client encoders (parallel) ◄────────────┘
                     interest area ► delta vs. last acked state ► serialize ► compress
                                                               │
 sockets ◄── network threads (async I/O) ◄─────────────────────┘
```

- **Network threads** own the sockets: reading, decoding, compression and writing. A slow or lagging client
  never stalls the tick. An async runtime fits here; the 2026-11-18 decision kept `tokio` out of the
  simulation, not out of I/O.
- **Incoming packets become commands, never direct writes.** The simulation drains them at the start of the
  tick and applies them in a fixed order, the same command-buffer rule as the rest of the engine. Applying input
  as it arrives, on several threads, would make results depend on timing.
- **The simulation publishes one snapshot per tick** (the triple buffer the renderer also reads).
- **Per-client encoding runs in parallel** from that snapshot: each client's packet reads only the snapshot and
  that client's acknowledged state, and writes only its own output. Work: interest area (what is near the
  client), delta against the client's last acknowledged state, serialization, compression.
- **Reliability and ordering** live in the protocol (sequence numbers, acks, resend of unacknowledged deltas, a
  periodic full snapshot for recovery), not in the simulation.

### What threading buys, by scale

- **Small servers (1–16 players, vanilla limits):** mostly steadier tick timing, because I/O and packet building
  leave the simulation thread. Raw throughput matters little.
- **Large servers, or 10× entities:** parallel per-client encoding and deltas are a real win. Vanilla builds and
  sends messages one by one on the main thread, looping over clients for each `SendData`, so its cost grows
  with players × changes.

### Before building it

- **Measure first.** No profiling run has measured vanilla's server networking cost. Run a vanilla server with
  simulated clients at 4, 16 and 64 players and record send/receive time per tick.
- **Dependencies.** It needs the simulation thread and the snapshot interface (`PORT_PLAN.md` §9 step 4), so it
  belongs to the platform rewrite after the Player and Item modules. Until then netcode stays as ordered managed
  `SendData` services, and native code never parses packets (Player roadmap decision 2).
- **Record the decision** in `PORT_PLAN.md` §7 (taken 2026-12-02; recorded in `PLATFORM_ARCHITECTURE.md` §13
  decision 3).

---

## Part 2: world generation

### Recommendation: do not rewrite it

`WorldGen.cs` (88,520 lines in the pristine decompile) holds two different things:

| Part | When it runs | Affects play? |
|---|---|---|
| **Generation:** terrain, biomes, caves, ores, structures (~112 passes) | Once, when a world is created | No; a loading-screen wait |
| **Runtime tile operations:** `PlaceTile`, `KillTile`, `TileFrame`, `SquareTileFrame`, grass spreading, tree growth, random tile updates, `StartRoomCheck` | Every tick | Yes |

- **The runtime part is ported anyway.** By the capability rule in `PORT_PLAN.md` §7, a tile read or write is tile
  grid, ported natively whichever class it lives in. The NPC and Player modules already follow it.
- **Generation is not a performance problem.** It runs once per world and costs nothing during play. The
  in-game performance work is elsewhere: drawing (70–80% of vanilla's CPU frame), projectile-vs-NPC collision
  (12.9 ms worst case), and the simulation thread.
- **A rewrite changes the worlds.** A new generator that is not an exact port turns the same seed into a
  different world. Worlds are a large part of how the game feels (`PORT_PLAN.md` §7), so "not bit-exact" does not
  mean "anything will do".
- **Its output is a world file.** Generation produces a `.wld`, which the native side already loads, so nothing
  in the port waits on it.

### What eventually has to happen

The end state (`PORT_PLAN.md` §6) is a Rust engine without a C# host, so generation must live somewhere:

1. **Keep the C# generator as a separate tool** that produces the `.wld`, which the engine loads. Cheapest; seeds
   stay identical; the cost is a .NET dependency for world creation. **Use this until the C# host is removed.**
2. **Port it faithfully, like the other modules.** Same seed, same world, no C# dependency. Large but
   mechanical: one global random stream and sequential passes. **Do this when the C# host is removed.**
3. **Write a new generator.** Only as a feature decision (bigger worlds, new biomes, mod-supplied passes), never
   for speed, accepting that vanilla seeds no longer match.

### Speeding it up later, safely

Generation is sequential: each pass reads what earlier passes wrote, and all draw from one `WorldGen.genRand`
(3,025 uses in `WorldGen.cs`). Threading it blindly changes the world. The safe route, if creation time ever
matters:

1. **Measure.** Vanilla already times every pass (`WorldGenerator.RunPass` records `DurationMs` and logs the total
   generation time). Generate a large world a few times and find the passes that dominate.
2. **Pick only order-independent passes:** no `genRand` draws in the parallel part, and no cell written by two
   workers.
3. **Prove each one.** `RunPass` also records `genRand.Next()` after each pass (a random-stream fingerprint), and
   `WorldGenerator.HashWorld` hashes every tile. A parallel pass is accepted only if both match the serial run on
   many seeds.

If generation takes a few seconds, none of this is worth the risk. If it takes a minute and one pass dominates,
that pass is a contained target.
