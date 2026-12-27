//! Plan 82, 14e-1: the Mods menu. Games with mods have their own characters and worlds (`trs_game::mods::manage`), and are reached from here only: Play
//! starts the host behind the menu again with the folder of those saves, and the title page goes back to vanilla's.

use super::*;
use std::path::{Path, PathBuf};
use trs_game::mods::manage::{self, Seen, State};
use trs_ui::cards::{Card, CardsOut, CardsScreen, Page, GREEN, GREY, RED, WHITE};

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
    /// The files of vanilla that can be copied.
    Copy { worlds: bool, files: Vec<String>, done: Vec<bool> },
    Question(Vec<Act>),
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
}

/// The characters and worlds of the side that is not shown.
#[derive(Default)]
struct Lists {
    lists: HostMenuLists,
    made: Vec<trs_ui::world_list_item::WorldIn>,
    made_characters: Vec<trs_ui::character_list_item::PlayerIn>,
    erased: Vec<String>,
}

#[derive(Default)]
pub struct ModsMenu {
    /// Vanilla's folder of saves; the mods and the saves with mods lie in it.
    pub saves: Option<PathBuf>,
    /// The characters and worlds are those of games with mods.
    pub modded: bool,
    /// Another host is wanted behind the menu.
    changed: bool,
    /// Play waits for it.
    waiting: bool,
    other: Lists,
    want: Option<(Page, Shown, From, f32)>,
    page: Option<(CardsScreen, Shown, From)>,
    /// `NAME VERSION` of what the host was started with.
    on: Vec<String>,
}

impl ModsMenu {
    pub fn is_open(&self) -> bool {
        self.page.is_some() || self.want.is_some()
    }
    pub fn screen(&mut self) -> Option<&mut CardsScreen> {
        self.page.as_mut().map(|p| &mut p.0)
    }
}

fn line(s: impl Into<String>, c: [u8; 4]) -> (String, [u8; 4]) {
    (s.into(), c)
}

fn question(title: &str, lines: Vec<(String, [u8; 4])>, buttons: &[&str]) -> Page {
    Page { title: title.into(), cards: vec![Card { lines, ..Card::default() }], buttons: buttons.iter().map(|b| b.to_string()).collect() }
}

fn open_folder(folder: &Path) {
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    // The AppImage's own libraries are not for other programs.
    match std::process::Command::new(program).arg(folder).env_remove("LD_LIBRARY_PATH").spawn() {
        Ok(mut c) => drop(std::thread::spawn(move || c.wait())),
        Err(e) => eprintln!("[client] {program}: {e}"),
    }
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

    /// Mods, Play: first what will not be there.
    pub(super) fn play_with_mods(&mut self) {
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
        self.mods.waiting = true;
        self.opening = Some("Loading mods...".into());
    }

    /// At each tick, before the pages: whether what Play waits for is there.
    pub(super) fn step_mods(&mut self, lists: bool) {
        if self.mods.waiting && lists && !self.mods.changed {
            self.mods.waiting = false;
            self.opening = None;
            self.state.menu_mode = mode::CHARACTER_SELECT;
        }
    }

    /// After the pages: the title page is vanilla's.
    pub(super) fn leave_mods_at_title(&mut self) {
        if self.mods.modded && !self.mods.waiting && self.opening.is_none() && self.state.menu_mode == mode::MAIN {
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
        self.mods.waiting = false;
        self.opening = None;
        self.outcome = None;
        self.world_select = None;
        self.char_select = None;
        self.side(false);
        self.say(what, why);
    }

    fn say(&mut self, what: &str, why: &str) {
        let mut lines = vec![line(what, WHITE), line(why, RED)];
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
        let at = match &self.mods.page {
            Some((s, Shown::Manage(_), _)) => s.scrolled(),
            _ => 0.0,
        };
        let all = manage::list(&mods);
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
        if cards.is_empty() {
            cards.push(Card { lines: vec![line("There are no mods yet.", WHITE), line(format!("Each mod is a folder in {}", mods.display()), GREY)], ..Card::default() });
        }
        let buttons = if all.is_empty() { vec!["Back", "Open Folder"] } else { vec!["Back", "Open Folder", "Turn all on", "Turn all off"] };
        let page = Page { title: "Manage Mods".into(), cards, buttons: buttons.into_iter().map(String::from).collect() };
        self.show(page, Shown::Manage(all), From::Menu(mode::MODS));
        self.mods.want.as_mut().expect("just set").3 = at;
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
        let done = vec![false; files.len()];
        self.show_copies(worlds, files, done, 0.0);
    }

    fn show_copies(&mut self, worlds: bool, files: Vec<(String, String, String)>, done: Vec<bool>, at: f32) {
        let mut cards: Vec<Card> = files
            .iter()
            .zip(&done)
            .map(|((_, name, file), done)| Card {
                title: name.clone(),
                state: if *done { line("Copied", GREEN) } else { Default::default() },
                lines: vec![line(file.as_str(), GREY)],
                buttons: vec![if *done { "Copy again" } else { "Copy" }.into()],
            })
            .collect();
        let kind = if worlds { "worlds" } else { "characters" };
        if cards.is_empty() {
            cards.push(Card { lines: vec![line(format!("There are no {kind} in the game without mods."), WHITE)], ..Card::default() });
        }
        let page = Page { title: format!("Copy {kind}"), cards, buttons: vec!["Back".into()] };
        let shown = Shown::Copy { worlds, files: files.into_iter().map(|f| f.0).collect(), done };
        self.show(page, shown, From::List(if worlds { "world_select" } else { "character_select" }));
        self.mods.want.as_mut().expect("just set").3 = at;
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
        let Some((_, _, from)) = self.mods.page.take() else { return };
        self.sounds.push(11);
        match from {
            From::Menu(m) => self.state.menu_mode = m,
            From::List(name) => self.want_screen = Some(name),
            From::Screen => {}
            From::Manage => self.manage_mods(),
        }
    }

    pub(super) fn update_mods_page(&mut self, mouse: TailMouse) {
        let input = frame_input(mouse, self.frame_time);
        let Some((s, shown, _)) = &mut self.mods.page else { return };
        let out = s.update(&input);
        self.sounds.append(&mut s.ui.tree.sounds);
        let at = s.scrolled();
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
            (Shown::Manage(all), CardsOut::Card(i, b)) => {
                let Some(m) = all.get(i) else { return };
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
            (Shown::Copy { worlds, files, mut done }, CardsOut::Card(i, _)) => {
                let Some(id) = files.get(i) else { return };
                self.sounds.push(12);
                match self.copy_one(worlds, id) {
                    Ok(()) => {
                        done[i] = true;
                        let o = &self.mods.other.lists;
                        let row = |id: &String| {
                            if worlds {
                                o.worlds.iter().find(|w| w.id == *id).map(|w| (w.id.clone(), w.name.clone(), w.file_name.clone()))
                            } else {
                                o.players.iter().find(|p| p.id == *id).map(|p| (p.id.clone(), p.name.clone(), p.file_name.clone()))
                            }
                        };
                        let rows = files.iter().filter_map(row).collect();
                        self.show_copies(worlds, rows, done, at);
                    }
                    Err(e) => {
                        eprintln!("[client] {id} was not copied: {e}");
                        self.show(question("Not copied", vec![line(e, RED)], &["Back"]), Shown::Question(vec![Act::Back]), From::List(if worlds { "world_select" } else { "character_select" }));
                    }
                }
            }
            (_, CardsOut::Button(_)) => self.close_mods_page(),
            _ => {}
        }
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
        c.play_with_mods();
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
        c.play_with_mods();
        assert_eq!(c.lists.players.len(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_broken_mod_is_named_before_play_and_a_crash_after() {
        let (mut c, d) = menu("broken");
        put(d.join("Mods/b/mod.toml"), "name = \"bad\"\nwrong = 1");
        c.play_with_mods();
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
        c.play_with_mods();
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
        c.play_with_mods();
        assert!(c.state.menu_mode == mode::MODS && !c.take_side_changed() && c.saves_now() == Some("/s/Modded".into()));
    }
}
