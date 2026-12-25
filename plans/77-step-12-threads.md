# Step 12: threads (started 2026-12-25, "start the multi thread")

The clean-up of old Rust code was to come first; the user started this step instead. Plan 73 (step 11) already put the link to the host on its own thread, and the game runs in its own program: **ticks and frames run side by side today.**
What `PLATFORM_ARCHITECTURE.md` §4 planned for this step was written before the C# was gone; the numbers below replace its guesses. Its decision stands: 1.0 keeps vanilla's order of AI, one entity after the other.

## 12-0: what takes the time (2026-12-25, i7-1255U, 1920x1018)

**A frame, client's main thread** (`TRS_STAGES=1`, `trs_client/src/stages.rs`; the frame limit is 16.7 ms at 60 a second):

| Part | Forest, walking: mean / p99 | Big fight: mean / p99 | |
|---|---|---|---|
| Player's head on the map | **3.32 / 9.28 ms** | **1.57 / 6.46 ms** | waste: the head is drawn anew on the processor every frame, and only then compared with the last one (`map_heads.rs`, `prepare_player`) |
| Tiles, walls, liquids | **1.90 / 7.49** | 1.08 / 2.13 | can be split |
| Render call (graphics driver) | 0.90 / 1.53 | 0.60 / 1.44 | stays on the main thread |
| Lighting | 0.33 / 1.02 | 0.32 / 1.05 | the rest is on the graphics card |
| Dust, sparks | 0.29 / 0.67 | 0.31 / 0.82 | too small to split |
| Interface | 0.15 / 0.19 | 0.30 / 0.76 | |
| Everything else together | about 0.6 | about 0.7 | |

**A tick, the game's program** (`trs_host ... --ticks 900 --character FILE --crowd NPCS,SHOTS`):

| | Tick: mean / p99 | Packing for the client: mean / p99 |
|---|---|---|
| Quiet | 0.19 / 0.27 ms | 0.63 / 0.84 ms |
| Two bosses, about 70 NPCs (`loaded.script`) | 0.55 / 1.10 | 1.08 / 1.81 |
| 200 NPCs | 0.69 / 1.48 | 0.84 / 1.75 |
| 1,000 arrows | 1.49 / 1.83 | 1.27 / 1.60 |
| 200 NPCs and 400 arrows | 5.69 / 8.98 | 2.55 / 3.62 |
| **200 NPCs and 1,000 arrows** (every slot; the arrows never stop) | **11.82 / 16.00** | **5.05 / 7.00** |

The last row does not hold 60 ticks a second: tick and packing come one after the other, 16.9 ms on average. That is the load of a heavy mod. The time grows with NPCs times shots, so it is the search for hits and the hits themselves, not the AI.
How the 11.8 ms split between looking and hitting is not measured yet; the same goes for why packing grows with the hits.

**What follows**

1. The largest costs are not a matter of threads: the head on the map, the search for hits, the packing. They come first; a thread would only hide them.
2. AI on several threads is not worth it: 200 NPCs cost 0.7 ms, and the translated state belongs to one thread (`Rc`, `game.rs`). It would also change the order of random numbers, so the game.
3. Tiles are the one part of the frame worth splitting. It only reads the world and makes a list, so the picture stays the same.

## Sub-steps

One at a time, each on the user's go; stop and report after each. Lines are estimates.

| # | What | Lines | Check |
|---|---|---|---|
| 12-0 | Measure, plan | done | |
| 12a | The head on the map only when it changed; the waste in the packing ("12a status") | done | |
| 12b | The search for hits: shots pass over NPCs out of reach ("12b to 12d status") | done | |
| 12c | Tiles, walls, trees and liquids on several threads | done | |
| 12d | Gate | done; the user still plays | |

**Goals:** 200 NPCs and 1,000 arrows under 10 ms, packing included; the main thread under 4 ms a frame at p99 in the forest. They are goals, not promises: 12b depends on how much of the time is real hits.

**Not in this step, with the number that says so:** NPC and projectile AI on threads (above); dust (0.3 ms); packing messages for each player on threads (64 players: 2.3 ms a tick, plan 76 "13-8 status").

## 12a status (2026-12-25, done)

| | Before | After |
|---|---|---|
| 200 NPCs and 1,000 arrows: tick / packing, mean | 11.31 / 4.94 ms | **6.97 / 1.16 ms** |
| Quiet: tick / packing, mean | 0.21 / 0.65 | 0.20 / 0.37 |
| Forest: head on the map, mean / p99 | 3.32 / 9.28 | **0.03 / 0.07** |
| Forest: client's main thread without waiting, mean | about 7.4 | about 4.6 |

- **Notes nobody read.** Vanilla's display for its own programmers (`CollisionVisualizer`) is called at every pair of a shot and an NPC, and each call was noted as an event of the tick (`given::note`). They are dropped there. This was the "hits" cost of 12-0, in the tick and in the packing; the packing of the entities themselves is 0.7 ms with 1,200 of them.
- **Research:** the list of 6,000 items was made on every tick; now only when the number given of some item changed.
- **Head on the map:** compared before it is drawn. What a dye reads now counts, so a dye that moves with the time is drawn again as in vanilla (before, it stood still); not looked at on screen.
- **LTO** (thin): 6 min to build, nothing gained with the crowd (7.24 without, 7.46 with). Not kept.
- **Checks:** the bytes sent over 900 ticks are the same before and after, quiet and with the crowd (`trs_host --ticks` prints them as one number, `[PRINT]`, and the parts of the packing as `[PART]`; the clock is fixed there); the map in the forest capture is the same pixel for pixel; unit tests pass (trs_client 635, trs_present 334, trs_render_vk 6).
- **Graphics card** (`TRS_STAGES=1`, last line; Iris Xe, 1920x1018): 4-5.5 ms a frame in the world. The mean includes the frames before the world is there.

**For 12b:** the tick with the crowd is 7 ms, so the goal of 10 with packing is met; what is left in it is not measured. **For 12c:** tiles are now the largest part of a frame (2.0 ms mean, 4.0 p99, 7.5 longest). Left over: the first tick's packing takes 7-27 ms once, while the world opens.

## 12b to 12d status (2026-12-25, done; step 12 is built and checked)

| | 12-0 | Now |
|---|---|---|
| 200 NPCs and 1,000 arrows: tick and packing, mean | 16.3 ms | **5.1 ms** (3.84 + 1.26) |
| the same, tick p99 | 13.7 to 16 | 5.0 |
| Forest, tiles: mean / p99 | 1.90 / 7.49 (4.0 in 12a's run) | **1.39 / 2.10** |
| Forest, main thread without the waiting: mean / p99 | about 7.4 / 11 | **4.0 / 5.2** |
| Big fight, the same | about 5 | 3.6 / 4.6 |

- **12b:** `Projectile.Damage_PVE` asks `crate::tell::in_reach` before anything else about a pair (one rule in `NetSource.cs`, one line of `projectile.rs`). It only refuses what surely ends at `Projectile.Colliding` with nothing changed: the rectangles are apart (8 to spare), the NPC is not drawn beside itself (`netOffset`), and the shot is none that `Colliding` treats in a way of its own (every `type ==` and `aiStyle ==` in it, and whips). **A mod's shot with a hit test of its own must go into that list** (step 14).
- **12c:** `WorldView::lists` cuts the rows into strips and joins them in the old order, on 4 threads (`rayon`; half the processor's threads if fewer; `TRS_DRAW_THREADS=N`). One thread takes 1.5 ms for the lists, four 1.0, six no less: preparing the liquids (0.47) stays in one piece, and making the sprites from the lists (0.4) stays on the main thread. `TRS_DRAW_CHECK=1` makes every list a second time in one piece and counts the frames that differ.
- **Goals:** the crowd under 10 ms: met. The main thread under 4 ms at p99 in the forest: **not met, 5.2**. What is left is many small parts; chunk caching (O1) is the next large one.
- **Not split:** AI, packing, dust, network messages (numbers above). A mod may work on other threads only with copies of what it reads: the state belongs to one thread.

**Checks:**
- The bytes sent over 900 ticks, quiet and with the crowd, are those from before step 12.
- New recordings of the original program (shots on two worlds, fights, server, client): 352,892 ticks, no difference.
- 0 frames of the forest and the fight with a list unlike a single thread's; a unit test with a made-up world, 1 to 8 threads and up to 300 strips.
- `pair-check`, `server-check`, `join-check`, `game-calls` pass; 1,242 unit tests pass.
- **The recordings in `~/.cache/trs-state/play` (18 GB with the rest) are out of date** and differ: they come from the rebuilt program with the wrong sign of zero, or from before the network's fields. Record anew.

## Later: optimizations to try (list asked for by the user, 2026-12-25)

Ideas only: none is planned, sized or measured, and the sub-steps above do not change. Try one at a time, measure before and after, keep it only if the gain shows and the game and picture stay the same.
`FUTURE_CHUNK_OPTIMIZATION_GUIDE.md` has more on the chunk ideas and on how to measure.

| # | Idea | What it could help | How to test |
|---|---|---|---|
| **Drawing** | | | |
| O1 | Chunk caching: keep the draw list of a block of tiles until a tile in it changes; light applied apart, animated tiles left out | tiles, 1.9 ms a frame, peaks 7.5 | same draw list with and without; `TRS_STAGES` while walking, digging, standing |
| O2 | Smaller sprite records for the graphics card (plain tiles need no turn, dye or shader values) | copying, memory traffic | same pictures; `render` in `TRS_STAGES` |
| O3 | Tiles built on the graphics card from a small table of tiles | tiles, almost all of it | same pictures; needs graphics card timing first |
| O4 | Backgrounds and interface kept as a picture until they change | graphics card, interface 0.15-0.3 ms | same pictures; graphics card timing |
| O5 | Lower inner resolution or fewer effects as an option for weak graphics cards | graphics card | changes the look: off by default, the user decides |
| **Game** | | | |
| O6 | (12b did most of this without a grid) A grid of who is where, for hits, targets and homing shots | NPCs times shots, 11.8 ms at the worst | `tools/play-ticks.sh` equal in the three modes; `--crowd` |
| O7 | Lists of the used slots, in slot order, instead of passing over all 200 and 1,000 | quiet ticks, small | as O6; slots used or freed during the pass must count as in vanilla |
| O8 | Often read values of an entity side by side in memory | passes over many entities | as O6; large change to generated code, so last |
| O9 | Off-screen dust and gore not stepped | dust, 0.3 ms | only where it cannot come back into view or use the shared random numbers |
| **Between the programs, network** | | | |
| O10 | Send the client only what changed | packing, 0.6-5 ms a tick | rebuilt state equal to the full one on every tick |
| O11 | Shared memory in place of the local connection | copying, waiting | same frames; `wait for the tick` in `TRS_STAGES` |
| O12 | Far players and NPCs sent less often | server traffic | changes what others see: the user decides; `tools/pair-check.sh`, `traffic` |
| **Loading, memory, build** | | | |
| O13 | World sections and textures prepared ahead of the player on another thread | peaks while walking or teleporting | `TRS_FRAME_CSV`, p99 and longest frame |
| O14 | Reused memory in place of new lists on every tick and frame | peaks (packing up to 30 ms once) | count of allocations; p99 and longest |
| O15 | One copy of the world shared by game and client | about 280 MB in a large world | memory in use; needs O11 |
| O16 | Unused chunks compressed in memory | memory only, costs time | memory in use and tick time; only if memory is short |
| O17 | Build tuned by a recorded play session (PGO), SIMD for hot loops (whole-program linking, LTO: tried in 12a, no gain) | everything a little | same checks as a release build; rounding must stay equal |

**Missing for the tests:** timing on the graphics card (O2-O5), a count of allocations (O14), a crowd scene in the client (`--crowd` only runs the game).
**First to try:** O6 if 12b is not enough, then O1, then O10.
