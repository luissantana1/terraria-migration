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
