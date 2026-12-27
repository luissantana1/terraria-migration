//! The module of `trs_game/tests/mods_wasm.rs`: one hook of each kind that leaves a trace, and what can go wrong.

use trs_mod::{names, npc, number_of, player, projectile, Npc, Player, Projectile};

const HITS: i32 = projectile::LOCAL0;

#[no_mangle]
pub extern "C" fn item_blade_can_use(p: i32) -> i32 {
    (Player(p).whole(player::MANA) != 13) as i32
}
#[no_mangle]
pub extern "C" fn item_blade_use(p: i32) {
    Player(p).put(player::MANA, 7);
}
#[no_mangle]
pub extern "C" fn item_blade_shoot(p: i32, x: f32, y: f32, speed_x: f32, speed_y: f32, kind: i32, damage: i32, knock_back: f32) -> i32 {
    Projectile::new(p, (x, y), (speed_x, speed_y), number_of(names::PROJECTILE, "bolt"), damage * 2, knock_back, [kind as f32, 0.0]);
    0
}

/// Its own number is seen by its own code, whatever vanilla's sees.
#[no_mangle]
pub extern "C" fn projectile_bolt_post_ai(p: i32) {
    let p = Projectile(p);
    p.set(projectile::LOCAL1, (p.kind() == number_of(names::PROJECTILE, "test:bolt")) as i32 as f32);
}
#[no_mangle]
pub extern "C" fn projectile_bolt_collide(_: i32, x: f32, _: f32) -> i32 {
    (x > 5.0) as i32
}
/// The end of one makes another end, whose end is this function again.
#[no_mangle]
pub extern "C" fn projectile_bolt_kill(p: i32) -> i32 {
    let p = Projectile(p);
    p.add(HITS, 1.0);
    let next = Projectile(p.0 + 1);
    if next.active() && next.kind() == p.kind() {
        next.kill();
        p.add(HITS, 100.0 * next.get(HITS));
    }
    0
}
#[no_mangle]
pub extern "C" fn buff_glow_player(p: i32, slot: i32) {
    Player(p).put(player::LIFE_REGEN, 40 + slot);
}
#[no_mangle]
pub extern "C" fn buff_glow_npc(n: i32, _: i32) {
    Npc(n).put(npc::LIFE_REGEN, -8);
}

/// Broken: there is no such NPC.
#[no_mangle]
pub extern "C" fn npc_BlueSlime_ai(_: i32) {
    Npc(5000).put(npc::LIFE, 1);
}
/// Stuck.
#[no_mangle]
pub extern "C" fn npc_Zombie_ai(n: i32) {
    while Npc(n).active() {}
}
#[no_mangle]
pub extern "C" fn npc_all_post_ai(n: i32) {
    Npc(n).add(npc::AI3, 1.0);
}
