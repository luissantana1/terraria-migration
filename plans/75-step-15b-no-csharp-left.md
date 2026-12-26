# Plan 75: step 15b, no C# left

**Order (discussed with the user, 2026-12-24):** 15b (this plan), 13 (netcode), 12 (threads), 14 (mod loader). It replaces the order of 2026-12-23 (13 before 15b). Reason: a multiplayer host made first would be written in C# and then again in
Rust (3,000-5,000 lines). Vanilla's network code is not ported at all.

**Goal:** the game, the dedicated server and the native tests build and run without `server/`, `host/`, `csharp/` and Mono. The original game stays outside the project as the reference (`pristine/`, probes, dumps).

## What is there (measured 2026-12-24, `tools/server-graph/run.sh`, 30 s)

- Reachable from the linked host's tick, files, startup and bridges, without what has a Rust version: **108,700 C# lines in 3,955 methods**. An upper bound: virtual calls count every override, and client branches and old formats are in it.
- Another 24,800 lines have a function of the same name in `trs_worldgen` (tile frames, `Check*`, tree growth). They have to be used from there, not ported again.
- The bridges, thrown away at the end: 53,700 lines counted by the graph, 68,500 in all.
- **What Rust still asks C#:** about 3,350 questions, listed in `75a-questions-to-csharp.tsv` (15b-0; the first count, 530, had only the named constants): 2,520 calls and 810 operations of 29 host traits (`*Env`, `*Host`). C# owns the players, NPCs, projectiles, items, chests and world values; Rust owns the tiles while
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
| **15b-0** | **The state and the empty host.** Who owns what: players, NPCs, projectiles, items, chests, signs, tile entities, world values, sets, the sync event list. **DONE 2026-12-24, status below.** New crate for it; decide the one tile store and the one copy of frames, collision and liquid; the state writer in the C# host and the compare tool; list of the calls with the owner of each answer | | 2,000-3,000 | 1.5-2 h | alone |
| **15b-1** | **The translator for gameplay,** proven on wiring and logic sensors: classes with Rust records behind them, `Main.*` values, events, sync entries. **DONE 2026-12-24, status below** | 3,500 | 1,000-1,500 | 1.5-2.5 h | alone |
| **15b-2** | **Data tables:** NPC defaults and scaling, tile and NPC sets, `TileObjectData`, mounts, minecart, bestiary, banners, drop database, dyes, achievements, shop preferences, `ContentSamples`. **Split into 15b-2a to 2e, see "15b-2 split"** | about 74,000 (27,000 planned) | 500-1,000 | 2.3-3.8 h | A |
| **15b-3** | **Files:** world load and save, character load and save, favourites, settings and server config. Creating a character writes its file (gap since 10a) | 5,500 | 500-800 | 1-1.5 h | A |
| **15b-4** | **The living world:** grass, trees, herbs, corruption, hard mode, falling blocks, pots, orbs, tile item drops, tile framing in play, weather growth. Reuses `trs_worldgen` | 18,000 (+24,800 there) | 500-1,000 | 1.5-2.5 h | A |
| **15b-5** | DONE. **Players and items, the rest:** spawn, sitting, sleeping, smart cursor, quick stack, crafting leftovers, world items, mounts, portals | 16,000 | 500-1,000 | 1.5-2.5 h | B |
| **15b-6** | DONE. **NPCs and projectiles, the rest:** chat texts, housing leftovers, hit tests, kill services, kites, damage records | 14,000 | 500-1,000 | 1-2 h | B |
| **15b-7** | DONE. **Events and small systems:** Old One's Army, invasions, parties, lantern night, sandstorm, tile entities, pylons, happiness, bestiary progress, Journey powers, achievements, help texts | 16,000 | 500-1,000 | 1.5-2 h | B |
| **15b-8** | DONE. **The answers.** The 3,350 questions of 75a answered from the Rust state, module by module: tiles and items, players, NPCs, projectiles. Try first to translate the C# that answers them today (the cases in `csharp/common/PortDiag`), instead of writing them by hand. Leftover calls of 10b (`UpdateBuffs`, `UpdateEquips`, the 6 small ones) go native | | 5,000-8,000 | 3-6 h | alone |
| **15b-9** | DONE. **Main loop and server:** the 19 phases in Rust, start, pause, autosave, sleep, day rate, the console commands, chat commands; twin run | 9,000 | 1,000-1,500 | 1-1.5 h | beside 15b-8 |
| **15b-10** | DONE. **The switch:** a Rust host program with today's link and snapshot; the client starts it instead of Mono (`NATIVE_HOST=0` for the old one). Same feeds, same saves | | 1,500-2,500 | 1.5-2.5 h | alone |
| **15b-11** | DONE. **Smoke tests in parts** and repairs; a long session; tick time alone | | 200-500 | 0.5-1.5 h | tests side by side |
| **15b-12** | **Remove the C#:** tests moved to the native build, `server/`, `host/`, `csharp/`, their build scripts and the rewriter out; docs | | 200-500 | 0.5-1 h | alone |
| **Total** | | **109,000** | **14,000-23,000** | **18-31 h** | |

Waves A and B with three agents each: **about 13-22 h**. (First estimate given to the user: 15-25 h, 11-17 h with agents; the split adds the switch and the repairs.)

```
15b-0 -> 15b-1 -> A: 15b-2 | 15b-3 | 15b-4 -> B: 15b-5 | 15b-6 | 15b-7 -> 15b-8 | 15b-9 -> 15b-10 -> 15b-11 -> 15b-12
```

## 15b-2 split (planned 2026-12-24 after a probe with the translator)

**What it is:** a Rust host has to start with the tables vanilla fills in `Main.Initialize` (`Initialize_AlmostEverything`, Main.cs:6683) and in its static fields. Today the Rust state only gets them from a file the C# host writes.

**Way:** translate vanilla's own start-up code, not a stored copy of the finished tables: code can be compared with vanilla, and mods can add rows to it later.
**Check for all sub-steps:** the C# host writes its state right after `Initialize`; `Game::start()` must build the same one. The number of fields still different is the meter. `ContentSamples` holds one of every item, NPC and projectile, so all their defaults are
compared by themselves.

**Probe** (each group given to today's translator, output thrown away):

| Group | C# lines | Stops today |
|---|---:|---|
| NPC defaults and scaling | 10,000 | 0 |
| Projectile defaults | 10,000 | 0 |
| Tile, wall and frame tables in `Main` | 3,800 | 0 |
| Fishing rules | 500 | 0 |
| `TileObjectData` | 5,300 | 102 in 1,088 methods; few are its own: placement delegates, `Array` conversions. It pulls in the placement hooks (chests, tile entities), which 15b-4 needs anyway |
| Mounts, minecart, wings | 8,500 | 44: textures (sizes only) and delegates |
| Recipes and groups | 16,800 | 14: item names, one generic helper |
| `ContentSamples`, research counts | 1,400 | 12: sorting by name, a text file read with `Regex` |
| Drop rules | 4,500 | 555, one cause: rules and conditions behind interfaces |
| Bestiary | 5,100 | 853, one cause: entries behind interfaces |
| Happiness, dyes, achievements | 2,000 | 25, the same cause |
| Start values of static fields: about 3,000 held, 526 of them sets made by `SetFactory` | about 6,000 | not probed: the translator reads them from a state file today and has no code for them |

About 74,000 lines instead of the 27,000 estimated: recipes, item and projectile tables were not counted before. More lines do not mean more work here; the work is in the last four rows and `TileObjectData`.

| Step | What | Time | Needs |
|---|---|---|---|
| **15b-2a** | **Start values and the check.** The start state from the C# host, `Game::start()`, start values of all static fields in C#'s order (a class starts when first used), `SetFactory` and all `Sets`, the empty entities | 40-60 min | - |
| **15b-2b** | **Tiles, NPCs, projectiles.** The four groups without stops, `TileObjectData` with its delegates (the style hook of `given.rs` goes away) | 25-45 min | 2a |
| **15b-2c** | **Items and what players use.** `ContentSamples`, recipes, research counts, mounts, minecart, wings, dyes, armour sets, item animations | 25-40 min | 2a |
| **15b-2d** | **Tables behind interfaces.** Interfaces in the translator (as the class families of step 15), then happiness, fishing, achievements, drop rules, bestiary | 35-60 min | 2a |
| **15b-2e** | **Close.** Every field of the start state equal or on a list with its reason and step; one copy of each table; docs | 15-20 min | 2b-2d |

Total 2.3-3.8 h (planned: 1.5-2.5 h). Basis: 15b-1 took about 55 minutes by the commit times, planned were 1.5-2.5 h. Stop and report after each.

- **Not side by side:** 2a, 2b, 2c and 2d all change the translator, and it has one owner at a time. Agents would not save time here. 15b-3 (files) can run beside them if it leaves the translator alone.
- **One copy:** items, recipes, drops, projectile defaults and minecarts already exist as native tables in `terraria_rs`. 2b to 2d compare both; which one stays is decided per table in 2e. Until then the native modules keep theirs.
- **Outside:** names and texts (15b-7), sounds and textures (client), Journey powers (15b-7), shop contents (they depend on the running world; the native shop table stays).
- **Largest risk:** 2a, the order in which C# starts its classes. If the start state is not equal within about 1.5 hours of work, stop and ask; the way out is a stored start state for the fields that remain, as `base.bin` does for world generation.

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

## 15b-0 status (2026-12-24): done

**Result:** the whole state of the running game exists as Rust types, and the state the C# host writes loads into it and compares equal, field by field, object by object, tile by tile: in the played sandbox world (native modules on) and in a
new world (`NATIVE_SIM=0`), three ticks each. An empty Rust host runs the 28 phases of the tick in vanilla's order at 60 a second and stops cleanly.

- **The state:** crate `trs_game`. `src/state/` is written by the step 15 translator from vanilla's C# (`tools/worldgen-translate/run-state.sh`, 10 s): 3,001 static fields, 148 classes, 74 structs. `tools/worldgen-translate/state.txt` says what is outside
  (network, drawing, sound, menus, tools). `src/state/left_out.txt` names every vanilla field that is not held, with the reason. 15b-1 adds methods to the same definitions.
- **The writer:** `csharp/common/PortDiag/StateDump.cs` (`STATE_DUMP`, inert without it), the format of the step 15 dumps. It writes every field the rules do not exclude, known to Rust or not. `tools/state-dump.sh NAME [WORLD] [TICKS]` plays a world without a window (about 30 s, two side by side).
- **The check:** `game_state_check DIR`. Fails on a different value, on a field of the host that is neither held nor on the list, and if one of four values changed on purpose (time, an NPC's life, a stack in the last chest, a wall in the corner) is not found as exactly one difference.
- **The host:** `trs_host DIR [--ticks N] [--phases]`; phases in `src/tick.rs`, each with the sub-step that fills it; per-phase random streams as `SwapRandom`; `src/sync.rs` records what vanilla would send.
- **The meter:** `trs_host DIR --twin` runs one tick from the C# host's state and compares with the C# host's next one: **140 differences left** in the played world (`--twin` needs two ticks in a row, `60,61`).

**Decisions:**
- Players, NPCs, projectiles, items and dropped items are classes of their own with `Entity`'s fields, objects behind shared references as in C#. The native modules keep their plain records; the host copies in and out around them, as the C# host does. So rule 6 holds for the
  modules, not for the state: step 12 splits the work on the records.
- The tile code of `trs_worldgen` is translated for a world in the making (dead branches cut). For play it is translated again from the same C# with the other facts; nothing is written by hand twice.

**Not covered yet:** `Item.UseSound` and texts (outside; the client looks them up); tables behind interfaces (drop rules, bestiary, shop preferences, NPC profiles, Journey powers: 15b-2, 15b-7); `Projectile.customHitbox`, `Dust.customData`, `Mount._mountSpecificData` (`object`: 15b-5, 15b-6);
the static fields of generic classes (`TileEntityType<T>.EntityTypeID`); player slots nobody plays in are written closed. Writing a state takes the C# host about 8 s, too slow for a long twin run: 15b-9 needs a faster way (only what can change).

**75a is a first pass.** Its answer column was made by scripts from the called methods and only spot-checked: `native` mostly means that a Rust function of that name or a hook exists. About 190 rows count as effects but draw from `Main.rand` in C#: the draws have to stay even where the effect is only recorded.

## 15b-1 status (2026-12-24): done

**Result:** all of `Wiring` and the logic sensors run in Rust, translated from vanilla's C#, and equal vanilla: a scene of about 1,530 calls (three different random scenes) gives the same random stream and the same tiles after every call, and
the same whole state after each of five groups of calls. A wire taken out on purpose is noticed.

- **The test:** `tools/game-calls.sh [SEED]` (about 45 s). `csharp/common/PortDiag/StateScene.cs` (`STATE_SCENE=wires`, inert without it) builds the scene on the C# host with vanilla's managed code (`NATIVE_SIM=0`), plays it and writes the state in between;
  `game_calls_check` repeats the calls. In the scene: one of nearly everything that can be placed, statues, traps, doors, trapdoors, tall gates, candles, eight fields of four-colour wires with gates, faulty lamps, junction and pixel boxes and
  actuators, pumps with four liquids, teleporters, timers, levers, all seven sensors by day and night, the Grand Design, and `NPC.NewNPC` for 19 kinds.
- **The translator:** mode `play` (`tools/worldgen-translate/play.txt` lists the methods asked for; everything they call follows). It writes the methods next to the state's definitions: 885 methods, about 66,600 Rust lines. World generation is
  unchanged (same files; ten worlds equal).
- **What it cannot translate is a stop, not a guess:** `cut("not translated: ...")` ends the call with its name. `src/state/stops.txt` lists all 50. None is reached by wiring in the scene.
- **Outside the state:** `src/given.rs` (item defaults and prefixes from the native modules, town NPC data, tile styles, the clock), `src/sync.rs` (what vanilla sends, in order), `given::note` (sounds, dust, gore, the map: name and numbers, for 15b-10).

**Limits:**
- `Projectile.Kill`, `Damage`, `Player.Hurt`, `KillMe` and `NPC.StrikeNPC` are marked `later` (native modules, joined in 15b-8). Traps that shoot are compared up to the projectile's birth.
- Names of town NPCs are kept as category and number (`GuideNames:3`), and the text of sent messages is dropped, until the texts are in (15b-7). Journey powers, achievement trackers, the pylon list and the tree ground tests in tile framing are stops (15b-4, 15b-7).
- An entity source carries only its class name. Not in the scene, because the scene could not place them: trees, plants and some pieces with special needs; its log lists the tile numbers.
- The methods beyond wiring (tile framing, killing and placing tiles, item drops, NPC and projectile birth) are translated and used by the scene, but only the paths it takes are compared.
- A player slot nobody plays in is written closed; `Game::load` fills it with vanilla's own new player. The comparison skips closed slots.

**For the later steps:** wiring alone reached 885 methods with 50 stops, so much of the tile code of 15b-4 and parts of 15b-5 and 15b-6 are translated already; what is left there is mostly scenes to compare and stops to close. Where a method exists both
translated and as a native module (defaults, kills, hits), each step decides which one stays: one copy (rule 2).

## 15b-2a status (2026-12-24): done

`Game::start(save_path)` builds the state of a program that has just started, in about 4 ms, and it is vanilla's: **2,988 of 2,990 static fields are equal** once every class has started, and again with the empty entities. The two others are objects behind interfaces and belong to 15b-2d: `CreativePowerManager.Instance` and `TownNPCProfiles.Instance`.

- **The target:** `tools/start-state.sh` (about 10 s) writes `~/.cache/trs-state/start` (every class started; then `Main.Initialize_Entities`) and `~/.cache/trs-state/initialize` (after vanilla's whole `Main.Initialize`), each from its own host. The writer is `StateDump.Start` (`STATE_DUMP_TICKS=start|initialize`, inert without it), called from `SaveGuard.CheckStart`.
- **The check:** `rust/target/release/game_start_check`; exit 0 = only the fields on its list `LATER` differ. Ten patterns (`OWN`) are not compared: random streams seeded by the clock, a number drawn from one, two GUIDs. Two deliberate mistakes are found on every run. Of the players the first and the last are written whole, the others are only counted.
- **The meter for 15b-2b to 2d:** `game_start_check --initialize`: 362 fields in 49 classes differed at the end of 15b-2a (the two above among them).
- **The translator** writes `class_start(g)` for each class with static fields: their values in the order of the text, then the static constructor. The classes a value needs, through every method it calls, start right before it; a circle ends at a class under way. `state/starts.rs` starts all of them. What is not translated is in `state/unstarted.txt` (one entry, `TownNPCProfiles.Instance`); a value that reaches untranslated code stays empty and is reported by the check.
- **Found on the way:** (1) a write to a left-out field dropped the call on its left side (`Register(126, 125).Name = text`), now kept; (2) the network mode is 0 until the world opens, not "server" as the translator assumed: constructors now read it. Code that runs only in `Initialize` and asks for the mode needs the same in 2b to 2d.
- **By hand:** `SetFactory.CreateCustomSet`, colours, string sums, ranges in `given.rs` and `vals.rs`; the port is 7777 and the save folder a parameter until 15b-10.
- **Checks:** both translator outputs up to date; crate tests; ten generated worlds; `game_state_check` on two games recorded again; `tools/game-calls.sh` with seeds 12345 and 777; server, host and client build. The scene test needs the machine for itself: beside the world checks its client gave up waiting twice (1-2 minutes alone on the power-saving clock).

## 15b-2b status (2026-12-24): done

`Game::initialize(rand)` runs vanilla's whole `Main.Initialize`, translated. Tiles, walls, NPCs, projectiles, backgrounds, cage frames, tile entities, leashed entities and `TileObjectData` with its hooks are vanilla's. **89 of 2,991 static fields still differ, from 362, and each belongs to a later step:**

| Step | Fields | What |
|---|---:|---|
| 15b-2c | 75 | recipes and recipe groups (39 with `RecipeGroups`), minecart and mounts (15), `ItemID.Sets` (6), item animations, armour sets, dyes, wings, research counts, currency, `ItemsByType` (materials, hooks' use times and hair dyes, set by the second pass after the recipes), creative sorting |
| 15b-2d | 12 | bestiary, fishing and drop tables, `ShopHelper`, conditional dialogue, Journey powers, `NPCInteractions`, `TownNPCProfiles` |
| 15b-7 | 2 | `travelShop` and `Main.rand` (the same stream, 2,749 draws behind; the travelling merchant's shop draws from it) |

- **Stages:** each top statement of `Initialize` and `Initialize_AlmostEverything` is a stage of its own (`g.starting("Terraria.Main.X LINE", ..)`), so one that needs a later step is listed and the next ones still run. `play.txt` names what waits (`later`: a class there does not cover its constructors) and what changes nothing in the state (`skip`: window, input, network, client lighting).
- **Hooks of the tile object table** are kept by method name (`Fun::Method`), as the state files have them; `state/delegates.rs` finds a method by its C# name. They are now loaded and compared. The hand-written style hook `given::tile_style` is gone.
- **`ContentSamples.Initialize`** came along from 15b-2c: its NPCs draw from `Main.rand`, and everything random after it depends on that.
- **Network mode, corrected:** 0 while the classes start; the first lines of `Main.Initialize` set it to "server".
- **The start check** now differs in one field only (`TownNPCProfiles.Instance`). `--initialize` still exits 1 until 15b-2d; it also says whether `Main.rand` is vanilla's stream and spoils one placement hook on every run, which must be found.
- **Not covered:** the methods behind the hooks are translated, but only their names are compared, no scene plays them yet (15b-4). `Main.shop` is not in the state (15b-7). Favourites files: 15b-3. Launch parameters: 15b-9.
- **Checks:** both translator outputs up to date; crate tests; ten generated worlds; `game_state_check` on `new` and `played`; `tools/game-calls.sh` with seeds 12345 and 777; server, host and client build.

## 15b-2c status (2026-12-24): done

Recipes, recipe groups, research counts, `ItemID.Sets`, item animations, armour sets, mounts, minecarts, wings, dyes, currency and the second pass over the sample items are vanilla's. **14 of 2,991 static fields still differ after `Main.Initialize`, from 89:** the 12 of 15b-2d and the 2 of 15b-7 (table in "15b-2b status").

- **Very long methods:** the 3,603 recipes are one method of 14,600 lines, and the compiler did not finish it in 10 minutes. The translator now cuts a body of more than 1,500 statements into parts of 150 (`given::apart`, not inlined); the optimised build of `trs_game` takes 1.5 to 2 minutes.
- **What armour sets and mounts do to a player** stands in the tables as the method's name (`Fun::Cut`) and is compared by it. Calling one ends the run with its name until 15b-5 (`later` in `play.txt`: `ArmorSetBonuses.Benefits`, `DelegateMethods.Minecart` and `.Mount`, `Mount.Meowcart*`).
- **By hand in `given.rs`:** `load_dyes` (what `DyeInitializer` leaves in the state, without shaders), `research_counts` (reads the game's own table, written as `state/sacrifices.txt` by the translator), `build_set_lookup`, `set_creative_menu_order`, `variant_wanted`. Each result is compared with vanilla's, except `variant_wanted`: these states are of a normal world, so the seed variants of items are not covered here.
- **Mistake found and fixed:** the hair dye numbers in `trs_worldgen/src/items.rs` were off by one (vanilla registers the twilight dye 3259 last, not first). The generator and the translated item defaults used that table; the client's table (`trs_present::dye_table`) was right.
- **Left out of the state:** the names of recipe groups (`RecipeGroup.GetText`, the client's text); `ItemSorting.SetupWhiteLists` and `ItemRarity.Initialize` are only noted as effects (sorting belongs to 15b-5, colours to the client).
- **The check** also spoils an armour set's effect, a minecart's dust and a recipe's count on every run; each is found.
- **Checks:** both translator outputs up to date; crate tests; ten generated worlds; `game_state_check` on `new` and `played`; `tools/game-calls.sh` with seeds 12345 and 777; server, host and client build.

## 15b-2d status (2026-12-24): done

Drop rules, fishing rules, bestiary and its order, shop preferences, townspeople's looks, conditional dialogue, the townspeople's buttons and the Journey powers are vanilla's. **2 of 2,991 static fields still differ after `Main.Initialize`, from 14:** `Main.travelShop` and `Main.rand` (2,749 draws behind, the same stream), both of 15b-7. `game_start_check --initialize` knows these two (`LATER`) and **exits 0** from now on: it is a gate, no longer only a meter.

- **Interfaces in the translator:** eight interfaces are families (`Families`: the interface is the base class, all its classes share one object with a `kind`, a call is a `match`): `IItemDropRule`, `IItemDropRuleCondition`, `IItemDropRuleChainAttempt`, `IBestiaryInfoElement`, `IBestiaryUICollectionInfoProvider`, `IShopPersonalityTrait`, `ITownNPCProfile`, `ICreativePower`. Interfaces that only some classes of a family have (`Beside`) are a test on the kind. A new one is a line in that list.
- **Also new in the translator:** `x is Class name` and `x is Class { Property: var y } name`, `ThenBy`, `Distinct`, `OfType`, `Add` of an own class in `new X { { a, b } }`, an event of an object with one subscriber, `string.Replace`/`IndexOf`/`Substring`/`+=`.
- **Journey powers** were listed under 15b-2d and 15b-7. The 15 objects, their numbers, names and permissions are done here; what using, saving and sending them does stays with 15b-7. `PowerTypeStorage<T>.Power` is a search in the manager's table (`given::power`).
- **By hand in `given.rs`:** `npc_name_key` (`Lang.GetNPCName(id).Key`), `text_exists` (`Language.Exists` for the bestiary, from the game's English text file, written as `state/bestiary_texts.txt`), `power`, and three string functions.
- **Left out of the state, the client's:** bestiary icons, filters and sort buttons (`state.txt`, `skip` in `play.txt`), textures of the town profiles, when a slider of a Journey power is sent again (a clock). **Achievements:** the server registers none, so there was nothing to compare; their progress trackers (`IAchievementTracker`, progress bar and Steam) are still left out and come with the client in 15b-7.
- **What the check cannot see:** conditions that are lambdas or methods of an object (fishing, conditional dialogue, three bestiary entries) are translated, but only their presence is compared, as C# names them itself. An empty array is equal to any other empty array.
- **Not run yet:** the code that uses these tables. A trial with `ItemDropResolver.TryDropping`, `FishDropRuleList.TryGetItemDropType`, `ShopHelper.GetShoppingSettings` and `TownNPCProfiles.GetHeadIndexSafe` as roots translated 196 more methods; the 14 stops are all texts (happiness report, an NPC's given name). They are called with their callers in 15b-5 to 15b-7.
- **The check** also spoils a drop's chance, a drop rule's class, a catch's chance, what the Guide likes, the King Slime's place in the bestiary and a Journey power's number on every run; each is found.
- **Checks:** both translator outputs up to date; crate tests; ten generated worlds; `game_state_check` on `new` and `played`; `game_start_check` with and without `--initialize`; `tools/game-calls.sh` with seeds 12345 and 777; server, host and client build.

## 15b-2e status (2026-12-24): done, 15b-2 closed

**Every field of the start state is equal, or on a list with its reason and its step.** 2,991 static fields are held; 2 differ after `Main.Initialize` (`travelShop`, `Main.rand`: 15b-7). 349 fields are left out.

- **The steps of the left-out fields:** `tools/worldgen-translate/left_out_steps.txt` has the rules (by name or by reason, the first that fits), `run-state.sh` writes the step as third column of `state/left_out.txt`. It stops on a field without a step and on a rule that no field fits, so a new left-out field needs a decision. Counts: client 200 (drawing, sound, texts, menus), 15b-3 22, 15b-4 14, 15b-5 18, 15b-6 9, 15b-7 55 (21 of them the stream of the leashed critters, 27 achievements), 15b-9 7, 13 one (`tServer`), held elsewhere 4, never needed 19 (locks between threads, the window's events and base class, hooks for other programs).
- **One copy of each table:** what exists twice, and which one stays:

| Table | Copies | Decision |
|---|---|---|
| Dye numbers | `lookup_table.rs`, `trs_worldgen/src/items.rs` | **one now:** `terraria_rs` (`native_lookups::dye_armor`, `dye_hair`); the list in `trs_worldgen` is gone |
| Item defaults, prefix effects, variants chosen | `terraria_rs` | one already: `Game` and the generator call it |
| Sets (`content_sets.rs`, `id_sets.rs`, `trs_world/src/tables.rs`), recipes, drop rules, fishing rules, mounts, minecarts, armour sets, prefix lists, pets, item variants, projectile defaults | `terraria_rs` or `trs_world`, and the state `Game::initialize` makes | **both stay until 15b-12.** The game of today (C# host, client) reads the first and has no `Game`; the translated code reads the second. After the switch (15b-10) the native modules can get theirs from `Game`, or the state is filled from the tables: decide in 15b-12, when only one reader is left |
| NPC frame counts, the items of banners | `trs_present`, `trs_ui`, and the state | the client's copies stay: it has no `Game` when it joins a server |

- **They cannot drift apart meanwhile:** `cargo test -p trs_game` (`tests/one_table.rs`, 0.6 s) runs `Game::initialize` and compares it with each of these tables: more than 600 copies of sets, all recipes with their lookups, groups and materials, all 1,101 drop rules by NPC, the fishing rules, 66 mounts with their delegates, the tracks, the armour sets with their effects, prefixes, pets, variants, 1,135 projectiles, NPC frames, banners. All are equal. A wrong value in seven of the ten parts (sets, recipes, drops, fishing, mounts, armour sets, projectiles) is found on every run.
- **Two differences that are right:** the projectile table's `correctSlopeCollision` is `Main.projPet`, which vanilla fills after it makes its samples; six projectiles get a random size. The test accounts for both.
- **Not compared:** what a fishing condition tests (only that the same one stands in the same places); the shop, loot bag and travelling merchant tables, which have no counterpart in the state (15b-5, 15b-7); the client's bestiary, tooltip, dye shader and other drawing tables; `BANNER_TO_NPC` and `NPC_TO_BANNER`.
- **Checks:** both translator outputs up to date; crate tests; ten generated worlds; `game_state_check` on `new` and `played`; `game_start_check` with and without `--initialize`; `tools/game-calls.sh` with seeds 12345 and 777; server, host and client build.

## 15b-3 status (2026-12-24): done

**The native game loads and saves worlds and characters with vanilla's bytes, and the Create button of the character screen writes the character's file.**

- **How:** the translator does the sections of both files (`WorldFile`, `Player.Serialize`/`Deserialize`, metadata, tile entities); `trs_game/src/files.rs` (by hand) does the files themselves: encryption (`trs_world/src/aes.rs`), backups, the order of load and save, names of new files, favourites. Every write goes through `trs_saveguard`.
- **Creation:** `trs_client/src/new_character.rs` -> `files::new_character` (a `Game` of its own in a thread). Only with a host that has `-savedirectory`, as for new worlds. The host reads its list again when the client picks a character it does not know (`ProfileActions.cs`).
- **Favourites:** `load_favorites`, `save_favorites`. **Settings:** native already (`trs_client/src/config_file.rs`). **Server config:** `files::ServerConfig` (`Main.LoadDedConfig`), `apply` puts it into the state; port, password, bans, priority, language and the making of a world wait for whoever starts the server (15b-9). Nothing calls it yet.
- **Compared with vanilla:** `tools/file-state.sh NAME WORLD PLAYER` lets vanilla load and save copies, `game_file_check [--spoil] DIR` does the same natively. Ten cases (six special seeds, a played world with a full character, a cut file, a file of a later version, a character made by the client): same state after the load, same files after the save, backups included, but for the time of the save. Spoiled values are found. Loading takes 50-400 ms (vanilla 1,600-2,500), saving 20-95 ms (375-600).
- **In the client:** `tools/new-world-check.sh tools/capture/newcharacter.script OUT` makes a character by clicks, picks it and walks in a world; the host loads and saves it.
- **One difference, on purpose:** when a save fails half way (a game without a world), vanilla has emptied the character's file already; the native code writes nothing.
- **Not covered:** files of older versions (no samples: the code is translated, never run); the config and favourites have unit tests only, not a comparison with vanilla; the pose after a load (`PlayerFrame`, the client's).
- **For later steps:** the handlers of `OnWorldLoad` (Halloween, Christmas, the mystic logs, the game counter) are not called by `load_world` (15b-7). The game of today still loads and saves through C#: the switch is 15b-10.
- **Moved:** `secret_seed.rs` and its tables from `trs_ui` to `terraria_rs` (`trs_ui` passes them on).
- **Checks:** 4,554 crate tests; both translator outputs up to date; ten generated worlds; `game_state_check` on `new` and `played`; `game_start_check` with and without `--initialize` (0 and 2 fields, as before); `tools/game-calls.sh` 12345 and 777 (1,533 calls the same); server, host and client build.

## 15b-4 status (2026-12-24): done

**The living world runs natively and ends every call in vanilla's state:** mining, placing, replacing, slopes, hammering, liquids, conversion, saplings, `UpdateWorld` by day, night, rain and in hard mode (growth, spread, grass, herbs, pots, orbs, falling blocks, item drops), meteors, the start of hard mode.

- **How:** the roots are in `tools/worldgen-translate/play.txt` ("15b-4"). 3,030 static fields, 2,468 methods, 80 stops. By hand in `given.rs`: rain speed, the hard mode conversion that vanilla runs on another thread (made at once, with a stream of its own from the clock, as there), which walls belong to a dungeon, the groups of emergency stacking, NPC names (category and number).
- **`sync.rs` changes the state where vanilla's sender does:** a sent NPC loses `netUpdate` and `spawnNeedsSyncing`, an empty item becomes message 151 and is reserved for nobody, instanced items are not sent, single player sends nothing. Changed liquids and "this player needs the section again" are events too. What vanilla notes for each listener (`playerNetSyncState`) is left to step 13.
- **The check:** `tools/life-calls.sh NAME WORLD PLAYER ...` (about a minute, three worlds side by side): about 2,900 calls on up to five places of every kind of tile and wall in the world, the whole state compared after each of seven groups, the random stream and the tiles around after each call. Nine worlds with four seeds are equal in every call: Kingdom of Hoodlums, celebration, zenith, skyblock (twice), hard mode from the start, remix, not the bees, infected. A missing block is noticed.
- **Not covered:** `Convert` type 21 (dungeon bricks of a world generated in the same run) stops with its name; the hard mode conversion's random choices come from the clock in vanilla too, so only its follow-up is compared. The scene places furniture in style 0 only: with a style that does not exist vanilla's own frame checks call each other until the stack is full. Trees grow through `UpdateWorld` and saplings; no player stands in the world.
- **Checks:** crate tests (4,554); both translator outputs; ten generated worlds; `game_state_check` on `new` and `played` and the ten `game_file_check` cases, all recorded again as more fields are held; `game_start_check` with and without `--initialize`; `tools/game-calls.sh` 12345 and 777; server, host and client build.

## 15b-5 to 15b-8 status (2026-12-24): done together

**Vanilla's whole tick runs natively:** `Player.Update`, `NPC.UpdateNPC`, `Projectile.Update` and `Main.DoUpdateInWorld` are translated whole, instead of answering the 3,350 questions of 75a one by one. The native modules of `terraria_rs` stay for the game of today and for step 12.

- **Mode:** single player is `netMode` 0 with `dedServ` true, as in vanilla. `netMode` is a running value (0 or 2); only "is a client" is constant. This replaces what this plan says about it further up.
- **State:** 3,746 static fields, 193 classes, 5,904 methods, 18 stops. Each phase of `DoUpdateInWorld_Inner` has its own random stream. Dust and gore use real slots and are cleared after each tick; sounds, particles and floating texts are only noted (`effects.rs`).
- **By hand:** `commands.rs` (every command kind of the link, 1 to 29), `achievements.rs` (reads and writes `achievements.dat` with vanilla's bytes; the host must call `save`), entities in `entity.rs`, texts in the game's language.
- **The check:** `StatePlay.cs` and `StateClicks.cs` play a scene in vanilla (moving, items, clothes, NPCs, fights, shots, events, clicks in every window) and record the state; `game_play_check DIR` plays the same natively and compares every tick. A tick takes 0.3 to 0.7 ms.
- **Results:** four long runs (62,400 to 210,630 ticks) and seven click runs (4,070 to 7,937 ticks) equal vanilla. Two cases differed in one thing each and are fixed: claiming banners as a server (`clicks`, annie 32: equal now) and the chest glow flag (`all`, dope 43: not run again).
- **Found by the clicks:** crafting took no materials; the party girl's cake condition; missing text variables; the screen width after the hair window; Lucy's lines. All fixed.
- **Fixed in the game of today:** two errors with falling stars (`ProjectileBridge.cs`).
- **Faster work:** `NOFMT=1 run-state.sh` skips the formatting; run it without before a commit. Rewriter mode `scene-particles` is for the recorder.
- **Not covered:** the item slots of mannequins, hat racks and the creative menu, and slot contexts 5 to 7. In the C# scene the sacrifice is written out by hand because its packet has no socket.
- **For later:** pylons, leashed entities and per-player sections need events (step 13); `files::ServerConfig` and the `OnWorldLoad`/`OnEnterWorld` handlers are 15b-9.
- **Checks:** full build; tests of `trs_worldgen`, `trs_game` and `trs_lang`; one click run (dope 1, 7,847 ticks) equal to vanilla; the generator's files written anew (names of variables only).
- **From here on (user, 2026-12-24):** build, tests and one short comparison per sub-step. The long comparisons, `start`, `files`, `life-calls`, `game-calls` and `worldgen-check` were NOT run again after these changes: they belong to 15b-11 or the gate.

## 15b-9 status (2026-12-25): the Rust host plays with the client

`rust/target/release/trs_host -world FILE -savedirectory FOLDER` (port in `TRS_HOST_PORT`) speaks today's link and snapshot (v60, nothing in the formats changed), so the client needed no change.

- **Files (`trs_game/src`):** `host.rs` (start, tick, input, profile actions, frames), `link.rs` (socket, tile answers), `tell.rs` (what the client draws of a tick: dust, gore, lights, texts), `chat.rs` (chat, vanilla's commands), `scene.rs` (`TRS_LINKED_*` of the capture scripts), `item_sizes.txt` (picture sizes of the items, `trs_assets --example item_sizes`).
- **Packing the frames** is C# of our own, `tools/worldgen-translate/HostWrite.cs`, translated with the rest to `state/host_write.rs`. `HostWrite.Tick` is the part of `Main.DoUpdate` around the world. `HostScene` has the events of the capture scripts.
- **Single player for real:** the host sets `dedServ` to false. Four methods of the player ask for it: how a held or used item lies in the hand, the reach of a blade (the picture's size, 32 x 32 on a server) and `HandleMining`. Everywhere else it stays folded to true.
- **A Journey power's packet** comes back at once (`given::power_came_back`).
- **Without a client:** `trs_host ... --ticks N [--character FILE]` plays N ticks and reads every snapshot back. `WORLDGEN_TRACE=1` shows where an exception was thrown.
- **An exception in a tick** ends that tick, not the game; it is written once to the log with its tick.
- **Smoke test:** `tools/capture-port.sh` on both hosts, scenes `forest` (536 ticks), `cave` (176), `death` (721), `effects` (1,301): every value of the per-tick log equal; pictures differ only in random clouds and dust. `tools/new-world-check.sh` with `newcharacter` and `saveworld`: both play, save and open again.
- **Time:** a tick 0.6 to 1.1 ms and packing 1.5 to 2 ms with the client, on a machine that was also busy with the C# host. Start 0.6 s, world 0.2 s. Saving the world stands on the game thread: 86 ms.
- **Not there:** `/bossdamage` and the debug commands; `AmbienceServer`; the two coin glow rows of the client effects; renaming a world in the menu while it is served (refused, as today); deleted files are gone (vanilla moves them to the recycle bin). Sounds are not sent, as today.
- **More scenes on both hosts:** `tileuse` (376 ticks) and `town` (356), `clothes` (256), `npctalk` (197): the per-tick log is equal. `chests` differs only by what the extractinator finds (random).
- **Found by the `items` scene:** a craft did not check the workbench and the ingredients (it trusted the client). `HostWrite.CanCraft` checks as vanilla's recipe list does (`commands::click`); the scene is equal now (351 ticks).
- **The recorded run** `b-dope-0` is equal on all 7,847 ticks; what differs is the date on tombstones when the check runs on another day than the recording.
- **A pylon's map** opens at vanilla's zoom (2.5). The C# host opened it far too small: a server has no screen size.
- **Long run:** 30,000 ticks on each of three worlds without a client, no exception; tick 0.35 to 0.45 ms, packing 0.9 to 1.2 ms on average.
- **A connected client** may now be silent for a minute (was 10 s): a client that ends closes the connection anyway.

## 15b-10 status (2026-12-25): the switch

The three scripts that start the client (`tools/run-native-preview.sh`, `tools/capture-port.sh`, `tools/new-world-check.sh`) give it `trs_host` as `TRS_HOST_CMD`. `NATIVE_HOST=0` gives it the C# server as before, with its `NATIVE_SIM` switch. The client itself did not change: it starts what `TRS_HOST_CMD` names, and opens another world by starting it again. A preview with the Rust host needs neither `runtime/` nor Mono.

- Tools that compare the C# server with itself (`*-diff.sh`, `worldgen-host-check.sh`, the oracle runs) still use the C# and go with 15b-12 or the gate.

## 15b-11 status (2026-12-25): smoke tests and repairs

**The same capture on the Rust and on the C# host, every tick of the log compared:**

| Part | Scenes (ticks) | Result |
|---|---|---|
| Walking, light, fighting, death | `forest` (536), `cave` (176), `death` (721), `effects` (1,301), `loaded` (701), `census` (1,111), `glows` (531) | equal |
| Tiles, building, hovering | `tileuse` (376), `tileuse2` (401), `hover` (281) | equal |
| Items, chests, town | `items` (351), `town` (356), `clothes` (256), `npctalk` (197) | equal |
| | `chests` (351) | equal but for the extractinator's random find |
| Sorting and the shop | `sortshop` (new): sorting equal | the scripted talk (`cmd 14`) does nothing on the C# host, so buying was looked at on the Rust host only |

- The pictures of `census`, `hover`, `glows`, `loaded` and `tileuse2` differ only where chance decides (clouds, dust, who hits whom).
- **Worlds and characters:** `new-world-check.sh` with `newcharacter`, `saveworld` and `newworld`. The new world is vanilla's to the byte (the script compares the file from before the playing now). Vanilla loads the world and the character that the Rust host played and saved, and both write the same files again but for the clock (`file-state.sh`, `game_file_check`).
- **Long runs without a client:** 30,000 ticks on three worlds, 40,000 on two in hard mode and expert; no exception. With the client: 5,900 ticks of running, jumping and hitting (`capture-port.sh` with a made script).
- **Tick time with the client:** 0.6 to 1.1 ms, packing the snapshot 1.0 to 1.5 ms. The C# host needs 12.4 ms a tick on the same `loaded` scene. This machine was not quiet: numbers for the gate must be taken again.
- `run-native-preview.sh` was started on a folder of its own and ended cleanly.

**Found and repaired:**
- **Three tables were empty in a game that starts by itself:** the lists the inventory is sorted by, the currency of the Defender Medals, and the bosses made of several NPCs. The recorded runs take them from vanilla's state, so they could not show it. `game_file_check` loads the texts now and compares them; what it still lists is the client's (keys, controller) or a random seed.
- **The client's inventory** (all of it also with the C# host): a coin in the crafting list (offered as soon as one carries coins) or an item with a glow mask, a trap sign or an "unsafe" sign anywhere stopped the drawing of the whole window. Coins are drawn in every slot; the other items are drawn without the small extra. The shop and the chest stood one row too high (`invBottom` is 258). The item on the cursor was never drawn.

**Not covered:** wiring and traps as a scene (recorded in 15b-1 only), an invasion or a boss from start to end with the client, buying compared with vanilla, a play session by the user. `start`, `files`, the call lists, `worldgen-check` and `b-dope-0-all` were not run again after 15b-5: they belong to the gate.
**Visual gaps, noted only:** glow masks and signs on items in slots, the glow of a fresh craft, the happiness icon and percentage of the shop.

## 10b gate result (2026-12-25, started by the user)

Run on the Rust host (`fd0cd546` plus the repairs below) against vanilla's managed code and vanilla's own client. The old C# host with the old native library was checked too (identity).

| Part | What ran | Result |
|---|---|---|
| Recorded single-player runs | the runs of 15b-5 to 15b-8 again (`b-*`, among them `b-dope-0-all`, 210,630 ticks), with `TZ=XXX+14` for yesterday's date on tombstones | every tick and the whole state equal |
| New runs, new seeds (901-911) | `clicks` x2, `fights` (167,040 ticks), `events` (62,400), `shots` (79,450), `all` (210,630), moving/items/clothes/NPCs x2 | equal after repair 1 |
| Armour sets | new part `sets` of `StatePlay.cs`: all 170 sets worn in a fight, two worlds, 80,920 ticks | equal |
| Living world, wiring | `life-calls.sh` on 3 worlds (seed 77), `game-calls.sh` seeds 9 and 777 | equal but for the random pitch of sounds |
| Start state | `game_start_check`, with and without `--initialize` | only what differs by design: random streams, the client's keys, the sorting lists (that check loads no texts; `game_file_check` compares them) |
| Files | 11 worlds and characters loaded and saved | same bytes but for the clock |
| World generation | `worldgen-check.sh` (12 worlds), `worldgen-seeds.sh` (67 seeds), `worldgen-host-check.sh` | all the same |
| Identity of the C# host | `verify.sh` x3 and once with `RUST_LIVE=1 TILE_GRID_SHADOW=1` | `8e8957b8` x4 |
| Pictures against vanilla | arena (135), surface, forest, cave, census, death, dark, hover, effects, glows, flames, particles, rainbow, and the new `daynight.script` (`CAP_CLOCK=free`) | as on 2026-12-20, no new difference; sunrise and sunset are a gap (below) |
| Movement in the pictures' logs | position on all 6,301 logged arena ticks | equal to the 0.1 px of the log, but for one chance hit by a slime (4 repeats of the phase end where vanilla's does) |

**Time and memory** (quiet machine, with the client): `loaded` 0.57 ms a tick (99 of 100 under 3.2 ms, slowest 20 ms), packing 1.04 ms; `forest` 0.50 and 1.07 ms. The host stays at 228 MB, the same after 2,000 and 20,000 ticks without a client.

**After the repairs** all new runs, `b-dope-0-all`, the wiring, `worldgen-check.sh` and all 67 seeds ran again on the final build: equal.

**Found and repaired:**
1. **An NPC at the very bottom of a small or medium world ended the tick.** Vanilla's tile array always has the size of the largest world (8401 x 2401); past the edge of a smaller world a place is null, and the code puts an empty tile there. The native grid threw instead, and the rest of that tick was lost. `Grid::at` gives null there now and `Grid::make` stands for `Main.tile[x, y] = new Tile()` (translator and `trs_worldgen/src/tile.rs`). Only the new skyblock run showed it.
2. **Armour set bonuses had never been compared:** random clothes do not make a set, and the check could not name the methods. `delegates.rs` knows them now, and the part `sets` wears every set. Nothing was wrong in the game.

**Visual gap found, only noted (visual parity work):** the client draws neither the coloured gradient of the sky at sunrise and sunset (`NextHorizonRenderer.DrawHorizon`), nor the glow over the background (`DrawSurfaceLayer`), nor the sun's flare (`DrawSun`). Night and noon backgrounds are equal to the pixel.

**Not covered:** server mode (`net_mode` 2, two old recordings of it stop early: step 13); the quick-buff key (needs an input bit, the user's OK); a boss or an invasion from start to end with the client; a play session by the user.

**For 15b-12:** the recorder (`csharp/common/PortDiag/State*.cs`, in the C# server) and the vanilla capture program (`csharp/spike/headless/VanillaCapture*.cs` with `CensusArena.cs`, `CensusEvents.cs`) live in the folders to be removed. Every comparison with vanilla in this table needs them: move them beside `pristine/` first, or keep the recordings in `~/.cache/trs-state`.

## 15b-12 status (2026-12-25): the C# is gone, step 15b CLOSED

**Removed:** `server/`, `host/` (never in git), `csharp/` (about 98,000 lines), `build-server/`, `build-host/`, `tools/rewriter`, the 20 `*-diff.sh` harnesses, the oracle
scripts, the UI probes and their build scripts, eight generators that wrote C# (their Rust output stays, no longer regenerated: item, mount and player record, player visuals, tile
place helpers, projectile presentation ids, sound effects). `terraria_rs` is a normal library, `libterraria_rs.so` is no longer built. `NATIVE_HOST` and `NATIVE_SIM` do nothing.
**Archive:** all of it, with the built programs, in `../terraria-reference/archive/csharp-host-2026-12-25.tar.zst` (36 MB, checked against the folders before they were deleted).

**Kept, in `reference/`:** what plays or shows the ORIGINAL game, for every later check.
- `recorder/`: was compiled into our changed server; now a program of its own that loads the untouched `TerrariaServer.exe`. So vanilla's side of a check is vanilla itself, not our
  copy of it. The only change is in memory: no particles in the played scenes (they draw random numbers for the screen only). The wiring scene no longer needs a client.
  One thing the played scenes must set, as our changed server had it patched: `Main.BestiaryUI`. A server never makes that screen, so `CurrentState == BestiaryUI` compares null with
  null and vanilla skips every tile click (`Player.LookForTileInteractions`). In single player it exists.
- It also writes what other removed programs gave: the names on the map, the bestiary table, the English text data (`tools/record-tables.sh`). All three equal the files in use.
- `worldgen/`, `capture/` (its one change of the source is now the small `RouteInput.cs`), `fixtures/` (lists the Rust tests read), `probes/` (FNA only).

**Found:** `pristine/` has a debugging switch of ours (`UnifiedRandom.TraceSamples`) that vanilla has not; it had become a field of the native state. The translator leaves it out.

**Still there then:** the entry points the C# called and what only they used in `terraria_rs`; removed later the same day, see "Clean-up status".

**A fault of the native game, found by recording the untouched program:** ILSpy writes the instruction `neg` of a float as `0f - x`; for x = 0 that is +0, the original has -0. The game code
had it about 1,100 times (world generation was already right). The sign of a zero changes `Atan2` and with it rotations (projectiles 328, 399, 452, 1108, 1109 in the shots scene). The old
recordings came from a rebuilt program with the same fault. `Translate.cs` now writes `-x` for both.

**Checked (2026-12-25), new recordings from the original program:** movement, items, armour and NPCs on two worlds, clicks, armour sets, events, shots on two worlds, fights on two worlds: about
622,000 ticks, no difference. Wiring equal. The living world: 2,858 calls equal, 2 different (sound pitch only, known). Files: only the client's key settings, sound seeds and
`_achievements` differ, as before. Start state equal. One smoke run of the client: 19 pictures, no exception; the vanilla capture still works. Unit tests: 5,871 passed, none failed, 18 ignored (they need data that is not in the repository or are run by hand).

## Clean-up status (2026-12-25, done; asked for by the user after step 12)

`terraria_rs` had 377,000 lines, the running game used 122,000 of them (99,000 are the item table). The rest is gone; it is in git before this commit.

- **How:** everything in the crate was made `pub(crate)`, then only what another crate (tests and examples too) uses was made `pub` again, and what the
  compiler then called unused was removed, with the tests that spoke only of it. **Leave it so:** a new `pub` only for a real user, and the compiler goes on reporting dead code.
- **Went:** the old simulation (NPC and projectile AI, player, item, tile, drops, liquid, collision entries), the 445 C entry points, and the hooks of step
  0b for mods (nothing called them; step 14 makes them anew by translator rules in the running code). 2,034 of its 2,228 unit tests, which tested only that.
- **Also went:** the program `trs_worldgen` (only the C# host ran it), seven `tools/gen-*.py` whose tables no longer exist, two audits and the smart cursor fixtures.
- **Stayed:** snapshot, input, effects, commands, the tables and rules the client asks. In `sim/snapshot.rs`, `sim/nearby.rs` and `sim/input.rs` the writers that
  only tests use are `#[cfg(test)]`: they check the reader. `tests/one_table.rs` still holds the tables equal to the game's (261 sets in use).
- **The other crates were not searched for unused code:** some of it waits for visual parity.
- The remaining `gen-*.py` write whole tables: after running one, take out again what the compiler calls unused.
- A plain `cargo build` in `rust/` now builds the client, the host and the server (it was only `terraria_rs`).

**Checks:** the bytes sent over 900 ticks (quiet, and 200 NPCs with 1,000 shots) are those from before; a new recording of the original program with clicks in every window:
4,017 ticks, no difference; `pair-check`, `server-check`, `join-check`, `game-calls` and all unit tests pass.
