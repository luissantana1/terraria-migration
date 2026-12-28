//! The order for a new world: what the player chose, on the client's creation screen or at the server's console, put together as vanilla does
//! (`UIWorldCreation.FinishCreatingWorld`, `WorldFile.LoadWorld` of a server that makes its world).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use terraria_rs::secret_seed::translate_seed;
use terraria_rs::secret_seed_tables::SECRET_SEEDS;

use crate::create::{create, Failure, NewWorld};
use crate::progress::Watch;
use crate::seed_options_gen::SEED_OPTIONS;
use crate::start::Choices;
use crate::wld::Header;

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
    /// The option at this place of [`SEED_OPTIONS`].
    pub fn on(&self, i: usize) -> bool {
        self.0[i]
    }
    pub fn is_on(&self, class: &str) -> bool {
        SEED_OPTIONS.iter().zip(self.0).any(|(o, on)| on && o.class.ends_with(class))
    }
    /// The keys of the options that are on (`Seed_*`).
    pub fn keys(&self) -> Vec<String> {
        SEED_OPTIONS.iter().zip(self.0).filter(|(_, on)| *on).map(|(o, _)| o.key.to_string()).collect()
    }
    /// The special seeds by the generator's names.
    pub fn special(&self) -> Vec<String> {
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

/// Day, month from 1 and year where the player is, of a time in Unix seconds.
pub fn local_day(seconds: i64) -> Option<(i32, i32, i32)> {
    // `struct tm` starts with seconds, minutes, hours, day of the month, month from 0, years since 1900.
    unsafe { localtime(&seconds).as_ref() }.map(|t| (t.fields[3], t.fields[4] + 1, t.fields[5] + 1900))
}

impl Moment {
    pub fn now() -> Moment {
        let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let today = local_day(t.as_secs() as i64).map_or((1, 1), |(day, month, _)| (month, day));
        // The keys of a `RandomState` come from the system's random source.
        let chance = || std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), t.as_nanos());
        let mut id = [0; 16];
        id[..8].copy_from_slice(&chance().to_le_bytes());
        id[8..].copy_from_slice(&chance().to_le_bytes());
        // Version 4, variant 1, as every random Guid.
        id[7] = id[7] & 0x0F | 0x40;
        id[8] = id[8] & 0x3F | 0x80;
        Moment { ticks: 621_355_968_000_000_000 + (t.as_nanos() / 100) as i64, today, random: (chance() % i32::MAX as u64) as i32, id }
    }
}

/// `Main.isHalloweenDateNow()`.
fn halloween((month, day): (i32, i32)) -> bool {
    month == 10 && day >= 10 || month == 11 && day <= 1
}

/// The choices for a new world.
#[derive(Clone, Debug, Default)]
pub struct Wish {
    pub name: String,
    /// Empty: a seed by chance.
    pub seed: String,
    /// The secret seeds that go in front of the seed, as they were typed.
    pub secret_texts: Vec<String>,
    /// 0 small, 1 medium, 2 large.
    pub size: i32,
    /// `Main.GameMode`.
    pub game_mode: i32,
    /// `WorldGenParam_Evil`: -1 by chance, 0 corruption, 1 crimson.
    pub evil: i32,
}

/// The words the generator asks for, from the categories of the language's table and its texts.
pub fn words(categories: &[(String, Vec<String>)], text: impl Fn(&str) -> String) -> HashMap<String, String> {
    let mut words = HashMap::new();
    for (category, keys) in categories.iter().filter(|c| crate::given::is_category(&c.0)) {
        for (i, key) in keys.iter().enumerate() {
            let word = text(&format!("{category}.{key}"));
            words.insert(format!("{category}:{i}"), word.clone());
            words.insert(format!("{category}.{key}"), word);
        }
    }
    words
}

/// `FinishCreatingWorld`: the generator's order for the player's choices. `secret` holds `SECRET_SEEDS` indices.
pub fn order(wish: &Wish, options: &SeedOptions, secret: &[usize], now: &Moment, words: HashMap<String, String>) -> NewWorld {
    let mut secret: Vec<String> = secret.iter().map(|&i| SECRET_SEEDS[i].field.to_string()).collect();
    let mut text = wish.seed.clone();
    if text.is_empty() {
        text = now.random.to_string();
        // `SetSeedToRandomWithCurrentEvents`.
        if halloween(now.today) {
            text = format!("pumpkinseason|{text}");
            if !secret.iter().any(|s| s == "halloweenGen") {
                secret.push("halloweenGen".into());
            }
        }
    }
    if !wish.secret_texts.is_empty() {
        text = format!("{}|{text}", wish.secret_texts.join("|"));
    }
    let (width, height) = [(4200, 1200), (6400, 1800), (8400, 2400)][wish.size.clamp(0, 2) as usize];
    NewWorld {
        choices: Choices { width, height, seed: translate_seed(&text), evil: wish.evil, game_mode: wish.game_mode, special: options.special(), today: now.today },
        secret,
        // `DateTime.ToBinary` of a local and of a UTC time.
        header: Header { name: wish.name.clone(), seed_text: text, id: now.id, created: now.ticks | i64::MIN, saved: now.ticks | 1 << 62, manifest: String::new() },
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

/// Generates the world and writes it to `path`, or gives it a free name in the folder (`Err`). Nothing is written when it fails or is stopped.
pub fn make(new: &NewWorld, path: Result<PathBuf, &Path>, without: &[String], watch: Arc<Watch>) -> Result<(PathBuf, Vec<u8>), Failure> {
    let file = create(new, watch, |_, l| l.passes.iter_mut().filter(|p| without.contains(&p.name)).for_each(|p| p.enabled = false))?;
    let path = path.unwrap_or_else(|folder| path_for(folder, &new.header.name));
    // Under another name first: a file that is cut short never looks like a world.
    let part = path.with_extension("wld.part");
    let folder = path.parent().unwrap_or(Path::new(""));
    let there = if folder.as_os_str().is_empty() { Ok(()) } else { trs_saveguard::create_dir_all(folder) };
    let saved = there.and_then(|_| trs_saveguard::write(&part, &file)).and_then(|_| trs_saveguard::rename(&part, &path));
    saved.map_err(|e| Failure::Broken(format!("{}: {e}", path.display())))?;
    Ok((path, file))
}
