//! Plan 69, 7g5 s7 (`TRS_FILTERS=1`): the screen filters on the frame. Off (the default) nothing here runs and the scene has no
//! screen draws, so the frame is the sprite path as before.
//!
//! On, each client tick runs the ported filter logic (`trs_present::filter_state`: the update of the filters and overlays, then
//! `SceneState.ApplyVisuals`'s filter half) and each frame turns the visible chain into `ScreenDraw`s: the pass by its vanilla
//! index, its registers from `screen_draw::block`, the tint `Main.ColorOfTheSkies`. Stand-ins (listed, plan 69 "7g5 status
//! (final)"): the tick clock is the client's 60 a second like the background layer's; the scene metrics (zones, towers, monoliths,
//! graveyard), the perspective player's flags and the wind are the quiet defaults (nothing the view does not carry is invented); the
//! filters' images (`Images/Misc/noise`, `DSTNoise`, `NoirNoise`) are loaded as misc images and bound to sampler 1.

use std::collections::HashMap;
use std::time::Duration;
use trs_present::filter_state::{FilterInputs, FilterScene, SceneKeep};
use trs_present::screen_draw::{block, ScreenParams};
use trs_render::{screen_pass_index, Blend, MiscImageId, MiscSampler, Renderer, ScreenDraw};

use crate::content::Content;

use crate::world_view::WorldView;

const TICKS_PER_SECOND: f64 = 60.0;
const MAX_TICKS_PER_FRAME: u32 = 5;

/// The local player's scene facts the filter inputs take from the metrics scan (all false and 0 until the first scan).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneFacts {
    pub zone_rain: bool,
    pub zone_snow: bool,
    pub zone_desert: bool,
    pub sandstorm_visible: bool,
    pub sandstorm_severity: f32,
    pub zone_shimmer: bool,
    pub graveyard_tiles: i32,
    /// The placed monoliths near: the event ones (or -1), then blood moon, noir, CRT, retro, radio thing.
    pub active_monolith: i32,
    pub monoliths: [bool; 5],
    /// What the player carries of them ([`crate::looks::Own::carried`]).
    pub carried: u16,
    pub behind_backwall: bool,
    pub sun_scorch: u16,
    pub wind: f32,
    pub raining: f32,
    pub remix: bool,
    pub deerclops: bool,
    pub clock: f32,
    pub storm_effects: bool,
    pub heat_distortion: bool,
    pub wave_quality: i32,
}

impl Default for SceneFacts {
    fn default() -> Self {
        Self {
            zone_rain: false, zone_snow: false, zone_desert: false, sandstorm_visible: false, sandstorm_severity: 0.0, zone_shimmer: false, graveyard_tiles: 0,
            active_monolith: -1, monoliths: [false; 5], carried: 0, behind_backwall: false, sun_scorch: 0, wind: 0.0, raining: 0.0, remix: false, deerclops: false,
            clock: 0.0, storm_effects: true, heat_distortion: true, wave_quality: 2,
        }
    }
}

pub fn enabled() -> bool {
    crate::switches::layer_on("TRS_FILTERS", &["1", "true"])
}

/// The filter layer: the scene's filters and overlays, their state between ticks and the tick accumulator.
pub struct FilterLayer {
    scene: FilterScene,
    keep: SceneKeep,
    accumulator: f64,
    /// The ticks run (the first tick skips the fades, as `SceneState.Reset` does).
    ticks: u64,
    /// The filters' images (`UseImage`) by name: the id and the size, loaded by [`Self::prepare`].
    images: HashMap<String, (MiscImageId, (i32, i32))>,
    /// The closest NPCs of the towers 493, 507, 422, 517 and the Moon Lord 398 (`SceneMetrics.ClosestNPCPosition`), set per frame by
    /// [`Self::set_npc_centres`]; `[0, 0]` when none.
    npc_centres: [[f32; 2]; 5],
    /// The middle of the Moon Lord's light (`MoonLordScreenShaderData.Apply`).
    pub moon_target: Option<[f32; 2]>,
    /// The scene metrics' facts the filters read (visual follow-up, vanilla-capture compare): the zones and the graveyard tile count.
    pub facts: SceneFacts,
    /// The water distortion pass's two stand-ins (visual follow-up, item 10): the "no distortion" image and an empty water target.
    water_standins: Option<(MiscImageId, MiscImageId)>,
    /// The waves and the water of this frame ([`crate::water::Waves::frame`]); `None` without water in view.
    pub water: Option<crate::water::Images>,
}

/// `WaterShaderData._noDistortionTexture`: one pixel `new Color(0.5f, 0.5f, 0f, 1f)` (FNA's float constructor truncates: 127).
pub const NO_DISTORTION_PIXEL: [u8; 4] = [127, 127, 0, 255];
/// `Main.waterTarget` where no liquid is in view: transparent black (the pass reads its alpha as the water mask).
pub const NO_WATER_PIXEL: [u8; 4] = [0, 0, 0, 0];

impl FilterLayer {
    /// The closest NPCs of the towers 493, 507, 422, 517 and the Moon Lord 398 (plan 69, L4 part 3), in that order.
    pub fn set_npc_centres(&mut self, centres: [[f32; 2]; 5]) {
        self.npc_centres = centres;
    }

    pub fn from_env() -> Option<Self> {
        if !enabled() {
            return None;
        }
        eprintln!("[client] screen filters on (TRS_FILTERS=1): the registry's 27 filters and 2 overlays, quiet scene metrics");
        Some(FilterLayer { scene: FilterScene::vanilla(), keep: SceneKeep::new(0.0), accumulator: 0.0, ticks: 0, images: HashMap::new(), npc_centres: [[0.0; 2]; 5], moon_target: None, facts: SceneFacts::default(), water_standins: None, water: None })
    }

    /// Loads the images the visible filters use (`Images/Misc/noise` and the others), once each.
    pub fn prepare(&mut self, content: &mut Content, renderer: &mut dyn Renderer) {
        if self.water_standins.is_none() {
            let mut one = |rgba: [u8; 4]| renderer.add_misc_image(trs_render::TextureData { width: 1, height: 1, pad: 0, rgba: rgba.to_vec() }).ok();
            if let (Some(a), Some(b)) = (one(NO_DISTORTION_PIXEL), one(NO_WATER_PIXEL)) {
                self.water_standins = Some((a, b));
            }
        }
        let wanted: Vec<String> = self.scene.filters.iter().filter(|f| f.is_visible()).flat_map(|f| f.shader.images.iter().flatten().cloned()).collect();
        for name in wanted {
            if self.images.contains_key(&name) {
                continue;
            }
            if let Some(img) = content.misc_image(&name, renderer) {
                self.images.insert(name, img);
            }
        }
    }

    /// The inputs of this tick: what the view carries; the rest quiet (see the module notes).
    fn inputs(v: &WorldView, px: (u32, u32), npc: [[f32; 2]; 5], facts: SceneFacts) -> FilterInputs {
        let zoom = v.zoom.max(1.0);
        let (w, h) = (px.0 as f32 / zoom, px.1 as f32 / zoom);
        let tl = [v.camera[0] - w / 2.0, v.camera[1] - h / 2.0];
        let center = v.camera;
        let carried = |i: u16| facts.carried & (1 << i) != 0;
        FilterInputs {
            tile_center: [(center[0] / 16.0) as i32, (center[1] / 16.0) as i32],
            center,
            zone_rain: facts.zone_rain,
            zone_snow: facts.zone_snow,
            zone_desert: facts.zone_desert,
            sandstorm_visible: facts.sandstorm_visible,
            tower_stardust: npc[0],
            tower_nebula: npc[1],
            tower_vortex: npc[2],
            tower_solar: npc[3],
            moon_lord: npc[4],
            active_monolith: facts.active_monolith,
            blood_moon_monolith: facts.monoliths[0],
            noir_monolith: facts.monoliths[1],
            crt_monolith: facts.monoliths[2],
            retro_monolith: facts.monoliths[3],
            radio_monolith: facts.monoliths[4],
            behind_backwall: facts.behind_backwall,
            graveyard_tiles: facts.graveyard_tiles,
            zone_shimmer: facts.zone_shimmer || carried(10),
            p_vortex: carried(0),
            p_nebula: carried(1),
            p_stardust: carried(2),
            p_solar: carried(3),
            p_moon_lord: carried(4),
            p_blood_moon: carried(5),
            p_dont_starve: carried(6),
            p_noir: carried(7),
            p_crt: carried(8),
            p_retro: carried(9),
            sun_scorch: facts.sun_scorch as i32,
            blood_moon: v.sky.blood_moon,
            day_time: v.sky.day_time,
            time: v.sky.time,
            wind_speed_current: facts.wind,
            cloud_alpha: v.sky.cloud_alpha,
            max_raining: facts.raining,
            sandstorm_severity: facts.sandstorm_severity,
            use_storm_effects: facts.storm_effects,
            use_heat_distortion: facts.heat_distortion,
            only_dont_starve_world: carried(12),
            remix_world: facts.remix,
            wave_quality: facts.wave_quality,
            moon_phase: v.sky.moon_phase,
            screen_position: tl,
            screen_height: (h as i32).max(1),
            tile_color: [v.sky_color[0], v.sky_color[1], v.sky_color[2]],
            max_tiles_x: v.world.width as i32,
            max_tiles_y: v.world.height as i32,
            world_surface: v.world.world_surface as f64,
            rock_layer: v.world.rock_layer as f64,
            global_time: facts.clock,
            update_visual_effects: true,
            deerclops_near: facts.deerclops,
            shimmer_alpha_for_filters: 0.0,
        }
    }

    /// `SceneState.outsideWeatherEffectIntensity`.
    pub fn outside(&self) -> f32 {
        self.keep.outside
    }

    pub fn shimmer_alpha(&self) -> f32 {
        self.keep.shimmer_alpha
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
            let mut w = Self::inputs(v, px, self.npc_centres, self.facts);
            w.shimmer_alpha_for_filters = self.keep.shimmer_alpha;
            let dt = (1.0f64 / TICKS_PER_SECOND) as f32;
            self.scene.update_filters(dt, &w);
            self.scene.update_overlays(dt, &w);
            self.scene.apply_visuals(&mut self.keep, &w);
            self.keep.skip_transitions = false;
            self.ticks += 1;
        }
    }

    /// The Eternia crystal's filter inputs of this frame's NPC draw (plan 69, L4): the win flash of `Win` (`FilterScene::crystal_win`,
    /// the flash's progress and target), and the end of the crystal's filters on `Stop` (`NPC.cs` 41407-41409).
    /// The lunar pillars' filter inputs of this frame's NPC draw (plan 69, L4 part 4): `Filters.Scene[key]`'s intensity and
    /// progress from the strength and `ai[3]` (`FilterScene::pillar_shield`, Main.cs 24541-24593).
    pub fn pillars(&mut self, events: &[(&'static str, i32, f32)]) {
        for &(key, strength, ai3) in events {
            self.scene.pillar_shield(key, strength, ai3);
        }
    }

    pub fn crystal(&mut self, events: &[crate::npcs::CrystalEvent]) {
        for e in events {
            match *e {
                crate::npcs::CrystalEvent::Win { ai0, center } => self.scene.crystal_win(ai0, center),
                crate::npcs::CrystalEvent::Stop => {
                    for name in ["CrystalWin", "CrystalDestructionVortex", "CrystalDestructionColor"] {
                        let _ = self.scene.deactivate(name);
                    }
                }
            }
        }
    }

    /// The screen draws of this frame: the visible filters in the active list's order. A filter whose pass the renderer does not hold
    /// (one of the four vanilla passes the port leaves unbound, or a mod's own) is skipped.
    pub fn draws(&self, v: &WorldView, px: (u32, u32), time: f32) -> Vec<ScreenDraw> {
        let zoom = v.zoom.max(1.0);
        let (w, h) = (px.0 as f32 / zoom, px.1 as f32 / zoom);
        let tl = [v.camera[0] - w / 2.0, v.camera[1] - h / 2.0];
        let mut out = Vec::new();
        // `Filters.Scene` runs with `Lighting.NotRetro` only.
        if crate::look_settings::now().light.retro() {
            return out;
        }
        for i in self.scene.visible_chain() {
            let f = &self.scene.filters[i];
            let Some(pass) = screen_pass_index(&f.shader.pass) else { continue };
            let s = &f.shader;
            // `UseImage`: sampler 1 (the filters here bind one image), sized `Width x Height * scale`; a power-of-two image wraps,
            // the others clamp (`ScreenShaderData.Apply`).
            let mut image_size = [[px.0 as f32, px.1 as f32], [1.0, 1.0], [1.0, 1.0], [1.0, 1.0]];
            let mut images = [None, None, None];
            let mut sampler = MiscSampler::LinearWrap;
            // `WaterShaderData.Apply`: image 1 is the distortion target (`_noDistortionTexture` without ripples), image 2 `Main.waterTarget`.
            // Without water in view a neutral pair makes the pass the identity.
            let mut at = (match s.kind {
                trs_present::filter_state::ShaderKind::MoonLord { aim_at_player: true } => v.camera,
                trs_present::filter_state::ShaderKind::MoonLord { .. } => self.moon_target.unwrap_or_default(),
                _ => s.target,
            }, s.image_offset);
            if s.pass == "FilterWaterDistortion" {
                if let Some(w) = &self.water {
                    (images[1], images[2]) = (Some(w.waves.0), Some(w.water.0));
                    (image_size[2], image_size[3]) = (w.waves.1, w.water.1);
                    at = ([tl[0] - w.water.2[0], tl[1] - w.water.2[1]], [tl[0] - w.waves.2[0], tl[1] - w.waves.2[1]]);
                } else if let Some((nodist, nowater)) = self.water_standins {
                    images[1] = Some(nodist);
                    images[2] = Some(nowater);
                }
            }
            if let Some(name) = &s.images[0] {
                if let Some(&(id, (w, h))) = self.images.get(name) {
                    images[0] = Some(id);
                    image_size[1] = [w as f32 * s.image_scale[0], h as f32 * s.image_scale[1]];
                    if !((w as u32).is_power_of_two() && (h as u32).is_power_of_two()) {
                        sampler = MiscSampler::LinearClamp;
                    }
                }
            }
            let params = ScreenParams {
                color: s.color,
                secondary_color: s.secondary,
                opacity: s.combined_opacity(),
                intensity: s.intensity,
                progress: s.progress,
                zoom: [zoom, zoom],
                screen_resolution: [w, h],
                screen_position: tl,
                target_position: at.0,
                scene_offset: [0.0, 0.0],
                image_offset: at.1,
                image_size,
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
                images,
                scene_sampler: MiscSampler::LinearClamp,
                image_sampler: sampler,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Visual follow-up, item 10: the water distortion pass reads sampler 2 (the distortion target) and sampler 3 (`Main.waterTarget`).
    /// Unbound they read as the white stand-in, which the pass takes for "all water, strong distortion" and lifts the frame toward
    /// blue (a noon sky pixel of (68, 72, 245) came out (83, 87, 255)). The draw carries the neutral pair instead.
    #[test]
    fn the_water_pass_gets_the_neutral_distortion_and_an_empty_water_target() {
        assert_eq!(NO_DISTORTION_PIXEL, [127, 127, 0, 255]);
        assert_eq!(NO_WATER_PIXEL[3], 0);
        let mut layer = FilterLayer { scene: FilterScene::vanilla(), keep: SceneKeep::new(0.0), accumulator: 0.0, ticks: 0, images: HashMap::new(), npc_centres: [[0.0; 2]; 5], moon_target: None, facts: SceneFacts::default(), water_standins: Some((MiscImageId(7), MiscImageId(8))), water: None };
        let v = WorldView::new(trs_world::World::new(40, 40), 1);
        layer.advance(&v, (1920, 1018), Duration::from_millis(100));
        let draws = layer.draws(&v, (1920, 1018), 0.0);
        let water = screen_pass_index("FilterWaterDistortion").unwrap();
        let d = draws.iter().find(|d| d.pass == water).expect("the water pass is in the visible chain by default (WaveQuality 2)");
        assert_eq!(d.images[1], Some(MiscImageId(7)));
        assert_eq!(d.images[2], Some(MiscImageId(8)));
    }

    /// The pass on the CPU reference (`screen_draw::run_pixel_tinted`, the same code the device pass is checked against) over a noon sky
    /// pixel (68, 72, 245) from `Background_0`: with the neutral pair it is the identity (the pass lerps by the water mask, 0 here);
    /// with the old white stand-ins the pixel is pulled toward the distorted, brightened sample (control: it must differ).
    #[test]
    fn the_water_pass_is_the_identity_without_water_and_the_old_white_stand_in_was_not() {
        use trs_present::dye_draw::ImageTex;
        fn tex(rgba: &[u8]) -> ImageTex<'_> {
            ImageTex { width: 1, height: 1, rgba }
        }
        let scene = [68u8, 72, 245, 255];
        let noise: Vec<u8> = vec![200, 90, 30, 255];
        let run = |nodist: [u8; 4], water: [u8; 4]| {
            let params = ScreenParams {
                color: [1.0; 3],
                secondary_color: [1.0; 3],
                opacity: 1.0,
                intensity: 0.75,
                progress: 3.7,
                zoom: [1.0, 1.0],
                screen_resolution: [1920.0, 1018.0],
                screen_position: [33000.0, 3262.0],
                target_position: [0.0, 0.0],
                scene_offset: [0.0, 0.0],
                image_offset: [0.0, 0.0],
                image_size: [[1920.0, 1018.0], [1.0, 1.0], [1.0, 1.0], [1.0, 1.0]],
                direction: [0.0, 0.0],
                scene_size: [1920.0, 1018.0],
                time: 0.0,
                multi_chunk_scene: false,
            };
            let (sc, no, nd, wa) = (tex(&scene), tex(&noise), tex(&nodist), tex(&water));
            let pass = screen_pass_index("FilterWaterDistortion").unwrap();
            trs_present::screen_draw::run_pixel_tinted(pass, &params, [0.5, 0.5], [1.0; 4], &sc, [&no, &nd, &wa]).unwrap()
        };
        let neutral = run(NO_DISTORTION_PIXEL, NO_WATER_PIXEL);
        for c in 0..3 {
            assert!((i32::from(neutral[c]) - i32::from(scene[c])).abs() <= 1, "channel {c}: {neutral:?} vs {scene:?}");
        }
        let white = run([255; 4], [255; 4]);
        assert!((0..3).any(|c| (i32::from(white[c]) - i32::from(scene[c])).abs() > 4), "control: the white stand-ins changed nothing ({white:?})");
    }
}
