//! A player's side of the connection (plan 76, 13-3): `Netplay.ClientLoopSetup` and `InnerClientLoop`, without a thread. The game belongs to the caller
//! (the host of the window, or a test), who gives it to every call.

use super::compare::{self, Comparer, OURS};
use super::server::heard;
use super::stage::{Since, Stage};
use super::SERVER;
use crate::game::Game;
use crate::given;
use crate::state::*;
use trs_net::Connection;
use trs_worldgen::rt::{Arr, Ref, Str};
use trs_worldgen::tile::Grid;

pub struct Joined {
    wire: Box<dyn Connection>,
    since: Since,
    pub log: Vec<String>,
    /// Bytes that arrived in this second and in the last one, for the status text.
    heard: (std::time::Instant, usize, usize),
    pub comparer: Comparer,
}

impl Joined {
    /// `ClientLoopSetup`. `Main.ActivePlayerFileData` holds the character who joins; he is in his slot (`Main.myPlayer`) until the server gives him another.
    pub fn start(g: &Game, wire: Box<dyn Connection>, password: Option<&str>) -> Joined {
        let me = g.main.my_player.get();
        let p = g.main.active_player_file_data.get().player_file_data_player.get();
        g.main.server_side_character.set(false);
        p.hostile.set(false);
        p.who_am_i.set(me);
        g.main.player.get().at(me as usize).set(p.clone());
        player::client_clone(g, &p, g.main.client_player.get());
        for i in (0..255).filter(|i| *i != me) {
            let other = player::new(g);
            other.who_am_i.set(i);
            g.main.player.get().at(i as usize).set(other);
        }
        g.netplay.disconnect.set(false);
        g.netplay.connection.set(Ref::new(remote_server::Object::default()));
        g.netplay.connection.get().read_buffer.set(Arr::new(1024));
        g.netplay.server_password.set(Str::new(password.unwrap_or("")));
        // Vanilla's number of this installation: the server reads it and forgets it, so ours says nothing.
        g.main.client_uuid.set(Str::new(""));
        g.main.auto_pass.set(password.is_some());
        g.main.menu_mode.set(14);
        g.main.net_mode.set(1);
        g.main.game_menu.set(true);
        *g.net.status.borrow_mut() = None;
        g.net.take();
        g.net.connect(SERVER, true, wire.is_local());
        g.main.stop_time_outs.set(wire.is_guarded());
        Joined { wire, since: Since::new(), log: vec![], heard: (std::time::Instant::now(), 0, 0), comparer: Default::default() }
    }

    /// The bare connection (checks send broken data over it).
    pub fn wire(&mut self) -> &mut dyn Connection {
        &mut *self.wire
    }

    pub fn stage(&self, g: &Game) -> Stage {
        Stage::of_server(g)
    }

    /// The player has typed the password (`Stage::Password`).
    pub fn password(&mut self, g: &Game, word: &str) {
        g.netplay.server_password.set(Str::new(word));
        g.main.menu_mode.set(14);
        net_message::send_data(g, 38, -1, -1, Str::default(), 0, 0.0, 0.0, 0.0, 0, 0, 0);
    }

    /// `Main.statusText` while the player joins, as `Netplay.InnerClientLoop` writes it.
    pub fn status(&mut self, g: &Game) -> String {
        if self.heard.0.elapsed().as_secs() >= 1 {
            self.heard = (std::time::Instant::now(), 0, self.heard.1);
        }
        let c = g.netplay.connection.get();
        let say = |key: &str| given::text(g, &Str::new(key), &[]).0.as_deref().unwrap_or("").to_string();
        let part = c.status_text.get().0.as_deref().unwrap_or("").to_string();
        let (count, most) = (c.status_count.get(), c.status_max.get());
        if most > 0 && !part.is_empty() {
            if count < most {
                return format!("{part}: {}% ({:.1} kB/s)", count as i64 * 100 / most as i64, self.heard.2.max(self.heard.1) as f64 / 1024.0);
            }
            c.status_text.set(Str::new(""));
            c.status_max.set(0);
            c.status_count.set(0);
            return given::text(g, &Str::new("Net.StatusComplete"), &[("", Str::new(&part))]).0.as_deref().unwrap_or("").to_string();
        }
        match c.state.get() {
            0 | 1 => say("Net.FoundServer"),
            2 => say("Net.SendingPlayerData"),
            3..=5 => say("Net.RequestingWorldInformation"),
            _ => say("Net.RequestingTileData"),
        }
    }

    /// Before the tick: what has arrived. True: the player is in the world, a tick may follow.
    pub fn before(&mut self, g: &mut Game) -> bool {
        let c = g.netplay.connection.get();
        c.is_active.set(true);
        if c.state.get() == 0 {
            c.state.set(1);
            net_message::send_data(g, 1, -1, -1, Str::default(), 0, 0.0, 0.0, 0.0, 0, 0, 0);
        }
        while !g.netplay.disconnect.get() {
            let Some(m) = self.wire.receive() else { break };
            self.heard.1 += m.len();
            let kind = m.get(2).copied().unwrap_or(0);
            if !self.stage(g).from_server(kind) {
                continue;
            }
            let done = if kind == OURS { Ok(compare::receive(g, SERVER, &m[2..], &mut self.comparer)) } else { heard(g, SERVER, &m) };
            if let Err(e) = done {
                self.log.push(e);
            }
            if g.netplay.connection.get().state.get() == 4 {
                self.enter(g);
            }
            // `Main.UpdateWorldPreparationState`: everything the player needs is there.
            if kind == 129 {
                g.main.game_menu.set(false);
                g.main.map_enabled.set(true);
            }
        }
        if !g.netplay.disconnect.get() && !self.wire.is_open() {
            self.log.extend(self.wire.why().map(|w| format!("the connection: {w}")));
            super::status(g, given::text(g, &Str::new("Net.LostConnection"), &[]));
            g.netplay.disconnect.set(true);
        }
        if self.since.tick(self.stage(g)) {
            super::status(g, given::lang(g, "inter", 43));
            g.netplay.disconnect.set(true);
        }
        let plays = !g.main.game_menu.get() && self.stage(g) == Stage::Playing;
        if plays {
            main::try_syncing_my_player(g);
        }
        plays
    }

    /// The size of the world is known: an empty one, and the server is asked for its parts.
    fn enter(&mut self, g: &mut Game) {
        let c = g.netplay.connection.get();
        c.state.set(5);
        let size = (g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
        // Vanilla's own array: a larger world does not fit there either.
        if !(200..=8401).contains(&size.0) || !(150..=2401).contains(&size.1) {
            self.log.push(format!("a world of {} x {}", size.0, size.1));
            return g.netplay.disconnect.set(true);
        }
        g.main.cloud_bg_alpha.set(if g.main.cloud_bg_active.get() >= 1.0 { 1.0 } else { 0.0 });
        g.main.wind_speed_current.set(g.main.wind_speed_target.get());
        g.main.cloud_alpha.set(g.main.max_raining.get());
        g.grid = Grid::new(size.0, size.1);
        world_gen::clear_world(g);
        c.state.set(6);
        let p = main::get_local_player(g);
        player::find_spawn(g, &p);
        net_message::send_data(g, 8, -1, -1, Str::default(), p.spawn_x.get(), p.spawn_y.get() as f32, p.team.get() as f32, 0.0, 0, 0, 0);
    }

    /// After the tick: what the game has sent. False: the connection has ended; `Net::status` says why.
    pub fn after(&mut self, g: &Game) -> bool {
        let all: Vec<_> = g.net.take().into_iter().map(|p| p.bytes).collect();
        if !all.is_empty() {
            self.wire.send_all(&all);
        }
        if g.netplay.disconnect.get() {
            self.leave(g);
        }
        !g.netplay.disconnect.get()
    }

    /// `Netplay.Disconnect`: what was sent still arrives.
    pub fn leave(&mut self, g: &Game) {
        g.netplay.disconnect.set(true);
        g.netplay.connection.get().is_active.set(false);
        g.net.connect(SERVER, false, false);
        self.wire.close();
        g.main.game_menu.set(true);
        g.main.menu_mode.set(14);
        g.main.net_mode.set(0);
    }
}
