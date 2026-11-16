# Plan: replacement #3 — NPC knockback

> For an agent with no prior context. Paths are relative to
> `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Read `README.md`, then `LOG.md`'s Step 3/E and 3/F entries, then `csharp/WIRING.md`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Context

Two functions are migrated and verified. This is the third, and it is **deliberately out of the
numbered order in `STEPS.md`**: that table orders by safety, which was the right axis when
everything was equally reachable, but replacement #2 showed that coverage is the binding constraint.
`Main.DamageVar` (STEPS' #3) applies damage variance on the *attacker's* side, and with no players
and no projectiles it is almost certainly never called — the same dead end as #2. Knockback is
driven by `StrikeNPC`, which the oracle's activity schedule calls every 20 ticks from tick 120, so
it should have genuine in-situ coverage.

"Should" is the operative word. **Step 1 below establishes it as fact before any code is written.**

## This one is bigger, and the shape is different

The previous two were four-line pure functions. This is not:

- The block is roughly sixty lines with a dozen branches (`server/Terraria/NPC.cs:82381` onward,
  inside `StrikeNPC_Inner` at `:82228`).
- It **reads instance and global state** — the NPC's velocity, `knockBackResist`, `lifeMax`,
  `onFire2`, `noGravity`, and `Main.expertMode`.
- It **writes** the NPC's velocity, rather than returning a value.

So it is not a Step 3 unit as it stands. Making it one is the actual work: extract the *computation*
of the new velocity, pass every input explicitly, return the result, and leave C# to apply it. The
engine's `npc_knockback` (`../terraria-port/engine/crates/sim/src/projectiles.rs:484`) already has
that shape — nine scalar arguments, one `[f32; 2]` return — and is trace-verified, so it is a strong
reference for the signature. **It is a reference, not a source of truth**: the engine is a
reimplementation with accepted deviations, so verify every branch against the decompile rather than
transcribing the Rust.

## Step 1 — prove coverage before writing anything

1. Change one constant in the C# knockback block. The crit multiplier is a good target: it is a
   single literal on a branch the schedule exercises, since the activity script crits every 40
   ticks.
2. `tools/build-server.sh`, then
   `tools/run-oracle-server.sh Kingdom_of_Hoodlums oracle/probe.txt 600`.
3. Compare against a clean baseline with
   `python3 ../terraria-port/engine/tools/trace_compare.py <base> oracle/probe.txt --ref-prefix ORACLE --eng-prefix ORACLE`.
4. Revert.

**Expect a mismatch at or shortly after tick 120.** If there is none, stop and say so — knockback is
not reachable either, and the right response is to extend the activity schedule (or build the
synthetic player) rather than to migrate something the gate cannot see. Record the outcome in
`LOG.md` either way.

Watch for one trap while reading: the velocity application sits behind a comparison of the hit's
damage against `lifeMax`. With the schedule's 12 damage against a 60-life NPC that branch may not
be the one taken, so the knockback you observe may come from the other path. Read which branch runs
before assuming the mutation proves what you think it proves.

## Step 2 — extract the computation

Define the boundary so that Rust is handed everything and reaches for nothing:

```
trs_npc_knockback(
    vel_x: f32, vel_y: f32,
    knockback: f32, resist: f32,
    crit: i32, damage: i32, life_max: i32,
    expert: i32, no_gravity: i32, on_fire2: i32,
    hit_direction: i32,
    out_x: *mut f32, out_y: *mut f32,
) -> i32        // status: 1 applied, 0 no knockback
```

Return a status and write the velocity through pointers, so there is no sentinel value that could
also be a legitimate result. Wrap the body in `catch_unwind` (`guard` in `lib.rs`) — unlike the
previous two, this one has enough branching to be worth guarding.

Points to get right, each verified against the decompile:

- The product `knockBack * knockBackResist` is the starting point; an early guard skips everything
  when either is non-positive.
- `onFire2` scales it.
- **Four diminishing stages**, at thresholds 8, 10, 12 and 14, each taking the excess over the
  threshold, scaling it, and adding it back. Read the scale factors from the source; do not assume
  they are equal.
- A hard cap at 16.
- The crit multiplier, applied *after* the stages.
- An expert-mode branch.
- Then the direction logic, which depends on `hitDirection` and on the NPC's current velocity sign,
  and differs again for `noGravity`.

Float rules apply throughout: `f32` where the C# uses `float`, same operation order, no `mul_add`.

## Step 3 — wire, mutate, migrate

Exactly the Step 3/E recipe:

1. `DllImport` in `csharp/server/PortDiag/Rust.cs`.
2. A wrapper that runs both, **returns the C# result** unless `RUST_LIVE=1`, compares **exactly**
   (bit equality on both components), and logs mismatches to `SHADOW_OUT` with all eleven inputs.
3. Route the C# through it, keeping the original computation intact — "disabled, not deleted".
   The natural shape is: let the C# compute its velocity into locals, call the wrapper with the
   inputs and the C# result, and assign whichever the wrapper returns.
4. **Mutate the Rust side**, confirm the shadow run reports mismatches, revert.
5. Shadow run, then `RUST_LIVE=1` run.

## Verification

1. Step 1's probe produced a real mismatch, recorded with the tick.
2. Shadow run: a **non-zero call count** and **0 mismatches**, exactly compared. State the call
   count in `LOG.md` — a clean shadow with zero calls is the failure this project keeps guarding
   against.
3. Mutating the Rust side makes the shadow run fail; reverting makes it pass.
4. `RUST_LIVE=1`: `hash` **and** `rng` identical to the baseline over 600 ticks. `rng` matters here
   more than before — `StrikeNPC_Inner` draws from `Main.rand` around this block, so a changed draw
   count would show up there first. **Treat an `rng`-only mismatch as a failure.**
5. Two live runs byte identical to each other.
6. Real saves unchanged: world `36be1e8e59558b175afd4db6303424b8`.
7. `cargo test --release` in `rust/` passes, with a unit test per branch: each diminishing stage,
   the cap, crit, expert, and the `noGravity` direction case.

## Record it

A `LOG.md` entry in the guide's format and a `STEPS.md` row. The entry must carry the Step 1
coverage result, the shadow call count and mismatch count, the mutation result, and — if any branch
turned out to be unreachable in the schedule — which one and why, because that is the next gap in
the oracle's coverage and someone will need it.

## Do not

- Do not transcribe the engine's Rust without checking each branch against the decompile.
- Do not commit anything from `server/`, `host/`, `pristine/`, `runtime/` or `oracle/`. Our own C#
  lives in `csharp/` and is compiled in from there; `csharp/WIRING.md` explains why.
- Do not widen the activity schedule to make this function reachable without saying so in `LOG.md`
  — changing the schedule changes every future baseline.
