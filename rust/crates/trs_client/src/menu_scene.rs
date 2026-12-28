//! What is seen behind the title screen: the sky, the clouds and the hills that pass by, with days of under a minute
//! (`Main.UpdateMenu`, and what `Main.DoDraw` and `DrawMenu` do for it). The sun and the moon can be dragged.
//! Not here: the looks of the secret seeds while their world is made, and the lens flare.

use std::time::Instant;

use trs_present::bg_sky::MenuMouse;
use trs_present::bg_world::WorldBgIds;
use trs_render::{Renderer, Sprite, TextureId};
use trs_world::light::sky::{apply_color_of_the_skies_to_tiles, set_back_color};
use trs_world::rng::UnifiedRandom;
use trs_world::World;

use crate::background::{turns, world_ids, Background, BgMisc};
use crate::content::Content;
use crate::menu_client::MenuFacts;
use crate::world_view::WorldView;

const DAY: f64 = 54000.0;
const NIGHT: f64 = 32400.0;
/// `Main.MenuXMovement`.
const X_MOVEMENT: f32 = 4.0;
/// `Main.maxTilesY` before a world was open.
const MAX_TILES_Y: usize = 2401;

pub struct MenuScene {
    view: WorldView,
    bg: Background,
    ids: WorldBgIds,
    rng: UnifiedRandom,
    x: f32,
    raining: bool,
    /// `menuBGChangedDay`, `menuBGChangedNight` and `lockMenuBGChange`.
    changed_day: bool,
    changed_night: bool,
    locked: bool,
    last: Option<Instant>,
    owed: f64,
    /// The pictures of the hills that were chosen are asked for: they are chosen half a day before they are seen.
    asked: bool,
}

/// The ticks to run now that `passed` more are due. A screen of about 60 frames a second gets one with every frame: its frames
/// come a little early or late, and none in one and two in the next makes the hills tremble.
fn due(owed: &mut f64, passed: f64) -> u32 {
    *owed += passed;
    let n = if (0.75..1.25).contains(&passed) && (0.0..2.0).contains(owed) { 1 } else { owed.max(0.0) as u32 };
    *owed = if n > 8 { 0.0 } else { *owed - f64::from(n) };
    n.min(8)
}

fn small_world(height: usize, world_surface: f64, rock_layer: f64) -> World {
    World { world_surface, rock_layer, ..World::new(1, height) }
}

impl MenuScene {
    pub fn sky(&self) -> trs_world::light::sky::SkyInputs {
        self.view.sky
    }

    /// The scene of a program that has just started; `like` has the sizes of the pictures.
    pub fn new(like: &Background, seed: i32) -> Self {
        let mut rng = UnifiedRandom::new(seed);
        let mut bg = like.for_menu(&mut rng);
        let mut ids = other_backgrounds(&mut rng);
        // A test switch: the hills of the first day and night (`setBG` styles of the forest and the corruption).
        if let Some((day, night)) = std::env::var("TRS_MENU_HILLS").ok().as_deref().and_then(|v| v.split_once(',')) {
            ids.set_bg(0, day.parse().unwrap_or(0));
            ids.set_bg(1, night.parse().unwrap_or(0));
        }
        bg.set_ids(&ids);
        bg.inputs.moon_type = rng.next_max(9);
        bg.inputs.wind_speed_current = rng.next_range(-800, 801) as f32 * 0.001;
        bg.inputs.num_clouds = rng.next_max(200);
        let mut view = WorldView::new(small_world(MAX_TILES_Y, 0.0, 0.0), 1);
        (view.sky.time, view.sky.day_time) = (13500.0, true);
        Self::with(view, bg, ids, rng, false)
    }

    /// The scene after a world was left: its sky, clouds and hills go on.
    pub fn after_world(v: &WorldView, mut bg: Background, seed: i32) -> Self {
        let w = &v.world;
        let mut view = WorldView::new(small_world(w.height, w.world_surface, w.rock_layer), 1);
        view.sky = v.sky;
        view.sky.lightning = 0.0;
        let ids = world_ids(w).unwrap_or_default();
        let raining = bg.inputs.raining;
        bg.leave_world();
        Self::with(view, bg, ids, UnifiedRandom::new(seed), raining)
    }

    fn with(mut view: WorldView, mut bg: Background, ids: WorldBgIds, rng: UnifiedRandom, raining: bool) -> Self {
        view.sky.game_menu = true;
        view.sky.info = Default::default();
        view.sky.info.is_in_game_menu_or_is_server = true;
        bg.lock_step = true;
        MenuScene { view, bg, ids, rng, x: 0.0, raining, changed_day: false, changed_night: false, locked: false, last: None, owed: 0.0, asked: false }
    }

    /// The ticks that are due at 60 a second, or exactly one (`fixed`, for captures).
    pub fn advance(&mut self, px: (u32, u32), mouse: MenuMouse, making_a_world: bool, first_page: bool, fixed: bool) {
        if making_a_world {
            self.locked = true;
        } else if first_page {
            self.locked = false;
        }
        let now = Instant::now();
        let passed = self.last.map_or(1.0, |l| (now - l).as_secs_f64() * 60.0);
        self.last = Some(now);
        for _ in 0..if fixed { 1 } else { due(&mut self.owed, passed) } {
            self.tick(px, mouse);
        }
    }

    fn tick(&mut self, px: (u32, u32), mouse: MenuMouse) {
        self.update();
        let sky = &mut self.view.sky;
        if !self.raining {
            sky.cloud_alpha = (sky.cloud_alpha - 0.01).max(0.0);
        }
        let mushroom = (sky.smoothed_mushroom_light_influence - 0.02).max(0.0);
        (sky.smoothed_mushroom_light_influence, sky.info.mushroom_biome_influence) = (mushroom, mushroom);
        sky.info.corruption_biome_influence = (self.bg.state.alpha_front_layer[1] * 1000.0) as i32 as f32 / 1000.0;
        sky.info.blood_moon_active = sky.blood_moon;
        sky.atmo = 1.0;
        let colors = set_back_color(sky);
        sky.eclipse_light = colors.eclipse_light;
        self.view.sky_color = colors.sky;
        let y = (self.view.world.world_surface * 16.0 - f64::from(px.1)) as f32;
        self.view.camera = [self.x + px.0 as f32 / 2.0, y + px.1 as f32 / 2.0];
        self.bg.inputs.menu_mouse = Some(mouse);
        self.bg.tick(&self.view, px);
        if let Some(t) = self.bg.sky().sky.grabbed_time {
            self.view.sky.time = t;
        }
        self.x += X_MOVEMENT;
    }

    /// `Main.UpdateMenu`.
    fn update(&mut self) {
        let sky = &mut self.view.sky;
        if !sky.day_time && self.rng.next_max(12) == 0 {
            let stars = &mut self.bg.sky().stars;
            let n = self.rng.next_max(stars.num_stars) as usize;
            if let Some(s) = stars.stars.get_mut(n).filter(|s| !s.hidden && !s.falling) {
                s.fall(&mut self.rng, false, false);
            }
        }
        if self.locked {
            (self.changed_day, self.changed_night) = (true, true);
        } else if sky.day_time {
            self.changed_day = false;
            if !self.changed_night && sky.time >= 27000.0 {
                self.changed_night = true;
                self.bg.inputs.moon_type = self.rng.next_max(9);
                let seen = self.ids.tree_bg[0];
                self.ids = one_choice(&mut self.rng);
                self.ids.set_bg(0, seen);
                self.bg.set_ids(&self.ids);
                self.asked = false;
            }
        } else {
            self.changed_night = false;
            if !self.changed_day && sky.time >= 16200.0 {
                self.changed_day = true;
                let seen = self.ids.corrupt_style;
                self.ids = other_backgrounds(&mut self.rng);
                self.ids.set_bg(1, seen);
                self.bg.set_ids(&self.ids);
                self.asked = false;
            }
        }
        if self.bg.sky().sky.grabbing {
            return;
        }
        if sky.day_time {
            sky.time += 33.88235294117647;
            if sky.time > DAY {
                (sky.time, sky.day_time) = (0.0, false);
            }
        } else {
            sky.time += 30.857142857142858;
            if sky.time > NIGHT {
                (sky.time, sky.day_time, sky.blood_moon) = (0.0, true, false);
                sky.moon_phase = (sky.moon_phase + 1) % 8;
            }
        }
    }

    /// What the menu itself reads of the scene.
    pub fn tell(&mut self, facts: &mut MenuFacts) {
        facts.world_surface = self.view.world.world_surface;
        facts.day_time = self.view.sky.day_time;
        facts.tile_color_r = apply_color_of_the_skies_to_tiles(self.view.sky_color)[0];
        facts.grabbing_sun_or_moon = self.bg.sky().sky.grabbing;
    }

    pub fn draw(&mut self, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>, out: &mut Vec<Sprite>) -> Vec<BgMisc> {
        if !std::mem::replace(&mut self.asked, true) {
            let i = &self.ids;
            // 22 to 25: the hills of the corruption.
            let hills = i.tree_mnt_bg_set[0].iter().chain(&i.tree_bg_set[0]).chain(&i.corrupt_bg).chain(&[22, 23, 24, 25]).filter(|s| **s >= 0);
            for sheet in hills.flat_map(|s| std::iter::once(s).chain(turns(*s))) {
                content.texture(&format!("Images/Background_{sheet}"), renderer);
            }
            // The sky of a whole day and night.
            let sky = (0..42).map(|n| format!("Images/Cloud_{n}")).chain((0..5).map(|n| format!("Images/Star_{n}"))).chain([format!("Images/Moon_{}", self.bg.inputs.moon_type)]);
            for key in sky.chain(trs_present::bg_horizon::sheets().map(String::from)) {
                content.texture(&key, renderer);
            }
        }
        self.bg.draw(1.0, content, renderer, size_of, out);
        self.bg.take_misc()
    }

    /// What a capture of the original needs to show the same moment.
    pub fn report(&self) -> String {
        let (s, i) = (&self.view.sky, &self.bg.inputs);
        format!("day {} time {:.3} x {} tree {} corrupt {} moon {} phase {} clouds {} wind {}", s.day_time, s.time, self.x - X_MOVEMENT, self.ids.tree_bg[0], self.ids.corrupt_style, i.moon_type, s.moon_phase, i.num_clouds, i.wind_speed_current)
    }
}

/// `RandomizeBackgrounds`, again (twice at most) when the forest is the one with the pictures 173.
fn other_backgrounds(r: &mut UnifiedRandom) -> WorldBgIds {
    let mut ids = one_choice(r);
    for _ in 0..2 {
        if ids.tree_bg_set[0][0] == 173 {
            ids = one_choice(r);
        }
    }
    ids
}

/// `WorldGen.RandomizeBackgrounds`.
fn one_choice(r: &mut UnifiedRandom) -> WorldBgIds {
    let mut trees: Vec<i32> = Vec::new();
    while trees.len() < 4 {
        let t = forest(r);
        if !trees.contains(&t) {
            trees.push(t);
        }
    }
    let mut ids = WorldBgIds::default();
    for (bg, t) in [0, 10, 11, 12].into_iter().zip(trees) {
        ids.set_bg(bg, t);
    }
    let corrupt = match r.next_max(6) {
        5 => if r.next_max(2) == 0 { 51 } else { 52 },
        n => n,
    };
    ids.set_bg(1, corrupt);
    ids.set_bg(2, r.next_max(7));
    let mut snow = r.next_max(9);
    if (2..=4).contains(&snow) && r.next_max(2) == 0 {
        snow = snow * 10 + if r.next_max(2) == 0 { 1 } else { 2 };
    }
    ids.set_bg(3, snow);
    ids.set_bg(4, r.next_max(6));
    ids.set_bg(5, r.next_max(7));
    let desert = match r.next_max(6) {
        5 => 51 + r.next_max(5) / 2,
        n => n,
    };
    ids.set_bg(6, desert);
    ids.set_bg(7, r.next_max(8));
    ids.set_bg(8, r.next_max(5));
    ids.set_bg(9, r.next_max(3));
    ids
}

/// `WorldGen.RollRandomForestBGStyle`.
fn forest(r: &mut UnifiedRandom) -> i32 {
    let mut n = r.next_max(14);
    if (n == 1 || n == 2) && r.next_max(2) == 0 {
        n = r.next_max(14);
    }
    if n == 0 {
        n = r.next_max(14);
    }
    if n == 3 && r.next_max(3) == 0 {
        n = 31;
    }
    if n == 5 && r.next_max(2) == 0 {
        n = 51;
    }
    if n == 7 && r.next_max(4) == 0 {
        n = r.next_range(71, 74);
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::background::BgInputs;
    use trs_present::bg_surface::SheetSizes;

    fn scene() -> MenuScene {
        let sizes = SheetSizes { width: vec![1024; 400], height: vec![600; 400] };
        MenuScene::new(&Background::new(sizes, BgInputs::default()), 1)
    }

    #[test]
    fn uneven_frames_of_a_60_hz_screen_get_a_tick_each() {
        let mut owed = 0.0;
        assert!((0..600).all(|i| due(&mut owed, if i % 2 == 0 { 0.97 } else { 1.03 }) == 1));
        // Another screen gets as many as are due in all.
        for hz in [30.0, 50.0, 75.0, 144.0] {
            let mut owed = 0.0;
            let n: u32 = (0..(hz * 10.0) as i32).map(|_| due(&mut owed, 60.0 / hz)).sum();
            assert!((598..=602).contains(&n), "{hz}: {n}");
        }
    }

    #[test]
    fn a_day_and_a_night_pass_and_the_night_shows_the_corruption() {
        let mut s = scene();
        let (mut nights, mut dark) = (0, false);
        for _ in 0..3000 {
            s.tick((1280, 720), MenuMouse::default());
            nights += i32::from(dark && s.view.sky.day_time);
            dark = !s.view.sky.day_time;
            assert!(!s.bg.draws.is_empty());
        }
        assert_eq!((nights, s.view.sky.moon_phase, s.x), (1, 1, 12000.0));
        assert_eq!(s.bg.state.bg_style, i32::from(dark));
    }

    #[test]
    fn the_sun_follows_the_mouse_and_time_stands_still() {
        let mut s = scene();
        s.view.sky.time = 27000.0;
        s.tick((1280, 720), MenuMouse::default());
        let [x, y] = s.bg.sky().sky.celestial_px;
        // The sizes of the pictures are not known here, so the sun is a point.
        s.bg.for_test_sun(100);
        let hold = |x: f32, y: f32| MenuMouse { x: x as i32, y: y as i32, left: true };
        s.tick((1280, 720), hold(x, y));
        assert!(s.bg.sky().sky.grabbing);
        s.tick((1280, 720), hold(x + 300.0, y + 50.0));
        let t = s.view.sky.time;
        s.tick((1280, 720), hold(x + 300.0, y + 50.0));
        assert_eq!(s.view.sky.time, t);
        assert!((s.bg.sky().sky.celestial_px[0] - (x + 300.0)).abs() < 3.0);
        s.tick((1280, 720), MenuMouse::default());
        s.tick((1280, 720), MenuMouse::default());
        assert!(s.view.sky.time > t);
    }
}
