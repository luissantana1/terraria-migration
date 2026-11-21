# Native collision composition and search helpers

## Scope

ABI 17 migrates `BuildTileContacts`, `TileCollisionInStepsOf16`, `TryChangingSizeFromBottomCenter`,
`IsClearSpotTest`, `FindCollisionTile`, and `FindCollisionDirection` to Rust. The implementations call the
ABI 16 tile and slope collision cores directly. Ordered contacts and points use packed output arrays with a
required-capacity retry contract; insufficient capacity writes no entries and commits no returned flags.

C# retains lists, rectangles, tile storage, and public managed identities. Private C# references execute
independently and their nested calls target `TileCollisionCSharp`, `SlopeCollisionCSharp`, and
`TileCollisionInStepsOf16CSharp`. `RUST_LIVE=1` selects Rust results and final shared collision flags only
after a successful native call.

## Validation

- 137 Rust release tests pass, including packed layouts, capacity rollback, all contact sides, stepping
  boundaries, resize success/failure, clear/search flags, segmentation, and direction priority.
- Server and client compile with zero errors (697/698 existing warnings).
- The rewrite applies all six bodies atomically and produces zero edits on second server/client passes.
- The restored lab makes 7/3/3/2/4/1 calls and covers all six contact sides and four search directions.
- Final shadow and live runs make 7,761/3/3/1,200/32/1 calls with zero mismatches.
- Default, shadow, live, and `oracle/mybase.txt` traces are byte-identical; saves are unchanged.
- The visible two-pass liquid/native-grid regression has identical controlled states, exact restoration,
  and unchanged source/normal saves.

Evidence is in `reports/collision-search-20261120/` and `reports/liquid-demo-20261120-091948/`. The visible
demo naturally covers clear-spot and one tile search; the other helpers explicitly rely on the restored lab.

## Next boundary

`AnyCollision`, `AnyCollisionWithSpecificTiles`, and `AdvancedTileCollision` are next. Steps, conveyors,
hazards, switches, sticky tiles, and lasers remain later ordered host-service batches.
