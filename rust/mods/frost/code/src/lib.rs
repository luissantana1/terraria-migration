//! The Frost Test Kit: small pieces of code whose effect is seen at once. See rust/mods/api for what a mod can write.

use trs_mod::{
    add_light, announce, call_boss, make_dust, marked, names, npc, npcs_of, play, player, projectile, random_below, sees, talks, Npc, Number, Player, Projectile,
};

static SHARD: Number = Number::new(names::PROJECTILE, "shard");
static SNOWBALL: Number = Number::new(names::PROJECTILE, "SnowBallHostile");
static COSY: Number = Number::new(names::BUFF, "cosy");
static NUMB: Number = Number::new(names::BUFF, "numb");
static CORE: Number = Number::new(names::NPC, "core");
static FROSTY: Number = Number::new(names::NPC, "frosty");
static SNOWLING: Number = Number::new(names::NPC, "snowling");
static CHIME: Number = Number::new(names::SOUND, "Item27");
/// `DustID.Ice`.
const ICE: i32 = 67;
const BLUE: [i32; 3] = [130, 210, 255];

fn snow(at: (f32, f32), size: (i32, i32), how_many: i32, fast: i32) {
    for _ in 0..how_many {
        let one = || (random_below(2 * fast + 1) - fast) as f32 / 10.0;
        make_dust((at.0 - size.0 as f32 / 2.0, at.1 - size.1 as f32 / 2.0), size, ICE, (one(), one()), 1.1, true);
    }
}
fn towards(from: (f32, f32), to: (f32, f32), long: f32) -> (f32, f32) {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    let far = x.hypot(y).max(1.0);
    (x / far * long, y / far * long)
}

// ---- Weapons. A shard's AI0 is 1 for the small ones, which do not break again.

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn item_wand_shoot(p: i32, _x: f32, _y: f32, _speed_x: f32, _speed_y: f32, kind: i32, damage: i32, knock_back: f32) -> i32 {
    let to = Player(p).cursor();
    let from = (to.0 + (random_below(241) - 120) as f32, to.1 - 420.0);
    Projectile::new(p, from, towards(from, to, 13.0), kind, damage, knock_back, [1.0, 0.0]);
    0
}

#[no_mangle]
pub extern "C" fn projectile_shard_ai(p: i32) {
    let p = Projectile(p);
    let (x, y) = p.speed();
    p.set(projectile::ROTATION, y.atan2(x));
    add_light(p.centre(), [0.2, 0.5, 0.8]);
    if random_below(3) == 0 {
        snow(p.centre(), (8, 8), 1, 4);
    }
}
#[no_mangle]
pub extern "C" fn projectile_shard_hit_npc(p: i32, n: i32, damage: i32, knock_back: f32, _crit: i32) {
    let (p, n) = (Projectile(p), Npc(n));
    n.add_buff(NUMB.get(), 180);
    if p.get(projectile::AI0) != 0.0 {
        return;
    }
    let (x, y) = p.speed();
    let at = n.centre();
    for turn in [-0.6f32, 0.0, 0.6] {
        let (s, c) = turn.sin_cos();
        let way = (x * c - y * s, x * s + y * c);
        // From beyond the one it hit.
        let from = (at.0 + way.0 * 4.0, at.1 + way.1 * 4.0);
        Projectile::new(p.owner().0, from, way, SHARD.get(), damage / 2, knock_back, [1.0, 0.0]);
    }
}
#[no_mangle]
pub extern "C" fn projectile_shard_kill(p: i32) -> i32 {
    let at = Projectile(p).centre();
    snow(at, (12, 12), 8, 25);
    play(CHIME.get(), at, 0.35, 0.3);
    0
}
/// Everything but bosses goes at a little more than half its speed.
#[no_mangle]
pub extern "C" fn buff_numb_npc(n: i32, _slot: i32) {
    let n = Npc(n);
    if !n.is(npc::BOSS) {
        n.set(npc::SPEED_X, n.get(npc::SPEED_X) * 0.94);
    }
    if random_below(6) == 0 {
        snow(n.centre(), (n.whole(npc::WIDTH), n.whole(npc::HEIGHT)), 1, 5);
    }
}

// ---- Things to use and to wear

#[no_mangle]
pub extern "C" fn item_cocoa_use(p: i32) {
    Player(p).add_buff(COSY.get(), 20 * 60);
}
#[no_mangle]
pub extern "C" fn buff_cosy_player(p: i32, _slot: i32) {
    let p = Player(p);
    p.add(player::LIFE_REGEN, 20.0);
    add_light(p.centre(), [0.9, 0.7, 0.4]);
}
#[no_mangle]
pub extern "C" fn item_charm_equip(p: i32) {
    let p = Player(p);
    p.add(player::MOVE_SPEED, 0.6);
    p.add(player::JUMP_SPEED, 4.0);
    p.put(player::NO_FALL_DAMAGE, true);
}
#[no_mangle]
pub extern "C" fn tile_lamp_use(_: i32, x: i32, y: i32) -> i32 {
    let at = (x as f32 * 16.0 + 8.0, y as f32 * 16.0 + 8.0);
    snow(at, (16, 16), 25, 30);
    play(CHIME.get(), at, 0.8, 0.0);
    1
}

// ---- Frosty

#[no_mangle]
pub extern "C" fn item_whistle_can_use(_: i32) -> i32 {
    (npcs_of(FROSTY.get()) == 0) as i32
}
#[no_mangle]
pub extern "C" fn item_whistle_use(p: i32) {
    let p = Player(p);
    let (x, y) = p.centre();
    Npc::new((x + 48.0 * p.get(player::DIRECTION), y + 20.0), FROSTY.get(), [0.0; 4]);
    announce("Frosty is here. Talk to him.", BLUE);
}
#[no_mangle]
pub extern "C" fn npc_frosty_chat(_: i32) {
    if marked("core") != 0 {
        talks("You beat the Frost Core. The world remembers it, also after saving: that is what this tests.");
    }
}

// ---- The Frost Core

#[no_mangle]
pub extern "C" fn item_bell_can_use(_: i32) -> i32 {
    (npcs_of(CORE.get()) == 0) as i32
}
#[no_mangle]
pub extern "C" fn item_bell_use(p: i32) {
    call_boss(Player(p), CORE.get());
}
/// It floats over its target; every second and a half it throws three snowballs. AI0: its ticks.
#[no_mangle]
pub extern "C" fn npc_core_ai(n: i32) {
    let n = Npc(n);
    let target = n.target(true);
    let (at, to) = (n.centre(), target.centre());
    add_light(at, [0.3, 0.7, 1.0]);
    if target.is(player::DEAD) || !target.active() {
        n.add(npc::SPEED_Y, -0.2);
        if at.1 < 0.0 || (at.0 - to.0).hypot(at.1 - to.1) > 3000.0 {
            n.put(npc::ACTIVE, false);
        }
        return;
    }
    n.add(npc::AI0, 1.0);
    let ticks = n.whole(npc::AI0);
    let (x, y) = n.speed();
    let side = (ticks as f32 / 70.0).sin() * 260.0;
    let want = towards(at, (to.0 + side, to.1 - 210.0), 6.0);
    n.set_speed((x * 0.95 + want.0 * 0.05, y * 0.95 + want.1 * 0.05));
    if ticks % 90 == 0 && sees(at, to) {
        for turn in [-0.25f32, 0.0, 0.25] {
            let ((x, y), (s, c)) = (towards(at, to, 7.0), turn.sin_cos());
            n.shoot(at, (x * c - y * s, x * s + y * c), SNOWBALL.get(), 6, 0.0, [0.0; 2]);
        }
    }
    n.put(npc::NET_UPDATE, ticks % 30 == 0);
}
#[no_mangle]
pub extern "C" fn npc_core_hit(n: i32, _direction: i32, _damage: i32) {
    let n = Npc(n);
    snow(n.centre(), (60, 60), if n.whole(npc::LIFE) <= 0 { 100 } else { 4 }, 50);
}
#[no_mangle]
pub extern "C" fn npc_core_kill(n: i32) -> i32 {
    announce("The Frost Core melts. Talk to Frosty again.", BLUE);
    let (x, y) = Npc(n).centre();
    for k in [-1.0, 1.0] {
        Npc::new((x + k * 40.0, y), SNOWLING.get(), [0.0; 4]);
    }
    1
}
#[no_mangle]
pub extern "C" fn npc_snowling_hit(n: i32, _direction: i32, _damage: i32) {
    let n = Npc(n);
    snow(n.centre(), (28, 22), if n.whole(npc::LIFE) <= 0 { 20 } else { 4 }, 25);
}
