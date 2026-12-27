//! The Ember Staff: how its shots fly, and what its two buffs do. See rust/mods/api for what a mod can write.

use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use trs_mod::{add_light, make_dust, names, npc, play, player, projectile, random_below, sees, Npc, Number, Player, Projectile};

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
