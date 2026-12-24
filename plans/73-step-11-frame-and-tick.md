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

## 11b status: the 60 Hz tick clock (2026-12-23)

**What changed.** The sim thread has two modes (`SimLink::start_clock`, `stop_clock` in `frame.rs`; the clock and the input latch are `sim_clock.rs`).

| Mode | When | How |
|---|---|---|
| Clock | Play (the default) | 60 ticks a second whatever the frame rate; a frame gets every tick since the last one, with all their events |
| Lock-step | Captures and scripts, `TRS_LINK_FPS` set, the start, the save at exit | One tick per request, as in 11a: a script gives the same run every time |

`TRS_TICK_CLOCK=1` or `0` forces a mode.

- **Catch-up:** at most 8 ticks back to back when the sim is behind; the rest are dropped and counted (the exit line `host link: ... ticks run, N dropped`). A
  slow frame does not make the sim fall behind: its ticks run during the frame.
- **Following the display:** a free clock beats against a 59.94 Hz display (a frame with no tick or two now and then: the choppiness of round 9). So a waiting
  frame can pull its tick forward by at most 8 ms, with the average rate unchanged, and after 60 one-to-one frames the clock moves by at most 0.1 ms a frame to
  stay with the display (about 59.7 to 60.3 Hz, at most 0.6% off 60). The pace probe (`pace.rs`) serves only a lock-step run with vsync now.
- **Input:** `InputLatch`. A press between two ticks stays until a tick has it, with the pointer and the window flags of its own frame (or a click on a window could
  count as one in the world). Held keys repeat on catch-up ticks; commands and one-time requests go out once, in order, four commands a tick.

**Known limits, for 11c.** The draw loop still waits when no new tick is there, so a slow tick still lowers the frame rate. The per-frame steps listed under 11a
now run once per frame that can hold several ticks, so below 60 FPS they are slow against the game. A click that starts and ends inside one drawn frame is lost,
because the input is read once per frame. A wheel step is counted from the slot of the newest snapshot, so two frames before one tick can lose a step.

**Checks.** 5,914 Rust tests (display rates from 24 to 240 Hz, jitter, a 20-tick stall, 100 ms frames, a failing host). Lock-step scenes town,
effects, clothes, tileuse and chests: the same `[CAP]` lines and counters as 11a, pictures equal but for the drifting clouds (three of the differing pairs
looked at). On the clock, offscreen: town alone 59.95 ticks a second, 0 dropped, with 47 ticks run during one 807 ms loading frame; tileuse and clothes
(two captures at once) end in the same state as in lock-step, with 38 and 101 ticks dropped (where in the run was not looked at). Probe lines differ there: the script
counts frames, the host's events count ticks. Not tried on a real display with vsync, nor by hand.

## 11c status: drawing without waiting for late ticks (2026-12-23)

**What changed.** On the clock, a frame waits for a new tick only while that tick can still be in time (`SimLink::tick_with`, `LATE` = 6 ms after the tick was
due); then it draws the newest state again. Once ticks are known to be late, it waits at most 6 ms from its own start. Lock-step mode waits as before.

- **A frame without a new tick** has no events and no changed parts (`repeat_frame`), so nothing is applied twice.
- **A frame with several ticks** runs vanilla's `DoUpdate` steps once per tick (`frame_ticks` in `main.rs`): tree wind, graveyard fog, lightning, background, effects,
  projectile, NPC and filter animations, cursor colours, mouse text, map panning. The effects and layers take at most 8 ticks a frame (filters 5): a long stall is
  not replayed. What vanilla steps in `DoDraw` still steps once per frame (black fade, inventory fade, mushroom light).
- **Lights:** each tick's `AddLight` list goes through the event queue, so the lights of skipped ticks reach the engine.
- **Wheel:** a step counts from the slot sent last until two ticks have passed, so two frames before one tick no longer lose one.
- **Autosave** goes by the wall clock (10 minutes), not by frames.
- `TRS_SLOW_TICK_MS=N` (test switch) makes every tick N ms longer; the exit line also counts `frames without a new tick`.

**Dialog bug fixed on the way** (old, since 10a.7): the NPC and sign dialog drew with no batch open, so it never showed; its panel also left out the button
lines (`button_count` 0). `tools/capture/npctalk.script` opens it.

**Checks.** 5,915 Rust tests. Lock-step scenes town, effects, clothes and tileuse: the same `[CAP]` lines and counters as 11b; death the same lines as 11a (run before
the last change to the wait, which lock-step does not use). Pictures: three of the differing pairs looked at, only clouds. On the clock, offscreen, town alone:

| Ticks | Frames a second | Ticks a second | Dropped |
|---|---|---|---|
| Normal | 60.7 | 59.5 | 0 |
| 41 ms longer each | 75.9 (no display to hold it at 60) | 22.2 | 544 |

In the normal run 26 of 407 frames had no new tick, next to single ticks that ran over 20 ms. With two captures at once, clothes dropped 183 ticks.

**Known limits.** When ticks are slow the game runs slow, as vanilla without frame skip; making it less slow is 11d. Motion is not smoothed between ticks. A click that starts and
ends inside one drawn frame is still lost, as in vanilla. Not tried on a real display with vsync, nor by hand; the wheel change has no test of its own.

## 11d status: stall tests, a loaded world, close-out (2026-12-23)

**Stall runs with the real client**, offscreen, on the clock:

| Run | Frames a second | Ticks a second | |
|---|---|---|---|
| `npctalk`, every frame 95 ms longer (`TRS_SLOW_FRAME_MS=95`) | 9.5 | 59.8 | the game keeps its speed |
| `town`, every tick 41 ms longer, capped at 60 | 60.1 (56.2 with the frames that save the script's pictures) | 23.7 | drawing keeps its speed |
| `loaded`, before the bridge fixes | not capped | 26.3 | ticks of about 50 ms |
| `loaded`, now, capped at 60 | 59.4 | 41.5 | ticks of 19-28 ms |

**Wait for a late tick.** While ticks are known to be slow a frame no longer waits at all (11c: 6 ms). With 13 ms of drawing on a busy machine the wait cost the 60 FPS (50.7).

**The loaded world** (`tools/capture/loaded.script`: Skeletron, King Slime, 40 goblins, 20 slimes, 10 town NPCs, the player shooting until killed). The native sim
needed about 50 ms a tick there, `NATIVE_SIM=0` 2-3 ms. As in 11-0 it was record copying in the C# bridges, not the ported rules. Fixed:

| Found | Now |
|---|---|
| Every NPC call wrote the whole record back and copied the immunity table and the flag lists entry by entry | `ApplyChanged` writes only what differs from what Rust got; block copies; flags eight at a time; the record is packed once, not twice, at the start of a call |
| After each NPC's AI all 255 player rows were packed again; the projectile AI made them for every projectile, with a native player call per empty slot | An empty player slot is packed once a tick |
| `CanHit` checks built the text of a mismatch report on every call | Only on a mismatch |
| `gravity`, `activeRange` and `activeTime` read by reflection | Compiled reads (`StaticReader`) |
| Mono cleared about 11 KB of locals per NPC call | `SkipLocalsInit` on the pumps |

Side by side the heavy part takes 24-35 ms against 54-67 ms; alone 19-21 ms. **It still misses the 16.7 ms of a tick**, so a fight of this size runs at about 70% speed. No
large single cost is left in the samples: the NPC records, the peer rows after each AI, player and item rows. It goes away as managed code around the pumps
becomes native. The user first left it for step 15b, then asked for it the same day: done as 11f, below.

**Rule that follows.** Nothing may change an inactive player's fields within a tick after the first pack (single player: nothing does). Multiplayer (its own
protocol) must check this again.

**Measuring.** `kill -QUIT` on the host process prints the managed stacks into `client.log`; 40 of them during the scene make a usable profile.

**Checks.** 5,915 Rust tests. The loaded scene in lock-step, old and new bridge: the same random numbers at five points and the same tick log, the last picture equal but
for two specks. Lock-step scenes town, effects, chests, clothes, tileuse, death and items: the same `[CAP]` lines and counters as before; two differing pairs looked at (chests,
loaded): clouds and the specks. No native call fell back to managed code.

**Not checked in step 11:** a real display with vsync, play by hand, and the full 10b gate (pending). 11e (smooth drawing between ticks above 60 Hz) is below.

## 11f status: the big fight at full speed (user: "do the speed up now", 2026-12-23)

`loaded.script` (two bosses, 70 NPCs), native sim, the heavy part:

| | 11d | 11f |
|---|---|---|
| alone, lock-step | 19-28 ms a tick | **11-12.5 ms**; 16.4 ms mean over the 100 ticks in which the crowd spawns |
| old and new side by side | 19-35 ms | 14-17 ms, 21 ms while the crowd spawns |
| on the 60 Hz clock, capped at 60 | 41.5 ticks/s | **58 ticks/s**, 59.1 fps |

A quiet arena went from about 8 to 7.3 ms. The limit is 16.7 ms.

**What changed** (no rule, no snapshot value, no layout size):
- **The walk answers its own CALLs** (`npc/update/nested.rs`). The `UpdateNPC` body asked the host for about 25 CALLs per NPC, and the host
  packed the record and `Main.rand` both ways for each, though most came straight back to Rust. An entry (buffs, collision, water, lava,
  drowning, regeneration, trails) now runs on a copy of the record and stream. If it finishes without asking for anything, the copy is the
  result. If it asks for something only the host has (a sound, dust, a strike, a service), the copy is thrown away and the CALL goes to the host as before.
  So an entry may be tried there only if it touches nothing but its record and stream. The effect methods (lights, sounds, buff effects) and `SwitchTiles`
  are skipped when their first tests would return. AI, FindFrame and CheckActive always go to the host.
- **Host side** (`NpcUpdateAll.cs` `WalkQuick`): the few commands that do not touch the NPC (gravity, tile loaded, wet) are answered without copying it.
  After the AI only the players are repacked; the NPC table is repacked when something reads it. `NpcHostResult.reserved` says that it is old, and
  an entry that would look up another NPC then goes to the host. Rows of slots that stay empty are kept within a tick.
- **Plain waste**: a debug text built for every command; the owner's Dryad buff read through a 10 KB player record for every projectile;
  three text lookups for each of 700 bestiary types every tick (now only when the tracker changed); byte-by-byte record compares.

`TRS_NPC_NESTED=0` sends every CALL to the host again. **Use it when an older `TerrariaServer.exe` runs with this library** (`TRS_SERVER_EXE`): an older host does not
say that its table is old.

**Checks.** 5,918 Rust tests. `loaded`, old and new: the same random numbers at five points, the same tick log. Eight scenes (town, effects, chests, items, clothes,
tileuse, death, npctalk): the same tick log, lines and counters; the pictures differ only in the clouds. The clouds are the client's own and differ between runs of the
same build too when the host's speed differs (the old build against itself does it); the cause was not looked for. No native call fell back to managed code.

**Left.** The single tick that spawns the whole crowd still takes 0.5-1 s, as before. What costs now: NPC AI commands, tile hashing for the link, the item and player pumps. All of it goes with 15b.

## 11e status: smooth motion above 60 Hz, off by default (user: "Do it", 2026-12-23)

`TRS_SMOOTH=1`, or `"SmoothMotion": true` in `config.json` (the environment wins; a save keeps the key). **Off, the client draws as before.** There is no row for it in the
options menu: vanilla's pages have none.

**How** (`smooth.rs`, client only; the sim, the link and the snapshot layout do not know of it). The picture runs one tick (16.7 ms) behind. A frame between two ticks gets a copy of
the snapshot with each entity between its places in those ticks; the camera, the layers and the mouse targets all read that copy (`SimLink::shown`). What belongs to an entity
(a player's hand, item and shadows, trail points) moves along with it; a position of zero means "not set" and stays zero. A jump of more than 200 px a tick (1000 for a
projectile), or a slot taken over by another entity, is shown at once. Ticks that come up to 8 ms unevenly are shown evenly. Frames do not wait for ticks in this mode and do not pull them
forward; without vsync and without `TRS_FPS_CAP` they are held at 240 a second. It works on the tick clock only, so captures never use it.

**Measured** (the player walking at 3 px a tick, 144 fps cap):

| | off | on |
|---|---|---|
| frames a second | 62.8 | 136.7 |
| ticks a second | 59.9 | 60.1 |
| the camera's move per frame | 3 px | 1 or 2 px |
| frames in which it stood still | 5% | 0 |

**Checks.** 5,926 Rust tests (8 new). Off: eight scenes with the same tick logs and lines as 11f, the pictures equal but for the clouds.

**Known limits.** Still 60 steps a second: animation frames, the swing of a held item, dust, gore, texts, and the background's scroll. Beams that keep their end point in `ai` are not blended.
Not looked at on a real display above 60 Hz.
