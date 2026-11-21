# Native liquid-contact collision readers

## Ownership boundary

ABI 14 migrates the five core readers `DrownCollision`, `WetCollision`, `LavaCollision`,
`GetWaterLine(int, int, out float)`, and `GetWaterLineIterate(int, int, out float)`. Point overloads
remain C# adapters. Rust reads the native tile mirror and returns the complete decision, including the
`Collision.honey` and `Collision.shimmer` outputs from `WetCollision`.

C# remains the tile-object storage host. For the two water-line readers, Rust evaluates the original mirror
before the private C# reference creates missing tile objects. C# still performs those compatibility writes;
the returned boolean and height are Rust-authoritative only under `RUST_LIVE=1` after a successful call.

`WaterCollision` is not part of this slice because it changes movement. It belongs with `TileCollision`,
`SlopeCollision`, and the other movement readers.

## Validation

- 127 Rust release tests pass, including all liquid kinds, strict edges, slope-over-liquid behavior,
  drowning filters, water-line priority, iterative scanning, world margins, and invalid ABI arguments.
- Server and client builds have zero errors (697/698 existing warnings).
- The rewriter applies five transformations once and reaches a zero-edit fixed point in both private trees.
- The restored server laboratory makes 5 wet, 3 lava, 6 drowning, 3 water-line, and 1 iterative call with
  zero mismatches.
- Each 600-tick shadow/live server run makes 12,691 wet, 12,665 lava, and 2,614 drowning calls with zero
  mismatches. Water-line coverage is supplied by the targeted laboratory.
- Default, shadow, and Rust-live traces are byte-identical to `oracle/mybase.txt`; sandbox and normal-save
  hashes are unchanged.
- The visible regression passes at `reports/liquid-demo-20261120-082345/REPORT.md`; both arms exercise
  thousands of wet, lava, and drowning calls with zero mismatches and restore the disposable world exactly.

Raw evidence is stored in `reports/liquid-contact-20261120/`.
