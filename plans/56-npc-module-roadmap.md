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
