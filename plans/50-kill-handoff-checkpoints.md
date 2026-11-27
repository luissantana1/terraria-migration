# Plan 50: close the shadow/live kill sites that agree by construction

Execution plan for a delegated agent. Written 2026-11-25 on top of plan 49's working tree (uncommitted:
`LOG.md`, `PORT_PLAN.md`, `STEPS.md`, `ProjectileBridge.cs`, `plans/48`, `projectile.rs`; untracked
`plans/49`, this plan). Do not start until plan 49's follow-up 4 (type 404) has reported and its final
checks are green.

## The finding

Plan 49 step 6 found places where the projectile kill comparison receives a **managed** record at a host
handoff. Rust adopts that record (`HasProjectileDelta=1` → `kill_step` near `projectile.rs:6597`,
`scheduler_advance` near `:5713`), so whatever the native side computed up to that point is overwritten
and never compared. Sites (bridge `csharp/common/PortDiag/ProjectileBridge.cs`, line numbers as of plan 49):

| Site | Command | What is handed back | Where the managed record comes from |
|---|---|---|---|
| 1851 | kill kind 5 (Damage) in the kill census loop | `Record=csharp` (managed final record) | the managed reference run of the same kill |
| 2236 (kind 5) and 2244 (kind 7) | kill kind 5/7 replays | `tape.DamageRecords[i]` / `SelfHurtRecords[i]` | `Pack` **after** managed `Damage()` / `SelfHurtPlayers()` (lines ~2515, ~2530) |
| 2364 | kill kind 47 (lightning prepare) | `entry.Record`, `entry.Aux`, `entry.TreeTop` | `Pack` after managed `PrepareLightningDeath` (line ~2889) |
| 812 | AI context pump, command kind 2 | `Apply` of the native staged record, managed `Kill()`, then `Pack` with delta | the live managed `Kill()` |
| 1467 | AI simple pump, command kind 2 | same as 812 | same |
| 719 | scheduler host command (all kinds) | `Pack` with delta after every host command | the live managed command |
| 3828 / 3834 | `ExecuteKillCommand` kind 5 / 7 | `Pack` with delta after managed `Damage()` / `SelfHurtPlayers()` | the live managed call |

Correction (step 1 of the first run): kill kinds 6, 44, 45, 46 and 49 set no `HasProjectileDelta` and no
`Record`, and Rust adopts only kinds 5, 7 and 47 in `kill_step`. They are not handoffs and not checkpoint
candidates.

The three tape sites are **comparison harness** sites: a managed reference ran in parallel, and the native
pre-handoff state can be checked against it. The four live/pump sites are **execution** sites: the managed
call is the real executor and there is no parallel reference at that moment.

## Approach: a handoff checkpoint, not a removal

The handoffs themselves are by design. Native code delegates `Damage()`, `SelfHurtPlayers()`, `Kill()` and
lightning preparation to the host, and Rust has to adopt the host result to continue. The defect is only that
**the native record just before the handoff is never compared**. So the fix keeps every handoff and adds a
checkpoint just before it:

> At each handoff, compare the native staged record (`state.Record` / `state.Aux`, the record Rust is about
> to hand over) against the managed record **at the same point**, captured **before** the managed service
> ran. Then hand back the post-service record exactly as today.

For tape sites, this means recording a `Pack` before the managed service call next to the existing
post-service `Pack`, in the same tape entry. For execution sites, it means the shadow arm compares at the
same command boundary. In live mode there is no reference, so a live site's checkpoint is the shadow arm's
checkpoint at the same site, and the live arm only has to stay byte-identical to the baseline.

## Ground rules

All of plan 49's ground rules apply unchanged (private tree and cite only, no commits, no admission changes,
the stale-artifact rule, the four meanings of a passing control, no style-gated masks, a case name is a
claim, no `pkill -f`, sandbox only, no `RUST_MIN_STACK`, stop on disagreement). Additionally:

- **Fields a service legitimately writes are not masked.** The pre-service checkpoint compares the whole record.
  If a field differs at the checkpoint, that is a finding, not a mask candidate.
- **No change to Rust adoption semantics.** `HasProjectileDelta` adoption stays as it is. This plan adds
  comparisons only. If a site cannot be checkpointed without changing what Rust adopts, stop and report.
- One site at a time: change, rebuild, run, control, then the next site.

## Steps

### Step 0: baseline

Same as plan 49 step 0, plus: run the AI-only shadow repro and the three guarded arms on the unchanged tree.
Record the `killUnsupported` counts and the hashes as plan 50's baseline. Expect all arms equal to
`oracle/mybase.txt` (sha256 `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`).

### Step 1: map each handoff precisely (no edits)

For each site in the table:

1. Re-locate it (line numbers drift) and name the enclosing method.
2. Name the Rust command that triggers it, and the Rust function that adopts the result.
3. Say which native fields can change between the previous compared point and this handoff (from the Rust
   arm). If none can, the site is vacuous-safe: say so with evidence and skip it.
4. Say where the managed pre-service record can be captured (tape producer line, or the shadow pump).
5. Say whether the site runs in the AI-only laboratory, the shadow arm, the live arm, or several of them.

Write the map into `LOG.md` before any edit. If a site does not match the table (it is not a handoff, or
the managed record is not what is adopted), stop and report.

### Step 2: tape sites (2236 family, 2364, 1851)

1. Extend the tape entries with a pre-service record/aux: `DamageRecords`, `SelfHurtRecords`,
   `LightningPrepares`, and any other tape kind that the step 1 map shows is adopted with a delta. Capture
   it in the producer **before** the managed service call.
2. At the replay site, before building `result`: compare `state.Record`/`state.Aux` against the pre-service
   entry with `RecordEqual`/`AuxEqual`, and report through `Fail` in the existing message style (include the
   command kind, type, `recordByte`, `auxByte`).
3. Site 1851 (kind 5 in the census loop hands back the managed *final* record): find out whether a
   pre-service managed record exists at that point. If the census has no managed run to capture it from,
   do not invent one. Report the site as not checkpointable as-is and what it would need.
4. Rebuild (quote the output), run the AI-only shadow repro and the shadow arm. Report every new `Fail`
   exactly as seen. Classify new mismatches with plan 49 step 3's classes, and fix only an unambiguous (a)
   with a Rust test. Otherwise stop and report.

### Step 3: execution sites (812, 1467, 719, 3828/3834)

1. For the AI pumps (812, 1467): in the laboratory/shadow path, the managed reference run of the same AI
   tick reaches its `Kill()` call with a record. Capture that record and compare the native staged record
   against it at the kind-2 command, **before** `Apply` and `Kill()`. If the laboratory has no managed record
   at that point (check `RunAiContextCase*`), report what it would need, and do not restructure the pump.
2. For 719 and 3828/3834 (live execution): add the checkpoint only where the shadow arm runs the same command
   with a managed reference. If they run only in live mode, record them as "covered by shadow checkpoint at
   site X" or "uncovered" with the reason. Do not add a live-only comparison against itself.
3. Rebuild, run, and classify as in step 2.4.

### Step 4: controls (one per checkpoint added)

For each new checkpoint: in the Rust arm, mutate one field the native side writes **before** that handoff,
rebuild, run, and confirm the checkpoint fires on that field with its `recordByte` mapped to a field name.
Restore (cmp to the saved copy, `git diff` shows no mutation), rebuild, and quote the build output. A control
that passes needs one of plan 49's four meanings, stated explicitly.

### Step 5: regression

The three guarded arms (600 ticks, `ORACLE_WAIT_CAP=900`, `PROJECTILE_LAB_GUARD=1`, one at a time in the
background): each byte-identical to `oracle/mybase.txt`. Report `killUnsupported` per arm (it should not
change, since this plan adds no gate entries) and the plan 49 exception/FATAL grep.

### Step 6: final checks and write-up

- Plan 49 step 7 checks: `cargo test -p terraria_rs` (plan 49 count, plus any new tests), saves unchanged, no
  `TerrariaServer` left, `git status --short`.
- `LOG.md`: one entry with the site map, each checkpoint, controls, arm hashes, and the sites left uncovered
  with reasons.
- `STEPS.md` "Active Projectile ABI-25 status": state which by-construction sites are closed, and whether
  the kill-handler finding is now closed or what keeps it open.
- No admission changes anywhere.

## Report back

1. The step 1 site map (site → method → Rust command → adopting function → arms → checkpointable or not).
2. The checkpoints added (file, method, what is compared) and any mismatches they found, with their classes.
3. Controls: mutation, checkpoint fired (yes/no), field name, restore proof.
4. Arm hashes, `killUnsupported` per arm, test count, saves, leftover processes.
5. Sites left uncovered, and the decisions left for the user.
