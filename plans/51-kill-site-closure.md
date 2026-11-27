# Plan 51: close the four open kill sites (1851, 812, 1467, 719)

Written 2026-11-26, on top of plans 49 and 50 (uncommitted working tree). The user's decision (2026-11-26):
fix the four sites rather than accept them as documented limits.

## The four sites, restated

Plan 50 left four handoffs where Rust adopts a managed record and the native record just before the
handoff is never compared (LOG.md, "Plan 50 step 1, completed"):

| Site | Where | Why plan 50 could not checkpoint it |
|---|---|---|
| 1851 | `KillCommonSweepBody`, the census kind-5 (Damage) handoff | The census runs its managed `Kill()` before its own pump, so no pre-damage managed record exists at the handoff. |
| 812 | `ExecuteSchedulerContextAi`, AI kill command (`P25_AI_KILL`) | Live-only executor: `Apply` of the native record, then the managed `Kill()`; no parallel reference. |
| 1467 | `ExecuteSchedulerSimpleAi`, the same for the simple pump | Same as 812. |
| 719 | `ExecuteSchedulerCommand`, every scheduler host command | The native record is applied to the live projectile first, so the service runs on the native state by construction. |

## Ground rules

Plan 49's ground rules apply unchanged (private tree, no masks, the stale-artifact rule, the four meanings of a
passing control, no `pkill -f`, sandbox only, no `RUST_MIN_STACK`, stop on disagreement). Adoption semantics do
not change: every handoff is kept and only comparisons are added.

## Approach

### 812 and 1467 (and the 145/192 pumps at 770/776): the laboratory pre-Kill checkpoint

The live pumps cannot be compared in place, but the Rust they run is the Rust the laboratory runs: the context
runner (`RunAiContextCaseSeeded`) and the simple runner (`RunAiSimpleCase`) call the same
`trs_projectile_ai_context_*` and `trs_projectile_ai_simple_*` entries. So the checkpoint lives in the laboratory:

- The managed reference is captured at `Kill()` entry (the bridge's `Kill` hook, before the guard and `KillRun`).
- At the native kill command, before the host `Kill`, `state.Record`/`state.Aux` are compared with that capture,
  kill for kill. A native kill with no managed kill, or the reverse, fails.
- The simple runner previously threw on a kill command, so no simple-pump kill had ever been compared. It now
  handles it exactly as the context runner does.

A checkpoint is only as wide as the fixtures that reach it, so a **laboratory kill sweep** drives every
projectile type that production routes to a native AI pump (`SchedulerAiRoute`, the one routing decision shared
with `ExecuteSchedulerAi`) tick by tick from the managed state until the managed AI kills it. Each tick is an
ordinary laboratory case. AI-only runs only, because the managed reference mutates the players and NPCs it touches.

### 1851: the census defers to KillRun's checkpoint on the same kill

The census pump answers every non-damage command with an empty result and runs on a context built once for a
different projectile. It cannot reproduce the managed pre-damage state (a first attempt to compare against the
managed tape disagreed on 4 of 126 handoffs, all harness: types 283, 162 and 681). Its own commit comparison
agrees by construction for every damage type, because kind 5 hands it the managed final record.

The census's `p.Kill()` already runs through `KillRun`, which records the pre-damage tape and runs plan 50's
kind-5 checkpoint on that same kill. The census now **requires** that checkpoint to have run for each of its
damage handoffs, and fails otherwise.

### 719: the laboratory update-boundary sweep

The managed `Update` reference is the original game code and has no hooks between its steps, so the comparison
needs boundaries on the managed side. A rewriter pass (`projectile-update-boundaries`) turns `Projectile.AI()`
and `Projectile.Damage()` into wrappers over `AICSharp`/`DamageCSharp` that call through the bridge, like
`Update` and `Kill` already are. The bridge captures:

- managed: the record where `Update` reaches `AI()`, `Damage()` and `Kill()` at the top level (not nested inside
  another of them);
- native: `state->Record` at scheduler commands 200 (AI), 201 (Damage) and 203/100 (Kill), before `Apply`.

For every projectile type, one detached projectile is updated by the managed reference and by the production
batch scheduler (`RunBatchScheduler`, the body of `UpdateAll`), each inside a fresh projectile array with the
subject at slot 777, from the same record and seed, tick by tick from the managed result. The boundary sequences
must match kind for kind and record for record.

A harness control (`PROJECTILE_UPDATE_SWEEP_CONTROL=managed-twice`) runs the managed reference on both sides.
Whatever still differs comes from state the two runs share, and is the sweep's noise floor.

**Limit:** commands without a managed method boundary (202 components, 204 network, 205-207 adapters, the
101-117 D3 and collision services) are not boundary-compared. Their effects are covered by the following AI,
Damage or Kill boundary and by the whole-update comparison.

## Status and evidence

See LOG.md, "Plan 51". The STEPS.md "Active Projectile ABI-25 status" section states which sites are closed.

## Ledger repair (2026-11-26)

The user chose to repair the divergence ledgers these sweeps produced rather than keep them. Rounds 1 and 2 are in
LOG.md ("Plan-51 ledger repair, round 1" and "round 2"): the AI kill sweep is clean, and the update sweep's only
remaining boundary failure (type 535) is reproduced by the `managed-twice` control, so it is the harness's noise floor.
