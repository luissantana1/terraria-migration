# Plan 19: native tile shadow and first native collision reader

## Boundary

C# still owns `Main.tile[,]` and every `Tile` object. The nine data fields are properties over
packed C# backing fields. Their setters write the complete 16-byte native slot (14 bytes of Terraria
data, one presence byte, one reserved byte) for every grid index bound to that object.

Rust allocates the stable 8401×2401 buffer. The binding supports reference aliases: assigning one
`Tile` object to multiple cells mirrors every bound slot, replacement unbinds the old slot, and
`Clone()` deliberately starts unbound. Every `Tile[,]` element assignment is routed through
`TileGridBridge.Assign`; temporary arrays retain ordinary behavior because the helper checks array
identity against `Main.tile`.

This is write-through shadow, not native ownership. Getters still read C# backing fields.

## Mechanical transformation

The `tile-grid` rewriter mode:

- requires exactly `type`, `wall`, `liquid`, `sTileHeader`, `bTileHeader`,
  `bTileHeader2`, `bTileHeader3`, `frameX`, and `frameY`;
- converts those fields to write-through properties;
- hooks 377 `Tile[,]` element assignments in each decompiled tree;
- replaces the two unsafe raw-field snapshot sites with explicit packed copies;
- replaces the one `ref` type swap with an ordered temporary;
- refuses partial transformations and is a zero-edit fixed point.

The `solid-collision` mode preserves the original three-argument body as
`SolidCollisionCSharp` and inserts a shadow/live wrapper. The four-argument
`acceptTopSurfaces` overload remains C#.

## Native reader

Rust's three-argument `SolidCollision` reads the native grid directly. The immutable
`Main.tileSolid` and `Main.tileSolidTop` rule arrays are copied once. Bounds, x-major/y-minor
iteration, active/actuated/half-brick flags, strict overlap edges, early return, and float operation
order match the decompiled body.

- With neither tile-grid switch nor `RUST_LIVE`, only C# runs and no native grid is allocated.
- `TILE_GRID_SHADOW=1` or `SOLID_COLLISION_SHADOW=1` runs both and returns C#.
- `RUST_LIVE=1` runs both and returns Rust's collision result.

## Acceptance evidence

On `Kingdom_of_Hoodlums`, 600 ticks:

- 90 Rust release tests pass.
- Server/client compile with zero errors.
- Native layout assertion passes.
- The known-value sweep writes all nine fields and restores the original cell.
- Six collision cases cover full overlap, strict edge contact, both half-brick halves, an actuated
  tile, and exclusion of a solid-top tile.
- 602 tile-region comparisons and 835 collision calls report zero mismatches.
- Default, shadow, and Rust-live traces are byte-identical to `oracle/mybase.txt`.
- The sandbox and normal-save hashes are unchanged.
- The visible liquid regression rerun passed with 17,990 calls per arm and identical semantic phases after
  isolating the demo-only rounding RNG from the nondeterministic client draw stream.

Evidence is under `reports/tile-grid-shadow-20261119/`.

## Next slice

Port the four-argument `SolidCollision(..., acceptTopSurfaces)` overload. It additionally depends
on platform classification, `frameX`/`frameY`, and `WorldGen.PlatformProperTopFrame`; its rule
and frame cases need a targeted sweep before live mode.
