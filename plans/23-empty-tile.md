# Native `Collision.EmptyTile` (ABI 7)

## Boundary

Rust owns the complete `Collision.EmptyTile(int, int, bool)` decision. The tile is read from the
write-through native grid; C# passes packed projections of all 255 players and `Main.maxNPCs` NPCs,
including the flags Rust uses to filter inactive, dead and ghost occupants. C# retains entity and tile
storage and the preserved private reference body.

The packed player and NPC records are 20 bytes. Rust reproduces C# integer position truncation, wrapping
rectangle edges and strict `Rectangle.Intersects` contact. An active tile blocks even when actuated unless
`ignoreTiles` is true. Invalid native input returns an error and leaves the C# result authoritative.

## Evidence

- 107 Rust release tests pass.
- Server and client build with zero errors (697/698 existing warnings).
- The deterministic sweep made 12 tile/player/NPC calls and restored every touched field.
- The ordinary 600-tick path added 27 natural calls, for 39 total with zero mismatches in shadow and live.
- Default, shadow and Rust-live traces are byte-identical to each other and `oracle/mybase.txt`.
- The `empty-tile` rewriter is a zero-edit fixed point in both private trees.
- The visible liquid regression passed at `reports/liquid-demo-20261119-171742/REPORT.md`; phase and scheduler
  traces match, restoration passed, and source sandbox plus normal save hashes are unchanged.

## Next slice

Migrate `Collision.IsWorldPointSolid`; coordinate-based `WorldGen.SolidTile*` predicates follow after it.
