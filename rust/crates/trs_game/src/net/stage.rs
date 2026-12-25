//! How far a connection is (plan 76, rule 9). Vanilla counts this in numbers, which its translated code keeps; here they get their names, what may
//! arrive meanwhile and how long it may take.

use super::compare::OURS;
use crate::game::Game;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    /// Which game and which version.
    Hello,
    Password,
    /// The server learns who joins.
    Character,
    /// The player's computer gets the world around the spawn point.
    World,
    Playing,
    Closing,
}

impl Stage {
    /// The player in slot `who`, seen from the server.
    pub fn of_player(g: &Game, who: i32) -> Stage {
        let c = g.netplay.clients.get().at(who as usize).get();
        match c.state.get() {
            _ if c.pending_termination.get() => Stage::Closing,
            -1 => Stage::Password,
            0 => Stage::Hello,
            1 => Stage::Character,
            10 => Stage::Playing,
            _ => Stage::World,
        }
    }
    /// The server, seen from a player's computer.
    pub fn of_server(g: &Game) -> Stage {
        match g.netplay.connection.get().state.get() {
            _ if g.netplay.disconnect.get() => Stage::Closing,
            0 | 1 if g.main.menu_mode.get() == 31 => Stage::Password,
            0 | 1 => Stage::Hello,
            2 | 3 => Stage::Character,
            10 => Stage::Playing,
            _ => Stage::World,
        }
    }

    /// Whether the server listens to this message of a player now; another one ends the connection, as in vanilla (which is less strict).
    pub fn from_player(self, kind: u8) -> bool {
        match self {
            Stage::Hello => kind == 1,
            Stage::Password => kind == 38,
            Stage::Character => matches!(kind, 4..=6 | 16 | 42 | 50 | 68 | 147 | 161),
            Stage::World => matches!(kind, 4..=6 | 8 | 12 | 16 | 42 | 50 | 68 | 147 | 161),
            Stage::Playing => true,
            Stage::Closing => false,
        }
    }
    /// Whether a player's computer listens to this message now: before it has a world, news of the world are nothing it could use.
    pub fn from_server(self, kind: u8) -> bool {
        match self {
            Stage::Hello | Stage::Password | Stage::Character => matches!(kind, 2 | 3 | 7 | 9 | 37),
            Stage::World => kind != OURS,
            Stage::Playing => true,
            Stage::Closing => false,
        }
    }

    /// The ticks a stage may last. Playing, silence ends it (`Main.UpdateServer`, `Main.UpdateClient`).
    pub fn limit(self) -> Option<u32> {
        match self {
            Stage::Hello => Some(30 * 60),
            Stage::Password | Stage::Character | Stage::World => Some(120 * 60),
            Stage::Playing | Stage::Closing => None,
        }
    }
}

/// The stage of one connection and since when.
#[derive(Clone, Copy)]
pub struct Since {
    pub stage: Stage,
    pub ticks: u32,
}

impl Since {
    pub fn new() -> Since {
        Since { stage: Stage::Hello, ticks: 0 }
    }
    /// Another tick. True: it takes too long.
    pub fn tick(&mut self, now: Stage) -> bool {
        if now != self.stage {
            *self = Since { stage: now, ticks: 0 };
        }
        self.ticks += 1;
        now.limit().is_some_and(|l| self.ticks > l)
    }
}
