//! Paint selection for the TileShader passes (plan 69, 7g2 slice a): vanilla's `TreePaintSystemData` settings and
//! `Main.ConvertPaintIdToTileShaderIndex`, the pass a painted tile, wall, tree top, branch or cage top is drawn with.
//!
//! The tables are generated (`paint_settings.rs`, from the oracle's dump by `tools/gen-tile-paint.py`). Vanilla applies a
//! pass to the whole texture through a render target (`TilePaintSystemV2`); the port applies it per texel in the sprite's
//! pixel shader (slices c-e), which gives the same pixels because the port samples nearest and draws texel-aligned quads.
//!
//! Paint ids are 5-bit (0-31). Paint 0 means no paint: callers do not select a pass for it (vanilla's
//! `if (PaintColor != 0)` guards). Passes 0-43 are reachable; pass 44 (`Pass45`) is not, in vanilla's pristine code.

pub use super::paint_settings::PaintSettings;
use super::paint_settings as t;

/// The number of TileShader passes vanilla's paint index map can select (indices 0-43). Pass 44 is unbound.
pub const PAINT_PASSES: u8 = 44;

fn record(i: u8) -> PaintSettings {
    t::SETTINGS[i as usize]
}

/// A TileShader pass a draw is drawn through (plan 69, 7g2 e): the vanilla painted texture of a tile or a wall, as the pass
/// index and the settings the pass reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintPass {
    /// The TileShader pass, 0-43 (`Pass(index + 1)` in vanilla's technique).
    pub pass: u8,
    /// The settings the pass reads (the six uniforms).
    pub settings: PaintSettings,
}

/// The pass a tile of `tile_type` and `tile_style` with paint `paint` is drawn with (`TileDrawing.GetTileDrawTexture`:
/// `if (PaintColor != 0)` selects the painted texture). `None` for no paint.
pub fn tile_paint(paint: u8, tile_type: i32, tile_style: i32) -> Option<PaintPass> {
    if paint & 31 == 0 {
        return None;
    }
    let settings = tile_settings(tile_type, tile_style);
    Some(PaintPass { pass: pass_index(paint, settings.use_special_groups, settings.use_wall_shader_hacks), settings })
}

/// The pass a wall of `wall` type with paint `paint` is drawn with (`WallDrawing.GetWallDrawTexture`). `None` for no paint.
pub fn wall_paint(paint: u8, wall: i32) -> Option<PaintPass> {
    if paint & 31 == 0 {
        return None;
    }
    let settings = wall_settings(wall);
    Some(PaintPass { pass: pass_index(paint, settings.use_special_groups, settings.use_wall_shader_hacks), settings })
}

/// `GetTileSettings(tileType, tileStyle)`. Styles are the tree styles, 0-7; a style outside that range takes the
/// nearest end (no caller passes one: `GetTreeBiome` and `GetPalmTreeBiome` return 0-7). Types outside the table get the
/// default record (`DefaultNoSpecialGroups`), as vanilla's switch does.
pub fn tile_settings(tile_type: i32, tile_style: i32) -> PaintSettings {
    if tile_type < 0 || tile_type as usize >= t::TILE_COUNT {
        return record(t::DEFAULT);
    }
    record(t::TILE[tile_type as usize][tile_style.clamp(0, 7) as usize])
}

/// `GetWallSettings(wallType)`: no special groups, wall shader hacks on, for every wall.
pub fn wall_settings(wall: i32) -> PaintSettings {
    if wall < 0 || wall as usize >= t::WALL_COUNT {
        return record(t::DEFAULT);
    }
    record(t::WALL[wall as usize])
}

/// `GetTreeFoliageSettings(foliageIndex, foliageStyle)`: tree tops and branches.
pub fn foliage_settings(index: i32, style: i32) -> PaintSettings {
    if index < 0 || index as usize >= t::FOLIAGE.len() {
        return record(t::DEFAULT);
    }
    record(t::FOLIAGE[index as usize][style.clamp(0, 7) as usize])
}

/// `GetCageTopSettings()`.
pub fn cage_top_settings() -> PaintSettings {
    record(t::CAGE_TOP)
}

/// The pass a tree top or branch of foliage `index` and `style` is drawn with (`TilePaintSystemV2`'s tree lookups, which
/// prepare the shader with `GetTreeFoliageSettings(index, style)`). `None` for no paint: vanilla's unpainted texture is
/// the same pixels as pass 0 (`Default`), so the plain path draws it.
pub fn foliage_paint(paint: u8, index: i32, style: i32) -> Option<PaintPass> {
    if paint & 31 == 0 {
        return None;
    }
    let settings = foliage_settings(index, style);
    Some(PaintPass { pass: pass_index(paint, settings.use_special_groups, settings.use_wall_shader_hacks), settings })
}

/// The pass a cage top is drawn with (`TilePaintSystemV2.TryGetCageTopAndRequestIfNotReady`, `GetCageTopSettings`).
/// `None` for no paint (`LookupCageTopDrawTexture` takes the unpainted texture when `PaintColor` is 0).
pub fn cage_top_paint(paint: u8) -> Option<PaintPass> {
    if paint & 31 == 0 {
        return None;
    }
    let settings = cage_top_settings();
    Some(PaintPass { pass: pass_index(paint, settings.use_special_groups, settings.use_wall_shader_hacks), settings })
}

/// `Main.ConvertPaintIdToTileShaderIndex(paint, uses_special_groups, use_wall_shader_hacks)`: the TileShader pass index
/// (0-43) for a paint id. `paint` is masked to its five bits.
pub fn pass_index(paint: u8, special_groups: bool, wall_shader_hacks: bool) -> u8 {
    t::PASS_INDEX[(paint & 31) as usize][special_groups as usize][wall_shader_hacks as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The function's branches, written out as vanilla's `Main.cs` 59974 reads them.
    fn vanilla_index(paint: u8, grass: bool, hacks: bool) -> u8 {
        if paint == 31 {
            return 0;
        }
        if paint == 30 && hacks {
            return 43;
        }
        if paint >= 28 {
            return paint + 12;
        }
        if grass && (1..=12).contains(&paint) {
            return paint + 27;
        }
        paint
    }

    #[test]
    fn pass_index_is_vanillas_branches_for_every_paint() {
        for paint in 0..32u8 {
            for grass in [false, true] {
                for hacks in [false, true] {
                    assert_eq!(pass_index(paint, grass, hacks), vanilla_index(paint, grass, hacks), "paint {paint} grass {grass} hacks {hacks}");
                }
            }
        }
    }

    #[test]
    fn pass_44_is_not_reachable_and_the_wall_hack_is_only_for_paint_30() {
        for paint in 0..32u8 {
            for grass in [false, true] {
                for hacks in [false, true] {
                    assert!(pass_index(paint, grass, hacks) < PAINT_PASSES);
                }
            }
        }
        assert_eq!(pass_index(30, false, true), 43);
        assert_eq!(pass_index(30, false, false), 42);
        assert_eq!(pass_index(31, true, true), 0);
    }

    #[test]
    fn grass_paints_only_map_to_28_39_on_special_group_tiles() {
        assert_eq!(pass_index(1, true, false), 28);
        assert_eq!(pass_index(12, true, false), 39);
        assert_eq!(pass_index(1, false, false), 1);
        assert_eq!(pass_index(13, true, false), 13);
    }

    /// Every lookup equals the oracle's dump (`reports/tree-paint/dump.txt`, `TreePaintDump.cs`), bit for bit. Skipped
    /// when the dump is absent (it is game-derived and not committed).
    #[test]
    fn lookups_equal_the_vanilla_dump() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../reports/tree-paint/dump.txt");
        let Ok(text) = std::fs::read_to_string(path) else {
            eprintln!("paint dump absent, skipped: {path}");
            return;
        };
        let bits = |s: &PaintSettings| {
            [s.use_special_groups as i32, s.use_wall_shader_hacks as i32, s.invert_special_group_result as i32, s.hue_test_offset.to_bits() as i32, s.min_hue.to_bits() as i32, s.max_hue.to_bits() as i32, s.min_sat.to_bits() as i32, s.max_sat.to_bits() as i32]
        };
        let mut checked = 0usize;
        for line in text.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            let num = |i: usize| p[i].parse::<i64>().unwrap();
            let fields = |from: usize| -> Vec<i32> { p[from..from + 8].iter().map(|x| x.parse::<i64>().unwrap() as i32).collect() };
            match p.first().copied() {
                Some("tile") => {
                    let got = bits(&tile_settings(num(1) as i32, num(2) as i32));
                    assert_eq!(got.to_vec(), fields(3), "tile {} style {}", num(1), num(2));
                }
                Some("wall") => assert_eq!(bits(&wall_settings(num(1) as i32)).to_vec(), fields(2), "wall {}", num(1)),
                Some("foliage") => assert_eq!(bits(&foliage_settings(num(1) as i32, num(2) as i32)).to_vec(), fields(3), "foliage {} {}", num(1), num(2)),
                Some("cage") => assert_eq!(bits(&cage_top_settings()).to_vec(), fields(1), "cage top"),
                Some("index") => assert_eq!(pass_index(num(1) as u8, num(2) != 0, num(3) != 0) as i64, num(4), "index row {line}"),
                _ => continue,
            }
            checked += 1;
        }
        assert!(checked > 6000, "too few dump rows: {checked}");
        eprintln!("paint dump: {checked} rows equal");
    }
}
