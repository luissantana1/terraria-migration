//! The Ember Staff: how its shots fly, and what its two buffs do. The Cinder, the Furnace Heart and the Stoker. A Demon Eye that thinks. See rust/mods/api for what a mod can write.

use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use trs_mod::{
    add_light, announce, call_boss, make_dust, marked, names, npc, npcs_of, of_world, play, player, projectile, random_below, sees, set_marked, talks, world, Npc, Number, Player, Projectile,
};

static EMBERS: Number = Number::new(names::BUFF, "embers");
static WARMTH: Number = Number::new(names::BUFF, "warmth");
static BURST: Number = Number::new(names::SOUND, "Item14");
/// `DustID.Torch`.
const SPARK: i32 = 6;

#[no_mangle]
pub extern "C" fn item_ember_staff_hold(p: i32) {
    // A buff with a few ticks left goes on as long as the staff is held.
    Player(p).add_buff(WARMTH.get(), 30);
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn item_ember_staff_shoot(p: i32, x: f32, y: f32, speed_x: f32, speed_y: f32, kind: i32, damage: i32, knock_back: f32) -> i32 {
    static SHOTS: AtomicI32 = AtomicI32::new(0);
    if SHOTS.fetch_add(1, Relaxed) % 3 == 2 {
        for turn in [-0.2f32, 0.2] {
            let (s, c) = turn.sin_cos();
            Projectile::new(p, (x, y), (speed_x * c - speed_y * s, speed_x * s + speed_y * c), kind, damage, knock_back, [0.0; 2]);
        }
    }
    1
}

fn near(p: Projectile) -> Option<Npc> {
    let from = p.centre();
    let far = |n: &Npc| {
        let c = n.centre();
        (c.0 - from.0).hypot(c.1 - from.1)
    };
    let enemy = |n: &Npc| n.active() && !n.is(npc::FRIENDLY) && n.whole(npc::LIFE_MAX) > 5 && n.whole(npc::DAMAGE) > 0;
    (0..Npc::SLOTS).map(Npc).filter(enemy).filter(|n| far(n) < 400.0 && sees(from, n.centre())).min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// In the place of the arrow's: it turns to the next enemy, and falls a little without one.
#[no_mangle]
pub extern "C" fn projectile_ember_bolt_ai(p: i32) {
    let p = Projectile(p);
    let (at, (mut x, mut y)) = (p.centre(), p.speed());
    match near(p) {
        Some(n) => {
            let to = n.centre();
            let (dx, dy) = (to.0 - at.0, to.1 - at.1);
            let long = dx.hypot(dy).max(1.0);
            (x, y) = (x * 0.93 + dx / long * 9.0 * 0.07, y * 0.93 + dy / long * 9.0 * 0.07);
        }
        None => y += 0.06,
    }
    p.set_speed((x, y));
    p.set(projectile::ROTATION, y.atan2(x));
    add_light(at, [0.9, 0.45, 0.12]);
    if random_below(2) == 0 {
        make_dust((p.get(projectile::X), p.get(projectile::Y)), (14, 14), SPARK, (-x * 0.2, -y * 0.2), 1.1, true);
    }
}

/// It jumps off three times. `x`, `y`: its speed before the wall stopped it.
#[no_mangle]
pub extern "C" fn projectile_ember_bolt_collide(p: i32, x: f32, y: f32) -> i32 {
    let p = Projectile(p);
    p.add(projectile::AI0, 1.0);
    if p.get(projectile::AI0) > 3.0 {
        return 1;
    }
    let now = p.speed();
    p.set_speed((if now.0 != x { -x * 0.8 } else { now.0 }, if now.1 != y { -y * 0.8 } else { now.1 }));
    0
}

#[no_mangle]
pub extern "C" fn projectile_ember_bolt_hit_npc(_: i32, n: i32, _damage: i32, _knock_back: f32, _crit: i32) {
    Npc(n).add_buff(EMBERS.get(), 180);
}

#[no_mangle]
pub extern "C" fn projectile_ember_bolt_kill(p: i32) -> i32 {
    let p = Projectile(p);
    let at = (p.get(projectile::X), p.get(projectile::Y));
    for _ in 0..12 {
        make_dust(at, (14, 14), SPARK, ((random_below(61) - 30) as f32 / 10.0, (random_below(61) - 30) as f32 / 10.0), 1.4, true);
    }
    play(BURST.get(), p.centre(), 0.4, 0.5);
    0
}

#[no_mangle]
pub extern "C" fn buff_embers_npc(n: i32, _slot: i32) {
    let n = Npc(n);
    n.add(npc::LIFE_REGEN, -24.0);
    if random_below(3) == 0 {
        make_dust((n.get(npc::X), n.get(npc::Y)), (n.whole(npc::WIDTH), n.whole(npc::HEIGHT)), SPARK, (0.0, -1.5), 1.3, true);
    }
}

#[no_mangle]
pub extern "C" fn buff_warmth_player(p: i32, _slot: i32) {
    Player(p).add(player::LIFE_REGEN, 4.0);
}

// ---- NPCs (14c-2)

static HEART: Number = Number::new(names::NPC, "furnace_heart");
static CINDER: Number = Number::new(names::NPC, "cinder");
static FIREBALL: Number = Number::new(names::PROJECTILE, "Fireball");

fn sparks(n: Npc, how_many: i32, fast: i32) {
    for _ in 0..how_many {
        let speed = ((random_below(2 * fast + 1) - fast) as f32 / 10.0, (random_below(2 * fast + 1) - fast) as f32 / 10.0);
        make_dust((n.get(npc::X), n.get(npc::Y)), (n.whole(npc::WIDTH), n.whole(npc::HEIGHT)), SPARK, speed, 1.3, true);
    }
}
/// The way from one place to another, `long` long.
fn towards(from: (f32, f32), to: (f32, f32), long: f32) -> (f32, f32) {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    let far = x.hypot(y).max(1.0);
    (x / far * long, y / far * long)
}

/// It hops like a slime, and glows.
#[no_mangle]
pub extern "C" fn npc_cinder_post_ai(n: i32) {
    add_light(Npc(n).centre(), [0.7, 0.3, 0.08]);
}
#[no_mangle]
pub extern "C" fn npc_cinder_hit(n: i32, _direction: i32, _damage: i32) {
    let n = Npc(n);
    sparks(n, if n.whole(npc::LIFE) <= 0 { 25 } else { 4 }, 30);
}
#[no_mangle]
pub extern "C" fn npc_cinder_hit_player(_: i32, p: i32) {
    // `BuffID.OnFire`.
    Player(p).add_buff(24, 120);
}

/// A bell that rings while the Heart is there does nothing.
#[no_mangle]
pub extern "C" fn item_heart_bell_can_use(_: i32) -> i32 {
    (npcs_of(HEART.get()) == 0) as i32
}
#[no_mangle]
pub extern "C" fn item_heart_bell_use(p: i32) {
    call_boss(Player(p), HEART.get());
}

/// It floats over its target and spits fire; below half its life it also throws itself at him. AI0: ticks of what it does now. AI1: 1 while it dives.
#[no_mangle]
pub extern "C" fn npc_furnace_heart_ai(n: i32) {
    let n = Npc(n);
    let target = n.target(true);
    let (at, to) = (n.centre(), target.centre());
    add_light(at, [1.0, 0.5, 0.15]);
    if target.is(player::DEAD) || !target.active() {
        n.add(npc::SPEED_Y, -0.2);
        if at.1 < 0.0 || (at.0 - to.0).hypot(at.1 - to.1) > 3000.0 {
            n.put(npc::ACTIVE, false);
        }
        return;
    }
    let angry = n.get(npc::LIFE) < n.get(npc::LIFE_MAX) * 0.5;
    n.add(npc::AI0, 1.0);
    let ticks = n.whole(npc::AI0);
    if n.whole(npc::AI1) == 1 {
        sparks(n, 1, 10);
        if ticks > 50 {
            (n.set(npc::AI1, 0.0), n.set(npc::AI0, 0.0));
        }
        return;
    }
    let (x, y) = n.speed();
    let want = towards(at, (to.0, to.1 - 230.0), if angry { 8.0 } else { 6.0 });
    n.set_speed((x * 0.96 + want.0 * 0.04, y * 0.96 + want.1 * 0.04));
    if ticks % if angry { 40 } else { 65 } == 0 && sees(at, to) {
        n.shoot(at, towards(at, to, 7.0), FIREBALL.get(), 9, 0.0, [0.0; 2]);
    }
    if angry && ticks >= 200 {
        n.set_speed(towards(at, to, 13.0));
        (n.set(npc::AI1, 1.0), n.set(npc::AI0, 0.0));
    }
    n.put(npc::NET_UPDATE, ticks % 30 == 0);
}
#[no_mangle]
pub extern "C" fn npc_furnace_heart_hit(n: i32, _direction: i32, _damage: i32) {
    let n = Npc(n);
    sparks(n, if n.whole(npc::LIFE) <= 0 { 120 } else { 3 }, 60);
}
#[no_mangle]
pub extern "C" fn npc_furnace_heart_kill(n: i32) -> i32 {
    // The mark of its name is set by the game right after this: 0 is the first time.
    if marked("furnace_heart") == 0 {
        announce("The nights will be full of cinders. Somebody will like that.", [255, 150, 60]);
    }
    for k in 0..3 {
        let (x, y) = Npc(n).centre();
        Npc::new((x + (k - 1) as f32 * 40.0, y), CINDER.get(), [0.0; 4]);
    }
    1
}

/// Now and then he has something else to say than what npcs.toml lists.
#[no_mangle]
pub extern "C" fn npc_stoker_chat(n: i32) {
    if of_world(world::DAY) == 0.0 && random_below(2) == 0 {
        let friends = npcs_of(CINDER.get());
        talks(&format!("Listen. {friends} of them are out there tonight. I am sure they mean well."));
    }
    let _ = n;
}

/// An event of its own: once in a world, on the first night after the Heart, cinders fall from the sky.
#[no_mangle]
pub extern "C" fn world_tick() {
    TICKS.fetch_add(1, Relaxed);
    let night = of_world(world::DAY) == 0.0;
    match (marked("cinder_rain"), night) {
        (0, true) if marked("furnace_heart") != 0 && of_world(world::TIME) < 600.0 => {
            set_marked("cinder_rain", 1);
            announce("It is raining cinders!", [255, 150, 60]);
        }
        (1, true) if npcs_of(CINDER.get()) < 12 && random_below(90) == 0 => {
            let p = Player(0);
            if p.active() {
                let (x, y) = p.centre();
                Npc::new((x + (random_below(1200) - 600) as f32, y - 500.0), CINDER.get(), [0.0; 4]);
            }
        }
        (1, false) => set_marked("cinder_rain", 2),
        _ => {}
    }
}

/// One of vanilla's with code in the place of its own: the Demon Eye keeps its distance and comes only when nobody looks.
#[no_mangle]
pub extern "C" fn npc_DemonEye_ai(n: i32) {
    let n = Npc(n);
    let p = n.target(true);
    let (at, to) = (n.centre(), p.centre());
    n.put(npc::NO_GRAVITY, true);
    let watched = (at.0 > to.0) == (p.whole(player::DIRECTION) > 0);
    let day = of_world(world::DAY) != 0.0;
    let side = if at.0 > to.0 { 220.0 } else { -220.0 };
    let want = if day { (0.0, -5.0) } else if watched { towards(at, (to.0 + side, to.1 - 90.0), 2.5) } else { towards(at, to, 5.0) };
    let (x, y) = n.speed();
    let (x, y) = (x * 0.95 + want.0 * 0.05, y * 0.95 + want.1 * 0.05);
    n.set_speed((x, y));
    // Its picture looks along its way, turned over when that is to the left (as `AI_002_FloatingEye` does).
    n.put(npc::SPRITE_DIRECTION, if x > 0.0 { 1 } else { -1 });
    n.set(npc::ROTATION, if x > 0.0 { y.atan2(x) } else { y.atan2(x) + core::f32::consts::PI });
}

/// The Ember Anvil warms who touches it.
#[no_mangle]
pub extern "C" fn tile_ember_anvil_use(p: i32, _: i32, _: i32) -> i32 {
    Player(p).add_buff(WARMTH.get(), 600);
    1
}

/// The whole ember set: light, and sparks from the feet of who runs.
#[no_mangle]
pub extern "C" fn set_ember_equip(p: i32) {
    let p = Player(p);
    let (x, y) = p.centre();
    add_light((x, y), [0.6, 0.28, 0.08]);
    if p.speed().0.abs() > 2.0 && random_below(4) == 0 {
        make_dust((p.get(player::X), y + 14.0), (p.whole(player::WIDTH), 8), 6, (0.0, -1.0), 1.3, true);
    }
    WORN[p.0 as usize].store(TICKS.load(Relaxed), Relaxed);
}
/// The ticks of the world, and the last one in which each player wore the set.
static TICKS: AtomicI32 = AtomicI32::new(10);
static WORN: [AtomicI32; 256] = [const { AtomicI32::new(0) }; 256];

/// Every fifth blow does nothing. The count is kept with the character.
#[no_mangle]
pub extern "C" fn player_hurt(p: i32, damage: i32, _direction: i32) -> i32 {
    if TICKS.load(Relaxed) - WORN[p as usize].load(Relaxed) > 1 {
        return damage;
    }
    let p = Player(p);
    let blows = p.value("blows") + 1;
    p.set_value("blows", blows % 5);
    if blows < 5 {
        return damage;
    }
    let (x, y) = p.centre();
    make_dust((x - 16.0, y - 24.0), (32, 48), 31, (0.0, -1.5), 1.6, true);
    0
}
