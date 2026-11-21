# Plan: port `UnifiedRandom`, and make the RNG a validation input rather than a variable

> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.
> Operator decision, 2026-11-18: randomness is **not** removed from the game. It is removed as a
> *variable in the validation*. The game's behaviour must stay exactly as it is.

## Why this unit, before any module

RNG validation has been the dominant cost of this project — the drift investigation, the mechanism
hunt, 22 determinism runs, item 4 blocked on one outlier, the repeat rule. The cause is that
`Main.rand` is a **live stream shared between the two implementations**, measured only indirectly.

**The current measurement is weaker than it looks.** `Oracle.cs:717` reads `UnifiedRandom.inext` by
reflection — a position in a 56-entry ring clamped to 1–55. So it **aliases modulo 55**: two runs
differing by exactly 55 draws compare *equal*. And it reports a position, never a value. Every
"`rng` N vs M" in this log is two cursors in a ring.

Porting the generator replaces that proxy with the draw values themselves.

## The unit

`server/Terraria/Utilities/UnifiedRandom.cs`, 163 lines. State: `uint inext` and `int[56] SeedArray`.

**It is bit-exactly portable and there is no ambiguity to resolve** — checked path by path:

- `InternalSample()` — pure integer arithmetic, the Numerical Recipes subtractive generator over
  `uint` indices and `int` subtraction.
- `Sample()` — `(double)InternalSample() * 4.656612875245797E-10`: one int→double convert, one
  IEEE-754 multiply.
- `GetSampleForLargeRange()` — `((double)num + 2147483646.0) / 4294967293.0`, after a second
  `InternalSample()` whose parity flips the sign. **Note it consumes two draws.**
- `Next(int,int)` — `(int)(Sample() * (double)num) + minValue` for ranges up to `int.MaxValue`, else
  the large-range path. Truncating cast.
- `Next(int)` — `(int)(Sample() * (double)maxValue)`.

`SetSeed` does call `Math.Abs(Seed)`, with an explicit `int.MinValue -> int.MaxValue` branch before
the call. The Rust constructor must reproduce that branch exactly; a plain Rust `abs()` is not an
acceptable substitute at the minimum integer. Reproduce the constants exactly as written above.

## Shadow design — this is not a pure function, so read this twice

The previous fourteen exports were stateless. This one owns state, so the shadow has a shape the
project has not used before:

- **Rust keeps its own copy of the state** (`inext` + the 56 entries), seeded identically.
- **Every `UnifiedRandom` instance goes through the bridge**, including `Main.rand`, worldgen and
  client visual generators: C# computes its value, Rust computes its value
  from its own state, the two are compared, and **the C# value is returned** unless `RUST_LIVE=1`.
- Because the generator is deterministic and both sides see the same call sequence, they stay in
  lockstep. **Do not resync Rust from C# after a mismatch** — the first divergence is the result, and
  resyncing would hide a cascade. Report the call index, both values, and stop counting.
- **`SetSeed` must be mirrored**, or the states part company at the first reseed. `PinRandom()` seeds
  12345/12346/12347, and the RNG census found 7 guarded `Main.rand` reassignments.
- **`WorldGen.genRand` aliases `Main.rand`** (`WorldGen.cs:4362`) — one stream, not two.

**Scope: the class, not one global.** Each of the ~90 constructions gets an independent native
handle through a `ConditionalWeakTable`; no serializable field is added to the decompiled class.

## What this unit delivers beyond itself

- **A true draw count per run**, which the mod-55 cursor cannot give. Report it; it is a number this
  project has never had.
- The foundation for batch 2 (record the draw tape, replay it into both implementations) and batch 3
  (the first whole module, verified against the tape by state hash *and* draw consumption).

## Acceptance

1. **Per-call comparison over a full 600-tick run**: call count and mismatch count stated separately.
   Expect roughly 500,000 calls — the shadow report has been showing ~498,143 for the damage path
   alone, so state the real total.
2. **A sweep** over seeds × `Next()` / `Next(max)` / `Next(min,max)` / `NextDouble`, including the
   **large-range path** (`num > int.MaxValue`), which the in-situ run may never reach. Branch counts
   per path, and a case count for the two-draw consumption in `GetSampleForLargeRange`.
3. **A mutation per path** that the comparison catches, each with its count.
4. The full 600-tick trace is byte identical to `oracle/mybase.txt`. Cursor equality may remain a
   diagnostic during transition, but is not a permanent acceptance criterion: it aliases modulo 55.
5. **`RUST_LIVE=1` byte identical** — and note what this proves here that it did not for Tier 0: with
   Rust authoritative, the game is running on Rust-generated numbers, so a byte-identical trace is
   strong evidence rather than a wiring guard.
6. Idempotence of any rewriter use; `cargo test --release` green; real saves unchanged
   (`36be1e8e59558b175afd4db6303424b8`).
7. The repeat rule applies, and the harness guard means a new rng-only difference is evidence of
   something new.

## Do not

- Change any draw, any order, or any count. The behaviour must not move.
- Treat cursor equality as proof of stream equality; only per-operation value comparison and the
  full trace carry that claim.
- Exclude the other ~89 generators; they are part of the class port.
- Commit.

## Report back

Call count and mismatch count, the true draw count per run, sweep branch counts including the
large-range path, mutation results, both byte-identical results, and whether the cursor and the value
comparison ever disagreed.
