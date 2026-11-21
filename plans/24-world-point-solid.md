# Native `Collision.IsWorldPointSolid` (ABI 8)

## Boundary

Rust owns the complete `Collision.IsWorldPointSolid(Vector2, bool)` decision. It converts the world point
to tile coordinates, enforces the one-tile world margin, reads the native tile mirror, applies the immutable
solid/platform rules, and evaluates full-block, half-brick and slope geometry. C# retains tile storage and a
private reference body. Rust is authoritative only under `RUST_LIVE=1`.

`WORLD_POINT_SOLID_SHADOW=1` enables the native mirror and per-call comparison. Invalid native arguments
return an error without writing the result; the bridge then keeps the C# result authoritative.

## Evidence

- 111 Rust release tests pass, including every slope direction, platform filtering, type 380, world margins,
  float-to-tile boundaries and invalid ABI inputs.
- Server and client build with zero errors (697/698 existing warnings).
- The deterministic server sweep made 25 restored block/platform/boundary calls with zero mismatches.
- Default, shadow and Rust-live 600-tick traces are byte-identical to each other and `oracle/mybase.txt`.
- Both private trees report zero edits on the second `world-point-solid` rewriter pass.
- The visible liquid regression at `reports/liquid-demo-20261119-173617/REPORT.md` passed with identical phase
  and scheduler traces, exact restoration, and unchanged sandbox and normal saves.

Two pre-acceptance failures remain recorded: `reports/run-server-319226.log` caught an unrepresentable
`+15.999f` oracle probe at large world coordinates, and `reports/run-server-320950.log` caught a native
rule-length validation error when `TileID.Count` equaled the array length. Both were corrected and covered.

## Next slice

Migrate the coordinate-based `WorldGen.SolidTile*` predicates using the same native mirror and rule tables.
