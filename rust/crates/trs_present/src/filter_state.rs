//! Plan 69, 7g5 s5: the screen filters and overlays (`Filters.Scene`, `Overlays.Scene`) as data and logic: the registry that mods
//! add to, the activation list and the fades (`FilterManager`, `OverlayManager`), the parameters the scene logic decides each tick
//! (`SceneState.ApplyVisuals`, `ManageSpecialBiomeVisuals`) and the per-filter `Update` of the `ScreenShaderData` subclasses
//! (`BloodMoon`, `Sepia`, `Sandstorm`, `Blizzard`), and the chain the frame applies (`FilterManager.EndCapture`).
//!
//! Compared per input state against vanilla's own code run by the probe (`FILTER_SWEEP=1`, `examples/filter_state_check.rs`).
//!
//! How a mod adds a filter (PLATFORM_ARCHITECTURE.md §10): `FilterScene::bind_filter(FilterDef { name, pass, priority, .. })` at load,
//! then `activate(name, position)` / `deactivate(name)` and per-tick `Use*` calls through `shader_mut(name)`. The pass is named by its
//! ScreenShader pass name (`trs_render::screen_pass_index`); a mod filter with its own pass needs the renderer to hold that pass.
//!
//! Inputs that are the local player's or the camera's (user decisions, none taken; the checker feeds them as the probe sets them):
//! `Main.SceneMetrics` (the scene around the local player: zones, tower and Moon Lord positions, monolith state, `Center`,
//! `TileCenter`, `BehindBackwall`), the perspective player's shader flags and `sunScorchCounter`, `Main.screenPosition` and
//! `screenHeight`, `Main.tileColor`, the deerclops-near-screen test (`NPC.IsADeerclopsNearScreen`, false here), and the focus flag
//! (`FocusHelper.UpdateVisualEffects`, which gates the drift of the sandstorm and blizzard textures). The tick length `dt` and the
//! hourly clock are inputs too; the client supplies none of them, the snapshot does.

use crate::sky_registry::EffectPriority;

pub type V2 = [f32; 2];
pub type V3 = [f32; 3];

/// The `ScreenShaderData` subclass of a filter (its `Update` and `Apply` rules).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderKind {
    Screen,
    BloodMoon,
    Sepia,
    Sandstorm,
    Blizzard,
    Water,
    /// `MoonLordScreenShaderData` (`aimAtPlayer`).
    MoonLord { aim_at_player: bool },
}

/// One registered filter: its name, ScreenShader pass, priority and the parameter defaults its constructor chain sets.
#[derive(Clone, Debug, PartialEq)]
pub struct FilterDef {
    pub name: String,
    pub pass: String,
    pub priority: EffectPriority,
    pub kind: ShaderKind,
    pub color: V3,
    pub secondary: V3,
    pub opacity: f32,
    pub intensity: f32,
    /// `UseImage` names for samplers 1-3 (`None` is unbound).
    pub images: [Option<String>; 3],
    pub image_scale: V2,
}

impl FilterDef {
    pub fn new(name: &str, pass: &str, priority: EffectPriority, kind: ShaderKind) -> Self {
        FilterDef { name: name.into(), pass: pass.into(), priority, kind, color: [1.0; 3], secondary: [1.0; 3], opacity: 1.0, intensity: 1.0, images: [None, None, None], image_scale: [1.0, 1.0] }
    }
    fn color(mut self, c: V3) -> Self {
        self.color = c;
        self
    }
    fn secondary(mut self, c: V3) -> Self {
        self.secondary = c;
        self
    }
    fn opacity(mut self, v: f32) -> Self {
        self.opacity = v;
        self
    }
    fn intensity(mut self, v: f32) -> Self {
        self.intensity = v;
        self
    }
    fn image(mut self, name: &str) -> Self {
        self.images[0] = Some(name.into());
        self
    }
    fn scale(mut self, s: V2) -> Self {
        self.image_scale = s;
        self
    }
}

/// `ScreenShaderData`'s state: the parameters the pass reads (`uColor`.. as the `Use*` calls set them).
#[derive(Clone, Debug, PartialEq)]
pub struct ShaderData {
    pub kind: ShaderKind,
    pub pass: String,
    pub color: V3,
    pub secondary: V3,
    /// `_uOpacity` and `_globalOpacity` (the draw reads `CombinedOpacity` = their product).
    pub opacity: f32,
    pub global_opacity: f32,
    pub intensity: f32,
    pub progress: f32,
    pub target: V2,
    pub direction: V2,
    pub image_offset: V2,
    pub images: [Option<String>; 3],
    pub image_scale: V2,
    /// `SandstormShaderData` and `BlizzardShaderData`: `_texturePosition`; Blizzard's smoothed `windSpeed`.
    pub texture_position: V2,
    pub wind_speed: f32,
}

impl ShaderData {
    fn new(d: &FilterDef) -> Self {
        ShaderData {
            kind: d.kind,
            pass: d.pass.clone(),
            color: d.color,
            secondary: d.secondary,
            opacity: d.opacity,
            global_opacity: 1.0,
            intensity: d.intensity,
            progress: 0.0,
            target: [1.0, 1.0],
            direction: [0.0, 1.0],
            image_offset: [0.0, 0.0],
            images: d.images.clone(),
            image_scale: d.image_scale,
            texture_position: [0.0, 0.0],
            wind_speed: 0.1,
        }
    }
    pub fn combined_opacity(&self) -> f32 {
        self.opacity * self.global_opacity
    }
}

/// `Terraria.Graphics.Effects.Filter`.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    pub name: String,
    pub priority: EffectPriority,
    pub active: bool,
    pub opacity: f32,
    pub hidden: bool,
    pub shader: ShaderData,
}

impl Filter {
    /// `Filter.IsVisible`.
    pub fn is_visible(&self) -> bool {
        self.shader.combined_opacity() > 0.0 && !self.hidden
    }
}

/// `OverlayMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayMode {
    Inactive,
    FadeIn,
    Active,
    FadeOut,
}

/// `Terraria.Graphics.Effects.SimpleOverlay`.
#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    pub name: String,
    pub priority: EffectPriority,
    pub mode: OverlayMode,
    pub opacity: f32,
    pub target: V2,
    pub shader: ShaderData,
}

impl Overlay {
    /// `SimpleOverlay.IsVisible`: the shader's own opacity times the overlay's (`Draw` writes the global opacity first; the
    /// recorded value is the one `Update` left, as vanilla's own `IsVisible` reads it).
    pub fn is_visible(&self) -> bool {
        self.shader.combined_opacity() > 0.0
    }
}

/// `Utils.GetLerpValue` (clamped or not).
fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    (t - from) / (to - from)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Utils.Remap` (clamped).
fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp(to_min, to_max, get_lerp_value(from_min, from_max, v, true))
}

/// `Utils.SmoothStep(float, float, float)`: a clamped linear ramp.
fn smooth_step(min: f32, max: f32, x: f32) -> f32 {
    ((x - min) / (max - min)).clamp(0.0, 1.0)
}

fn lerp3(a: V3, b: V3, t: f32) -> V3 {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

fn dist_sq(a: V2, b: V2) -> f32 {
    let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
    dx * dx + dy * dy
}

/// What the scene logic reads each tick (module docs: the local-player and camera values are listed there).
#[derive(Clone, Debug, PartialEq)]
pub struct FilterInputs {
    // SceneMetrics
    pub tile_center: [i32; 2],
    pub center: V2,
    pub zone_rain: bool,
    pub zone_snow: bool,
    pub zone_desert: bool,
    /// `Sandstorm.ShowSandstormVisuals()` (happening, in a sandstorm zone, a desert background, no background delay).
    pub sandstorm_visible: bool,
    /// `ClosestNPCPosition` of 493 (Stardust), 507 (Nebula), 422 (Vortex), 517 (Solar) and 398 (Moon Lord): (0, 0) when none.
    pub tower_stardust: V2,
    pub tower_nebula: V2,
    pub tower_vortex: V2,
    pub tower_solar: V2,
    pub moon_lord: V2,
    pub active_monolith: i32,
    pub blood_moon_monolith: bool,
    pub noir_monolith: bool,
    pub crt_monolith: bool,
    pub retro_monolith: bool,
    pub radio_monolith: bool,
    pub behind_backwall: bool,
    pub graveyard_tiles: i32,
    pub zone_shimmer: bool,
    // The perspective player
    pub p_vortex: bool,
    pub p_nebula: bool,
    pub p_stardust: bool,
    pub p_solar: bool,
    pub p_moon_lord: bool,
    pub p_blood_moon: bool,
    pub p_dont_starve: bool,
    pub p_noir: bool,
    pub p_crt: bool,
    pub p_retro: bool,
    pub sun_scorch: i32,
    // Main
    pub blood_moon: bool,
    pub day_time: bool,
    pub time: f64,
    pub wind_speed_current: f32,
    pub cloud_alpha: f32,
    pub max_raining: f32,
    pub sandstorm_severity: f32,
    pub use_storm_effects: bool,
    pub use_heat_distortion: bool,
    pub only_dont_starve_world: bool,
    pub remix_world: bool,
    pub wave_quality: i32,
    pub moon_phase: i32,
    pub screen_position: V2,
    pub screen_height: i32,
    pub tile_color: [u8; 3],
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub world_surface: f64,
    pub rock_layer: f64,
    pub global_time: f32,
    /// `FocusHelper.UpdateVisualEffects`.
    pub update_visual_effects: bool,
    /// `NPC.IsADeerclopsNearScreen()`.
    pub deerclops_near: bool,
    /// `Main.shimmerAlpha` as `Filter.Update` reads it (BloodMoon's opacity): the value `SceneKeep` holds when the tick starts.
    pub shimmer_alpha_for_filters: f32,
}

/// The state `SceneState` and `Main` keep between ticks.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneKeep {
    pub outside_backing: f32,
    pub outside: f32,
    pub deerclops_smoothed: f32,
    pub shimmer_alpha: f32,
    pub shimmer_darken: f32,
    pub shimmer_brighten_delay: f32,
    pub graveyard: f32,
    pub skip_transitions: bool,
}

impl SceneKeep {
    /// `SceneState.Reset` and `Main`'s starting values for the fields it moves.
    pub fn new(shimmer_alpha: f32) -> Self {
        SceneKeep { outside_backing: 1.0, outside: 1.0, deerclops_smoothed: 0.0, shimmer_alpha, shimmer_darken: 0.0, shimmer_brighten_delay: 0.0, graveyard: 0.0, skip_transitions: true }
    }
}

/// `Filters.Scene` and `Overlays.Scene`.
#[derive(Clone, Debug)]
pub struct FilterScene {
    pub filters: Vec<Filter>,
    /// The active list (`_activeFilters`): indices into `filters`, in `OnActivate`'s order.
    list: Vec<usize>,
    active_count: i32,
    pub filter_limit: i32,
    pub priority_threshold: EffectPriority,
    pub overlays: Vec<Overlay>,
    /// `_activeOverlays`: one list per priority.
    overlay_lists: [Vec<usize>; 5],
    overlay_count: i32,
}

#[derive(Debug, PartialEq, Eq)]
pub struct MissingEffect(pub String);

impl Default for FilterScene {
    fn default() -> Self {
        FilterScene { filters: Vec::new(), list: Vec::new(), active_count: 0, filter_limit: 16, priority_threshold: EffectPriority::VeryLow, overlays: Vec::new(), overlay_lists: Default::default(), overlay_count: 0 }
    }
}

/// The 27 filters and 2 overlays `ScreenEffectInitializer.Load` binds, with the defaults of their constructor chains.
pub fn vanilla_defs() -> (Vec<FilterDef>, Vec<FilterDef>) {
    use EffectPriority::*;
    use ShaderKind::*;
    let f = FilterDef::new;
    let filters = vec![
        f("Nebula", "FilterTower", High, Screen).color([1.0, 0.0, 0.9]).opacity(0.35),
        f("Solar", "FilterTower", High, Screen).color([1.0, 0.7, 0.0]).opacity(0.3),
        f("Stardust", "FilterTower", High, Screen).color([0.0, 0.5, 1.0]).opacity(0.5),
        f("Vortex", "FilterTower", High, Screen).color([0.0, 0.7, 0.7]).opacity(0.5),
        f("MonolithNebula", "FilterMiniTower", Medium, Screen).color([1.0, 0.0, 0.9]).opacity(0.35),
        f("MonolithSolar", "FilterMiniTower", Medium, Screen).color([1.0, 0.7, 0.0]).opacity(0.3),
        f("MonolithStardust", "FilterMiniTower", Medium, Screen).color([0.0, 0.5, 1.0]).opacity(0.5),
        f("MonolithVortex", "FilterMiniTower", Medium, Screen).color([0.0, 0.7, 0.7]).opacity(0.5),
        f("MoonLord", "FilterMoonLord", VeryHigh, MoonLord { aim_at_player: false }),
        f("MoonLordShake", "FilterMoonLordShake", VeryHigh, MoonLord { aim_at_player: false }),
        f("MonolithMoonLord", "FilterMoonLord", Medium, MoonLord { aim_at_player: true }),
        f("Graveyard", "FilterGraveyard", Medium, Screen),
        f("testInvert", "FilterInvert", VeryHigh, Screen),
        f("BloodMoon", "FilterBloodMoon", Medium, BloodMoon).color([2.0, -0.8, -0.6]),
        f("Sepia", "FilterSepia", Medium, Sepia).image("Images/DSTNoise").intensity(1.0),
        f("Noir", "FilterNoir", Medium, Screen).image("Images/NoirNoise").intensity(1.0),
        f("Sandstorm", "FilterSandstormForeground", High, Sandstorm).color([1.1, 1.0, 0.5]).secondary([0.7, 0.5, 0.3]).image("Images/Misc/noise").intensity(0.4),
        f("Blizzard", "FilterBlizzardForeground", High, Blizzard).color([1.0, 1.0, 1.0]).secondary([0.7, 0.7, 1.0]).image("Images/Misc/noise").intensity(0.4).scale([3.0, 0.75]),
        f("HeatDistortion", "FilterHeatDistortion", Low, Screen).image("Images/Misc/noise").intensity(4.0),
        f("WaterDistortion", "FilterWaterDistortion", VeryHigh, Water).intensity(1.0).image("Images/Misc/noise"),
        f("CrystalDestructionColor", "FilterCrystalDestructionColor", VeryHigh, Screen).color([1.0, 0.0, 0.75]).intensity(1.0).opacity(0.8),
        f("CrystalDestructionVortex", "FilterCrystalDestructionVortex", VeryHigh, Screen).image("Images/Misc/noise"),
        f("CrystalWin", "FilterCrystalWin", VeryHigh, Screen),
        f("Test", "FilterTest", VeryHigh, Screen),
        f("Test2", "FilterTest2", VeryHigh, Screen),
        f("CRT", "FilterCRT", VeryHigh, Screen),
        f("Test3", "FilterTest3", VeryHigh, Screen).image("Images/Extra_156"),
    ];
    let overlays = vec![
        f("Sandstorm", "FilterSandstormBackground", High, Sandstorm).color([1.1, 1.0, 0.5]).secondary([0.7, 0.5, 0.3]).image("Images/Misc/noise").intensity(0.4),
        f("Blizzard", "FilterBlizzardBackground", High, Blizzard).color([1.0, 1.0, 1.0]).secondary([0.7, 0.7, 1.0]).image("Images/Misc/noise").intensity(0.4).scale([3.0, 0.75]),
    ];
    (filters, overlays)
}

impl FilterScene {
    /// A scene with vanilla's registrations (`ScreenEffectInitializer.Load`).
    pub fn vanilla() -> Self {
        let mut s = FilterScene::default();
        let (filters, overlays) = vanilla_defs();
        for d in filters {
            s.bind_filter(d);
        }
        for d in overlays {
            s.bind_overlay(d);
        }
        s
    }

    /// Binds a filter (`Filters.Scene[name] = new Filter(shader, priority)`); a mod adds its filters this way. A name bound again
    /// replaces the filter (and takes it out of the active list, as a fresh object would not be in it).
    pub fn bind_filter(&mut self, d: FilterDef) {
        let filter = Filter { name: d.name.clone(), priority: d.priority, active: false, opacity: 0.0, hidden: false, shader: ShaderData::new(&d) };
        match self.filters.iter().position(|f| f.name == d.name) {
            Some(i) => {
                if self.list.contains(&i) {
                    if self.filters[i].priority >= self.priority_threshold {
                        self.active_count -= 1;
                    }
                    self.list.retain(|&j| j != i);
                }
                self.filters[i] = filter;
            }
            None => self.filters.push(filter),
        }
    }

    /// Binds an overlay (`Overlays.Scene[name] = new SimpleOverlay(.., shader, priority, layer)`).
    pub fn bind_overlay(&mut self, d: FilterDef) {
        let overlay = Overlay { name: d.name.clone(), priority: d.priority, mode: OverlayMode::Inactive, opacity: 0.0, target: [0.0, 0.0], shader: ShaderData::new(&d) };
        match self.overlays.iter().position(|o| o.name == d.name) {
            Some(i) => {
                let p = self.overlays[i].priority as usize;
                if self.overlay_lists[p].contains(&i) {
                    self.overlay_lists[p].retain(|&j| j != i);
                    self.overlay_count -= 1;
                }
                self.overlays[i] = overlay;
            }
            None => self.overlays.push(overlay),
        }
    }

    pub fn filter_index(&self, name: &str) -> Option<usize> {
        self.filters.iter().position(|f| f.name == name)
    }

    pub fn overlay_index(&self, name: &str) -> Option<usize> {
        self.overlays.iter().position(|o| o.name == name)
    }

    /// The shader of a filter, for the `Use*` calls of the game's logic.
    pub fn shader_mut(&mut self, name: &str) -> Option<&mut ShaderData> {
        let i = self.filter_index(name)?;
        Some(&mut self.filters[i].shader)
    }

    /// The names of the filters in the active list, in order.
    pub fn active_names(&self) -> Vec<&str> {
        self.list.iter().map(|&i| self.filters[i].name.as_str()).collect()
    }

    /// The list position of a filter.
    pub fn list_position(&self, name: &str) -> Option<usize> {
        let i = self.filter_index(name)?;
        self.list.iter().position(|&j| j == i)
    }

    /// `FilterManager.OnActivate`.
    fn on_activate(&mut self, i: usize) {
        let priority = self.filters[i].priority;
        if self.list.contains(&i) {
            if self.filters[i].active {
                return;
            }
            if priority >= self.priority_threshold {
                self.active_count -= 1;
            }
            self.list.retain(|&j| j != i);
        } else {
            self.filters[i].opacity = 0.0;
        }
        if priority >= self.priority_threshold {
            self.active_count += 1;
        }
        if self.list.is_empty() {
            self.list.push(i);
            return;
        }
        for pos in 0..self.list.len() {
            let other = self.list[pos];
            if priority <= self.filters[other].priority {
                self.list.insert(pos + 1, i);
                return;
            }
        }
        self.list.push(i);
    }

    /// `Filters.Scene.Activate(name, position)`: `OnActivate`, then `Filter.Activate`.
    pub fn activate(&mut self, name: &str, position: V2) -> Result<(), MissingEffect> {
        let i = self.filter_index(name).ok_or_else(|| MissingEffect(name.into()))?;
        self.on_activate(i);
        let f = &mut self.filters[i];
        f.shader.global_opacity = f.opacity;
        f.shader.target = position;
        f.active = true;
        Ok(())
    }

    /// `Filters.Scene.Deactivate(name)` (the manager's `OnDeactivate` is empty): `Filter.Deactivate`.
    pub fn deactivate(&mut self, name: &str) -> Result<(), MissingEffect> {
        let i = self.filter_index(name).ok_or_else(|| MissingEffect(name.into()))?;
        self.filters[i].active = false;
        Ok(())
    }

    /// `OverlayManager.OnActivate`, then `SimpleOverlay.Activate`.
    pub fn activate_overlay(&mut self, name: &str, position: V2) -> Result<(), MissingEffect> {
        let i = self.overlay_index(name).ok_or_else(|| MissingEffect(name.into()))?;
        let p = self.overlays[i].priority as usize;
        let mode = self.overlays[i].mode;
        if mode != OverlayMode::FadeIn && mode != OverlayMode::Active {
            if mode == OverlayMode::FadeOut {
                self.overlay_lists[p].retain(|&j| j != i);
                self.overlay_count -= 1;
            } else {
                self.overlays[i].opacity = 0.0;
            }
            let others: Vec<usize> = self.overlay_lists[p].clone();
            for j in others {
                self.overlays[j].mode = OverlayMode::FadeOut;
            }
            self.overlay_lists[p].push(i);
            self.overlay_count += 1;
        }
        self.overlays[i].target = position;
        self.overlays[i].mode = OverlayMode::FadeIn;
        Ok(())
    }

    /// `FilterManager.Update`: each filter in the list updates its shader (when inside the filter limit) and fades; a filter that is
    /// inactive and at 0 leaves the list. `dt` is `gameTime.ElapsedGameTime.TotalSeconds` as a float.
    pub fn update_filters(&mut self, dt: f32, w: &FilterInputs) {
        let order: Vec<usize> = self.list.clone();
        let mut num = 0;
        for i in order {
            let mut flag = false;
            if self.filters[i].priority >= self.priority_threshold {
                num += 1;
                if num > self.active_count - self.filter_limit {
                    let f = &mut self.filters[i];
                    f.shader.global_opacity = f.opacity;
                    update_shader(&mut f.shader, dt, w);
                    flag = true;
                }
            }
            let f = &mut self.filters[i];
            if f.active && flag {
                f.opacity = (f.opacity + dt * 1.0).min(1.0);
            } else {
                f.opacity = (f.opacity - dt * 1.0).max(0.0);
            }
            if !f.active && f.opacity == 0.0 {
                if f.priority >= self.priority_threshold {
                    self.active_count -= 1;
                }
                self.list.retain(|&j| j != i);
            }
        }
    }

    /// `OverlayManager.Update`.
    pub fn update_overlays(&mut self, dt: f32, w: &FilterInputs) {
        for p in 0..5 {
            let order: Vec<usize> = self.overlay_lists[p].clone();
            for i in order {
                update_shader(&mut self.overlays[i].shader, dt, w);
                let o = &mut self.overlays[i];
                match o.mode {
                    OverlayMode::Active => o.opacity = (o.opacity + dt * 1.0).min(1.0),
                    OverlayMode::FadeIn => {
                        o.opacity += dt * 1.0;
                        if o.opacity >= 1.0 {
                            o.opacity = 1.0;
                            o.mode = OverlayMode::Active;
                        }
                    }
                    OverlayMode::FadeOut => {
                        o.opacity -= dt * 1.0;
                        if o.opacity <= 0.0 {
                            o.opacity = 0.0;
                            o.mode = OverlayMode::Inactive;
                            self.overlay_lists[p].retain(|&j| j != i);
                            self.overlay_count -= 1;
                        }
                    }
                    OverlayMode::Inactive => {}
                }
            }
        }
    }

    /// The filters the frame applies, in order (`FilterManager.EndCapture`): the list's filters at or above the threshold, the last
    /// `filter_limit` of them, that are visible. Each reads the one before; the first reads the captured scene.
    pub fn visible_chain(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let mut num = 0;
        for &i in &self.list {
            let f = &self.filters[i];
            if f.priority >= self.priority_threshold {
                num += 1;
                if num > self.active_count - self.filter_limit && f.is_visible() {
                    out.push(i);
                }
            }
        }
        out
    }

    /// The Moon Lord countdown's shake (`Main.Update`, Main.cs 66470-66487): active with the intensity while `countdown > 0`,
    /// deactivated when it is over. `player_pos` is `Main.player[myPlayer].position` (a local-player value: the caller's).
    pub fn moon_lord_shake(&mut self, countdown: i32, max_countdown: i32, player_pos: V2) {
        if countdown > 0 {
            let c = countdown as f32;
            let mut num5 = (((c / 60f32 * 0.5f32) as f64).sin() as f32 * 2f32).clamp(0.0, 1.0);
            num5 *= 0.75f32 - 0.5f32 * (c / max_countdown as f32);
            if self.filters[self.filter_index("MoonLordShake").unwrap()].active == false {
                let _ = self.activate("MoonLordShake", player_pos);
            }
            self.shader_mut("MoonLordShake").unwrap().intensity = num5;
        } else if self.filters[self.filter_index("MoonLordShake").unwrap()].active {
            let _ = self.deactivate("MoonLordShake");
        }
    }

    /// The Old One's Army crystal explosion (`Projectile.cs` 37016-37028): both filters on, their intensity from `localAI[0]`.
    pub fn crystal_destruction(&mut self, local_ai0: f32, center: V2) {
        for name in ["CrystalDestructionVortex", "CrystalDestructionColor"] {
            if !self.filters[self.filter_index(name).unwrap()].active {
                let _ = self.activate(name, [0.0, 0.0]);
            }
        }
        let num = 1f32.min(local_ai0 / 120f32);
        self.shader_mut("CrystalDestructionColor").unwrap().intensity = num;
        let v = self.shader_mut("CrystalDestructionVortex").unwrap();
        v.intensity = num * 2f32;
        v.progress = 0.0;
        v.target = center;
    }

    /// A lunar pillar's draw sets its filter's intensity and progress (`Main.cs` 24541-24593): `strength` is
    /// `NPC.ShieldStrengthTower*`, `ai3` the pillar's `ai[3]`. Shielded: `1 + num` (the pulse right after the shield rises), no progress;
    /// unshielded with `ai[3] > 0` (the shield breaking): `min(5, 15 * ai3 / 120) + 1` and progress `ai3 / 120`; else 0 and 0.
    pub fn pillar_shield(&mut self, key: &str, strength: i32, ai3: f32) {
        let (intensity, progress) = if strength > 0 {
            let num319 = if ai3 > 0.0 && ai3 <= 30.0 { 1f32 - ai3 / 30f32 } else { 0f32 };
            (1f32 + num319, 0f32)
        } else if ai3 > 0.0 {
            let num320 = ai3 / 120f32;
            ((5f32).min(15f32 * num320) + 1f32, num320)
        } else {
            (0f32, 0f32)
        };
        if let Some(s) = self.shader_mut(key) {
            s.intensity = intensity;
            s.progress = progress;
        }
    }

    /// The Eternia crystal's win flash (`Main.cs` 24310-24320, while its `ai[1] == 2`): `CrystalWin` on at the crystal's centre,
    /// its progress from `ai[0]` after the first tick.
    pub fn crystal_win(&mut self, ai0: f32, center: V2) {
        let progress = (ai0 / 450f32).clamp(0.0, 1.0);
        if !self.filters[self.filter_index("CrystalWin").unwrap()].active {
            let _ = self.activate("CrystalWin", center);
        } else {
            self.shader_mut("CrystalWin").unwrap().progress = progress;
        }
        self.shader_mut("CrystalWin").unwrap().target = center;
    }

    /// `ManageSpecialBiomeVisuals`, the filter and overlay half (the sky half is `sky_registry`'s).
    fn manage(&mut self, name: &str, in_zone: bool, source: V2, always_instant: bool, skip: bool) {
        if let Some(i) = self.filter_index(name) {
            if in_zone != self.filters[i].active {
                if in_zone {
                    let _ = self.activate(name, source);
                } else {
                    self.filters[i].active = false;
                }
            } else if in_zone {
                self.filters[i].shader.target = source;
            }
        }
        if let Some(j) = self.overlay_index(name) {
            if in_zone != (self.overlays[j].mode != OverlayMode::Inactive) {
                if in_zone {
                    let _ = self.activate_overlay(name, source);
                } else {
                    self.overlays[j].mode = OverlayMode::FadeOut;
                }
            }
        }
        if always_instant || skip {
            if let Some(i) = self.filter_index(name) {
                self.filters[i].opacity = if in_zone { 1.0 } else { 0.0 };
            }
            if let Some(j) = self.overlay_index(name) {
                self.overlays[j].opacity = if in_zone { 1.0 } else { 0.0 };
            }
        }
    }

    /// `SceneState.ApplyVisuals` as far as the filters and overlays go: `UpdateGraveyard`, `UpdateShimmer`, the biome activation calls
    /// and the parameters of Graveyard, Noir, WaterDistortion, Sandstorm, HeatDistortion and Blizzard. `k` is the state it keeps.
    pub fn apply_visuals(&mut self, k: &mut SceneKeep, w: &FilterInputs) {
        let skip = k.skip_transitions;
        let mv = |value: &mut f32, target: f32, inc: f32, dec: f32| {
            if skip {
                *value = target;
            } else if *value < target {
                *value = (*value + inc).min(target);
            } else if *value > target {
                *value = (*value - dec).max(target);
            }
        };
        // UpdateGraveyard
        let lerp_value = get_lerp_value(16.0, 36.0, w.graveyard_tiles as f32, true);
        mv(&mut k.graveyard, lerp_value, 0.02, 0.1);
        // UpdateShimmer (the monolith state, the player's shimmer flags and `shimmering` are not inputs: false)
        if w.zone_shimmer {
            mv(&mut k.shimmer_alpha, 1.0, 0.025, 0.025);
            if k.shimmer_alpha >= 0.5 {
                mv(&mut k.shimmer_darken, 1.0, 0.025, 0.025);
                k.shimmer_brighten_delay = 4.0;
            }
        } else {
            mv(&mut k.shimmer_darken, 0.0, 0.05, 0.05);
            if k.shimmer_darken == 0.0 {
                mv(&mut k.shimmer_brighten_delay, 0.0, 1.0, 1.0);
            }
            if k.shimmer_brighten_delay == 0.0 {
                mv(&mut k.shimmer_alpha, 0.0, 0.05, 0.05);
            }
        }
        let rain_snow = w.zone_rain && w.zone_snow;
        let flag2 = w.tile_center[1] > w.max_tiles_y - 320;
        let flag3 = (w.tile_center[1] as f64) < w.world_surface && w.zone_desert && !w.zone_rain && !w.sandstorm_visible_zone();
        // `WithinRangeOfNPC`: `(double)DistanceSquared <= range * range` (range is a double)
        let within = |p: V2| p != [0.0, 0.0] && (dist_sq(w.center, p) as f64) <= 4000.0f64 * 4000.0f64;
        let (c_stardust, c_nebula, c_vortex, c_solar) = (within(w.tower_stardust), within(w.tower_nebula), within(w.tower_vortex), within(w.tower_solar));
        let up = |p: V2| [p[0] - 0.0, p[1] - 10.0];
        self.manage("Stardust", c_stardust, up(w.tower_stardust), false, skip);
        self.manage("Nebula", c_nebula, up(w.tower_nebula), false, skip);
        self.manage("Vortex", c_vortex, up(w.tower_vortex), false, skip);
        self.manage("Solar", c_solar, up(w.tower_solar), false, skip);
        self.manage("MoonLord", w.moon_lord != [0.0, 0.0], [0.0, 0.0], false, skip);
        let flag4 = c_solar || c_vortex || c_nebula || c_stardust;
        self.manage("MonolithVortex", (!flag4 && w.active_monolith == 0) || w.p_vortex, [0.0, 0.0], false, skip);
        self.manage("MonolithNebula", (!flag4 && w.active_monolith == 1) || w.p_nebula, [0.0, 0.0], false, skip);
        self.manage("MonolithStardust", (!flag4 && w.active_monolith == 2) || w.p_stardust, [0.0, 0.0], false, skip);
        self.manage("MonolithSolar", (!flag4 && w.active_monolith == 3) || w.p_solar, [0.0, 0.0], false, skip);
        self.manage("MonolithMoonLord", (!flag4 && w.active_monolith == 4) || w.p_moon_lord, [0.0, 0.0], false, skip);
        self.manage("BloodMoon", w.blood_moon || w.blood_moon_monolith || w.p_blood_moon, [0.0, 0.0], false, skip);
        let flag5 = w.use_storm_effects & rain_snow;
        let _ = flag5;
        self.manage("Blizzard", w.use_storm_effects & rain_snow, [0.0, 0.0], false, skip);
        self.manage("Sandstorm", w.use_storm_effects && w.sandstorm_visible, [0.0, 0.0], false, skip);
        let flag7 = (flag2 | flag3) || w.sun_scorch > 0;
        self.manage("HeatDistortion", w.use_heat_distortion & flag7, [0.0, 0.0], false, skip);
        self.manage("Graveyard", k.graveyard > 0.0, [0.0, 0.0], false, skip);
        self.manage("Sepia", w.only_dont_starve_world ^ (w.p_dont_starve || w.radio_monolith), [0.0, 0.0], false, skip);
        self.manage("Noir", w.noir_monolith || w.p_noir, [0.0, 0.0], false, skip);
        self.manage("CRT", w.crt_monolith || w.p_crt, [0.0, 0.0], false, skip);
        self.manage("Test2", w.retro_monolith || w.p_retro, [0.0, 0.0], false, skip);
        self.manage("WaterDistortion", w.wave_quality > 0, [0.0, 0.0], false, skip);
        let tile_color_v3 = [w.tile_color[0] as f32 / 255.0, w.tile_color[1] as f32 / 255.0, w.tile_color[2] as f32 / 255.0];
        if self.filters[self.filter_index("Graveyard").unwrap()].active {
            let progress = lerp(0.0, 0.75, k.graveyard);
            let s = self.shader_mut("Graveyard").unwrap();
            s.target = w.center;
            s.progress = progress;
            s.intensity = 1.2;
        }
        if self.filters[self.filter_index("Noir").unwrap()].active {
            let mut value = 0.1f32;
            let dot = tile_color_v3[0] * (1.0f32 / 3.0) + tile_color_v3[1] * (1.0f32 / 3.0) + tile_color_v3[2] * (1.0f32 / 3.0);
            let value2 = remap(dot, 0.5, 0.1, 0.0, 0.2);
            let amount = remap((w.world_surface as i32 - w.tile_center[1]) as f32, -40.0, 40.0, 0.0, 1.0);
            value = lerp(value, value2, amount);
            let value3 = 0.15f32;
            let underworld = w.max_tiles_y - 200;
            let amount2 = remap((w.tile_center[1] - underworld) as f32, -40.0, 40.0, 0.0, 1.0);
            value = lerp(value, value3, amount2);
            // `new Random((int)(Main.GlobalTimeWrappedHourly * 10f))`, two `NextDouble` draws (System.Random is UnifiedRandom's algorithm).
            let mut rng = terraria_rs::unified_random::UnifiedRandom::new((w.global_time * 10.0) as i32);
            let x = rng.next_double() as f32;
            let y = rng.next_double() as f32;
            let s = self.shader_mut("Noir").unwrap();
            s.target = w.center;
            s.intensity = value;
            s.image_offset = [x, y];
        }
        if self.filters[self.filter_index("WaterDistortion").unwrap()].active {
            let half = w.max_tiles_x as f32 * 0.5;
            let num = half - (w.tile_center[0] as f32 - half).abs();
            let mut num2 = 1.0f32;
            let num3 = w.wind_speed_current.abs();
            num2 += num3 * 1.25;
            let num4 = w.max_raining.clamp(0.0, 1.0);
            num2 += num4 * 1.25;
            let num5 = -(((num - 380.0) / 100.0).clamp(0.0, 1.0) * 0.5 - 0.25);
            num2 += num5;
            let num6 = 1.0 - (3.0 * (((w.tile_center[1] as f64 - w.world_surface) as f32) / ((w.rock_layer - w.world_surface) as f32))).clamp(0.0, 1.0);
            num2 *= num6;
            let num7 = 0.9 - ((((w.max_tiles_y - w.tile_center[1] - 200) as f32) / 300.0).clamp(0.0, 1.0)) * 0.9;
            num2 += num7;
            num2 += (1.0 - num6) * 0.75;
            num2 = num2.clamp(0.0, 2.5);
            self.shader_mut("WaterDistortion").unwrap().intensity = num2;
        }
        // `MoveTowards(ref _outsideWeatherEffectIntensityBackingValue, behind ? -0.1f : 1.1f, 0.005f)`
        mv(&mut k.outside_backing, if w.behind_backwall { -0.1 } else { 1.1 }, 0.005, 0.005);
        k.outside = k.outside_backing.clamp(0.0, 1.0);
        let sev = w.sandstorm_severity;
        if self.filters[self.filter_index("Sandstorm").unwrap()].active {
            let s = self.shader_mut("Sandstorm").unwrap();
            s.intensity = k.outside * 0.4 * 1.0f32.min(sev);
            s.opacity = 1.0f32.min(sev * 1.5) * k.outside;
            let oi = self.overlay_index("Sandstorm").unwrap();
            self.overlays[oi].shader.opacity = 1.0f32.min(sev * 1.5) * (1.0 - k.outside);
        }
        let hi = self.filter_index("HeatDistortion").unwrap();
        if self.filters[hi].active {
            let mut num8 = 0.0f32;
            if w.sun_scorch > 0 {
                let val = get_lerp_value(0.0, 300.0, w.sun_scorch as f32, true) * 4.0;
                num8 = num8.max(val);
            }
            if flag2 {
                let val2 = (w.tile_center[1] - (w.max_tiles_y - 320)) as f32 / 120.0;
                let val2 = val2.min(1.0) * 2.0;
                num8 = num8.max(val2);
            } else if flag3 {
                let num9 = (tile_color_v3[0] + tile_color_v3[1] + tile_color_v3[2]) / 3.0;
                let val3 = k.outside * 4.0 * (0.0f32).max(0.5 - w.cloud_alpha) * num9;
                num8 = num8.max(val3);
            }
            self.filters[hi].shader.intensity = num8;
            self.filters[hi].hidden = num8 <= 0.0;
        }
        if rain_snow {
            let mut num10 = w.cloud_alpha;
            if w.remix_world {
                num10 = 0.4;
            }
            let flag9 = w.deerclops_near;
            mv(&mut k.deerclops_smoothed, if flag9 { 1.0 } else { 0.0 }, 0.0033333334, 0.0033333334);
            let mut num11 = 1.0f32.min(num10 * 2.0) * k.outside;
            let mut num12 = k.outside * 0.4 * 1.0f32.min(num10 * 2.0) * 0.9 + 0.1;
            num12 = lerp(num12, num12 * 0.5, k.deerclops_smoothed);
            num11 = lerp(num11, num11 * 0.5, k.deerclops_smoothed);
            let s = self.shader_mut("Blizzard").unwrap();
            s.intensity = num12;
            s.opacity = num11;
            let oi = self.overlay_index("Blizzard").unwrap();
            self.overlays[oi].shader.opacity = 1.0 - num11;
        }
    }
}

impl FilterInputs {
    /// `Main.SceneMetrics.ZoneSandstorm` as `flag3` reads it (`!metrics.ZoneSandstorm`): the probe sets it with `sandstorm_visible`.
    fn sandstorm_visible_zone(&self) -> bool {
        self.sandstorm_visible
    }
}

/// `Vector2.Normalize` as FNA writes it: `1 / sqrt(x * x + y * y)`, then each component times that.
fn normalize(v: V2) -> V2 {
    let f = 1.0f32 / (v[0] * v[0] + v[1] * v[1]).sqrt();
    [v[0] * f, v[1] * f]
}

/// `ScreenShaderData.Update` of the subclasses (the base one does nothing).
fn update_shader(s: &mut ShaderData, dt: f32, w: &FilterInputs) {
    match s.kind {
        ShaderKind::Screen | ShaderKind::Water | ShaderKind::MoonLord { .. } => {}
        ShaderKind::BloodMoon => {
            let y = (w.screen_position[1] + (w.screen_height / 2) as f32) / 16.0;
            let mut num = 1.0 - smooth_step(w.world_surface as f32 + 50.0, w.rock_layer as f32 + 100.0, y);
            if w.remix_world {
                num = smooth_step((w.rock_layer + w.world_surface) as f32 / 2.0, w.rock_layer as f32, y);
            }
            if w.shimmer_alpha_for_filters > 0.0 {
                num *= 1.0 - w.shimmer_alpha_for_filters;
            }
            s.opacity = num * 0.75;
        }
        ShaderKind::Sepia => sepia_update(s, w),
        ShaderKind::Sandstorm => {
            let mut v = [(0.0f32 - w.wind_speed_current) * 20.0, -1.0f32 * 0.1];
            v = normalize(v);
            v = [v[0] * 2.0, v[1] * 0.2];
            if w.update_visual_effects {
                s.texture_position = [s.texture_position[0] + v[0] * dt, s.texture_position[1] + v[1] * dt];
            }
            s.texture_position = [s.texture_position[0] % 10.0, s.texture_position[1] % 10.0];
            s.direction = v;
        }
        ShaderKind::Blizzard => {
            let mut num = w.wind_speed_current;
            if (0.0..=0.1).contains(&num) {
                num = 0.1;
            } else if num <= 0.0 && num >= -0.1 {
                num = -0.1;
            }
            s.wind_speed = num * 0.05 + s.wind_speed * 0.95;
            let mut v = [(0.0f32 - s.wind_speed) * 10.0, -1.0f32 * 2.0];
            v = normalize(v);
            v = [v[0] * 0.8, v[1] * 0.6];
            if w.update_visual_effects {
                s.texture_position = [s.texture_position[0] + v[0] * dt, s.texture_position[1] + v[1] * dt];
            }
            s.texture_position = [s.texture_position[0] % 10.0, s.texture_position[1] % 10.0];
            s.direction = v;
            s.target = s.texture_position;
        }
    }
}

/// `SepiaScreenShaderData.Update`.
fn sepia_update(s: &mut ShaderData, w: &FilterInputs) {
    let x = (w.screen_position[1] + (w.screen_height / 2) as f32) / 16.0;
    let num = 1.0 - smooth_step(w.world_surface as f32, w.world_surface as f32 + 30.0, x);
    let base: V3 = [0.191, -0.054, -0.221];
    let mut value = base;
    let value2 = [base[0] * 0.5, base[1] * 0.5, base[2] * 0.5];
    let value3: V3 = [0.0, -0.03, 0.15];
    let value4: V3 = [-0.11, 0.01, 0.16];
    let cloud_alpha = w.cloud_alpha;
    // GetDaylightPowers
    let (mut nightlight, mut daylight, mut moon, mut dawn);
    {
        let dir = |t: f32| -> V2 {
            let a = (t / 24.0 * (std::f32::consts::PI * 2.0)) as f64;
            let (c, sn) = (a.cos() as f32, a.sin() as f32);
            // new Vector2(0, -1).RotatedBy(a): x = 0 * c - (-1) * s, y = 0 * s + (-1) * c
            [0.0 * c - (-1.0) * sn, 0.0 * sn + (-1.0) * c]
        };
        let now = if w.day_time { 4.5 + (w.time / 54000.0) as f32 * 15.0 } else { 19.5 + (w.time / 32400.0) as f32 * 9.0 };
        let d0 = dir(now);
        let d1 = dir(4.5);
        let d2 = dir(0.0);
        let from_value = d0[0] * d2[0] + d0[1] * d2[1];
        let from_value2 = d0[0] * d1[0] + d0[1] * d1[1];
        nightlight = remap(from_value, -0.2, 0.1, 0.0, 1.0);
        daylight = remap(from_value, 0.1, -1.0, 0.0, 1.0);
        dawn = remap(from_value2, 0.66, 1.0, 0.0, 1.0);
        moon = 0.0f32;
        if !w.day_time {
            let mut n = (w.time / 32400.0) as f32 * 2.0;
            if n > 1.0 {
                n = 2.0 - n;
            }
            moon = remap(n, 0.0, 0.25, 0.0, 1.0);
        }
    }
    let mut num2 = nightlight * 0.13;
    // `Main.starGame` is false here.
    if !w.day_time {
        if w.moon_phase == 0 {
            // MoonPhase.Full is 0
            value = [-0.19, 0.01, 0.22];
            num2 += 0.07 * moon;
        }
        if w.blood_moon {
            value = [0.2, -0.1, -0.221];
            num2 = 0.2;
        }
    }
    nightlight *= num;
    daylight *= num;
    moon *= num;
    dawn *= num;
    s.opacity = 1.0;
    s.intensity = 1.4 - daylight * 0.2;
    let mut value5 = 0.3 - num2 * nightlight;
    value5 = lerp(value5, 0.1, cloud_alpha);
    let value6 = 0.2f32;
    value5 = lerp(value5, value6, 1.0 - num);
    s.progress = value5;
    let mut v7 = lerp3(base, value, moon);
    v7 = lerp3(v7, value3, dawn);
    v7 = lerp3(v7, value4, cloud_alpha);
    v7 = lerp3(v7, value2, 1.0 - num);
    s.color = v7;
}
