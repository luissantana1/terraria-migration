# Platform-aware SolidCollision

## Boundary

The four-argument `Collision.SolidCollision(..., acceptTopSurfaces)` is the second native tile-grid reader.
C# retains tile ownership and an exact preserved reference body. Shadow returns C# after comparison;
`RUST_LIVE=1` returns Rust when the native call succeeds.

ABI 4 adds `trs_tile_grid_set_platform_rules` and `trs_solid_collision_with_top`. The copied immutable inputs
are `TileID.Sets.Platforms` and `TileObjectData.PlatformFrameWidth()`. The native reader implements ordinary
solid tiles, non-platform solid-top tiles with `frameY == 0`, and platform frame quotients 0–7, 12–16 and
25–26. It retains the first overload's active, actuated, half-brick, bounds and strict-overlap behavior.

## Mechanical rewrite

`solid-collision` preserves the overload as `SolidCollisionWithTopCSharp` and inserts a bridge wrapper. The
three- and four-argument pairs are validated independently; any marker/reference mismatch is rejected. A
second pass makes zero edits in both server and host trees. `pristine/` is unchanged.

## Acceptance evidence

- 92 Rust release tests pass, including accepted/rejected platform frames and invalid native inputs.
- Server/client builds have zero errors.
- The server sweep covers six base and 12 top-surface cases with zero mismatches.
- The 600-tick shadow and Rust-live runs report 835 base calls and 12 top-surface calls, all matching C#.
- Default, shadow, live and stored baseline traces are byte-identical.
- Save hashes are unchanged.
- The isolated automatic liquid regression passes both visible arms with identical phase states.

Evidence: `reports/platform-solid-collision-20261119/` and `reports/liquid-demo-20261119-144348/`.

## Next slice

Port `Collision.SolidTiles` and `SolidFullTiles`, reusing the native grid and verified rule tables.
