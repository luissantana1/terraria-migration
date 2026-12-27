//! The NPCs in the bestiary (`GameContent/Bestiary/UnlockableNPCEntryIcon.cs`): the game's own, made and moved by a game that runs aside, handed over
//! as the snapshot's rows. Left: the anchor of what hangs on a vine or a chain (`AdjustSpecialSpawnRulesForVisuals`, `SpecialSpawningRules`).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use crate::figures::{bytes, game_with_looks};
use crate::game::Game;
use crate::state::*;
use trs_worldgen::rt::Arr;
use trs_worldgen::vals::Vector2;

/// The net id of an NPC, and whether it is for the large picture beside the list.
pub type Asked = (i32, bool);

/// How many ticks of its movement are played; a pointer that stays longer sees them again.
pub const TICKS: usize = 120;

#[derive(Clone, Debug)]
pub struct Dummy {
    /// `noGravity`: it hangs in the middle of its box, else it stands 8 pixels above the bottom.
    pub hangs: bool,
    pub offset: [f32; 2],
    pub scale: f32,
    /// `CustomTexturePath`: a picture in its place.
    pub picture: Option<String>,
    /// The NPC at (0, 0): first as it stands still, then tick by tick while the pointer is on it. One row when it never moves.
    pub rows: Vec<Vec<u8>>,
}

fn dummy(g: &Game, (net_id, portrait): Asked) -> Dummy {
    let n = npc::new(g);
    n.is_a_bestiary_icon_dummy.set(true);
    npc::set_defaults(g, &n, net_id, npc_spawn_params::Struct::default());
    let offsets = g.npcid_sets.npc_bestiary_draw_offset.get();
    // A picture with frames of its own is not laid out as vanilla's, which the offsets are for.
    let own = terraria_rs::item::modded::npc(net_id).is_some_and(|m| m.frames > 0);
    let net_id = crate::mods::npc_like_kind(g, net_id);
    let look = (!own && offsets.contains_key(&net_id)).then(|| offsets.get(&net_id));
    let (mut offset, mut picture, mut speed, mut fixed) = ([0.0; 2], None, 0.0, None);
    n.direction.set(-1);
    n.sprite_direction.set(-1);
    if let Some(d) = look {
        n.rotation.set(d.rotation);
        n.scale.set(d.portrait_scale.filter(|_| portrait).unwrap_or(d.scale));
        offset = [d.position.x, d.position.y];
        if portrait {
            offset = [d.portrait_position_x_override.unwrap_or(offset[0]), d.portrait_position_y_override.unwrap_or(offset[1])];
        }
        let direction = d.direction.unwrap_or(-1);
        n.direction.set(direction);
        n.sprite_direction.set(d.sprite_direction.unwrap_or(direction));
        n.wet.set(d.is_wet);
        (speed, fixed) = (d.velocity, d.frame);
        picture = d.custom_texture_path.0.as_deref().map(str::to_owned);
    }
    let special = |first: bool| match net_id {
        244 => npc::ai_001_set_rainbow_slime_color(g, &n),
        356 => n.ai.get().at(2).set(1.0),
        330 | 372 | 586 | 587 | 619 | 620 => n.alpha.set(0),
        299 | 538 | 539 | 639..=645 if portrait && n.frame.get().y == 0 && !first => {
            let mut f = n.frame.get();
            f.y = f.height.max(1);
            n.frame.set(f);
        }
        636 => {
            n.alpha.set(0);
            let all = n.local_ai.get();
            let l = all.at(0);
            l.set(if l.get() + 1.0 >= 44.0 { 0.0 } else { l.get() + 1.0 });
        }
        656 => n.town_npc_variation_index.set(1),
        670 => n.town_npc_variation_index.set(0),
        _ => {}
    };
    n.position.set(Vector2::zero());
    let mut rows = Vec::new();
    let moves = fixed.is_none();
    for k in 0..if moves { TICKS } else { 1 } {
        special(k == 0);
        n.velocity.set(Vector2 { x: n.direction.get() as f32 * speed, y: 0.0 });
        crate::mods::enter_npc(g, n.clone(), true);
        npc::find_frame(g, &n);
        crate::mods::leave_npc(g, n.clone());
        if let Some(row) = fixed {
            let mut f = n.frame.get();
            f.y = f.height.max(1) * row;
            n.frame.set(f);
        }
        let all = g.main.npc.get();
        let slot = all.at(0);
        let was = slot.get();
        slot.set(n.clone());
        let e = host_write::npc_row(g, 0, false, Arr::new(4), Arr::new(4));
        slot.set(was);
        (e.index.set(0), e.prev_x.set(e.x.get()), e.prev_y.set(e.y.get()));
        rows.push(bytes(|b| host_write_entity_snap::write(g, &e, b)));
    }
    Dummy { hangs: n.no_gravity.get(), offset, scale: n.scale.get(), picture, rows }
}

/// Answers until nobody has asked for a while. One that cannot be made is `None`.
pub fn serve(save_folder: &str, asked: &Receiver<Asked>, made: &Sender<(Asked, Option<Dummy>)>) {
    let g = game_with_looks(save_folder);
    while let Ok(who) = asked.recv_timeout(Duration::from_secs(20)) {
        let d = catch_unwind(AssertUnwindSafe(|| dummy(&g, who))).ok();
        if made.send((who, d)).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything the bestiary shows stays inside its sheet; `--nocapture` lists what it was given.
    #[test]
    fn a_dummy_stands_on_a_row_of_its_sheet() {
        std::thread::Builder::new()
            .stack_size(1 << 28)
            .spawn(|| {
                let g = game_with_looks(&std::env::temp_dir().join("trs-dummies").to_string_lossy());
                for id in [22, 551, 552, 555, 558, 561, 564, 568, 570, 572, 574, 576] {
                    let d = dummy(&g, (id, false));
                    let n = npc::new(&g);
                    n.is_a_bestiary_icon_dummy.set(true);
                    npc::set_defaults(&g, &n, id, npc_spawn_params::Struct::default());
                    let first = n.frame.get();
                    npc::find_frame(&g, &n);
                    let f = n.frame.get();
                    println!("{id}: {} rows, alpha {}, first {},{} then {},{} {}x{}", d.rows.len(), n.alpha.get(), first.y, first.height, f.x, f.y, f.width, f.height);
                    assert!(f.y >= 0 && d.rows.iter().all(|r| !r.is_empty()));
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
