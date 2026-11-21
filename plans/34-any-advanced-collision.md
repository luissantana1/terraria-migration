# Native Any/Advanced collision readers

## Scope

ABI 18 migrates `AnyCollision`, `AnyCollisionWithSpecificTiles`, and `AdvancedTileCollision` to Rust.
Caller-provided inclusion and ignore tables cross as byte arrays with explicit lengths. The Advanced native
probe runs before its C# reference, preserving the original null-neighbor view while C# still performs
compatibility tile-object creation. Live mode selects Rust vectors and `up`/`down` only after comparison.

## Validation

- 141 Rust release tests pass, covering filters, actuation, half bricks, solid-top rules, gravity,
  fall-through, slopes, null neighbors, invalid tables/pointers, and transactional failure outputs.
- Server/client builds have zero errors; both rewriter targets reach zero-edit second passes.
- The restored lab makes 7 Any, 8 filtered Any, and 11 Advanced calls with zero mismatches, covering all
  directions and restoring tiles, null references, and collision flags.
- Default, shadow, live, and `oracle/mybase.txt` traces are byte-identical; saves are unchanged.
- The visible two-pass regression passes with identical controlled states and exact restoration, but makes
  zero natural calls to these projectile/sandshark-oriented readers.

Evidence is in `reports/any-advanced-collision-20261120/` and `reports/liquid-demo-20261120-094837/`.

## Next boundary

The next collision work owns ordered host-side effects: steps, conveyors, hazards, switches, sticky tiles,
and related entity/world interactions.
