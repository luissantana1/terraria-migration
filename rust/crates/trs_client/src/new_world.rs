//! A new world from the creation screen (plan 74, 15-9b): `UIWorldCreation.FinishCreatingWorld`, `WorldGen.CreateNewWorld` and
//! `WorldFile.SaveNewWorld`. The client makes the world itself (`trs_worldgen`, on a thread) and writes the `.wld` into the host's Worlds
//! folder; the host opens the finished file. `UIWorldLoad` shows the progress.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use trs_lang::data::Localization;
use trs_render::ui::{UiBatch, UiError};
use trs_ui::character_list_item::LoadStatus;
use trs_ui::draw::{Assets, DrawInput};
use trs_ui::game_tips::{draw_tips, GameTipsDisplay, GameTipsProvider, LocalizedTip, TipDrawInput, TipWorldMode};
use trs_ui::menu::MenuRandom;
use trs_ui::popup_text::measure_mouse_text;
use trs_ui::secret_seed::translate_seed;
use trs_ui::secret_seed_tables::SECRET_SEEDS;
use trs_ui::textdraw::{FontId, TextFonts};
use trs_ui::user_interface::FrameInput;
use trs_ui::world_creation::CreateWorldRecord;
use trs_ui::world_list_item::{WorldIn, WorldSeeds};
use trs_ui::world_load::{GenProgressIn, WorldGenFlags, WorldLoadFrame, WorldLoadOut, WorldLoadScreen, WorldLoadTexts};
use trs_worldgen::create::{create, Failure, NewWorld};
use trs_worldgen::progress::Watch;
use trs_worldgen::start::Choices;
use trs_worldgen::wld::Header;

use crate::seed_options::SEED_OPTIONS;

/// `WorldGenerationOptions`: which special seeds are on, and how one changes the others. In the order of [`SEED_OPTIONS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeedOptions([bool; 10]);

const NORMAL: usize = 0;
const EVERYTHING: usize = 8;
/// `WorldSeedOption_Everything.Dependencies`.
const PARTS: [usize; 7] = [7, 2, 1, 6, 4, 3, 5];
/// `WorldFileData.seedOptionsInOrder`: the bits of a copied seed.
const MASK: [usize; 9] = [2, 1, 5, 3, 4, 7, 6, 8, 9];

impl Default for SeedOptions {
    /// After `Reset`: a normal world.
    fn default() -> Self {
        let mut on = [false; 10];
        on[NORMAL] = true;
        SeedOptions(on)
    }
}

impl SeedOptions {
    /// `AWorldGenerationOption.Enabled = v`, with `OnEnabledStateChanged` and then the two listeners of `OnOptionStateChanged`.
    fn set(&mut self, i: usize, v: bool) {
        if self.0[i] == v {
            return;
        }
        self.0[i] = v;
        if i == NORMAL && v {
            (1..10).for_each(|o| self.set(o, false));
        }
        if i == EVERYTHING && (v || PARTS.iter().all(|&p| self.0[p])) {
            PARTS.iter().for_each(|&p| self.set(p, self.0[EVERYTHING]));
        }
        self.set(NORMAL, !self.0[1..].contains(&true));
        if PARTS.contains(&i) && self.0[i] != self.0[EVERYTHING] {
            self.set(EVERYTHING, PARTS.iter().all(|&p| self.0[p]));
        }
    }
    pub fn toggle(&mut self, key: &str) {
        if let Some(i) = SEED_OPTIONS.iter().position(|o| o.key == key) {
            self.set(i, !self.0[i]);
        }
    }
    /// `SelectOption(option)`.
    pub fn select(&mut self, option: Option<usize>) {
        self.set(NORMAL, true);
        if let Some(i) = option {
            self.set(i, true);
        }
    }
    /// `Reset` and `EnableSeedOptions(mask)`.
    pub fn copied(&mut self, mask: i32) {
        self.select(None);
        for (bit, &i) in MASK.iter().enumerate() {
            if mask >> bit & 1 == 1 {
                self.set(i, true);
            }
        }
    }
    fn is_on(&self, class: &str) -> bool {
        SEED_OPTIONS.iter().zip(self.0).any(|(o, on)| on && o.class.ends_with(class))
    }
    /// The keys of the options that are on (`Seed_*`).
    pub fn keys(&self) -> Vec<String> {
        SEED_OPTIONS.iter().zip(self.0).filter(|(_, on)| *on).map(|(o, _)| o.key.to_string()).collect()
    }
    /// The special seeds by the generator's names.
    fn special(&self) -> Vec<String> {
        SEED_OPTIONS.iter().zip(self.0).skip(1).filter(|(_, on)| *on).map(|(o, _)| o.class["WorldSeedOption_".len()..].to_string()).collect()
    }
}

/// What the clock and chance give a new world.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// .NET ticks of the time now, UTC.
    pub ticks: i64,
    /// Month and day where the player is.
    pub today: (i32, i32),
    /// `new UnifiedRandom().Next()`.
    pub random: i32,
    /// `Guid.NewGuid()`.
    pub id: [u8; 16],
}

#[repr(C)]
#[derive(Default)]
struct Tm {
    fields: [i32; 16],
}
extern "C" {
    #[cfg_attr(windows, link_name = "_localtime64")]
    fn localtime(time: *const i64) -> *const Tm;
}

impl Moment {
    pub fn now() -> Moment {
        let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        // `struct tm` starts with seconds, minutes, hours, day of the month, month from 0.
        let tm = unsafe { localtime(&(t.as_secs() as i64)).as_ref().map_or((1, 1), |t| (t.fields[4] + 1, t.fields[3])) };
        // The keys of a `RandomState` come from the system's random source.
        let chance = || std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), t.as_nanos());
        let mut id = [0; 16];
        id[..8].copy_from_slice(&chance().to_le_bytes());
        id[8..].copy_from_slice(&chance().to_le_bytes());
        // Version 4, variant 1, as every random Guid.
        id[7] = id[7] & 0x0F | 0x40;
        id[8] = id[8] & 0x3F | 0x80;
        Moment { ticks: 621_355_968_000_000_000 + (t.as_nanos() / 100) as i64, today: tm, random: (chance() % i32::MAX as u64) as i32, id }
    }
}

/// `Main.isHalloweenDateNow()`.
fn halloween((month, day): (i32, i32)) -> bool {
    month == 10 && day >= 10 || month == 11 && day <= 1
}

/// `FinishCreatingWorld`: the generator's order for the screen's choices. `secret` holds `SECRET_SEEDS` indices.
pub fn order(r: &CreateWorldRecord, options: &SeedOptions, secret: &[usize], now: &Moment, loc: Option<&Localization>) -> NewWorld {
    let mut secret: Vec<String> = secret.iter().map(|&i| SECRET_SEEDS[i].field.to_string()).collect();
    let mut text = r.seed_text.clone();
    if r.seed_random {
        text = now.random.to_string();
        // `SetSeedToRandomWithCurrentEvents`.
        if halloween(now.today) {
            text = format!("pumpkinseason|{text}");
            if !secret.iter().any(|s| s == "halloweenGen") {
                secret.push("halloweenGen".into());
            }
        }
    }
    if !r.secret_seed_texts.is_empty() {
        text = format!("{}|{text}", r.secret_seed_texts.join("|"));
    }
    let (width, height) = [(4200, 1200), (6400, 1800), (8400, 2400)][r.size.clamp(0, 2) as usize];
    let mut words = std::collections::HashMap::new();
    for (category, keys) in loc.map_or(&[][..], |l| l.manager.categories()) {
        if trs_worldgen::given::is_category(category) {
            for (i, key) in keys.iter().enumerate() {
                let word = loc.and_then(|l| l.manager.get_text_value(&format!("{category}.{key}")).ok()).unwrap_or_default();
                words.insert(format!("{category}:{i}"), word.clone());
                words.insert(format!("{category}.{key}"), word);
            }
        }
    }
    NewWorld {
        choices: Choices { width, height, seed: translate_seed(&text), evil: r.evil - 1, game_mode: r.difficulty, special: options.special(), today: now.today },
        secret,
        // `DateTime.ToBinary` of a local and of a UTC time.
        header: Header { name: r.name.clone(), seed_text: text, id: now.id, created: now.ticks | i64::MIN, saved: now.ticks | 1 << 62, manifest: String::new() },
        words,
    }
}

/// `Main.GetWorldPathFromName`: the file of a new world of that name, with a number when there is one already.
pub fn path_for(folder: &Path, name: &str) -> PathBuf {
    let name: String = name.chars().map(|c| match c {
        ' ' | '.' | '*' => '_',
        '/' | '\0' => '-',
        // Not allowed in a file name on Windows.
        '"' | '<' | '>' | '|' | ':' | '?' | '\\' | '\u{1}'..='\u{1f}' if cfg!(windows) => '-',
        c => c,
    }).collect();
    let plain = folder.join(format!("{name}.wld"));
    if !plain.exists() {
        return plain;
    }
    (2..).map(|n| folder.join(format!("{name}{n}.wld"))).find(|p| !p.exists()).unwrap()
}

/// The world list's row of a finished file, as the host would send it.
fn row(path: &Path, file: &[u8]) -> Result<WorldIn, String> {
    let w = trs_world::wld::read_info(file).map_err(|e| e.to_string())?;
    let bits = [w.drunk_world, w.not_the_bees, w.for_the_worthy, w.anniversary, w.dont_starve, w.remix_world, w.no_traps_world, w.zenith_world, w.skyblock_world];
    let mask: i32 = bits.iter().enumerate().map(|(i, &b)| i32::from(b) << i).sum();
    let size = [4200, 6400, 8400].iter().position(|&x| x == w.width).map_or(0, |i| i + 1);
    let seed = format!("{size}.{}.{}.{mask}.{}", w.game_mode + 1, if w.has_crimson { 2 } else { 1 }, w.seed);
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
    let Some(t) = (unsafe { localtime(&secs).as_ref() }) else { return String::new() };
    format!("{} {} {}", t.fields[3], MONTHS[t.fields[4].clamp(0, 11) as usize], t.fields[5] + 1900)
}

/// How a generation ended.
#[derive(Debug, PartialEq)]
pub enum Made {
    World(Box<WorldIn>),
    Stopped,
    Failed(String),
}

/// A world in the making and its screen (`UIWorldLoad`).
pub struct Making {
    watch: Arc<Watch>,
    thread: Option<JoinHandle<Made>>,
    screen: WorldLoadScreen,
    flags: WorldGenFlags,
    messages: std::collections::HashMap<String, String>,
    vampirism: Option<String>,
    provider: GameTipsProvider,
    tips: GameTipsDisplay,
    seconds: f64,
}

/// Generates and saves: `worldGenCallback`. Nothing is written when the generation fails or is stopped.
fn make(new: NewWorld, folder: PathBuf, watch: Arc<Watch>) -> Made {
    let started = std::time::Instant::now();
    let file = match create(&new, watch, |_, _| ()) {
        Ok(f) => f,
        Err(Failure::Stopped) => return Made::Stopped,
        Err(Failure::Broken(e)) => return Made::Failed(e),
    };
    let path = path_for(&folder, &new.header.name);
    // Under another name first: a file that is cut short never looks like a world.
    let part = path.with_extension("wld.part");
    let saved = trs_saveguard::create_dir_all(&folder).and_then(|_| trs_saveguard::write(&part, &file)).and_then(|_| trs_saveguard::rename(&part, &path));
    if let Err(e) = saved {
        return Made::Failed(format!("{}: {e}", path.display()));
    }
    eprintln!("[client] new world {:?}, seed {:?}: {} bytes in {:?}, {}", new.header.name, new.header.seed_text, file.len(), started.elapsed(), path.display());
    row(&path, &file).map_or_else(Made::Failed, |r| Made::World(Box::new(r)))
}

impl Making {
    pub fn start(new: NewWorld, folder: PathBuf, options: &SeedOptions, screen: [i32; 2], assets: &Assets, loc: Option<&Localization>, input: &FrameInput) -> Making {
        let text = |k: &str| loc.and_then(|l| l.manager.get_text_value(k).ok()).unwrap_or_default();
        let tips = |prefix: &str| -> Vec<LocalizedTip> {
            let all = loc.map_or(&[][..], |l| l.manager.entries()).iter().filter(|t| t.key().starts_with(prefix));
            all.map(|t| LocalizedTip { key: t.key().into(), text: t.unformatted().into(), conditions_met: t.conditions_met_with(&|_: &str| None::<trs_lang::Arg>) }).collect()
        };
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
        let provider = GameTipsProvider::new(tips("LoadingTips_Default."), tips("LoadingTips_GamePad."), tips("LoadingTips_Keyboard."));
        Making { watch, thread, screen: s, flags, messages, vampirism, provider, tips: GameTipsDisplay::new(), seconds: 0.0 }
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
        let provider = &mut self.provider;
        self.tips.update(self.seconds, &mut || provider.roll_available_tip(false, &mut |n| rng.next_max(n)), &|k| loc.and_then(|l| l.manager.get_text_value(k).ok()));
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
        let at = TipDrawInput { screen_width: screen[0], screen_height: screen[1], hot_pink: flags.tenth_anniversary_world_gen && !flags.zenith_world, world };
        let wrap = |t: &str, w: f32| {
            let units: Vec<u16> = t.encode_utf16().collect();
            String::from_utf16_lossy(&trs_ui::fonts::create_wrapped_text(f.font(FontId::MouseText), &units, w, 0.0, f.break_most))
        };
        let records = self.tips.draw_records(&at, &wrap, &|t| measure_mouse_text(f, t), &mut || drunk_text(rng));
        draw_tips(batch, f, &records)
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
        o.select(Some(EVERYTHING));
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
