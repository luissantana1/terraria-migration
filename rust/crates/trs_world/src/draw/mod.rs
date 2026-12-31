//! Draw selection (PLATFORM_ARCHITECTURE.md §6.2; plans/67-world-layers.md, 5d): which texture, source rectangle,
//! position and tint each wall, tile and liquid cell draws, ported from vanilla's `WallDrawing.DrawWalls`,
//! `TileDrawing.DrawSingleTile` / `GetTileDrawData` / `DrawBasicTile` and the liquid renderer. The SpriteBatch calls
//! become [`DrawCmd`]s that the client turns into sprites; nothing here knows about the renderer.
//!
//! Positions are world pixels (tile × 16). Colours are vanilla's 0-255 RGBA (`Color`), not premultiplied: XNA's
//! `Color` constants are what vanilla passes to SpriteBatch, so the client premultiplies nothing (vanilla's
//! `BlendState.AlphaBlend` treats them as premultiplied already).
//!
//! Liquid (`liquid.rs`) is a still frame: no wave mask or scrolling, the biome's water style at full alpha, shimmer's
//! four corner colours averaged into one (`DrawCmd` has one colour), no lava bubbles.
//!
//! What this does not do yet (plan 67 lists it): lighting (step 6: every cell is lit white, so walls and tiles that
//! vanilla would skip in darkness are drawn), animation (`Main.tileFrame` and the cage-critter frames stay at their
//! first frame until the update drives [`DrawEnv`]), particles, paint (`TilePaintSystemV2`), and the special passes
//! (trees, wind-swayed grass and vines, flames, the multi-tile special draws).

mod cracks;
mod flame_tables;
pub mod flames;
mod wires;
pub mod liquid;
pub mod paint;
mod minecart_track;
mod paint_settings;
pub mod tile_data;
mod tiles;
pub use tiles::is_visible as tiles_visible;
pub mod sight;
pub mod specials;
pub mod trees;
mod walls;

pub use cracks::{draw_cracks, draw_fresh, CrackIn, Wobble};
pub use wires::{draw_wires, WireIn};
pub use liquid::{draw_liquid, draw_liquid_behind_tile, draw_behind_rows, draw_liquid_itself, draw_liquid_prepared, prepare_liquid, LiquidPrep};
pub use paint::PaintPass;
pub use tiles::{draw_tile_rows, draw_tiles, join_tiles, tile_rows, TileRows};
pub use sight::Sight;
pub use specials::{draw_special_rows, join_specials, SpecialRows, WindGrid};
pub use trees::{draw_trees, TreeDraw};
pub use walls::{draw_wall_rows, draw_walls, join_walls};

/// A texture the draw commands use, by content key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tex {
    /// `Images/Tiles_{n}`.
    Tile(u16),
    /// `Images/Wall_{n}`.
    Wall(u16),
    /// `Images/Glow_{n}` (`TextureAssets.GlowMask[n]`).
    Glow(u16),
    /// `Images/Liquid_{n}` (`TextureAssets.Liquid[n]`): liquid drawn behind partial tiles.
    Liquid(u16),
    /// `Images/LiquidSlope_{n}` (`TextureAssets.LiquidSlope[n]`): the same, behind slopes.
    LiquidSlope(u16),
    /// `Images/Misc/water_{n}`: the liquid renderer's sheets (water styles; lava 1, honey 11, shimmer 14).
    Water(u16),
    /// `Images/Black_Tile` (`TextureAssets.BlackTile`): the dark strips `DrawBlackHelper` draws over unlit cells.
    BlackTile,
    /// `Images/Wall_Outline` (`TextureAssets.WallOutline`).
    WallOutline,
    /// `Images/Tree_Tops_{n}` (`TextureAssets.TreeTop[n]`): tree tops and palm tops (plan 72, 10a.4).
    TreeTop(u16),
    /// `Images/Tree_Branches_{n}` (`TextureAssets.TreeBranch[n]`).
    TreeBranch(u16),
    /// `Images/CageTop_{n}` (`TextureAssets.CageTop[n]`): the critter cage's lid.
    CageTop(u16),
    /// `Images/PylonCrystal_{n}`: the crystal over a pylon of a mod, by its kind.
    PylonCrystal(u16),
    /// `Images/TileCracks` (`TextureAssets.TileCrack`).
    TileCrack,
    /// `Images/WiresNew` (`TextureAssets.WireNew`).
    WireNew,
    /// `Images/Actuator` (`TextureAssets.Actuator`).
    Actuator,
    /// `Images/Flame_{n}` (`TextureAssets.Flames[n]`).
    Flame(u16),
    /// `Images/Waterfall_{n}` (`WaterfallManager.waterfallTexture[n]`).
    Waterfall(u16),
    /// `Images/{name}`: a single overlay sheet (the bug jars, the timers, ...).
    Image(&'static str),
    /// No sheet of its own: the item at the tile `src[0]`, `src[1]` ([`DrawEnv::contents`]), not larger than `src[2]`, or standing on a plate if that is 0.
    Contents,
}

/// An item somebody put on furniture (`TEItemFrame`, `TEFoodPlatter`, `TEWeaponsRack`, `TEDeadCellsDisplayJar`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Contents {
    pub item: i32,
    pub scale: f32,
    /// -12: an expert mode's item.
    pub rare: i32,
    pub color: [u8; 4],
    pub alpha: i32,
    /// -1: none.
    pub glow_mask: i32,
}

impl Tex {
    pub fn key(&self) -> String {
        match self {
            Tex::Tile(n) => format!("Images/Tiles_{n}"),
            Tex::Wall(n) => format!("Images/Wall_{n}"),
            Tex::Glow(n) => format!("Images/Glow_{n}"),
            Tex::Liquid(n) => format!("Images/Liquid_{n}"),
            Tex::LiquidSlope(n) => format!("Images/LiquidSlope_{n}"),
            Tex::Water(n) => format!("Images/Misc/water_{n}"),
            Tex::BlackTile => "Images/Black_Tile".to_string(),
            Tex::WallOutline => "Images/Wall_Outline".to_string(),
            Tex::TreeTop(n) => format!("Images/Tree_Tops_{n}"),
            Tex::TreeBranch(n) => format!("Images/Tree_Branches_{n}"),
            Tex::CageTop(n) => format!("Images/CageTop_{n}"),
            Tex::PylonCrystal(n) => format!("Images/PylonCrystal_{n}"),
            Tex::TileCrack => "Images/TileCracks".to_string(),
            Tex::WireNew => "Images/WiresNew".to_string(),
            Tex::Actuator => "Images/Actuator".to_string(),
            Tex::Flame(n) => format!("Images/Flame_{n}"),
            Tex::Waterfall(n) => format!("Images/Waterfall_{n}"),
            Tex::Image(name) => format!("Images/{name}"),
            Tex::Contents => String::new(),
        }
    }
}

/// One textured quad, as vanilla's `tileBatch.Draw(texture, position, source, color, …, effects)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawCmd {
    pub tex: Tex,
    /// Source rectangle in the texture (x, y, w, h).
    pub src: [i32; 4],
    /// Top-left in world pixels; the size is the source size.
    pub pos: [f32; 2],
    /// Vanilla's 0-255 RGBA.
    pub color: [u8; 4],
    /// `SpriteEffects.FlipHorizontally`.
    pub flip_x: bool,
    /// Per-corner colours instead of `color` (top left, top right, bottom left, bottom right): XNA's `VertexColors`.
    pub corners: Option<[[u8; 4]; 4]>,
    /// A destination size other than the source size (`Draw(texture, Vector4 destination, ...)`).
    pub size: Option<[f32; 2]>,
    /// The TileShader pass the texture is painted with (plan 69, 7g2 e): `None` for unpainted draws, the plain path.
    pub paint: Option<PaintPass>,
    /// A lit block, `src` its whole 16 by 16 pixels: the pieces it is drawn in ([`DrawCmd::each_piece`]), instead of `color`.
    pub pieces: Option<Pieces>,
}

/// The colours of a block's pieces, row by row: nine (4, 8 and 4 pixels wide and high), or `four` of 8 by 8.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pieces {
    pub four: bool,
    pub colors: [[u8; 3]; 9],
}

impl DrawCmd {
    /// The draws of vanilla: one for each piece of a block, itself otherwise.
    pub fn each_piece(&self, mut draw: impl FnMut(DrawCmd)) {
        let Some(p) = self.pieces else { return draw(*self) };
        let (n, cuts): (usize, &[[i32; 2]]) = if p.four { (2, &[[0, 8], [8, 8]]) } else { (3, &[[0, 4], [4, 8], [12, 4]]) };
        for (k, [r, g, b]) in p.colors.into_iter().take(n * n).enumerate() {
            let ([x, w], [y, h]) = (cuts[k % n], cuts[k / n]);
            let src = [self.src[0] + x, self.src[1] + y, w, h];
            draw(DrawCmd { pieces: None, src, pos: [self.pos[0] + x as f32, self.pos[1] + y as f32], color: [r, g, b, 255], ..*self });
        }
    }
}

/// The visible tile range, ends exclusive, as `TileDrawing.GetScreenDrawArea` computes it from the camera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x0: i32,
    pub x1: i32,
    pub y0: i32,
    pub y1: i32,
}

impl Area {
    /// The tiles a view of `width` × `height` pixels with its top left at world pixel (`left`, `top`) covers, with
    /// vanilla's margins (`GetScreenDrawArea`: one tile before, two after, clamped five tiles inside the world).
    pub fn for_view(left: f32, top: f32, width: f32, height: f32, max_x: i32, max_y: i32) -> Self {
        let x0 = ((left / 16.0 - 1.0) as i32).max(5);
        let x1 = (((left + width) / 16.0) as i32 + 2).min(max_x - 5);
        let y0 = ((top / 16.0 - 1.0) as i32).max(5);
        let y1 = (((top + height) / 16.0) as i32 + 5).min(max_y - 5);
        Self { x0, x1, y0, y1 }
    }

    /// Grown by `tiles` on every side, clamped like [`Area::for_view`]. The liquid pass draws with vanilla's
    /// off-screen range (192 px, 12 tiles): its opacity pass stops short of the bottom of the area it is given.
    pub fn grown(&self, tiles: i32, max_x: i32, max_y: i32) -> Self {
        Self {
            x0: (self.x0 - tiles).max(5),
            x1: (self.x1 + tiles).min(max_x - 5),
            y0: (self.y0 - tiles).max(5),
            y1: (self.y1 + tiles).min(max_y - 5),
        }
    }
}

/// `DrawBlackHelper`: runs of unlit cells along a row become one black strip, flushed when the run breaks.
#[derive(Default)]
pub struct BlackStrips {
    y: i32,
    start_x: i32,
    end_x: i32,
    /// How long the list was when the first strip began: where the last strip of the rows above goes, had they been drawn in one go.
    first: Option<usize>,
}

impl BlackStrips {
    /// `DrawBlack(x, y)`.
    pub fn add(&mut self, x: i32, y: i32, out: &mut Vec<DrawCmd>) {
        if y == self.y && x == self.end_x {
            self.end_x += 1;
            return;
        }
        self.first.get_or_insert(out.len());
        self.flush(out);
        self.y = y;
        self.start_x = x;
        self.end_x = x + 1;
    }

    /// `EndStrip()`.
    pub fn flush(&mut self, out: &mut Vec<DrawCmd>) {
        if self.start_x != self.end_x {
            out.push(DrawCmd { pieces: None, paint: None,
                tex: Tex::BlackTile,
                src: [0, 0, 16, 16],
                pos: [(self.start_x << 4) as f32, (self.y << 4) as f32],
                color: [0, 0, 0, 255],
                flip_x: false,
                corners: None,
                size: Some([((self.end_x - self.start_x) << 4) as f32, 16.0]),
            });
            self.start_x = self.end_x;
        }
    }
}

/// XNA's `Color * float`: each channel scaled and truncated, then clamped to 0-255.
pub fn color_mul(c: [u8; 4], s: f32) -> [u8; 4] {
    c.map(|v| ((v as f32 * s) as i32).clamp(0, 255) as u8)
}

/// What drawing reads besides the world: animation state and light. Steps 6 and 7 fill it; until then it is the
/// still, fully lit default.
#[derive(Clone, Debug)]
pub struct DrawEnv {
    /// `Main.tileFrame[type]` (animation frame per tile type); missing types are 0.
    pub tile_frame: std::collections::HashMap<u16, i32>,
    /// `Main.tileFrameCounter[type]`.
    pub tile_frame_counter: std::collections::HashMap<u16, i32>,
    /// `Main.wallFrame[wall]`.
    pub wall_frame: std::collections::HashMap<u16, i32>,
    /// `Main.WindForVisuals`.
    pub wind_for_visuals: f32,
    /// `Main.ShouldShowInvisibleBlocksAndWalls()`.
    pub show_invisible: bool,
    /// The rest of vanilla's animation and effect state drawing reads (disco colours, the text pulse, critter-cage
    /// frames, the weather vane, pressure plates, ...), at vanilla's resting values until the update drives it.
    pub anim: tile_data::DrawAnim,
    /// `Main.shimmerAlpha`.
    pub shimmer_alpha: f32,
    /// The presented light map (step 6); `None` draws everything fully lit (tests, the unlit preview).
    pub light: Option<crate::light::LightView>,
    /// `Main.liquidAlpha` while the water changes its colour, `None` when it has.
    pub liquid_alpha: Option<[f32; 15]>,
    /// The local player's `lavaOpacity`.
    pub lava_opacity: f32,
    /// `Main.gfxQuality`.
    pub quality: f32,
    /// `!Lighting.NotRetro`: the lighting modes Retro and Trippy.
    pub retro: bool,
    /// What lies on the furniture, by the furniture's top left tile.
    pub contents: std::collections::HashMap<(i32, i32), Contents>,
}

impl Default for DrawEnv {
    fn default() -> Self {
        Self {
            tile_frame: Default::default(),
            tile_frame_counter: Default::default(),
            wall_frame: Default::default(),
            wind_for_visuals: 0.0,
            show_invisible: false,
            anim: tile_data::DrawAnim::default(),
            shimmer_alpha: 0.0,
            light: None,
            liquid_alpha: None,
            lava_opacity: 1.0,
            quality: 1.0,
            retro: false,
            contents: Default::default(),
        }
    }
}

impl DrawEnv {
    /// `Main.DiscoR`, `DiscoG`, `DiscoB`.
    pub fn disco(&self) -> [u8; 3] {
        self.anim.disco.map(|v| v.clamp(0, 255) as u8)
    }

    pub fn tile_frame(&self, ty: u16) -> i32 {
        self.tile_frame.get(&ty).copied().unwrap_or(0)
    }

    pub fn tile_frame_counter(&self, ty: u16) -> i32 {
        self.tile_frame_counter.get(&ty).copied().unwrap_or(0)
    }

    pub fn wall_frame(&self, wall: u16) -> i32 {
        self.wall_frame.get(&wall).copied().unwrap_or(0)
    }

    /// `Lighting.GetColor(x, y)`: white without a light map.
    pub fn light(&self, x: i32, y: i32) -> [u8; 4] {
        match &self.light {
            Some(l) => l.color(x, y),
            None => [255, 255, 255, 255],
        }
    }

    /// `Lighting.GetCornerColors(x, y)`: white without a light map.
    pub fn corner_colors(&self, x: i32, y: i32) -> [[u8; 4]; 4] {
        match &self.light {
            Some(l) => l.corner_colors(x, y, 1.0),
            None => [[255; 4]; 4],
        }
    }

    /// Whether a light map is in use (`Lighting.NotRetro` paths that need one).
    pub fn lit(&self) -> bool {
        self.light.is_some()
    }
}

#[cfg(test)]
mod piece_tests {
    use super::*;

    #[test]
    fn the_pieces_of_a_block_cover_it_once() {
        let colors = std::array::from_fn(|k| [k as u8; 3]);
        for (four, n) in [(false, 9), (true, 4)] {
            let block = DrawCmd { pieces: Some(Pieces { four, colors }), tex: Tex::Tile(1), src: [18, 36, 16, 16], pos: [160.0, 320.0], color: [255; 4], flip_x: false, corners: None, size: None, paint: None };
            let (mut covered, mut all) = ([0; 256], 0);
            block.each_piece(|c| {
                assert_eq!((c.pieces, c.color), (None, [all as u8, all as u8, all as u8, 255]));
                let (x, y) = (c.src[0] - 18, c.src[1] - 36);
                assert_eq!(c.pos, [160.0 + x as f32, 320.0 + y as f32]);
                (0..c.src[3]).for_each(|j| (0..c.src[2]).for_each(|i| covered[((y + j) * 16 + x + i) as usize] += 1));
                all += 1;
            });
            assert_eq!((all, covered), (n, [1; 256]));
        }
    }
}
