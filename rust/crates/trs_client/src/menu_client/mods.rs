//! Plan 82, 14e-1: the Mods menu. Games with mods have their own characters and worlds (`trs_game::mods::manage`), and are reached from here only: Play
//! starts the host behind the menu again with the folder of those saves, and the title page goes back to vanilla's.

use super::*;
use std::path::{Path, PathBuf};
use trs_tmods::{Job, Tmod};
use trs_game::mods::manage::{self, Seen, State};
use trs_game::mods::settings::{self, Kind};
use trs_ui::cards::{Card, CardsOut, CardsScreen, Page, GREEN, GREY, RED, WHITE};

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
}

#[derive(Clone, Debug, PartialEq)]
enum Shown {
    Manage(Vec<Seen>),
    /// The mods that have settings, by name.
    WithSettings(Vec<String>),
    /// The settings and then the keys of one.
    Settings(String),
    /// The files of vanilla that can be copied.
    Copy { worlds: bool, files: Vec<String> },
    Question(Vec<Act>),
    /// The mods of tModLoader; the first card is a text.
    Tmods,
    /// Those that are being translated, and what became of them.
    Job,
}

/// What a page goes back to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum From {
    Menu(i32),
    /// The list of characters or worlds it was opened from, made anew.
    List(&'static str),
    /// The screen under it.
    Screen,
    Manage,
    Settings,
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
    /// Which of the two is asked for.
    others: bool,
    /// The key of a mod that is being set.
    listening: Option<String>,
    other: Lists,
    want: Option<(Page, Shown, From, f32)>,
    page: Option<(CardsScreen, Shown, From)>,
    tmods: Option<Tmods>,
    /// The mods in the folder as Manage Mods read them, its search, and how far down its list is while another page is over it.
    seen: Vec<Seen>,
    search: String,
    at: f32,
    /// It goes on whatever the menu shows, also in a world.
    job: Option<Job>,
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
            _ => false,
        }
    }
    fn search(&mut self) -> &mut String {
        match &mut self.tmods {
            Some(t) => &mut t.search,
            None => &mut self.search,
        }
    }
    pub fn screen(&mut self) -> Option<&mut CardsScreen> {
        self.page.as_mut().map(|p| &mut p.0)
    }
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
    Tmods { all: trs_tmods::find(&folders).into_iter().map(|m| (m, false)).collect(), folders, search: String::new(), at: 0.0, problem: None }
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

const NONE_FOUND: &str = "No mod has this in its name or description. Escape empties the search.";

/// The folder with the host's program.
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

    /// The other games: their lists, as they were when they were last shown.
    fn side(&mut self, modded: bool) {
        let Some(saves) = self.mods.saves.clone() else { return };
        self.mods.changed = true;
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
        let all = manage::list(&mods);
        self.mods.on = all.iter().filter(|m| matches!(m.state, State::On(_))).map(|m| format!("{} {}", m.name, m.version)).collect();
        let broken: Vec<_> = all.iter().filter_map(|m| if let State::Broken(why) = &m.state { Some((m, why)) } else { None }).collect();
        if !broken.is_empty() {
            let mut lines = vec![line("These mods cannot be loaded:", WHITE)];
            for (m, why) in broken {
                lines.extend([line(format!("{} {}", m.title, m.version), WHITE), line(why.as_str(), RED)]);
            }
            let page = question("Mods", lines, &["Back", "Play without", "Manage Mods"]);
            self.show(page, Shown::Question(vec![Act::Back, Act::Start, Act::Manage]), From::Menu(mode::MODS));
        } else if self.mods.on.is_empty() {
            let page = question("Mods", vec![line("No mod is on.", WHITE), line("The characters and worlds here are those of games with mods. They can be played without one too.", GREY)], &["Back", "Play anyway", "Manage Mods"]);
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
    }

    /// At each tick, before the pages: whether what Play waits for is there.
    pub(super) fn step_mods(&mut self, lists: bool) {
        if self.mods.job.as_mut().is_some_and(|j| j.poll()) {
            match self.mods.page.as_ref().map(|p| &p.1) {
                Some(Shown::Job) => self.job_page(),
                // A new one may be there.
                Some(Shown::Manage(_)) => self.manage_mods(),
                _ => {}
            }
        }
        if let (Some(others), true, false) = (self.mods.waiting, lists, self.mods.changed) {
            self.mods.waiting = None;
            self.opening = None;
            self.state.menu_mode = if others { mode::MULTIPLAYER_HUB } else { mode::CHARACTER_SELECT };
        }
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
            lines.push(line(format!("Mods that were on: {}", self.mods.on.join(", ")), GREY));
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
        lines.push(line("Things of a mod that is not on are kept in the save, but they are not there in the game.", GREY));
        self.show(question("Other mods", lines, &["Back", "Play"]), Shown::Question(vec![Act::Back, Act::PlayWorld(play.clone())]), From::Screen);
        true
    }

    fn show(&mut self, page: Page, shown: Shown, from: From) {
        if !matches!(from, From::Screen) {
            self.state.menu_mode = mode::MENU_UI_STATE;
        }
        self.mods.page = None;
        self.mods.want = Some((page, shown, from, 0.0));
    }

    pub(super) fn manage_mods(&mut self) {
        let Some(mods) = self.mods_folder() else {
            self.state.menu_mode = mode::MODS;
            return;
        };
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
        let cards = all.iter().map(|m| {
            let (state, note) = match &m.state {
                State::On(_) => (("On".to_string(), GREEN), None),
                State::Off => (("Off".to_string(), GREY), None),
                State::Broken(why) => (("Not loaded".to_string(), RED), Some(line(why.as_str(), RED))),
            };
            let what = Some(&m.description).filter(|d| !d.is_empty()).map(|d| line(d.as_str(), WHITE));
            let mut buttons = vec!["Details".to_string(), "Delete".to_string()];
            if m.known {
                buttons.insert(0, if m.state == State::Off { "Turn on" } else { "Turn off" }.into());
            }
            Card { title: format!("{} {}", m.title, m.version), state, lines: what.into_iter().chain(note).collect(), buttons }
        });
        let mut cards: Vec<Card> = cards.collect();
        if cards.is_empty() && !seen.is_empty() {
            cards.push(Card { lines: vec![line(NONE_FOUND, WHITE)], ..Card::default() });
        } else if cards.is_empty() {
            cards.push(Card { lines: vec![line("There are no mods yet.", WHITE), line(format!("Each mod is a folder in {}", mods.display()), GREY)], ..Card::default() });
        }
        let mut buttons = if all.is_empty() { vec!["Back", "Open Folder"] } else { vec!["Back", "Open Folder", if searched { "Turn these on" } else { "Turn all on" }, if searched { "Turn these off" } else { "Turn all off" }] };
        buttons.push(match &self.mods.job {
            None => TRANSLATE,
            Some(j) if j.done => "Translated Mods: the result",
            Some(_) => "Translating Mods...",
        });
        let search = (!seen.is_empty()).then(|| self.mods.search.clone());
        let page = Page { title: "Manage Mods".into(), cards, buttons: buttons.into_iter().map(String::from).collect(), search };
        self.show(page, Shown::Manage(all), From::Menu(mode::MODS));
        self.mods.want.as_mut().expect("just set").3 = at;
    }

    /// The mods that are on, as they are in the folder now.
    fn loaded(&self) -> std::sync::Arc<trs_game::mods::load::Loaded> {
        trs_game::mods::load::forget();
        self.mods.saves.as_ref().map(|s| trs_game::mods::load::of(&s.join(manage::MODDED).to_string_lossy())).unwrap_or_default()
    }

    /// Mod Settings: the mods that have some.
    pub(super) fn mods_settings(&mut self) {
        self.mods.listening = None;
        let Some(mods) = self.mods_folder() else {
            self.state.menu_mode = mode::MODS;
            return;
        };
        let l = self.loaded();
        let (mut names, mut cards) = (vec![], vec![]);
        for m in manage::list(&mods).into_iter().filter(|m| matches!(m.state, State::On(_))) {
            let own = |key: &str| key.split(':').next() == Some(m.name.as_str());
            let (settings, keys) = (l.settings().filter(|s| own(&s.key)).count(), l.keys().filter(|k| own(&k.key)).count());
            if settings + keys > 0 {
                let count = |n: usize, one: &str, more: &str| match n {
                    0 => None,
                    1 => Some(format!("1 {one}")),
                    n => Some(format!("{n} {more}")),
                };
                let what: Vec<String> = count(settings, "setting", "settings").into_iter().chain(count(keys, "key", "keys")).collect();
                cards.push(Card { title: format!("{} {}", m.title, m.version), lines: vec![line(what.join(", "), GREY)], buttons: vec!["Open".into()], ..Card::default() });
                names.push(m.name);
            }
        }
        if cards.is_empty() {
            cards.push(Card { lines: vec![line("No mod that is on has settings.", WHITE)], ..Card::default() });
        }
        self.show(Page { title: "Mod Settings".into(), cards, buttons: vec!["Back".into()], ..Page::default() }, Shown::WithSettings(names), From::Menu(mode::MODS));
    }

    fn settings_of(&mut self, name: &str) {
        let Some(mods) = self.mods_folder() else { return };
        let at = match &self.mods.page {
            Some((s, Shown::Settings(n), _)) if n == name => s.scrolled(),
            _ => 0.0,
        };
        let title = manage::list(&mods).into_iter().find(|m| m.name == name).map_or(name.to_string(), |m| m.title);
        let (l, saved) = (self.loaded(), settings::saved(&mods));
        let mut cards = vec![];
        let own = |key: &str| key.split(':').next() == Some(name);
        for s in l.settings().filter(|s| own(&s.key)) {
            let v = saved.get(&s.key).and_then(|v| s.read(v)).unwrap_or(s.default);
            let state = match &s.kind {
                Kind::Switch if v != 0.0 => ("On".to_string(), GREEN),
                Kind::Switch => ("Off".to_string(), GREY),
                _ => (s.written(v), WHITE),
            };
            let buttons = match &s.kind {
                Kind::Switch => vec![if v != 0.0 { "Turn off" } else { "Turn on" }],
                Kind::Number { .. } => vec!["Less", "More"],
                Kind::Choice(_) => vec!["Previous", "Next"],
            };
            let mut lines: Vec<_> = Some(&s.tooltip).filter(|t| !t.is_empty()).map(|t| line(t.as_str(), WHITE)).into_iter().collect();
            if s.shared {
                lines.push(line("In a game with others, the server's counts.", GREY));
            }
            cards.push(Card { title: s.title.clone(), state, lines, buttons: buttons.into_iter().map(String::from).collect() });
        }
        for k in l.keys().filter(|k| own(&k.key)) {
            let waits = self.mods.listening.as_ref() == Some(&k.key);
            let state = if waits { ("Press a key...".to_string(), GREEN) } else { (saved.get(&k.key).unwrap_or(&k.default).clone(), WHITE) };
            cards.push(Card { title: k.title.clone(), state, lines: vec![line("Key", GREY)], buttons: vec!["Change".into()] });
        }
        self.show(Page { title: format!("{title}: Settings"), cards, buttons: vec!["Back".into(), "Reset all".into()], ..Page::default() }, Shown::Settings(name.into()), From::Settings);
        self.mods.want.as_mut().expect("just set").3 = at;
    }

    /// The button of a card on the page of one mod.
    fn set_one(&mut self, mods: &Path, name: &str, card: usize, up: bool) {
        let (l, saved) = (self.loaded(), settings::saved(mods));
        let own = |key: &str| key.split(':').next() == Some(name);
        let all: Vec<_> = l.settings().filter(|s| own(&s.key)).collect();
        self.mods.listening = None;
        let Some(s) = all.get(card) else {
            self.mods.listening = l.keys().filter(|k| own(&k.key)).nth(card - all.len()).map(|k| k.key.clone());
            return self.settings_of(name);
        };
        let now = saved.get(&s.key).and_then(|v| s.read(v)).unwrap_or(s.default);
        let v = match &s.kind {
            Kind::Switch => 1.0 - now,
            // Whole steps from the least, so that nothing is a little beside.
            Kind::Number { min, max, step } => (min + (((now - min) / step).round() + if up { 1.0 } else { -1.0 }) * step).clamp(*min, *max),
            Kind::Choice(c) => (now as usize + if up { 1 } else { c.len() - 1 }).rem_euclid(c.len()) as f64,
        };
        self.save_setting(mods, name, &[(s.key.clone(), (v != s.default).then(|| s.written(v)))]);
    }
    fn save_setting(&mut self, mods: &Path, name: &str, all: &[(String, Option<String>)]) {
        for (key, v) in all {
            if let Err(e) = settings::save(mods, key, v.clone()) {
                return self.say("The settings of the mods cannot be written.", &e.to_string());
            }
        }
        self.settings_of(name);
    }
    /// A key was pressed while one was waited for.
    pub fn heard_key(&mut self, pressed: &str) {
        let (Some(key), Some(mods)) = (self.mods.listening.take(), self.mods_folder()) else { return };
        self.sounds.push(12);
        let name = key.split(':').next().unwrap_or_default().to_string();
        let same = self.loaded().keys().any(|k| k.key == key && k.default == pressed);
        self.save_setting(&mods, &name, &[(key, (!same).then(|| pressed.to_string()))]);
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
        if self.mods.tmods.is_some() {
            self.tmods_page();
        } else {
            self.manage_page();
        }
        if let Some(w) = &mut self.mods.want {
            w.3 = 0.0;
        }
    }

    pub(super) fn search_mods(&mut self, typed: &str, keys: &[u32]) {
        let mut s = self.mods.search().clone();
        s.extend(typed.chars().filter(|c| !c.is_control()));
        for _ in keys.iter().filter(|k| **k == 8) {
            s.pop();
        }
        self.search_for(s.chars().take(40).collect());
    }

    pub(super) fn no_key(&mut self) -> bool {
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
            State::Off => lines.push(line("It is off.", GREY)),
            State::Broken(why) => lines.push(line(format!("Not loaded: {why}"), RED)),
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
    pub(super) fn build_mods_page(&mut self, assets: &Assets, screen: [i32; 2]) {
        if let Some((page, shown, from, at)) = self.mods.want.take() {
            let mut s = CardsScreen::new([screen[0] as f32, screen[1] as f32], assets, &page, &frame_input(self.last_mouse, self.frame_time));
            s.scroll_to(at);
            self.mods.page = Some((s, shown, from));
        }
    }

    /// Back and Escape.
    pub(super) fn close_mods_page(&mut self) {
        let Some((_, shown, from)) = self.mods.page.take() else { return };
        match shown {
            Shown::Manage(_) => (self.mods.search, self.mods.at) = Default::default(),
            Shown::Tmods => self.mods.tmods = None,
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
            From::Settings => self.mods_settings(),
            From::Tmods => self.tmods_page(),
        }
    }

    pub(super) fn update_mods_page(&mut self, mouse: TailMouse) {
        // A page of cards takes a good part of its height at a notch; vanilla's lists stay as they are.
        let input = trs_ui::user_interface::FrameInput { scroll: (crate::wheel::fine() * 2.5).round() as i32, ..frame_input(mouse, self.frame_time) };
        let Some((s, shown, _)) = &mut self.mods.page else { return };
        let out = s.update(&input);
        self.sounds.append(&mut s.ui.tree.sounds);
        let (Some(out), shown) = (out, shown.clone()) else { return };
        let Some(mods) = self.mods_folder() else { return };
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
            (Shown::Settings(name), CardsOut::Card(i, b)) => {
                self.sounds.push(12);
                self.set_one(&mods, &name, i, b == 1);
            }
            (Shown::Settings(name), CardsOut::Button(1)) => {
                self.sounds.push(12);
                self.mods.listening = None;
                let l = self.loaded();
                let own: Vec<_> = l.settings().map(|s| &s.key).chain(l.keys().map(|k| &k.key)).filter(|k| k.split(':').next() == Some(name.as_str())).map(|k| (k.clone(), None)).collect();
                self.save_setting(&mods, &name, &own);
            }
            (Shown::Manage(all), CardsOut::Card(i, b)) => {
                let Some(m) = all.get(i) else { return };
                self.mods.at = self.mods.page.as_ref().map_or(0.0, |p| p.0.scrolled());
                // A mod whose name cannot be read has no switch.
                match b + usize::from(!m.known) {
                    0 => {
                        self.sounds.push(12);
                        self.switch_mods(&mods, &[m.name.clone()], m.state == State::Off);
                    }
                    1 => {
                        self.sounds.push(10);
                        self.details(m);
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
                self.translate(&mods);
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
            let old = match there.iter().find(|h| h.0 == m.name) {
                None => "",
                Some(h) if h.1 == m.version => ", translated",
                Some(_) => ", older one translated",
            };
            let state = if *on { ("Marked".to_string(), GREEN) } else { (format!("{}, {}{old}", m.version, trs_tmods::size(m.bytes)), GREY) };
            Card { title: trs_tmods::short(&m.title, 34), state, lines: Some(beginning(&m.about)).filter(|a| !a.is_empty()).map(|a| line(a, WHITE)).into_iter().collect(), buttons: vec![if *on { "Unmark" } else { "Mark" }.into(), "About".into()] }
        });
        let cards = std::iter::once(Card { lines, ..Card::default() }).chain(cards).collect();
        let marked = t.all.iter().filter(|m| m.1).count();
        let buttons = vec!["Back".into(), if marked > 0 { format!("Translate {marked}") } else { "Translate".into() }, "Other Folder".into()];
        let search = (!t.all.is_empty()).then(|| t.search.clone());
        self.show(Page { title: "tModLoader Mods".into(), cards, buttons, search }, Shown::Tmods, From::Manage);
        self.mods.want.as_mut().expect("just set").3 = at;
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
                (_, 0) => "Done. The new mods are on: Back shows them.",
                _ => "Done. The translated ones are on: Back shows them. The others are not in the game.",
            };
            cards.push(Card { lines: vec![line(says, WHITE)], ..Card::default() });
        } else {
            let lines = vec![line(format!("{}...", j.step), WHITE), line("A small mod takes some seconds, a big one minutes. It goes on when you leave this page, until the game is closed.", GREY)];
            cards.push(Card { title: trs_tmods::short(&j.titles[j.at], 34), state: line(format!("Mod {} of {}", j.at + 1, j.titles.len()), WHITE), lines, buttons: vec![] });
        }
        cards.extend(j.made.iter().rev().map(|m| Card {
            title: trs_tmods::short(&m.title, 34),
            state: if m.well { line("Translated", GREEN) } else { line("Not translated", RED) },
            lines: vec![line(m.said.as_str(), WHITE)],
            buttons: vec![],
        }));
        let buttons = vec!["Back".into(), if j.done { "More Mods" } else { "Stop" }.into()];
        self.show(Page { title: "Translate Mods".into(), cards, buttons, ..Page::default() }, Shown::Job, From::Manage);
        self.mods.want.as_mut().expect("just set").3 = at;
    }

    fn switch_mods(&mut self, mods: &Path, names: &[String], on: bool) {
        match manage::switch(mods, names, on) {
            Ok(()) => self.manage_mods(),
            Err(e) => self.say("The list of the mods that are off cannot be written.", &e.to_string()),
        }
    }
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
        assert_eq!((c.state.menu_mode, c.opening.as_deref()), (mode::CONNECT, Some("Loading mods...")));
        tick(&mut c, Some(&HostMenuLists::default()));
        assert!(c.opening.is_none() && c.want_screen == Some("character_select"));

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
        c.mods_ended("Ended.", "the reason");
        assert!(!c.mods.modded && c.take_side_changed() && c.opening.is_none() && c.lists.players.len() == 1 && c.lists.players[0].id.ends_with("Ann.plr"));
        assert_eq!(asked(&c), "Ended.|the reason|Mods that were on: test 1");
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
        assert!(c.outcome.is_none() && asked(&c).contains("- test 1 is not on now"), "{}", asked(&c));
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
