# Plan 64: the automated gameplay test, and the spatial hash (platform step 2)

## The gameplay test (VALIDATION_RULES.md)

The rule is that the same input gives the same gameplay. This test checks it headlessly, so it needs no quiet machine.
One scripted scenario (the 7,000-tick player census: movement, jumps, hooks, liquids, death and respawn, item use,
mounts) runs on the vanilla path (no native flags: the decompiled game) and on the port, and the outcomes are
compared.

**Pieces**
- **Recorder:** `csharp/server/PortDiag/GameplayTrace.cs`, turned on with `GAMEPLAY_TRACE=<path>`. It writes one JSON
  line per tick:
  - each player's position, velocity, life, mana, dead flag, held item and item animation;
  - NPC, projectile and item counts by type;
  - the tick's events: NPC spawns and deaths, projectile and item spawns, player deaths;
  - every 60 ticks, a hash of the census arena's tiles.
- **Random futures:** `GAMEPLAY_PERTURB=n` draws `n` extra numbers from every random stream at tick 100 (each update
  phase has its own stream, `Main.SwapRandom`). This gives a run with an independent random future, harness only.
- **Comparer:** `tools/gameplay-compare.py VANILLA PORT [--noise VANILLA2] [--spread V1 V2 ...]`.
  - Deterministic outcomes are checked tightly: the path (2 px / 0.5), item use, deaths and the arena tiles.
  - Random outcomes are checked statistically:
    - damage taken;
    - spawns, deaths and drops by type.
  - `--noise` is a second vanilla run. Whatever differs between the two vanilla runs is vanilla's own run-to-run
    variation and is left out.
  - `--spread` is vanilla runs with independent random futures. A random count passes when the port's count lies within
    vanilla's range.

**What it found**
- **Vanilla is not fully repeatable.** Two identical vanilla runs differ in the arena tiles after tick 6,660 (after the
  census ends) and in the random teleport destinations around tick 6,589 (the `entry-reach` phase). These are noise,
  not port differences.
- **Random drop counts vary widely.** Across six vanilla runs, copper-coin drops ranged 439-1,105, wooden arrows 0-15
  and NPC deaths 35-56. So one run against one run says nothing about drops; the distribution does.
- **Bug found and fixed.** With the native projectile path on, the projectile AI laboratory (startup fixture cases
  owned by player 0, the oracle's synthetic player) left `itemAnimation` = 5 on that player at tick 0.
  `PlayerScalars.Keep(0)` now saves and restores player 0's value fields around `AiPureChecks`.
- **The step-1 flags, separately:**
  - `SIM_LIVE` (Rust owns the tick order) is identical to the native build.
  - `SIM_EFFECTS` (deferred presentation) changes random sequences by design. Its drop counts lie inside vanilla's
    range.
- **Result:** the full port (every native module, `SIM_LIVE`, `SIM_EFFECTS`) passes against the vanilla distribution.
  Path, item use, deaths, damage and tiles all match, and every event count is within vanilla's range.

**How to run it**
```
GAMEPLAY_TRACE=v.jsonl PLAYER_CENSUS=1 tools/run-oracle-server.sh Kingdom_of_Hoodlums v.txt 7000
GAMEPLAY_TRACE=v2.jsonl PLAYER_CENSUS=1 tools/run-oracle-server.sh Kingdom_of_Hoodlums v2.txt 7000
GAMEPLAY_PERTURB=1 GAMEPLAY_TRACE=p1.jsonl PLAYER_CENSUS=1 tools/run-oracle-server.sh ...   (and 2, 3, 4)
GAMEPLAY_TRACE=port.jsonl PLAYER_CENSUS=1 <the port's flags> tools/run-oracle-server.sh ...
tools/gameplay-compare.py v.jsonl port.jsonl --noise v2.jsonl --spread p1.jsonl p2.jsonl p3.jsonl p4.jsonl
```
The vanilla traces only change when the vanilla scenario changes, so they can be kept and reused.

**Required for every port run** (each was missed once and gave a false result): `PLAYER_CENSUS=1` (the scenario
itself; without it the path differs from tick 40), `TILE_GRID_SHADOW=1` (without it `ITEM_LIVE` stays managed), and
absolute paths for `GAMEPLAY_TRACE` and the output (slot runs start in `runtime-slots/slotN`). Check the server log
for `PLAYER-CENSUS` lines and `[ITEM] ready=1`.

**Tile noise (2026-12-07):** the comparer now treats a tick as vanilla noise when any other vanilla run (`--noise` or
`--spread`) has a different arena hash there; the arena stops being repeatable after the census ends (tick ~6,600),
which the perturbed runs show and v2 alone did not.

**Recorded traces (2026-12-03, reused from now on):** `reports/gameplay-vanilla/` holds `v.jsonl`, `v2.jsonl` and
`p1.jsonl`..`p4.jsonl` (7000 ticks each, Kingdom_of_Hoodlums); the port trace is `reports/gameplay-port/port.jsonl`
(every native flag, `SIM_LIVE=1 SIM_EFFECTS=1`, at commit `ea05e86`). Each run has a `.runlog` and a `.txt`.

**1d part 6 result (commit `ea05e86`, the port against vanilla):**
`tools/gameplay-compare.py reports/gameplay-vanilla/v.jsonl reports/gameplay-port/port.jsonl --noise
reports/gameplay-vanilla/v2.jsonl --spread reports/gameplay-vanilla/p{1,2,3,4}.jsonl`: **RESULT: PASS**
- path: 6998/6998 player-ticks within 2 px / 0.5 (worst 0.00 px);
- item use: 6998/6998 equal;
- deaths: 2 and 2; tiles: 111/111 arena hashes equal; damage: 1877 and 1877 life lost;
- npcSpawn 35 (vanilla 36..57), npcDeath 34 (35..56), projSpawn 38 (38..46), itemSpawn 605 (515..1177).
The port run's log: `[SIM] effects=60936 unhandled=0`, `[PLAYER] managed=0 failures=0`, `[NPC] managed=0 failures=0`.

**1d part 7 result (commits `90af544` and `4586a8c`; 518, 101 and 105 deferred or split, 144 and 517 still synchronous):**
`tools/gameplay-compare.py reports/gameplay-vanilla/v.jsonl reports/gameplay-port/port-part7.jsonl --noise
reports/gameplay-vanilla/v2.jsonl --spread reports/gameplay-vanilla/p{1,2,3,4}.jsonl`: **RESULT: PASS**
- path: PASS, 6998/6998 player-ticks within 2 px / 0.5 (worst 0.00 px);
- item use: PASS, 6998/6998 equal;
- deaths: PASS, 2 and 2;
- tiles: PASS, 111/111 arena hashes equal;
- damage: PASS, 1877 and 1877 life lost;
- npcSpawn: PASS, 35 (vanilla 36..57); npcDeath: PASS, 34 (35..56); projSpawn: PASS, 38 (38..46); itemSpawn: PASS, 570 (515..1177).
- The port run's log (`reports/run-server-779598.log`): `[SIM] ticks=7118 ... effects=61216 unhandled=0`; `[PLAYER] update: ... managed=0 failures=0`; `[NPC] update: ... managed=0 failures=0`; 25 `Invariant Failed` lines (as before part 7).
- The run needed `ORACLE_WAIT_CAP=900`: the default 180 s cap stopped the first attempt at tick 3456.
- The trace copies are in `reports/gameplay-port/port-part7.{jsonl,txt,runlog}` (not committed).
- Note: this trace does not necessarily reach the new teleport or double-jump dust (the scripted run has no teleport or double jump with a deferred dust), so the result shows no regression, not that these visuals were exercised.

**1d part 8 result (commit `fdd31e3`; 144 dust as CALL 864 and 517 instrument sounds as CALL 865 deferred):**
`tools/gameplay-compare.py reports/gameplay-vanilla/v.jsonl reports/gameplay-port/port-part8.jsonl --noise
reports/gameplay-vanilla/v2.jsonl --spread reports/gameplay-vanilla/p{1,2,3,4}.jsonl`: **RESULT: PASS**
- path: PASS, 6998/6998 player-ticks within 2.0 px / 0.5 (worst 0.00 px);
- item use: PASS, 6998/6998 equal;
- deaths: PASS, 2 and 2;
- tiles: PASS, 111/111 arena hashes equal;
- damage: PASS, 1877 and 1877 life lost;
- npcSpawn: PASS, 35 (vanilla 36..57); npcDeath: PASS, 34 (35..56); projSpawn: PASS, 38 (38..46); itemSpawn: PASS, 627 (515..1177).
- The port run's log (`reports/run-server-791962.log`): `[SIM] ticks=7118 ... effects=61216 unhandled=0`; `[PLAYER] update: ... managed=0 failures=0`; `[NPC] update: ... managed=0 failures=0`; 25 `Invariant Failed` lines (as before).
- Run: `ORACLE_WAIT_CAP=900`, every native flag, `SIM_LIVE=1 SIM_EFFECTS=1`, 7000 ticks, wall 347 s, not capped. Files: `reports/gameplay-port/port-part8.{jsonl,txt,runlog}`.
- The scripted run does not reach the instrument sounds or the running dust in a way the comparer checks (the comparer does not look at effects), so the result shows no regression of path, items, deaths, damage, tiles or spawns.

**Limits**
- One scenario, on a dedicated server, with one player.
- No client-side check yet: the visual validation waits for the user's quiet machine.

## Platform step 2: spatial hash for projectile × NPC (PLATFORM_ARCHITECTURE §4.5)

- **The grid:** `rust/.../projectile/spatial.rs` `NpcGrid` is a uniform grid with 256 px cells.
  - It is a sorted `(cell, slot)` array built in slot order, so the same table always gives the same grid.
  - `query` returns the slots sharing a cell with a rectangle, ascending: the serial loop's order.
- **The filter:** `projectile.rs` `damage_pve_scan`. For a rect-only projectile it visits only the grid's candidates
  (`SPATIAL_HASH=1`), so immunity frames and pierce counts behave as in the full scan.
  - Rect-only means a projectile type and AI style that `damage_colliding` does not treat specially. The special ones
    are 96 types and 5 styles: lasers, whips, spears, auras, trail lances, ...
  - The test `damage_rect_only_types_collide_by_rect` checks that every other type, over random rectangles, collides
    exactly when the hitboxes intersect. Its first run caught type 464 (a ring of rotating hitboxes), which the list
    had missed.
- **The shadow check:** `SPATIAL_HASH_SHADOW=1` compares the grid with the full scan. `[SPATIAL]` at exit gives the
  counters.
- **Evidence** (projectile damage census: 1,129 projectile types against spawned targets):
  - shadow: 16,873 rect-only scans, 14,068 intersecting NPCs, **0 missed**;
  - live: the same 999 PvE hits and the same oracle hash as the full scan, about 20 candidates per scan;
  - the generated-corpus test (300 tables × 50 queries) finds every intersecting slot.
- **Not yet faster.** The grid is rebuilt for each scan, because the NPC table is packed by the C# host and can change
  mid-tick (a strike, a spawn). It pays off once the simulation owns the NPC table and builds the grid once per tick
  (steps 10-12). Step 2 is done in the sense of §11 (the candidate sets equal brute force; behaviour unchanged); the
  speed-up is recorded as open.
