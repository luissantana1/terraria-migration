# Native `WorldGen.SolidTile*` Predicates (ABI 9)

## Boundary

Rust owns the ten coordinate-based `WorldGen.SolidTile*` decisions through one native dispatcher. The
integer methods read the write-through tile mirror and immutable solid, solid-top, platform and no-attach
tables. `Point` overloads remain C# adapters and reach Rust through the integer methods. Overloads that accept
an arbitrary `Tile` remain C# because the object may not belong to `Main.tile`.

Each predicate retains its original null, out-of-world, door, actuation, half-brick, slope and platform-frame
behavior. `WORLDGEN_SOLID_TILE_SHADOW=1` compares C# and Rust per entry point; `RUST_LIVE=1` returns Rust only
after a successful native call.

## Evidence

- 115 Rust release tests pass and both C# targets build with zero errors (697/698 existing warnings).
- The deterministic sweep made 99 calls across all ten predicates with zero mismatches and restored its tile.
- The 600-tick server made 118,672 `SolidTile`, 2,721 `SolidTile3`, 2,743 `SolidTileNoPlatforms`, and nonzero
  calls to every other predicate, all with zero mismatches.
- Default, shadow and Rust-live traces are byte-identical to each other and `oracle/mybase.txt`.
- The rewriter applied ten edits once and reports zero edits on both second passes.
- The visible regression at `reports/liquid-demo-20261119-175440/REPORT.md` passed. Its client arms naturally
  made over 240,000 `SolidTile` calls with zero mismatches; phase/scheduler states, restoration and save hashes
  all passed.

## Next slice

Migrate `Collision.CanHit`, `CanHitLine`, and their line-of-sight tile readers as the next cohesive family.
