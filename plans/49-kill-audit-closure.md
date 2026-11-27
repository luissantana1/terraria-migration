# Plan 49: close the kill-handler audit (row `P25-KILL-AUDIT-001`)

Execution plan for a delegated agent. Written 2026-11-25 against working tree on top of `d7c009d`
(uncommitted: `PORT_PLAN.md`, `ProjectileBridge.cs`, `plans/48`, `projectile.rs`).

## Why this row runs before anything else

`STEPS.md` ("Active Projectile ABI-25 status") forbids admitting further styles until the kill-handler
finding closes. `P25-AI-005` phase B is therefore blocked on this row. The finding, in short
(`plans/48-projectile-ai-dispatch.md`, "Kill-handler audit and default"):

- The laboratory's command-kind-2 (kill) handler used to send only styles 2, 3 and 5 through the
  native-copy path. Every other style got the managed final record as its "native" result, so its kill
  comparison agreed by construction. Styles 36 and 145 forced `Active=0` and `TimeLeft=0` instead.
- **The whitelist is already removed in the working tree.** Do not reintroduce it.
- Re-run under the corrected handler, AI-only fixtures, two fixtures fail:
  - `style-73-anchored-portal`: field `active`, plus one byte at record offset 75.
  - `style-85-beam`: field `alpha`, record offset 123.
- Not yet audited: the shadow and live arms.

## Ground rules (read before touching anything)

1. **Private tree.** Never copy decompiled method bodies into plans, logs, commit messages or reports. Cite
   pristine line numbers only. Never `git commit`, never `git push`. Leave all changes uncommitted for review.
2. **Do not change any admission.** Whether styles 73 and 85 stay admitted is the user's decision. You
   diagnose, fix if the fix is clear, and report.
3. **Stale-artifact rule.** A result counts only if the running library and server were built from the
   source under test. After every source change: rebuild the cdylib and the server, and quote the build's
   own output (build id / last lines) in your notes.
4. **A passing control means exactly one of:** the mutated value is not on the dependency path to any
   compared field, the branch does not execute, or the field is not compared. If a control passes,
   find out which, and say so.
5. **Comparisons default on for all styles.** Never add a style-gated comparison or a field mask to make a
   fixture pass. A mask is a ledger row with a reason and a closure condition, and needs the user's approval.
6. **A case name is a claim.** Check that `style-73-anchored-portal` and `style-85-beam` actually set up what
   their names say before trusting a failure *or* a pass.
7. Never `pkill -f`. Never write into the Steam install. Only the sandbox `/home/luis/.cache/ref-sandbox-1`
   is used by the run scripts, and its saves must be unchanged at the end.
8. Do not set `RUST_MIN_STACK` and do not reintroduce `on_big_stack`. A stack overflow is a regression to report.
9. If a step's result disagrees with this plan, **stop and report** rather than improvising around it.

## Key locations

| What | Where |
|---|---|
| Laboratory fixtures 73 and 85 | `csharp/common/PortDiag/ProjectileBridge.cs` lines ~4484 (`style-85-beam`) and ~4555 (`style-73-anchored-portal`), inside `AiPureChecks` |
| Kill handler (command kind 2) | same file, `command.Kind==2` sites: lines ~812 (context pump) and ~1467 (simple pump) |
| Fixture runners | `RunAiContextCase` / `RunAiContextCaseSeeded` (~4575) |
| Mismatch output | `Fail(...)` (~5800) prints `[PROJECTILE] MISMATCH ...` to stderr; `ReportCriterion` prints `[PROJECTILE-CRITERION] ... result=PASS/FAIL` |
| Record layout | C# `NativeProjectileRecord` (line 26 of the bridge); Rust `ProjectileRecord` (`rust/crates/terraria_rs/src/projectile.rs:26`) |
| Native AI dispatch | `rust/crates/terraria_rs/src/projectile.rs` (grep for the style's arm by AI style number) |
| Managed reference | `pristine/Terraria/Projectile.cs` (read-only; cite line numbers only) |
| Census tool | `tools/audit-projectile-ai.py` (gives the pristine line range of each style) |

## Steps

### Step 0: baseline (no edits)

```bash
cd /home/luis/games/Terraria-port-decomp/terraria-migration
git status --short            # expect exactly the four modified files listed above (plus this plan)
cd rust && cargo build --release 2>&1 | tail -5 && cargo test -p terraria_rs 2>&1 | tail -5; cd ..
./tools/build-server.sh 2>&1 | tail -5
mkdir -p reports/projectile-abi25/kill-audit
sha256sum /home/luis/.cache/ref-sandbox-1/Worlds/* /home/luis/.cache/ref-sandbox-1/Players/* \
  > reports/projectile-abi25/kill-audit/saves-before.sha256
```

Expect 434 of 434 tests passing and a server build with zero errors. Anything else: stop and report.

### Step 1: reproduce both failures

```bash
PROJECTILE_AI_ONLY=1 PROJECTILE_SHADOW=1 ./tools/run-oracle-server.sh Kingdom_of_Hoodlums \
  reports/projectile-abi25/kill-audit/repro-1.txt 1 2>&1 | tee reports/projectile-abi25/kill-audit/repro-1.log
grep -E "MISMATCH|PROJECTILE-CRITERION" reports/projectile-abi25/kill-audit/repro-1.log
```

`PROJECTILE_AI_ONLY=1` is required: without it, `Fail` prints only the first mismatch. Expected: mismatches
for `style-73-anchored-portal` (`active`, offset 75) and `style-85-beam` (`alpha`, offset 123), and
`result=FAIL`. If the list differs (more, fewer, other fields), record the actual list and stop.

### Step 2: name the fields

Map offsets 75 and 123 to field names from the `NativeProjectileRecord` layout (sequential layout; count
field sizes, and check for `StructLayout`/`Pack` attributes). Cross-check against the Rust `ProjectileRecord`
`repr(C)` layout. Write down: offset → field name, for both records.

### Step 3: diagnose each failure separately

For each of 73 and 85:

1. Get the style's pristine line range from the census (`python3 -I tools/audit-projectile-ai.py --help`, or
   the census report under `reports/projectile-abi25/`).
2. Read the fixture setup and confirm it reaches the kill path its name implies (rule 6).
3. Trace, in pristine, what `Kill()` does to the differing fields for this type (e.g. `active` cleared, alpha
   written on death, a field written *before* the kill call in the AI body).
4. Trace the Rust arm: what record it hands back at the kill command, and what the C# handler does with
   `state.Record` before calling `projectile.Kill()` (`Apply` of the staged record, then `Pack`).
5. Classify the cause as exactly one of:
   - **(a) Rust bug:** the native arm writes a wrong value, or misses a write that precedes the kill.
   - **(b) Handler bug:** the native-copy path itself loses or overwrites the field (would affect every style,
     so check style 2, 3 and 5 kill fixtures still pass).
   - **(c) Fixture bug:** the case does not test what it claims.
   - **(d) Other:** describe it.

Record evidence (pristine line numbers, Rust function and line, values seen on each side) before editing.

### Step 4: fix (only cause a or c, and only when the fix is unambiguous)

- **(a):** fix the Rust arm to follow pristine source order. Add a Rust unit test that fails before the fix
  and passes after.
- **(c):** correct the fixture so it tests what its name says. Do not weaken it. If the corrected fixture then
  passes, you still need step 5.
- **(b) or (d):** do not fix. Stop and report with your evidence; a handler change touches every style.

Rebuild cdylib and server (rule 3), re-run step 1. Expect zero mismatches from both fixtures.

### Step 5: controls

For each fixed field, one mutation control: deliberately break the value in the Rust arm (e.g. skip the write
or change the constant), rebuild, re-run step 1, confirm the fixture now **fails** on that field, then restore.
A restore is complete only when `git diff` of the file shows the mutation gone **and** the library and server
are rebuilt from it with the build output quoted. If a control passes, explain which of the three meanings
(rule 4) applies.

### Step 6: extend the audit to the shadow and live arms

The audit covered AI-only fixtures. Now check kills reached through the shadow and live arms:

1. Find every place in `ProjectileBridge.cs` where a kill result is compared or substituted outside the
   AI-only laboratory: grep `command.Kind==2`, `Kill()`, `HasProjectileDelta`, `killUnsupported`, and any
   branch that assigns a managed record into a native/result record. List each with its line and whether it
   can agree by construction (the same defect shape as the removed whitelist).
2. Do **not** fix what you find here. Report the list.
3. Run the guarded arms as regression evidence (each 600 ticks, compare against `oracle/mybase.txt`):

```bash
for arm in default shadow live; do
  case $arm in default) env=;; shadow) env=PROJECTILE_SHADOW=1;; live) env=RUST_LIVE=1;; esac
  env PROJECTILE_LAB_GUARD=1 $env ./tools/run-oracle-server.sh Kingdom_of_Hoodlums \
    reports/projectile-abi25/kill-audit/arm-$arm.txt 600 2>&1 | tee reports/projectile-abi25/kill-audit/arm-$arm.log
  sha256sum reports/projectile-abi25/kill-audit/arm-$arm.txt
done
sha256sum oracle/mybase.txt   # expect 54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71
grep -lE "unexpectedly unsupported|Exception|FATAL" reports/projectile-abi25/kill-audit/arm-*.log
```

Each arm must be byte-identical to `oracle/mybase.txt`. Note the `killUnsupported` counter per arm (CP150
shadow value: 8; after P25-AI-002: 10) and explain any change.

### Step 7: final checks

```bash
cd rust && cargo test -p terraria_rs 2>&1 | tail -5; cd ..        # 434 + any new tests, all green
sha256sum /home/luis/.cache/ref-sandbox-1/Worlds/* /home/luis/.cache/ref-sandbox-1/Players/* \
  | diff - reports/projectile-abi25/kill-audit/saves-before.sha256 && echo saves-unchanged
pgrep -a TerrariaServer || echo no-server-left
git status --short
```

### Step 8: write it down

- `LOG.md`: one new entry, in the existing style: what was found, cause class per style, fix, controls and
  their outcomes, arm hashes, the shadow/live site list, and limitations.
- `plans/48-projectile-ai-dispatch.md`, section "Kill-handler audit and default": append the outcome.
- `STEPS.md`, "Active Projectile ABI-25 status": replace "are being re-run" with the actual result, and state
  whether the open finding is closed or what still keeps it open (the shadow/live list, any (b)/(d) cause).
- Do not edit the admission of 73 or 85 anywhere.

## Report back

End with a short report containing:

1. Repro result (step 1) and the offset → field mapping.
2. Cause class and evidence for 73 and for 85.
3. What was changed (files, functions), and the new tests.
4. Controls: each mutation, whether it failed as expected, and the restore proof.
5. Shadow/live audit site list.
6. Arm hashes, saves check, test count, leftover processes.
7. Anything you stopped on, and the decisions left for the user (at minimum: the admission of 73 and 85).
