//! The characters as the menu shows them (`UICharacter`): what each wears, as the rows the client draws a player from. The client asks from a
//! thread of its own; the game that answers is started for it and has no world.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use crate::files::{CharacterRow, NewCharacter};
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

pub enum Asked {
    Figure(Who),
    /// Makes this character and his file. A game that is there already does it at once; one of its own would have to start first.
    Character(Box<NewCharacter>, Sender<Result<CharacterRow, String>>),
    /// Somebody may ask soon.
    Stay,
}

/// Without a question for this long the game goes home.
pub const PATIENCE: Duration = Duration::from_secs(20);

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
pub fn serve(save_folder: &str, asked: &Receiver<Asked>, made: &Sender<(Who, Option<Figure>)>) {
    let g = game_with_looks(save_folder);
    loop {
        match asked.recv_timeout(PATIENCE) {
            Ok(Asked::Stay) => {}
            Ok(Asked::Character(new, tell)) => {
                let r = crate::files::told(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::files::finish_character(&g, &new))));
                let failed = r.is_err();
                let _ = tell.send(r);
                // What it stopped in the middle of is unknown: the next question gets a new game.
                if failed {
                    return;
                }
            }
            Ok(Asked::Figure(who)) => {
                let f = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| figure(&g, &who))).ok();
                if made.send((who, f)).is_err() {
                    return;
                }
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{new_character, NewItem, Place};
    use std::sync::mpsc::channel;

    /// A game that has shown figures writes the same file as one started for it, apart from the time of the save.
    #[test]
    fn a_game_that_shows_figures_makes_the_same_character() {
        let base = std::env::temp_dir().join(format!("trs_game-figures-{}", std::process::id()));
        let (one, two) = (base.join("one"), base.join("two"));
        let item = |place, slot, item| NewItem { place, slot, item, random_prefix: false, stack: None };
        let new = NewCharacter {
            name: "Ann".into(),
            difficulty: 3,
            hair: 5,
            skin_variant: 4,
            voice_variant: 1,
            voice_pitch_offset: 0.25,
            colors: [[1, 2, 3, 255]; 7],
            life_and_mana: Some((120, 40)),
            items: vec![item(Place::Inventory, 0, 4), item(Place::Inventory, 1, 3509), item(Place::Armor, 3, 4978)],
            buff: Some((216, 3600)),
        };
        let ((ask, asked), (tell, made)) = (channel(), channel());
        let folder = one.to_str().unwrap().to_string();
        let t = std::thread::Builder::new().stack_size(1 << 28).spawn(move || serve(&folder, &asked, &tell)).unwrap();
        for armor in [[0; 3], [92, 83, 79]] {
            ask.send(Asked::Figure(Who::New { cloth: 2, direction: -1, armor })).unwrap();
            assert!(made.recv().unwrap().1.is_some());
        }
        ask.send(Asked::Stay).unwrap();
        let (answer, row) = channel();
        ask.send(Asked::Character(Box::new(new.clone()), answer)).unwrap();
        let there = row.recv().unwrap().unwrap();
        // He can be looked at right after.
        ask.send(Asked::Figure(Who::Saved(there.path.clone().into(), there.last_played))).unwrap();
        assert!(made.recv().unwrap().1.is_some());
        drop(ask);
        t.join().unwrap();
        let own = new_character(&two, &new).unwrap();
        assert_eq!((&there.name, &there.file_name, there.life_max, there.mana_max), (&own.name, &own.file_name, own.life_max, own.mana_max));
        let [a, b] = [&there, &own].map(|r| crate::files::plain(std::path::Path::new(&r.path)));
        let differ: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
        assert_eq!(a.len(), b.len());
        assert!(differ.last().zip(differ.first()).is_none_or(|(l, f)| l - f < 8), "only the time of the save: {differ:?}");
        std::fs::remove_dir_all(base).unwrap();
    }
}
