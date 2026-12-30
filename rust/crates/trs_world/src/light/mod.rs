//! Lighting (PLATFORM_ARCHITECTURE.md §6.5; plans/68-lighting.md): a port of vanilla's colour engine
//! (`Terraria.Graphics.Light`: `LightingEngine`, `TileLightScanner`, `LightMap`) and `Lighting`'s colour helpers. This
//! is the CPU reference; the GPU path (6e) must match it.

pub mod engine;
pub mod fast_random;
pub mod legacy;
pub mod map;
pub mod scanner;
pub mod sky;
pub(crate) mod tile_light;

pub use engine::{Engine, LightView, Rect};
pub use fast_random::FastRandom;
pub use legacy::LightMode;
pub use tile_light::torch_light;
pub(crate) use tile_light::{portal_color, SCENE_DEFAULTS};
pub use map::{LightMap, Mask};

/// The scene values the scanner and the engine read besides the world and [`crate::draw::DrawEnv`]'s animation state.
#[derive(Clone, Debug)]
pub struct LightEnv {
    /// `Main.tileColor` (the daylight colour on tiles, from `Main.SetBackColor`).
    pub tile_color: [u8; 3],
    /// `Main.shimmerDarken`.
    pub shimmer_darken: f32,
    /// `Main.liquidAlpha` (15 water styles' blend weights).
    pub liquid_alpha: [f32; 15],
    /// `Main.waterStyle`.
    pub water_style: i32,
    /// `Main.ShouldShowInvisibleBlocksAndWalls()` (`TileLightScannerOptions.DrawInvisibleWalls`).
    pub draw_invisible_walls: bool,
    /// The perspective player's effects on decay: night vision, blindness, blackout, head covering.
    pub night_vision: bool,
    pub blind: bool,
    pub blackout: bool,
    pub head_covered: bool,
    /// `Main.SceneState.airLightDecay` / `solidLightDecay` (1 unless a scene changes them).
    pub air_light_decay: f32,
    pub solid_light_decay: f32,
    /// What the mods add to the light of every tile's wall.
    pub added: [f32; 3],
}

impl Default for LightEnv {
    fn default() -> Self {
        let mut liquid_alpha = [0.0; 15];
        liquid_alpha[0] = 1.0;
        Self {
            tile_color: [255, 255, 255],
            shimmer_darken: 0.0,
            liquid_alpha,
            water_style: 0,
            draw_invisible_walls: false,
            night_vision: false,
            blind: false,
            blackout: false,
            head_covered: false,
            air_light_decay: 1.0,
            solid_light_decay: 1.0,
            added: [0.0; 3],
        }
    }
}
