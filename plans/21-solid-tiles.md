# Native `SolidTiles` and `SolidFullTiles`

## Boundary

ABI 5 moves the two integer-region `Collision.SolidTiles` readers and `Collision.SolidFullTiles` to Rust.
C# continues to own `Main.tile`; all native reads use the already verified write-through tile mirror and
immutable solid-rule tables. `SolidTilesVersatile` and the `Vector2` overloads remain coordinate adapters.

The implementation preserves inclusive bounds, reversed empty ranges, null cells, world-edge rejection,
active and actuated state, solid-top frame rules, half bricks, slopes, full blocks, float-to-tile conversion
and clamping. An invalid native rule index fails the native call so the bridge can retain the C# result.

## Wiring

- `trs_solid_tiles` handles base and optional-top integer regions.
- `trs_solid_full_tiles` handles position/size regions containing only complete ordinary solid blocks.
- Shadow mode compares each call with the preserved C# body.
- `RUST_LIVE=1` returns Rust only after a successful native call.
- Base, top-surface and full-tile calls have independent counters and first-mismatch records.
- Rewriter mode `solid-tiles` is idempotent and rejects partial bridge/reference transformations.

## Evidence

- 96 Rust release tests pass.
- Server and client builds have zero errors (697/698 pre-existing warnings).
- The deterministic server sweep made 8 base, 5 top-surface and 10 full-tile calls, all matching.
- Default, shadow and Rust-live 600-tick traces are byte-identical to `oracle/mybase.txt`.
- The two-pass liquid demonstration passes with 17,990 liquid calls per arm and unchanged phase state.
- Sandbox and normal-save hashes remain unchanged.

The nonzero reader coverage comes from the deterministic in-engine sweep. The ordinary 600-tick server run
and the isolated liquid demonstration made zero natural calls to these readers, so they are regression checks,
not representative call-mix evidence.

## Next slice

`EmptyTile` was completed in `plans/23-empty-tile.md`. `Collision.IsWorldPointSolid` is next. Rendering,
SDL3, threading, WebAssembly, schedulers and entity ownership remain out of scope.
