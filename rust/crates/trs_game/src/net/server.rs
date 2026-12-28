//! The server's side of the connections (plan 76, 13-3): the slots, who joins and leaves, the order of a tick. What the messages do is vanilla's
//! (`state/message_buffer.rs`); this is `Netplay.ServerLoop`, `Netplay.UpdateInMainThread` and the loop of `Main.DedServ`, without threads.

use super::compare::{self, OURS};
use super::stage::{Since, Stage};
use crate::game::Game;
use crate::state::*;
use crate::{files, given};
use trs_net::Connection;
use trs_worldgen::rt::{Cut, NotPorted, Rand, Str};

/// So many messages that fail, and the connection ends. Vanilla passes over them without end.
const MOST_BAD: u32 = 50;

struct Slot {
    wire: Box<dyn Connection>,
    since: Since,
    bad: u32,
    /// Its name, once everybody has been told that it is here.
    here: Option<String>,
}

pub struct Server {
    pub g: Game,
    slots: Vec<Option<Slot>>,
    /// Who came and went, and what failed.
    pub log: Vec<String>,
    ticks: i64,
}

/// What a panic in the game says. A gap in the port must not end the server either.
pub(super) fn guarded(what: &str, log: &mut Vec<String>, f: impl FnOnce()) {
    if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        log.push(format!("EXCEPTION in {what}: {}", crate::host::why(e)));
    }
}

/// The English texts of this computer.
pub(super) fn texts(g: &Game) -> Result<(), String> {
    let mut texts = trs_lang::data::load_english(&trs_lang::data::english_folder())?;
    g.mods.loaded.name(&mut texts);
    *g.language.borrow_mut() = Some(texts);
    Ok(())
}

impl Server {
    /// A server with a world that is there.
    pub fn start(world: &str, saves: &str, password: &str, players: i32, random: Rand) -> Result<Server, String> {
        let g = Server::prepare(saves, random)?;
        g.main.max_net_players.set(players.clamp(1, 255));
        Server::open(g, world, password)
    }
    /// The game before it has a world: the settings can be made and the worlds listed.
    pub fn prepare(saves: &str, random: Rand) -> Result<Game, String> {
        let g = Game::start(saves);
        g.mods.loaded.tell(saves);
        texts(&g)?;
        g.initialize(random);
        g.main.my_player.set(255);
        g.main.net_mode.set(2);
        Ok(g)
    }
    /// `Main.DedServ` from `serverLoadWorld` on, and `Netplay.InitializeServer`.
    pub fn open(mut g: Game, world: &str, password: &str) -> Result<Server, String> {
        g.main.active_world_file_data.set(world_file::get_all_metadata(&g, Str::new(world), false));
        files::load_world_or_backup(&mut g).map_err(|e| format!("the world {world} does not load: {e}"))?;
        world_file::set_ongoing_to_temps(&g);
        host_write::world_loaded(&g);
        g.main.game_update_count.set(65536);
        // The slots know the parts of the world, so they are as large as this one.
        netplay::initialize(&g);
        for i in 0..256 {
            g.netplay.clients.get().at(i).get().id.set(i as i32);
        }
        for i in 0..255 {
            reset_player(&g, i);
        }
        g.netplay.disconnect.set(false);
        g.netplay.server_password.set(Str::new(password));
        g.main.game_menu.set(false);
        g.effects.take();
        g.net.take();
        Ok(Server { g, slots: (0..256).map(|_| None).collect(), log: vec![], ticks: 0 })
    }

    /// `Netplay.OnConnectionAccepted`: the first free slot, or a refusal.
    pub fn accept(&mut self, mut wire: Box<dyn Connection>) -> Option<i32> {
        let g = &self.g;
        let Some(i) = (0..g.main.max_net_players.get() as usize).find(|i| self.slots[*i].is_none()) else {
            let w = trs_worldgen::io::Stream::new();
            w.write_u16(0);
            w.write_u8(2);
            super::write_text(g, &given::text(g, &Str::new("CLI.ServerIsFull"), &[]), &w);
            wire.send(&super::finished(&w));
            wire.close();
            self.log.push("refused: the server is full".into());
            return None;
        };
        self.reset(i);
        self.g.net.connect(i as i32, true, wire.is_local());
        self.g.net.set_address(i as i32, wire.address());
        // The connection watches by itself; a player whose computer is loading is not silent.
        self.g.main.stop_time_outs.set(wire.is_guarded());
        self.slots[i] = Some(Slot { wire, since: Since::new(), bad: 0, here: None });
        Some(i as i32)
    }

    /// `RemoteClient.Reset`.
    fn reset(&mut self, i: usize) {
        let g = &self.g;
        let c = g.netplay.clients.get().at(i).get();
        let (known, seen) = (c.tile_sections.get(), c.tile_sections_check_time.get());
        known.clear_range(0, known.len());
        seen.clear_range(0, seen.len());
        reset_player(g, i);
        c.time_out_timer.set(0);
        c.state.set(0);
        [&c.pending_termination, &c.pending_termination_approved, &c.kicked, &c.is_active].map(|f| f.set(false));
        [&c.spam_projectile, &c.spam_add_block, &c.spam_delete_block, &c.spam_water].map(|f| f.set(0.0));
        let b = g.net_message.buffer.get().at(i).get();
        b.broadcast.set(false);
        b.spam_count.set(0);
        g.net.connect(i as i32, false, false);
        g.net.set_address(i as i32, None);
        if let Some(mut s) = self.slots[i].take() {
            s.wire.close();
        }
    }

    pub fn stage(&self, who: i32) -> Option<Stage> {
        self.slots[who as usize].as_ref().map(|_| Stage::of_player(&self.g, who))
    }
    pub fn playing(&self) -> bool {
        self.g.netplay.has_fully_connected_clients.get()
    }

    /// One tick: who comes and goes, what has arrived, the world while somebody plays, what goes out.
    pub fn tick(&mut self) {
        self.ticks += 1;
        self.update_slots();
        for i in 0..256 {
            self.hear(i);
        }
        if self.playing() {
            let (g, log, ticks) = (&self.g, &mut self.log, self.ticks);
            guarded("what mods say", log, || crate::mods::tick(g));
            guarded("the clocks", log, || host_write::clocks(g, ticks));
            guarded("the tick", log, || tick(g));
            // Nobody looks at a server.
            crate::effects::sweep(g);
            g.effects.take();
            g.sync.take();
            g.tell.clear();
        }
        self.log.extend(self.g.net.said.take());
        self.send();
    }

    /// `WorldGen.saveAndPlay` of a server.
    pub fn save(&self) -> Result<(), String> {
        world_file::set_temp_to_ongoing(&self.g);
        files::save_world(&self.g, false, true)
    }
    /// The slots with somebody in the world, and their names.
    pub fn names(&self) -> Vec<(i32, String)> {
        let name = |i: i32| self.g.main.player.get().at(i as usize).get().name.get().0.as_deref().unwrap_or("").to_string();
        (0..255).filter(|i| self.stage(*i) == Some(Stage::Playing)).map(|i| (i, name(i))).collect()
    }
    /// Sends a player away, with the reason.
    pub fn kick(&self, who: i32, why: Str) {
        net_message::boot_player(&self.g, who, why);
    }

    /// `Netplay.UpdateConnectedClients`.
    fn update_slots(&mut self) {
        let mut playing = false;
        for i in 0..256 {
            let Some(s) = &mut self.slots[i] else { continue };
            let c = self.g.netplay.clients.get().at(i).get();
            if c.pending_termination.get() {
                if c.pending_termination_approved.get() {
                    self.log.push(match s.here.take() {
                        Some(name) => given::format(&self.g, &given::lang(&self.g, "mp", 20), &[("", Str::new(&name))]).0.as_deref().unwrap_or("").to_string(),
                        None => format!("slot {i}: gone before the start"),
                    });
                    self.reset(i);
                    let (g, log) = (&self.g, &mut self.log);
                    guarded("leaving", log, || net_message::sync_disconnected_player(g, i as i32));
                }
                continue;
            }
            if !s.wire.is_open() {
                if let Some(why) = s.wire.why() {
                    self.log.push(format!("slot {i}: {why}"));
                }
                c.pending_termination.set(true);
                continue;
            }
            if !c.is_active.get() {
                c.is_active.set(true);
                c.state.set(0);
            }
            if s.since.tick(Stage::of_player(&self.g, i as i32)) {
                self.log.push(format!("slot {i}: no answer in stage {:?}", s.since.stage));
                net_message::boot_player(&self.g, i as i32, given::lang(&self.g, "inter", 43));
            }
            if s.here.is_none() && c.is_announcement_completed.get() {
                let name = self.g.main.player.get().at(i).get().name.get();
                self.log.push(given::format(&self.g, &given::lang(&self.g, "mp", 19), &[("", name.clone())]).0.as_deref().unwrap_or("").to_string());
                s.here = Some(name.0.as_deref().unwrap_or("").to_string());
            }
            playing |= c.state.get() == 10;
        }
        self.g.netplay.has_fully_connected_clients.set(playing);
    }

    /// `NetMessage.CheckBytes`.
    fn hear(&mut self, i: usize) {
        let Some(s) = &mut self.slots[i] else { return };
        let (g, who) = (&self.g, i as i32);
        let c = g.netplay.clients.get().at(i).get();
        if c.pending_termination.get() {
            c.pending_termination_approved.set(true);
            g.main.player.get().at(i).get().active.set(false);
            return;
        }
        while !c.pending_termination.get() {
            let Some(m) = s.wire.receive() else { break };
            let stage = Stage::of_player(g, who);
            let kind = m.get(2).copied().unwrap_or(0);
            if !stage.from_player(kind) {
                self.log.push(format!("slot {i}: message {kind} in stage {stage:?}"));
                // Vanilla's words: a wrong password, or nothing to do here now.
                net_message::boot_player(g, who, given::lang(g, "mp", if stage == Stage::Password { 1 } else { 2 }));
                break;
            }
            let done = if kind == OURS { Ok(compare::receive(g, who, &m[2..], &mut Default::default())) } else { heard(g, who, &m) };
            if let Err(e) = done {
                self.log.push(format!("slot {i}: {e}"));
                s.bad += 1;
                if s.bad > MOST_BAD {
                    net_message::boot_player(g, who, given::lang(g, "mp", 2));
                }
            }
        }
    }

    /// Hands out what the game has sent.
    fn send(&mut self) {
        let mut of_each: Vec<Vec<trs_net::Message>> = vec![vec![]; self.slots.len()];
        for p in self.g.net.take() {
            if let Some(all) = of_each.get_mut(p.to as usize) {
                all.push(p.bytes);
            }
        }
        for (s, all) in self.slots.iter_mut().zip(of_each).filter(|(_, all)| !all.is_empty()) {
            if let Some(s) = s {
                s.wire.send_all(&all);
            }
        }
    }
}

/// `receive` for a message with its length in front; a gap in the port only fails.
pub(super) fn heard(g: &Game, from: i32, m: &[u8]) -> Result<(), String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| super::receive(g, from, m.get(2..).unwrap_or(&[]))))
        .unwrap_or_else(|e| Err(format!("message {:?}: {}", m.get(2), e.downcast_ref::<NotPorted>().map_or("broken", |n| n.0))))
}

fn reset_player(g: &Game, i: usize) {
    let p = player::new(g);
    p.who_am_i.set(i as i32);
    g.main.player.get().at(i).set(p);
}

/// `Main.DoUpdate` of a server.
fn tick(g: &Game) {
    main::update_creative_game_mode_override(g);
    g.world_gen.destroy_object.set(false);
    npc::update_protected_spawn_slots(g);
    main::update_windy_day_state(g, &Cut);
    g.main.cloud_alpha.set(g.main.max_raining.get());
    super::sky::update(g);
    golf_state::update(g, &g.main.local_golf_state.get());
    main::update_cloud_layer(g, &Cut);
    (0..g.main.day_rate.get()).for_each(|i| main::update_weather(g, &Cut, i));
    crate::tell::next_seed(g);
    portal_helper::update_portal_points(g);
    lucy_axe_message::update_message_cooldowns(g);
    main::do_update_in_world(g, &Cut);
}
