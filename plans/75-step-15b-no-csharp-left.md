# Plan 75: step 15b, no C# left

**Order (discussed with the user, 2026-12-24):** 15b (this plan), 13 (netcode), 12 (threads), 14 (mod loader). It replaces the order of 2026-12-23 (13 before 15b). Reason: a multiplayer host made first would be written in C# and then again in
Rust (3,000-5,000 lines). Vanilla's network code is not ported at all.

**Goal:** the game, the dedicated server and the native tests build and run without `server/`, `host/`, `csharp/` and Mono. The original game stays outside the project as the reference (`pristine/`, probes, dumps).

## What is there (measured 2026-12-24, `tools/server-graph/run.sh`, 30 s)

- Reachable from the linked host's tick, files, startup and bridges, without what has a Rust version: **108,700 C# lines in 3,955 methods**. An upper bound: virtual calls count every override, and client branches and old formats are in it.
- Another 24,800 lines have a function of the same name in `trs_worldgen` (tile frames, `Check*`, tree growth). They have to be used from there, not ported again.
- The bridges, thrown away at the end: 53,700 lines counted by the graph, 68,500 in all.
- **What Rust still asks C#:** about 530 numbered calls and services in `terraria_rs` (`CALL_`, `SVC_`, `SERVICE_`, `S_`, `NET_`) and 29 host traits (`*Env`, `*Host`). C# owns the players, NPCs, projectiles, items, chests and world values; Rust owns the tiles while
  the native sim is on. The 19 phases of `sim/tick.rs` are still started by C#, in Rust's order.
- Not in the number: network (step 13), UI, drawing, sound (the client has them), world generation (done), Steam and social (not ported).

## Rules, so that no code is written twice

1. **No new C# bridges.** 10b needed one for each piece; all of them are thrown away. A piece of 15b is written against the Rust state of 15b-0 and tested beside the game. The game changes over once, in 15b-10. Until then it runs as today.
2. **One copy of everything.** Before a method is ported, look for it in `terraria_rs`, `trs_worldgen` and `trs_world`. If a second copy exists (tile frames, `Collision`, `Liquid`, item defaults), one of them stays and the other goes.
3. **Any number of players.** State and code never assume one local player; "the local player" is an argument. Step 13 must not have to open the gameplay again.
4. **Where vanilla sends, record.** `SendData` in a `netMode == 2` branch becomes one entry in a list of sync events (what, who, not how). Single player ignores the list; step 13 delivers it. `netMode == 1` branches are not ported.
5. **Vanilla's order of random draws** stays, in every piece.
6. **State that step 12 can split:** plain arrays of records per kind (players, NPCs, projectiles, items), as the native modules use now. Translated code that needs `Rc` stays inside one phase and on one thread.
7. The snapshot, the input and the link stay as they are. A bump or a new kind needs the user's OK.

## How it is checked

- **Piece by piece (15b-1 to 15b-9):** the C# host writes its state before and after a method or a phase; the Rust piece starts from "before" and must end in "after", random stream included. The way of the step 15 passes and of the 21 `tools/*-diff.sh`.
- **Twin run (from 15b-9):** the C# host and the Rust host play the same world with the same input script; the state is compared after every tick, and the first tick and field that differ are named. `SIM_EFFECTS=0` on the C# side, because deferred effects draw from their own stream.
- **Smoke tests in parts (15b-11):** one or two minutes each, two or three side by side with their own `SLOT` and `PORT`: (a) save, quit, reopen (`saveworld`); (b) digging, building, trees and grass (`tileuse`, `tileuse2`, `surface`, `particles`); (c) wiring and
  traps (new scene); (d) fighting, drops, death (`arena` in slices, `death`, `effects`); (e) chests, crafting, shops (`chests`, `items`); (f) town and events (`town`, `npctalk`, `clothes`, one event).
- The game is never rebuilt while a smoke test runs (agents build in their own copy). Speed is measured alone.

## Sub-steps

"Lines" are C# lines covered. Times are Claude's work with builds and checks; the basis is step 15 (78,000 lines planned, about 10 hours, most of it translated). "Wave" says what can run side by side.

| Step | What | C# lines | By hand | Time | Wave |
|---|---|---:|---:|---|---|
| **15b-0** | **The state and the empty host.** Who owns what: players, NPCs, projectiles, items, chests, signs, tile entities, world values, sets, the sync event list. New crate for it; decide the one tile store and the one copy of frames, collision and liquid; the state writer in the C# host and the compare tool; list of the 530 calls with the owner of each answer | | 2,000-3,000 | 1.5-2 h | alone |
| **15b-1** | **The translator for gameplay,** proven on wiring and logic sensors: classes with Rust records behind them, `Main.*` values, events, sync entries | 3,500 | 1,000-1,500 | 1.5-2.5 h | alone |
| **15b-2** | **Data tables:** NPC defaults and scaling, tile and NPC sets, `TileObjectData`, mounts, minecart, bestiary, banners, drop database, dyes, achievements, shop preferences, `ContentSamples` | 27,000 | 500-1,000 | 1.5-2.5 h | A |
| **15b-3** | **Files:** world load and save, character load and save, favourites, settings and server config. Creating a character writes its file (gap since 10a) | 5,500 | 500-800 | 1-1.5 h | A |
| **15b-4** | **The living world:** grass, trees, herbs, corruption, hard mode, falling blocks, pots, orbs, tile item drops, tile framing in play, weather growth. Reuses `trs_worldgen` | 18,000 (+24,800 there) | 500-1,000 | 1.5-2.5 h | A |
| **15b-5** | **Players and items, the rest:** spawn, sitting, sleeping, smart cursor, quick stack, crafting leftovers, world items, mounts, portals | 16,000 | 500-1,000 | 1.5-2.5 h | B |
| **15b-6** | **NPCs and projectiles, the rest:** chat texts, housing leftovers, hit tests, kill services, kites, damage records | 14,000 | 500-1,000 | 1-2 h | B |
| **15b-7** | **Events and small systems:** Old One's Army, invasions, parties, lantern night, sandstorm, tile entities, pylons, happiness, bestiary progress, Journey powers, achievements, help texts | 16,000 | 500-1,000 | 1.5-2 h | B |
| **15b-8** | **The answers.** The 530 calls and 29 traits answered from the Rust state, module by module: tiles and items, players, NPCs, projectiles. Leftover calls of 10b (`UpdateBuffs`, `UpdateEquips`, the 6 small ones) go native | | 5,000-8,000 | 2-3.5 h | alone |
| **15b-9** | **Main loop and server:** the 19 phases in Rust, start, pause, autosave, sleep, day rate, the console commands, chat commands; twin run | 9,000 | 1,000-1,500 | 1-1.5 h | beside 15b-8 |
| **15b-10** | **The switch:** a Rust host program with today's link and snapshot; the client starts it instead of Mono (`NATIVE_HOST=0` for the old one). Same feeds, same saves | | 1,500-2,500 | 1.5-2.5 h | alone |
| **15b-11** | **Smoke tests in parts** and repairs; a long session; tick time alone | | 200-500 | 0.5-1.5 h | tests side by side |
| **15b-12** | **Remove the C#:** tests moved to the native build, `server/`, `host/`, `csharp/`, their build scripts and the rewriter out; docs | | 200-500 | 0.5-1 h | alone |
| **Total** | | **109,000** | **14,000-23,000** | **17-28 h** | |

Waves A and B with three agents each: **about 12-19 h**. (First estimate given to the user: 15-25 h, 11-17 h with agents; the split adds the switch and the repairs.)

```
15b-0 -> 15b-1 -> A: 15b-2 | 15b-3 | 15b-4 -> B: 15b-5 | 15b-6 | 15b-7 -> 15b-8 | 15b-9 -> 15b-10 -> 15b-11 -> 15b-12
```

## Parallel work

- One agent, one copy of the project (git worktree with its own build folder), only the files of its sub-step. The main session merges one at a time, builds and runs the tests after each.
- The translator has one owner at a time: the main session. An agent that needs a change in it asks.
- At most three (12 cores, 15 GB): each `cargo build` with fewer jobs.
- Model: Sonnet is enough for 15b-2 and 15b-3 (easy to compare with vanilla's own data and files). 15b-0, 15b-1, 15b-8 and 15b-10 stay in the main session. **No agent starts without the user's go.**
- Step 13's test setup and protocol (13-0, 13-1) do not touch the game and could run beside wave A or B.

## Stops and risks

- Stop and report after each sub-step (after each wave when agents run).
- **Stop rule for 15b-1:** if wiring does not equal vanilla within about 3 hours, stop and ask. The other way is hand porting piece by piece, which is much longer.
- The largest risk is 15b-8 to 15b-10: many small answers that are each easy and together decide whether tick 1 equals tick 1. Hence the twin run before the switch.
- **The 10b gate** compares with the C# host. It has to run before 15b-12. The user starts it, when they have a quiet machine.
- After 15b-12 there is no multiplayer server until step 13 (today vanilla clients can still join the C# server).

## Needs the user's OK

1. This order in place of the one of 2026-12-23.
2. Before 15b-12: the removal of `server/`, `host/` and `csharp/` (they stay in the git history).
3. Agents, and which model, before wave A.
4. Any snapshot, input or link change that turns out to be needed.
