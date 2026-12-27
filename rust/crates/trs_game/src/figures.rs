//! The characters as the menu shows them (`UICharacter`): what each wears, as the rows the client draws a player from. The client asks from a
//! thread of its own; the game that answers is started for it and has no world.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use crate::game::Game;
use crate::state::*;
use trs_worldgen::rt::{List, Ref, Str};
use trs_worldgen::vals::Vector2;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Who {
    /// The character of this file, as it was when he was last played.
    Saved(PathBuf, i64),
    /// Nobody yet: the cloth style, the way he looks, and what he tries on (head, body, legs).
    New { cloth: i32, direction: i32, armor: [i32; 3] },
}

/// The packed rows of a player, whose place is (0, 0).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figure {
    pub entity: Vec<u8>,
    pub side: Vec<u8>,
    pub beard: i32,
    /// He has a pet out: he stands aside for it.
    pub has_pet: bool,
}

/// A game as a client's: one that has just started is a server, and a server has no looks. Needs a thread with a big stack.
pub fn game_with_looks(save_folder: &str) -> Game {
    let g = Game::start(save_folder);
    g.initialize(crate::given::clock_random());
    g.main.net_mode.set(0);
    g.main.ded_serv.set(false);
    g.main.game_menu.set(true);
    g
}

pub(crate) fn bytes(f: impl FnOnce(List<u8>)) -> Vec<u8> {
    let l = List::new();
    f(l.clone());
    l.to_vec()
}

/// He is the local player from here on, with empty hands.
pub fn on_stage(g: &Game, p: &Ref<player::Object>) {
    g.main.player.get().at(0).set(p.clone());
    p.who_am_i.set(0);
    p.inventory.get().at(player::get_selected_item(g, p) as usize).set(Ref::new(item::Object::default()));
}

/// What `UICharacter.DrawSelf` and `PlayerSegment.Draw` do before they draw him.
pub fn dress(g: &Game, p: &Ref<player::Object>) {
    player::reset_effects(g, p);
    player::reset_visible_accessories(g, p);
    player::update_misc_counter(g, p);
    player::update_dyes(g, p);
    player::player_frame(g, p);
}

pub fn rows(g: &Game) -> (Vec<u8>, Vec<u8>) {
    let (e, side) = (host_write::player_row(g, 0), host_write::player_snap_of(g, 0));
    (e.prev_x.set(e.x.get()), e.prev_y.set(e.y.get()));
    (bytes(|b| host_write_entity_snap::write(g, &e, b)), bytes(|b| host_write_player_snap::write(g, &side, b)))
}

fn figure(g: &Game, who: &Who) -> Figure {
    let p = match who {
        Who::Saved(file, _) => crate::files::load_player(g, &Str::new(&file.to_string_lossy())).player_file_data_player.get(),
        Who::New { cloth, direction, armor } => {
            let p = player::new(g);
            p.skin_variant.set(*cloth);
            p.direction.set(*direction);
            for (k, id) in armor.iter().enumerate() {
                crate::given::item_set_defaults(g, &p.armor.get().at(k).get(), *id, Ref::default());
            }
            p
        }
    };
    let has_pet = !crate::state::bits_byte::get_item(g, &mut p.hide_misc.get(), 0) && !item::get_is_air(g, &p.misc_equips.get().at(0).get());
    on_stage(g, &p);
    p.dead.set(false);
    dress(g, &p);
    p.position.set(Vector2::zero());
    let (entity, side) = rows(g);
    Figure { entity, side, beard: i32::from(p.beard.get()), has_pet }
}

/// Answers until nobody has asked for a while. One that cannot be made is `None`.
pub fn serve(save_folder: &str, asked: &Receiver<Who>, made: &Sender<(Who, Option<Figure>)>) {
    let g = game_with_looks(save_folder);
    loop {
        match asked.recv_timeout(Duration::from_secs(20)) {
            Ok(who) => {
                let f = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| figure(&g, &who))).ok();
                if made.send((who, f)).is_err() {
                    return;
                }
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return,
        }
    }
}
