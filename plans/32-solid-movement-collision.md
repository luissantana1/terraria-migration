# Native solid movement collision

## Scope

ABI 16 migrates the shared solid-motion decision core to Rust:

- `TileCollision`
- `noSlopeCollision`
- `SlopeCollision`
- `WalkDownSlope`

C# retains tile storage and calls its preserved private bodies first in shadow mode. Rust owns the returned
vectors and the `up`, `down`, `stair`, `stairFall`, and `sloping` state in `RUST_LIVE=1` mode. Immutable
closed-door rules are copied beside the existing solid, solid-top, platform, and no-attach tables.

The coordinate/search adapters which compose these primitives remain C# in this slice. Collision methods
that invoke WorldGen, sounds, switches, hurt logic, conveyors, or entity mutation remain separate
host-service batches; this avoids hiding ordered side effects inside a nominally pure movement call.

## Validation

- 133 Rust release tests pass.
- Server and client build with zero errors.
- Both rewriter modes apply once and reach zero-edit fixed points in both private trees.
- The 600-tick server naturally performs 17,488 tile, 17,404 slope, and 4,877 walk-down calls; the restored
  laboratory adds two no-slope calls. Shadow and Rust-live runs report zero mismatches for every path.
- Shadow and Rust-live traces are byte-identical to each other and `oracle/mybase.txt`.
- Canonical sandbox and normal player/world save hashes are unchanged.

Evidence is stored under `reports/movement-collision-20261120/`.
