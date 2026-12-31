//! Plan 84, stage 2: what mods change at a blow, on a creature and on a player.

use super::hooks::{Hit, Item, Npc, Of, Player};
use crate::game::Game;
use crate::state::player_death_reason;
use trs_worldgen::rt::Ref;

pub(super) fn settle(g: &Game, n: &Npc, projectile: i32, player: i32, damage: i32) -> i32 {
    let all = g.mods.who(Of::Player, 0);
    let damage = all.iter().fold(damage, |d, m| m.struck(g, n, projectile, player, d));
    let mut hit = g.mods.hit.get();
    hit.settled = !all.is_empty();
    g.mods.hit.set(hit);
    damage
}
/// Something in a player's hand hits.
pub fn item_modify_hit(g: &Game, p: Player, n: Npc, damage: i32, knock_back: f32, direction: i32, crit: bool) -> i32 {
    g.mods.hit.set(Hit { knock_back, direction, crit, settled: false });
    settle(g, &n, -1, p.who_am_i.get(), damage)
}
/// Every strike comes by here; one that nobody was asked about is by nobody: a trap, a debuff, an ability.
pub fn modify_strike(g: &Game, n: Npc, damage: i32, knock_back: f32, direction: i32, crit: bool, from_net: bool, owner: i32) -> i32 {
    let settled = g.mods.hit.get().settled;
    g.mods.hit.set(Hit { knock_back, direction, crit, settled: false });
    // 9999 by nobody is how vanilla removes a creature.
    if settled || from_net || (damage >= 9999 && owner == 255) || !n.active.get() || n.life.get() <= 0 {
        return damage;
    }
    let damage = settle(g, &n, -1, -1, damage);
    g.mods.hit.set(Hit { settled: false, ..g.mods.hit.get() });
    damage
}

fn here(g: &Game, p: &Player) -> bool {
    !g.mods.who(Of::Player, 0).is_empty() && p.who_am_i.get() == g.main.my_player.get()
}
/// `i32::MIN`: he is not hurt.
pub fn player_blow(g: &Game, p: Player, by: Ref<player_death_reason::Object>, damage: i32, direction: i32, cooldown: i32, quiet: bool, dodgeable: bool) -> i32 {
    if quiet || !here(g, &p) {
        return damage;
    }
    let (npc, projectile) = if by.is_null() { (-1, -1) } else { (by.source_npc_index.get(), by.source_projectile_local_index.get()) };
    let all = g.mods.who(Of::Player, 0);
    all.iter().try_fold(damage, |d, m| m.hurts(g, &p, npc, projectile, d, direction, cooldown, dodgeable)).unwrap_or(i32::MIN)
}
pub fn player_dodges(g: &Game, p: Player, damage: i32, direction: i32) -> bool {
    here(g, &p) && g.mods.who(Of::Player, 0).iter().any(|m| m.dodges(g, &p, damage, direction))
}
pub fn player_was_hurt(g: &Game, p: Player, damage: f64, direction: i32, cooldown: i32, after: bool) {
    if here(g, &p) {
        g.mods.who(Of::Player, 0).iter().for_each(|m| m.was_hurt(g, &p, damage as i32, direction, cooldown, after));
    }
}
pub fn player_died(g: &Game, p: Player) {
    g.mods.who(Of::Player, 0).iter().for_each(|m| m.player_died(g, &p));
}

pub(super) fn place(p: &Player, i: &Item) -> i32 {
    let all = p.inventory.get();
    (0..59).find(|n| all.at(*n).get().same(i)).map_or(-1, |n| n as i32)
}
pub fn weapon_damage(g: &Game, p: &Player, i: &Item, damage: f32) -> f32 {
    let all = g.mods.who(Of::Player, 0);
    if all.is_empty() || i.damage.get() <= 0 {
        return damage;
    }
    let at = place(p, i);
    all.iter().fold(damage, |d, m| m.weapon_damage(g, p, at, d)).max(0.0)
}
pub fn weapon_crit(g: &Game, p: &Player, i: &Item, crit: i32) -> i32 {
    let all = g.mods.who(Of::Player, 0);
    if all.is_empty() || i.damage.get() <= 0 {
        return crit;
    }
    let at = place(p, i);
    all.iter().fold(crit as f32, |c, m| m.weapon_crit(g, p, at, c)) as i32
}
