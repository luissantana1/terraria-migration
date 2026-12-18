# Plan 72, 10a.4: tree tops, branches, palm tops and cage lids (world draw)

Date: 2026-12-18. Scope: the world-draw part of the 7g2 TileShader T family (plan 67 open items; plan 72-10a4-shaders
item d). The side block, `trs_client`, `csharp/common` and `plans/72-step-10-native-client-and-gameplay.md` were not touched.

## 10a.4 trees status

**Built:** `cargo build --release --workspace --offline` finished with 0 errors (the warnings are the existing ones);
`cargo build -p trs_client` 0 errors; `cargo test -p trs_world` 235 passed (36 in `draw::`, 11 of them new).

### Files
- `rust/crates/trs_world/src/draw/trees.rs` (new): `draw_trees(world, env, area, out)` appends `TreeDraw` records
  (tex, src, world-pixel position, rotation, origin, colour, paint). Foliage lookups (`GetCommonTreeFoliageData`,
  `GetGemTreeFoliageData`, `GetVanityTreeFoliageData`, `GetAshTreeFoliageData`, `GetHollowTreeFoliageStyle`), `GetWindCycle`,
  `GetTreeFrame`, the top, left and right branch draws, glow masks 316/317 for ash (634), and the palm top (323).
- `draw/tiles.rs`: the critter cage lid (`Tex::CageTop`) in the tile path, after the cage body (TileDrawing 1687-1700);
  `is_drawn` factored out of `draw_single_tile` (the tree special queues on the same test).
- `draw/paint.rs`: `foliage_paint(paint, index, style)` (`GetTreeFoliageSettings`) and `cage_top_paint(paint)`.
- `draw/mod.rs`: `Tex::TreeTop`, `Tex::TreeBranch`, `Tex::CageTop` (keys `Images/Tree_Tops_n`, `Tree_Branches_n`,
  `CageTop_n`); `pub mod trees`, re-export `draw_trees`, `TreeDraw`.
- `draw/tile_data.rs`: `DrawAnim` gains `tree_wind_counter` (0), `tiles_sway_in_wind` (true), `hallow_bg` (0).
- `lib.rs` / `wld.rs`: `HeaderBg::tree_tops: [i32; 13]`, the `TreeTopsInfo` variations that the header already walked and
  discarded (`rest_of_world_flags`, file version 323 and later).

### Ported
- Tree tops (frame X 22) for the common (5), gem (583-589), vanity (596, 616) and ash (634) trees: style, frame (GetTreeFrame
  and the hollow and common frame offsets), texture size, `src`, origin, position, sway rotation and offset, colour.
- Branches on frame X 44 (right) and 66 (left): same, with the branch sizes and origins.
- Palm tops (tile 323, frame X 88-132): biome row, the 114-pixel variant (biomes 4-7), the frame column, position.
- Paint: each top and branch takes its `GetTreeFoliageSettings(index, style)` pass; the cage lid takes the cage-top pass.
- Cage lid (critter cage style lid, body moved 8 px down): lid source X mod 108 for style 0, lid 2 px above the tile.
- Queue rule: a tree queues only when the tile is drawn (visible, lit or glowing) and frame Y >= 198 / frame X >= 22
  (palm: frame X 88-132), as `CacheSpecialDraws_Part1`.

### Left out (and why)
- `EmitTreeLeaves` (leaf particles): presentation, not world draw.
- The mushroom tree's `Lighting.AddLight` (style 14, `Main.mouseTextColor` term): a light-map source, not a draw; the
  light part belongs to step 6's light sources.
- Camera: records are world pixels (vanilla's screen position with the camera removed).
- Draw order: records come in tile order (y, then x). Vanilla's queue has its own loop order; trees rarely overlap.
- Client wiring: `trs_client/src/world_view.rs` is not changed (off limits for this run). `draw_tiles` already emits the cage
  lid through `DrawCmd`. `draw_trees` is not called and `TreeDraw` is not mapped to sprites (rotation and origin needed):
  the client agent must add that.
- Old files: `TreeTopsInfo` is only read for file version 323 and later (`rest_of_world_flags`). Older worlds keep
  `tree_tops` at zero, so their tops take forest variation 0 until the reader covers versions 211-322.

### Inputs needed (and their defaults)
- `header_bg.tree_x` (3) and `header_bg.tree_tops` (13): from the file (see above; zeros for files before 323).
- `world_surface` and `remix_world` (`DrawAnim`, false): from the world; the sway is 0 below the surface.
- `DrawEnv::wind_for_visuals`: the client's `Main.WindForVisuals`; 0 by default.
- `DrawAnim::tree_wind_counter`: vanilla's `TileDrawing._treeWindCounter`, advanced per frame by the update
  (`Update`: `+= 1/240 + |wind| term`). Not driven by the port yet: 0. Owed: the update must drive it, or the sway phase
  stays frozen.
- `DrawAnim::tiles_sway_in_wind` (true: `Main.SettingsEnabled_TilesSwayInWind`).
- `DrawAnim::hallow_bg` (0): `WorldGen.hallowBG`. Caller should take `header_bg.set_bg[4]` when present (the `setBG(4, style)`
  byte); 0 gives hollow style 3, 4 gives 19, 2 and 3 give 20.

### Tests (trs_world, hand-built grids, values computed by hand from the vanilla lines)
- `a_forest_top_draws_at_its_tile_with_no_sway_above_the_surface`: src (0,0,80,80), position (168,336), origin (40,80).
- `the_sway_follows_get_wind_cycle`: cos(5)*0.5 + 0.5 cycle, position and rotation 0.08 * cycle; sway option off.
- `the_style_follows_the_tree_top_variation_of_its_column`: variation 5 -> style 10, 2 -> 7, column past treeX[2].
- `branches_draw_on_their_side_with_their_own_origin`: branch 44 at (176,332), 66 at (160,338), origins.
- `a_tree_frame_220_takes_the_second_row_of_tops`: src x 82.
- `a_gem_tree_on_stone_is_style_22_and_a_mushroom_ground_is_style_14`.
- `an_ash_tree_adds_its_glow_mask_after_the_top`: tops 31 and glow 316.
- `a_palm_top_takes_its_frame_column_from_frame_x`: src (82,0,80,80), position (168,336).
- `a_tree_that_is_not_drawn_queues_nothing`: frame Y below 198; a wall turns the sway off.
- `a_top_outside_the_world_draws_nothing`.
- `tiles::a_critter_cage_draws_its_body_and_its_lid`: body (160,202) src y 8, lid (160,192) src (0,0,16,10); painted lid
  carries the cage-top pass.

### Owed compares (need a vanilla recorder run; not done)
- The tree special draw list of one scene against vanilla's `DrawTrees` (positions, sources, rotation, colours), with
  `Main.WindForVisuals` and `_treeWindCounter` matched.
- The `TreeTops` variations and `hallowBG` of real worlds (older than 323 too) against the file.
- The cage lid pixels on a painted cage (pass 0-43 choice) against vanilla's render target.
- Paint of tree tops (unpainted tops use the Default pass in the port, the vanilla render at paint 0 is identical by reading).

### Shader side
- No new shader pass: tops, branches and cage lids use the existing TileShader passes (plan 72 shader check; family T
  settings are the ones `paint_settings.rs` already holds). The port applies them per texel in `tile/p*.frag`.
