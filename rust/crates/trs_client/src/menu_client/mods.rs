//! Plan 82, 14e-1: the Mods menu. Games with mods have their own characters and worlds (`trs_game::mods::manage`), and are reached from here only: Play
//! starts the host behind the menu again with the folder of those saves, and the title page goes back to vanilla's.

use super::*;
use std::path::{Path, PathBuf};
use trs_tmods::{Job, Tmod, Translated};
use trs_game::mods::load::What;
use trs_game::mods::manage::{self, Seen, State};
use trs_game::mods::settings::{self, Kind};
use trs_game::quality;
use trs_ui::cards::{Card, CardsOut, CardsScreen, Page, Progress, GOLD, GREEN, GREY, RED, WHITE};

const TRANSLATE: &str = "Translate tModLoader Mods";

/// What a button of a question does. Every one closes it first.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Back,
    Manage,
    /// Start the games with mods, whatever could not be loaded.
    Start,
    PlayWorld(WorldItemOut),
    Delete(PathBuf),
    /// The marked ones, those too that were translated before.
    Translate,
}

#[derive(Clone, Debug, PartialEq)]
enum Shown {
    Manage(Vec<Seen>),
    /// The mods that have settings, by name.
    WithSettings(Vec<String>),
    /// The settings and then the keys of one mod: its name, and those the search shows.
    Settings(String, Vec<String>),
    /// The things in a setting that is a list, by name, and those that can be added to it.
    List(String, Vec<String>),
    Add(String, Vec<String>),
    /// The creatures that can be summoned in a Journey world, by net id; true: enemies.
    Summon(bool, Vec<i32>),
    /// The files of vanilla that can be copied.
    Copy { worlds: bool, files: Vec<String> },
    Question(Vec<Act>),
    /// The mods of tModLoader; the first card is a text.
    Tmods,
    /// Those that are being translated, and what became of them.
    Job,
    /// While the game with mods starts; it goes by itself.
    Loading,
}

/// What comes when the mods are read: a screen of the menu, or the settings of one mod, from a list that was this far down.
#[derive(Clone, Debug, PartialEq)]
enum Then {
    Screen(&'static str),
    Settings(String, f32),
}

/// What a page goes back to.
#[derive(Clone, Debug, PartialEq)]
enum From {
    Menu(i32),
    /// The list of characters or worlds it was opened from, made anew.
    List(&'static str),
    /// The screen under it.
    Screen,
    Manage,
    Settings,
    /// The settings of one mod.
    Mod(String),
    /// The list that is a setting, by its key.
    Things(String),
    /// The world it was opened over.
    World,
    Tmods,
}

/// The characters and worlds of the side that is not shown.
#[derive(Default)]
struct Lists {
    lists: HostMenuLists,
    made: Vec<trs_ui::world_list_item::WorldIn>,
    made_characters: Vec<trs_ui::character_list_item::PlayerIn>,
    erased: Vec<String>,
}

/// The mods of tModLoader to choose from.
struct Tmods {
    folders: Vec<PathBuf>,
    all: Vec<(Tmod, bool)>,
    /// All that are there, Steam's too when another folder is shown: a mod can need them.
    here: Vec<Tmod>,
    /// What the player typed; the list shows the mods with all of its words.
    search: String,
    /// How far down the list is, while the page about one mod is open.
    at: f32,
    problem: Option<String>,
}

#[derive(Default)]
pub struct ModsMenu {
    /// Vanilla's folder of saves; the mods and the saves with mods lie in it.
    pub saves: Option<PathBuf>,
    /// The characters and worlds are those of games with mods.
    pub modded: bool,
    /// Another host is wanted behind the menu.
    changed: bool,
    /// Single Player or (true) Multiplayer waits for it.
    waiting: Option<bool>,
    /// The page of that time: whether the mods are read, what it said last and since when, and how far it was.
    is_read: bool,
    said: Option<(String, std::time::Instant)>,
    far: f32,
    /// The host is there; the list is not shown before the pictures of the characters are, unless they take long: the time it began.
    dressing: Option<std::time::Instant>,
    /// Which of the two is asked for.
    others: bool,
    /// The Controls page was opened from the Mods menu.
    pub(super) controls: bool,
    /// The key of a mod that is being set.
    listening: Option<String>,
    /// The setting whose number is being written, and what is written.
    writing: Option<(String, String)>,
    /// The mods whose settings can be changed, and all there are, as they were when Mod Settings was opened: reading them again takes a while.
    read: std::sync::Arc<trs_game::mods::load::Loaded>,
    /// `on` as the player reads them.
    on_titles: Vec<String>,
    titles: Vec<Seen>,
    /// All a list can have, of this setting.
    things: (String, Vec<(String, String)>),
    /// The search in the lists of things.
    find: String,
    /// The one in Mod Settings, and in the settings of one mod.
    find_mod: String,
    find_setting: String,
    /// The option whose own page is open (Quality of Life), and how the page with all of them was: how far down, and its search.
    option: Option<(String, f32, String)>,
    /// What can be summoned (net id, name, what is said beside it), how many of which were, and those that are still to be sent to the game.
    creatures: Vec<(i32, String, &'static str)>,
    called: std::collections::BTreeMap<i32, u32>,
    pub summoned: Vec<[i32; 2]>,
    /// The pages lie over a world.
    in_game: bool,
    /// A key was set: the names of all, for the game that runs.
    pub keys_set: Option<Vec<String>>,
    /// `keyboard_only` has looked at what was kept.
    keyboard_read: bool,
    other: Lists,
    want: Option<(Page, Shown, From, f32)>,
    page: Option<(CardsScreen, Shown, From)>,
    tmods: Option<Tmods>,
    /// The mods in the folder as Manage Mods read them, its search, and how far down its list is while another page is over it.
    seen: Vec<Seen>,
    search: String,
    at: f32,
    /// The settings of a mod were opened from Manage Mods, whose list was this far down; else from Mod Settings.
    managed: Option<f32>,
    /// It goes on whatever the menu shows, also in a world.
    job: Option<Job>,
    /// The mods are being read aside, and the page that waits for them.
    reading: Option<(std::thread::JoinHandle<()>, Then)>,
    /// The Mods menu was there at the last tick.
    at_mods: bool,
    /// The system's folder dialog is wanted; the answer goes to [`MenuClient::tmods_from`].
    pub want_folder: bool,
    /// `NAME VERSION` of what the host was started with.
    on: Vec<String>,
}

impl ModsMenu {
    pub fn is_open(&self) -> bool {
        self.page.is_some() || self.want.is_some()
    }
    /// A mod's key waits for the next one that is pressed.
    pub fn is_listening(&self) -> bool {
        self.listening.is_some()
    }
    /// A list with a search is open: what is typed goes there.
    pub fn searching(&self) -> bool {
        let shown = self.want.as_ref().map(|w| &w.1).or(self.page.as_ref().map(|p| &p.1));
        match shown {
            Some(Shown::Tmods) => self.tmods.as_ref().is_some_and(|t| !t.all.is_empty()),
            Some(Shown::Manage(_)) => !self.seen.is_empty(),
            Some(Shown::List(..) | Shown::Add(..) | Shown::Summon(..)) => true,
            Some(Shown::WithSettings(_)) => !self.titles.is_empty(),
            // The awaited key is no letter of the search.
            Some(Shown::Settings(..)) => self.listening.is_none(),
            _ => false,
        }
    }
    /// What is typed goes to a page of the mods: a search or a number.
    pub fn writes(&self) -> bool {
        self.writing.is_some() || self.searching()
    }
    fn search(&mut self) -> &mut String {
        let shown = self.want.as_ref().map(|w| &w.1).or(self.page.as_ref().map(|p| &p.1));
        if matches!(shown, Some(Shown::List(..) | Shown::Add(..) | Shown::Summon(..))) {
            return &mut self.find;
        }
        match shown {
            Some(Shown::WithSettings(_)) => return &mut self.find_mod,
            Some(Shown::Settings(..)) => return &mut self.find_setting,
            _ => {}
        }
        match &mut self.tmods {
            Some(t) => &mut t.search,
            None => &mut self.search,
        }
    }
    pub fn screen(&mut self) -> Option<&mut CardsScreen> {
        self.page.as_mut().map(|p| &mut p.0)
    }
}

/// `3 blocks`.
fn count(what: What, n: usize) -> String {
    let (one, more) = match what {
        What::Tile => ("block", "blocks"),
        What::Npc => ("creature", "creatures"),
        What::Projectile => ("projectile", "projectiles"),
        What::Buff => ("buff", "buffs"),
        _ => ("item", "items"),
    };
    format!("{n} {}", if n == 1 { one } else { more })
}

fn line(s: impl Into<String>, c: [u8; 4]) -> (String, [u8; 4]) {
    (s.into(), c)
}

fn question(title: &str, lines: Vec<(String, [u8; 4])>, buttons: &[&str]) -> Page {
    Page { title: title.into(), cards: vec![Card { lines, ..Card::default() }], buttons: buttons.iter().map(|b| b.to_string()).collect(), ..Page::default() }
}

fn open_folder(folder: &Path) {
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    // The AppImage's own libraries are not for other programs.
    match std::process::Command::new(program).arg(folder).env_remove("LD_LIBRARY_PATH").spawn() {
        Ok(mut c) => drop(std::thread::spawn(move || c.wait())),
        Err(e) => eprintln!("[client] {program}: {e}"),
    }
}

fn tmods_in(folders: Vec<PathBuf>) -> Tmods {
    let all: Vec<_> = trs_tmods::find(&folders).into_iter().map(|m| (m, false)).collect();
    let own = trs_tmods::folders();
    let more = if own == folders { vec![] } else { trs_tmods::find(&own) };
    let here = all.iter().map(|m| &m.0).chain(&more).cloned().collect();
    Tmods { all, here, folders, search: String::new(), at: 0.0, problem: None }
}

/// Which ones have all the words of the search: first those that have them in their names, then those with some in their description.
fn found<'a>(all: impl Iterator<Item = [&'a str; 3]>, search: &str) -> Vec<usize> {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    let (mut named, mut about) = (vec![], vec![]);
    for (i, [title, name, says]) in all.enumerate() {
        let has = |t: String| words.iter().all(|w| t.contains(w));
        if has(format!("{title} {name}").to_lowercase()) {
            named.push(i);
        } else if has(format!("{title} {name} {says}").to_lowercase()) {
            about.push(i);
        }
    }
    named.append(&mut about);
    named
}

fn found_tmods(t: &Tmods) -> Vec<usize> {
    found(t.all.iter().map(|(m, _)| [m.title.as_str(), &m.name, &m.about]), &t.search)
}

/// The beginning of a description, in one line.
fn beginning(about: &str) -> String {
    let all = about.split_whitespace().collect::<Vec<_>>().join(" ");
    if all.chars().count() <= 150 {
        return all;
    }
    let cut: String = all.chars().take(150).collect();
    // At a word, where the language has spaces.
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |c| c.0);
    format!("{}...", cut.trim_end_matches(['.', ',', ' ']))
}

/// The buttons of a mod in Manage Mods.
fn buttons_of(m: &Seen) -> Vec<&'static str> {
    // A mod whose name cannot be read has no switch, and the settings of one that does not load are not known.
    let switch = m.known.then_some(if m.state == State::Off { "Enable" } else { "Disable" });
    let settings = (m.settings && !matches!(m.state, State::Broken(_))).then_some("Settings");
    switch.into_iter().chain(["Details"]).chain(settings).chain(["Delete"]).collect()
}

fn read_aside(mods: PathBuf, all: bool) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || drop(trs_game::mods::load::kept(&mods, all)))
}

/// What the list of tModLoader's mods says of one that was translated before.
fn translated_before(m: &Tmod, there: &[Translated], newest: u32) -> Option<(String, [u8; 4])> {
    let h = there.iter().find(|h| h.name == m.name)?;
    Some(if h.made < newest {
        line("Already translated, by an older translator. Translate it again to get all of it.", GOLD)
    } else if h.version == m.version {
        line("Already translated", GREEN)
    } else {
        line(format!("Already translated: version {}, this is {}", h.version, m.version), GOLD)
    })
}

/// For one that would be translated better now.
const OLD: &str = "An older translator made this. Translate it again to get all of it; your settings stay.";
const NONE_FOUND: &str = "No mod has this in its name or description. Escape empties the search.";

/// The folder with the host's program.
/// As long as this, in seconds, the list of characters waits for their pictures.
const DRESSING: f32 = 3.0;

fn programs() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

/// The launcher says where the player keeps the game: in an AppImage the programs themselves lie elsewhere.
fn translator() -> Option<PathBuf> {
    trs_tmods::translator(&std::env::var_os("TRS_LAUNCHER").map(PathBuf::from).unwrap_or_else(programs))
}

impl MenuClient {
    /// The caller's: the folder of saves the host was given.
    pub fn set_saves(&mut self, saves: Option<PathBuf>) {
        // A program that is started with the saves of games with mods has no other side.
        self.worlds_folder = saves.as_ref().map(|s| s.join("Worlds"));
        self.mods.saves = saves.filter(|s| manage::mods_of(s).is_none());
    }

    /// The folder of saves of the games the menu shows now.
    pub fn saves_now(&self) -> Option<PathBuf> {
        self.worlds_folder.as_ref()?.parent().map(Path::to_path_buf)
    }

    /// Whether the host behind the menu has to be started anew, since the last question.
    pub fn take_side_changed(&mut self) -> bool {
        std::mem::take(&mut self.mods.changed)
    }

    fn mods_folder(&self) -> Option<PathBuf> {
        self.mods.saves.as_ref().map(|s| s.join("Mods"))
    }

    /// The folder for the settings: a program that was started with the saves of games with mods has it too.
    fn settings_folder(&self) -> Option<PathBuf> {
        self.mods_folder().or_else(|| settings::folder(self.saves_now()?.to_str()?))
    }
    /// The game that runs has mods.
    pub fn plays_with_mods(&self) -> bool {
        self.saves_now().is_some_and(|s| manage::mods_of(&s).is_some())
    }

    /// The other games: their lists, as they were when they were last shown.
    fn side(&mut self, modded: bool) {
        let Some(saves) = self.mods.saves.clone() else { return };
        self.mods.changed = true;
        self.mods.dressing = None;
        self.controls.use_side(modded);
        if self.mods.modded != modded {
            self.mods.modded = modded;
            let o = &mut self.mods.other;
            std::mem::swap(&mut self.lists, &mut o.lists);
            std::mem::swap(&mut self.made, &mut o.made);
            std::mem::swap(&mut self.made_characters, &mut o.made_characters);
            std::mem::swap(&mut self.erased, &mut o.erased);
            self.newly_generated = None;
            self.last_character = None;
            self.host_actions.clear();
        }
        self.worlds_folder = Some(if modded { saves.join(manage::MODDED) } else { saves }.join("Worlds"));
        // A mod may have changed some.
        self.text = MenuText::default();
    }

    /// Mods, Single Player and Multiplayer: first what will not be there.
    pub(super) fn play_with_mods(&mut self, others: bool) {
        self.mods.others = others;
        let Some(mods) = self.mods_folder() else {
            self.note("games with mods need a host with -savedirectory");
            self.state.menu_mode = mode::MODS;
            return;
        };
        if !self.mods_ready(if others { "mods_multiplayer" } else { "mods_play" }) {
            return;
        }
        let all = manage::list(&mods);
        self.mods.on = all.iter().filter(|m| matches!(m.state, State::On(_))).map(|m| format!("{} {}", m.name, m.version)).collect();
        self.mods.on_titles = all.iter().filter(|m| matches!(m.state, State::On(_))).map(|m| format!("{} {}", m.title, m.version)).collect();
        let broken: Vec<_> = all.iter().filter_map(|m| if let State::Broken(why) = &m.state { Some((m, why)) } else { None }).collect();
        if !broken.is_empty() {
            let mut lines = vec![line("These mods cannot be loaded:", WHITE)];
            for (m, why) in broken {
                lines.extend([line(format!("{} {}", m.title, m.version), WHITE), line(why.as_str(), RED)]);
            }
            let page = question("Mods", lines, &["Back", "Play without", "Manage Mods"]);
            self.show(page, Shown::Question(vec![Act::Back, Act::Start, Act::Manage]), From::Menu(mode::MODS));
        } else if self.mods.on.is_empty() {
            let page = question("Mods", vec![line("No mod is enabled.", WHITE), line("The characters and worlds here are those of games with mods. They can be played without one too.", GREY)], &["Back", "Play anyway", "Manage Mods"]);
            self.show(page, Shown::Question(vec![Act::Back, Act::Start, Act::Manage]), From::Menu(mode::MODS));
        } else {
            self.start_with_mods();
        }
    }

    fn start_with_mods(&mut self) {
        if let Some(Err(e)) = self.mods.saves.as_ref().map(|s| manage::prepare(s)) {
            return self.say("The folder for games with mods cannot be made.", &e.to_string());
        }
        // Always anew: what was changed in the folder counts.
        self.side(true);
        self.mods.waiting = Some(self.mods.others);
        self.opening = Some("Loading mods...".into());
        (self.mods.is_read, self.mods.said, self.mods.far) = (false, None, 0.0);
        let lines = self.mods.on_titles.iter().map(|m| line(m.as_str(), WHITE)).chain([line("After a change in the mods it takes longer once: their code is prepared for this computer.", GREY)]).collect();
        let title = format!("{} mod{}", self.mods.on.len(), if self.mods.on.len() == 1 { "" } else { "s" });
        let page = Page { title: "Loading Mods".into(), cards: vec![Card { title, lines, ..Card::default() }], progress: Some(Progress::default()), ..Page::default() };
        self.show(page, Shown::Loading, From::Menu(mode::MODS));
    }

    /// The caller has read the mods of the side the menu turned to; what is left is the start of the game with them.
    pub fn mods_are_read(&mut self) {
        self.mods.is_read = true;
    }

    pub(super) fn loads_mods(&self) -> bool {
        self.mods.page.as_ref().map(|p| &p.1).or(self.mods.want.as_ref().map(|w| &w.1)) == Some(&Shown::Loading)
    }

    /// What stands at the bar while the game with mods starts. What says nothing in between (compiling, the start) comes nearer to its end with time.
    fn loading(&mut self) -> Progress {
        let read = trs_game::mods::load::reading();
        let (step, doing, part, until) = match (self.mods.dressing.is_some(), self.mods.is_read, read) {
            (true, ..) => ("showing the characters".into(), "their clothes, with what the mods add".into(), [0.95, 0.0], [1.0, 1.0]),
            (_, true, _) => ("starting the game with them".into(), "adding their things to the game's own".into(), [0.7, 0.0], [0.95, 1.0]),
            (.., Some(r)) => (format!("reading {}", trs_tmods::short(&r.title, 34)), r.doing, [r.part[0] * 0.7, r.part[1]], [r.until[0] * 0.7, r.until[1]]),
            _ => ("reading the mods".to_string(), String::new(), [0.0; 2], [0.0; 2]),
        };
        let now = std::time::Instant::now();
        let same = format!("{step}|{doing}");
        if self.mods.said.as_ref().is_none_or(|s| s.0 != same) {
            self.mods.said = Some((same, now));
        }
        let seconds = self.mods.said.as_ref().map_or(0.0, |s| now.duration_since(s.1).as_secs_f32());
        let near = 1.0 - (-seconds / 4.0).exp();
        let [whole, one] = [0, 1].map(|i| part[i] + (until[i] - part[i]) * near);
        // It never goes back.
        self.mods.far = self.mods.far.max(whole);
        let doing = if seconds >= 2.0 { format!("{doing}, {seconds:.0} s so far") } else { doing };
        Progress { part: [self.mods.far, one], step, doing }
    }

    /// At each tick, before the pages: whether what Play waits for is there.
    pub(super) fn step_mods(&mut self, lists: bool) {
        // Who opens the Mods menu mostly goes on to one of its pages: the mods are read by then.
        let at_mods = self.state.menu_mode == mode::MODS;
        if let Some(mods) = self.mods_folder().filter(|_| at_mods && !self.mods.at_mods && !cfg!(test)) {
            drop(read_aside(mods, false));
        }
        self.mods.at_mods = at_mods;
        match self.mods.reading.take_if(|r| r.0.is_finished()) {
            Some((_, Then::Screen(name))) => self.want_screen = Some(name),
            Some((_, Then::Settings(name, at))) => {
                self.mods.at = at;
                self.settings_from_manage(&name);
            }
            None => {}
        }
        let before = self.mods.job.as_ref().map(|j| (j.part, j.doing.clone()));
        let made = |s: &Self| s.mods.job.as_ref().map_or(0, |j| j.made.len());
        let made_before = made(self);
        if self.mods.job.as_mut().is_some_and(|j| j.poll()) {
            match self.mods.page.as_ref().map(|p| &p.1) {
                Some(Shown::Job) => self.job_page(),
                // A new one is there: the list stays until it is read.
                Some(Shown::Manage(_)) if made(self) > made_before => {
                    if let Some(mods) = self.mods_folder() {
                        self.mods.reading = Some((read_aside(mods, false), Then::Screen("mods_manage")));
                    }
                }
                _ => {}
            }
        }
        if let (Some(j), Some((s, Shown::Job, _))) = (self.mods.job.as_ref().filter(|j| before.as_ref().is_none_or(|b| (b.0, &b.1) != (j.part, &j.doing))), &mut self.mods.page) {
            s.set_progress(&progress_of(j));
        }
        if matches!(self.mods.page, Some((_, Shown::Loading, _))) {
            let now = self.loading();
            if let Some((s, ..)) = &mut self.mods.page {
                s.set_progress(&now);
            }
        }
        if let (Some(others), true, false) = (self.mods.waiting, lists, self.mods.changed) {
            if self.mods.dressing.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f32() < DRESSING {
                return;
            }
            self.mods.waiting = None;
            self.opened(others);
        }
    }

    /// The list of characters is shown as soon as [`MenuClient::figures_are_there`] is said.
    pub fn waits_for_figures(&self) -> bool {
        self.mods.dressing.is_some()
    }
    pub fn figures_are_there(&mut self) {
        if let Some(others) = self.mods.waiting.take() {
            self.opened(others);
        }
    }
    fn opened(&mut self, others: bool) {
        self.mods.dressing = None;
        self.opening = None;
        self.mods.page.take_if(|p| p.1 == Shown::Loading);
        self.mods.want.take_if(|p| p.1 == Shown::Loading);
        self.state.menu_mode = if others { mode::MULTIPLAYER_HUB } else { mode::CHARACTER_SELECT };
    }

    /// After the pages: the title page is vanilla's.
    pub(super) fn leave_mods_at_title(&mut self, before: i32) {
        if self.mods.modded && matches!(before, mode::MULTIPLAYER_HUB | mode::CONNECTION_LOST) && self.state.menu_mode == mode::MAIN {
            self.state.menu_mode = mode::MODS;
        }
        if self.mods.modded && self.mods.waiting.is_none() && self.opening.is_none() && self.state.menu_mode == mode::MAIN {
            self.side(false);
        }
    }

    /// The page the menu goes back to when a list or a world is left.
    pub(super) fn home(&self) -> i32 {
        if self.mods.modded { mode::MODS } else { mode::MAIN }
    }

    /// The game with mods, or the host behind its lists, is gone or did not start. The menu goes back to vanilla's host, which needs no mod.
    pub fn mods_ended(&mut self, what: &str, why: &str) {
        eprintln!("[client] with mods: {what} {why}");
        self.mods.waiting = None;
        self.opening = None;
        self.outcome = None;
        self.world_select = None;
        self.char_select = None;
        self.side(false);
        self.say(what, why);
    }

    fn say(&mut self, what: &str, why: &str) {
        let mut lines = vec![line(what, WHITE)];
        lines.extend(why.lines().map(|w| line(w, RED)));
        if !self.mods.on.is_empty() {
            lines.push(line(format!("Mods that were enabled: {}", self.mods.on.join(", ")), GREY));
        }
        if self.mods.in_game {
            return self.show(question("Mods", lines, &["Back"]), Shown::Question(vec![Act::Back]), From::World);
        }
        self.show(question("Mods", lines, &["Back", "Manage Mods"]), Shown::Question(vec![Act::Back, Act::Manage]), From::Menu(mode::MODS));
    }

    /// The mods a character or a world was played with are written down.
    pub(super) fn played_with_mods(&self) {
        if !self.mods.modded {
            return;
        }
        let (Some(saves), Some(world)) = (self.saves_now(), &self.world_record.selected_world) else { return };
        let who = self.selected_character();
        let both: Vec<&Path> = who.iter().chain([world]).map(Path::new).collect();
        if let Err(e) = manage::plays(&saves, &both, &self.mods.on) {
            eprintln!("[client] the mods of this game are not written down: {e}");
        }
    }

    /// Before a world is opened: whether it or the character was last played with other mods. Then the player is asked.
    pub(super) fn other_mods(&mut self, play: &WorldItemOut) -> bool {
        let (true, WorldItemOut::Play { id, .. }, Some(saves)) = (self.mods.modded, play, self.saves_now()) else { return false };
        let who = self.selected_character();
        let mut lines = vec![];
        for (what, save) in [("character", who.as_deref()), ("world", Some(id.as_str()))] {
            let then = save.and_then(|s| manage::played_with(&saves, Path::new(s)));
            let differs = then.map(|t| manage::differs(&t, &self.mods.on)).unwrap_or_default();
            // One that is only new takes nothing away.
            if differs.iter().any(|d| !d.ends_with(" is new")) {
                lines.push(line(format!("This {what} was last played with other mods:"), WHITE));
                lines.extend(differs.into_iter().map(|d| line(format!("- {d}"), RED)));
            }
        }
        if lines.is_empty() {
            return false;
        }
        lines.push(line("Things of a mod that is not enabled are kept in the save, but they are not there in the game.", GREY));
        self.show(question("Other mods", lines, &["Back", "Play"]), Shown::Question(vec![Act::Back, Act::PlayWorld(play.clone())]), From::Screen);
        true
    }

    fn show(&mut self, mut page: Page, shown: Shown, from: From) {
        page.in_game = self.mods.in_game;
        if !matches!(from, From::Screen) && !self.mods.in_game {
            self.state.menu_mode = mode::MENU_UI_STATE;
        }
        // Another page: what was waited for does not come over it.
        self.mods.reading = None;
        self.mods.page = None;
        self.mods.want = Some((page, shown, from, 0.0));
    }

    /// Whether a page that shows the mods can be shown now. A big mod takes seconds to read: that is done aside, and the page (`name`, a screen of the
    /// menu) comes by itself when it is done. A page of its own says so meanwhile, which can be left.
    pub(super) fn mods_ready(&mut self, name: &'static str) -> bool {
        self.ready_for(name == "mods_settings", Then::Screen(name), From::Menu(mode::MODS))
    }
    fn ready_for(&mut self, all: bool, then: Then, from: From) -> bool {
        let Some(mods) = self.settings_folder().filter(|_| !self.mods.in_game) else { return true };
        if trs_game::mods::load::is_kept(&mods, all) {
            return true;
        }
        let t = read_aside(mods, all);
        // A small one is there at once: no page that only flashes up.
        let began = std::time::Instant::now();
        while !t.is_finished() && (cfg!(test) || began.elapsed().as_millis() < 40) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        if t.is_finished() {
            return true;
        }
        let lines = vec![line("Reading the mods...", WHITE), line("This is done once, and again after a change in them.", GREY)];
        self.show(question("Mods", lines, &["Back"]), Shown::Question(vec![Act::Back]), from);
        self.mods.reading = Some((t, then));
        false
    }

    pub(super) fn manage_mods(&mut self) {
        let Some(mods) = self.mods_folder() else {
            self.state.menu_mode = mode::MODS;
            return;
        };
        if !self.mods_ready("mods_manage") {
            return;
        }
        self.mods.seen = manage::list(&mods);
        self.manage_page();
    }

    /// The mods as they were read last.
    fn manage_page(&mut self) {
        let Some(mods) = self.mods_folder() else { return };
        if let Some((s, Shown::Manage(_), _)) = &self.mods.page {
            self.mods.at = s.scrolled();
        }
        let at = std::mem::take(&mut self.mods.at);
        let seen = &self.mods.seen;
        let all: Vec<Seen> = found(seen.iter().map(|m| [m.title.as_str(), &m.name, &m.description]), &self.mods.search).into_iter().map(|i| seen[i].clone()).collect();
        let searched = !self.mods.search.trim().is_empty();
        let newest = translator().map_or(0, |t| trs_tmods::newest(&t));
        let old: Vec<PathBuf> = trs_tmods::translated(&mods).into_iter().filter(|t| t.made < newest).map(|t| t.folder).collect();
        let cards = all.iter().map(|m| {
            let (state, note) = match &m.state {
                State::Broken(why) => (enabled(&m.state), Some(line(why.as_str(), RED))),
                s => (enabled(s), None),
            };
            let what = Some(&m.description).filter(|d| !d.is_empty()).map(|d| line(beginning(d), WHITE));
            let old = old.contains(&m.folder).then(|| line(OLD, RED));
            let lacks = trs_tmods::lacks(&m.folder).map(|l| line(l, GOLD));
            let buttons = buttons_of(m).into_iter().map(String::from).collect();
            Card { title: format!("{} {}", m.title, m.version), state, lines: what.into_iter().chain(lacks).chain(old).chain(note).collect(), buttons, ..Card::default() }
        });
        let mut cards: Vec<Card> = cards.collect();
        if cards.is_empty() && !seen.is_empty() {
            cards.push(Card { lines: vec![line(NONE_FOUND, WHITE)], ..Card::default() });
        } else if cards.is_empty() {
            cards.push(Card { lines: vec![line("There are no mods yet.", WHITE), line(format!("Each mod is a folder in {}", mods.display()), GREY)], ..Card::default() });
        }
        let mut buttons = if all.is_empty() { vec!["Back", "Open Folder"] } else { vec!["Back", "Open Folder", if searched { "Enable these" } else { "Enable all" }, if searched { "Disable these" } else { "Disable all" }] };
        buttons.push(match &self.mods.job {
            None => TRANSLATE,
            Some(j) if j.done => "Translated Mods: the result",
            Some(_) => "Translating Mods...",
        });
        let search = (!seen.is_empty()).then(|| self.mods.search.clone());
        let page = Page { title: "Manage Mods".into(), cards, buttons: buttons.into_iter().map(String::from).collect(), search, ..Page::default() };
        self.show(page, Shown::Manage(all), From::Menu(mode::MODS));
        self.mods.want.as_mut().expect("just set").3 = at;
    }

    /// The mods, as they are in the folder now: those a game plays with, or the disabled ones too.
    fn read_mods(&mut self, disabled_too: bool) {
        let Some(mods) = self.settings_folder() else { return };
        trs_game::mods::load::forget();
        self.mods.read = match disabled_too {
            true => trs_game::mods::load::kept(&mods, true),
            false => trs_game::mods::load::of(&mods.with_file_name(manage::MODDED).to_string_lossy()),
        };
        self.mods.titles = manage::list(&mods);
    }

    /// Mod Settings: the mods that have some.
    pub(super) fn mods_settings(&mut self) {
        (self.mods.listening, self.mods.writing, self.mods.managed) = (None, None, None);
        if self.settings_folder().is_none() {
            self.state.menu_mode = mode::MODS;
            return;
        }
        if !self.mods_ready("mods_settings") {
            return;
        }
        self.read_mods(!self.mods.in_game);
        self.with_settings();
    }
    fn with_settings(&mut self) {
        let l = self.mods.read.clone();
        // With the names of its settings, so that one is found by them too.
        let (mut all, mut about) = (vec![], vec![]);
        for Seen { name, title, version, state, .. } in &self.mods.titles {
            let own = |key: &str| key.split(':').next() == Some(name.as_str());
            let (settings, keys) = (l.settings().filter(|s| own(&s.key)).count(), l.keys().filter(|k| own(&k.key)).count());
            if settings + keys > 0 {
                let count = |n: usize, one: &str, more: &str| match n {
                    0 => None,
                    1 => Some(format!("1 {one}")),
                    n => Some(format!("{n} {more}")),
                };
                let what: Vec<String> = count(settings, "setting", "settings").into_iter().chain(count(keys, "key", "keys")).collect();
                let card = Card { title: format!("{title} {version}"), state: enabled(state), lines: vec![line(what.join(", "), GREY)], buttons: vec!["Open".into()], ..Card::default() };
                about.push(l.settings().filter(|s| own(&s.key)).map(|s| s.title.as_str()).chain(l.keys().filter(|k| own(&k.key)).map(|k| k.title.as_str())).collect::<Vec<_>>().join(" "));
                all.push((name.clone(), title, card));
            }
        }
        let here = found(all.iter().zip(&about).map(|((name, title, _), a)| [title.as_str(), name, a]), &self.mods.find_mod);
        let (names, mut cards): (Vec<_>, Vec<_>) = here.into_iter().map(|i| (all[i].0.clone(), all[i].2.clone())).unzip();
        if cards.is_empty() {
            cards.push(Card { lines: vec![line(if all.is_empty() { "No mod has settings." } else { "No mod has this in its name or its settings. Escape empties the search." }, WHITE)], ..Card::default() });
        }
        let search = (!all.is_empty()).then(|| self.mods.find_mod.clone());
        let from = if self.mods.in_game { From::World } else { From::Menu(mode::MODS) };
        self.show(Page { title: "Mod Settings".into(), cards, buttons: vec!["Back".into()], search, ..Page::default() }, Shown::WithSettings(names), from);
    }

    /// The settings of one mod, from its card in Manage Mods; `self.mods.at` is how far down that is.
    fn settings_from_manage(&mut self, name: &str) {
        (self.mods.listening, self.mods.writing) = (None, None);
        if !self.ready_for(true, Then::Settings(name.into(), self.mods.at), From::Manage) {
            return;
        }
        self.read_mods(true);
        if !self.mods.read.mods.iter().any(|m| m.name == name) {
            // It is off, and would not load.
            return self.say("The settings of this mod cannot be read.", "Enable it: Manage Mods then says why it does not load.");
        }
        self.mods.managed = Some(std::mem::take(&mut self.mods.at));
        self.settings_of(name);
    }

    /// The port's own options (`trs_game::quality`), shown as the settings of a mod are.
    pub(super) fn quality_page(&mut self) {
        (self.mods.listening, self.mods.writing, self.mods.managed, self.mods.option) = (None, None, None, None);
        if self.settings_folder().is_none() {
            self.state.menu_mode = mode::SETTINGS;
            return;
        }
        // The keys are counted after those of the mods of this game, and their tiles can be in the list.
        if self.mods.in_game && self.plays_with_mods() {
            self.read_mods(false);
        } else {
            self.mods.read = Default::default();
        }
        self.settings_of(quality::NAME);
    }
    /// The button of the settings window.
    pub fn open_quality(&mut self) {
        self.mods.in_game = true;
        self.quality_page();
    }

    /// The settings of one of the options, on a page of their own.
    fn open_option(&mut self, key: &str) {
        let at = self.mods.page.as_ref().map_or(0.0, |p| p.0.scrolled());
        self.mods.option = Some((key.into(), at, std::mem::take(&mut self.mods.find_setting)));
        (self.mods.page, self.mods.at) = (None, 0.0);
        self.settings_of(quality::NAME);
    }
    /// Whether an option is on, and the one it is a part of, for the parts of the game that the window does itself.
    pub fn quality_on(&self, name: &str) -> bool {
        let Some(saved) = self.settings_folder().map(|m| settings::saved(&m)) else { return false };
        let on = |key: &str| quality::all().0.iter().find(|s| s.key == key).is_some_and(|s| saved.get(key).and_then(|v| s.read(v)).unwrap_or(s.default) != 0.0);
        let key = format!("{}:{name}", quality::NAME);
        on(&key) && quality::part_of(&key).is_none_or(|o| on(&o))
    }

    fn settings_of(&mut self, name: &str) {
        let Some(mods) = self.settings_folder() else { return };
        let at = match &self.mods.page {
            Some((s, Shown::Settings(n, _), _)) if n == name => s.scrolled(),
            _ => std::mem::take(&mut self.mods.at),
        };
        let ours = name == quality::NAME;
        let title = if ours { quality::TITLE } else { self.mods.titles.iter().find(|m| m.name == name).map_or(name, |m| m.title.as_str()) }.to_string();
        let from = match (ours, self.mods.in_game) {
            (true, true) => From::World,
            (true, false) => From::Menu(mode::SETTINGS),
            _ if self.mods.managed.is_some() => From::Manage,
            _ => From::Settings,
        };
        let (l, saved) = (self.mods.read.clone(), settings::saved(&mods));
        // Each with its key, and what the search looks through beside its title.
        let mut all = vec![];
        let option = self.mods.option.as_ref().filter(|_| ours).map(|o| o.0.clone());
        let title = option.as_ref().and_then(|o| l.settings().find(|s| s.key == *o)).map_or(title, |s| s.title.clone());
        let own = |key: &str| key.split(':').next() == Some(name) && quality::part_of(key) == option;
        for s in l.settings().filter(|s| own(&s.key)) {
            let v = saved.get(&s.key).and_then(|v| s.read(v)).unwrap_or(s.default);
            let written = self.mods.writing.as_ref().filter(|w| w.0 == s.key).map(|w| w.1.clone());
            let writes = written.is_some();
            let state = match (&s.kind, written) {
                (_, Some(w)) => (w, GREEN),
                (Kind::Switch, _) if v != 0.0 => ("On".to_string(), GREEN),
                (Kind::Switch, _) => ("Off".to_string(), GREY),
                (Kind::List(what, _), _) => (count(*what, s.names(saved.get(&s.key).map(String::as_str)).len()), WHITE),
                _ => (s.shown(v), WHITE),
            };
            // One that counts only with another.
            let waits = s.key == quality::NEEDS.0 && saved.get(quality::NEEDS.1).is_none_or(|v| v != "true");
            let state = if waits { ("Needs Lasting Potions".to_string(), GREY) } else { state };
            // Its own settings have a page of their own; the search finds it by them too.
            let parts: Vec<&str> = l.settings().map(|p| (&p.key, &p.title)).chain(l.keys().map(|k| (&k.key, &k.title))).filter(|p| quality::part_of(p.0).as_ref() == Some(&s.key)).map(|p| p.1.as_str()).collect();
            let buttons = match &s.kind {
                _ if waits => vec![],
                Kind::Switch if !parts.is_empty() => vec![if v != 0.0 { "Turn off" } else { "Turn on" }, "Settings"],
                Kind::Switch => vec![if v != 0.0 { "Turn off" } else { "Turn on" }],
                Kind::Number { .. } if writes => vec!["Less", "More", "Done"],
                Kind::Number { .. } => vec!["Less", "More", "Type"],
                Kind::Choice(_) => vec!["Previous", "Next"],
                Kind::List(..) => vec!["Edit"],
            };
            let slider = match &s.kind {
                Kind::Number { min, max, .. } => Some(((v - min) / (max - min)) as f32),
                _ => None,
            };
            let mut lines: Vec<_> = Some(&s.tooltip).filter(|t| !t.is_empty()).map(|t| line(t.as_str(), WHITE)).into_iter().collect();
            if let (true, Kind::Number { min, max, .. }) = (writes, &s.kind) {
                lines.push(line(format!("From {min} to {max}. Enter takes it, Escape leaves it as it was."), GREY));
            }
            if s.shared {
                lines.push(line("In a game with others, the server's counts.", GREY));
            }
            all.push((&s.key, s.group.as_str(), format!("{} {}", s.tooltip, parts.join(" ")), Card { title: s.title.clone(), state, lines, buttons: buttons.into_iter().map(String::from).collect(), slider, writes }));
        }
        for k in l.keys().filter(|k| own(&k.key)) {
            let waits = self.mods.listening.as_ref() == Some(&k.key);
            let state = if waits { ("Press a key...".to_string(), GREEN) } else { (settings::key_title(saved.get(&k.key).unwrap_or(&k.default)), WHITE) };
            all.push((&k.key, "", state.0.clone(), Card { title: k.title.clone(), state, lines: vec![line("Key", GREY)], buttons: vec!["Change".into()], ..Card::default() }));
        }
        let here = found(all.iter().map(|(_, group, about, c)| [c.title.as_str(), group, about]), &self.mods.find_setting);
        // The words over a group are a card without a key.
        let (mut keys, mut cards, mut over) = (vec![], vec![], "");
        for (key, group, _, card) in here.into_iter().map(|i| &all[i]) {
            if *group != over && !group.is_empty() {
                keys.push(String::new());
                cards.push(Card { lines: vec![line(*group, GOLD)], ..Card::default() });
            }
            over = *group;
            keys.push(key.to_string());
            cards.push(card.clone());
        }
        let mut buttons = vec!["Back".to_string()];
        if cards.is_empty() {
            cards.push(Card { lines: vec![line("No setting has this in its name or description. Escape empties the search.", WHITE)], ..Card::default() });
        } else {
            buttons.push(if self.mods.find_setting.trim().is_empty() { "Reset all" } else { "Reset these" }.into());
            if self.mods.titles.iter().any(|m| m.name == name && !m.description.is_empty()) {
                buttons.push("About this mod".into());
            }
        }
        let (search, waits) = (Some(self.mods.find_setting.clone()), self.mods.listening.is_some());
        let title = if ours { title } else { format!("{title}: Settings") };
        self.show(Page { title, cards, buttons, search, waits, ..Page::default() }, Shown::Settings(name.into(), keys), from);
        self.mods.want.as_mut().expect("just set").3 = at;
    }

    /// The button of a card on the page of one mod.
    fn set_one(&mut self, mods: &Path, name: &str, key: &str, button: usize) {
        // A number that was being written counts, whatever is pressed next.
        let done = self.mods.writing.as_ref().map(|w| w.0.clone());
        self.take_number(mods);
        let (l, saved) = (self.mods.read.clone(), settings::saved(mods));
        self.mods.listening = None;
        let Some(s) = l.settings().find(|s| s.key == key) else {
            self.mods.listening = Some(key.into());
            return self.settings_of(name);
        };
        if button == 1 && s.kind == Kind::Switch {
            return self.open_option(key);
        }
        let now = saved.get(&s.key).and_then(|v| s.read(v)).unwrap_or(s.default);
        let up = button == 1;
        let v = match &s.kind {
            Kind::Switch => 1.0 - now,
            Kind::Number { .. } if button == 2 => {
                if done.as_ref() != Some(&s.key) {
                    self.mods.writing = Some((s.key.clone(), String::new()));
                }
                return self.settings_of(name);
            }
            // Whole steps from the least, so that nothing is a little beside.
            Kind::Number { min, max, step } => (min + (((now - min) / step).round() + if up { 1.0 } else { -1.0 }) * step).clamp(*min, *max),
            Kind::Choice(c) => (now as usize + if up { 1 } else { c.len() - 1 }).rem_euclid(c.len()) as f64,
            Kind::List(..) => {
                self.mods.at = self.mods.page.as_ref().map_or(0.0, |p| p.0.scrolled());
                self.mods.find.clear();
                return self.list_page(&s.key);
            }
        };
        self.save_setting(mods, name, &[(s.key.clone(), (v != s.default).then(|| s.written(v)))]);
    }
    fn save_setting(&mut self, mods: &Path, name: &str, all: &[(String, Option<String>)]) {
        for (key, v) in all {
            if let Err(e) = settings::save(mods, key, v.clone()) {
                return self.say("The settings of the mods cannot be written.", &e.to_string());
            }
        }
        if all.iter().any(|a| self.mods.read.keys().any(|k| k.key == a.0)) {
            self.mods.keys_set = Some(settings::keys(&self.mods.read, &settings::saved(mods)).into_iter().map(|k| k.1).collect());
        }
        self.settings_of(name);
    }

    /// The bar of a number is moved: the text goes with it, and it is saved when it is let go.
    fn slide(&mut self, mods: &Path, name: &str, key: &str, card: usize, at: f32, done: bool) {
        let l = self.mods.read.clone();
        let Some(s) = l.settings().find(|s| s.key == key) else { return };
        let Kind::Number { min, max, step } = s.kind else { return };
        self.mods.writing = None;
        // The ends are reached too, where the steps do not end there.
        let v = if at >= 1.0 { max } else { (min + ((at as f64 * (max - min)) / step).round() * step).clamp(min, max) };
        // Without the crumbs of adding up parts.
        let v = (v * 1e6).round() / 1e6;
        if done {
            self.save_setting(mods, name, &[(s.key.clone(), (v != s.default).then(|| s.written(v)))]);
        } else if let Some(p) = &mut self.mods.page {
            p.0.say(card, &s.shown(v));
        }
    }

    /// The number that was written; what is none, or nothing, changes nothing. What is too much is the most.
    fn take_number(&mut self, mods: &Path) {
        let Some((key, text)) = self.mods.writing.take() else { return };
        let l = self.mods.read.clone();
        let Some(s) = l.settings().find(|s| s.key == key) else { return };
        if let (Kind::Number { min, max, .. }, Ok(v)) = (&s.kind, text.replace(',', ".").parse::<f64>()) {
            let v = v.clamp(*min, *max);
            self.save_setting(mods, key.split(':').next().unwrap_or_default(), &[(key.clone(), (v != s.default).then(|| s.written(v)))]);
        }
    }
    fn write_number(&mut self, typed: &str, keys: &[u32]) {
        let Some(mods) = self.settings_folder() else { return };
        let Some((key, text)) = &mut self.mods.writing else { return };
        let (name, before) = (key.split(':').next().unwrap_or_default().to_string(), text.clone());
        text.extend(typed.chars().filter(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | ',')));
        keys.iter().filter(|k| **k == 8).for_each(|_| drop(text.pop()));
        text.truncate(12);
        // Enter, and the one of the number pad.
        if keys.iter().any(|k| matches!(*k, 13 | 0x4000_0058)) {
            self.sounds.push(12);
            self.take_number(&mods);
            self.settings_of(&name);
        } else if *text != before {
            self.settings_of(&name);
        }
    }

    // ---- Settings that are lists of things

    /// The setting, what it is of, and what is in it.
    fn list_of(&mut self, key: &str) -> Option<(String, String, Vec<String>)> {
        let saved = settings::saved(&self.settings_folder()?);
        let l = self.mods.read.clone();
        let s = l.settings().find(|s| s.key == key)?;
        let Kind::List(what, _) = &s.kind else { return None };
        if self.mods.things.0 != key {
            self.mods.things = (key.into(), settings::things(&l, *what));
        }
        let names = s.names(saved.get(key).map(String::as_str));
        Some((s.title.clone(), count(*what, names.len()), names))
    }
    /// What the player reads for it; one of a mod that is off has its name only.
    fn thing(&self, name: &str) -> String {
        self.mods.things.1.iter().find(|t| t.0 == name).map_or_else(|| format!("{name} (not there)"), |t| t.1.clone())
    }

    fn list_page(&mut self, key: &str) {
        let Some((title, many, names)) = self.list_of(key) else { return };
        let at = match &self.mods.page {
            Some((s, Shown::List(k, _), _)) if k == key => s.scrolled(),
            _ => 0.0,
        };
        let titles: Vec<String> = names.iter().map(|n| self.thing(n)).collect();
        let here = found(titles.iter().zip(&names).map(|(t, n)| [t.as_str(), n, ""]), &self.mods.find);
        let mut cards: Vec<Card> = here.iter().map(|&i| Card { title: titles[i].clone(), buttons: vec!["Remove".into()], ..Card::default() }).collect();
        if cards.is_empty() {
            cards.push(Card { lines: vec![line(if names.is_empty() { "The list is empty. Add puts something in it." } else { "Nothing in the list has this in its name." }, WHITE)], ..Card::default() });
        }
        let page = Page { title: format!("{title}: {many}"), cards, buttons: ["Back", "Add", if key.starts_with(quality::NAME) { "As it was at first" } else { "As the mod has it" }].map(String::from).to_vec(), search: Some(self.mods.find.clone()), ..Page::default() };
        let name = key.split(':').next().unwrap_or_default().to_string();
        self.show(page, Shown::List(key.into(), here.iter().map(|&i| names[i].clone()).collect()), From::Mod(name));
        self.mods.want.as_mut().expect("just set").3 = at;
    }

    /// The things that are not in the list; only the first, there are thousands.
    fn add_page(&mut self, key: &str) {
        const MOST: usize = 50;
        let Some((title, _, names)) = self.list_of(key) else { return };
        let at = match &self.mods.page {
            Some((s, Shown::Add(k, _), _)) if k == key => s.scrolled(),
            _ => 0.0,
        };
        let there: std::collections::HashSet<&String> = names.iter().collect();
        let all: Vec<&(String, String)> = self.mods.things.1.iter().filter(|t| !there.contains(&t.0)).collect();
        let here = found(all.iter().map(|t| [t.1.as_str(), &t.0, ""]), &self.mods.find);
        let mut cards: Vec<Card> = here.iter().take(MOST).map(|&i| Card { title: all[i].1.clone(), buttons: vec!["Add".into()], ..Card::default() }).collect();
        if here.is_empty() {
            cards.push(Card { lines: vec![line("Nothing has this in its name.", WHITE)], ..Card::default() });
        } else if here.len() > MOST {
            cards.push(Card { lines: vec![line(format!("{} more. Type a part of the name to find them.", here.len() - MOST), GREY)], ..Card::default() });
        }
        let shown = here.iter().take(MOST).map(|&i| all[i].0.clone()).collect();
        let page = Page { title: format!("Add to {title}"), cards, buttons: vec!["Back".into()], search: Some(self.mods.find.clone()), ..Page::default() };
        self.show(page, Shown::Add(key.into(), shown), From::Things(key.into()));
        self.mods.want.as_mut().expect("just set").3 = at;
    }

    /// Puts one in or takes it out; the page is the caller's.
    fn change_list(&mut self, key: &str, thing: &str, there: bool) {
        let Some((_, _, mut names)) = self.list_of(key) else { return };
        names.retain(|n| n != thing);
        if there {
            names.push(thing.into());
        }
        let l = self.mods.read.clone();
        let first = l.settings().find(|s| s.key == key).map(|s| s.names(None));
        self.save_list(key, (first.as_ref() != Some(&names)).then(|| names.join(",")));
    }
    fn save_list(&mut self, key: &str, v: Option<String>) {
        let Some(mods) = self.settings_folder() else { return };
        if let Err(e) = settings::save(&mods, key, v) {
            self.say("The settings of the mods cannot be written.", &e.to_string());
        }
    }

    // ---- Journey worlds: what can be summoned

    /// `name`: what a creature is called, by net id. Those of the bestiary: no pieces of others are among them, and what mods have.
    pub fn open_summon(&mut self, enemies: bool, name: &dyn Fn(i32) -> String) {
        use trs_game::creatures::{self, Sort};
        let said = |sort| match sort {
            Sort::Town => "Town",
            Sort::Boss => "Boss",
            _ => "",
        };
        let mut all: Vec<(i32, String, &'static str)> = creatures::all().filter(|c| c.1.is_friendly() != enemies).map(|(id, sort)| (id, name(id), said(sort))).collect();
        if self.plays_with_mods() {
            self.read_mods(false);
            let of_vanilla = |id: i32| creatures::sort_of(id).is_some_and(Sort::is_friendly);
            all.extend(self.mods.read.npcs().filter(|(_, n)| (n.arrives.is_some() || of_vanilla(n.like)) != enemies).map(|(id, n)| (id, n.title.clone(), if n.boss { "Boss" } else if n.arrives.is_some() { "Town" } else { "" })));
        }
        all.retain(|a| !a.1.is_empty());
        // People first, then by name; those of one name are counted.
        all.sort_by_key(|a| (a.2 != "Town", a.1.to_lowercase(), a.0));
        let mut before = (String::new(), 1);
        for a in &mut all {
            before = if before.0 == a.1 { (before.0, before.1 + 1) } else { (a.1.clone(), 1) };
            if before.1 > 1 {
                a.1 = format!("{} ({})", a.1, before.1);
            }
        }
        (self.mods.in_game, self.mods.creatures) = (true, all);
        self.mods.called.clear();
        self.mods.find.clear();
        self.summon_page(enemies);
    }
    fn summon_page(&mut self, enemies: bool) {
        const MOST: usize = 60;
        let at = match &self.mods.page {
            Some((s, Shown::Summon(..), _)) if self.mods.want.is_none() => s.scrolled(),
            _ => 0.0,
        };
        let all = &self.mods.creatures;
        let here = found(all.iter().map(|c| [c.1.as_str(), c.2, ""]), &self.mods.find);
        let mut cards: Vec<Card> = here.iter().take(MOST).map(|&i| {
            let (id, name, is) = &all[i];
            let state = self.mods.called.get(id).map_or(line(*is, GOLD), |n| line(if *n == 1 { "Summoned".to_string() } else { format!("Summoned: {n}") }, GREEN));
            Card { title: name.clone(), state, buttons: vec!["Summon".into()], ..Card::default() }
        }).collect();
        if here.is_empty() {
            cards.push(Card { lines: vec![line("Nothing has this in its name.", WHITE)], ..Card::default() });
        } else if here.len() > MOST {
            cards.push(Card { lines: vec![line(format!("{} more. Type a part of the name to find them{}.", here.len() - MOST, if enemies { ", or \"boss\"" } else { "" }), GREY)], ..Card::default() });
        }
        let ids = here.iter().take(MOST).map(|&i| all[i].0).collect();
        let page = Page { title: if enemies { "Summon Enemies" } else { "Summon NPCs" }.into(), cards, buttons: vec!["Back".into()], search: Some(self.mods.find.clone()), ..Page::default() };
        self.show(page, Shown::Summon(enemies, ids), From::World);
        self.mods.want.as_mut().expect("just set").3 = at;
    }

    // ---- Over a world, and the keys on the page of vanilla's

    /// The button of the settings window.
    pub fn open_mod_settings(&mut self) {
        self.mods.in_game = true;
        self.mods_settings();
    }
    /// The pages over a world: once a frame.
    /// `screen` is the real one, `mouse` counts in the interface's own units.
    pub fn mods_frame(&mut self, assets: &Assets, screen: [i32; 2], ui_scale: f32, mouse: TailMouse, elapsed_ms: f64) {
        self.last_mouse = mouse;
        self.frame_time = FrameTime { total_ms: self.frame_time.total_ms + elapsed_ms, elapsed_ms };
        self.update_mods_page(mouse);
        self.build_mods_page(assets, screen, ui_scale);
    }
    pub fn draw_mods(&mut self, batch: &mut UiBatch) -> Result<(), UiError> {
        let m = self.last_mouse;
        let at = [m.x as f32, m.y as f32];
        let input = DrawInput { mouse: at, left: m.left, trigger_left: false, ignore_mouse_interface: false, using_gamepad: false, text: TextInput { pulse: 0, mouse: at, glyph_time: 0.0 } };
        self.mods.screen().map_or(Ok(()), |s| s.draw(input, batch))
    }
    /// Escape on one of the pages.
    pub fn mods_escape(&mut self) {
        if !self.no_key() && !self.no_search() {
            self.close_mods_page();
        }
    }
    /// The world is left: nothing of it stays open.
    pub fn leave_mod_settings(&mut self) {
        if std::mem::take(&mut self.mods.in_game) {
            (self.mods.page, self.mods.want, self.mods.listening, self.mods.writing) = (None, None, None, None);
            (self.mods.find, self.mods.find_mod, self.mods.find_setting) = Default::default();
            (self.mods.option, self.mods.creatures) = Default::default();
            self.mods.summoned.clear();
        }
    }

    /// The keys of mods for the Controls page: the name, what is read there, the key, and the mod. Those of an option of ours are there
    /// while it is on, in games without mods too.
    pub fn mod_keys(&mut self, again: bool) -> Vec<[String; 4]> {
        let Some(mods) = self.settings_folder() else { return vec![] };
        if again && (self.mods.controls || self.plays_with_mods()) {
            self.read_mods(false);
        } else if again {
            self.mods.read = Default::default();
        }
        let saved = settings::saved(&mods);
        let off = |key: &str| quality::part_of(key).is_some_and(|o| saved.get(&o).is_none_or(|v| v != "true"));
        let of = |key: &str| {
            let name = key.split(':').next().unwrap_or_default();
            if name == quality::NAME { quality::TITLE } else { self.mods.titles.iter().find(|m| m.name == name).map_or(name, |m| m.title.as_str()) }.to_string()
        };
        let now = settings::keys(&self.mods.read, &saved);
        self.mods.read.keys().zip(now).filter(|(k, _)| !off(&k.key)).map(|(k, (_, set))| [k.key.clone(), k.title.clone(), settings::key_title(&set), of(&k.key)]).collect()
    }

    /// Whether the game is played with the keyboard alone, as it was kept, or as it was just set on the Controls page: then it is kept.
    pub fn keyboard_only(&mut self) -> bool {
        use crate::keyboard_mode::OPTION;
        let ask = !self.mods.keyboard_read;
        if let Some(mods) = self.settings_folder().filter(|_| ask || self.controls.keyboard_only_changed) {
            if std::mem::take(&mut self.controls.keyboard_only_changed) {
                if let Err(e) = settings::save(&mods, OPTION, self.controls.keyboard_only.then(|| "true".to_string())) {
                    eprintln!("[client] the option for the keyboard alone was not saved: {e}");
                }
            } else {
                self.controls.keyboard_only = settings::saved(&mods).get(OPTION).is_some_and(|v| v == "true");
            }
            self.mods.keyboard_read = true;
        }
        self.controls.keyboard_only
    }

    /// A key was pressed while one was waited for, on the page of the mod or on that of vanilla's controls.
    pub fn heard_key(&mut self, pressed: &str) {
        let on_controls = self.controls.mod_listening.take();
        let Some(mods) = self.settings_folder() else { return };
        let Some(key) = on_controls.clone().or_else(|| self.mods.listening.take()) else { return };
        self.sounds.push(12);
        let same = self.mods.read.keys().any(|k| k.key == key && k.default == pressed);
        let v = (!same).then(|| pressed.to_string());
        if on_controls.is_none() {
            let name = key.split(':').next().unwrap_or_default().to_string();
            return self.save_setting(&mods, &name, &[(key, v)]);
        }
        if let Err(e) = settings::save(&mods, &key, v) {
            eprintln!("[client] the settings of the mods cannot be written: {e}");
        }
        self.mods.keys_set = Some(settings::keys(&self.mods.read, &settings::saved(&mods)).into_iter().map(|k| k.1).collect());
        let all = self.mod_keys(false);
        self.controls.set_mod_keys(all);
    }
    /// Escape while a key is waited for: it stays what it was.
    /// Escape empties the search first.
    pub(super) fn no_search(&mut self) -> bool {
        let there = self.mods.searching() && !self.mods.search().is_empty();
        if there {
            self.search_for(String::new());
        }
        there
    }

    fn search_for(&mut self, search: String) {
        if *self.mods.search() == search {
            return;
        }
        *self.mods.search() = search;
        let shown = self.mods.page.as_ref().map(|p| p.1.clone());
        if let Some(Shown::List(key, _)) = shown {
            self.list_page(&key);
        } else if let Some(Shown::Add(key, _)) = shown {
            self.add_page(&key);
        } else if let Some(Shown::Summon(enemies, _)) = shown {
            self.summon_page(enemies);
        } else if let Some(Shown::WithSettings(_)) = shown {
            self.with_settings();
        } else if let Some(Shown::Settings(name, _)) = shown {
            self.settings_of(&name);
        } else if self.mods.tmods.is_some() {
            self.tmods_page();
        } else {
            self.manage_page();
        }
        if let Some(w) = &mut self.mods.want {
            w.3 = 0.0;
        }
    }

    pub fn search_mods(&mut self, typed: &str, keys: &[u32]) {
        if self.mods.writing.is_some() {
            return self.write_number(typed, keys);
        }
        if !self.mods.searching() {
            return;
        }
        let mut s = self.mods.search().clone();
        s.extend(typed.chars().filter(|c| !c.is_control()));
        for _ in keys.iter().filter(|k| **k == 8) {
            s.pop();
        }
        self.search_for(s.chars().take(40).collect());
    }

    pub(super) fn no_key(&mut self) -> bool {
        if let Some((key, _)) = self.mods.writing.take() {
            self.settings_of(key.split(':').next().unwrap_or_default());
            return true;
        }
        let Some(key) = self.mods.listening.take() else { return false };
        self.settings_of(key.split(':').next().unwrap_or_default());
        true
    }

    fn details(&mut self, m: &Seen) {
        let mut lines = vec![];
        if !m.description.is_empty() {
            lines.push(line(m.description.as_str(), WHITE));
        }
        if !m.author.is_empty() {
            lines.push(line(format!("By {}", m.author), GREY));
        }
        match &m.state {
            State::On(what) => lines.push(line(format!("Adds: {what}"), GREEN)),
            State::Off => lines.push(line("It is disabled.", GREY)),
            State::Broken(why) => lines.push(line(format!("Not loaded: {why}"), RED)),
        }
        if let Some(l) = trs_tmods::lacks(&m.folder) {
            lines.push(line(format!("Translated in part: {l} All that is left out: report.md in its folder."), GOLD));
        }
        if !m.needs.is_empty() {
            lines.push(line(format!("Needs: {}", m.needs.join(", ")), GREY));
        }
        lines.extend([line(format!("Name: {}", m.name), GREY), line(format!("Folder: {}", m.folder.display()), GREY)]);
        self.show(question(&format!("{} {}", m.title, m.version), lines, &["Back"]), Shown::Question(vec![Act::Back]), From::Manage);
    }

    /// The button under the lists of characters and worlds of games with mods.
    pub(super) fn copy_page(&mut self, worlds: bool) {
        let o = &self.mods.other.lists;
        let files: Vec<(String, String, String)> = if worlds {
            o.worlds.iter().map(|w| (w.id.clone(), w.name.clone(), w.file_name.clone())).collect()
        } else {
            o.players.iter().map(|p| (p.id.clone(), p.name.clone(), p.file_name.clone())).collect()
        };
        let mut cards: Vec<Card> =
            files.iter().map(|(_, name, file)| Card { title: name.clone(), lines: vec![line(file.as_str(), GREY)], buttons: vec!["Copy".into()], ..Card::default() }).collect();
        let kind = if worlds { "worlds" } else { "characters" };
        if cards.is_empty() {
            cards.push(Card { lines: vec![line(format!("There are no {kind} in the game without mods."), WHITE)], ..Card::default() });
        }
        let page = Page { title: format!("Copy {kind}"), cards, buttons: vec!["Back".into()], ..Page::default() };
        let shown = Shown::Copy { worlds, files: files.into_iter().map(|f| f.0).collect() };
        self.show(page, shown, From::List(if worlds { "world_select" } else { "character_select" }));
    }

    fn copy_one(&mut self, worlds: bool, id: &str) -> Result<(), String> {
        let saves = self.mods.saves.clone().ok_or("no folder of saves")?;
        let to = manage::copy(Path::new(id), &saves).map_err(|e| e.to_string())?;
        let (new, file) = (to.to_string_lossy().into_owned(), to.file_name().unwrap_or_default().to_string_lossy().into_owned());
        // The host reads its list only now and then.
        let o = &self.mods.other.lists;
        if worlds {
            let mut w = o.worlds.iter().find(|w| w.id == id).cloned().ok_or("it is not in the list")?;
            // `file_name` is with or without its ending as the host has it.
            w.file_name = if w.file_name.ends_with(".wld") { file } else { file.trim_end_matches(".wld").into() };
            (w.id, w.played_by_active_player) = (new, false);
            self.lists.worlds.push(w.clone());
            self.made.push(w);
        } else {
            let mut p = o.players.iter().find(|p| p.id == id).cloned().ok_or("it is not in the list")?;
            p.file_name = if p.file_name.ends_with(".plr") { file } else { file.trim_end_matches(".plr").into() };
            p.id = new;
            self.lists.players.push(p.clone());
            self.made_characters.push(p);
        }
        Ok(())
    }

    /// Builds the page that is wanted; it needs the pictures and the fonts.
    pub(super) fn build_mods_page(&mut self, assets: &Assets, screen: [i32; 2], ui_scale: f32) {
        if let Some((page, shown, from, at)) = self.mods.want.take() {
            let mut s = CardsScreen::new([screen[0] as f32, screen[1] as f32], ui_scale, assets, &page, &frame_input(self.last_mouse, self.frame_time));
            s.scroll_to(at);
            self.mods.page = Some((s, shown, from));
        }
    }

    /// Back and Escape.
    pub(super) fn close_mods_page(&mut self) {
        let Some((_, shown, from)) = self.mods.page.take_if(|p| p.1 != Shown::Loading) else { return };
        self.mods.reading = None;
        match shown {
            Shown::Manage(_) => (self.mods.search, self.mods.at) = Default::default(),
            Shown::Tmods => self.mods.tmods = None,
            Shown::List(..) | Shown::Add(..) | Shown::Summon(..) => self.mods.find.clear(),
            Shown::WithSettings(_) => self.mods.find_mod.clear(),
            Shown::Settings(..) => {
                self.mods.listening = None;
                if let Some(mods) = self.settings_folder() {
                    // Its page is shown again by that.
                    self.take_number(&mods);
                }
                if let Some((_, at, find)) = self.mods.option.take() {
                    self.sounds.push(11);
                    (self.mods.at, self.mods.find_setting) = (at, find);
                    return self.settings_of(quality::NAME);
                }
                self.mods.at = self.mods.managed.take().unwrap_or(0.0);
                self.mods.find_setting.clear();
            }
            // The result has been seen.
            Shown::Job => drop(self.mods.job.take_if(|j| j.done)),
            _ => {}
        }
        self.sounds.push(11);
        match from {
            From::Menu(m) => self.state.menu_mode = m,
            From::List(name) => self.want_screen = Some(name),
            From::Screen => {}
            From::Manage => self.manage_mods(),
            From::Settings => self.with_settings(),
            From::Mod(name) => self.settings_of(&name),
            From::Things(key) => self.list_page(&key),
            From::World => self.mods.in_game = false,
            From::Tmods => self.tmods_page(),
        }
    }

    pub(super) fn update_mods_page(&mut self, mouse: TailMouse) {
        // A page of cards takes a good part of its height at a notch; vanilla's lists stay as they are.
        let input = trs_ui::user_interface::FrameInput { scroll: crate::wheel::for_pages(), ..frame_input(mouse, self.frame_time) };
        let Some((s, shown, _)) = &mut self.mods.page else { return };
        let out = s.update(&input);
        self.sounds.append(&mut s.ui.tree.sounds);
        let (Some(out), shown) = (out, shown.clone()) else { return };
        let Some(mods) = self.settings_folder() else { return };
        match (shown, out) {
            (Shown::Question(acts), CardsOut::Button(n)) => {
                let act = acts.get(n).cloned().unwrap_or(Act::Back);
                if act == Act::Back {
                    return self.close_mods_page();
                }
                self.sounds.push(10);
                self.mods.page = None;
                match act {
                    Act::Back => {}
                    Act::Manage => self.manage_mods(),
                    Act::Start => self.start_with_mods(),
                    Act::PlayWorld(p) => self.play_world(p),
                    Act::Translate => self.translate(&mods),
                    Act::Delete(folder) => match manage::remove(&mods, &folder) {
                        Ok(_) => self.manage_mods(),
                        Err(e) => self.say("The mod cannot be deleted.", &e.to_string()),
                    },
                }
            }
            (Shown::WithSettings(names), CardsOut::Card(i, _)) => {
                let Some(name) = names.get(i) else { return };
                self.sounds.push(10);
                self.settings_of(name);
            }
            (Shown::Settings(name, keys), CardsOut::Card(i, b)) => {
                let Some(key) = keys.get(i) else { return };
                self.sounds.push(12);
                self.set_one(&mods, &name, key, b);
            }
            (Shown::Settings(name, keys), CardsOut::Slide(i, at, done)) => {
                let Some(key) = keys.get(i) else { return };
                self.slide(&mods, &name, key, i, at, done);
            }
            (Shown::List(key, names), CardsOut::Card(i, _)) => {
                let Some(n) = names.get(i) else { return };
                self.sounds.push(12);
                self.change_list(&key, n, false);
                self.list_page(&key);
            }
            (Shown::List(key, _), CardsOut::Button(1)) => {
                self.sounds.push(10);
                self.mods.find.clear();
                self.add_page(&key);
            }
            (Shown::List(key, _), CardsOut::Button(2)) => {
                self.sounds.push(12);
                self.save_list(&key, None);
                self.list_page(&key);
            }
            (Shown::Add(key, names), CardsOut::Card(i, _)) => {
                let Some(n) = names.get(i) else { return };
                self.sounds.push(12);
                self.change_list(&key, n, true);
                self.add_page(&key);
            }
            (Shown::Summon(enemies, ids), CardsOut::Card(i, _)) => {
                let Some(&id) = ids.get(i) else { return };
                self.sounds.push(12);
                *self.mods.called.entry(id).or_default() += 1;
                self.mods.summoned.push([id, enemies as i32]);
                self.summon_page(enemies);
            }
            (Shown::Settings(name, _), CardsOut::Button(2)) => {
                self.sounds.push(10);
                (self.mods.listening, self.mods.at) = (None, self.mods.page.as_ref().map_or(0.0, |p| p.0.scrolled()));
                self.take_number(&mods);
                let Some(m) = self.mods.titles.iter().find(|m| m.name == name) else { return };
                let page = question(&m.title, vec![line(m.description.as_str(), WHITE)], &["Back"]);
                self.show(page, Shown::Question(vec![Act::Back]), From::Mod(name));
            }
            (Shown::Settings(name, keys), CardsOut::Button(1)) => {
                self.sounds.push(12);
                (self.mods.listening, self.mods.writing) = (None, None);
                // What belongs to an option goes with it.
                let l = self.mods.read.clone();
                let parts = l.settings().map(|s| &s.key).chain(l.keys().map(|k| &k.key)).filter(|k| quality::part_of(k).is_some_and(|o| keys.contains(&o))).cloned();
                let own: Vec<_> = keys.iter().filter(|k| !k.is_empty()).cloned().chain(parts).map(|k| (k, None)).collect();
                self.save_setting(&mods, &name, &own);
            }
            (Shown::Manage(all), CardsOut::Card(i, b)) => {
                let Some(m) = all.get(i) else { return };
                self.mods.at = self.mods.page.as_ref().map_or(0.0, |p| p.0.scrolled());
                match buttons_of(m).get(b).copied().unwrap_or_default() {
                    "Enable" | "Disable" => {
                        self.sounds.push(12);
                        self.switch_mods(&mods, &[m.name.clone()], m.state == State::Off);
                    }
                    "Details" => {
                        self.sounds.push(10);
                        self.details(m);
                    }
                    "Settings" => {
                        self.sounds.push(10);
                        self.settings_from_manage(&m.name);
                    }
                    _ => {
                        self.sounds.push(10);
                        let lines = vec![
                            line(format!("Delete {} {}?", m.title, m.version), WHITE),
                            line(format!("It is moved to {}, so it can be put back by hand.", mods.join("removed").display()), GREY),
                            line("Characters and worlds keep its things, but they are not there in the game without it.", GREY),
                        ];
                        self.show(question("Delete", lines, &["Back", "Delete"]), Shown::Question(vec![Act::Back, Act::Delete(m.folder.clone())]), From::Manage);
                    }
                }
            }
            (Shown::Manage(all), CardsOut::Button(n)) => match n {
                n if n == if all.is_empty() { 2 } else { 4 } => {
                    self.sounds.push(10);
                    self.tmods_page();
                }
                0 => self.close_mods_page(),
                1 => {
                    self.sounds.push(10);
                    match trs_saveguard::create_dir_all(&mods) {
                        Ok(()) => open_folder(&mods),
                        Err(e) => self.say("The folder of the mods cannot be made.", &e.to_string()),
                    }
                }
                _ => {
                    self.sounds.push(12);
                    let names: Vec<String> = all.into_iter().filter(|m| m.known).map(|m| m.name).collect();
                    self.switch_mods(&mods, &names, n == 2);
                }
            },
            (Shown::Copy { worlds, files }, CardsOut::Card(i, _)) => {
                let Some(id) = files.get(i) else { return };
                self.sounds.push(12);
                match self.copy_one(worlds, id) {
                    // To the list, where it is now.
                    Ok(()) => {
                        self.mods.page = None;
                        self.want_screen = Some(if worlds { "world_select" } else { "character_select" });
                    }
                    Err(e) => {
                        eprintln!("[client] {id} was not copied: {e}");
                        self.show(question("Not copied", vec![line(e, RED)], &["Back"]), Shown::Question(vec![Act::Back]), From::List(if worlds { "world_select" } else { "character_select" }));
                    }
                }
            }
            (Shown::Tmods, CardsOut::Card(i, b)) => {
                let at = self.mods.page.as_ref().map_or(0.0, |p| p.0.scrolled());
                let Some(t) = &mut self.mods.tmods else { return };
                let Some(&i) = found_tmods(t).get(i.wrapping_sub(1)) else { return };
                t.at = at;
                let (m, on) = &mut t.all[i];
                if b == 0 {
                    *on = !*on;
                    self.sounds.push(12);
                    return self.tmods_page();
                }
                self.sounds.push(10);
                let about = if m.about.is_empty() { "It says nothing about itself." } else { &m.about };
                let lines = vec![line(format!("Version {}, {}", m.version, trs_tmods::size(m.bytes)), GREY), line("\n", GREY), line(about, WHITE)];
                let page = question(&trs_tmods::short(&m.title, 30), lines, &["Back"]);
                self.show(page, Shown::Question(vec![Act::Back]), From::Tmods);
            }
            (Shown::Tmods, CardsOut::Button(1)) => {
                self.sounds.push(10);
                self.ask_to_translate(&mods);
            }
            (Shown::Tmods, CardsOut::Button(2)) => {
                self.sounds.push(10);
                self.mods.want_folder = true;
            }
            (Shown::Job, CardsOut::Button(1)) => {
                self.sounds.push(11);
                self.mods.job = None;
                self.mods.tmods = None;
                self.tmods_page();
            }
            (_, CardsOut::Button(_)) => self.close_mods_page(),
            _ => {}
        }
    }

    /// What the folder dialog gave.
    pub fn tmods_from(&mut self, picked: Result<Option<PathBuf>, String>) {
        // The page may be closed meanwhile.
        if !matches!(self.mods.page, Some((_, Shown::Tmods, _))) {
            return;
        }
        let problem = match picked {
            Ok(None) => return,
            Ok(Some(f)) => {
                self.mods.tmods = Some(tmods_in(vec![f]));
                None
            }
            Err(e) => Some(format!("The folder dialog did not open: {e}")),
        };
        if let (Some(t), Some(p)) = (&mut self.mods.tmods, problem) {
            t.problem = Some(p);
        }
        self.tmods_page();
    }

    /// The mods of tModLoader on this computer, or what is being translated.
    fn tmods_page(&mut self) {
        if self.mods.job.is_some() {
            return self.job_page();
        }
        let Some(mods) = self.mods_folder() else { return };
        if translator().is_none() {
            return self.show(question("Translate", vec![line(trs_tmods::NO_TRANSLATOR, WHITE)], &["Back"]), Shown::Question(vec![Act::Back]), From::Manage);
        }
        let t = self.mods.tmods.get_or_insert_with(|| tmods_in(trs_tmods::folders()));
        if let Some((s, Shown::Tmods, _)) = &self.mods.page {
            t.at = s.scrolled();
        }
        let at = std::mem::take(&mut t.at);
        let there = trs_tmods::translated(&mods);
        let newest = translator().map_or(0, |t| trs_tmods::newest(&t));
        let found = found_tmods(t);
        let from = t.folders.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join(", ");
        let mut lines = vec![];
        if !t.all.is_empty() {
            lines.extend([line(if t.search.trim().is_empty() {
                format!("{} mods. Mark the ones you want, then press Translate.", t.all.len())
            } else if found.is_empty() {
                NONE_FOUND.into()
            } else {
                format!("{} of {} mods. The marked ones stay marked when the search hides them.", found.len(), t.all.len())
            }, WHITE), line(from, GREY)]);
        } else if t.folders.is_empty() {
            lines.push(line("No mods of tModLoader were found in Steam. Subscribe to some in its Workshop, or choose a folder with .tmod files.", RED));
        } else {
            lines.extend([line("There are no .tmod files in this folder:", RED), line(from, GREY)]);
        }
        lines.extend(t.problem.take().map(|p| line(p, RED)));
        let cards = found.iter().map(|i| &t.all[*i]).map(|(m, on)| {
            let state = if *on { ("Marked".to_string(), GREEN) } else { (format!("{}, {}", m.version, trs_tmods::size(m.bytes)), GREY) };
            let missing = trs_tmods::missing(m, &t.here);
            let needs = match (m.needs.is_empty(), missing.is_empty()) {
                (true, _) => None,
                (_, true) => Some(line(format!("Needs {}, translated with it", m.needs.join(", ")), GREY)),
                _ => Some(line(format!("Cannot be translated: it needs {}, not on this computer", missing.join(", ")), RED)),
            };
            Card { title: trs_tmods::short(&m.title, 34), state, lines: translated_before(m, &there, newest).into_iter().chain(Some(beginning(&m.about)).filter(|a| !a.is_empty()).map(|a| line(a, WHITE))).chain(needs).collect(), buttons: vec![if *on { "Unmark" } else { "Mark" }.into(), "About".into()], ..Card::default() }
        });
        let cards = std::iter::once(Card { lines, ..Card::default() }).chain(cards).collect();
        let marked = t.all.iter().filter(|m| m.1).count();
        let buttons = vec!["Back".into(), if marked > 0 { format!("Translate {marked}") } else { "Translate".into() }, "Other Folder".into()];
        let search = (!t.all.is_empty()).then(|| t.search.clone());
        self.show(Page { title: "tModLoader Mods".into(), cards, buttons, search, ..Page::default() }, Shown::Tmods, From::Manage);
        self.mods.want.as_mut().expect("just set").3 = at;
    }

    /// Asks first when a marked one was translated before.
    fn ask_to_translate(&mut self, mods: &Path) {
        let there = trs_tmods::translated(mods);
        let Some(t) = &mut self.mods.tmods else { return };
        let again: Vec<_> = t.all.iter().filter(|(m, on)| *on && there.iter().any(|h| h.name == m.name)).map(|(m, _)| line(format!("- {}", m.title), GOLD)).collect();
        if again.is_empty() {
            return self.translate(mods);
        }
        if let Some((s, Shown::Tmods, _)) = &self.mods.page {
            t.at = s.scrolled();
        }
        let mut lines = vec![line(if again.len() == 1 { "This mod is already translated:" } else { "These mods are already translated:" }, WHITE)];
        lines.extend(again);
        lines.push(line("Translate again? The new translation replaces the old one when it is done. Your settings stay.", WHITE));
        self.show(question("Translate Again", lines, &["Back", "Translate again"]), Shown::Question(vec![Act::Back, Act::Translate]), From::Tmods);
    }

    fn translate(&mut self, mods: &Path) {
        let marked: Vec<Tmod> = self.mods.tmods.iter().flat_map(|t| &t.all).filter(|m| m.1).map(|m| m.0.clone()).collect();
        let (false, Some(script)) = (marked.is_empty(), translator()) else { return };
        if let Err(e) = trs_saveguard::create_dir_all(mods) {
            return self.say("The folder of the mods cannot be made.", &e.to_string());
        }
        // The port's own folder holds the saves.
        let data = std::env::var_os("TRS_DATA").map(PathBuf::from).or(self.mods.saves.as_ref().and_then(|s| s.parent()).map(Path::to_path_buf)).unwrap_or_default();
        self.mods.job = Some(Job::start(script, marked, mods.to_path_buf(), &data, &programs()));
        self.mods.tmods = None;
        self.job_page();
    }

    fn job_page(&mut self) {
        let at = match &self.mods.page {
            Some((s, Shown::Job, _)) => s.scrolled(),
            _ => 0.0,
        };
        let Some(j) = &self.mods.job else { return };
        let mut cards = vec![];
        if j.done {
            let well = j.made.iter().filter(|m| m.well).count();
            let says = match (well, j.made.len() - well) {
                (0, _) => "Done. No mod was translated, so there is nothing new in Manage Mods.",
                (_, 0) => "Done. The new mods are enabled: Back shows them.",
                _ => "Done. The translated ones are enabled: Back shows them. The others are not in the game.",
            };
            cards.push(Card { lines: vec![line(says, WHITE)], ..Card::default() });
        } else {
            let lines = vec![line("A small mod takes some seconds, a big one minutes. It goes on when you leave this page, until the game is closed.", GREY)];
            cards.push(Card { title: trs_tmods::short(&j.titles[j.at], 34), state: line(format!("Mod {} of {}", j.at + 1, j.titles.len()), WHITE), lines, ..Card::default() });
        }
        cards.extend(j.made.iter().rev().map(|m| Card {
            title: trs_tmods::short(&m.title, 34),
            state: match (m.well, m.in_part) {
                (true, false) => line("Translated", GREEN),
                (true, true) => line("Translated in part", GOLD),
                _ => line("Not translated", RED),
            },
            lines: vec![line(m.said.as_str(), WHITE)],
            ..Card::default()
        }));
        let buttons = vec!["Back".into(), if j.done { "More Mods" } else { "Stop" }.into()];
        let progress = (!j.done).then(|| progress_of(j));
        self.show(Page { title: "Translate Mods".into(), cards, buttons, progress, ..Page::default() }, Shown::Job, From::Manage);
        self.mods.want.as_mut().expect("just set").3 = at;
    }

    fn switch_mods(&mut self, mods: &Path, names: &[String], on: bool) {
        match manage::switch(mods, names, on) {
            Ok(()) => self.manage_mods(),
            Err(e) => self.say("The list of the disabled mods cannot be written.", &e.to_string()),
        }
    }
}

/// What stands at the bar of the translator.
fn progress_of(j: &trs_tmods::Job) -> Progress {
    Progress { part: j.part, step: trs_tmods::short(&j.step, 52), doing: trs_tmods::short(&j.doing, 66) }
}

/// What the player reads for the state of a mod.
fn enabled(state: &State) -> (String, [u8; 4]) {
    let (text, color) = match state {
        State::On(_) => ("Enabled", GREEN),
        State::Off => ("Disabled", GREY),
        State::Broken(_) => ("Not loaded", RED),
    };
    (text.to_string(), color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_takes_all_words_in_any_case() {
        let all = [["Boss Checklist", "BossChecklist", "Works with Calamity"], ["Calamity Mod", "CalamityMod", "New bosses"], ["Calamity Mod Music", "CalamityModMusic", ""]];
        let find = |s: &str| found(all.into_iter(), s);
        assert_eq!(find(" "), [0, 1, 2]);
        assert_eq!(find("CALA mus"), [2]);
        assert_eq!(find("bosschecklist"), [0]);
        // The names go before the descriptions.
        assert_eq!(find("calamity"), [1, 2, 0]);
        assert!(find("thorium").is_empty());
    }

    #[test]
    fn a_long_description_is_cut_at_a_word() {
        assert_eq!(beginning("Adds\r\n\r\n- bows"), "Adds - bows");
        let b = beginning(&"word ".repeat(60));
        assert!(b.ends_with("word...") && b.len() <= 153, "{b}");
    }
    use trs_ui::character_list_item::PlayerIn;
    use trs_ui::world_list_item::WorldIn;

    fn put(f: PathBuf, text: &str) {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    }
    fn ann(id: String) -> PlayerIn {
        PlayerIn {
            id,
            name: "Ann".into(),
            file_name: "Ann".into(),
            is_favorite: false,
            last_played: 0,
            difficulty: 0,
            play_time_secs: 0,
            life_max: 100,
            mana_max: 20,
            load_status: trs_ui::character_list_item::LoadStatus::Ok,
            body: trs_ui::character_preview::BodyIn { width: 20, height: 42, has_pet: false },
        }
    }
    /// A menu with vanilla's one character and one world, and one mod.
    fn menu(name: &str) -> (MenuClient, PathBuf) {
        let d = std::env::temp_dir().join(format!("trs-mods-menu-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        put(d.join("Mods/m/mod.toml"), "name = \"test\"\nversion = \"1\"");
        put(d.join("Players/Ann.plr"), "ann");
        put(d.join("Worlds/W.wld"), "w");
        let mut c = MenuClient::new(1);
        c.set_saves(Some(d.clone()));
        let id = |f: &str| d.join(f).to_string_lossy().into_owned();
        c.lists.players.push(ann(id("Players/Ann.plr")));
        c.lists.worlds.push(WorldIn { id: id("Worlds/W.wld"), name: "W".into(), file_name: "W".into(), ..Default::default() });
        (c, d)
    }
    fn tick(c: &mut MenuClient, lists: Option<&HostMenuLists>) {
        c.tick(None, &Assets::new(), None, [1280, 720], &MenuFacts::default(), TailMouse::default(), lists);
    }
    fn asked(c: &MenuClient) -> String {
        let (page, _, _, _) = c.mods.want.as_ref().expect("a page");
        page.cards.iter().flat_map(|c| &c.lines).map(|l| l.0.as_str()).collect::<Vec<_>>().join("|")
    }

    #[test]
    fn play_shows_the_other_characters_and_the_title_the_usual_ones() {
        let (mut c, d) = menu("sides");
        let vanilla = c.lists.clone();
        assert!(!c.take_side_changed() && c.saves_now() == Some(d.clone()) && c.home() == mode::MAIN);
        c.play_with_mods(false);
        assert!(c.mods.modded && c.take_side_changed() && c.lists.players.is_empty() && c.home() == mode::MODS);
        assert_eq!((c.saves_now(), &c.mods.on), (Some(d.join("Modded")), &vec!["test 1".to_string()]));
        assert!(d.join("Modded/Players").is_dir() && d.join("Modded/Worlds").is_dir());
        // It waits for the host, then come the characters.
        tick(&mut c, None);
        assert_eq!((c.state.menu_mode, c.opening.as_deref()), (mode::MENU_UI_STATE, Some("Loading mods...")));
        assert!(c.loads_mods() && asked(&c).starts_with("test 1|"));
        c.mods_are_read();
        assert_eq!(c.loading().step, "starting the game with them");
        c.close_mods_page();
        assert!(c.loads_mods(), "it cannot be left");
        tick(&mut c, Some(&HostMenuLists::default()));
        assert!(c.waits_for_figures() && c.opening.is_some(), "nobody is shown without his picture");
        c.figures_are_there();
        tick(&mut c, Some(&HostMenuLists::default()));
        assert!(!c.loads_mods() && !c.waits_for_figures() && c.opening.is_none() && c.want_screen == Some("character_select"));

        // One of vanilla's is copied, never moved.
        let ann = vanilla.players[0].id.clone();
        c.copy_one(false, &ann).unwrap();
        assert_eq!((c.lists.players[0].id.as_str(), c.lists.players[0].name.as_str()), (d.join("Modded/Players/Ann.plr").to_str().unwrap(), "Ann"));
        assert!(d.join("Players/Ann.plr").exists() && c.mods.other.lists == vanilla);

        // Back to the title: vanilla's lists are there at once.
        c.apply_select_out(CharSelectOut::Back);
        assert_eq!(c.state.menu_mode, mode::MODS);
        c.state.menu_mode = mode::MAIN;
        tick(&mut c, None);
        assert!(!c.mods.modded && c.take_side_changed() && c.lists == vanilla && c.saves_now() == Some(d.clone()));
        // And in the other direction what was copied.
        c.play_with_mods(false);
        assert_eq!(c.lists.players.len(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_broken_mod_is_named_before_play_and_a_crash_after() {
        let (mut c, d) = menu("broken");
        put(d.join("Mods/b/mod.toml"), "name = \"bad\"\nwrong = 1");
        c.play_with_mods(false);
        assert!(!c.mods.modded && !c.take_side_changed() && asked(&c).contains("wrong is not known"), "{}", asked(&c));
        c.mods.want = None;
        c.start_with_mods();
        c.take_side_changed();
        c.lists.players.push(ann("other".into()));
        assert!(c.loads_mods());
        c.mods_ended("Ended.", "the reason");
        assert!(!c.loads_mods());
        assert!(!c.mods.modded && c.take_side_changed() && c.opening.is_none() && c.lists.players.len() == 1 && c.lists.players[0].id.ends_with("Ann.plr"));
        assert_eq!(asked(&c), "Ended.|the reason|Mods that were enabled: test 1");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_mod_with_settings_has_them_in_manage_mods() {
        let (mut c, d) = menu("settings");
        put(d.join("Mods/s/mod.toml"), "name = \"tuned\"\nversion = \"1\"");
        put(d.join("Mods/s/settings.toml"), "[[setting]]\nname = \"fast\"\ntitle = \"Fast\"\ntooltip = \"\"\ndefault = false\n");
        let buttons = |c: &MenuClient| c.mods.want.as_ref().unwrap().0.cards.iter().map(|c| c.buttons.join(" ")).collect::<Vec<_>>();
        c.manage_mods();
        assert_eq!(buttons(&c), ["Disable Details Delete", "Disable Details Settings Delete"], "{}", asked(&c));
        // A disabled one has them too.
        c.switch_mods(&d.join("Mods"), &["tuned".into()], false);
        assert_eq!(buttons(&c)[1], "Enable Details Settings Delete");
        // They go back to where they were opened from.
        c.mods.at = 40.0;
        c.settings_from_manage("tuned");
        let (page, shown, from, _) = c.mods.want.as_ref().unwrap();
        assert_eq!((page.title.as_str(), shown, from), ("tuned: Settings", &Shown::Settings("tuned".into(), vec!["tuned:fast".into()]), &From::Manage));
        c.set_one(&d.join("Mods"), "tuned", "tuned:fast", 0);
        assert_eq!((c.mods.want.as_ref().unwrap().2.clone(), c.mods.managed), (From::Manage, Some(40.0)), "also after a change");
        c.mods_settings();
        c.settings_of("tuned");
        assert_eq!(c.mods.want.as_ref().unwrap().2, From::Settings);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn quality_of_life_is_there_without_mods() {
        let (mut c, d) = menu("quality");
        let mods = d.join("Mods");
        let card = |c: &MenuClient, title: &str| c.mods.want.as_ref().unwrap().0.cards.iter().find(|c| c.title == title).unwrap().clone();
        c.quality_page();
        let (page, shown, from, _) = c.mods.want.as_ref().unwrap();
        let Shown::Settings(_, keys) = shown else { panic!() };
        assert_eq!((page.title.as_str(), from, keys.len()), ("Quality of Life", &From::Menu(mode::SETTINGS), 12));
        assert!(page.cards.iter().all(|c| c.state.0 != "On" && c.buttons.len() == [1, 2][["Lasting Potions", "Item Magnet", "Vein Mining", "Journey Worlds"].contains(&c.title.as_str()) as usize]));
        // The one that needs another.
        let bank = "From the Piggy Bank";
        c.set_one(&mods, quality::NAME, "quality_of_life:lasting_potions", 1);
        assert_eq!((c.mods.want.as_ref().unwrap().0.title.as_str(), c.mods.want.as_ref().unwrap().0.cards.len()), ("Lasting Potions", 1));
        assert_eq!((card(&c, bank).buttons.len(), card(&c, bank).state.0.as_str()), (0, "Needs Lasting Potions"));
        c.set_one(&mods, quality::NAME, "quality_of_life:lasting_potions", 0);
        assert_eq!((card(&c, bank).buttons.len(), card(&c, bank).state.0.as_str()), (1, "Off"));
        c.quality_page();
        assert_eq!(card(&c, "Lasting Potions").state.0, "On");
        // The keys are among the controls while the option is on.
        let tile = "Vein Mining: Add or Remove Tile (+ Right Click)";
        assert_eq!(c.mod_keys(true).iter().map(|k| k[1].as_str()).collect::<Vec<_>>(), ["Quick Recall"]);
        c.set_one(&mods, quality::NAME, "quality_of_life:vein", 0);
        assert_eq!(c.mod_keys(true).iter().map(|k| (k[1].as_str(), k[3].as_str())).collect::<Vec<_>>(), [("Vein Mining", "Quality of Life"), (tile, "Quality of Life"), ("Quick Recall", "Quality of Life")]);
        c.set_one(&mods, quality::NAME, "quality_of_life:vein", 1);
        assert_eq!(c.mods.want.as_ref().unwrap().0.cards.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Most Tiles", "Diagonal", "Tiles", "Vein Mining", tile]);
        assert_eq!(settings::saved(&mods)["quality_of_life:lasting_potions"], "true");
        // The Journey options count with the one over them.
        assert!(!c.quality_on("journey_npcs"));
        c.quality_page();
        c.set_one(&mods, quality::NAME, "quality_of_life:journey", 0);
        assert!(c.quality_on("journey_npcs"));
        c.set_one(&mods, quality::NAME, "quality_of_life:journey", 1);
        assert_eq!(c.mods.want.as_ref().unwrap().0.cards.iter().map(|c| (c.title.as_str(), c.state.0.as_str())).collect::<Vec<_>>(), [("All Items", "On"), ("Summon NPCs", "On"), ("Summon Enemies", "On")]);
        // Who can be summoned: people first.
        for (enemies, first, there) in [(false, "Town", 22), (true, "", 4)] {
            c.open_summon(enemies, &|id| format!("name {id}"));
            assert!(c.mods.creatures.len() > 100 && c.mods.creatures.iter().any(|a| a.0 == there));
            assert_eq!(c.mods.want.as_ref().unwrap().0.cards[0].state.0, first);
        }
        c.mods.in_game = false;
        c.quality_page();
        // The list of tiles.
        c.list_page("quality_of_life:vein_list");
        assert_eq!(c.mods.want.as_ref().unwrap().0.title, "Tiles: 30 blocks");
        c.change_list("quality_of_life:vein_list", "Dirt", true);
        assert!(settings::saved(&mods)["quality_of_life:vein_list"].ends_with(",DesertFossil,Dirt"));
        c.open_quality();
        assert_eq!(c.mods.want.as_ref().unwrap().2, From::World);
        // Its keys are on the page of vanilla's controls, and are set there.
        let keys = |c: &mut MenuClient| c.mod_keys(true).into_iter().map(|k| [k[0].clone(), k[2].clone(), k[3].clone()]).collect::<Vec<_>>();
        let row = |key: &str, set: &str| [key, set, "Quality of Life"].map(String::from);
        assert_eq!(keys(&mut c), [row("quality_of_life:vein_mine", "~"), row("quality_of_life:vein_tile", "~"), row("quality_of_life:quick_recall", "V")]);
        // The mode for the keyboard alone: off at first, kept as soon as it is set.
        assert!(!c.keyboard_only());
        (c.controls.keyboard_only, c.controls.keyboard_only_changed) = (true, true);
        assert!(c.keyboard_only());
        assert_eq!(settings::saved(&mods)[crate::keyboard_mode::OPTION], "true");
        (c.controls.keyboard_only, c.mods.keyboard_read) = (false, false);
        assert!(c.keyboard_only(), "read again");
        c.controls.mod_listening = Some("quality_of_life:vein_tile".into());
        c.heard_key("K");
        assert_eq!(settings::saved(&mods)["quality_of_life:vein_tile"], "K");
        assert_eq!(c.mods.keys_set, Some(["OemTilde", "K", "V"].map(String::from).to_vec()));
        assert_eq!(keys(&mut c)[1], row("quality_of_life:vein_tile", "K"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_mod_translated_in_part_says_what_it_lacks() {
        let (mut c, d) = menu("part");
        put(d.join("Mods/s/mod.toml"), "# Translated from tModLoader's Shop by the mod translator, 2\nname = \"shop\"\nversion = \"1\"\n");
        c.manage_mods();
        assert!(!asked(&c).contains("Left out"), "{}", asked(&c));
        put(d.join("Mods/s/report.md"), "- **the settings**: 3 belong to what is not taken over\n");
        c.manage_mods();
        let cards = &c.mods.want.as_ref().unwrap().0.cards;
        let with = cards.iter().filter(|c| c.lines.iter().any(|l| l.0 == "Left out, as nothing here would use them: 3 settings." && l.1 == GOLD)).count();
        assert_eq!(with, 1);
        let seen = c.mods.seen.iter().find(|m| m.name == "shop").unwrap().clone();
        c.details(&seen);
        assert!(asked(&c).contains("Translated in part: Left out, as nothing here would use them: 3 settings."), "{}", asked(&c));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_translated_mod_says_so_and_asks_before_it_is_done_again() {
        let (mut c, d) = menu("again");
        let mods = d.join("Mods");
        put(mods.join("Aa/mod.toml"), "# Translated from tModLoader's Aa by the mod translator, 2\nname = \"aa\"\nversion = \"1\"\n");
        let tmod = |name: &str, version: &str| Tmod { file: d.join(name), name: name.into(), title: format!("Mod {name}"), version: version.into(), about: String::new(), bytes: 1, needs: vec![] };
        let there = trs_tmods::translated(&mods);
        let says = |m: Tmod, newest| translated_before(&m, &there, newest).map(|l| l.0);
        assert_eq!(says(tmod("Bb", "1"), 2), None);
        assert_eq!(says(tmod("Aa", "1"), 2).unwrap(), "Already translated");
        assert_eq!(says(tmod("Aa", "1.5"), 2).unwrap(), "Already translated: version 1, this is 1.5");
        assert!(says(tmod("Aa", "1"), 3).unwrap().contains("older translator"));
        let all = vec![(tmod("Aa", "1"), true), (tmod("Bb", "1"), true)];
        c.mods.tmods = Some(Tmods { folders: vec![], here: vec![], all, search: String::new(), at: 0.0, problem: None });
        c.ask_to_translate(&mods);
        assert!(c.mods.job.is_none() && asked(&c).starts_with("This mod is already translated:|- Mod Aa|Translate again?"), "{}", asked(&c));
        assert_eq!(c.mods.want.as_ref().unwrap().1, Shown::Question(vec![Act::Back, Act::Translate]));
        assert!(c.mods.tmods.as_ref().unwrap().all.iter().all(|m| m.1), "Back finds them marked");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_world_that_misses_a_mod_asks_first() {
        let (mut c, d) = menu("missing");
        let world = c.lists.worlds[0].id.clone();
        c.play_with_mods(false);
        c.copy_one(true, &world).unwrap();
        c.copy_one(false, &c.mods.other.lists.players[0].id.clone()).unwrap();
        let id = c.lists.worlds[0].id.clone();
        let play = WorldItemOut::Play { id: id.clone(), menu_mode: 10, play_world: true };
        // The first time nothing is asked; then it is written down.
        c.opening = None;
        c.apply_world_item(play.clone());
        assert_eq!(c.wait_for_world(), Some(id));
        c.world_opened(true);
        let now = std::fs::read_to_string(d.join("Modded/played-with.txt")).unwrap();
        assert_eq!(now, "Players/Ann.plr\ttest 1\nWorlds/W.wld\ttest 1\n");
        // One more mod is no question; one less is.
        c.outcome = None;
        c.mods.on.push("more 1".into());
        assert!(!c.other_mods(&play));
        c.mods.on.clear();
        c.apply_world_item(play);
        assert!(c.outcome.is_none() && asked(&c).contains("- test 1 is not enabled now"), "{}", asked(&c));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_program_started_with_the_saves_with_mods_has_no_mods_menu() {
        let mut c = MenuClient::new(1);
        c.set_saves(Some("/s/Modded".into()));
        c.play_with_mods(false);
        assert!(c.state.menu_mode == mode::MODS && !c.take_side_changed() && c.saves_now() == Some("/s/Modded".into()));
    }
}
