//! A new world from the creation screen (plan 74, 15-9b): `UIWorldCreation.FinishCreatingWorld`, `WorldGen.CreateNewWorld` and
//! `WorldFile.SaveNewWorld`. The client makes the world itself (`trs_worldgen`, on a thread) and writes the `.wld` into the host's Worlds
//! folder; the host opens the finished file. `UIWorldLoad` shows the progress.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::thread::JoinHandle;

use trs_lang::data::Localization;
use trs_render::ui::{UiBatch, UiError};
use trs_ui::character_list_item::LoadStatus;
use trs_ui::draw::{Assets, DrawInput};
use trs_ui::game_tips::{draw_tips, GameTipsDisplay, GameTipsProvider, LocalizedTip, TipDrawInput, TipWorldMode};
use trs_ui::menu::MenuRandom;
use trs_ui::popup_text::measure_mouse_text;
use trs_ui::textdraw::{FontId, TextFonts};
use trs_ui::user_interface::FrameInput;
use trs_ui::world_creation::CreateWorldRecord;
use trs_ui::world_list_item::{WorldIn, WorldSeeds};
use trs_ui::world_load::{GenProgressIn, WorldGenFlags, WorldLoadFrame, WorldLoadOut, WorldLoadScreen, WorldLoadTexts};
use trs_worldgen::create::{Failure, NewWorld};
pub use trs_worldgen::order::{path_for, Moment, SeedOptions};
use trs_worldgen::order::{words, Wish};
use trs_worldgen::progress::Watch;

/// `FinishCreatingWorld`: the generator's order for the screen's choices. `secret` holds `SECRET_SEEDS` indices.
pub fn order(r: &CreateWorldRecord, options: &SeedOptions, secret: &[usize], now: &Moment, loc: Option<&Localization>) -> NewWorld {
    let wish = Wish {
        name: r.name.clone(),
        seed: if r.seed_random { String::new() } else { r.seed_text.clone() },
        secret_texts: r.secret_seed_texts.clone(),
        size: r.size,
        game_mode: r.difficulty,
        evil: r.evil - 1,
    };
    let words = loc.map(|l| words(l.manager.categories(), |k| l.manager.get_text_value(k).unwrap_or_default())).unwrap_or_default();
    trs_worldgen::order::order(&wish, options, secret, now, words)
}

/// The world list's row of a finished file, as the host would send it.
fn row(path: &Path, file: &[u8]) -> Result<WorldIn, String> {
    let w = trs_world::wld::read_info(file).map_err(|e| e.to_string())?;
    let seed = w.full_seed_text();
    Ok(WorldIn {
        id: path.to_string_lossy().into_owned(),
        display_name: w.name.clone(),
        name: w.name.clone(),
        file_name: path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        is_favorite: false,
        last_played: w.last_played_binary & 0x3FFF_FFFF_FFFF_FFFF,
        game_mode: w.game_mode,
        seeds: WorldSeeds {
            zenith: w.zenith_world,
            drunk: w.drunk_world,
            for_the_worthy: w.for_the_worthy,
            not_the_bees: w.not_the_bees,
            anniversary: w.anniversary,
            dont_starve: w.dont_starve,
            remix: w.remix_world,
            no_traps: w.no_traps_world,
            skyblock: w.skyblock_world,
        },
        is_hard_mode: w.is_hard_mode,
        has_corruption: !w.has_crimson,
        defeated_moonlord: w.defeated_moonlord,
        has_seed: true,
        seed_text_cropped: seed.clone(),
        seed_text: seed,
        size_name: w.size_name().into(),
        created_text: day_text(w.creation_time_binary),
        load_status: LoadStatus::Ok,
        played_by_active_player: false,
    })
}

/// `CreationTime.ToString("d MMMM yyyy")` of a local time's `ToBinary`.
fn day_text(binary: i64) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let secs = (binary & 0x3FFF_FFFF_FFFF_FFFF) / 10_000_000 - 62_135_596_800;
    let Some((day, month, year)) = trs_worldgen::order::local_day(secs) else { return String::new() };
    format!("{day} {} {year}", MONTHS[(month - 1).clamp(0, 11) as usize])
}

/// How a generation ended.
#[derive(Debug, PartialEq)]
pub enum Made {
    World(Box<WorldIn>),
    Stopped,
    Failed(String),
}

/// `Main.gameTips`: the tips at the bottom of a page that waits.
pub struct Tips {
    provider: GameTipsProvider,
    display: GameTipsDisplay,
}

impl Tips {
    pub fn new(loc: Option<&Localization>) -> Tips {
        let tips = |prefix: &str| Self::with(loc, prefix);
        Tips { provider: GameTipsProvider::new(tips("LoadingTips_Default."), tips("LoadingTips_GamePad."), tips("LoadingTips_Keyboard.")), display: GameTipsDisplay::new() }
    }

    /// `CharacterCreationTipsProvider`: those of the character creation. It rolls among all of them each time; here the last one does not come twice in a row.
    pub fn of_creation(loc: Option<&Localization>) -> Tips {
        Tips { provider: GameTipsProvider::new(Self::with(loc, "LoadingTips_CharacterCreation."), vec![], vec![]), display: GameTipsDisplay::new() }
    }

    fn with(loc: Option<&Localization>, prefix: &str) -> Vec<LocalizedTip> {
        let all = loc.map_or(&[][..], |l| l.manager.entries()).iter().filter(|t| t.key().starts_with(prefix));
        all.map(|t| LocalizedTip { key: t.key().into(), text: t.unformatted().into(), conditions_met: t.conditions_met_with(&|_: &str| None::<trs_lang::Arg>) }).collect()
    }

    /// `TipOffsetY`: how far above the bottom of the screen.
    pub fn set_offset(&mut self, y: f32) {
        self.display.tip_offset_y = y;
    }

    pub fn clear(&mut self) {
        self.display.clear_tips();
    }

    pub fn update(&mut self, seconds: f64, loc: Option<&Localization>, rng: &mut dyn MenuRandom) {
        let provider = &mut self.provider;
        self.display.update(seconds, &mut || provider.roll_available_tip(false, &mut |n| rng.next_max(n)), &|k| loc.and_then(|l| l.manager.get_text_value(k).ok()));
    }

    pub fn draw(&self, screen: [i32; 2], f: &TextFonts, hot_pink: bool, world: TipWorldMode, rng: &mut dyn MenuRandom, batch: &mut UiBatch) -> Result<(), UiError> {
        let at = TipDrawInput { screen_width: screen[0], screen_height: screen[1], hot_pink, world };
        let wrap = |t: &str, w: f32| {
            let units: Vec<u16> = t.encode_utf16().collect();
            String::from_utf16_lossy(&trs_ui::fonts::create_wrapped_text(f.font(FontId::MouseText), &units, w, 0.0, f.break_most))
        };
        let records = self.display.draw_records(&at, &wrap, &|t| measure_mouse_text(f, t), &mut || drunk_text(rng));
        draw_tips(batch, f, &records)
    }
}

/// A world in the making and its screen (`UIWorldLoad`).
pub struct Making {
    watch: Arc<Watch>,
    thread: Option<JoinHandle<Made>>,
    screen: WorldLoadScreen,
    flags: WorldGenFlags,
    messages: std::collections::HashMap<String, String>,
    vampirism: Option<String>,
    tips: Tips,
    seconds: f64,
}

/// The bar in the mods' step `n`, `seconds` after it began. How many steps there are is not known before the last: it comes nearer to its end with each.
fn after_steps(n: i32, seconds: f64) -> f64 {
    let before = |n: i32| 1.0 - 0.92f64.powi(n - 1);
    before(n) + (before(n + 1) - before(n)) * (1.0 - (-seconds / 15.0).exp())
}

/// Generates and saves: `worldGenCallback`. Nothing is written when the generation fails or is stopped.
fn make(new: NewWorld, folder: PathBuf, watch: Arc<Watch>) -> Made {
    let started = std::time::Instant::now();
    let saves = folder.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mods = trs_game::mods::load::of(&saves);
    let (path, file) = match trs_worldgen::order::make(&new, Err(&folder), &mods.no_passes(), watch.clone()) {
        Ok(made) => made,
        Err(Failure::Stopped) => return Made::Stopped,
        Err(Failure::Broken(e)) => return Made::Failed(e),
    };
    eprintln!("[client] new world {:?}, seed {:?}: {} bytes in {:?}, {}", new.header.name, new.header.seed_text, file.len(), started.elapsed(), path.display());
    if !mods.mods.is_empty() {
        trs_game::mods::saves::new_world(&path);
        // The mods' own places, here where it can be seen. If it fails they come when the world is first opened.
        let tell = watch.clone();
        let started = std::time::Instant::now();
        watch.after("Mods are building their places".into(), 0.0);
        let now = std::sync::Mutex::new((String::new(), 0, started));
        let step = |name: &str, n: i32| *now.lock().unwrap() = (name.to_string(), n, std::time::Instant::now());
        // Asked twenty times a second: one step may take half a minute, and the bar must not stand still.
        let stop = || {
            let (name, n, since) = &*now.lock().unwrap();
            if *n > 0 {
                let s = since.elapsed().as_secs_f64();
                let long = if s >= 3.0 { format!(" ({s:.0} s)") } else { String::new() };
                tell.after(format!("{name}: building its places, step {n}{long}"), after_steps(*n, s));
            }
            watch.stop.load(Relaxed)
        };
        match crate::host_link::finish_world(&path.to_string_lossy(), &saves, step, stop) {
            Ok(true) => eprintln!("[client] the mods finished the world in {:?}", started.elapsed()),
            Ok(false) => {
                for end in ["", ".mods", ".bak", ".mods.bak"] {
                    let _ = std::fs::remove_file(format!("{}{end}", path.display()));
                }
                return Made::Stopped;
            }
            Err(e) => eprintln!("[client] {e}; it is done when the world is opened"),
        }
    }
    row(&path, &file).map_or_else(Made::Failed, |r| Made::World(Box::new(r)))
}

impl Making {
    pub fn start(new: NewWorld, folder: PathBuf, options: &SeedOptions, screen: [i32; 2], assets: &Assets, loc: Option<&Localization>, input: &FrameInput) -> Making {
        let text = |k: &str| loc.and_then(|l| l.manager.get_text_value(k).ok()).unwrap_or_default();
        let mut s = WorldLoadScreen::new([screen[0] as f32, screen[1] as f32], 1.0, assets, WorldLoadTexts { canceling: text("UI.Canceling"), generating_bees: text("UI.WorldGenEasterEgg_GeneratingBees") });
        s.open(input);
        let zenith = options.is_on("_Everything");
        let flags = WorldGenFlags {
            drunk_world_gen_text: options.is_on("_Drunk"),
            placing_traps: false,
            get_good_world_gen: options.is_on("_ForTheWorthy"),
            not_the_bees: options.is_on("_NotTheBees"),
            zenith_world: zenith,
            no_traps_world_gen: options.is_on("_NoTraps"),
            crimson: new.choices.evil == 1,
            generating_random_evil: new.choices.evil < 0,
            drunk_world_gen: options.is_on("_Drunk"),
            tenth_anniversary_world_gen: options.is_on("_Anniversary"),
        };
        let messages = loc.and_then(|l| l.legacy_values("gen")).unwrap_or_default().into_iter().enumerate().map(|(i, t)| (format!("LegacyWorldGen.{i}"), t)).collect();
        let vampirism = new.secret.iter().any(|s| s == "vampirism").then(|| text("Misc.Vampirism"));
        let watch = Arc::new(Watch::default());
        let w = watch.clone();
        let thread = std::thread::Builder::new().name("new world".into()).spawn(move || make(new, folder, w)).ok();
        Making { watch, thread, screen: s, flags, messages, vampirism, tips: Tips::new(loc), seconds: 0.0 }
    }

    fn frame(&mut self, screen: [i32; 2], escape: bool, loc: Option<&Localization>) -> WorldLoadFrame {
        let (key, value, total_progress) = self.watch.now();
        if !key.is_empty() && !self.messages.contains_key(&key) {
            let text = loc.and_then(|l| l.manager.get_text_value(&key).ok()).unwrap_or_else(|| key.clone());
            self.messages.insert(key.clone(), text);
        }
        // `GenerationProgress.Message`: a percent sign stands for the pass's share.
        let message = self.messages.get(&key).map_or(String::new(), |m| m.replace('%', &format!("{:.1}%", value * 100.0)));
        // The pass "Traps" is the only one with these two texts.
        self.flags.placing_traps = key == "LegacyWorldGen.34" || key == "LegacyWorldGen.91";
        WorldLoadFrame {
            screen_height: screen[1] as f32,
            progress: Some(GenProgressIn { total_progress, value, message }),
            controller_present: true,
            queued_abort: self.watch.stop.load(Relaxed),
            inventory_pressed: escape,
            flags: self.flags,
        }
    }

    /// One tick of the screen; the end of the generation, once. `sounds` gets the screen's sounds.
    pub fn update(&mut self, screen: [i32; 2], escape: bool, loc: Option<&Localization>, input: &FrameInput, rng: &mut dyn MenuRandom, sounds: &mut Vec<i32>) -> Option<Made> {
        let frame = self.frame(screen, escape, loc);
        if self.screen.update(&frame, input).contains(&WorldLoadOut::QueueAbort) {
            self.watch.stop.store(true, Relaxed);
        }
        sounds.extend(self.screen.ui.tree.sounds.drain(..).map(i32::from));
        self.seconds += input.elapsed_ms / 1000.0;
        self.tips.update(self.seconds, loc, rng);
        if self.thread.as_ref().is_some_and(|t| !t.is_finished()) {
            return None;
        }
        Some(match self.thread.take() {
            Some(t) => t.join().unwrap_or_else(|_| Made::Failed("the generator's thread ended".into())),
            None => Made::Failed("no thread".into()),
        })
    }

    pub fn draw(&mut self, screen: [i32; 2], fonts: Option<&TextFonts>, rng: &mut dyn MenuRandom, input: &DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        let frame = self.frame(screen, false, None);
        let drawn = self.screen.draw(&frame, rng, input, batch)?;
        let (true, Some(f)) = (drawn.draw_tips, fonts) else { return Ok(()) };
        let flags = self.flags;
        let world = TipWorldMode::from_flags(self.vampirism.is_some(), flags.get_good_world_gen, flags.drunk_world_gen_text, self.vampirism.as_deref().unwrap_or(""));
        self.tips.draw(screen, f, flags.tenth_anniversary_world_gen && !flags.zenith_world, world, rng, batch)
    }
}

/// `GameTipsDisplay.Draw`'s text of a drunk world.
fn drunk_text(rng: &mut dyn MenuRandom) -> String {
    let mut t = rng.next_max(999_999_999).to_string();
    for _ in 0..14 {
        if rng.next_max(2) == 0 {
            t.push_str(&rng.next_max(999_999_999).to_string());
        }
    }
    t
}

impl Drop for Making {
    /// The client closes: the generation ends at its next pass and writes nothing more.
    fn drop(&mut self) {
        self.watch.stop.store(true, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_ui::secret_seed::translate_seed;
    use trs_ui::secret_seed_tables::SECRET_SEEDS;
    use trs_worldgen::create::create;

    #[test]
    fn the_bar_of_the_mods_only_goes_forward() {
        let all: Vec<f64> = (1..40).flat_map(|n| [0.0, 1.0, 30.0, 600.0].map(|s| after_steps(n, s))).collect();
        assert!(all[0] == 0.0 && all.windows(2).all(|w| w[0] <= w[1]) && all[all.len() - 1] < 1.0, "{all:?}");
    }

    const NOW: Moment = Moment { ticks: 639_000_000_000_000_000, today: (6, 1), random: 4711, id: [7; 16] };

    fn record(seed: &str, random: bool, secret: &[&str]) -> CreateWorldRecord {
        CreateWorldRecord {
            name: "My World".into(),
            seed_text: seed.into(),
            seed_random: random,
            is_special_seed_text: false,
            secret_seed_texts: secret.iter().map(|s| s.to_string()).collect(),
            size: 0,
            difficulty: 1,
            evil: 2,
        }
    }

    #[test]
    fn the_options_follow_each_other_as_in_vanilla() {
        let on = |o: &SeedOptions| o.special().join(" ");
        let mut o = SeedOptions::default();
        assert_eq!((on(&o).as_str(), o.keys()), ("", vec!["Seed_Normal".to_string()]));
        o.toggle("Seed_Drunk");
        o.toggle("Seed_Skyblock");
        assert_eq!((on(&o).as_str(), o.keys().len()), ("Drunk Skyblock", 2));
        // All seven parts by hand make the whole; one of them off ends it, and the other six stay.
        for k in ["Seed_NotTheBees", "Seed_Celebration", "Seed_TheConstant", "Seed_ForTheWorthy", "Seed_NoTraps"] {
            o.toggle(k);
        }
        assert!(!o.is_on("_Everything"));
        o.toggle("Seed_Remix");
        assert!(o.is_on("_Everything"));
        o.toggle("Seed_Drunk");
        assert_eq!(on(&o), "NotTheBees Anniversary DontStarve ForTheWorthy NoTraps Remix Skyblock");
        // The whole switched on brings its parts, switched off takes them along.
        o.select(Some(8));
        assert_eq!(o.special().len(), 8);
        o.toggle("Seed_Everything");
        assert_eq!(o, SeedOptions::default());
        // A copied seed's bits: 1 drunk, 2 bees, 4 worthy, 8 anniversary, 16 don't starve, 32 remix, 64 no traps, 128 everything, 256 skyblock.
        o.copied(1 | 16 | 256);
        assert_eq!(on(&o), "Drunk DontStarve Skyblock");
        o.copied(128);
        assert_eq!(o.special().len(), 8);
    }

    #[test]
    fn the_seed_text_is_put_together_as_in_vanilla() {
        let o = SeedOptions::default();
        let n = order(&record("Some words", false, &[]), &o, &[], &NOW, None);
        assert_eq!((n.header.seed_text.as_str(), n.choices.seed), ("Some words", translate_seed("Some words")));
        assert_eq!((n.choices.width, n.choices.height, n.choices.evil, n.choices.game_mode), (4200, 1200, 1, 1));
        // The whole text counts for the number, secret seeds included.
        let n = order(&record("", true, &["no surface", "what a horrible night"]), &o, &[4], &NOW, None);
        assert_eq!((n.header.seed_text.as_str(), n.secret.join(" ").as_str()), ("no surface|what a horrible night|4711", "noSurface"));
        assert_eq!(n.choices.seed, translate_seed("no surface|what a horrible night|4711"));
        // Around Halloween a random seed brings its secret seed; a typed one does not.
        for (today, yes) in [((10, 9), false), ((10, 10), true), ((11, 1), true), ((11, 2), false)] {
            let now = Moment { today, ..NOW };
            assert_eq!(order(&record("", true, &[]), &o, &[], &now, None).header.seed_text.starts_with("pumpkinseason|"), yes, "{today:?}");
            assert!(order(&record("5", false, &[]), &o, &[], &now, None).secret.is_empty());
        }
        assert!(trs_ui::secret_seed::check_input_for_secret_seed("pumpkinseason").is_some_and(|(i, _)| SECRET_SEEDS[i].field == "halloweenGen"));
    }

    #[test]
    fn the_file_has_the_name_and_the_list_shows_the_world() {
        let folder = std::env::temp_dir().join(format!("trs-new-world-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(path_for(&folder, "A b/c.d*e"), folder.join("A_b-c_d_e.wld"));
        let mut n = order(&record("5", false, &[]), &SeedOptions::default(), &[], &Moment::now(), None);
        n.choices.special = vec!["Skyblock".into()];
        // Stopped before the first pass is over: no file.
        let stop = Arc::new(Watch::default());
        stop.stop.store(true, Relaxed);
        assert_eq!(make(n.clone(), folder.clone(), stop), Made::Stopped);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
        let file = create(&n, Default::default(), |_, l| l.passes.truncate(1)).unwrap();
        std::fs::write(path_for(&folder, "My World"), &file).unwrap();
        assert_eq!(path_for(&folder, "My World"), folder.join("My_World2.wld"));
        let r = row(&folder.join("My_World.wld"), &file).unwrap();
        assert_eq!((r.name.as_str(), r.file_name.as_str(), r.size_name.as_str(), r.game_mode), ("My World", "My_World", "Small", 1));
        assert_eq!((r.seed_text.as_str(), r.has_corruption, r.seeds.skyblock), ("1.2.2.256.5", false, true));
        assert!(r.created_text.len() >= 10, "{}", r.created_text);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
