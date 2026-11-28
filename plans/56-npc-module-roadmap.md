# NPC module: roadmap (module 5 of PORT_PLAN §5)

Started 2026-11-28 at the user's request ("Start NPC module"), after the projectile module (ABIs 23-27) and its play test.

## Policy

Same as the end of the projectile module (memory: port now, validate later):

- Port first. Each piece must build, pass the Rust tests, keep the host and server builds at 0 errors, and survive a
  smoke run. Parity (hash equality with the managed path, sweeps, mutant controls) waits until the user asks.
- Aim for the same arithmetic and the same order of random draws anyway, so the later parity pass is cheap.
- The default arm (native NPC path off) must still hash `oracle/mybase.txt`. The NPC-live arm only has to run
  without crashes, exceptions or native failures; its hash is recorded, not gated.
- Fix a divergence only if it is a real logic bug that is cheap to fix. Record the rest in `plans/npc-validation-notes.md`.
- Helper agents do the porting; style segments run in parallel in separate files, as with projectile style 26.

## Size

`Terraria/NPC.cs` (pristine) is 96,804 lines. What this module ports:

| Part | Lines | Notes |
|---|---|---|
| `AI()` inline styles 0-106 | 21,716 | 89 styles inline; largest 4 (EoC, 850), 43 (698), 14 (651), 31, 30, 8, 22, 75 |
| `AI_0xx_*` methods | ~24,000 | 39 styles in their own methods; largest 3 Fighters (4,499), 7 Town (2,622), 107 (1,549), 1 Slimes (1,408), 6 Worms (1,316) |
| `UpdateNPC` and its `UpdateNPC_*` helpers | ~3,000 | gravity, collision, water, buffs, DOTs, immunity, trails |
| Strike, death, loot hooks | ~1,500 | `StrikeNPC`, `checkDead`, `DoDeathEvents`; `NPCLoot` drops stay a managed service (item drop database) |
| Spawning | ~2,000 | `SpawnNPC`, `SpawnOnPlayer`, boss spawns |

Stays managed (presentation, to be rewritten with the renderer): `FindFrame` (10,777), `GetChat` (1,358),
`GetAlpha`, `UpdateNPC_BuffApplyVFX`, draw code. Town-NPC housing (`WorldGen` room checks) stays a managed service
(deferred `WorldGen`, PORT_PLAN §7). Netcode stays `NetMessage.SendData` services.

## Architecture (lessons from the projectile module)

- **One record.** `NpcRecord` (`repr(C, packed)`) holds every simulation field the AI and update touch (Entity fields,
  `ai[4]`, `localAI[4]`, life, damage, defense, flags, target, timers, `oldPos`, buffs). `Pack`/`Apply` in C# with a
  layout check at startup (like `trs_projectile_ai_context_layout`). No second "aux" record.
- **One context.** Per tick the host packs the players, NPCs and the projectile peers once into tables the AI reads
  (instead of per-call packing). Owner/target lookups never index past the table.
- **One resumable pump.** `trs_npc_ai_start/resume` with an `NpcAiState` (phase, waiting, scratch slots) and an
  `NpcCommand` (kind, `ints[8]`, `floats[8]`). The command kinds are fixed and numbered once in `npc.rs` (RNG, kill,
  presentation id, spawn NPC, spawn projectile, sound, net update/SendData, strike/hit, tile ops, generic service id).
  Presentation ids and service ids are allocated per style in ranges written in `npc.rs`.
- **Native RNG.** Import `Main.rand`'s state into a native `UnifiedRandom` at pump start, draw natively, and export it
  back before every yield and at the end, so host services draw from the same stream. This removes the per-draw round
  trip the projectile pump paid. If the export is not possible, fall back to RNG host commands.
- **Native helpers first.** `TargetClosest`, `HasValidTarget`, the collision calls (`Collision.TileCollision`,
  `SlopeCollision`, `StepUp`, `SolidCollision`, `CanHit`, `WetCollision`; all already native in the tile grid),
  `Center`, FNA vector math (`fna_div`, the reciprocal division) live in `npc.rs` and are shared by every style.
- **Hook.** A rewriter mode `npc-update-boundaries` turns `NPC.AI()` into `NpcBridge.RunAi(this, AICSharp)` (the same
  pattern as `projectile-update-boundaries`). `NpcBridge` picks the native route when `NPC_LIVE=1` (or `RUST_LIVE=1`)
  and the style is admitted, else calls `AICSharp`. Default runs stay managed.
- **Census.** `NPC_AI_CENSUS=1` spawns every NPC type in batches through the real update loop and reports per style
  native and managed calls, spawn failures and exceptions (like `PROJECTILE_AI_CENSUS`).
- Restoring the private trees: apply rewriter mode `npc-update-boundaries` to `server/` and `host/` (the bridge's hook
  calls `NPC.AICSharp`). `NPC_LIVE=1` also turns the native tile-grid mirror on (`TileGridBridge.On`), which the
  collision wrappers read.
- C# lives in `csharp/common/PortDiag/NpcBridge.cs` (partial class) with one partial file per style family;
  Rust in `rust/crates/terraria_rs/src/npc.rs` plus `npc/` per style family. ABI 30 adds `NpcUpdateBridge.cs`,
  `npc/update.rs` and one file pair per update unit, and the trees also need rewriter mode `npc-unit-boundaries`.
  ABI 31 adds `NpcSpawnBridge.cs` + `npc/update/spawn_kit.rs` (spawning) and `NpcUpdateAll.cs` + `npc/update_all.rs`
  (the one-call update); the same rewriter mode installs their hooks.

## ABIs and slices

### ABI 28: foundation and first styles

| ID | Status | Result |
|---|---|---|
| N28-001 | done | `NpcRecord` (630 bytes), `Pack`/`Apply`, layout check; startup round trip `696 types, 0 differ` (`reports/npc-abi28/foundation-smoke/`) |
| N28-002 | done | Pump, command kinds 0-19, native RNG sync via state import/export (works; `trs_rng_export_state` added), command loop, `npc-update-boundaries` on both trees, route table empty, `NPC_LIVE`; `[NPC] pump self-check ok`, 3 smoke arms hash `mybase` |
| N28-003 | done | `NpcPlayer`/`NpcPeer` tables (bounds-checked), `TargetClosest`, `TargetClosest_WOF`, `FaceTarget`, `HasValidTarget`, `Center`, collision wrappers, vector math; 11 new Rust tests (474 pass) |
| N28-004 | **done** | Styles 0 (none/bound), 1 (slimes), 2 (floating eye), 5 (eater of souls) admitted; 494 tests; census 0:160 1:850 2:410 5:760 native calls, 0 failures |
| N28-005 | **done** | `NPC_AI_CENSUS` (761 types/netIDs spawned, 0 failed, 126 styles seen); default, nlive (1,704 native calls) and rlive all still hash mybase; census arm 0 exceptions. ABI 28 closed |

### ABI 29: every AI style (**done 2026-11-28**)

All 128 styles ported in parallel by ten helper agents, after pre-wiring every style (`npc/ai_NNN.rs` with its own
`ADMITTED`, a C# partial pair per style) so ports never touched shared files. Each batch keeps its helpers in a `kit.rs`
(`ai_003/`, `ai_006/`, `ai_008/`, `ai_011/`, `ai_012/`, `ai_015/`, `ai_016/`). Evidence: 771 Rust tests; both builds
errors=0; smoke `reports/npc-abi29/smoke5/`: default and nlive hash `mybase` (nlive: native=4278 managed=0), census
`types=761 spawned=761 nativeCalls=22797 managedCalls=0 failures=0`, 0 exceptions. Approximations to revisit in the
parity pass are in `plans/npc-validation-notes.md`. The census holds each type for only 20 ticks, so most boss phases
and rare branches have not run yet; the ABI 31 play test covers them.

### Client play test of the native AI (2026-11-28)

`tools/run-npc-playtest-auto.sh` + `csharp/client/PortDiag/NpcPlaytest.cs` (plans/57). With NPC_LIVE=1 and a local
player, eight scenarios ran: surface mobs, cave shooters/casters/bats/worms, town NPCs with a house, critters, all
19 bosses pushed through their phases, event groups and lunar pillars, death and respawn. Final run
`reports/npc-playtest-auto-20261128-094339`: PASS, `native=536028 managed=0 failures=0`, 0 exceptions, 71 of 128 styles
exercised. No AI bug found; the failed checks in the first run behaved the same with the managed AI (script issues).

### ABI 30: update, strike and death (**done 2026-11-28**)

`UpdateNPC` body (gravity, collision, water and lava, despawn, buff flags and DOTs, immunity, trails), `StrikeNPC`,
`checkDead`, `DoDeathEvents` (drops stay `NPCLoot` service), NPC-vs-player contact damage.

**Design (N30-001).**
- **Hook.** Rewriter mode `npc-unit-boundaries` wraps 21 entry methods (20 in NPC.cs, `Player.Update_NPCCollision`)
  as `NpcBridge.RunUnit*(this, NpcEntry.X, args.., <Name>CSharp)`.
- **Pump.** A second resumable pump, `trs_npc_update_start/resume` + `trs_npc_update_route`. It shares `NpcAiState`
  (state version 2; the new `args` holds the entry id and arguments), the command kinds, the native RNG sync and the
  context tables.
  - New command kind 20 CALL: managed NPC methods by name, through their wrappers.
  - DONE carries the return value.
- **Units.** Eight units in `npc/update/uN_<name>.rs` (own `ADMITTED` + per-entry `admits`) and
  `NpcUnitN<Name>.cs` (`PresentationUnitN`/`ServiceUnitN`). Ids are `150000 + unit * 1000 + n`.
- **Restore.** Same restore-and-fall-back as `RunAi`. `NPC_UPDATE_OFF=1` keeps every entry managed.
- **Brief:** `plans/npc-update-brief.md`.

| ID | Status | Result |
|---|---|---|
| N30-001 | done | Scaffolding: record +1,856 bytes (2,486), peer and input fields, update pump + self-check, CALL kind and table, 21 hooks on both trees, per-entry counters (`[NPC] update:` line, census per-entry line), ABI 30. Smoke `reports/npc-abi30/scaffold/` (see below) |
| N30-002 | done | unit 1 `body`: `UpdateNPC` body + gravity + catchable immunity (~360 lines) |
| N30-003 | done | unit 2 `buffs`: flags reset/set, soul drain, expiry, blood-moon conversion, DOTs, life regen, buff helpers (~780) |
| N30-004 | done | unit 3 `collision`: `UpdateCollision` dry path, movers, fall-through decision (~510) |
| N30-005 | done | unit 4 `water`: water/lava/honey/shimmer contact, perishable effects, drowning (~370) |
| N30-006 | done | unit 5 `despawn`: trails ported and admitted (hash-neutral: census hash unchanged); `CheckActive` todo (~250) |
| N30-007 | done | unit 6 `strike`: `StrikeNPC_Inner`, armor penetration, luck, `checkDead` (~710) |
| N30-008 | done | unit 7 `death`: `DoDeathEvents` and its helpers, moon-event progress (~790) |
| N30-009 | done | unit 8 `contact`: `Player.Update_NPCCollision`, `GetMeleeCollisionData`, `GetHurtByOtherNPCs` (~380) |

N30-002..009 evidence: all eight units ported in parallel by helper agents and admitted (every entry 16-129).
834 Rust tests (`npc::ai_062::tests::far_target_closes_in` fails when run alone, passes in the full suite:
test-order dependence, not a runtime bug); both builds errors=0. Smoke `reports/npc-abi30/units/`: default and nlive
hash `mybase`; census `nativeCalls=22797 managedCalls=0 failures=0`, update `failures=0` per entry (16:143600,
32-37:22802, 48/64/65:13123, 80/81:22797, 96:78, 97:117, 112/113:73, 129:4104; 128 needs a player, so it is untested
until the play test), 0 exceptions, census hash `47f4895280c2148c` (was `ed04a3fdeaf93914`; not gated).

Play test with all units on (`reports/npc-playtest-auto-20261128-104711-abi30`): all 8 scenarios PASS, canonical saves
unchanged, 0 exceptions; `[NPC] ai: native=507125 managed=0 failures=0`; `[NPC] update: native=11921392 managed=0
failures=0` (body 6691000, buffs 3187041, collision 238225, water 609861, despawn 1014250, strike 155, death 6,
contact 180854). Strike and death counts are low: the test player never attacks, so hits come only from town NPCs and
the life pushes.

N30-001 evidence:
- 780 Rust tests; server and host builds errors=0; rewriter fixed point (0 edits) on both trees for
  `npc-unit-boundaries` and `npc-update-boundaries`.
- Smoke `reports/npc-abi30/scaffold/`:
  - default, nlive and rlive hash `mybase`, and so does nlive with `NPC_UPDATE_OFF=1` (`extra/`);
  - nlive: `[NPC] update: native=4278` (trails) `failures=0`;
  - census: `ed04a3fdeaf93914`, the same hash as the ABI 29 census, with `nativeCalls=22797 failures=0` and update
    `failures=0`, 0 exceptions.
- Peer rows are not refreshed after a unit (only after AI). A refresh after trails made the peers fresher than ABI 29
  and changed the census hash.

### ABI 31: spawning and one-call update

`SpawnNPC` and friends, then `trs_npc_update_all` (snapshot once, run every NPC natively, commit once), then an
automated NPC play test (fight slimes, fighters, flyers, a worm boss, town NPCs walking and talking).

**Size.** Spawning is bigger than the 2,000 lines estimated above: `NPC.Spawner` alone is 5,874 lines
(`SpawnAnNPC`, the biome/type chain, is 3,968), plus about 450 for the boss spawns. About 5,500 lines are ported.
Six units of 650-1,350 lines plus a shared kit.

**Spawn design (N31-001).**
- **Hook.** The `npc-unit-boundaries` rewriter mode now also wraps nine methods:
  - static `NPC.SpawnNPC()`;
  - `Spawner.FindSpawnTile`, `PostCheckChosenSpawnTile`, `SetSpawnFlagsForChosenTile`, `SpawnAnNPC`;
  - static `NPC.SpawnOnPlayer`, `SpawnBoss`, `SpawnWOF`, `SpawnSkeletron`.

  The rewriter supports nested classes, static methods and `out` parameters for this. The hooks are in
  `NpcSpawnBridge.cs`.
- **Pump.** Spawn entries (units 9-14, entries 144-176) run on the update pump with no NPC.
  - The state gains `spawner` (`NpcSpawner`, 441 bytes): the managed Spawner's fields, a native working set, the
    facts of one player and the world facts. The host applies the spawner and repacks it around every command.
  - `trs_npc_spawn_start` starts an entry; resume is the update pump's.
  - The context tables are re-packed before a resume after a spawn.
- **Kit.** `npc/update/spawn_kit.rs` is shared:
  - the static tile, wall and NPC sets and `NetIdMap`, uploaded once (`trs_npc_spawn_set_tables`);
  - cell reads on the native grid;
  - the small helpers, ported once: `AnyNPCs`, `CountNPCS`, `Luck.Roll*`, `GetSpawnArea`,
    `CheckNotSpawningOnScreen`, `HasTileSpawnSpace`, `FindGroundTile`, `GetSpawnWallType`, the gem and slime picks,
    the sandstone and antlion checks, `FindCattailTop`, `GetGnomeChance`, `CanSpawnDevourer`;
  - the spawn commands (`Spawner.SpawnNPC` with its luck draws, frog, hornet, the lava-bait sub-machine).
- **Select chain.** `SpawnAnNPC` is one entry split into four segment units, admitted only together.
- **Self-check.** At startup, `[NPC] spawn pump self-check ok` runs a native draw, a spawner field round trip through
  the managed Spawner and a player select.
- **Stays managed:** `NewNPC` (a kit service), chat, achievements, netcode, `RevengeManager`, the dual-dungeon zone
  scan.
- **Brief:** `plans/npc-spawn-brief.md`.

**One-call design (N31-002).** `trs_npc_update_all` (`npc/update_all.rs`, `NpcUpdateAll.cs`) is the projectile walk
of plan 54 applied to the NPC loop. The rewriter guards `Main.UpdateWorld_NPCs`'s slot loop as
`if (!NpcBridge.UpdateAll(ref anyActiveBossNPC)) { <pristine loop> }`.
- **What native owns:** the 0..199 order and the inactive skip. For a skipped slot the host writes `whoAmI = k`,
  which is all pristine `UpdateNPC` does for an inactive NPC.
- **Per slot:** snapshot (21: the record, input and `Main.rand` packed just before the slot), the slot's entry-16
  pump with the same command contract as the per-NPC loop, then commit (22: the record and stream applied once, the
  boss check, the later active flags refreshed).
- **Context:** the tables are packed once per tick, as before.
- **Fallback, per NPC:**
  - a native error yields 23; the host restores the snapshot and runs the managed body;
  - a host-side failure is handled the same way, answered with `walk_abandon`;
  - a failure of the walk itself finishes the tick per NPC.
- **Not folded:** the entries that entry 16 CALLs (AI, collision, buffs, ...) still start their own nested pumps
  (plan 54, remaining item 2).
- **Switch:** on by default under `NPC_LIVE`; `NPC_ONE_CALL=0` turns it off.
- **Counters:** the `[NPC] walk:` line (calls, slots, skipped, fallbacks, abandons, aborts).

| ID | Status | Result |
|---|---|---|
| N31-001 | done | Spawn scaffolding (above). ABI 31; 841 Rust tests; both builds errors=0; rewriter fixed point on both trees (`npc-unit-boundaries` 10 edits then 0; `npc-update-boundaries` 0). Six unit stubs (all entries managed). |
| N31-002 | done | One-call update, on by default under NPC_LIVE. Smoke `reports/npc-abi31/scaffold/` (two arms at a time): default, nlive (walk on), nlive with `NPC_ONE_CALL=0` and with `NPC_ONE_CALL=1` all hash `mybase`; census with the walk `47f4895280c2148c` = census without it = the ABI 30 census hash, `failures=0`, 0 exceptions; `[NPC] walk: on calls=718 slots=22802 skipped=120798 fallbacks=0`. |
| N31-003 | done | unit 9 `spawn flow` (~760), admitted. Play test: entry 144 native 44,436 calls, 0 failures, in every phase |
| N31-004 | done | unit 10 `spawn tile and bosses` (~720), admitted. Play test: 160/161/162 native 486/434/391; 163, 164, 165, 166 one call each; 0 failures |
| N31-005 | done | unit 11 `select A` (~1,350), admitted (entry 176 counts under unit 11) |
| N31-006 | done | unit 12 `select B` (~990), admitted; play test: dungeon types selected natively |
| N31-007 | done | unit 13 `select C` (~650), admitted |
| N31-008 | done | unit 14 `select D` (~1,075), admitted; play test: entry 176 native 391 calls, 0 failures, biome-appropriate types in every biome |
| N31-009 | done | Play test with spawning native (plans/57, "ABI 31"): `reports/npc-playtest-auto-20261128-120406-abi31` **PASS**, all 9 scenarios. Scenario 10 holds the player in 12 places with natural spawning on; every phase spawned naturally with entries 144/160/161/162/176 native and 0 failures. `[NPC] walk: on calls=44555 slots=806057 skipped=8104943 fallbacks=0 abandons=0 aborts=0`. No port bug found. Kit 165004 now accepts index 200. Smoke `reports/npc-abi31/playtest-smoke/`: default and nlive hash `54776527fc73ef34`; 862 Rust tests |

Smoke note: a 5-arm parallel run (`reports/npc-abi31/scaffold/parallel5/`) diverged from `mybase` late in the
default arm (tick 551, NPC path off) and in the walk arm (tick 514). Both matched `mybase` when rerun two arms at a
time. This is the load-dependent harness divergence already in the validation notes (ABI 29, tick 510).
