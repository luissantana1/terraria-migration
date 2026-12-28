//! Plan 82, 14c-1: what a mod reaches of the game, by numbers (`rust/mods/api/src/numbers.rs`, which both sides read). Asked by mods in WASM; a baked one
//! has the game itself.

use crate::effects;
use crate::entity::Entity;
use crate::game::Game;
use crate::state::*;
use trs_worldgen::rt::{Ref, Str};
use trs_worldgen::vals::{Color, Vector2};

#[path = "../../../../mods/api/src/numbers.rs"]
#[macro_use]
pub mod numbers;
use numbers::what;

fn at(x: f32, y: f32) -> Vector2 {
    Vector2::new_f32_f32(x, y)
}

fn slot<T: 'static>(all: trs_worldgen::rt::Arr<Ref<T>>, i: i32, most: i32, name: &str) -> Result<Ref<T>, String> {
    if (0..most.min(all.len())).contains(&i) { Ok(all.at(i as usize).get()) } else { Err(format!("there is no {name} {i}")) }
}
pub fn a_projectile(g: &Game, i: i32) -> Result<Ref<projectile::Object>, String> {
    slot(g.main.projectile.get(), i, 1000, "projectile")
}
pub fn an_npc(g: &Game, i: i32) -> Result<Ref<npc::Object>, String> {
    slot(g.main.npc.get(), i, 200, "NPC")
}
pub fn a_player(g: &Game, i: i32) -> Result<Ref<player::Object>, String> {
    slot(g.main.player.get(), i, 255, "player")
}

/// The last one is none of the game's: what is made when there is no room.
fn slot_of_dust(g: &Game, i: i32) -> Result<Ref<dust::Object>, String> {
    slot(g.main.dust.get(), i, 6001, "dust")
}

trait Number: Copy {
    fn out(self) -> f64;
    fn into_it(v: f64) -> Self;
}
impl Number for i32 {
    fn out(self) -> f64 {
        self as f64
    }
    fn into_it(v: f64) -> i32 {
        v as i32
    }
}
impl Number for f32 {
    fn out(self) -> f64 {
        self as f64
    }
    fn into_it(v: f64) -> f32 {
        v as f32
    }
}
impl Number for bool {
    fn out(self) -> f64 {
        self as i32 as f64
    }
    fn into_it(v: f64) -> bool {
        v != 0.0
    }
}

/// One list of values for reading and writing; `set` is what is written, if anything.
macro_rules! values {
    ($o:ident, $field:ident, $set:ident, $m:ident; $($n:ident $f:ident;)* { $($a:ident $list:ident $i:literal;)* } $($rest:tt)*) => {{
        let place = |v: Vector2, y: bool| if y { v.y } else { v.x };
        let put = |v: &trs_worldgen::rt::Var<Vector2>, y: bool, to: f64| {
            let mut now = v.get();
            if y { now.y = to as f32 } else { now.x = to as f32 }
            v.set(now);
        };
        match $field {
            numbers::$m::X | numbers::$m::Y => {
                let y = $field == numbers::$m::Y;
                $set.into_iter().for_each(|v| put(&$o.position, y, v));
                place($o.position.get(), y) as f64
            }
            numbers::$m::SPEED_X | numbers::$m::SPEED_Y => {
                let y = $field == numbers::$m::SPEED_Y;
                $set.into_iter().for_each(|v| put(&$o.velocity, y, v));
                place($o.velocity.get(), y) as f64
            }
            $(numbers::$m::$n => {
                $set.into_iter().for_each(|v| $o.$f.set(Number::into_it(v)));
                $o.$f.get().out()
            })*
            $(numbers::$m::$a => {
                let c = $o.$list.get();
                $set.into_iter().for_each(|v| c.at($i).set(v as f32));
                c.at($i).get() as f64
            })*
            $($rest)*
            n => return Err(format!("a {} has no value {n}", stringify!($m))),
        }
    }};
}

/// Reads a value, after writing it when there is `new`.
pub fn value(g: &Game, kind: i32, slot: i32, field: i32, new: Option<f64>) -> Result<f64, String> {
    let fixed = |name: &str| if new.is_some() { Err(format!("{name} cannot be changed")) } else { Ok(()) };
    Ok(match kind {
        what::PROJECTILE => {
            let o = a_projectile(g, slot)?;
            values! { o, field, new, projectile;
                WIDTH width; HEIGHT height; ACTIVE active; DIRECTION direction; OWNER owner; DAMAGE damage; KNOCK_BACK knock_back; ROTATION rotation; SCALE scale; ALPHA alpha;
                TIME_LEFT time_left; PENETRATE penetrate; LIGHT light; TILE_COLLIDE tile_collide; FRAME frame; FRAME_COUNTER frame_counter; SPRITE_DIRECTION sprite_direction;
                EXTRA_UPDATES extra_updates; NET_UPDATE net_update; FRIENDLY friendly; HOSTILE hostile; HIDE hide;
                { AI0 ai 0; AI1 ai 1; AI2 ai 2; LOCAL0 local_ai 0; LOCAL1 local_ai 1; LOCAL2 local_ai 2; }
                numbers::projectile::KIND => {
                    fixed("the kind")?;
                    o.type_.get() as f64
                }
            }
        }
        what::NPC => {
            let o = an_npc(g, slot)?;
            values! { o, field, new, npc;
                WIDTH width; HEIGHT height; ACTIVE active; DIRECTION direction; TARGET target; LIFE life; LIFE_MAX life_max; DAMAGE damage; DEFENSE defense; ROTATION rotation;
                SCALE scale; ALPHA alpha; KNOCK_BACK_RESIST knock_back_resist; LIFE_REGEN life_regen; SPRITE_DIRECTION sprite_direction; FRIENDLY friendly; TOWN town_npc; BOSS boss;
                NO_GRAVITY no_gravity; NO_TILE_COLLIDE no_tile_collide; NET_UPDATE net_update;
                { AI0 ai 0; AI1 ai 1; AI2 ai 2; AI3 ai 3; LOCAL0 local_ai 0; LOCAL1 local_ai 1; LOCAL2 local_ai 2; LOCAL3 local_ai 3; }
                numbers::npc::KIND => {
                    fixed("the kind")?;
                    super::npc_kind(g, &o) as f64
                }
            }
        }
        what::DUST => {
            let o = slot_of_dust(g, slot)?;
            values! { o, field, new, dust;
                ACTIVE active; KIND type_; ROTATION rotation; SCALE scale; ALPHA alpha; NO_GRAVITY no_gravity; NO_LIGHT no_light; FADE_IN fade_in;
                {}
            }
        }
        what::WORLD => {
            fixed("the world")?;
            let m = &g.main;
            match field {
                numbers::world::DAY => m.day_time.get().out(),
                numbers::world::TIME => m.time.get(),
                numbers::world::HARD_MODE => m.hard_mode.get().out(),
                numbers::world::BLOOD_MOON => m.blood_moon.get().out(),
                numbers::world::ECLIPSE => m.eclipse.get().out(),
                numbers::world::RAIN => m.raining.get().out(),
                numbers::world::EXPERT => main::get_expert_mode(g).out(),
                numbers::world::MASTER => main::get_master_mode(g).out(),
                numbers::world::MOON_PHASE => m.moon_phase.get().out(),
                numbers::world::WIDTH => m.max_tiles_x.get().out(),
                numbers::world::HEIGHT => m.max_tiles_y.get().out(),
                numbers::world::SURFACE => m.world_surface.get(),
                numbers::world::ROCK => m.rock_layer.get(),
                numbers::world::SIDE => m.net_mode.get().out(),
                numbers::world::ME => m.my_player.get().out(),
                n => return Err(format!("the world has no value {n}")),
            }
        }
        what::PLAYER => {
            let o = a_player(g, slot)?;
            values! { o, field, new, player;
                WIDTH width; HEIGHT height; DIRECTION direction; LIFE stat_life; LIFE_MAX stat_life_max2; MANA stat_mana; MANA_MAX stat_mana_max2; DEFENSE stat_defense;
                LIFE_REGEN life_regen; MOVE_SPEED move_speed; MELEE_SPEED melee_speed; MELEE_DAMAGE melee_damage; RANGED_DAMAGE ranged_damage; MAGIC_DAMAGE magic_damage;
                MINION_DAMAGE minion_damage; ITEM_TIME item_time; ITEM_ANIMATION item_animation; ITEM_ROTATION item_rotation; GRAVITY grav_dir; USING control_use_item; CHANNEL channel;
                ALT_USE alt_function_use; JUMP_SPEED jump_speed_boost; RUN_SPEED max_run_speed; NO_FALL_DAMAGE no_fall_dmg; WING_TIME wing_time;
                MELEE_CRIT melee_crit; RANGED_CRIT ranged_crit; MAGIC_CRIT magic_crit; MANA_COST mana_cost; MINIONS num_minions; MINIONS_MAX max_minions;
                ARMOR_PENETRATION armor_penetration; ENDURANCE endurance; THORNS thorns; LIFE_REGEN_TIME life_regen_time;
                {}
                numbers::player::ACTIVE => {
                    fixed("whether a player is there")?;
                    o.active.get().out()
                }
                numbers::player::DEAD => {
                    fixed("whether a player is dead")?;
                    o.dead.get().out()
                }
                numbers::player::KIND => 0.0,
                numbers::player::CURSOR_X => {
                    fixed("the pointer")?;
                    (g.main.mouse_x.get() as f32 + g.main.screen_position.get().x) as f64
                }
                numbers::player::CURSOR_Y => {
                    fixed("the pointer")?;
                    (g.main.mouse_y.get() as f32 + g.main.screen_position.get().y) as f64
                }
            }
        }
        _ => return Err(format!("nothing is called by the number {kind}")),
    })
}

pub fn solid(g: &Game, x: i32, y: i32) -> bool {
    world_gen::solid_tile_i32_i32_bool(g, x, y, false)
}
pub fn clear_line(g: &Game, x: f32, y: f32, to_x: f32, to_y: f32) -> bool {
    collision::can_hit_line(g, at(x, y), 0, 0, at(to_x, to_y), 0, 0)
}
pub fn random(g: &Game, below: i32) -> i32 {
    g.rand().next_i32(below.max(0))
}

#[allow(clippy::too_many_arguments)]
pub fn shoot(g: &Game, owner: i32, x: f32, y: f32, speed_x: f32, speed_y: f32, kind: i32, damage: i32, knock_back: f32, ai0: f32, ai1: f32) -> Result<i32, String> {
    if !(1..g.projectile_id.count.get() as i32).contains(&kind) {
        return Err(format!("there is no kind {kind} of projectile"));
    }
    let of = entity_source_parent::new(g, Entity::Player(a_player(g, owner)?));
    Ok(projectile::new_projectile_i_entity_source_f32_f32_f32_f32_i32_i32_f32_i32_f32_f32_f32_new_projectile_modifier(g, of, x, y, speed_x, speed_y, kind, damage, knock_back, owner, ai0, ai1, 0.0, Default::default()))
}
pub fn kill(g: &Game, p: i32) -> Result<(), String> {
    projectile::kill(g, &a_projectile(g, p)?);
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub fn hurt_npc(g: &Game, player: i32, npc: i32, damage: i32, knock_back: f32, direction: i32, crit: bool) -> Result<(), String> {
    let (p, n) = (a_player(g, player)?, an_npc(g, npc)?);
    if n.active.get() {
        player::apply_damage_to_npc_npc_i32_f32_i32_bool_string_i32_i32(g, &p, n, damage, knock_back, direction, crit, Str::default(), 0, 0);
    }
    Ok(())
}
pub fn heal(g: &Game, player: i32, life: i32) -> Result<(), String> {
    player::heal(g, &a_player(g, player)?, life);
    Ok(())
}
pub fn add_buff(g: &Game, kind: i32, slot: i32, buff: i32, ticks: i32) -> Result<(), String> {
    if !(1..g.buff_id.count.get()).contains(&buff) {
        return Err(format!("there is no buff {buff}"));
    }
    match kind {
        what::PLAYER => player::add_buff(g, &a_player(g, slot)?, buff, ticks, false),
        what::NPC => npc::add_buff(g, &an_npc(g, slot)?, buff, ticks, false),
        _ => return Err("only players and NPCs have buffs".into()),
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
/// Its slot.
pub fn dust(g: &Game, x: f32, y: f32, width: i32, height: i32, kind: i32, speed_x: f32, speed_y: f32, alpha: i32, scale: f32, floats: bool) -> i32 {
    let slot = effects::new_dust(g, dust::new_dust, at(x, y), width.max(1), height.max(1), kind, speed_x, speed_y, alpha, Color::default(), scale);
    let all = g.main.dust.get();
    if floats && slot < 6000 && slot < all.len() {
        all.at(slot as usize).get().no_gravity.set(true);
    }
    slot
}
pub fn light(g: &Game, x: f32, y: f32, red: f32, green: f32, blue: f32) {
    lighting::add_light_vector2_f32_f32_f32(g, at(x, y), red, green, blue);
}
/// `sound`: a number of `given::sound_number` or a mod's.
pub fn sound(g: &Game, sound: i32, x: f32, y: f32, volume: f32, pitch: f32) -> Result<(), String> {
    let s = crate::given::sound_of_number(g, sound).ok_or(format!("there is no sound {sound}"))?;
    effects::sound_at(g, &s, at(x, y), pitch, volume);
    Ok(())
}
pub fn drop_item(g: &Game, x: f32, y: f32, kind: i32, stack: i32) -> Result<i32, String> {
    if !(1..g.item_id.count.get() as i32).contains(&kind) {
        return Err(format!("there is no item {kind}"));
    }
    let of = entity_source_wiring::new(g, (x / 16.0) as i32, (y / 16.0) as i32);
    Ok(item::new_item_i_entity_source_vector2_i32_i32_i32_new_item_ownership_nullable_vector2_new_item_modifier_bool(g, of, at(x, y), kind, stack.max(1), 0, 0, None, Default::default(), false))
}

// ---- 14c-3a

fn tile_at(g: &Game, x: i32, y: i32) -> Option<trs_worldgen::tile::TileRef<'_>> {
    let inside = x >= 0 && y >= 0 && x < g.main.max_tiles_x.get() && y < g.main.max_tiles_y.get();
    inside.then(|| g.grid.at(x, y)).filter(|t| !t.is_null())
}
/// Its number, or -1.
pub fn tile(g: &Game, x: i32, y: i32) -> i32 {
    tile_at(g, x, y).filter(|t| tile::active(g, *t)).map_or(-1, |t| t.type_.get() as i32)
}
pub fn wall(g: &Game, x: i32, y: i32) -> i32 {
    tile_at(g, x, y).map_or(0, |t| t.wall.get() as i32)
}
/// Whether it is there now. An object is put with the tile vanilla's cursor would point at.
pub fn place_tile(g: &Game, x: i32, y: i32, kind: i32) -> Result<i32, String> {
    if !(0..g.tile_id.count.get() as i32).contains(&kind) {
        return Err(format!("there is no kind {kind} of tile"));
    }
    if tile_at(g, x, y).is_none() {
        return Ok(0);
    }
    let whole = g.main.tile_frame_important.get().at(kind as usize).get() && !tile_object_data::get_tile_data_i32_i32_i32(g, kind, 0, 0).is_null();
    if whole { world_gen::place_object(g, x, y, kind, true, 0, 0, -1, -1) } else { world_gen::place_tile(g, x, y, kind, true, false, -1, 0) };
    Ok((tile(g, x, y) == kind) as i32)
}
pub fn place_wall(g: &Game, x: i32, y: i32, kind: i32) -> Result<i32, String> {
    if !(1..g.wall_id.count.get() as i32).contains(&kind) {
        return Err(format!("there is no kind {kind} of wall"));
    }
    if tile_at(g, x, y).is_some() {
        world_gen::place_wall(g, x, y, kind, true);
    }
    Ok((wall(g, x, y) == kind) as i32)
}
pub fn break_tile(g: &Game, x: i32, y: i32, leave: bool) -> Result<(), String> {
    if tile_at(g, x, y).is_some() {
        world_gen::kill_tile(g, x, y, false, false, !leave);
    }
    Ok(())
}

// ---- 14c-2

fn a_kind(g: &Game, kind: i32) -> Result<i32, String> {
    if (1..g.npcid.count.get() as i32).contains(&kind) { Ok(kind) } else { Err(format!("there is no kind {kind} of NPC")) }
}
/// Its feet are at `y`. 200: there is no room.
pub fn spawn_npc(g: &Game, x: f32, y: f32, kind: i32, ai: [f32; 4]) -> Result<i32, String> {
    Ok(npc::new_npc(g, npc::get_spawn_source_for_natural_spawn(g), x as i32, y as i32, a_kind(g, kind)?, 0, ai[0], ai[1], ai[2], ai[3], 255))
}
/// As a boss comes by its item: out of sight, with the line that it has awoken.
pub fn summon(g: &Game, player: i32, kind: i32) -> Result<(), String> {
    a_player(g, player)?;
    npc::spawn_on_player(g, player, a_kind(g, kind)?, 0.0, 0.0, 0.0, 0.0);
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub fn npc_shoot(g: &Game, npc: i32, x: f32, y: f32, speed_x: f32, speed_y: f32, kind: i32, damage: i32, knock_back: f32, ai0: f32, ai1: f32) -> Result<i32, String> {
    if !(1..g.projectile_id.count.get() as i32).contains(&kind) {
        return Err(format!("there is no kind {kind} of projectile"));
    }
    let of = entity_source_parent::new(g, Entity::NPC(an_npc(g, npc)?));
    let p = projectile::new_projectile_i_entity_source_f32_f32_f32_f32_i32_i32_f32_i32_f32_f32_f32_new_projectile_modifier(g, of, x, y, speed_x, speed_y, kind, damage, knock_back, g.main.my_player.get(), ai0, ai1, 0.0, Default::default());
    // Also a kind that is a player's else hurts players now.
    if let Ok(p) = a_projectile(g, p) {
        p.hostile.set(true);
        p.friendly.set(false);
    }
    Ok(p)
}
/// The nearest one that a shot or minion of vanilla would go for, nearer than `far` pixels (and with a clear line to it); -1: none.
pub fn nearest_enemy(g: &Game, x: f32, y: f32, far: f32, seen: bool) -> i32 {
    let (mut best, mut found) = (far, -1);
    for i in 0..200 {
        let n = g.main.npc.get().at(i).get();
        if !n.active.get() {
            continue;
        }
        let p = n.position.get();
        let c = (p.x + n.width.get() as f32 * 0.5, p.y + n.height.get() as f32 * 0.5);
        let d = (c.0 - x).hypot(c.1 - y);
        if d < best && npc::can_be_chased_by(g, &n, Default::default(), false) && (!seen || clear_line(g, x, y, c.0, c.1)) {
            (best, found) = (d, i as i32);
        }
    }
    found
}
pub fn count_npcs(g: &Game, kind: i32) -> i32 {
    npc::count_npcs(g, kind)
}
pub fn target(g: &Game, npc: i32, turn: bool) -> Result<i32, String> {
    let n = an_npc(g, npc)?;
    npc::target_closest(g, &n, turn);
    Ok(n.target.get())
}
pub fn message(g: &Game, text: &str, red: i32, green: i32, blue: i32) {
    crate::sync::new_text_in(g, Str::new(text), Color::new_i32_i32_i32(red, green, blue));
}
