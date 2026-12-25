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
| 12a | **The head on the map** is drawn only when something about it changed. **Packing:** find what grows, take the waste out | 150-300 | same frames of bytes before and after for the same ticks; same pictures; `TRS_STAGES`, `--crowd` |
| 12b | **The search for hits:** a shot passes over NPCs it cannot touch before the long questions; same order, same random numbers. A source rule for the translator, not a hand edit | 50-150 | `tools/play-ticks.sh` equal to the original in the three modes; `--crowd` |
| 12c | **Tiles on several threads:** strips of the screen, joined in the old order; a small pool (`rayon`, decided 2026-11-18) | 300-600 | same list of draws with 1, 2 and 8 threads |
| 12d | **Gate:** the tables above again; slow frames and slow ticks as in 11d; notes for step 14 on what a mod may do on other threads | - | full checks; the user plays |

**Goals:** 200 NPCs and 1,000 arrows under 10 ms, packing included; the main thread under 4 ms a frame at p99 in the forest. They are goals, not promises: 12b depends on how much of the time is real hits.

**Not in this step, with the number that says so:** NPC and projectile AI on threads (above); dust (0.3 ms); packing messages for each player on threads (64 players: 2.3 ms a tick, plan 76 "13-8 status").
