//! The module of `trs_game/tests/mods_wasm.rs`: one hook of each kind that leaves a trace, and what can go wrong.

use trs_mod::{marked, names, npc, npcs_of, number_of, of_world, player, projectile, put_tile, put_wall, set_marked, talks, tile_at, world, Npc, Player, Projectile};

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

/// Broken.
#[no_mangle]
pub extern "C" fn npc_BlueSlime_ai(_: i32) {
    panic!("broken");
}
/// Throws itself, asks for one that no list has, both with much on its stack, or becomes another kind.
#[no_mangle]
pub extern "C" fn npc_Skeleton_ai(n: i32) {
    let n = Npc(n);
    let much = std::hint::black_box([n.0; 20_000]);
    match n.get(npc::LOCAL0) as i32 {
        1 => trs_mod::throw("Exception"),
        2 => Npc(much[0] - much[1] - 1).put(npc::LIFE, 1),
        3 => n.put(npc::KIND, 3),
        _ => n.add(npc::LOCAL1, 1.0),
    }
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

/// Each leaves a trace in `localAI`; its own number is seen everywhere.
fn beast(n: i32) -> Npc {
    let n = Npc(n);
    if n.kind() != number_of(names::NPC, "beast") {
        n.set(npc::LOCAL0, -1000.0);
    }
    n
}
#[no_mangle]
pub extern "C" fn npc_beast_ai(n: i32) {
    beast(n).add(npc::LOCAL0, 1.0);
}
#[no_mangle]
pub extern "C" fn npc_beast_hit(n: i32, direction: i32, damage: i32) {
    beast(n).add(npc::LOCAL1, (direction * damage) as f32);
}
#[no_mangle]
pub extern "C" fn npc_beast_hit_player(n: i32, p: i32) {
    beast(n);
    Player(p).put(player::MANA, 3);
}
/// Another comes out of it, which is hit at once: the game calls this module while it waits.
#[no_mangle]
pub extern "C" fn npc_beast_kill(n: i32) -> i32 {
    let n = beast(n);
    let next = Npc::new(n.centre(), n.kind(), [0.0; 4]);
    next.hurt(Player(0), 10, 0.0, 1, false);
    set_marked("left", npcs_of(n.kind()));
    (marked("test:quiet") == 0) as i32
}
#[no_mangle]
pub extern "C" fn npc_beast_spawn_chance(_: i32, x: i32, _: i32) -> f32 {
    (x > 100) as i32 as f32
}
#[no_mangle]
pub extern "C" fn npc_friend_can_arrive() -> i32 {
    (marked("left") > 0) as i32
}
#[no_mangle]
pub extern "C" fn npc_friend_chat(_: i32) {
    if of_world(world::HARD_MODE) != 0.0 {
        talks("It is hard now");
    }
}
#[no_mangle]
pub extern "C" fn world_tick() {
    set_marked("ticks", marked("ticks") + 1);
}

/// 14c-3a: what happens to the tiles is counted.
#[no_mangle]
pub extern "C" fn tile_bench_break(x: i32, y: i32) {
    set_marked("benches", marked("benches") + 1);
    set_marked("bench_at", x * 10_000 + y);
}
#[no_mangle]
pub extern "C" fn tile_bench_use(_: i32, x: i32, y: i32) -> i32 {
    (tile_at(x, y) == number_of(names::TILE, "bench")) as i32
}
#[no_mangle]
pub extern "C" fn tile_rock_tick(x: i32, y: i32) {
    put_tile(x, y - 1, number_of(names::TILE, "rock"));
    put_wall(x, y - 1, number_of(names::WALL, "bricks"));
}
#[no_mangle]
pub extern "C" fn tile_Dirt_break(_: i32, _: i32) {
    set_marked("dirt", marked("dirt") + 1);
}

/// 14c-3b: what is worn, and the one who wears it.
#[no_mangle]
pub extern "C" fn item_hat_equip(p: i32) {
    Player(p).add(player::MINIONS_MAX, 1.0);
}
#[no_mangle]
pub extern "C" fn set_suit_equip(p: i32) {
    Player(p).add_class(number_of(names::CLASS, "fire"), 0.5, 7);
}
#[no_mangle]
pub extern "C" fn player_tick(p: i32) {
    let p = Player(p);
    p.set_value("ticks", p.value("ticks") + 1);
}
/// Half of it; nothing of 1.
#[no_mangle]
pub extern "C" fn player_hurt(p: i32, damage: i32, direction: i32) -> i32 {
    Player(p).set_value("from", direction);
    damage / 2
}
/// Once.
#[no_mangle]
pub extern "C" fn player_die(p: i32) -> i32 {
    let p = Player(p);
    let dies = p.value("saved");
    p.set_value("saved", 1);
    dies
}
