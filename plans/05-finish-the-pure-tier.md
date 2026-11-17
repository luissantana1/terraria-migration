# Plan: finish the pure tier, and pay off the measurement debts

> For an agent with no prior context. Paths are relative to
> `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Read `README.md`, then `LOG.md` end to end (it is long but it is the project), then
> `csharp/WIRING.md`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Context

Four functions are migrated and verified: `CalculateDamageNPCsTake`, `CalculateDamagePlayersTake`,
the `StrikeNPC_Inner` knockback block, and `DamageVar`'s core. The oracle is deterministic, made
sensitive by a scripted activity schedule, and mutation-tested. A synthetic player exists. The
client arm was wired to the bridge yesterday and the operator **played the game** with Rust
computing damage, hit an enemy and took a hit, with zero mismatches over 3,029 ticks.

This batch finishes the pure tier and pays off three measurement debts. It is deliberately the
last cheap batch: after it, essentially nothing pure remains, and the next step is the guide's
Steps 4 and 5 — systems that own state — which is a different kind of work.

**Working rhythm, set by the operator:** iterate on the **headless server**, which is fast. The
in-game play-test is a **periodic gate**, not a per-function check. This batch ends with one.

## Standing rules, which apply to every item below

These are not boilerplate; each was learned by getting it wrong. `LOG.md` has the incidents.

1. **Coverage probe before any port.** Mutate the C#, run, confirm the gate sees it, revert. If it
   does not, stop and report — do not port something the oracle cannot observe.
2. **A surviving mutation is not evidence of unreachable code.** It may be swallowed downstream.
   Choose inputs where the mutated and correct values differ after every rounding, and require a
   second line of evidence (a direct counter, a larger change) before reading a survival as
   "unreachable".
3. **A passing test needs inputs that could have failed it.** The `DamageVar` round export passed
   the shadow check, the in-situ check *and* a byte-identical live run while being wrong; only a
   sweep with deliberate ties caught it. In-situ coverage proves integration; a sweep proves
   arithmetic; neither substitutes for the other.
4. **State call counts, always.** A clean shadow run with zero calls proves nothing.
5. **`rng` is an acceptance criterion, not a footnote**, wherever a draw is nearby.
6. **Never read a build result through `| tail -n`.** Grep for `csc exit` or check the exit code; a
   pipeline hides every failure but the last stage's. This hid a broken client build for hours.
7. Never commit from `server/`, `host/`, `pristine/`, `runtime/`, `oracle/`. Our C# lives in
   `csharp/` and is compiled in from there.
8. Reference runs use `-savedirectory /home/luis/.cache/ref-sandbox-1`. **Never `pkill -f`.**

## The work, in this order

### 1. `ReportShadow` on process exit (small)

`Rust.ReportShadow()` runs only on the oracle's clean exit path, when `ORACLE_TICKS` is satisfied.
A person closing the window skips it, so a human-played session loses its per-function call counts —
exactly what happened in the play-test, where success had to be inferred from an empty shadow file.

Hook it to process exit as well (`AppDomain.CurrentDomain.ProcessExit`, or `Main_Exiting`, whichever
is reliable in both arms). **Acceptance:** start the client, play briefly, close the window, and see
the counts printed.

### 2. Wire knockback and `DamageVar` into the client (small)

Only two of the four replacements are in the client arm, so a play-test exercises half the work.
`csharp/WIRING.md` records the server's call sites precisely; mirror them into `host/Terraria/`.
Knockback needs the `ApplyKnockback` extraction, which is the larger of the two.

**Also port `SyntheticPlayer.cs` into the client arm.** `csharp/client/PortDiag/` has only
`Oracle.cs` and `Rust.cs`, so nothing in a client run deals or takes damage by itself and the
wiring cannot be proved without a person playing. With the scripted player present, the client can
demonstrate all four replacements being called before a human ever touches it — which is the point:
the operator's play-test should **confirm** the work, not be the first test of it.

**Acceptance:** client builds; `[RUST] bridge up` printed; `libterraria_rs.so` mapped `r-xp` in the
running process (check `/proc/<pid>/maps`, not the C# side's claim); and a scripted client run
reports **non-zero call counts for all four replacements**, separately stated, with zero
mismatches. Only then is it ready to hand over.

**Acceptance:** client builds, `[RUST] bridge up` appears, `libterraria_rs.so` is mapped `r-xp` in
the running process, and a short scripted run shows non-zero call counts for all four.

### 3. `NPC.ScaleStats` — the last pure unit that is probably reachable

Expected to be covered now, because the synthetic player turns enemy spawning on (NPC count goes
from 2 to 8 by tick 31). **That is a prediction; the probe decides it.** Donor is `scaled_stats` +
`sample_curve` (`../terraria-port/engine/crates/sim/src/npcs.rs:588`, `:557`) — a reference for
shape, not a source of truth; verify each branch against the decompile.

Watch for: it reads a rule table, so decide explicitly what crosses the boundary and keep the table
lookup in C# if it cannot be passed as scalars. And it is likely to involve the XNA curve sampler,
which is worth a sweep over its interpolation range.

### 4. `DamageVar`'s luck branches (small)

Unreached because the scripted player has no luck. Give the synthetic player a luck value and
confirm the branches are hit. Note that luck changes the **number of `rand` draws**, so rule 5
applies with force: `rng` must still match.

**Say so in `LOG.md` if this changes the recorded baseline**, and treat it as a deliberate change in
its own commit rather than drifting into it.

### 5. `swing_damage` — blocked, and the blocker is the work

Needs a pick swinging at tiles. The synthetic player takes scripted damage but presses no keys, so
this needs **scripted player input** first: a swing, aimed at a tile, on a fixed cadence.

Do the input mechanism as its own piece with its own acceptance (a tile actually breaks, visible in
the tile sub-hash), then the port. If the input work turns out larger than it looks, **stop and
report rather than pressing on** — it may deserve its own plan.

### 6. Hand back for the in-game gate

When 1–5 are done, say so and stop. The operator play-tests all four — now six — replacements in a
real game. Do not treat your own scripted run as a substitute for that.

## Verification, per unit

Unchanged from the last three: coverage probe recorded with its tick; shadow call count **and**
mismatch count stated separately per export; a mutation that the gate catches, and for anything with
unreached branches, a sweep plus a mutation per branch; `RUST_LIVE=1` byte identical including
`rng`; two live runs identical; `cargo test --release` green; real saves unchanged
(`36be1e8e59558b175afd4db6303424b8`).

## Report back

When the batch is done, **send a message back** with, per unit: the coverage probe result and tick,
call counts per export, mismatch counts, the mutation results, and whether `rng` matched. Name
anything you could not reach and why. The work will be independently re-run and verified before it
is committed, so numbers that do not reproduce will be found — say plainly if something is uncertain
rather than presenting it as settled.
