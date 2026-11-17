# Plan: replacement #4 — `Main.DamageVar`

> For an agent with no prior context. Paths are relative to
> `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Read `README.md`, then `LOG.md`'s Step 3/E, 3/F and 3/G entries, then `csharp/WIRING.md`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Context

`Main.DamageVar` (`server/Terraria/Main.cs:67617`) applies random variance to a damage figure. It
was probed in Step 4 and found **unreachable**, so it was shelved rather than ported — correctly,
at the time. The synthetic player changed that: a player owns projectiles, so the function is now
reached through `Projectile.Damage_PVE_Inner`, measured at **2 calls** per run with a roll-constant
change diverging the state at tick 114.

Two calls is thin. It proves the wiring and almost nothing about the input range, which is the same
shape as knockback's single branch — so the same two-instrument answer applies: the in-situ calls
prove integration, a sweep proves arithmetic, and neither substitutes for the other.

## The thing that makes this one different: it draws from `Main.rand`

Every replacement so far has been pure. This one is not, and that is the whole risk.

The function makes **between one and three** `rand` calls depending on `luck`: always one
`rand.Next(-15, 16)`; when luck is positive, a `rand.NextFloat()` and possibly a second
`rand.Next(-15, 16)`; when negative, the mirror of that. The number of draws is therefore
data-dependent.

`WorldGen.genRand` is an alias for `Main.rand`, so this is the one global stream the whole game
shares. **If the extraction changes how many numbers are drawn, or in what order, everything
downstream desynchronises** — not just damage. That is the governing rule in `README.md` and this
is the first unit where it actually bites.

So: **C# keeps every `rand` call and all the control flow around them.** Rust receives values that
have already been drawn. Do not be tempted to move the luck logic across "while you are in there".

## The extraction

Replace only the two pure fragments, leaving the draws, the comparisons and the
`DebugOptions.NoDamageVar` early return exactly where they are:

```
trs_damage_var_scale(dmg: f32, k: i32) -> f32    // dmg * (1 + k * 0.01), in f32
trs_damage_var_round(num: f32) -> i32            // the final rounding
```

Two exports rather than one, because the luck path compares the **unrounded** candidates before
choosing between them. Rounding early would change results, and a single combined export would
force that mistake.

### The rounding trap

The original rounds with .NET's `Math.Round`, which is **banker's rounding — ties go to even**, not
half-away-from-zero. Rust's `f32::round()` rounds half away from zero and is the wrong function
here; use `round_ties_even()`. A test at `x.5` is mandatory: without one this difference is
invisible, because it only shows on exact ties.

Note also that `Math.Round` has no `float` overload, so the `float` is widened to `double` and
rounded there. An `f32` widens exactly, and a value that is exactly a tie stays exactly a tie, so
rounding in `f32` gives the same answer — but say so in a comment rather than leaving it to be
rediscovered.

### On the engine donor

`damage_var_roll` (`../terraria-port/engine/crates/sim/src/projectiles.rs:437`) has the right
rounding — it uses `round_ties_even` — which is a useful confirmation. But it is a **partial**
reference: it takes `u16` and returns `u16` where the original takes `float` and returns `int`, and
it has no luck path at all. Follow the C# types, not the engine's.

## Steps

1. **Coverage probe first**, as always. Change the `0.01` roll constant, rebuild, run 600 ticks,
   compare, revert. Expect divergence around tick 114. Record it.
   Choose the change so downstream rounding cannot swallow it — `LOG.md`'s rule "a mutation test is
   only as strong as its inputs" exists because a damage mutant was once invisible at defense 10.
2. The two Rust exports, with unit tests: the full `k` range -15..=15, a tie at `x.5` for the
   rounding, zero and large damages, and negative `k`.
3. `DllImport`s and a shadow wrapper per export in `csharp/server/PortDiag/Rust.cs`, comparing
   **exactly**, returning the C# result unless `RUST_LIVE=1`.
4. Route the C# through them, leaving the draws and control flow untouched.
5. **A sweep**, in `Oracle.Init()` after the existing ones, before tick 0: `k` over -15..=15 and a
   damage range covering small integers, large values and fractional damages, plus ties. Report its
   call count.
6. Mutate the Rust, confirm both the in-situ run and the sweep catch it, revert.

## Verification

1. Coverage probe diverges, with the tick recorded.
2. Shadow: non-zero call count for **both** exports — state them separately, since one could be
   wired and the other not — and 0 mismatches.
3. Sweep: call count stated, 0 mismatches, and the recorded run byte identical to the baseline so
   the sweep is free.
4. `RUST_LIVE=1`: `hash` **and** `rng` identical to the baseline over 600 ticks. **`rng` is the
   acceptance criterion for this unit, not a footnote** — it is the only thing that proves the draw
   count did not change. An `rng`-only mismatch means the extraction moved a draw and must be
   rejected outright.
5. Two live runs byte identical.
6. `cargo test --release` passes, including the tie test.
7. Real saves unchanged: world `36be1e8e59558b175afd4db6303424b8`.

## Record it

A `LOG.md` entry and a `STEPS.md` row. State the in-situ call count (expected 2 — say so plainly
rather than letting a small number look like a thorough one), the sweep count, and confirmation
that `rng` matched. If the luck branches turn out to be unreached in situ — they almost certainly
are, since a scripted player has no luck — say which, because that is the next coverage gap.

## Do not

- Do not move any `rand` call into Rust, or change their order, or make one conditional on a Rust
  result.
- Do not use `f32::round()`.
- Do not take the engine donor's `u16` signature.
- Do not commit anything from `server/`, `host/`, `pristine/`, `runtime/` or `oracle/`.
