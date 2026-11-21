# Plan 18: single-threaded Liquid module

Liquid follows `UnifiedRandom` because its leveling path consumes `WorldGen.genRand`. The port keeps
the existing active queue, buffer, panic scheduling, networking and tile ownership in C# while the
per-entry liquid transition is owned by Rust. Threading is explicitly out of scope.

## Boundary

For each active entry C# packs a 7×3 region (`x-3..x+3`, `y-1..y+1`), the entry's kill/delay state,
the underworld boundary and quick-settle flags. Rust mutates an independent region and emits ordered
commands for `AddWater` and liquid interactions. Missing coordinates return `NEED_REGION` before any
input is changed; insufficient command capacity returns the required size without committing.

The packed records are `Pack=1` on C# and `repr(C, packed)` on Rust. Tiles carry liquid amount/type,
active/solid/solid-top state and `skipLiquid`. No `Tile` object crosses the ABI.

## Modes

- Default: capture pre-state, run the original `UpdateCSharp`, run Rust on the captured state, and
  compare tile amount/type/skip plus entry kill/delay. The first disagreement is logged and native
  state is never resynchronized from C#.
- `RUST_LIVE=1`: run the native transition, apply its tile result and ordered commands, and skip the
  C# reference body. The surrounding queue scheduler and panic/network lifecycle remain C#.

## Acceptance

1. Rust unit tests cover fall, water/lava/honey/shimmer identity, delays, boundary refusal and packed ABI.
2. Synthetic C# scenarios cross the real ABI for every liquid type and `NEED_REGION`.
3. A 600-tick server shadow run has exact tile and entry equality with non-zero in-world calls.
4. Shadow, Rust-live and the pre-port Tier A trace are byte-identical.
5. Client build succeeds; fixed scenes and a structured interactive liquid test remain a manual gate.
6. Rewriter modes for both modules are idempotent and reject partial/divergent transformations.

## Current limitation

The bridge compares/applies the per-entry transition. Whole-scheduler counters and queue contents are
still C# owned and are observed indirectly through the Tier A trace; moving those containers into Rust
is a later ownership phase, not part of this kickoff.
