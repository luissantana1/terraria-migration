# Native `Collision.WaterCollision`

## Ownership boundary

ABI 15 migrates `Collision.WaterCollision` to Rust. It reads liquid amount and type from the native tile
mirror and returns the adjusted velocity. C# remains the reference and Rust is authoritative only under
`RUST_LIVE=1` after a successful native call.

The implementation preserves integer-quantized surface depth, strict rectangle edges, topmost-liquid-only
surfaces, fall-through behavior, lava-walk filtering, honey/shimmer surfaces, and the intentionally unused
`fall2` argument. It does not migrate solid-tile, slope, step, or entity ownership.

## Validation

- 130 Rust release tests pass, including water/lava/honey/shimmer surfaces, shallow liquid, covered liquid,
  strict edges, fall-through, lava walking, ignored `fall2`, and invalid ABI arguments.
- Both C# targets build with zero errors (697/698 existing warnings).
- The rewriter applies once and reaches a zero-edit fixed point in both private trees.
- The restored in-engine sweep makes 11 calls with zero mismatches.
- Default, shadow, and Rust-live 600-tick traces are byte-identical to `oracle/mybase.txt`; sandbox and
  normal-save hashes are unchanged.
- The two-pass visible liquid regression passes at `reports/liquid-demo-20261120-083515/REPORT.md`, with
  identical controlled states, exact restoration, and unchanged source/normal saves. Its player remains
  outside liquid, so it makes zero natural `WaterCollision` calls; behavioral acceptance remains the
  restored 11-case in-engine sweep.

Raw server evidence is in `reports/water-collision-20261120/`. `TileCollision` and `SlopeCollision` remain
the next movement-collision batch.
