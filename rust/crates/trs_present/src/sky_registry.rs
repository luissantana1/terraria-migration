//! Plan 69 (7f7a): the sky framework, a registry mods can add to (PLATFORM_ARCHITECTURE.md §10, rule 4).
//!
//! Vanilla's `Terraria.Graphics.Effects`: `SkyManager` (`EffectManager<CustomSky>` with the active list, the depth tracker
//! and the cloud and tile-colour folds), `CustomSky` / `GameEffect`, `EffectPriority`, and the data part of `FilterManager`
//! and `OverlayManager` (`Filters.Scene`, `Overlays.Scene`): the names, priorities and activation order. The shader passes
//! of the filters and overlays (their `Update` fades and their `Draw` with the render targets) are 7g5 and are not here.
//!
//! How a mod adds a sky (the API, also in plan 69 "7f7a status"):
//!   1. implement `CustomSky` for a type (`update`, `draw` for one depth range, `is_active`, `activate`, `deactivate`,
//!      and optionally `reset`, `on_tile_color`, `cloud_alpha`);
//!   2. bind it under a string key with `SkyRegistry::bind("Mod:Name", Box::new(sky))` at load (vanilla's skies are bound
//!      the same way in the registration block of `ScreenEffectInitializer`, the names kept as they are);
//!   3. activate it with `SkyRegistry::activate(name, position)`. Activation puts it last in the active list, so it is drawn
//!      after the skies activated before it (vanilla's `OnActivate` rule); `deactivate` only clears the flag, and the sky
//!      leaves the active list on the next `update` in which it reports inactive;
//!   4. the draw order inside a sky's depth slot follows the active list; the depth tracker (`draw_to_depth`,
//!      `draw_remaining_depth`, `reset_depth_tracker`, `set_starting_depth`) gives each depth band its draws once.
//! Skies read the world through `SkyWorld` (the inputs of vanilla's `Main` fields they read) and other skies' flags through
//! the `lookup` argument, which answers from a snapshot taken before the call (a sky cannot see another sky change in
//! the same call, as in vanilla where only the sky itself changes its own flag during its own update).

use crate::bg_draw::BgDraw;

/// `Terraria.Graphics.Effects.EffectPriority`, in vanilla's order (the `Enum` value is the index).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum EffectPriority {
    #[default]
    VeryLow,
    Low,
    Medium,
    High,
    VeryHigh,
}

/// The world inputs the skies read each tick (the `Main` fields of vanilla's sky code, `AmbientSky` and the others).
/// The caller fills them from the game (the client from its snapshot, the probe from the state it sets).
#[derive(Clone, Debug, PartialEq)]
pub struct SkyWorld {
    /// `Main.myPlayer`: the index of `Main.LocalPlayer` in `players`.
    pub local_player: usize,
    pub players: Vec<SkyPlayer>,
    /// `Main.maxScreenW`, `Main.maxScreenH` (the `VirtualCamera` size).
    pub max_screen: [f32; 2],
    /// `Main.screenWidth` / `Main.screenHeight` (the window size the event skies draw to; `max_screen` is `maxScreenW/H`).
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Main.Camera.Center` and `Main.Camera.UnscaledPosition`.
    pub camera_center: [f32; 2],
    pub camera_unscaled: [f32; 2],
    pub day_time: bool,
    pub eclipse: bool,
    pub raining: bool,
    pub storming: bool,
    pub happy_windy_day: bool,
    pub blood_moon: bool,
    pub pumpkin_moon: bool,
    pub snow_moon: bool,
    pub hard_mode: bool,
    /// `Main.WindForVisuals`.
    pub wind_for_visuals: f32,
    /// `Main.worldSurface` (a double in vanilla).
    pub world_surface: f64,
    /// `Main.UnderworldLayer`.
    pub underworld_layer: i32,
    /// `Main.netMode` (0 single player, 1 client, 2 server).
    pub net_mode: i32,
    pub game_menu: bool,
    pub game_paused: bool,
    /// `Main.BackgroundEnabled` (the backgrounds setting).
    pub background_enabled: bool,
    pub remix_world: bool,
    /// `Main.dayRate` (the skies update `max(dayRate, 1)` times per tick).
    pub day_rate: i32,
    /// `Main.atmo`.
    pub atmo: f32,
    /// `Main.ColorOfTheSkies` (after `SetBackColor`).
    pub color_of_the_skies: [u8; 4],
    /// `Main.bgAlphaFrontLayer[]` (the front layers' alphas, read by the ambient entities' colours).
    pub bg_alpha_front_layer: [f32; 16],
    /// `AmbientSkyDrawCache.Instance.OceanLineInfo`.
    pub ocean_line_y: f32,
    pub ocean_opacity: f32,
    /// `NPC.TooWindyForButterflies` and `NPC.butterflyChance` (the ambience's butterfly gate).
    pub too_windy_for_butterflies: bool,
    pub butterfly_chance: i32,
    /// `Main.maxTilesX` and `Main.maxTilesY` (the event skies' lantern, balloon, slime and bolt counts and positions).
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    /// `Main.windSpeedCurrent` (the lanterns, balloons and UFO-free wind motion; not the visuals' wind).
    pub wind_speed_current: f32,
    /// `Main.cloudAlpha` (the blizzard's tint).
    pub cloud_alpha: f32,
    /// `Sandstorm.Severity` (the sandstorm's tint).
    pub sandstorm_severity: f32,
    /// `Main.GlobalTimeWrappedHourly` (the twinkle and the lantern bob, float).
    pub global_time_wrapped_hourly: f32,
    /// `Main.SceneMetrics.MoonLordSkyIntensity` (`float?`): `None` when the scene has no value.
    pub moon_lord_sky_intensity: Option<f32>,
    /// `LanternNight.LanternsUp`.
    pub lanterns_up: bool,
    /// The `GameTime.ElapsedGameTime.TotalSeconds` of the tick (the fading skies step by it; vanilla's real frame time).
    pub elapsed_seconds: f64,
}

impl Default for SkyWorld {
    fn default() -> Self {
        SkyWorld {
            local_player: 0,
            players: vec![SkyPlayer::default()],
            max_screen: [800.0, 600.0],
            screen_width: 800,
            screen_height: 600,
            camera_center: [0.0; 2],
            camera_unscaled: [0.0; 2],
            day_time: true,
            eclipse: false,
            raining: false,
            storming: false,
            happy_windy_day: false,
            blood_moon: false,
            pumpkin_moon: false,
            snow_moon: false,
            hard_mode: false,
            wind_for_visuals: 0.0,
            world_surface: 150.0,
            underworld_layer: 0,
            net_mode: 0,
            game_menu: false,
            game_paused: false,
            background_enabled: true,
            remix_world: false,
            day_rate: 1,
            atmo: 1.0,
            color_of_the_skies: [0, 0, 0, 255],
            bg_alpha_front_layer: [0.0; 16],
            ocean_line_y: 0.0,
            ocean_opacity: 0.0,
            too_windy_for_butterflies: false,
            butterfly_chance: 0,
            max_tiles_x: 4200,
            max_tiles_y: 1200,
            wind_speed_current: 0.0,
            cloud_alpha: 0.0,
            sandstorm_severity: 0.0,
            global_time_wrapped_hourly: 0.0,
            moon_lord_sky_intensity: None,
            lanterns_up: false,
            elapsed_seconds: 166_667.0 * 1e-7,
        }
    }
}

impl SkyWorld {
    /// `Main.LocalPlayer` (the local player's record).
    pub fn local(&self) -> &SkyPlayer {
        &self.players[self.local_player]
    }
}

/// The player fields the skies read: `Center`, `position`, `active` and the zone flags.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SkyPlayer {
    pub active: bool,
    pub position: [f32; 2],
    /// `Player.Center`: `position + (width / 2, height / 2)`, given by the caller.
    pub center: [f32; 2],
    pub zone_desert: bool,
    pub zone_hallow: bool,
    pub zone_corrupt: bool,
    pub zone_crimson: bool,
    pub zone_jungle: bool,
    pub zone_beach: bool,
}

/// `CustomSky` (plus the `GameEffect` part a sky needs): the draw is per depth band, as vanilla's `Draw(spriteBatch,
/// minDepth, maxDepth)`. `lookup(name)` answers `SkyManager.Instance[name].IsActive()` from the call's snapshot.
pub trait CustomSky {
    /// `Update(GameTime)`: vanilla's `GameTime` is not an input of any sky (the ported skies ignore it).
    fn update(&mut self, w: &SkyWorld, lookup: &dyn Fn(&str) -> bool);
    /// `Draw(spriteBatch, minDepth, maxDepth)`: appends the sprites of the entities whose depth is in the band.
    fn draw(&mut self, w: &SkyWorld, lookup: &dyn Fn(&str) -> bool, min_depth: f32, max_depth: f32, out: &mut Vec<BgDraw>);
    fn is_active(&self) -> bool;
    /// `Activate(position, args)` and `Deactivate(args)`: the sky's own flag.
    fn activate(&mut self, position: [f32; 2]);
    /// `Activate(position, args)` with the world (the skies that build arrays read `Main` there). Defaults to `activate`.
    fn activate_with(&mut self, _w: &SkyWorld, position: [f32; 2]) {
        self.activate(position);
    }
    fn deactivate(&mut self);
    /// `Reset()` (`SkyManager.Reset` calls it on every sky).
    fn reset(&mut self) {}
    /// `OnTileColor(inColor)`: the tile colour fold of `ProcessTileColor`.
    fn on_tile_color(&self, color: [u8; 4]) -> [u8; 4] {
        color
    }
    /// `GetCloudAlpha()`: the factor `ProcessCloudAlpha` multiplies in.
    fn cloud_alpha(&self) -> f32 {
        1.0
    }
    /// The concrete sky, for the owner's own calls (e.g. `AmbientSky.Spawn` from the spawn packet). `None` by default.
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        None
    }
}

/// The bound names and their active flags at one point (the `lookup` a sky gets during one call).
pub struct SnapshotLookup {
    names: Vec<String>,
    flags: Vec<bool>,
}

impl SnapshotLookup {
    pub fn get(&self, name: &str) -> bool {
        self.names.iter().position(|n| n == name).map_or(false, |k| self.flags[k])
    }
}

/// Vanilla's `MissingEffectException`: activating or deactivating a name that is not bound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingEffect(pub String);

/// `Terraria.Graphics.Effects.SkyManager` (`Instance`): the bound skies, their active list (`_activeSkies`) and the depth
/// tracker (`_lastDepth`). The bound names keep their bind order, which is the order `Reset` visits them in.
#[derive(Default)]
pub struct SkyRegistry {
    names: Vec<String>,
    skies: Vec<Box<dyn CustomSky>>,
    active: Vec<usize>,
    last_depth: f32,
}

impl SkyRegistry {
    pub fn new() -> Self {
        SkyRegistry { names: Vec::new(), skies: Vec::new(), active: Vec::new(), last_depth: f32::MIN_POSITIVE * 0.0 }
    }

    /// `SkyManager.Instance[key] = sky` (`Bind`): a rebinding replaces the sky under the name.
    pub fn bind(&mut self, name: &str, sky: Box<dyn CustomSky>) {
        match self.index_of(name) {
            Some(i) => {
                self.skies[i] = sky;
                self.active.retain(|&j| j != i);
            }
            None => {
                self.names.push(name.to_string());
                self.skies.push(sky);
            }
        }
    }

    /// `SkyManager.Instance[key]` (null in vanilla when unbound: `None`).
    pub fn get(&self, name: &str) -> Option<&dyn CustomSky> {
        self.index_of(name).map(|i| self.skies[i].as_ref())
    }

    /// `SkyManager.Instance[key].IsActive()`; an unbound name is inactive here (vanilla would throw).
    pub fn is_active(&self, name: &str) -> bool {
        self.get(name).map_or(false, |s| s.is_active())
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    /// `SkyManager.Instance.Activate(name, position)`: `OnActivate` (move to the end of the active list), then the sky's
    /// own `Activate`.
    pub fn activate(&mut self, name: &str, position: [f32; 2]) -> Result<(), MissingEffect> {
        let i = self.index_of(name).ok_or_else(|| MissingEffect(name.to_string()))?;
        self.active.retain(|&j| j != i);
        self.active.push(i);
        self.skies[i].activate(position);
        Ok(())
    }

    /// `SkyManager.Instance.Activate(name, position)` for a sky that reads the world at activation (7f7b): `OnActivate`,
    /// then the sky's `activate_with`.
    pub fn activate_with(&mut self, name: &str, w: &SkyWorld, position: [f32; 2]) -> Result<(), MissingEffect> {
        let i = self.index_of(name).ok_or_else(|| MissingEffect(name.to_string()))?;
        self.active.retain(|&j| j != i);
        self.active.push(i);
        self.skies[i].activate_with(w, position);
        Ok(())
    }

    /// `SkyManager.Instance.Deactivate(name)`: the sky's own `Deactivate` (the active list keeps it until `update`).
    pub fn deactivate(&mut self, name: &str) -> Result<(), MissingEffect> {
        let i = self.index_of(name).ok_or_else(|| MissingEffect(name.to_string()))?;
        self.skies[i].deactivate();
        Ok(())
    }

    /// `SkyManager.Reset()`: every sky's `Reset`, then the active list is cleared.
    pub fn reset(&mut self) {
        for s in self.skies.iter_mut() {
            s.reset();
        }
        self.active.clear();
    }

    /// A `lookup` of the current flags (for calls made outside `update` and `draw`).
    pub fn snapshot_lookup(&self) -> SnapshotLookup {
        SnapshotLookup { names: self.names.clone(), flags: self.snapshot() }
    }

    /// The bound sky under `name`, as its concrete type (when the sky offers it through `as_any_mut`).
    pub fn get_as_mut<T: 'static>(&mut self, name: &str) -> Option<&mut T> {
        let i = self.index_of(name)?;
        self.skies[i].as_any_mut()?.downcast_mut::<T>()
    }

    fn snapshot(&self) -> Vec<bool> {
        self.skies.iter().map(|s| s.is_active()).collect()
    }

    /// `SkyManager.Update(gameTime)`: `max(dayRate, 1)` passes; in each, every active sky updates, and one that reports
    /// inactive leaves the active list.
    pub fn update(&mut self, w: &SkyWorld) {
        let passes = w.day_rate.max(1);
        for _ in 0..passes {
            let flags = self.snapshot();
            let list: Vec<usize> = self.active.clone();
            for i in list {
                let names = &self.names;
                let lookup = |n: &str| names.iter().position(|x| x == n).map_or(false, |k| flags[k]);
                self.skies[i].update(w, &lookup);
                if !self.skies[i].is_active() {
                    self.active.retain(|&j| j != i);
                }
            }
        }
    }

    /// `SkyManager.DrawDepthRange(spriteBatch, minDepth, maxDepth)`: every active sky, in the active list's order.
    pub fn draw_depth_range(&mut self, w: &SkyWorld, min_depth: f32, max_depth: f32, out: &mut Vec<BgDraw>) {
        let flags = self.snapshot();
        let list: Vec<usize> = self.active.clone();
        for i in list {
            let names = &self.names;
            let lookup = |n: &str| names.iter().position(|x| x == n).map_or(false, |k| flags[k]);
            self.skies[i].draw(w, &lookup, min_depth, max_depth, out);
        }
    }

    /// `SkyManager.Draw(spriteBatch)`: the whole range.
    pub fn draw(&mut self, w: &SkyWorld, out: &mut Vec<BgDraw>) {
        self.draw_depth_range(w, f32::MIN, f32::MAX, out);
    }

    /// `SkyManager.DrawToDepth(spriteBatch, minDepth)`: draws the band from `minDepth` up to the last depth, then moves the
    /// tracker down to `minDepth`. Nothing when the tracker is already at or below `minDepth`.
    pub fn draw_to_depth(&mut self, w: &SkyWorld, min_depth: f32, out: &mut Vec<BgDraw>) {
        if !(self.last_depth <= min_depth) {
            self.draw_depth_range(w, min_depth, self.last_depth, out);
            self.last_depth = min_depth;
        }
    }

    /// `SkyManager.DrawRemainingDepth(spriteBatch)`: the band below the tracker, then the tracker goes to `f32::MIN`.
    pub fn draw_remaining_depth(&mut self, w: &SkyWorld, out: &mut Vec<BgDraw>) {
        self.draw_depth_range(w, f32::MIN, self.last_depth, out);
        self.last_depth = f32::MIN;
    }

    /// `SkyManager.ResetDepthTracker()`.
    pub fn reset_depth_tracker(&mut self) {
        self.last_depth = f32::MAX;
    }

    /// `SkyManager.SetStartingDepth(depth)`.
    pub fn set_starting_depth(&mut self, depth: f32) {
        self.last_depth = depth;
    }

    /// The depth tracker (`_lastDepth`), for checks.
    pub fn last_depth(&self) -> f32 {
        self.last_depth
    }

    /// `SkyManager.ProcessTileColor(color)`: every active sky's `OnTileColor`, in order.
    pub fn process_tile_color(&self, color: [u8; 4]) -> [u8; 4] {
        self.active.iter().fold(color, |c, &i| self.skies[i].on_tile_color(c))
    }

    /// `SkyManager.ProcessCloudAlpha()`: the product of the active skies' cloud alphas, clamped to 0..1.
    pub fn process_cloud_alpha(&self) -> f32 {
        let num = self.active.iter().fold(1.0f32, |n, &i| n * self.skies[i].cloud_alpha());
        num.clamp(0.0, 1.0)
    }

    /// The active list's names, in order (for checks and the load report).
    pub fn active_names(&self) -> Vec<&str> {
        self.active.iter().map(|&i| self.names[i].as_str()).collect()
    }
}

/// `Terraria.Graphics.Effects.Filter` (the data part): a shader-backed screen filter, its priority, and its active flag.
/// The shader's opacity and passes are 7g5.
#[derive(Clone, Debug, PartialEq)]
pub struct FilterEntry {
    pub name: String,
    pub priority: EffectPriority,
    pub active: bool,
    pub opacity: f32,
    /// `Filter.IsHidden`.
    pub hidden: bool,
}

/// `Terraria.Graphics.Effects.FilterManager` (data part): `OnActivate`'s list order by priority, the filter limit (16)
/// and the priority threshold. `Filters.Scene` is one of these.
#[derive(Clone, Debug, PartialEq)]
pub struct FilterManager {
    pub entries: Vec<FilterEntry>,
    active_list: Vec<usize>,
    pub filter_limit: i32,
    pub priority_threshold: EffectPriority,
    active_count: i32,
}

impl Default for FilterManager {
    fn default() -> Self {
        FilterManager { entries: Vec::new(), active_list: Vec::new(), filter_limit: 16, priority_threshold: EffectPriority::VeryLow, active_count: 0 }
    }
}

impl FilterManager {
    /// `FilterManager["name"] = new Filter(shader, priority)`.
    pub fn bind(&mut self, name: &str, priority: EffectPriority) {
        match self.entries.iter().position(|e| e.name == name) {
            Some(i) => {
                self.entries[i].priority = priority;
            }
            None => self.entries.push(FilterEntry { name: name.to_string(), priority, active: false, opacity: 0.0, hidden: false }),
        }
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name)
    }

    /// `FilterManager.Activate(name)` (`Filter.Activate` sets `Active`, then `OnActivate` orders it).
    pub fn activate(&mut self, name: &str) -> Result<(), MissingEffect> {
        let i = self.index_of(name).ok_or_else(|| MissingEffect(name.to_string()))?;
        self.on_activate(i);
        self.entries[i].active = true;
        Ok(())
    }

    /// `FilterManager.Deactivate(name)`: `Filter.Deactivate` (the flag only).
    pub fn deactivate(&mut self, name: &str) -> Result<(), MissingEffect> {
        let i = self.index_of(name).ok_or_else(|| MissingEffect(name.to_string()))?;
        self.entries[i].active = false;
        Ok(())
    }

    /// `FilterManager.OnActivate(effect, position)`, ported literally.
    fn on_activate(&mut self, i: usize) {
        let priority = self.entries[i].priority;
        let at_threshold = priority >= self.priority_threshold;
        if self.active_list.contains(&i) {
            if self.entries[i].active {
                return;
            }
            if at_threshold {
                self.active_count -= 1;
            }
            self.active_list.retain(|&j| j != i);
        } else {
            self.entries[i].opacity = 0.0;
        }
        if at_threshold {
            self.active_count += 1;
        }
        if self.active_list.is_empty() {
            self.active_list.push(i);
            return;
        }
        for pos in 0..self.active_list.len() {
            let other = self.active_list[pos];
            if priority <= self.entries[other].priority {
                self.active_list.insert(pos + 1, i);
                return;
            }
        }
        self.active_list.push(i);
    }

    /// The active list's names, in order.
    pub fn active_names(&self) -> Vec<&str> {
        self.active_list.iter().map(|&i| self.entries[i].name.as_str()).collect()
    }

    /// `_activeFilterCount`: the filters at or above the threshold that are in the list.
    pub fn active_count(&self) -> i32 {
        self.active_count
    }
}

/// `OverlayMode` (`Overlay.Mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OverlayMode {
    #[default]
    Inactive,
    FadeIn,
    Active,
    FadeOut,
}

/// `Terraria.Graphics.Effects.Overlay` (data part): its priority, layer and mode. Its fades and draw are 7g5.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayEntry {
    pub name: String,
    pub priority: EffectPriority,
    pub mode: OverlayMode,
    pub opacity: f32,
    /// `RenderLayers` bit (the layer the overlay draws on).
    pub layer: u32,
}

/// `Terraria.Graphics.Effects.OverlayManager` (data part): one list per priority, ordered by `OnActivate`.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayManager {
    pub entries: Vec<OverlayEntry>,
    lists: [Vec<usize>; 5],
    overlay_count: i32,
}

impl Default for OverlayManager {
    fn default() -> Self {
        OverlayManager { entries: Vec::new(), lists: Default::default(), overlay_count: 0 }
    }
}

impl OverlayManager {
    pub fn bind(&mut self, name: &str, priority: EffectPriority, layer: u32) {
        match self.entries.iter().position(|e| e.name == name) {
            Some(i) => {
                self.entries[i].priority = priority;
                self.entries[i].layer = layer;
            }
            None => self.entries.push(OverlayEntry { name: name.to_string(), priority, mode: OverlayMode::Inactive, opacity: 0.0, layer }),
        }
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name)
    }

    /// `OverlayManager.Activate(name)` (`OnActivate`, ported literally).
    pub fn activate(&mut self, name: &str) -> Result<(), MissingEffect> {
        let i = self.index_of(name).ok_or_else(|| MissingEffect(name.to_string()))?;
        let p = self.entries[i].priority as usize;
        let mode = self.entries[i].mode;
        if mode == OverlayMode::FadeIn || mode == OverlayMode::Active {
            return Ok(());
        }
        if mode == OverlayMode::FadeOut {
            self.lists[p].retain(|&j| j != i);
            self.overlay_count -= 1;
        } else {
            self.entries[i].opacity = 0.0;
        }
        for &j in &self.lists[p] {
            self.entries[j].mode = OverlayMode::FadeOut;
        }
        self.lists[p].push(i);
        self.overlay_count += 1;
        Ok(())
    }

    pub fn overlay_count(&self) -> i32 {
        self.overlay_count
    }
}

/// `Filters` (static): the screen filters.
#[derive(Default)]
pub struct Filters {
    pub scene: FilterManager,
}

/// `Overlays` (static): the overlays of the scene and the fallback.
#[derive(Default)]
pub struct Overlays {
    pub scene: OverlayManager,
    pub filter_fallback: OverlayManager,
}

/// The names vanilla binds in `ScreenEffectInitializer` (`Filters.Scene`, the screen filters), with their priorities. The
/// shader each one uses is 7g5. Listed here so a mod sees the vanilla set; the list is the registration order.
pub const VANILLA_FILTERS: &[(&str, EffectPriority)] = &[
    ("Nebula", EffectPriority::High),
    ("Solar", EffectPriority::High),
    ("Stardust", EffectPriority::High),
    ("Vortex", EffectPriority::High),
    ("MonolithNebula", EffectPriority::Medium),
    ("MonolithSolar", EffectPriority::Medium),
    ("MonolithStardust", EffectPriority::Medium),
    ("MonolithVortex", EffectPriority::Medium),
    ("MoonLord", EffectPriority::VeryHigh),
    ("MoonLordShake", EffectPriority::VeryHigh),
    ("MonolithMoonLord", EffectPriority::Medium),
    ("Graveyard", EffectPriority::Medium),
    ("testInvert", EffectPriority::VeryHigh),
    ("BloodMoon", EffectPriority::Medium),
    ("Sepia", EffectPriority::Medium),
    ("Noir", EffectPriority::Medium),
    ("Sandstorm", EffectPriority::High),
    ("Blizzard", EffectPriority::High),
    ("HeatDistortion", EffectPriority::Low),
    ("WaterDistortion", EffectPriority::VeryHigh),
    ("CrystalDestructionColor", EffectPriority::VeryHigh),
    ("CrystalDestructionVortex", EffectPriority::VeryHigh),
    ("CrystalWin", EffectPriority::VeryHigh),
    ("Test", EffectPriority::VeryHigh),
    ("Test2", EffectPriority::VeryHigh),
    ("CRT", EffectPriority::VeryHigh),
    ("Test3", EffectPriority::VeryHigh),
];

/// The overlays vanilla binds in `Overlays.Scene` (the sandstorm and blizzard backgrounds, `RenderLayers.Landscape`).
pub const VANILLA_OVERLAYS: &[(&str, EffectPriority)] = &[("Sandstorm", EffectPriority::High), ("Blizzard", EffectPriority::High)];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bg_draw::{BgDraw, Sheet};

    /// A test sky: active from `activate` until `left` updates have run, drawing one sprite per depth band it covers.
    struct TestSky {
        name: &'static str,
        active: bool,
        left: i32,
        depth: f32,
        cloud: f32,
        ticks: i32,
    }

    impl CustomSky for TestSky {
        fn update(&mut self, _w: &SkyWorld, _l: &dyn Fn(&str) -> bool) {
            self.ticks += 1;
            self.left -= 1;
            if self.left <= 0 {
                self.active = false;
            }
        }
        fn draw(&mut self, _w: &SkyWorld, _l: &dyn Fn(&str) -> bool, min: f32, max: f32, out: &mut Vec<BgDraw>) {
            if self.depth > min && self.depth <= max {
                out.push(BgDraw::sprite(Sheet::Ambient(self.name), [self.depth, 0.0], [0, 0, 1, 1], [1, 2, 3, 4]));
            }
        }
        fn is_active(&self) -> bool {
            self.active
        }
        fn activate(&mut self, _p: [f32; 2]) {
            self.active = true;
            self.left = 2;
        }
        fn deactivate(&mut self) {
            self.active = false;
        }
        fn cloud_alpha(&self) -> f32 {
            self.cloud
        }
    }

    fn sky(name: &'static str, depth: f32, cloud: f32) -> Box<dyn CustomSky> {
        Box::new(TestSky { name, active: false, left: 0, depth, cloud, ticks: 0 })
    }

    #[test]
    fn activation_order_is_the_order_of_activation() {
        let mut r = SkyRegistry::new();
        r.bind("a", sky("a", 3.0, 1.0));
        r.bind("b", sky("b", 2.0, 1.0));
        r.bind("c", sky("c", 1.0, 1.0));
        r.activate("b", [0.0; 2]).unwrap();
        r.activate("a", [0.0; 2]).unwrap();
        assert_eq!(r.active_names(), vec!["b", "a"]);
        // Re-activating moves a sky to the end (OnActivate removes it first).
        r.activate("b", [0.0; 2]).unwrap();
        assert_eq!(r.active_names(), vec!["a", "b"]);
    }

    #[test]
    fn unbound_names_are_errors_and_inactive() {
        let mut r = SkyRegistry::new();
        assert_eq!(r.activate("nope", [0.0; 2]), Err(MissingEffect("nope".into())));
        assert_eq!(r.deactivate("nope"), Err(MissingEffect("nope".into())));
        assert!(!r.is_active("nope"));
    }

    #[test]
    fn update_drops_a_sky_that_reports_inactive() {
        let mut r = SkyRegistry::new();
        r.bind("a", sky("a", 1.0, 1.0));
        r.activate("a", [0.0; 2]).unwrap();
        let w = SkyWorld::default();
        r.update(&w);
        assert_eq!(r.active_names(), vec!["a"]);
        r.update(&w);
        assert!(r.active_names().is_empty());
    }

    #[test]
    fn day_rate_repeats_the_update_pass() {
        let mut r = SkyRegistry::new();
        r.bind("a", sky("a", 1.0, 1.0));
        r.activate("a", [0.0; 2]).unwrap();
        let w = SkyWorld { day_rate: 3, ..SkyWorld::default() };
        r.update(&w);
        // Two of the three passes ran before the sky reported inactive (left = 2): then it left the list.
        assert!(r.active_names().is_empty());
    }

    #[test]
    fn depth_bands_draw_each_sky_once_in_the_right_slot() {
        // Vanilla's tracker: reset to MAX, then DrawToDepth(min) draws (min, last], then the tracker is min.
        let mut r = SkyRegistry::new();
        r.bind("near", sky("near", 1.5, 1.0)); // in (1, 2]
        r.bind("far", sky("far", 4.0, 1.0)); // in (3, 5]
        r.bind("mid", sky("mid", 2.5, 1.0)); // in (2, 3]
        for n in ["far", "mid", "near"] {
            r.activate(n, [0.0; 2]).unwrap();
        }
        let w = SkyWorld::default();
        let mut out = Vec::new();
        r.reset_depth_tracker();
        r.draw_to_depth(&w, 3.0, &mut out); // (3, MAX]: far
        r.draw_to_depth(&w, 2.0, &mut out); // (2, 3]: mid
        r.draw_to_depth(&w, 2.0, &mut out); // already at 2: nothing
        r.draw_remaining_depth(&w, &mut out); // (MIN, 2]: near
        let names: Vec<String> = out.iter().map(|d| d.sheet.name()).collect();
        assert_eq!(names, vec!["far", "mid", "near"]);
        assert_eq!(r.last_depth(), f32::MIN);
    }

    #[test]
    fn a_mod_sky_draws_in_its_own_depth_slot_between_vanilla_bands() {
        let mut r = SkyRegistry::new();
        r.bind("vanilla", sky("vanilla", 5.0, 1.0));
        r.bind("mod", sky("mod", 2.0, 1.0));
        r.activate("vanilla", [0.0; 2]).unwrap();
        r.activate("mod", [0.0; 2]).unwrap();
        let w = SkyWorld::default();
        let mut out = Vec::new();
        r.reset_depth_tracker();
        r.draw_to_depth(&w, 4.0, &mut out); // vanilla (4, MAX]
        r.draw_to_depth(&w, 1.0, &mut out); // (1, 4]: the mod sky
        r.draw_remaining_depth(&w, &mut out);
        let names: Vec<String> = out.iter().map(|d| d.sheet.name()).collect();
        assert_eq!(names, vec!["vanilla", "mod"]);
    }

    #[test]
    fn cloud_alpha_is_the_clamped_product_of_active_skies() {
        let mut r = SkyRegistry::new();
        r.bind("a", sky("a", 1.0, 0.5));
        r.bind("b", sky("b", 1.0, 3.0));
        assert_eq!(r.process_cloud_alpha(), 1.0);
        r.activate("a", [0.0; 2]).unwrap();
        assert_eq!(r.process_cloud_alpha(), 0.5);
        r.activate("b", [0.0; 2]).unwrap();
        assert_eq!(r.process_cloud_alpha(), 1.0);
    }

    #[test]
    fn filter_activation_keeps_priority_order() {
        let mut f = FilterManager::default();
        f.bind("low", EffectPriority::Low);
        f.bind("high", EffectPriority::High);
        f.bind("mid", EffectPriority::Medium);
        f.activate("high").unwrap();
        f.activate("low").unwrap();
        f.activate("mid").unwrap();
        // OnActivate inserts after the first entry whose priority is not below the new one (vanilla's rule).
        assert_eq!(f.active_names(), vec!["high", "mid", "low"]);
        assert_eq!(f.active_count(), 3);
        f.deactivate("mid").unwrap();
        assert!(!f.entries[2].active); // bind order: low, high, mid
    }

    #[test]
    fn overlay_activation_fades_out_the_previous_of_its_priority() {
        let mut o = OverlayManager::default();
        o.bind("x", EffectPriority::High, 1);
        o.bind("y", EffectPriority::High, 1);
        o.activate("x").unwrap();
        o.entries[0].mode = OverlayMode::Active;
        o.activate("y").unwrap();
        assert_eq!(o.entries[0].mode, OverlayMode::FadeOut);
        assert_eq!(o.overlay_count(), 2);
    }

    #[test]
    fn vanilla_names_are_bound_once() {
        let mut f = FilterManager::default();
        for (n, p) in VANILLA_FILTERS {
            f.bind(n, *p);
        }
        assert_eq!(f.entries.len(), VANILLA_FILTERS.len());
        let names: std::collections::HashSet<&str> = VANILLA_FILTERS.iter().map(|(n, _)| *n).collect();
        assert_eq!(names.len(), VANILLA_FILTERS.len());
    }
}
