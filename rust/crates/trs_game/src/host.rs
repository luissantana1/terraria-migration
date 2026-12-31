//! The game behind the client: vanilla's single player without a window. The client is another program (trs_client); it draws, plays the sounds and reads
//! the keyboard, and the two talk over link.rs. One tick: what the client sent goes in, `HostWrite.Tick` runs vanilla's update, and the frames of
//! the tick go out (state/host_write.rs packs most of them). There is no clock here: the client's input starts each tick.

use crate::state::*;
use crate::net::{client::Joined, slot_of};
use crate::{achievements, chat, commands, effects, files, game::Game, given, input, link, scene, tell};
use std::any::Any;
use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};
use trs_net::hello::{Me, Refusal};
use trs_net::tcp::Joining;
use trs_worldgen::rt::{Arr, Exception, List, NotPorted, Ref, Str};
use trs_worldgen::vals::{Color, Rectangle, Vector2};

/// The buttons by the bit of the input word (`terraria_rs::player::IN_*`).
const BUTTONS: [(u32, &str); 23] = [
    (0, "Up"), (1, "Down"), (2, "Left"), (3, "Right"), (4, "Jump"), (5, "MouseLeft"), (6, "MouseRight"), (7, "Throw"), (8, "Grapple"), (9, "SmartSelect"),
    (10, "SmartCursor"), (11, "QuickMount"), (12, "QuickHeal"), (13, "QuickMana"), (14, "Dash"), (15, "ArmorSetAbility"), (16, "Inventory"),
    (17, "ToggleCreativeMenu"), (18, "MapZoomIn"), (19, "MapZoomOut"), (20, "MapAlphaUp"), (21, "MapAlphaDown"), (22, "MapFull"),
];
const MAP_STYLE: (u32, &str) = (23, "MapStyle");
/// The keys that ask for one thing, in the second word.
const ASKS: [(u32, &str); 6] = [(0, "QuickBuff"), (1, "Loadout1"), (2, "Loadout2"), (3, "Loadout3"), (4, "NextLoadout"), (5, "PreviousLoadout")];
/// `PlayerSpawnContext.SpawningIntoWorld`.
const INTO_WORLD: i32 = 1;

pub fn why(e: Box<dyn Any + Send>) -> String {
    let e = match e.downcast::<NotPorted>() {
        Ok(n) => return format!("not translated: {}", n.0),
        Err(e) => e,
    };
    let e = match e.downcast::<Exception>() {
        Ok(x) => return x.0.clone(),
        Err(e) => e,
    };
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "a panic".into())
}

/// How long the parts of the ticks took, in ms.
#[derive(Default)]
struct Times {
    tick: Vec<f64>,
    pack: Vec<f64>,
    /// The parts of the packing, only without a client.
    parts: std::cell::RefCell<Parts>,
}
#[derive(Default)]
struct Parts {
    on: bool,
    last: Option<Instant>,
    all: Vec<(&'static str, Vec<f64>)>,
}
impl Times {
    /// What ran since the last call was this; an empty name: only the clock is set.
    fn lap(&self, what: &'static str) {
        let mut p = self.parts.borrow_mut();
        if !p.on {
            return;
        }
        let now = Instant::now();
        let ms = p.last.replace(now).map_or(0.0, |l| (now - l).as_secs_f64() * 1e3);
        match p.all.iter_mut().find(|a| a.0 == what) {
            _ if what.is_empty() => {}
            Some(a) => a.1.push(ms),
            None => p.all.push((what, vec![ms])),
        }
    }

    fn line(&self) -> String {
        format!("[HOST] {} ticks; tick ms {}; packing ms {}", self.tick.len(), of(&self.tick), of(&self.pack))
    }
}

fn of(v: &[f64]) -> String {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let at = |p: f64| s.get(((s.len() as f64 * p) as usize).min(s.len().saturating_sub(1))).copied().unwrap_or(0.0);
    format!("mean {:.2} p99 {:.2} max {:.2}", s.iter().sum::<f64>() / s.len().max(1) as f64, at(0.99), at(1.0))
}

pub struct Host {
    pub g: Game,
    chat: chat::Monitor,
    ticks: i64,
    /// The client has the options or another page open (`Main.CanPauseGame`).
    paused: bool,
    /// What came so far of a text in parts.
    writing: Vec<u8>,
    /// The player is a character of a file (not the stand-in of a client that has not chosen one).
    adopted: bool,
    /// Houses given by a click, for the client's cursor.
    accepted: i32,
    /// `Main.PlayerList` and `WorldList`; none: to be read again.
    lists: Option<(Vec<Ref<file_data::Object>>, Vec<Ref<file_data::Object>>)>,
    list_frame: Vec<u8>,
    nearby: Vec<u8>,
    bestiary: Vec<u8>,
    research: Vec<u8>,
    /// What the research was packed from: how many of which item were given.
    researched: Vec<(i32, i32)>,
    /// It went out as if all were given (`quality::all_items`).
    all_items: bool,
    /// What the window knows of the kinds of damage of mods (`mods::gear::bonuses`).
    more: Vec<(f32, i32)>,
    sent_first: bool,
    /// The head, body and legs the armour set texts were sent for.
    worn_sets: [i32; 3],
    station: crate::station::Followed,
    /// How many bytes the last tick's frames had.
    sent: usize,
    complained: HashSet<String>,
    scene: scene::Scene,
    /// A button was held at the last input.
    pressed: bool,
    /// The keyboard finds the tile itself, and the smart cursor waits (`own_tile`).
    own_tile: bool,
    times: Times,
    /// The connection to a server; none: the player is alone.
    joined: Option<Joined>,
    /// Why it ended.
    lost: Option<String>,
}

fn path(s: &Str) -> &str {
    s.0.as_deref().unwrap_or("")
}

impl Host {
    /// Loads the world and puts a stand-in into it.
    pub fn start(world: &str, saves: &str) -> Result<Host, String> {
        let t = Instant::now();
        let mut h = Host::begin(saves)?;
        let g = &mut h.g;
        let ready = t.elapsed();
        g.main.active_world_file_data.set(world_file::get_all_metadata(g, Str::new(world), false));
        files::load_world_or_backup(g).map_err(|e| format!("the world {world} does not load: {e}"))?;
        world_file::set_ongoing_to_temps(g);
        host_write::world_loaded(g);
        // `Main.ResetGameCounter`.
        g.main.game_update_count.set(65536);
        let p = player::new(g);
        p.name.set(Str::new("PortDiag"));
        g.main.player.get().at(0).set(p.clone());
        for (i, kind) in [3507, 3509, 3506].into_iter().enumerate() {
            let item = p.inventory.get().at(i).get();
            given::item_set_defaults(g, &item, kind, Default::default());
            given::item_prefix_i32(g, &item, -1);
        }
        p.stat_life_max.set(100);
        p.stat_life.set(100);
        stand(g, &p);
        h.scene = scene::Scene::start(g, &p);
        g.main.game_menu.set(false);
        g.effects.take();
        g.sync.take();
        println!("[HOST] {} loaded: {} x {} tiles, start {} ms, world {} ms", world, g.grid.width(), g.grid.height(), ready.as_millis(), (t.elapsed() - ready).as_millis());
        for (name, why) in g.unstarted.borrow().iter() {
            println!("[HOST] without a start value: {name}: {why}");
        }
        Ok(h)
    }

    /// The game without a world.
    fn begin(saves: &str) -> Result<Host, String> {
        let mut g = Game::start(saves);
        g.mods.loaded.tell(saves);
        let mut texts = trs_lang::data::load_english(&trs_lang::data::english_folder())?;
        g.mods.loaded.name(&mut texts);
        *g.language.borrow_mut() = Some(texts);
        g.initialize(given::clock_random());
        g.main.my_player.set(0);
        g.main.net_mode.set(0);
        g.main.ded_serv.set(false);
        g.main.screen_width.set(1920);
        g.main.screen_height.set(1080);
        input::initialize(&g);
        achievements::load(&g);
        achievements::load_file(&g);
        g.tell.on.set(true);
        Ok(Host { g, chat: Default::default(), ticks: 0, paused: false, writing: vec![], adopted: false, accepted: 0, lists: None, list_frame: vec![], nearby: vec![], bestiary: vec![], research: vec![], researched: vec![], all_items: false, more: vec![], sent_first: false, worn_sets: [-1; 3], station: Default::default(), sent: 0, complained: Default::default(), scene: Default::default(), pressed: false, own_tile: false, times: Default::default(), joined: None, lost: None })
    }

    /// The character joins the server at `address`; the client hears how it goes until the world is there. Err: the client has been told why, or is gone.
    pub fn join(address: &str, character: &str, password: &str, saves: &str, link: &mut link::Link) -> Result<Host, link::End> {
        let refused = |link: &mut link::Link, stage: u8, why: &str| match link.status(stage, why) {
            Ok(()) => link::End(0, format!("not joined: {why}")),
            Err(e) => e,
        };
        let begun = catch_unwind(AssertUnwindSafe(|| {
            let h = Host::begin(saves)?;
            let d = files::load_player(&h.g, &Str::new(character));
            if d.player_file_data_player.get().load_status.get() != h.g.status_id.ok.get() {
                return Err(format!("{character} does not load"));
            }
            h.g.main.active_player_file_data.set(d);
            Ok(h)
        }));
        let mut h = begun.unwrap_or_else(|e| Err(why(e))).map_err(|e| refused(link, link::ENDED, &e))?;
        let words = |g: &Game, table: &str, n: i32| path(&given::lang(g, table, n)).to_string();
        let mine = crate::mods::wire::version(&h.g.mods.loaded);
        // Until it answers, as in vanilla (a server of this computer may only be starting); the client gives up by going.
        let knock = || Joining::start(address, Me { version: mine.clone(), password: password.into(), abilities: Default::default() }, slot_of);
        let (mut door, mut again) = (Some(knock()), Instant::now());
        let wire = loop {
            match door.as_ref().and_then(|d| d.poll()) {
                Some(Ok((wire, can))) => {
                    can.get("mods' settings").into_iter().for_each(|b| crate::mods::settings::take_shared(&h.g, b));
                    break wire;
                }
                Some(Err(Refusal::Unreachable(e))) => {
                    println!("[HOST] {address}: {e}");
                    (door, again) = (None, Instant::now() + Duration::from_millis(500));
                }
                Some(Err(Refusal::PasswordNeeded)) => return Err(refused(link, link::PASSWORD, "")),
                Some(Err(Refusal::WrongPassword)) => return Err(refused(link, link::ENDED, &words(&h.g, "mp", 1))),
                Some(Err(Refusal::Version(theirs))) if crate::mods::wire::why_not(&mine, &theirs).is_some() => {
                    let why = crate::mods::wire::why_not(&mine, &theirs).unwrap_or_default();
                    return Err(refused(link, link::ENDED, &why));
                }
                Some(Err(Refusal::Version(_))) => return Err(refused(link, link::ENDED, &words(&h.g, "mp", 4))),
                Some(Err(e)) => return Err(refused(link, link::ENDED, &e.to_string())),
                None => {}
            }
            if door.is_none() && Instant::now() >= again {
                door = Some(knock());
            }
            // An empty text changes nothing; it notices a client that is gone.
            link.status(link::JOINING, "")?;
            std::thread::sleep(Duration::from_millis(50));
        };
        let mut j = Joined::start(&h.g, Box::new(wire), None);
        loop {
            if j.before(&mut h.g) {
                break;
            }
            let text = j.status(&h.g);
            link.status(link::JOINING, &text)?;
            let goes_on = j.after(&h.g);
            j.log.drain(..).for_each(|l| println!("[HOST] {l}"));
            if !goes_on {
                let why = h.g.net.status.borrow().clone().unwrap_or_default();
                return Err(refused(link, link::ENDED, &why));
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        h.joined = Some(j);
        h.adopted = true;
        files::update_play_timer(&h.g, true);
        h.scene = scene::Scene::start(&h.g, &h.me());
        println!("[HOST] joined {address} as player {}: {} x {} tiles", h.g.main.my_player.get(), h.g.grid.width(), h.g.grid.height());
        // The world's number, unique id, generator and name: what the window names its map file by, and its list of servers.
        let w = h.g.main.active_world_file_data.get();
        let id: String = w.world_file_data_unique_id.get().bytes().iter().map(|b| format!("{b:02x}")).collect();
        let name = h.g.main.world_name.get();
        link.status(link::JOINED, &format!("{} {id} {} {}", w.world_file_data_world_id.get(), w.world_file_data_world_generator_version.get(), name.0.as_deref().unwrap_or("")))?;
        Ok(h)
    }

    fn me(&self) -> Ref<player::Object> {
        self.g.main.player.get().at(self.g.main.my_player.get() as usize).get()
    }

    /// Runs until the client goes.
    pub fn run(&mut self, link: &mut link::Link) -> link::End {
        let mut log = std::env::var("TRS_HOST_TICKLOG").ok().and_then(|p| std::fs::File::create(p).ok());
        if let Some(f) = &mut log {
            let _ = std::io::Write::write_all(f, b"tick,sim_ms,build_ms\n");
        }
        loop {
            let t = Instant::now();
            self.tick();
            if let Some(why) = self.lost.take() {
                // `InnerClientLoop`'s end: the character is saved, the menu says why.
                self.save_character().unwrap_or_else(|e| println!("[PROFILE] {e}"));
                return link.status(link::ENDED, &why).err().unwrap_or(link::End(0, format!("the game with others ended: {why}")));
            }
            let ticked = t.elapsed().as_secs_f64() * 1e3;
            let bytes = self.frames();
            let packed = t.elapsed().as_secs_f64() * 1e3 - ticked;
            self.times.tick.push(ticked);
            self.times.pack.push(packed);
            if let Some(f) = &mut log {
                let _ = std::io::Write::write_all(f, format!("{},{ticked:.3},{packed:.3}\n", self.ticks).as_bytes());
            }
            link.ticks += 1;
            let up = link.send(&bytes).and_then(|_| link.receive(&self.g));
            match up {
                Err(end) => {
                    if let Some(j) = &mut self.joined {
                        j.leave(&self.g);
                        // What was sent and the farewell go out.
                        std::thread::sleep(Duration::from_millis(300));
                    }
                    println!("{}", self.times.line());
                    return end;
                }
                Ok(up) => self.guarded("the client's input", |h| h.input(&up, link.aim.as_ref())),
            }
        }
    }

    /// An exception ends what was being done, not the game: vanilla's `Main.Update` is caught by nobody, but its phases are.
    fn guarded(&mut self, what: &str, f: impl FnOnce(&mut Host)) {
        if let Err(e) = catch_unwind(AssertUnwindSafe(|| f(self))) {
            let line = format!("{what}: {}", why(e));
            if self.complained.insert(line.clone()) {
                eprintln!("[HOST] EXCEPTION in {line} (tick {}; the same one is not shown again)", self.ticks);
            }
        }
    }

    // ---- what comes in

    /// While the client's keys found the tile themselves (bit 19) the smart cursor is off, so that it does not take another; then it is as the client has it (bit 7). Its own key
    /// is the client's meanwhile, and where it switches until it is let go: else one press would count twice. What is left of the keys.
    fn own_tile(&mut self, buttons: u32, asks: u32) -> u32 {
        const SMART: u32 = 1 << 10;
        let m = &self.g.main;
        if asks >> 19 & 1 != 0 {
            self.own_tile = true;
            m.smart_cursor_wanted_mouse.set(false);
            return buttons & !SMART;
        }
        if !self.own_tile {
            return buttons;
        }
        m.smart_cursor_wanted_mouse.set(asks >> 7 & 1 != 0);
        self.own_tile = m.c_smart_cursor_mode_is_toggle_and_not_hold.get() && buttons & SMART != 0;
        if self.own_tile { buttons & !SMART } else { buttons }
    }

    fn input(&mut self, up: &link::Up, aim: Option<&link::Aim>) {
        host_write::forget_pointer(&self.g, self.me());
        for a in &up.actions {
            let done = match a[0] {
                0x92 => self.profile(a),
                _ => self.action(a),
            };
            if let Err(e) = done {
                println!("[PROFILE] action {} refused: {e}", a[1]);
            }
        }
        let b = &up.input;
        let (buttons, asks, lights) = (link::i32_at(b, 4) as u32, link::i32_at(b, 8) as u32, b[12]);
        let buttons = self.own_tile(buttons, asks);
        let (g, p) = (&self.g, self.me());
        self.pressed = buttons != 0;
        let held: Vec<&str> = BUTTONS.iter().chain([&MAP_STYLE]).filter(|(i, _)| buttons >> i & 1 != 0).map(|b| b.1).collect();
        let held: Vec<&str> = held.into_iter().chain(ASKS.iter().filter(|(i, _)| asks >> i & 1 != 0).map(|b| b.1)).collect();
        input::press(g, &p, &held);
        if let Some(a) = aim {
            g.main.mouse_x.set(a.mouse.0);
            g.main.mouse_y.set(a.mouse.1);
            g.main.screen_position.set(Vector2 { x: a.world.0 - a.mouse.0 as f32, y: a.world.1 - a.mouse.1 as f32 });
        }
        g.shift_key.set(asks >> 15 & 1 != 0);
        g.control_key.set(asks >> 16 & 1 != 0);
        p.mouse_interface.set(asks >> 17 & 1 != 0);
        g.main.block_mouse.set(asks >> 18 & 1 != 0);
        g.wires_ui_settings.tool_mode.set((asks >> 8 & 63) as i32);
        g.player_smart_cursor_settings.smart_axe_after_pickaxe.set(lights & 32 != 0);
        g.player_smart_cursor_settings.smart_blocks_enabled.set(lights & 128 != 0);
        self.readings(buttons, lights);
        for k in 0..b[13] as usize {
            let at = 16 + 16 * k;
            let kind = u16::from_le_bytes([b[at], b[at + 1]]) as i32;
            let numbers = [4, 8, 12].map(|o| link::i32_at(b, at + o));
            if commands::click(&self.g, &p, kind, numbers) && kind == 29 && numbers[2] != -1 {
                self.accepted += 1;
            }
        }
    }

    /// How bright it is where the player and his Companion Cube stand.
    fn readings(&self, buttons: u32, lights: u8) {
        let g = &self.g;
        // The original sets it as it lights the screen; left at 0, every place reads as pitch dark.
        crate::state::lighting::update_global_brightness(g);
        let mut all = g.tell.readings.borrow_mut();
        all.clear();
        let mut add = |c: Vector2, bright: bool| all.push(((c.x / 16.0) as i32, (c.y / 16.0) as i32, bright));
        if buttons >> 29 & 1 != 0 {
            add(player::entity_get_center(g, &self.me()), buttons >> 30 & 1 != 0);
        } else if lights & 1 != 0 {
            add(player::entity_get_center(g, &self.me()), lights & 2 == 0);
        }
        if lights & 4 != 0 {
            let all = g.main.projectile.get();
            let cube = (0..1000).map(|i| all.at(i).get()).find(|q| q.active.get() && q.type_.get() == 653 && q.owner.get() == g.main.my_player.get());
            cube.into_iter().for_each(|q| add(projectile::entity_get_center(g, &q), lights & 8 == 0));
        }
    }

    /// The menu's actions on the files (kind 0x92).
    fn profile(&mut self, f: &[u8]) -> Result<(), String> {
        let word = |at: usize| {
            let n = u16::from_le_bytes([f[at], f[at + 1]]) as usize;
            let s = f.get(at + 2..at + 2 + n).ok_or("a text that does not end")?;
            Ok::<_, String>((String::from_utf8_lossy(s).into_owned(), at + 2 + n))
        };
        let (file, next) = word(2)?;
        let (text, _) = word(next)?;
        let characters = matches!(f[1], 1..=4);
        // Only files of the lists, read again if the client has just made this one.
        let mut found = None;
        if f[1] != 5 {
            for _ in 0..2 {
                let (players, worlds) = self.lists();
                found = if characters { players } else { worlds }.iter().find(|d| path(&d.path.get()) == file).cloned();
                if found.is_some() {
                    break;
                }
                self.lists = None;
            }
        }
        let g = &self.g;
        if f[1] == 5 {
            return self.save();
        }
        let d = found.ok_or(format!("{file} is not in the list"))?;
        let active = |d: &Ref<file_data::Object>, now: Ref<file_data::Object>| !now.is_null() && now.path.get() == d.path.get();
        match f[1] {
            1 => {
                if d.player_file_data_player.get().load_status.get() != g.status_id.ok.get() {
                    return Err(format!("{file} does not load"));
                }
                self.adopt(&d);
            }
            2 | 6 => {
                file_data::set_favorite(g, &d, !d.is_favorite.get(), true);
                self.lists = None;
            }
            3 => {
                let name = text.trim();
                if name.is_empty() {
                    return Err("no name".into());
                }
                d.player_file_data_player.get().name.set(Str::new(name));
                d.name.set(Str::new(name));
                files::save_player(g, &d)?;
                self.lists = None;
            }
            4 => {
                if self.adopted && active(&d, g.main.active_player_file_data.get()) {
                    return Err("the character is playing".into());
                }
                files::erase_player(&d.path.get())?;
                self.lists = None;
            }
            8 => {
                if active(&d, g.main.active_world_file_data.get()) {
                    return Err("the world is being played".into());
                }
                files::erase_world(&d.path.get())?;
                self.lists = None;
            }
            // A world that is played cannot be loaded beside it to write its new name.
            n => return Err(format!("no action {n}")),
        }
        println!("[PROFILE] action {} done: {file}", f[1]);
        Ok(())
    }

    /// `Main.SelectPlayer` and the end of `WorldGen.playWorldCallBack`: the character comes into the world.
    fn adopt(&mut self, d: &Ref<file_data::Object>) {
        let g = &self.g;
        let p = d.player_file_data_player.get();
        files::update_play_timer(g, false);
        g.main.active_player_file_data.set(d.clone());
        g.main.player.get().at(0).set(p.clone());
        stand(g, &p);
        p.dead.set(false);
        player::spawn(g, &p, INTO_WORLD);
        files::update_play_timer(g, true);
        if g.main.angler_who_finished_today.get().to_vec().contains(&p.name.get()) {
            g.main.angler_quest_finished.set(true);
        }
        self.adopted = true;
        crate::mods::saves::tell(g);
        println!("[PROFILE] character selected: {} ({})", path(&d.name.get()), path(&d.path.get()));
    }

    fn save_character(&self) -> Result<(), String> {
        if !self.adopted {
            return Err("no character is playing".into());
        }
        let d = self.g.main.active_player_file_data.get();
        d.player_file_data_play_time.set(files::get_play_time(&self.g, &d));
        if self.g.play_timer.get().is_some() {
            self.g.play_timer.set(Some(Instant::now()));
        }
        files::save_player(&self.g, &d)?;
        println!("[PROFILE] character saved: {}", path(&d.path.get()));
        achievements::save(&self.g)
    }

    /// `WorldGen.saveAndPlay`, with the character. The client says when.
    fn save(&mut self) -> Result<(), String> {
        let character = self.save_character();
        if self.joined.is_some() {
            // The world is the server's.
            return character;
        }
        let t = Instant::now();
        world_file::set_temp_to_ongoing(&self.g);
        files::save_world(&self.g, false, true).inspect_err(|e| println!("[PROFILE] WORLD NOT SAVED: {e}"))?;
        println!("[PROFILE] world saved: {} in {} ms", path(&self.g.main.active_world_file_data.get().path.get()), t.elapsed().as_millis());
        self.lists = None;
        character
    }

    /// Chat, the clothes window, and what one does among others (kind 0x93).
    fn action(&mut self, f: &[u8]) -> Result<(), String> {
        let (g, p) = (&self.g, self.me());
        match f[1] {
            1 => {
                let n = u16::from_le_bytes([f[2], f[3]]) as usize;
                chat::say(g, &String::from_utf8_lossy(f.get(4..4 + n).ok_or("a text that does not end")?));
            }
            2 if g.main.clothes_window.get() => {
                if f[2] & 1 != 0 {
                    let c = Color::new_i32_i32_i32(f[4] as i32, f[5] as i32, f[6] as i32);
                    let parts = [&p.shirt_color, &p.under_shirt_color, &p.pants_color, &p.shoe_color, &p.eye_color, &p.skin_color];
                    parts.get(f[3] as usize).into_iter().for_each(|part| part.set(c));
                }
                if f[2] & 2 != 0 {
                    main::cycle_clothing_style(g, p.clone());
                }
                if f[2] & 4 != 0 {
                    main::cycle_voice_style(g, p.clone(), 1);
                }
                let pitch = link::f32_at(f, 8);
                if f[2] & 8 != 0 && (-1.0..=1.0).contains(&pitch) {
                    p.voice_pitch_offset.set(pitch);
                }
            }
            3 => commands::toggle_hostile(g, &p),
            4 => commands::change_team(g, &p, f[2] as i32),
            5 => commands::ping(g, Vector2 { x: link::f32_at(f, 4), y: link::f32_at(f, 8) }),
            6 => {
                let bits = u16::from_le_bytes([f[2], f[3]]);
                let on = |i: u32| bits >> i & 1 != 0;
                let m = &g.main;
                self.paused = on(0);
                m.auto_pause.set(on(1));
                g.player_settings.hover_control.set(if on(2) { 0 } else { 1 });
                m.settings_enabled_auto_reuse_all_items.set(on(3));
                m.reversed_up_down_armor_set_bonuses.set(on(4));
                m.c_smart_cursor_mode_is_toggle_and_not_hold.set(on(5));
                g.item_slot_options.highlight_new_items.set(on(6));
                g.item_slot_options.disable_quick_trash.set(on(7));
                g.item_slot_options.disable_left_shift_trash_can.set(on(8));
                m.placement_preview.set(on(9));
                m.show_item_text.set(on(10));
                m.map_enabled.set(on(11));
                g.child_safety.disabled.set(on(12));
                g.door_opening_helper.preference_settings.set(i32::from(f[4].min(2)));
                m.invasion_progress_mode.set(i32::from(f[5].min(2)));
            }
            // A sign's text or a chest's name.
            7 => {
                let n = u16::from_le_bytes([f[4], f[5]]) as usize;
                self.writing.extend_from_slice(f.get(6..6 + n).ok_or("a text that does not end")?);
                if f[3] == 0 {
                    let text = std::mem::take(&mut self.writing);
                    let text = Str::new(&String::from_utf8_lossy(&text));
                    if f[2] == 1 { commands::write_sign(g, &p, text) } else { commands::name_chest(g, &p, text) }
                }
            }
            8 if p.sign.get() >= 0 => main::close_npc_chat_or_sign(g, false),
            9 => commands::set_builder(&p, f[2], f[3]),
            10 => commands::hide_info(&p, f[2]),
            // Mods: their keys, and what was clicked of what they have drawn.
            11 => crate::mods::settings::pressed(g, u64::from_le_bytes(f.get(4..12).and_then(|b| b.try_into().ok()).ok_or("keys that do not end")?)),
            12 => {
                let n = |at: usize| i32::from_le_bytes([f[at], f[at + 1], f[at + 2], f[at + 3]]);
                crate::mods::show::clicked(g, n(4), n(8), f[2] as i32);
            }
            13 => crate::mods::show::look(g, f).ok_or("a window that does not end")?,
            14 => crate::mods::show::turned(g, f).ok_or("typed letters that do not end")?,
            _ => {}
        }
        Ok(())
    }

    // ---- the tick

    pub fn tick(&mut self) {
        self.ticks += 1;
        let ticks = self.ticks;
        self.g.tell.clear();
        let mut joined = self.joined.take();
        let plays = joined.as_mut().is_none_or(|j| j.before(&mut self.g));
        if plays && self.paused && joined.is_none() {
            self.guarded("the pause", |h| h.stand_still());
        } else if plays {
            self.guarded("what mods say", |h| crate::mods::tick(&h.g));
            self.play(ticks);
            self.guarded("what mods show", |h| crate::mods::after(&h.g));
        }
        if let Some(j) = &mut joined {
            j.log.drain(..).filter(|l| self.complained.insert(l.clone())).for_each(|l| println!("[HOST] {l}"));
            if !j.after(&self.g) {
                self.lost = Some(self.g.net.status.borrow().clone().unwrap_or_default());
            }
        }
        self.joined = joined;
    }

    /// `Main.DoUpdate_WhilePaused`: the inventory's keys, what he drops from it, and what is in reach.
    fn stand_still(&self) {
        let (g, p) = (&self.g, self.me());
        let held = |k: &str| g.player_input.triggers.get().current.get().key_status.get().get(&Str::new(k));
        g.main.game_paused.set(true);
        p.control_inv.set(held("Inventory"));
        if p.control_inv.get() && p.release_inventory.get() {
            player::toggle_inv(g, &p);
        }
        p.release_inventory.set(!p.control_inv.get());
        if g.main.player_inventory.get() {
            player::drop_item_check(g, &p);
        }
        player::look_for_tile_interactions(g, &p);
        player::chest_change_events(g, &p);
        player::update_nearby_crafting_tiles(g, &p);
        close_windows(g, &p);
        g.main.game_paused.set(false);
    }

    fn play(&mut self, ticks: i64) {
        self.guarded("the clocks", |h| host_write::clocks(&h.g, ticks));
        self.guarded("the scene", |h| {
            let p = h.me();
            h.scene.before(&h.g, &p);
        });
        self.guarded("the tick", |h| host_write::tick(&h.g));
        self.guarded("the windows", |h| close_windows(&h.g, &h.me()));
        // What is around him: biomes, campfires, candles, banners, music boxes. Vanilla's lighting engine asks for it on every fourth drawn frame
        // (`LightingEngine.ProcessArea`), and nothing is drawn here.
        if ticks % 4 == 1 {
            self.guarded("what is around the player", |h| {
                if h.me().active.get() {
                    main::update_scene_metrics(&h.g);
                }
            });
        }
        self.guarded("the tile under the pointer", |h| {
            h.g.main.sign_hover.set(-1);
            h.g.main.sign_bubble.set(false);
            let p = h.me();
            h.scene.after(&h.g, &p, h.pressed);
            if p.active.get() {
                player::look_for_tile_interactions(&h.g, &p);
            }
        });
    }

    // ---- what goes out

    fn lists(&mut self) -> (&[Ref<file_data::Object>], &[Ref<file_data::Object>]) {
        if self.lists.is_none() {
            let (players, worlds) = (files::players(&self.g), files::worlds(&self.g));
            self.list_frame = list_frame(&self.g, &players, &worlds);
            self.lists = Some((players, worlds));
        }
        let l = self.lists.as_ref().unwrap();
        (&l.0, &l.1)
    }

    /// The frames of the tick just made.
    pub fn frames(&mut self) -> Vec<u8> {
        let first = !self.sent_first;
        self.sent_first = true;
        self.times.lap("");
        let (mut texts, mut pings, mut sky, mut sounds, mut particles) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut station = None;
        for e in self.g.effects.take() {
            match e.what {
                "combat text" => {
                    let n = &e.numbers;
                    let place = Rectangle { x: n[0] as i32, y: n[1] as i32, width: n[2] as i32, height: n[3] as i32 };
                    texts.push((place, Color { packed: n[4] as u32 }, e.text.unwrap_or_default(), n[5] != 0.0, n[6] != 0.0));
                }
                "sound" | "tracked sound" => {
                    let numbers = e.numbers[..].try_into().expect("a sound has eight numbers");
                    sounds.push(crate::heard::Sound { tracked: e.what == "tracked sound", numbers });
                }
                "particles" => {
                    let n = &e.numbers;
                    particles.push(crate::looks::Particles { kind: n[1] as u8, at: [n[2] as f32, n[3] as f32], movement: [n[4] as f32, n[5] as f32], info: n[6] as i32, who: n[7] as u8 });
                }
                what if what.starts_with("GameContent.Drawing.ParticleOrchestrator.") => particles.extend(crate::looks::called(&self.g, what, &e.numbers)),
                "crafting window" => station = crate::station::used(&self.g, e.numbers[0] as i32, e.numbers[1] as i32),
                "ping" => pings.push([e.numbers[0] as f32, e.numbers[1] as f32]),
                // `NetAmbienceModule.Deserialize`: a remix world's sky stays empty.
                "sky" if !self.g.main.remix_world.get() => sky.push((e.numbers[0] as u8, e.numbers[2] as u8, e.numbers[1] as i32)),
                // `WorldGen.saveToonWhilePlaying`: he died.
                "System.Threading.ThreadPool.QueueUserWorkItem" if self.adopted => {
                    self.save_character().unwrap_or_else(|e| println!("[PROFILE] save on death: {e}"));
                }
                "achievement" if self.adopted => achievements::save(&self.g).unwrap_or_else(|e| println!("[HOST] achievements not saved: {e}")),
                _ => {}
            }
        }
        let station_frame = self.station.follow(&self.me(), station);
        let events = self.g.sync.take();
        self.chat.take(&self.g, events);
        self.lists();
        let g = &self.g;
        let mut out = Vec::with_capacity(self.sent + self.sent / 8);
        let mut frame = |b: &[u8]| {
            out.extend((b.len() as u32).to_le_bytes());
            out.extend_from_slice(b);
        };
        let bytes = |f: &dyn Fn(List<u8>)| {
            let l = List::new();
            f(l.clone());
            l.to_vec()
        };
        let rows = |all: &[u8]| if all.is_empty() { Arr::default() } else { Arr::from_vec(all.to_vec()) };
        if let Some(b) = if first { crate::mods::apply::frame(g) } else { None } {
            frame(&b);
        }
        if let Some(b) = crate::mods::show::frame(g) {
            frame(&b);
        }
        let more = crate::mods::gear::bonuses(g);
        if !more.is_empty() && more != self.more {
            frame(&terraria_rs::item::modded::bonus_frame(&more));
            self.more = more;
        }
        self.times.lap("what happened");
        // The bestiary changes with a kill or a meeting: a look every eighth tick is soon enough for its page.
        let bestiary = if first || self.ticks % 8 == 0 { bytes(&|b| host_write::bestiary(g, b)) } else { vec![] };
        let new_bestiary = !bestiary.is_empty() && bestiary != self.bestiary;
        self.times.lap("bestiary");
        // What an item needs never changes: the page is as it was while as many of each were given.
        let researched = main::get_local_player_creative_tracker(g).item_sacrifices.get().sacrifices_count_by_item_id_cache.get().to_vec();
        let all = crate::quality::all_items(g);
        let looked = first || researched != self.researched || all != self.all_items;
        self.all_items = all;
        let mut research = if looked { bytes(&|b| host_write::research(g, b)) } else { vec![] };
        if all {
            crate::quality::as_if_given(&mut research);
        }
        let new_research = first || (looked && research != self.research);
        self.times.lap("research");
        frame(&bytes(&|b| host_write::side(g, b)));
        self.times.lap("side");
        frame(&bytes(&|b| host_write::banners(g, b)));
        self.times.lap("banners");
        frame(&ui_feed(g, &self.chat));
        frame(&bytes(&|b| host_write::bosses(g, b)));
        frame(&bytes(&|b| host_write::choices(g, b)));
        self.times.lap("ui, bosses, choices");
        frame(&g.tell.popup_frame());
        frame(&tell::hit_frame(g, &texts));
        self.times.lap("hits and dust");
        frame(&bytes(&|b| host_write::hair(g, b)));
        frame(&bytes(&|b| host_write::dresser(g, b)));
        frame(&bytes(&|b| host_write::visual(g, b)));
        frame(&bytes(&|b| host_write::progress(g, b, first, if new_bestiary { rows(&bestiary) } else { Arr::default() })));
        let mut creative = bytes(&|b| host_write::creative(g, b, if new_research { rows(&research) } else { Arr::default() }));
        if new_research {
            creative.extend(creative_order(g, &research));
        }
        frame(&creative);
        self.times.lap("hair to creative");
        frame(&bytes(&|b| host_write::extras(g, b)));
        // The set texts name what is worn: again when that changed, and once a second for a client that missed them.
        let armor = self.me().armor.get();
        let worn = [0, 1, 2].map(|i| armor.at(i as usize).get().type_.get());
        let sets = first || worn != self.worn_sets || self.ticks % 60 == 0;
        self.worn_sets = worn;
        // Hundreds of texts: one by one they took 10 ms, a slow frame every second.
        let hover = || bytes(&|b| host_write::hover(g, b, sets));
        frame(&if sets { crate::given::many_texts(g, hover) } else { hover() });
        frame(&bytes(&|b| host_write::interact(g, b)));
        frame(&bytes(&|b| host_write::town(g, b, self.accepted)));
        frame(&self.list_frame);
        self.times.lap("extras to town");
        let nearby = bytes(&|b| host_write::nearby(g, b));
        if nearby != self.nearby || first {
            frame(&nearby);
        }
        self.times.lap("nearby");
        if let Some(b) = others(g, &pings, &sky) {
            frame(&b);
        }
        if let Some(b) = station_frame {
            frame(&b);
        }
        frame(&crate::looks::frame(g, &particles));
        frame(&crate::heard::frame(g, &sounds));
        frame(&self.snapshot());
        self.nearby = nearby;
        if looked {
            (self.research, self.researched) = (research, researched);
        }
        self.sent = out.len();
        if new_bestiary {
            self.bestiary = bestiary;
        }
        self.times.lap("snapshot: rest");
        effects::sweep(&self.g);
        self.times.lap("sweep");
        out
    }

    /// The state the client draws (`terraria_rs::sim::snapshot`), behind its kind and the tick.
    fn snapshot(&self) -> Vec<u8> {
        let g = &self.g;
        let b: List<u8> = List::new();
        let add = |v: &[u8]| b.add_range(List::from_vec(v.to_vec()));
        add(&[0x80]);
        add(&(g.main.game_update_count.get() as u64).to_le_bytes());
        add(b"TRSSNAP1");
        add(&terraria_rs::sim::snapshot::SNAP_VERSION.to_le_bytes());
        let at = b.count();
        add(&[0; 4]);
        host_write::world(g, b.clone());
        self.times.lap("snapshot: world");
        // Others are drawn a little beside where they are after news of them, and glide there (`Player.netOffset`, `LegacyPlayerRenderer`).
        let beside: Vec<_> = (0..255).map(|i| g.main.player.get().at(i).get()).filter(|p| p.active.get() && p.net_offset.get() != Vector2::zero()).map(|p| (p.clone(), p.position.get(), p.item_location.get())).collect();
        for (p, at, item) in &beside {
            let o = p.net_offset.get();
            p.position.set(Vector2 { x: at.x + o.x, y: at.y + o.y });
            p.item_location.set(Vector2 { x: item.x + o.x, y: item.y + o.y });
        }
        let n = host_write::entities(g, b.clone(), g.tell.ran.clone(), g.tell.emote.clone(), g.tell.frame.clone());
        host_write::set_i32(g, b.clone(), at, n);
        self.times.lap("snapshot: entities");
        host_write::trails(g, b.clone());
        self.times.lap("snapshot: trails");
        host_write::players(g, b.clone());
        self.times.lap("snapshot: players");
        for (p, at, item) in beside {
            p.position.set(at);
            p.item_location.set(item);
        }
        add(&g.tell.light_rows());
        host_write::items_list_u8_i32s(g, b.clone(), Arr::from_vec([&terraria_rs::sim::snapshot::STATION_TILES[..], &g.mods.loaded.stations].concat()));
        self.times.lap("snapshot: stations");
        // `ReportInvasionProgress` sets it to 160; it was counted down before the world's update.
        let reported = g.main.invasion_progress_display_left.get() == 160;
        REPORTS.with(|r| r.set(r.get() + reported as i32));
        b.add_range(host_write::ui(g, REPORTS.with(|r| r.get())));
        host_write::pulse(g, b.clone());
        // The effects only the client draws: none are told (plan 75, "15b-9 status").
        add(&[0; 4]);
        b.to_vec()
    }
}

/// Kind 0x97, only when there is something: what the players say over their heads, the pings that have come, and what the server lets cross the sky
/// (for which player, what, and the number everything else about it follows from).
/// The place of each research row's item in the Journey grid (`ContentSamples.ItemCreativeSortingId`), a u16 per row.
fn creative_order(g: &Game, research: &[u8]) -> Vec<u8> {
    let ids = g.content_samples.item_creative_sorting_id.get();
    let key = |row: &[u8]| {
        let mut s = Default::default();
        let known = ids.try_get_value(&(u16::from_le_bytes([row[0], row[1]]) as i32), &mut s);
        if known { (s.group as i32, s.order_in_group) } else { (i32::MAX, 0) }
    };
    let keys: Vec<(i32, i32)> = research.chunks_exact(12).map(key).collect();
    let places: std::collections::BTreeSet<(i32, i32)> = keys.iter().copied().collect();
    let places: std::collections::HashMap<(i32, i32), u16> = places.into_iter().enumerate().map(|(n, k)| (k, n as u16)).collect();
    keys.iter().flat_map(|k| places[k].to_le_bytes()).collect()
}

fn others(g: &Game, pings: &[[f32; 2]], sky: &[(u8, u8, i32)]) -> Option<Vec<u8>> {
    if g.main.net_mode.get() != 1 {
        return None;
    }
    let players = g.main.player.get();
    let say: Vec<_> = (0..255).map(|i| (i, players.at(i).get())).filter(|(_, p)| p.active.get() && p.chat_overhead.get().time_left > 0 && (!p.dead.get() || p.ghost.get())).collect();
    if say.is_empty() && pings.is_empty() && sky.is_empty() {
        return None;
    }
    let pings = &pings[..pings.len().min(100)];
    let sky = &sky[..sky.len().min(100)];
    let mut b = vec![0x97, say.len() as u8, pings.len() as u8, sky.len() as u8];
    for (i, p) in say {
        let over = p.chat_overhead.get();
        let c = over.color.packed.to_le_bytes();
        let text = over.chat_text.0.as_deref().unwrap_or("").as_bytes().to_vec();
        b.extend([i as u8, c[0], c[1], c[2]]);
        b.extend((text.len() as u16).to_le_bytes());
        b.extend(&text[..text.len() as u16 as usize]);
    }
    pings.iter().flatten().for_each(|v| b.extend(v.to_le_bytes()));
    for (player, what, seed) in sky {
        b.extend([*player, *what]);
        b.extend(seed.to_le_bytes());
    }
    Some(b)
}

thread_local!(static REPORTS: std::cell::Cell<i32> = const { std::cell::Cell::new(0) });

/// The player in slot 0, where the world begins.
fn stand(g: &Game, p: &Ref<player::Object>) {
    p.who_am_i.set(0);
    p.active.set(true);
    p.position.set(Vector2 { x: (g.main.spawn_tile_x.get() * 16) as f32, y: ((g.main.spawn_tile_y.get() - 3) * 16) as f32 });
    p.velocity.set(Vector2::zero());
    p.fall_start.set((p.position.get().y / 16.0) as i32);
}

/// Kind 0x85: the bubble over a sign and the chat.
fn ui_feed(g: &Game, chat: &chat::Monitor) -> Vec<u8> {
    let mut b = vec![0x85, 0, 0, 0, g.main.sign_bubble.get() as u8, 0, 0, 0];
    b.extend(g.main.sign_x.get().to_le_bytes());
    b.extend(g.main.sign_y.get().to_le_bytes());
    b.extend((chat.0.len() as u32).to_le_bytes());
    for l in &chat.0 {
        b.extend(l.time.to_le_bytes());
        // As wide as the chat is.
        b.extend((-1i32).to_le_bytes());
        b.extend([l.color.r(), l.color.g(), l.color.b(), l.color.a()]);
        tell::units(&mut b, &l.text, 2048);
    }
    b
}

/// Kind 0x8C: the characters and worlds of the menu.
fn list_frame(g: &Game, players: &[Ref<file_data::Object>], worlds: &[Ref<file_data::Object>]) -> Vec<u8> {
    let mut b = vec![0x8C];
    let text = |b: &mut Vec<u8>, s: &str| {
        b.extend((s.len() as u16).to_le_bytes());
        b.extend(s.as_bytes());
    };
    let name = |d: &Ref<file_data::Object>| file_data::get_file_name(g, d, false);
    b.extend((players.len() as u16).to_le_bytes());
    for d in players {
        let p = d.player_file_data_player.get();
        [d.path.get(), d.name.get(), name(d)].iter().for_each(|s| text(&mut b, path(s)));
        b.push(d.is_favorite.get() as u8);
        b.extend(files::last_played(d).to_le_bytes());
        b.push(p.difficulty.get());
        b.extend((files::get_play_time(g, d).ticks / 10_000_000).to_le_bytes());
        b.extend(p.stat_life_max.get().to_le_bytes());
        b.extend(p.stat_mana_max.get().to_le_bytes());
        b.push(0);
    }
    b.extend((worlds.len() as u16).to_le_bytes());
    for w in worlds {
        [w.path.get(), w.name.get(), w.name.get(), name(w)].iter().for_each(|s| text(&mut b, path(s)));
        b.push(w.is_favorite.get() as u8);
        b.extend(w.world_file_data_last_played.get().ticks().to_le_bytes());
        b.extend(w.world_file_data_game_mode.get().to_le_bytes());
        let bits = |all: &[bool]| all.iter().enumerate().map(|(i, v)| (*v as u32) << i).sum::<u32>();
        let corrupt = w.world_file_data_has_corruption.get();
        let [drunk, bees, worthy, anniversary] = [&w.world_file_data_drunk_world, &w.world_file_data_not_the_bees, &w.world_file_data_for_the_worthy, &w.world_file_data_anniversary].map(|v| v.get());
        let [starve, remix, traps, zenith, skyblock] = [&w.world_file_data_dont_starve, &w.world_file_data_remix_world, &w.world_file_data_no_traps_world, &w.world_file_data_zenith_world, &w.world_file_data_skyblock_world].map(|v| v.get());
        b.push(bits(&[w.world_file_data_is_hard_mode.get(), corrupt, w.world_file_data_defeated_moonlord.get(), w.world_file_data_world_generator_version.get() != 0, zenith, drunk, worthy, bees]) as u8);
        b.push(bits(&[anniversary, starve, remix, traps, skyblock]) as u8);
        let (size, called) = match (w.world_file_data_world_size_x.get(), w.world_file_data_world_size_y.get()) {
            (4200, 1200) => (1, "UI.WorldSizeSmall"),
            (6400, 1800) => (2, "UI.WorldSizeMedium"),
            (8400, 2400) => (3, "UI.WorldSizeLarge"),
            _ => (0, "UI.WorldSizeUnknown"),
        };
        let seed = w.world_file_data_seed_text.get();
        let sum = bits(&[drunk, bees, worthy, anniversary, starve, remix, traps, zenith, skyblock]);
        let full = format!("{size}.{}.{}.{sum}.{}", w.world_file_data_game_mode.get() + 1, if corrupt { 1 } else { 2 }, path(&seed));
        [path(&seed), &full, &full, path(&given::text(g, &Str::new(called), &[]))].iter().for_each(|s| text(&mut b, s));
        text(&mut b, path(&given::date(&w.world_file_data_creation_time.get(), Str::new("d MMMM yyyy"))));
        b.extend(w.world_file_data_load_status.get().to_le_bytes());
    }
    b
}

/// The NPCs of the crowd.
const KINDS: [i32; 8] = [1, 3, 2, 6, 21, 42, 73, 16];

/// What the crowd is made of: of mods, if there are any (no bosses, no townspeople), else vanilla's.
fn of_crowd(g: &Game) -> (Vec<i32>, Vec<i32>) {
    let probe = npc::new(g);
    let plain = |k: &i32| {
        npc::set_defaults(g, &probe, *k, Default::default());
        !probe.boss.get() && !probe.town_npc.get()
    };
    let l = &g.mods.loaded;
    let npcs: Vec<i32> = l.npcs().map(|n| n.0).filter(plain).collect();
    let shots: Vec<i32> = l.projectiles().map(|n| n.0).collect();
    (if npcs.is_empty() { KINDS.to_vec() } else { npcs }, if shots.is_empty() { vec![1] } else { shots })
}

/// As much as the game holds, around the player: enemies that do not die and arrows that fly through them. For timing.
fn crowd(g: &Game, p: &Ref<player::Object>, npcs: usize, shots: usize, (kinds, flying): &(Vec<i32>, Vec<i32>)) {
    let c = p.position.get();
    let there = |i: usize| g.main.npc.get().at(i).get();
    let near = |v: Vector2| (v.x - c.x).abs() < 1500.0 && (v.y - c.y).abs() < 900.0;
    for i in (0..npcs).filter(|i| !there(*i).active.get() || !near(there(*i).position.get())) {
        there(i).active.set(false);
        let k = npc::new_npc(g, entity_source_wiring::new(g, 0, 0), c.x as i32 + (i as i32 * 37 % 1600) - 800, c.y as i32 - 100 - (i as i32 * 13 % 300), kinds[i % kinds.len()], i as i32, 0.0, 0.0, 0.0, 0.0, 255);
        if k < 200 {
            there(k as usize).life_max.set(1_000_000);
            there(k as usize).life.set(1_000_000);
        }
    }
    let shot = |i: usize| g.main.projectile.get().at(i).get();
    for i in (0..shots).filter(|i| !shot(*i).active.get()) {
        let (x, y) = (c.x + (i as i32 * 53 % 1600 - 800) as f32, c.y - (i as i32 * 29 % 400) as f32);
        let k = projectile::new_projectile_i_entity_source_f32_f32_f32_f32_i32_i32_f32_i32_f32_f32_f32_new_projectile_modifier(g, entity_source_wiring::new(g, 0, 0), x, y, (i % 7) as f32 - 3.0, -4.0, flying[i % flying.len()], 1, 0.0, 0, 0.0, 0.0, 0.0, Default::default());
        if k < 1000 {
            shot(k as usize).penetrate.set(-1);
        }
    }
    if npcs + shots > 0 {
        p.stat_life.set(p.stat_life_max.get());
    }
}

/// What a boss did: how often it had to be called, its way in pixels, and the most shots and helpers of enemies beside it.
#[derive(Default, Debug)]
struct Seen {
    called: usize,
    way: f32,
    at: Option<Vector2>,
    shots: usize,
    npcs: usize,
    /// Ticks the player was dead.
    dead: usize,
}

/// One boss, always there; its life goes down to a twentieth with `left` (1 to 0), so all it does is seen.
fn boss(g: &Game, p: &Ref<player::Object>, kind: i32, left: f32, seen: &mut Seen) {
    let here = || (0..200).map(|i| g.main.npc.get().at(i).get()).find(|n| n.active.get() && crate::mods::npc_kind(g, n) == kind);
    if here().is_none() {
        (seen.called, seen.at) = (seen.called + 1, None);
        npc::spawn_on_player(g, p.who_am_i.get(), kind, 0.0, 0.0, 0.0, 0.0);
    }
    if let Some(n) = here() {
        n.life.set((n.life_max.get() as f32 * left.max(0.05)) as i32);
        let now = n.position.get();
        seen.way += seen.at.map_or(0.0, |v| (v.x - now.x).hypot(v.y - now.y));
        seen.at = Some(now);
    }
    seen.shots = seen.shots.max((0..1000).map(|i| g.main.projectile.get().at(i).get()).filter(|q| q.active.get() && q.hostile.get()).count());
    seen.npcs = seen.npcs.max((0..200).map(|i| g.main.npc.get().at(i).get()).filter(|n| n.active.get() && !n.friendly.get()).count());
    // Bosses leave the dead.
    seen.dead += p.dead.get() as usize;
    p.stat_life.set(p.stat_life_max.get());
    p.creative_god_mode.set(true);
    p.immune.set(true);
    p.immune_time.set(60);
}

/// `crowd`: so many NPCs and shots all the time; `foe`: the name of a boss.
fn alone(world: &str, saves: &str, character: Option<String>, n: u64, [npcs, shots]: [usize; 2], foe: Option<String>) -> i32 {
    let mut h = match Host::start(world, saves) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("[HOST] {e}");
            return 7;
        }
    };
    let mut up = link::Up { input: [0; 80], actions: vec![] };
    if let Some(c) = character {
        let mut a = vec![0x92, 1];
        a.extend((c.len() as u16).to_le_bytes());
        a.extend(c.as_bytes());
        a.resize(1024, 0);
        up.actions.push(a);
    }
    let mut bad = 0;
    h.times.parts.borrow_mut().on = true;
    h.g.mods.share.on.set(true);
    // What was sent, as one number: the same before and after a change that must not change it.
    let mut print = 0xcbf29ce484222325u64;
    // How much of it is as it was the last time, by its kind; and how long the state takes to read.
    let mut sent: std::collections::BTreeMap<u8, (Vec<u8>, usize, usize)> = Default::default();
    let mut reads = vec![];
    let (mut chunks, mut scans, mut tiles) = (std::collections::HashMap::new(), vec![], 0xcbf29ce484222325u64);
    let kinds = of_crowd(&h.g);
    let mut seen = Seen::default();
    let foe = foe.map(|f| h.g.mods.loaded.number(crate::mods::load::What::Npc, &f).unwrap_or_else(|| panic!("there is no NPC {f}")));
    for i in 0..n {
        crowd(&h.g, &h.me(), npcs, shots, &kinds);
        if let Some(kind) = foe {
            boss(&h.g, &h.me(), kind, 1.0 - i as f32 / n as f32, &mut seen);
        }
        let t = Instant::now();
        h.tick();
        h.times.tick.push(t.elapsed().as_secs_f64() * 1e3);
        let t = Instant::now();
        let b = h.frames();
        h.times.pack.push(t.elapsed().as_secs_f64() * 1e3);
        print = b.iter().fold(print, |p, v| (p ^ *v as u64).wrapping_mul(0x100000001b3));
        let (mut at, mut last) = (0, &b[..0]);
        while at < b.len() {
            let len = link::i32_at(&b, at) as usize;
            last = &b[at + 4..at + 4 + len];
            at += 4 + len;
            if let Some(kind) = last.first() {
                let s = sent.entry(*kind).or_default();
                s.1 += len;
                s.2 += if s.0 == last { len } else { 0 };
                s.0 = last.to_vec();
            }
        }
        let t = Instant::now();
        let read = terraria_rs::sim::snapshot::decode_dump(&last[9..]);
        reads.push(t.elapsed().as_secs_f64() * 1e3);
        match read {
            Ok(s) if i % 200 == 0 => println!("tick {}: {} bytes, {} rows, {} lights", h.ticks, b.len(), s.entities.len(), h.g.tell.light_rows().len() / 20),
            Ok(_) => {}
            Err(e) => {
                bad += 1;
                if bad < 4 {
                    println!("tick {}: the snapshot does not read: {e}", h.ticks);
                }
            }
        }
        // The tiles around him, as a window of 1920 x 1080 asks for them.
        let at = h.me().position.get();
        let [cx, cy] = [(at.x as i32 / 16 - 60).max(0) / 32 - 2, (at.y as i32 / 16 - 34).max(0) / 32 - 2].map(|c| c.max(0) * 32);
        let mut ask = vec![0x91, 0, 0, 0];
        [cx, cy, (h.g.grid.width() - cx).min(288), (h.g.grid.height() - cy).min(224)].map(|v| ask.extend(v.to_le_bytes()));
        let t = Instant::now();
        let b = link::tiles(&mut chunks, &h.g, &ask).unwrap_or_else(|e| panic!("{}", e.1));
        scans.push(t.elapsed().as_secs_f64() * 1e3);
        tiles = b.iter().fold(tiles, |p, v| (p ^ *v as u64).wrapping_mul(0x100000001b3));
        // Walks to the right, a jump now and then.
        let held: u32 = if i % 60 < 20 { 0b11000 } else { 0b01000 };
        up.input[4..8].copy_from_slice(&held.to_le_bytes());
        h.guarded("the client's input", |h| h.input(&up, None));
        up.actions.clear();
    }
    println!("{}", h.times.line());
    h.times.parts.borrow().all.iter().for_each(|(what, v)| println!("[PART] {what:20} {}", of(v)));
    println!("[READ] the state: {}", of(&reads));
    sent.iter().filter(|s| s.1 .1 as u64 > 200 * n as u64).for_each(|(k, s)| println!("[SENT] kind {k:#x}: {} bytes a tick, {} of them as before", s.1 as u64 / n as u64, s.2 as u64 / n as u64));
    h.g.mods.share.lines(n).iter().for_each(|l| println!("{l}"));
    if foe.is_some() {
        println!("[BOSS] {seen:?}");
    }
    println!("[TILES] what changed around him: {}, sent {tiles:016x}", of(&scans));
    println!("[PRINT] {print:016x}");
    let p = h.me();
    println!("{} stands at {:?}, life {}", path(&p.name.get()), p.position.get(), p.stat_life.get());
    (bad > 0 || !h.complained.is_empty()) as i32
}

/// The word that lets the mods finish a new world.
pub const FINISH: &str = "--finish-world";

/// `trs_host -world FILE -savedirectory FOLDER`, with the port in `TRS_HOST_PORT`; or with `-join HOST:PORT -character FILE` in place of the world
/// (the server's password in `TRS_JOIN_PASSWORD`: other programs can read the command line).
pub fn main() -> i32 {
    let args: Vec<String> = std::env::args().collect();
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok()).filter(|v| *v > 0);
    crate::mods::show::know_sizes();
    if let (Some(address), Some(character), Some(saves), Some(port)) = (after("-join"), after("-character"), after("-savedirectory"), number("TRS_HOST_PORT").and_then(|p| u16::try_from(p).ok())) {
        let password = std::env::var("TRS_JOIN_PASSWORD").unwrap_or_default();
        let end = link::Link::accept(port, Duration::from_secs(10)).and_then(|mut l| Host::join(&address, &character, &password, &saves, &mut l).map(|mut h| h.run(&mut l))).unwrap_or_else(|e| e);
        eprintln!("[HOST] exiting (code {}): {}", end.0, end.1);
        return end.0;
    }
    if let Some(f) = after("--check-mods") {
        let (all, bad) = crate::mods::check::set(std::path::Path::new(&f));
        all.iter().for_each(|l| println!("{l}"));
        return (bad > 0) as i32;
    }
    let (Some(world), Some(saves)) = (after("-world"), after("-savedirectory")) else {
        eprintln!("usage: TRS_HOST_PORT=PORT trs_host -world FILE -savedirectory FOLDER");
        return 2;
    };
    // Without a client: so many ticks, each snapshot read back.
    // The same run every time.
    if let Some(n) = after("--ticks").and_then(|n| n.parse::<u64>().ok()) {
        let mut crowd = after("--crowd").unwrap_or_default().split(',').map(|v| v.parse().unwrap_or(0)).collect::<Vec<_>>();
        crowd.resize(2, 0);
        given::FIXED.store(1, std::sync::atomic::Ordering::Relaxed);
        return alone(&world, &saves, after("--character"), n, [crowd[0], crowd[1]], after("--boss"));
    }
    // A new world of a game with mods: they make their places, and it is saved. The world's creation screen shows the `[STEP]` lines.
    if args.iter().any(|a| a == FINISH) {
        crate::mods::tiles::TELL_STEPS.store(true, std::sync::atomic::Ordering::Relaxed);
        let made = catch_unwind(AssertUnwindSafe(|| Host::start(&world, &saves).and_then(|h| files::save_world(&h.g, false, false)))).unwrap_or_else(|e| Err(why(e)));
        return made.inspect_err(|e| eprintln!("[HOST] {world} is not finished: {e}")).is_err() as i32;
    }
    let Some(port) = number("TRS_HOST_PORT").and_then(|p| u16::try_from(p).ok()) else {
        eprintln!("[HOST] TRS_HOST_PORT does not name a port");
        return 2;
    };
    let mut host = match catch_unwind(AssertUnwindSafe(|| Host::start(&world, &saves))).unwrap_or_else(|e| Err(why(e))) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("[HOST] {e}");
            // For the window that started it.
            if let Some(f) = std::env::var_os("TRS_HOST_WHY") {
                let _ = std::fs::write(f, &e);
            }
            return 7;
        }
    };
    let wait = Duration::from_millis(number("TRS_HOST_TIMEOUT_MS").unwrap_or(10_000));
    let end = link::Link::accept(port, wait).map(|mut l| host.run(&mut l)).unwrap_or_else(|e| e);
    eprintln!("[HOST] exiting (code {}): {}", end.0, end.1);
    end.0
}

/// What vanilla's interface closes while it draws, so nothing in the game itself does: the shop, the reforging and the Guide's window when nobody is
/// talked to any more or another window opened (`DrawInventory`, Main.cs 42463, 42574, 42674), and all of them and the chest with the inventory
/// (`DrawInterface_27_Inventory`, 46671).
pub fn close_windows(g: &Game, p: &Ref<player::Object>) {
    let m = &g.main;
    if m.player_inventory.get() {
        let other = p.chest.get() != -1 || m.npc_shop.get() != 0 || p.talk_npc.get() == -1;
        if m.in_reforge_menu.get() {
            if other || m.in_guide_craft_menu.get() {
                m.in_reforge_menu.set(false);
                player::drop_item_check(g, p);
            }
        } else if m.in_guide_craft_menu.get() && other {
            m.in_guide_craft_menu.set(false);
            player::drop_item_check(g, p);
        }
    }
    if m.npc_shop.get() > 0 && (!m.player_inventory.get() || p.talk_npc.get() == -1) {
        main::set_npc_shop_index(g, 0);
    }
    if !m.player_inventory.get() {
        p.chest.set(-1);
        m.in_guide_craft_menu.set(false);
        m.in_reforge_menu.set(false);
    }
}
