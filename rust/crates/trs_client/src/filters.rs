//! Plan 69, 7g5 s7 (`TRS_FILTERS=1`): the screen filters on the frame. Off (the default) nothing here runs and the scene has no
//! screen draws, so the frame is the sprite path as before.
//!
//! On, each client tick runs the ported filter logic (`trs_present::filter_state`: the update of the filters and overlays, then
//! `SceneState.ApplyVisuals`'s filter half) and each frame turns the visible chain into `ScreenDraw`s: the pass by its vanilla
//! index, its registers from `screen_draw::block`, the tint `Main.ColorOfTheSkies`. Stand-ins (listed, plan 69 "7g5 status
//! (final)"): the tick clock is the client's 60 a second like the background layer's; the scene metrics (zones, towers, monoliths,
//! graveyard), the perspective player's flags and the wind are the quiet defaults (nothing the view does not carry is invented); the
//! filters' images (`Images/Misc/noise` and the others) are not bound (the 1x1 white stand-in), so the noise filters (HeatDistortion,
//! WaterDistortion, Sepia, Sandstorm, Blizzard, Noir) draw without their noise until the images are added.

use std::time::Duration;
use trs_present::filter_state::{FilterInputs, FilterScene, SceneKeep};
use trs_present::screen_draw::{block, ScreenParams};
use trs_render::{screen_pass_index, Blend, MiscSampler, ScreenDraw};

use crate::world_view::WorldView;

const TICKS_PER_SECOND: f64 = 60.0;
const MAX_TICKS_PER_FRAME: u32 = 5;

pub fn enabled() -> bool {
    matches!(std::env::var("TRS_FILTERS").ok().as_deref(), Some("1") | Some("true"))
}

/// The filter layer: the scene's filters and overlays, their state between ticks and the tick accumulator.
pub struct FilterLayer {
    scene: FilterScene,
    keep: SceneKeep,
    accumulator: f64,
    /// The ticks run (the first tick skips the fades, as `SceneState.Reset` does).
    ticks: u64,
}

impl FilterLayer {
    pub fn from_env() -> Option<Self> {
        if !enabled() {
            return None;
        }
        eprintln!("[client] screen filters on (TRS_FILTERS=1): the registry's 27 filters and 2 overlays, quiet scene metrics, no filter images");
        Some(FilterLayer { scene: FilterScene::vanilla(), keep: SceneKeep::new(0.0), accumulator: 0.0, ticks: 0 })
    }

    /// The inputs of this tick: what the view carries; the rest quiet (see the module notes).
    fn inputs(v: &WorldView, px: (u32, u32)) -> FilterInputs {
        let zoom = v.zoom.max(1.0);
        let (w, h) = (px.0 as f32 / zoom, px.1 as f32 / zoom);
        let tl = [v.camera[0] - w / 2.0, v.camera[1] - h / 2.0];
        let center = v.camera;
        FilterInputs {
            tile_center: [(center[0] / 16.0) as i32, (center[1] / 16.0) as i32],
            center,
            zone_rain: false,
            zone_snow: false,
            zone_desert: false,
            sandstorm_visible: false,
            tower_stardust: [0.0; 2],
            tower_nebula: [0.0; 2],
            tower_vortex: [0.0; 2],
            tower_solar: [0.0; 2],
            moon_lord: [0.0; 2],
            active_monolith: -1,
            blood_moon_monolith: false,
            noir_monolith: false,
            crt_monolith: false,
            retro_monolith: false,
            radio_monolith: false,
            behind_backwall: false,
            graveyard_tiles: 0,
            zone_shimmer: false,
            p_vortex: false,
            p_nebula: false,
            p_stardust: false,
            p_solar: false,
            p_moon_lord: false,
            p_blood_moon: false,
            p_dont_starve: false,
            p_noir: false,
            p_crt: false,
            p_retro: false,
            sun_scorch: 0,
            blood_moon: v.sky.blood_moon,
            day_time: v.sky.day_time,
            time: v.sky.time,
            wind_speed_current: 0.0,
            cloud_alpha: v.sky.cloud_alpha,
            max_raining: 0.0,
            sandstorm_severity: 0.0,
            use_storm_effects: true,
            use_heat_distortion: true,
            only_dont_starve_world: false,
            remix_world: false,
            wave_quality: 2,
            moon_phase: v.sky.moon_phase,
            screen_position: tl,
            screen_height: (h as i32).max(1),
            tile_color: [v.sky_color[0], v.sky_color[1], v.sky_color[2]],
            max_tiles_x: v.world.width as i32,
            max_tiles_y: v.world.height as i32,
            world_surface: v.world.world_surface as f64,
            rock_layer: v.world.rock_layer as f64,
            global_time: 0.0,
            update_visual_effects: true,
            deerclops_near: false,
            shimmer_alpha_for_filters: 0.0,
        }
    }

    /// Runs the ticks due for `elapsed` (at 60 a second) in the frame's order: the filters, the overlays, `ApplyVisuals`.
    pub fn advance(&mut self, v: &WorldView, px: (u32, u32), elapsed: Duration) {
        self.accumulator += elapsed.as_secs_f64();
        let due = ((self.accumulator * TICKS_PER_SECOND).floor() as u32).min(MAX_TICKS_PER_FRAME);
        self.accumulator -= f64::from(due) / TICKS_PER_SECOND;
        if self.accumulator > 1.0 {
            self.accumulator = 0.0;
        }
        for _ in 0..due {
            let mut w = Self::inputs(v, px);
            w.shimmer_alpha_for_filters = self.keep.shimmer_alpha;
            let dt = (1.0f64 / TICKS_PER_SECOND) as f32;
            self.scene.update_filters(dt, &w);
            self.scene.update_overlays(dt, &w);
            self.scene.apply_visuals(&mut self.keep, &w);
            self.keep.skip_transitions = false;
            self.ticks += 1;
        }
    }

    /// The screen draws of this frame: the visible filters in the active list's order. A filter whose pass the renderer does not hold
    /// (one of the four vanilla passes the port leaves unbound, or a mod's own) is skipped.
    pub fn draws(&self, v: &WorldView, px: (u32, u32), time: f32) -> Vec<ScreenDraw> {
        let zoom = v.zoom.max(1.0);
        let (w, h) = (px.0 as f32 / zoom, px.1 as f32 / zoom);
        let tl = [v.camera[0] - w / 2.0, v.camera[1] - h / 2.0];
        let mut out = Vec::new();
        for i in self.scene.visible_chain() {
            let f = &self.scene.filters[i];
            let Some(pass) = screen_pass_index(&f.shader.pass) else { continue };
            let s = &f.shader;
            let params = ScreenParams {
                color: s.color,
                secondary_color: s.secondary,
                opacity: s.combined_opacity(),
                intensity: s.intensity,
                progress: s.progress,
                zoom: [zoom, zoom],
                screen_resolution: [px.0 as f32, px.1 as f32],
                screen_position: tl,
                target_position: s.target,
                scene_offset: [0.0, 0.0],
                image_offset: s.image_offset,
                image_size: [[px.0 as f32, px.1 as f32], [1.0, 1.0], [1.0, 1.0], [1.0, 1.0]],
                direction: s.direction,
                scene_size: [px.0 as f32, px.1 as f32],
                time,
                multi_chunk_scene: false,
            };
            let Ok(b) = block(pass, &params) else { continue };
            let c = v.sky_color;
            out.push(ScreenDraw {
                pass,
                block: b,
                blend: Blend::Alpha,
                tint: [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, c[3] as f32 / 255.0],
                images: [None, None, None],
                scene_sampler: MiscSampler::LinearClamp,
                image_sampler: MiscSampler::LinearWrap,
            });
        }
        out
    }
}
