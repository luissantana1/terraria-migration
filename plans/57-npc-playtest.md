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
