# Plan: replacement #2 — `Main.CalculateDamagePlayersTake`

> For an agent with no prior context. Paths are relative to
> `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Read `README.md` first, then `LOG.md`'s Step 3/E entry — this replacement follows the same
> recipe and only differs where noted.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Context

Replacement #1 (`Main.CalculateDamageNPCsTake`) is done and verified: shadow 24 calls / 0
mismatches, live run byte identical to the C# baseline. This is the next unit in `STEPS.md`'s
safety-ordered queue.

**Read this before anything else: the obvious plan does not work.**

`Main.CalculateDamagePlayersTake` (`server/Terraria/Main.cs:67671`) is called from `Player.Hurt`
(`server/Terraria/Player.cs:38606`). The headless oracle runs with **zero clients connected**, so
no player is ever hurt and **the function is never called**. Its coverage today is exactly zero.

The consequence is sharp: if you follow the Step 3/E recipe literally, the shadow run reports
**0 calls, 0 mismatches**, the live run is byte identical, every box is ticked, and *you will have
verified nothing*. A mutation test will fail to fail. Do not let a green gate on an unexercised
function count as a pass — that is the one failure mode this whole harness exists to prevent.

So this plan is mostly about **earning coverage**, and only incidentally about the port, which is
fifteen lines.

## Step 1 — prove the gap first

Before writing any Rust, prove the problem is real rather than taking this plan's word for it.

1. Change the defense factor in `CalculateDamagePlayersTake` from `0.5` to `0.45`.
2. `tools/build-server.sh`, then `tools/run-oracle-server.sh Kingdom_of_Hoodlums oracle/probe.txt 600`.
3. Compare against a clean baseline run with `tools/../../terraria-port/engine/tools/trace_compare.py`.

Expect **no mismatch at all**. Revert the change. Record the result in `LOG.md` — a measured
"this function is invisible to the oracle" is a finding worth keeping, and it is the justification
for everything below.

## Step 2 — earn coverage with an input sweep

A synthetic connected player is the proper fix and is **out of scope here** (see "Deferred"). For a
*pure* function there is a better-value alternative available now.

Add a one-shot sweep to `Oracle.cs` that calls both implementations across a grid of inputs and
compares them. Two design points that matter:

- **Run it during the settle, before tick 0.** `Oracle.Tick()` already counts settle ticks before
  `Init()`. Put the sweep at the end of `Init()`, right after `PinRandom()`. Nothing it does can
  then perturb the recorded run, which keeps the determinism and A/B guarantees intact.
- **Cover all three difficulty branches.** `masterMode` and `expertMode` are read-only properties
  derived from `Main.Difficulty` (`Main.cs:2784`, `:2786`, `:2788`), which in turn reads
  `GameMode` or the private `_gameModeDifficultyOverride`. Find the settable one, drive all three
  values, and **restore the original before the sweep returns**. Assert the restore, because
  leaving the world in Expert would silently change every later run.

Suggested grid, which is small enough to be instant and wide enough to be convincing: damage
`0..=200` step 1, defense `0..=200` step 1, times three difficulties — about 120,000 comparisons.
Log mismatches to `SHADOW_OUT` exactly as `Rust.CalculateDamageNPCsTake` does, and report the call
count in the summary.

**State honestly what this proves.** It verifies the arithmetic exhaustively over the realistic
input range. It does **not** verify that the function is wired into `Player.Hurt` correctly, because
nothing calls `Player.Hurt`. Write that sentence into `LOG.md` rather than letting "0 mismatches"
imply more than it earned.

## Step 3 — the port

`server/Terraria/Main.cs:67671`. The original computes damage minus half the defense in f64, then
**overwrites** that result for the harder difficulties: master subtracts the full defense, expert
subtracts three quarters. The result is floored at 1.0. The engine's equivalent, already
trace-verified, is `player_damage_taken` (`../terraria-port/engine/crates/sim/src/projectiles.rs:444`).

Two traps, both of which the guide's float rules exist for:

1. **The branch order is `master`, then `expert`, then the default.** Master is checked first and
   wins. Writing it as "expert or master" in the wrong order silently gives master-mode players
   expert-mode damage.
2. **The master branch is integer arithmetic.** The original subtracts the two `int` parameters and
   only then widens to `double`; the other two branches widen first and subtract in `double`. For
   the normal input range the value is identical, so a test will not catch a mistake here — but
   reproduce the original's order anyway, because that is the rule, and because `int` subtraction
   can overflow where the `double` form cannot.

Export it as `trs_calc_damage_players_take(damage: i32, defense: i32, difficulty: i32) -> f64`.
Pass the difficulty explicitly rather than reading a global: the boundary rule is that Rust never
reaches back into C# state, and a pure function with a hidden global input is not pure.

Add a unit test per branch, plus the floor and a negative-defense case, mirroring
`damage_npcs_take_matches_the_reference_arithmetic`.

## Step 4 — wire it, mutate it, then migrate it

Exactly as Step 3/E, which `LOG.md` documents in full:

1. `DllImport` in `server/Terraria/PortDiag/Rust.cs`, beside the existing two.
2. A `Rust.CalculateDamagePlayersTake(damage, defense, difficulty, csharp)` wrapper: both run, the
   **C# result is returned** unless `RUST_LIVE=1`, comparison is **exact** (`double.Equals`), and
   mismatches go to `SHADOW_OUT`.
3. Route the C# function through the wrapper, keeping its body intact — Step 7's "disabled, not
   deleted".
4. **Mutate the Rust side now** (not the C#): break one branch, confirm the sweep reports
   mismatches, revert. This is what proves the sweep is a real gate, replacing the in-situ mutation
   test that cannot work here.
5. Shadow run, then `RUST_LIVE=1` run.

## Verification

1. Step 1's probe shows the function is invisible to the state oracle. Recorded, not fixed.
2. The sweep reports its call count (~120,000) and **0 mismatches**, exactly compared.
3. Mutating the Rust side makes the sweep fail; reverting makes it pass.
4. Shadow run: `hash` and `rng` identical to the baseline over 600 ticks — the sweep must not have
   perturbed anything.
5. `RUST_LIVE=1` run: byte identical to the baseline.
6. `Main.Difficulty` is back to its original value after the sweep. Assert it.
7. The real saves are unchanged: world `36be1e8e59558b175afd4db6303424b8`.
8. `cargo test --release` in `rust/` passes.

## Deferred, and say so

**In-situ coverage needs a synthetic player**, which is its own piece of work: a connected client,
or a server-side player activated convincingly enough that `Player.Hurt` runs. Until that exists,
this function is verified as *arithmetic* and not as *integration*, and the same will be true of
every player-gated unit after it.

That makes the synthetic player the next substantial task, ahead of more pure functions — most of
what remains in the queue after `damage_var_roll`, `npc_knockback`, `scaled_stats` and
`swing_damage` is player-gated.

## Record it

A `LOG.md` entry in the guide's format, and a `STEPS.md` row. The entry must carry: the zero-coverage
finding from Step 1, the sweep's call count and mismatch count, the mutation result, and one
sentence stating plainly that integration is unverified.
