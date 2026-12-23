# Plan 73: step 11, simulation and drawing at their own pace

The split and the estimates are in `HANDOFF.md` ("Step 11, proposed split"). Each part waits for the user's go.

## 11-0 status: the slow native tick (2026-12-23)

**Problem.** With the native sim the host needed 34 ms a tick (town, clothes and chests scenes) against 3.1-3.5 ms with `NATIVE_SIM=0`. A tick must
fit in 16.7 ms.

**Cause.** Not the ported Rust (about 2% of the time) but the C# side of the bridges, on Mono, whose struct copies go byte by byte:

| Found | Now |
|---|---|
| Each command of a player entry (190 a tick, in 117 entries) packed the 10 KB record twice, applied all of it and repacked every table (players, NPCs, projectiles, items) | One pack; `ApplyChanged` writes only the field groups that differ from the last packed record; the tables are packed at the first native read (`trs_player_set_lazy`, `fresh()` in `player.rs`) |
| A tile property read copied the whole 16-byte tile record | `TileGridBridge.At` returns it by reference (rewriter mode `tile-grid-native-write`, both trees) |
| `SolidCollisionBridge.EnsureRules` compared 11 rule tables entry by entry before every collision query | Block compares (`trs_mem_same`) |
| The random generator's state went through `FieldInfo`, and every draw built its log text | Compiled accessors, direct copies, text only on a mismatch or with a tape, the last generator's handle kept |
| The item table was packed for every entry and asked about 30 item sets per row | Packed at the first read (that pack is also the restore copy); the set bits are kept per item type |
| About 40 commands a tick called a method with no case for the item (`ApplyMusicBox`, `ApplyShader`, `UpdateBootVisualEffects`) or wrote a field that only managed code reads | `PlayerBridge.Quiet`: no write-back and no repack (`PLAYER_RECORD_QUIET`) |
| The research list was rebuilt each tick, the snapshot dump copied byte by byte, the chunk hash read tile properties | Rebuilt on an edit or once a second; block copies; hashed in place |

**Rules that follow.**

- A new command that changes other entities must call `InvalidateContext`, as before. A native read of `ctx.items`, `players`, `npcs` or `projectiles`
  must go through the `PlayerContext` accessors, or call `fresh()` first: a direct slice read can see a stale table.
- `Quiet` lists the item types its callees handle. A mod (or a port) that adds a case to one of those methods must add the type there.
- The per-type set bits assume that the `ItemID.Sets` entries they come from do not change after content load.

**Measuring.** `PLAYER_TIMING=1` prints the counters every 500 ticks in the linked host (`[PLAYER-TIMING]`: packs, applies, time per entry, the most
frequent commands). `[HOST] timing` in `client.log` gives the tick itself.

**Result** (mean sim tick, `[HOST] timing`):

| Scene | Before | After | `NATIVE_SIM=0` |
|---|---|---|---|
| idle arena, alone (after tick 600) | 31.8 ms | 11.2 ms (with `PLAYER_TIMING=1`) | not measured alone |
| town, clothes, chests, with a second capture running | about 34 ms | 12.9, 14.2, 14.6 ms | 2.7-3.2 ms |
| items, tileuse, effects, death, with a second capture running | not measured | 13.5, 13.9, 15.8, 13.6 ms | 2.4-3.1 ms |
| town, alone | not measured | 10.7 ms, p99 22.6 ms | not measured |

It fits the 16.7 ms budget on average, not always: the slowest ticks are above it, and the native sim is still 3-4 times slower than the managed one. The
rest is spread over the same kind of copying (player commands about 5 ms, NPC records, world items) with no single large cost left; it shrinks as managed
code around the pumps becomes native (step 15). A loaded world (boss, invasion, crowded town) was not measured: do it with 11d's stall tests.

**Checks.** 5,897 Rust tests; the self-checks of the pumps at start; scenes town, clothes, chests, items, tileuse, effects and death native against
`NATIVE_SIM=0` with `SIM_EFFECTS=0`: same `[CAP]` lines apart from the counters of native calls; pictures compared for all but effects: equal, except the
items scene. There the scripted `craft` event needs the native sim (`ItemFxBridge.LinkedCraft`), and the clouds drift between two runs of the same build.

**To watch.** One host abort inside `libterraria_rs.so` at 15:47 on 2026-12-23, from a build made during 10b-12c that no longer exists; not seen again in
the runs since. If a native crash shows up, start with `coredumpctl info`.

## 11a status: the link on its own thread (2026-12-23)

**What changed.** `SimLink` (`trs_client/src/frame.rs`) starts a thread named `sim` that owns the tick source (the host link and its process).

| Direction | How |
|---|---|
| To the sim thread | One `TickRequest` per tick over a channel: input, pointer, tile rectangle, profile actions, action frames |
| State back | The down-frame, through the atomic `TripleBuffer` (`sim/snapshot.rs`; `split()` gives a `TripleWriter` and a `TripleReader`) |
| One-time data back | One `TickEvents` per tick (`trs_client/src/sim_events.rs`), in an ordered queue: effect rows, popups, hits (dust, gore, combat text), tile blocks, the map-open signal, the item icon cache update, and the five parts the host sends only on a change (nearby chests, research, achievement list, bestiary rows, set table) |

The draw loop reads `sim.events()`; the "last tick applied" variables of the popups, hits, achievement cards, map and icon cache are gone.

**Unchanged on purpose.** One tick per frame, and the draw loop still waits for it. This sub-step gains no speed: the clock is 11b, drawing without the
wait is 11c. No snapshot bump, no new link signal, no C# change.

**Rules that follow.**

- The sim thread sends a tick's events before it publishes the tick's state. The reader takes the state first, then the events up to that tick, so it never
  sees a tick without its events or an event before its state. The order goes by the sim thread's own count (`seq`), not the host's tick.
- A new feed must be sorted: whole every tick stays in `SnapshotFrame`; anything that happens once, or is sent only on a change, goes in
  `TickEvents::take_from`. Otherwise it is lost once ticks can be skipped.
- The chat needs no queue: the host sends the monitor's whole list every tick. The same goes for the accepted-assignment counter of the town feed. Sounds
  have no feed of their own: the client makes them from the popups, the town feed and its own UI.

**Left for 11c** (found while reading the loop, probably not the whole list):

- Several places step at most once per frame however many ticks passed: `hud.tick`, `advance_tree_wind`, the full map's panning. `mouse_text.tick`
  has no tick check at all: it steps every frame.
- The light list (`lights.rs`) of a skipped tick is not added; only the newest tick's is.
- The effects already step by the tick difference, at most 8.
- The changed parts are copied into the newest frame, so a frame without a new tick would apply them again; and `events()` keeps the last batch until the
  next request, so 11c must clear it on such a frame.
- The effect rows are queued, but nothing in the client reads them yet, as before.

**Checks.** 5,903 Rust tests, among them 50,000 publishes between two threads, skipped ticks that keep their events, and a dead sim thread that gives an
error instead of a hang. Scenes town, clothes, chests, items, tileuse, effects and death with the new client (native sim) against the saved 11-0 native runs:
same `[CAP]` lines, tick counts, dust, gore and combat text counts, and tiles applied. The pictures differ by up to 6% in chests and effects and by
0.14% in death; in the two worst pairs looked at (chests `c_end`, effects `n59_a`) only the clouds differ, which drift between runs of one build.
`NATIVE_SIM=0` was not run again: no host or sim code changed except the triple buffer's exchange. Not played by hand.
