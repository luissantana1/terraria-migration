//! The content loading state (plan 72, 10a.3): vanilla's `LoadContent` and `LoadContent_Deferred` order, one step per frame,
//! with the splash drawn every frame (`Main.DrawSplash`, pristine `Main.cs` 53603-53734). Until the state finishes the client
//! draws only the splash; then the world and the layers take over.
//!
//! The steps are the vanilla steps in vanilla's order (see [`VANILLA_STEPS`]). Textures and sounds are not preloaded here:
//! `trs_assets` streams them on demand (`Content::texture`, the effect-to-sound table of 8h), so the loading state waits only
//! for what the splash draws and for the fonts. Music is the audio driver's (10a.10). Effects (the three shaders) are read by
//! no one: the Rust renderer has its own shaders.
//!
//! `TRS_CONTENT`: the loading state runs by default. `TRS_CONTENT=0` (or `off`) turns it off, and the client goes straight to
//! the frame, as before. Any other value is the install path (`trs_assets`).
//! `TRS_SPLASH=quick` uses vanilla's quick splash timings (`quickSplash`, pristine 53603-53734). The splash set `Splash_n_0..2`
//! is picked at random from 1 to 10 as vanilla does (`AssetInitializer.LoadSplashAssets` 81-92: `new UnifiedRandom().Next(1, 11)`,
//! a fresh generator of its own, not `Main.rand`). `TRS_SPLASH_SET=n` (1-10) forces one set.

use std::time::{Duration, Instant};

use trs_lang::data::Localization;
use trs_render::{Blend, Renderer, ShaderId, Sprite, SpriteSampler, TextureId};
use trs_ui::culture_compare::{set_active_culture, tables_present, Culture};

use crate::content::Content;

/// A loading step, in vanilla's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `LoadContent_Shaders` (Main.cs 10945-ish): PixelShader, TileShader, ScreenShader. Checked, not read.
    Shaders,
    /// `AssetInitializer.LoadSplashAssets` (AssetInitializer.cs 81-92): the splash set and the sunflower, requested and waited for.
    Splash,
    /// `LoadContent_Deferred` music (`LoadMusic_InSteps`): the audio driver's (10a.10). Nothing loads here.
    Music,
    /// `AssetInitializer.Load` fonts (`LoadFonts`, AssetInitializer.cs 103-115): requested and waited for.
    Fonts,
    /// `LoadSounds` (`SoundEngine.Load`) and `LoadTextures`: on demand through `trs_assets`. Nothing waits here.
    Sounds,
    /// `LanguageManager` tables (vanilla's `SetLanguage`, Main.cs 4432-4437) from the data folder.
    Lang,
    /// The culture table of the sort compares (`GameCulture`, plan 70 8g): the English culture is set.
    Culture,
}

/// Vanilla's step order with the source cite of each step (the test checks [`STEPS`] against it).
pub const VANILLA_STEPS: [(Step, &str); 7] = [
    (Step::Shaders, "Main.cs LoadContent_Shaders 10945"),
    (Step::Splash, "AssetInitializer.cs LoadSplashAssets 81"),
    (Step::Music, "Main.cs LoadContent_Deferred 10992, LoadMusic_InSteps"),
    (Step::Fonts, "AssetInitializer.cs Load 94, LoadFonts 103"),
    (Step::Sounds, "AssetInitializer.cs LoadSounds 117, LoadTextures 134"),
    (Step::Lang, "Main.cs SetLanguage 4432, Initialize_AlmostEverything 6683"),
    (Step::Culture, "Main.cs SetLanguage 4432 (GameCulture), culture_compare.rs"),
];

/// The sprite fonts vanilla loads (`LoadFonts`), in its order; index 0 is `Fonts/Mouse_Text`, which `Content` requests first.
pub const FONT_KEYS: [&str; 5] = ["Fonts/Mouse_Text", "Fonts/Item_Stack", "Fonts/Death_Text", "Fonts/Combat_Text", "Fonts/Combat_Crit"];

/// The effect files vanilla loads at `LoadContent_Shaders`.
pub const SHADER_KEYS: [&str; 3] = ["PixelShader", "TileShader", "ScreenShader"];

/// Vanilla's splash timings in frames (`DrawSplash`): fade in from `n3` to `n4`, full to `n5`, fade out over the last `n6`.
const NORMAL: Timings = Timings { n3: 90, n4: 410, n5: 620, n6: 60 };
const QUICK: Timings = Timings { n3: 0, n4: 75, n5: 200, n6: 75 };
/// No splash (our setting, not vanilla's): only the flower while the content loads.
const SKIP: Timings = Timings { n3: 0, n4: 0, n5: 0, n6: 0 };
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timings {
    pub n3: i32,
    pub n4: i32,
    pub n5: i32,
    pub n6: i32,
}

/// The splash alpha at frame `counter` (vanilla's `splashCounter`, counted from 1 at the first splash frame), 0..255:
/// the quartic fade in, full, the fade out, then 0 while the content is still loading (`DrawSplash`, pristine 53603-53734).
pub fn splash_alpha(counter: i32, t: Timings) -> u8 {
    if counter < t.n3 {
        0
    } else if counter <= t.n4 {
        let f = (counter - t.n3) as f32 / (t.n4 - t.n3) as f32;
        (f * f * f * f * 255.0) as u8
    } else if counter <= t.n5 {
        if counter >= t.n5 - t.n6 {
            ((t.n6 - (counter - (t.n5 - t.n6))) as f32 / t.n6 as f32 * 255.0) as u8
        } else {
            255
        }
    } else {
        0
    }
}

/// The sunflower frame drawn at splash counter `frame` (`DrawSplash_LoadingFlower`: `_splashFrameCount / 3`, 19 frames,
/// shown from frame 10): returns the frame index in the sheet.
pub fn flower_frame(splash_frame_count: i32) -> i32 {
    let n = splash_frame_count / 3;
    let n = if n >= 19 { 0 } else { n };
    (n + 10) % 19
}

/// What one loading frame did, for the exit report.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub lines: Vec<String>,
}

/// The loading state. Create it with [`Loader::from_env`]; `None` when `TRS_CONTENT` turns it off.
pub struct Loader {
    steps: Vec<Step>,
    next: usize,
    /// Vanilla's `splashCounter`: frames drawn by the splash.
    counter: i32,
    /// Vanilla's `_splashFrameCount`, cycling 0..70.
    flower_count: i32,
    timings: Timings,
    /// The splash set number (`Splash_n_0..2`).
    set: u32,
    started: Instant,
    /// The loading finished and the splash is no longer drawn.
    finished: bool,
    loaded: bool,
    fonts_requested: bool,
    pub localization: Option<Localization>,
    pub report: Report,
    /// Set when the content could not be found: the state finishes at once with a message.
    no_content: bool,
    step_started: Instant,
    step_times: Vec<(Step, Duration)>,
}

/// The splash set for this run: `TRS_SPLASH_SET` when it holds a number from 1 to 10, else vanilla's random pick
/// (`Next(1, 11)` on a fresh generator seeded by `seed`). A value outside 1-10 is ignored, as before.
pub fn splash_set(forced: Option<&str>, seed: i32) -> u32 {
    if let Some(n) = forced.and_then(|v| v.trim().parse::<u32>().ok()).filter(|n| (1..=10).contains(n)) {
        return n;
    }
    trs_world::rng::UnifiedRandom::new(seed).next_range(1, 11) as u32
}

/// A seed for the splash pick: the clock, as vanilla's `UnifiedRandom()` seeds from `Environment.TickCount`.
fn seed_now() -> i32 {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    (nanos as u64 ^ (nanos >> 32) as u64) as i32
}

impl Loader {
    /// The loading state from the environment, or `None` when `TRS_CONTENT=0` (or `off`) turns it off.
    /// `skip`: the player's setting; `TRS_SPLASH` goes over it.
    pub fn from_env(content: &Content, skip: bool) -> Option<Loader> {
        let setting = std::env::var("TRS_CONTENT").unwrap_or_default();
        if matches!(setting.as_str(), "0" | "off") {
            return None;
        }
        let timings = match std::env::var("TRS_SPLASH").as_deref() {
            Ok("quick") => QUICK,
            Ok("off") => SKIP,
            _ if skip => SKIP,
            _ => NORMAL,
        };
        let forced = std::env::var("TRS_SPLASH_SET").ok();
        let set = splash_set(forced.as_deref(), seed_now());
        Some(Loader::new(content.installed(), timings, set))
    }

    /// The loading state for a content that is (or is not) installed.
    pub fn new(installed: bool, timings: Timings, set: u32) -> Loader {
        let now = Instant::now();
        Loader {
            steps: VANILLA_STEPS.iter().map(|(s, _)| *s).collect(),
            next: 0,
            counter: 0,
            flower_count: 0,
            timings,
            set,
            started: now,
            finished: false,
            loaded: false,
            fonts_requested: false,
            localization: None,
            report: Report::default(),
            no_content: !installed,
            step_started: now,
            step_times: Vec::new(),
        }
    }

    /// Everything has arrived (`Main._isAsyncLoadComplete`); the splash may still be there.
    pub fn loaded(&self) -> bool {
        self.loaded || self.finished
    }

    /// `num7`: the frames in which the splash's black lifts from the menu.
    pub fn fade_frames(&self) -> i32 {
        if self.no_content || self.timings == SKIP { 0 } else if self.timings.n5 == 200 { 75 } else { 120 }
    }

    /// The splash is drawn this frame (the state has not finished).
    pub fn active(&self) -> bool {
        !self.finished
    }

    /// The run shows the splash (the player did not turn it off).
    pub fn shows_splash(&self) -> bool {
        self.timings != SKIP
    }

    pub fn finished(&self) -> bool {
        self.finished
    }

    /// The wall time of each finished step (the frame's own work is not measured: see the status note).
    pub fn step_times(&self) -> &[(Step, Duration)] {
        &self.step_times
    }

    /// Which of [`Loader::splash_keys`] this run uses: only the flower without a splash.
    fn uses(&self, i: usize) -> bool {
        self.shows_splash() || i == 3
    }

    /// The splash textures this state draws, in draw order.
    fn splash_keys(&self) -> [String; 4] {
        [format!("Images/SplashScreens/Splash_{}_0", self.set), format!("Images/SplashScreens/Splash_{}_1", self.set), format!("Images/SplashScreens/Splash_{}_2", self.set), "Images/UI/Sunflower_Loading".to_string()]
    }

    /// One loading frame: runs the current step (at most one per frame), draws the splash into `out` and finishes the state
    /// when the steps are done, the splash has faded out (vanilla: counter past `n5`) and the content has arrived.
    /// `ui_ready`: what the first page draws is there too.
    pub fn frame(&mut self, content: &mut Content, renderer: &mut dyn Renderer, size: (u32, u32), ui_ready: bool, out: &mut Vec<Sprite>) {
        if self.finished {
            return;
        }
        if self.no_content {
            self.skip_without_content();
            return;
        }
        if let Some(&step) = self.steps.get(self.next) {
            if self.run_step(step, content, renderer) {
                self.step_times.push((step, self.step_started.elapsed()));
                self.next += 1;
                self.step_started = Instant::now();
            }
        }
        self.counter += 1;
        self.flower_count = (self.flower_count + 1) % 70;
        let keys = self.splash_keys();
        let ids: [Option<TextureId>; 4] = std::array::from_fn(|i| self.uses(i).then(|| content.texture(&keys[i], &*renderer)).flatten());
        let dims: [Option<(u32, u32)>; 4] = std::array::from_fn(|i| content.texture_dims(&keys[i]));
        let splash_ready = (0..4).all(|i| !self.uses(i) || ids[i].is_some() || content.failed_key(&keys[i]));
        let loaded = self.next >= self.steps.len() && content.loading_done(&*renderer) && content.fonts_done() && ui_ready;
        self.loaded |= loaded && splash_ready;
        self.draw(&ids, &dims, size, out, loaded && splash_ready);
        if loaded && splash_ready && self.counter > self.timings.n5 {
            self.finished = true;
            self.report.lines.push(format!(
                "content: {} steps in {:.2} s, {} frames of splash; {}",
                self.steps.len(),
                self.started.elapsed().as_secs_f64(),
                self.counter,
                content.report().lines().next().unwrap_or("")
            ));
        }
    }

    /// The state without an install: nothing can load, so it finishes at once with a message (the splash is not drawn).
    pub fn skip_without_content(&mut self) {
        if !self.finished {
            self.report.lines.push("content: no install found, the loading state is skipped (set TRS_CONTENT or run trs-extract-assets)".into());
            self.finished = true;
        }
    }

    /// The texts once more as the game has them, without what mods made of them.
    pub fn read_texts(&mut self) {
        let dir = trs_assets::root::data_dir().map(|d| d.join("lang").join("en-US"));
        match dir.map(|d| trs_lang::data::load_english(&d)) {
            Some(Ok(l)) => self.localization = Some(l),
            Some(Err(e)) => eprintln!("[client] the texts were not read again: {e}"),
            None => {}
        }
    }

    /// Runs one step; `true` when it is done. A failed step is reported and counts as done (vanilla's `OnceFailedLoadingAnAsset`).
    fn run_step(&mut self, step: Step, content: &mut Content, renderer: &mut dyn Renderer) -> bool {
        match step {
            Step::Shaders => {
                let missing: Vec<&str> = SHADER_KEYS.iter().copied().filter(|k| !content.has_file(k)).collect();
                if missing.is_empty() {
                    self.report.lines.push("shaders: PixelShader, TileShader, ScreenShader present, not read (the Rust renderer has its own)".into());
                } else {
                    self.report.lines.push(format!("shaders: missing {}", missing.join(", ")));
                }
                true
            }
            Step::Splash => {
                let keys = self.splash_keys();
                keys.iter().enumerate().filter(|(i, _)| self.uses(*i)).all(|(_, k)| content.texture(k, &*renderer).is_some() || content.failed_key(k))
            }
            Step::Music => true,
            Step::Fonts => {
                if !self.fonts_requested {
                    for key in FONT_KEYS {
                        content.request_font(key);
                    }
                    self.fonts_requested = true;
                }
                content.fonts_done()
            }
            Step::Sounds => true,
            Step::Lang => {
                let dir = trs_assets::root::data_dir().map(|d| d.join("lang").join("en-US"));
                match dir.map(|d| trs_lang::data::load_english(&d)) {
                    Some(Ok(loc)) => {
                        self.report.lines.push(format!("lang: en-US tables loaded ({} entries)", loc.manager.entries().len()));
                        self.localization = Some(loc);
                    }
                    Some(Err(e)) => self.report.lines.push(format!("lang: not loaded ({e}); the text keys stay as keys")),
                    None => self.report.lines.push("lang: no data folder; the text keys stay as keys".into()),
                }
                true
            }
            Step::Culture => {
                set_active_culture(Culture::English);
                let tables = if tables_present() { "compare tables built in" } else { "no compare tables: case-insensitive fallback" };
                self.report.lines.push(format!("culture: English ({tables})"));
                true
            }
        }
    }

    /// The splash frame (`DrawSplash`): the back image covering the screen, the tree at the bottom right, the front centred,
    /// and the sunflower once the splash has run for ten seconds or while the content is still loading (`num == 1`).
    fn draw(&self, ids: &[Option<TextureId>; 4], dims: &[Option<(u32, u32)>; 4], size: (u32, u32), out: &mut Vec<Sprite>, all_loaded: bool) {
        let (sw, sh) = (size.0 as f32, size.1 as f32);
        if sw <= 0.0 || sh <= 0.0 {
            return;
        }
        // Vanilla's alpha comes from the frame counter alone (`DrawSplash`: `b` from `splashCounter`; it is 0 after `n5` only while the
        // load is not complete). The port forced 0 as soon as everything had loaded, which with on-demand textures is in the first
        // frames: the whole 620-frame splash was black.
        let alpha = splash_alpha(self.counter, self.timings);
        let waiting_after_n5 = self.counter > self.timings.n5 && !all_loaded;
        let tex = |i: usize| -> Option<(TextureId, (f32, f32))> {
            let (w, h) = dims[i]?;
            Some((ids[i]?, (w as f32, h as f32)))
        };
        let color = |a: u8| trs_render::premultiply([1.0, 1.0, 1.0, a as f32 / 255.0]);
        if let (Some((back, (bw, bh))), Some((tree, (tw, th))), Some((front, (fw, fh)))) = (tex(0), tex(1), tex(2)) {
            let (sx, sy) = (sw / bw, sh / bh);
            let cover = sx.max(sy);
            let fit = sx.min(sy);
            let (cx, cy) = (sw / 2.0, sh / 2.0);
            let c = color(alpha);
            // Back: the cover scale, centred (`scale2`); tree: the fit scale, its corner at the bottom right; front: the fit scale, centred.
            out.push(quad(back, [0.0, 0.0, bw, bh], [cx - bw * cover / 2.0, cy - bh * cover / 2.0, bw * cover, bh * cover], c));
            out.push(quad(tree, [0.0, 0.0, tw, th], [sw - tw * fit, sh - th * fit, tw * fit, th * fit], c));
            out.push(quad(front, [0.0, 0.0, fw, fh], [cx - fw * fit / 2.0, cy - fh * fit / 2.0, fw * fit, fh * fit], c));
        }
        // `num == 1` (past `n5` and not loaded): the flower in plain white; else after ten seconds, in the splash's alpha.
        let flower_drawn = waiting_after_n5 || self.started.elapsed() > Duration::from_secs(10);
        if flower_drawn {
            if let Some((flower, (fw, fh))) = tex(3) {
                let num = (sw / 1920.0).max(sh / 1200.0).max(1.0);
                let (px, py) = (sw / 2.0, sh - 50.0 * num);
                let frame = flower_frame(self.flower_count);
                let fh1 = fh / 19.0;
                let a = if waiting_after_n5 { 255 } else { alpha };
                let (w, h) = (fw, fh1);
                out.push(quad(flower, [0.0, frame as f32 * fh1, w, h], [px - w * num / 2.0, py - h * num / 2.0, w * num, h * num], color(a)));
            }
        }
    }
}

fn quad(texture: TextureId, src: [f32; 4], dst: [f32; 4], color: [f32; 4]) -> Sprite {
    Sprite {
        rot: 0.0,
        origin: [0.0; 2],
        flip_x: false,
        flip_y: false,
        blend: Blend::Alpha,
        corners: None,
        texture,
        src,
        dst,
        color,
        shader: ShaderId::NONE,
        params: [0.0; 8],
        dye: None,
        dye_image: None,
        clip: None,
        sampler: SpriteSampler::Point,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_follow_vanilla_order() {
        let order: Vec<Step> = VANILLA_STEPS.iter().map(|(s, _)| *s).collect();
        assert_eq!(order, [Step::Shaders, Step::Splash, Step::Music, Step::Fonts, Step::Sounds, Step::Lang, Step::Culture]);
        assert_eq!(FONT_KEYS[0], "Fonts/Mouse_Text");
        assert_eq!(FONT_KEYS.len(), 5);
    }

    #[test]
    fn normal_splash_fades_like_vanilla() {
        let n = NORMAL;
        assert_eq!(splash_alpha(0, n), 0);
        assert_eq!(splash_alpha(90, n), 0);
        assert_eq!(splash_alpha(250, n), 15); // f = 0.5, f^4 * 255 = 15.9
        assert_eq!(splash_alpha(410, n), 255);
        assert_eq!(splash_alpha(560, n), 255);
        assert_eq!(splash_alpha(590, n), 127); // (60 - 30) / 60 * 255
        assert_eq!(splash_alpha(620, n), 0);
        assert_eq!(splash_alpha(621, n), 0);
    }

    #[test]
    fn quick_splash_uses_its_own_timings() {
        let q = QUICK;
        assert_eq!(splash_alpha(0, q), 0);
        assert_eq!(splash_alpha(75, q), 255);
        assert_eq!(splash_alpha(137, q), 214); // (75 - 12) / 75 * 255
        assert_eq!(splash_alpha(200, q), 0);
    }

    #[test]
    fn without_a_splash_nothing_shows_and_the_menu_does_not_fade_in() {
        assert!((0..700).all(|n| splash_alpha(n, SKIP) == 0));
        let l = Loader::new(true, SKIP, 1);
        assert_eq!(l.fade_frames(), 0);
        assert_eq!((0..4).filter(|i| l.uses(*i)).collect::<Vec<_>>(), [3], "only the flower is read");
        assert_eq!(Loader::new(true, NORMAL, 1).fade_frames(), 120);
    }

    #[test]
    fn flower_frames_cycle_from_ten() {
        assert_eq!(flower_frame(0), 10);
        assert_eq!(flower_frame(3), 11);
        assert_eq!(flower_frame(27), 0); // n = 9: (9 + 10) % 19
        assert_eq!(flower_frame(57), 10); // n = 19 wraps to 0
    }

    #[test]
    fn no_install_finishes_at_once_with_a_message() {
        let mut loader = Loader::new(false, NORMAL, 1);
        assert!(loader.active());
        loader.skip_without_content();
        assert!(loader.finished());
        assert!(!loader.active());
        assert!(loader.report.lines[0].contains("no install"));
    }

    #[test]
    fn splash_set_is_random_one_to_ten_unless_forced() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..2000 {
            let set = splash_set(None, seed);
            assert!((1..=10).contains(&set), "set {set} out of 1-10");
            seen.insert(set);
        }
        assert_eq!(seen.len(), 10, "every set 1-10 is picked over 2000 seeds");
        assert_eq!(splash_set(Some("7"), 1), 7);
        assert_eq!(splash_set(Some(" 3 "), 1), 3);
        // Out-of-range or unparsable values fall back to the random pick.
        assert!((1..=10).contains(&splash_set(Some("11"), 5)));
        assert!((1..=10).contains(&splash_set(Some("x"), 5)));
        assert_eq!(splash_set(Some("11"), 5), splash_set(None, 5));
    }

    #[test]
    fn splash_set_and_sprites_are_only_for_the_set() {
        let loader = Loader::new(true, NORMAL, 4);
        let keys = loader.splash_keys();
        assert_eq!(keys[0], "Images/SplashScreens/Splash_4_0");
        assert_eq!(keys[2], "Images/SplashScreens/Splash_4_2");
        assert_eq!(keys[3], "Images/UI/Sunflower_Loading");
    }

    /// The user's run: everything loaded within the first frames, and the splash drew nothing for its whole length because the alpha was
    /// forced to 0 once the content had loaded. Vanilla's alpha follows the counter alone.
    #[test]
    fn a_loaded_splash_is_still_drawn_by_the_counter() {
        let mut loader = Loader::new(true, NORMAL, 1);
        let ids = [Some(TextureId(2)), Some(TextureId(3)), Some(TextureId(4)), Some(TextureId(5))];
        let dims = [Some((1920, 1080)), Some((600, 400)), Some((800, 600)), Some((60, 1140))];
        for (counter, want) in [(50, 0.0), (250, 15.0 / 255.0), (410, 1.0), (500, 1.0)] {
            loader.counter = counter;
            let mut out = Vec::new();
            loader.draw(&ids, &dims, (1920, 1018), &mut out, true);
            assert!(out.len() >= 3, "back, tree and front are queued at counter {counter}");
            assert!((out[0].color[3] - want).abs() < 0.01, "counter {counter}: alpha {} want {want}", out[0].color[3]);
        }
        // Past n5 with the content not loaded: alpha 0 and the flower in plain white (vanilla `num == 1`).
        loader.counter = NORMAL.n5 + 1;
        let mut out = Vec::new();
        loader.draw(&ids, &dims, (1920, 1018), &mut out, false);
        assert_eq!(out[0].color[3], 0.0);
        assert_eq!(out.last().unwrap().color[3], 1.0);
    }
}
