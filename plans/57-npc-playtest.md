# NPC play test (after ABI 29)

Until now the native NPC AI (all 128 styles, `NPC_LIVE=1`) had only run in the dedicated-server census: every type alive
for 20 ticks, no local player. So boss phases, attacks on a real player, town NPC life and events had never run. This
play test is their first exercise. It is modelled on the projectile play test (plans/55, "Automated play test"). The
goal is the same: no crash, no native failures, no exceptions, and nothing that obviously plays wrong. Exact fidelity is
not the goal (memory: port now, validate later).

## How to run

```bash
tools/run-npc-playtest-auto.sh                      # build Rust + client, run every scenario with NPC_LIVE=1
NPC_PLAYTEST_ONLY=01,05 tools/run-npc-playtest-auto.sh
PLAYTEST_SKIP_BUILD=1 tools/run-npc-playtest-auto.sh  # use the installed runtime/Terraria.exe
PLAYTEST_MANAGED=1 PLAYTEST_SKIP_BUILD=1 NPC_PLAYTEST_ONLY=02 tools/run-npc-playtest-auto.sh   # managed baseline
```

- Same guards as plan 55. The sandbox saves are copied to `~/.cache/terraria-npc-playtest-auto/<stamp>/` and run
  windowed at 1280x720. `~/.cache/ref-sandbox-1` and `~/.local/share/Terraria` are hashed before and after the run.
  The script refuses to start if a Terraria or TerrariaServer process is running. After the run it stops any leftover
  client or zenity dialog by PID.
- Output goes to `reports/npc-playtest-auto-<stamp>[-managed]/`: `REPORT.md`, `demo-result.txt`, `phases.txt`
  (per-phase counters), `client.log` and about 55 screenshots. `PLAYTEST_TIMEOUT` defaults to 1500 s; a full run takes
  about 585 s.
- The script itself is `csharp/client/PortDiag/NpcPlaytest.cs` (`NPC_PLAYTEST=1`, called from `Oracle.Tick`). It reads
  the per-style counters through the new read-only `csharp/common/PortDiag/NpcPlaytestProbe.cs`; these are the census
  arrays that `RunAi` fills in every NPC-live run.
- The local player has 500 life and is healed every tick. God mode is not used, so NPC hits land and are counted (life
  drops between ticks). Natural spawns are switched off by setting `NPC.noSpawnCycle` every tick, so only scripted NPCs
  run. Time is pinned, and rain, invasions and moons are cleared every tick; the pumpkin and frost moon phases set
  their own moon flag.
- Where each scenario runs: an arena 70 tiles above the spawn (a stone floor 16 rows thick); a cave pocket 60 tiles
  below `Main.worldSurface` (scenario 2); a one-room wooden house with two doors built at the real spawn (scenario 3);
  an ash box in the underworld (Wall of Flesh). All of these are built in the disposable world copy only.

## Scenarios and pass conditions

Every scenario requires native calls > 0 for each AI style it spawned, and 0 native failures. The script also checks
the run as a whole for 0 exceptions and 0 `[NPC] native AI failed` lines. The behaviour checks per scenario:

| # | Scenario | Behaviour check |
|---|---|---|
| 1 | Surface night: 2 blue slimes, 3 zombies, 2 demon eyes | every NPC targets the player; at least 2/3 approach by more than 64 px; the player takes damage |
| 2 | Cave pocket: skeleton archer, goblin archer, dark caster, goblin sorcerer, cave bat, giant bat, giant worm, digger | NPC projectiles > 0; a caster teleports; the bats move; each worm chain has ≥ 3 segments and 0 broken links at t=1100 |
| 3 | Town: the world's Guide and Old Man, plus a Merchant, Nurse, Arms Dealer and Demolitionist, for 3600 ticks; two zombies with 3000 life arrive at t=1500 | at least half walk; none vanish; a town NPC attacks (attack state, town projectile or zombie damage); a door is used |
| 4 | Critters: bunny, squirrel, snail, duck, frog, mouse, grasshopper, worm, goldfish, bird, butterfly, 2 fireflies | at least 2/3 move; at least 2/3 stay active |
| 5 | King Slime, Eye of Cthulhu, Eater of Worlds, Brain of Cthulhu (creepers removed at t=300), Skeletron, Queen Bee, Deerclops | per boss: targets the player; still active at the first life push; ≥ 2 distinct values in ai[0..2] (worms: chain linked) |
| 6 | Wall of Flesh (underworld, `NPC.SpawnWOF`), Twins, Destroyer, Skeletron Prime, Plantera (phase-2 marker: tentacles), Golem, Queen Slime, Duke Fishron, Empress of Light, Lunatic Cultist, Moon Lord (hands and head killed through `checkDead` at t=620), Betsy | same as 5 |
| 7 | Goblin army, pirates, martians, pumpkin moon, frost moon (each group spawned directly, no invasion); 4 lunar pillars (one put into its death animation) | at least 2/3 target the player; none vanish before t=240 (the kamikaze Martian Drone is exempt); over the scenario, NPC projectiles > 0 and player hits > 0 |
| 8 | Death and respawn: 4 zombies, a demon eye and a skeleton archer; no healing, 40 life | the player dies (KillMe forced at t=420 if not killed), respawns, and the NPC AI runs natively after the respawn |

The bosses run for 1080 ticks each (Moon Lord 1500). At t=300 the script sets their life to 60% and at t=600 to 30%
(Duke Fishron: 40% and 10%) so that later phases run. Then it removes them with every part and minion.

## Results

- 2026-11-28 `reports/npc-playtest-auto-20261128-090143`: first full run. 0 native failures, 0 exceptions,
  `[NPC] ai: native=518990 managed=0 failures=0`. Four checks failed: worms, Wall of Flesh, Plantera, and the
  martian/pumpkin groups.
- `reports/npc-playtest-auto-20261128-091304-managed`: the same scenarios with the managed AI. Every failed behaviour
  check fails the same way there, with nearly identical numbers (both worms vanish at ticks 405/283-284; Wall of Flesh
  and Plantera keep ai[0]=0; the drone is gone at tick 64-65; the hellhound, horseman and poltergeist never target).
  So these were script problems, not port bugs:
  - Worms dive and despawn while their target is above `worldSurface`. Scenario 2 now runs in a cave pocket.
  - The Wall of Flesh and Plantera keep their state in ai[1]/ai[2] or in life thresholds. The check now accepts
    ≥ 2 distinct values in ai[0..2], or Plantera's tentacles (264) as its phase-2 marker.
  - The Martian Drone explodes on contact by design.
  - The pumpkin-moon enemies need `Main.pumpkinMoon`.
- `-092514` (subset 02,03,06a,06e,07): PASS after these changes.
- `-092857`: full run, PASS. Its screenshots showed the Guide embedded in the new house floor (it moved 13 px). The
  house now lifts NPCs that stand where the floor is laid.
- `-094018` and `-094211` (scenario 3 only): with walls at ±10, the doors were used in one run and not in the other.
  With walls at ±6, 2-3 NPCs use them.
- `reports/npc-playtest-auto-20261128-094339`: **PASS**, all eight scenarios, 0 exceptions, 0 native failures, saves
  unchanged, `[NPC] ai: native=536028 managed=0 failures=0`. 71 of the 128 styles ran. These 57 did not (no type of
  theirs was spawned): 0, 10, 13, 16-21, 23, 25, 38-42, 44, 48, 49, 56, 68, 70, 80, 83, 86-93, 95, 97, 98, 101-107,
  109, 111-119, 122, 124-127. The census still covers them.
- `-095359-managed` (05c, 05d): the Eater of Worlds (gone at tick 973) and the Brain of Cthulhu (gone at tick 504,
  after the creepers were removed) leave the same way with the managed AI.

No bug was found in the native NPC AI, and no Rust or `NpcStyleN.cs` file changed. Observations that match the
managed baseline (pristine behaviour): ranged style-3 NPCs (archers, the pirate deadeye, crossbower and captain, the
elf archer, the ray gunner) stand still while they have line of sight; the Elf Copter did not move in 720 ticks (it
did not move in the managed run either); a daytime zombie outside the house despawns.

Smoke after the play test (`reports/npc-playtest/smoke/`, 600 ticks): default and nlive hash `54776527fc73ef34` =
`mybase`; census `types=761 spawned=761 styles=126 nativeCalls=22797 managedCalls=0 failures=0`; 0 MISMATCH and 0
exceptions in every arm. `cargo test --release -p terraria_rs`: 771 passed. Builds: host and server `errors=0`.

## ABI 31: natural spawning (scenario 10)

Before this, spawn units 9-14 (entries 144 `SpawnNPC`, 160-166 spawn tile, flags, `SpawnOnPlayer`, `SpawnBoss`,
`SpawnWOF`, `SpawnSkeletron`, 176 `SpawnAnNPC` in four segments) had only run in the server smoke. The smoke has no
real player, so only entry 144's outer loop ran (718 calls). Tile search and enemy selection had never run natively.
Scenario 10 runs them with the local player.

- **Spawning on.** Scenarios 1-8 still suppress natural spawns. Scenario 10 does not set `NPC.noSpawnCycle`. It raises
  the default spawn rate from 600 to 60 and the default max spawns from 5 to 12 (private statics, set by reflection
  and restored after each phase), and it gives the player the battle buff. The player is still healed every tick.
  The world stays in its own mode (pre-hardmode).
- **Places.** The script finds them once with a tile scan of the disposable world copy:
  - surface: the ±50-column window with the most biome tiles below the surface, at least 150 columns from the spawn
    town and 120 from the dungeon;
  - cavern: a cave floor 30+ rows below `rockLayer` with open space around it;
  - dungeon: a dungeon-brick floor with a dungeon wall behind it. `NPC.downedBoss3` is set for that phase, or every
    dungeon spawn would be the Guardian;
  - underworld: the ash box used for the Wall of Flesh;
  - ocean: the first dry beach column from the edge.

  The places are logged as `spot ...` notes.
- **Phases.** Each runs 900 ticks (the boss phase 1200):
  - 10a surface day, 10b surface night, 10c cavern, 10d jungle, 10e snow, 10f desert, 10g ocean edge;
  - 10h corruption/crimson (night), 10i dungeon (optional: skipped if no place is found), 10j underworld;
  - 10k blood moon (`Main.bloodMoon` at night);
  - 10l boss summon: natural spawns, then `NPC.SpawnOnPlayer(EyeofCthulhu)` at t=450 (entry 163 → `SpawnBoss` 164)
    and `NPC.SpawnSkeletron` at t=520 (166; it transforms the Old Man if he is still there).
- **Pass criteria per phase:**
  - native calls > 0 for entries 144, 160, 161, 162 and 176 (plus 163 and 164 for the boss phase);
  - 0 failures in the spawn entries;
  - at least one NPC spawned naturally: a non-town NPC that appeared and was not spawned by the script, not counting
    the summoned bosses' parts.

  The spawned types (with names), the player's zone flags at mid-phase and the per-entry native counts are written
  as notes.
- **New counters**, kept for every phase and scenario:
  - per-entry update and spawn counters (`NpcPlaytestProbe.cs` now also exposes the update bridge's per-entry
    arrays and the walk summary);
  - a `0 update/spawn entry failures` check in every scenario.

  `REPORT.md` gains the `[NPC] update:` and `[NPC] walk:` lines and a "Per entry update and spawn calls" section
  (`entry:native/managed/failures`). The phase lines in `phases.txt` gain `entryFailures=`, `spawnEntries=` and
  `natural=`. The script also counts `native update entry N failed` and `native spawn entry N failed` lines as
  native failures. Entry 176 is counted under unit 11 in the `[NPC] update:` line (entry = unit * 16 + k); units
  12-14 are segments of that entry.
- **Ocean.** This world's oceans hold no water. A scan found 20 liquid cells above `worldSurface + 60` in the whole
  world, none within 450 columns of an edge, and the screenshot shows a dry sand seabed. So 10g stands on the first
  dry beach column (45, 303) instead of at a shoreline. `ZoneBeach` is set and a seagull and a sleeping angler spawn.
  Water spawns (sharks, jellyfish, squid) cannot be exercised in this world. It was not checked whether the water
  is missing in the world file itself or lost when the port loads it.

### Results

- `reports/npc-playtest-auto-20261128-115530-abi31-sub10` (scenario 10 only): every phase passed except the ocean,
  where no place was found because the beach search needed water. The same run had the Old Man in the boss phase:
  `SpawnSkeletron` turned him into Skeletron's head.
- `-120037-abi31-ocean`, `-120148-abi31-ocean`: the diagnostics showed no water near either edge.
- `-120257-abi31-ocean`: PASS with the dry-beach fallback.
- `reports/npc-playtest-auto-20261128-120406-abi31`: **PASS**. All nine scenarios (1-8 unchanged, plus 10), 0
  exceptions, 0 native failure lines, saves unchanged, wall time 843 s.
  - `[NPC] ai: native=806057 managed=0 failures=0`.
  - `[NPC] update: native=17639379 managed=0 failures=0`.
  - `[NPC] walk: on calls=44555 slots=806057 skipped=8104943 fallbacks=0 abandons=0 aborts=0`.
  - Spawn entries (native/managed/failures): `144:44436/0/0 160:486/0/0 161:434/0/0 162:391/0/0 163:1/0/0
    164:1/0/0 165:1/0/0 166:1/0/0 176:391/0/0`.
  - 77 of the 128 AI styles ran (71 before).
  - The Old Man was gone by the boss phase of this run, so `SpawnSkeletron` ran natively and found no one to
    transform.

Naturally spawned types (full run) all fit their biome:

| Phase | Types |
|---|---|
| surface day | blue slime, bird, blue jay, cardinal |
| surface night | zombie variants (3, 132, 186-189, 200, 590), demon eyes |
| cavern | blue and mother slimes, cave bats, skeletons, wall creepers, worm, snail, mouse, crawdad, giant shelly, webbed stylist, skeleton merchant |
| jungle | jungle bat, snatcher, frog, macaw, toucan, cockatiels, blue slime |
| snow | ice slime, penguin |
| desert | vulture, antlion, giant antlion charger, scorpion, sand slime, golfer (sleeping town NPC) |
| ocean (dry) | seagull, sleeping angler, blue slime |
| crimson | crimera, face monster, blood crawler |
| dungeon | angry bones (31, 294-296), dark caster, water sphere, spike ball, bound mechanic, old shaking chest |
| underworld | fire imp, lava slime, hellbat, demon, voodoo demon, hell butterfly, magma snail (the subset run also had a bone serpent) |
| blood moon | blood zombie, drippler, plus the night zombies and demon eyes |
| boss summon | Eye of Cthulhu through `SpawnOnPlayer`/`SpawnBoss`, natural night spawns around it |

No port bug was found: every phase passed natively, so no managed comparison was needed, and no Rust unit file
changed. One cheap fix: kit service 165004 (the "has awoken" message) refused index 200. NewNPC returns 200 when no
slot is free, and pristine still announces. The service now accepts 0..=200 (`NpcSpawnBridge.cs`; doc comment in
`spawn_kit.rs`). Unit 10 already routed slot 200 through its own chat service, so nothing else changed.

Checks after the change: `cargo test --release -p terraria_rs` 862 passed; server build errors=0. Smoke
`reports/npc-abi31/playtest-smoke/` (two arms, 600 ticks): default and nlive both hash `54776527fc73ef34` = `mybase`,
0 MISMATCH, 0 exceptions. In nlive: `[NPC] walk: on calls=718 ... fallbacks=0` and `9-spawnflow:718/0/0`.

## Watered world (2026-11-28)

The sandbox world (`~/.cache/ref-sandbox-1/Worlds/Kingdom_of_Hoodlums.wld`, md5 `af696f24`) holds 0 water and 20 lava
cells: a save between 2026-11-05 11:37 and 2026-11-07 04:22 dropped its liquid, and `oracle/mybase.txt` depends on it,
so it stays. Both automated play tests (`run-npc-playtest-auto.sh`, `run-projectile-playtest-auto.sh`) now copy the
real save's world (`~/.local/share/Terraria`, md5 `36be1e8e`, ~114k water, ~194k lava, honey, shimmer) into their
disposable directory, read only; `PLAYTEST_DRY_WORLD=1` keeps the sandbox world. REPORT.md names the world file.

First run on it (`reports/npc-playtest-auto-20261128-122457-abi31-wet`): 9/9 PASS, saves unchanged, 0 exceptions,
AI 819,812 and update 17,828,088 native calls, 0 managed, 0 failures, walk 0 fallbacks. Water unit calls doubled
(1,276,448 against 609,861 on the dry world). The ocean phase spawned pink jellyfish, a crab, a dolphin, a seagull and a
sleeping angler; caverns added piranhas, a goldfish and blue jellyfish.
