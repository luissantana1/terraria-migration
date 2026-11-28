# 54 — Projectile one-call update: what P27-011 did and what remains

P27-011 replaced the P24 batch-scheduler drive (`RunBatchScheduler`) with one native entry point,
`trs_projectile_update_all`, driven by `ProjectileBridge.RunUpdateAll` as a resumable command loop. This file
records the sync contract it establishes and the parts of the original slice that were left out, with reasons.

## Design (done)

- **Entry point.** `trs_projectile_update_all(state, result|null, active[1000], count, input, npcs, peers,
  players, sections, command)`. `result == null` begins a walk; every later call answers the previous command.
  The state (`ProjectileUpdateAllState`, Rust and C# same field order) lives in host-allocated memory and is
  updated in place; on an error status neither the state nor the command is written.
- **Native owns**: the 0..999 slot order, the inactive skip (no scheduler run, nothing written, as pristine
  `Update` returns at once), each slot's scheduler (extraUpdates loop, substeps and every host-command order,
  unchanged from P24/P27-010), and when a slot is committed.
- **Commands the walk adds**: 298 (snapshot slot `ints[0]`; unchanged kind) and **480** (commit slot `ints[0]`:
  the host applies `state.scheduler.record/aux`). Kinds 481-529 stay free.
- **A snapshot that turns out inactive** (cannot happen with the current host, which refreshes the flags just
  before the seek) is skipped without running the scheduler or committing.
- **Rust no longer receives host arrays** of 1,000 records/aux/inputs. The P24 batch exports
  (`trs_projectile_batch_scheduler_*`) remain for their tests; no C# caller is left.

## Sync points between the managed view and the native walk (done)

`Main.projectile` stays the authority between native calls; the native layer keeps no projectile state across
calls (the lifecycle store is re-imported by every lifecycle operation). Within a tick:

| Point | Direction | What |
|---|---|---|
| begin | managed -> native | active flags of all 1,000 slots only |
| 298 snapshot | managed -> native | that slot's record, aux and scheduler input, immediately before its update; `Main.ProjectileUpdateLoopIndex = slot` (pristine 18194; it was never set on the live path before) |
| scheduler host command | native -> managed -> native | `Apply` of the staged record before the managed service, `Pack` after it (unchanged `ExecuteSchedulerCommand`) |
| per resume (not after 480) | managed -> native | players/sections and, for D3 types, the NPC/peer tables (unchanged) |
| 480 commit | native -> managed | the finished record/aux, once per slot; then the active flags of the later slots are refreshed |

Managed writes outside the walk and how they reach native reads:

- `Projectile.NewProjectile` (NPC, player, item, tile, net, other projectiles): `NewProjectileSetup` imports the full
  managed state before `trs_projectile_setup`; during the walk the spawn is seen by the commit refresh (later
  slot) or ignored like pristine (earlier slot).
- `Projectile.Kill` from NPC/player/item code: `KillRun` packs the projectile at `trs_projectile_kill_begin`; inside
  the walk, a later slot killed by a host command is skipped through the commit refresh.
- Net receive (`MessageBuffer` 27/29, `Projectile.SetDefaults`/field writes) and every other direct field write
  (players resetting channel, NPCs reflecting, `Main.projectile[i] = new Projectile()`): visible at the next 298
  snapshot or the next host command's `Pack`, since nothing native caches them.
- Lookup, FindOldest, ClearAll, allocate: `SyncFromManaged` before each native call (unchanged).
- AI and damage pumps (inside host commands 200/201): pack their own context and peers from `Main.projectile`
  at each start/resume (unchanged).

## Churn removed (done)

Before: every tick packed all 1,000 records/aux and built 1,000 scheduler inputs (each with a
`Player.FindClosest`, a tile read and, for type 1047, a reflection call), and after **every** host command
re-packed records and inputs for all later slots. After: one bool read per slot at begin, one bool read per
later slot per active projectile (at its commit), and packs only for slots that update.

## Remaining (not done, with reasons)

1. **Persistent native authority (managed objects as an exported view).** Plan 39 describes changed slots being
   "exported once" from a native store. That requires every managed writer of projectile fields to write through
   or mark slots dirty. `Projectile` fields are public fields written directly from hundreds of sites (NPC AI
   reflection, player item use, net receive, `Main.projectile[i] = new Projectile()`), so there is no single
   interception point without a rewriter pass over all of them. Much bigger than a slice; the pack-on-read
   contract above gives the same results.
2. **Folding the AI and damage pumps into the walk.** Commands 200/201 still re-enter native (`trs_projectile_ai_*`,
   `trs_projectile_damage_*`) from the managed service, each packing its own context. Merging them into the walk's
   command stream would remove the re-entry and some context packing, but touches every AI/damage pump's
   start/resume signature (ABI 25/26 surfaces) and the census instrumentation.
3. **Per-resume context packing.** Players/sections (255 `IsSectionActive` reads) are packed before every resume
   though only the network phase reads them, and D3 types pack all NPCs and 1,000 peers per resume. Narrowing
   this needs the scheduler to request the context (a query command at the network phase, a D3 context command),
   which changes the host-command stream; deferred so this slice keeps every host-command order exactly.
4. **Apply/Pack around pure host commands** (103/104 RNG, 102 sound). Skipping them is only safe if
   `Pack(Apply(r)) == r` for every record, which is not established; left unchanged.
5. **`SyncFromManaged` per spawn.** Each `NewProjectile` packs all 1,001 slots to import the lifecycle store. A
   targeted import (the slots the allocator reads: active, timeLeft, key) would remove most of it; out of scope.
6. **Pristine's per-slot exception handler** (`projectile[i] = new Projectile()` when `ignoreErrors`) is not
   modelled; a failing host command still becomes a scheduler fatal and an exception, as before.
