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
/// Whether `slot` said so: in C# an index outside of the array.
pub fn is_nobody(said: &str) -> bool {
    said.strip_prefix("there is no ").and_then(|s| s.split_once(' ')).is_some_and(|(of, i)| ["projectile", "NPC", "player"].contains(&of) && i.parse::<i32>().is_ok())
}
/// The last of each is nobody, as in vanilla: whom a creature without a target aims at.
pub fn a_projectile(g: &Game, i: i32) -> Result<Ref<projectile::Object>, String> {
    slot(g.main.projectile.get(), i, 1001, "projectile")
}
pub fn an_npc(g: &Game, i: i32) -> Result<Ref<npc::Object>, String> {
    slot(g.main.npc.get(), i, 201, "NPC")
}
pub fn a_player(g: &Game, i: i32) -> Result<Ref<player::Object>, String> {
    slot(g.main.player.get(), i, 256, "player")
}

/// The last one is none of the game's: what is made when there is no room.
fn slot_of_dust(g: &Game, i: i32) -> Result<Ref<dust::Object>, String> {
    slot(g.main.dust.get(), i, 6001, "dust")
}

pub(super) trait Number: Copy {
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
impl Number for f64 {
    fn out(self) -> f64 {
        self
    }
    fn into_it(v: f64) -> f64 {
        v
    }
}
/// As a list of vanilla has it: red in the lowest byte.
impl Number for Color {
    fn out(self) -> f64 {
        self.packed as f64
    }
    fn into_it(v: f64) -> Color {
        Color { packed: v as i64 as u32 }
    }
}
macro_rules! narrow {
    ($($t:ty)*) => { $(impl Number for $t {
        fn out(self) -> f64 {
            self as f64
        }
        fn into_it(v: f64) -> $t {
            v as i32 as $t
        }
    })* };
}
narrow! { u8 i16 u16 }
impl Number for bool {
    fn out(self) -> f64 {
        self as i32 as f64
    }
    fn into_it(v: f64) -> bool {
        v != 0.0
    }
}

fn found(v: super::fields::Found, of: &str, n: i32) -> Result<f64, String> {
    v.unwrap_or_else(|| Err(format!("a {of} has no value {n}")))
}

/// One list of values for reading and writing; `set` is what is written, if anything.
/// A value that is read and written as it is.
macro_rules! kept {
    ($new:ident, $v:expr) => {{
        $new.into_iter().for_each(|v| $v.set(Number::into_it(v)));
        $v.get().out()
    }};
}
macro_rules! values {
    ($g:ident, $o:ident, $field:ident, $set:ident, $m:ident; $($n:ident $f:ident;)* { $($a:ident $list:ident $i:literal;)* } $($rest:tt)*) => {{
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
            n => return found(super::fields::$m($g, &$o, n, $set), stringify!($m), n),
        }
    }};
}

/// The plain values of so many things at once, in the order of `numbers` without the lists (`lately` in `rust/mods/api` reads them; it must be what `value` says).
pub fn block(g: &Game, kind: i32, first: i32, count: i32, mut put: impl FnMut(&[f64])) -> Result<(), String> {
    macro_rules! plain {
        ($o:ident, $kind:expr; $($f:ident)*; $($after:ident)* $(; $more:expr)?) => {{
            let (at, speed) = ($o.position.get(), $o.velocity.get());
            put(&[at.x as f64, at.y as f64, speed.x as f64, speed.y as f64, $o.width.get().out(), $o.height.get().out(), $o.active.get().out(), $kind, $($o.$f.get().out(),)* $($o.$after.get().out(),)* $($more)?])
        }};
    }
    // One value (in the bits from 8 on) of so many tiles, one below the other.
    if kind & 255 == what::TILE {
        let all: Vec<f64> = (first..first.saturating_add(count.min(1 << 12))).map(|at| tile_value(g, at >> 16, at & 0xffff, kind >> 8, None)).collect::<Result<_, _>>()?;
        put(&all);
        return Ok(());
    }
    for slot in first..first.saturating_add(count) {
        match kind {
            // What it is under: the kinds, then their times.
            _ if kind == what::NPC | 1 << 8 => {
                let o = an_npc(g, slot)?;
                let (kinds, times) = (o.buff_type.get(), o.buff_time.get());
                put(&std::array::from_fn::<f64, 40, _>(|i| if i < 20 { kinds.at(i).get() } else { times.at(i - 20).get() } as f64));
            }
            what::NPC => {
                let o = an_npc(g, slot)?;
                plain!(o, super::npc_kind(g, &o) as f64; direction target life life_max damage defense rotation scale alpha knock_back_resist life_regen;
                    sprite_direction friendly town_npc boss no_gravity no_tile_collide net_update; chased(g, &o));
            }
            what::PROJECTILE => {
                let o = a_projectile(g, slot)?;
                plain!(o, o.type_.get() as f64; direction owner damage knock_back rotation scale alpha time_left penetrate light tile_collide frame frame_counter;
                    sprite_direction extra_updates net_update friendly hostile hide);
            }
            what::WORLD => {
                let mut all = [0.0; numbers::world::WINDY as usize + 1];
                for f in 0..all.len() {
                    all[f] = value(g, kind, 0, f as i32, None)?;
                }
                put(&all);
            }
            _ => return Err(format!("nothing with plain values is called by the number {kind}")),
        }
    }
    Ok(())
}

/// Of each creature the values of `block`, each to its place there: 200 rows of numbers; of an empty slot only that it is empty. Without `all` only `SEARCHED`:
/// where it is, its size and what says whether it is a target.
pub fn search_npcs(g: &Game, all: bool, to: &mut [u8]) -> Result<(), String> {
    use numbers::npc::*;
    if to.len() < 200 * NPC_VALUES * 8 {
        return Err("no room for the creatures".into());
    }
    // SAFETY: nothing here writes, so neither the list nor its places change while they are looked at.
    let npcs = unsafe { g.main.npc.r() };
    for (slot, row) in to.chunks_exact_mut(NPC_VALUES * 8).take(200).enumerate() {
        let row: &mut [u8; NPC_VALUES * 8] = row.try_into().expect("a row");
        let o = unsafe { npcs.at(slot).r() };
        let mut put = |n: i32, v: f64| row[n as usize * 8..n as usize * 8 + 8].copy_from_slice(&v.to_le_bytes());
        let here = o.active.get();
        put(ACTIVE, here.out());
        if here && all {
            block(g, what::NPC, slot as i32, 1, |v| v.iter().enumerate().for_each(|(n, v)| put(n as i32, *v)))?;
        } else if here {
            let at = o.position.get();
            put(X, at.x as f64);
            put(Y, at.y as f64);
            put(WIDTH, o.width.get().out());
            put(HEIGHT, o.height.get().out());
            put(LIFE, o.life.get().out());
            put(LIFE_MAX, o.life_max.get().out());
            put(FRIENDLY - (LOCAL3 + 1 - AI0), o.friendly.get().out());
            put(BOSS - (LOCAL3 + 1 - AI0), o.boss.get().out());
            put(CHASED - (LOCAL3 + 1 - AI0), chased(g, o));
        }
    }
    Ok(())
}
const NPC_VALUES: usize = (numbers::npc::CHASED + 1 - (numbers::npc::LOCAL3 + 1 - numbers::npc::AI0)) as usize;

/// `npc::CHASED`.
#[inline]
fn chased(g: &Game, n: &Ref<npc::Object>) -> f64 {
    let may = |even| npc::can_be_chased_by(g, n, Default::default(), even);
    if may(false) { 2.0 } else { may(true).out() }
}

fn new_kind(v: f64, count: i32, of: &str) -> Result<i32, String> {
    if (0..count).contains(&(v as i32)) { Ok(v as i32) } else { Err(format!("there is no kind {v} of {of}")) }
}

/// Reads a value, after writing it when there is `new`.
pub fn value(g: &Game, kind: i32, slot: i32, field: i32, new: Option<f64>) -> Result<f64, String> {
    let fixed = |name: &str| if new.is_some() { Err(format!("{name} cannot be changed")) } else { Ok(()) };
    Ok(match kind {
        what::PROJECTILE => {
            let o = a_projectile(g, slot)?;
            values! { g, o, field, new, projectile;
                WIDTH width; HEIGHT height; ACTIVE active; DIRECTION direction; OWNER owner; DAMAGE damage; KNOCK_BACK knock_back; ROTATION rotation; SCALE scale; ALPHA alpha;
                TIME_LEFT time_left; PENETRATE penetrate; LIGHT light; TILE_COLLIDE tile_collide; FRAME frame; FRAME_COUNTER frame_counter; SPRITE_DIRECTION sprite_direction;
                EXTRA_UPDATES extra_updates; NET_UPDATE net_update; FRIENDLY friendly; HOSTILE hostile; HIDE hide;
                { AI0 ai 0; AI1 ai 1; AI2 ai 2; LOCAL0 local_ai 0; LOCAL1 local_ai 1; LOCAL2 local_ai 2; }
                numbers::projectile::KIND => {
                    // Only the number, as in C#: the rest comes with its defaults.
                    if let Some(v) = new {
                        o.type_.set(new_kind(v, g.projectile_id.count.get() as i32, "projectile")?);
                    }
                    o.type_.get() as f64
                }
            }
        }
        what::NPC => {
            let o = an_npc(g, slot)?;
            values! { g, o, field, new, npc;
                WIDTH width; HEIGHT height; ACTIVE active; DIRECTION direction; TARGET target; LIFE life; LIFE_MAX life_max; DAMAGE damage; DEFENSE defense; ROTATION rotation;
                SCALE scale; ALPHA alpha; KNOCK_BACK_RESIST knock_back_resist; LIFE_REGEN life_regen; SPRITE_DIRECTION sprite_direction; FRIENDLY friendly; TOWN town_npc; BOSS boss;
                NO_GRAVITY no_gravity; NO_TILE_COLLIDE no_tile_collide; NET_UPDATE net_update;
                { AI0 ai 0; AI1 ai 1; AI2 ai 2; AI3 ai 3; LOCAL0 local_ai 0; LOCAL1 local_ai 1; LOCAL2 local_ai 2; LOCAL3 local_ai 3; }
                numbers::npc::CHASED => {
                    fixed("whether it is chased")?;
                    chased(g, &o)
                }
                numbers::npc::KIND => {
                    if let Some(v) = new {
                        o.type_.set(new_kind(v, g.npcid.count.get() as i32, "NPC")?);
                    }
                    super::npc_kind(g, &o) as f64
                }
            }
        }
        what::DUST => {
            let o = slot_of_dust(g, slot)?;
            values! { g, o, field, new, dust;
                ACTIVE active; KIND type_; ROTATION rotation; SCALE scale; ALPHA alpha; NO_GRAVITY no_gravity; NO_LIGHT no_light; FADE_IN fade_in;
                {}
            }
        }
        what::WORLD if field >= numbers::world::VIEW_WIDTH => {
            fixed("the window")?;
            return super::show::view(g, field).ok_or_else(|| format!("the world has no value {field}"));
        }
        // The clock of what is drawn stands still in the game itself.
        what::WORLD if field == numbers::world::GLOBAL_TIME_WRAPPED_HOURLY && new.is_none() => return Ok(g.main.game_update_count.get() as f64 / 60.0 % 3600.0),
        what::WORLD if field >= 200 => return found(super::fields::world(g, field, new), "world", field),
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
                numbers::world::TICKS => m.game_update_count.get() as f64,
                numbers::world::SCREEN_WIDTH => m.screen_width.get().out(),
                numbers::world::SCREEN_HEIGHT => m.screen_height.get().out(),
                numbers::world::SCREEN_X => m.screen_position.get().x.out(),
                numbers::world::SCREEN_Y => m.screen_position.get().y.out(),
                numbers::world::COPPER => g.world_gen_saved_ore_tiers.copper.get().out(),
                numbers::world::IRON => g.world_gen_saved_ore_tiers.iron.get().out(),
                numbers::world::SILVER => g.world_gen_saved_ore_tiers.silver.get().out(),
                numbers::world::GOLD => g.world_gen_saved_ore_tiers.gold.get().out(),
                numbers::world::CRIMSON => g.world_gen.crimson.get().out(),
                numbers::world::WINDY => main::get_is_it_a_happy_windy_day(g).out(),
                numbers::world::PARTY => crate::state::birthday_party::get_party_is_up(g).out(),
                n => return Err(format!("the world has no value {n}")),
            }
        }
        what::PLAYER => {
            let o = a_player(g, slot)?;
            values! { g, o, field, new, player;
                WIDTH width; HEIGHT height; DIRECTION direction; LIFE stat_life; LIFE_MAX stat_life_max2; MANA stat_mana; MANA_MAX stat_mana_max2; DEFENSE stat_defense;
                LIFE_REGEN life_regen; MOVE_SPEED move_speed; MELEE_SPEED melee_speed; MELEE_DAMAGE melee_damage; RANGED_DAMAGE ranged_damage; MAGIC_DAMAGE magic_damage;
                MINION_DAMAGE minion_damage; ITEM_TIME item_time; ITEM_ANIMATION item_animation; ITEM_ROTATION item_rotation; GRAVITY grav_dir; USING control_use_item; CHANNEL channel;
                ALT_USE alt_function_use; JUMP_SPEED jump_speed_boost; RUN_SPEED max_run_speed; NO_FALL_DAMAGE no_fall_dmg; WING_TIME wing_time;
                MELEE_CRIT melee_crit; RANGED_CRIT ranged_crit; MAGIC_CRIT magic_crit; MANA_COST mana_cost; MINIONS num_minions; MINIONS_MAX max_minions;
                ARMOR_PENETRATION armor_penetration; ENDURANCE endurance; THORNS thorns; LIFE_REGEN_TIME life_regen_time;
                USING_TILE control_use_tile; RESPAWN respawn_timer; PICK_SPEED pick_speed;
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
                numbers::player::HELD => {
                    fixed("which item is in the hand")?;
                    (1000 + slot * 100 + player::get_selected_item(g, &o)) as f64
                }
                numbers::player::MOUNTED => {
                    fixed("whether a player rides")?;
                    let m = o.mount.get();
                    (!m.is_null() && m.active.get()).out()
                }
                numbers::player::MOUNT => {
                    fixed("what a player rides")?;
                    let m = o.mount.get();
                    if m.active.get() { super::mount_number(g, m) as f64 } else { -1.0 }
                }
                numbers::player::MOUNT_FRAME => kept!(new, o.mount.get().frame),
                numbers::player::MOUNT_FRAME_TIME => kept!(new, o.mount.get().frame_counter),
                numbers::player::MOUNT_MORE_FRAME => kept!(new, o.mount.get().frame_extra),
                numbers::player::MOUNT_MORE_TIME => kept!(new, o.mount.get().frame_extra_counter),
                numbers::player::MOUNT_COOLDOWN => kept!(new, o.mount.get().ability_cooldown),
                numbers::player::MOUNT_CHARGE => kept!(new, o.mount.get().ability_charge),
                numbers::player::MOUNT_FLY_TIME => kept!(new, o.mount.get().fly_time),
                numbers::player::MOUNT_FATIGUE => kept!(new, o.mount.get().fatigue),
                numbers::player::MOUNT_AIMS => kept!(new, o.mount.get().aiming),
                numbers::player::MOUNT_SPEED => {
                    fixed("how fast a mount runs")?;
                    let m = o.mount.get();
                    if m.active.get() { crate::state::mount::get_run_speed(g, &m) as f64 } else { 0.0 }
                }
                numbers::player::PRICES => {
                    fixed("what things cost")?;
                    o.current_shopping_settings.get().price_adjustment as f64
                }
                // What the one who plays here points at and presses; of others it is 0.
                numbers::player::MOUSE_RIGHT | numbers::player::MOUSE_RIGHT_FRESH | numbers::player::MOUSE_LEFT | numbers::player::MOUSE_LEFT_FRESH | numbers::player::TILE_X | numbers::player::TILE_Y => {
                    fixed("the mouse")?;
                    let m = &g.main;
                    if slot != m.my_player.get() || m.net_mode.get() == 2 {
                        return Ok(0.0);
                    }
                    match field {
                        numbers::player::MOUSE_RIGHT => m.mouse_right.get().out(),
                        numbers::player::MOUSE_RIGHT_FRESH => m.mouse_right_release.get().out(),
                        numbers::player::MOUSE_LEFT => m.mouse_left.get().out(),
                        numbers::player::MOUSE_LEFT_FRESH => m.mouse_left_release.get().out(),
                        numbers::player::TILE_X => g.player.tile_target_x.get().out(),
                        _ => g.player.tile_target_y.get().out(),
                    }
                }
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
        what::ITEM => return item_value(g, slot, field, new),
        what::TILE => return tile_value(g, slot >> 16, slot & 0xffff, field, new),
        _ => return Err(format!("nothing is called by the number {kind}")),
    })
}

/// One place of a list, after writing it when there is `new`.
pub fn part(g: &Game, kind: i32, slot: i32, list: i32, i: i32, new: Option<f64>) -> Result<f64, String> {
    use super::fields as f;
    match kind {
        what::PROJECTILE => found(f::projectile_list(&a_projectile(g, slot)?, list, i, new), "projectile", list),
        what::NPC => found(f::npc_list(&an_npc(g, slot)?, list, i, new), "NPC", list),
        what::PLAYER => found(f::player_list(&a_player(g, slot)?, list, i, new), "player", list),
        what::WORLD => found(f::world_list(g, list, i, new), "world", list),
        _ => Err(format!("nothing with lists is called by the number {kind}")),
    }
}

/// `numbers::act`.
pub fn act(g: &Game, how: i32, who: i32, [a, b, c, d, e, f, h]: [f32; 7]) -> Result<i64, String> {
    use numbers::act::*;
    let two = |v: Vector2| ((v.x.to_bits() as i64) << 32) | v.y.to_bits() as i64;
    let (p, (w, t)) = (at(a, b), (c as i32, d as i32));
    Ok(match how {
        PLAYER_POINT => two(player::rotated_relative_point(g, &a_player(g, who)?, p, c != 0.0, d != 0.0, 0)),
        FIND_PLAYER => player::find_closest(g, p, w, t) as i64,
        SOLID_BOX => collision::solid_collision_vector2_i32_i32(g, p, w, t) as i64,
        SOLID_BOX_TOPS => collision::solid_collision_vector2_i32_i32_bool(g, p, w, t, true) as i64,
        WET_BOX => collision::wet_collision(g, p, w, t) as i64,
        LAVA_BOX => collision::lava_collision(g, p, w, t) as i64,
        HIT_TILES => {
            collision::hit_tiles(g, p, at(c, d), e as i32, f as i32);
            0
        }
        TILE_STOP => two(collision::tile_collision(g, p, at(c, d), e as i32, f as i32, h != 0.0, h != 0.0, 1, false, false, true)),
        TURN_PLAYER => {
            player::change_dir(g, &a_player(g, who)?, a as i32);
            0
        }
        CLEAR_BUFF => {
            player::clear_buff(g, &a_player(g, who)?, a as i32);
            0
        }
        HURT_PLAYER => {
            let p = a_player(g, who)?;
            player::hurt(g, &p, player_death_reason::legacy_default(g), a as i32, b as i32, false, false, false, -1, true) as i64
        }
        DEAL_DAMAGE => {
            projectile::damage(g, &a_projectile(g, who)?);
            0
        }
        STRIKE_NPC => {
            let n = an_npc(g, who)?;
            if !n.active.get() {
                return Ok(0);
            }
            npc::strike_npc(g, &n, a as i32, b, c as i32, d != 0.0, false, e as i32) as i64
        }
        BECOME => {
            npc::transform(g, &an_npc(g, who)?, a as i32, 0.0, 0.0, 0.0, 0.0, false);
            0
        }
        // What it leaves when it dies, without its death.
        DROP_LOOT => {
            npc::npc_loot(g, &an_npc(g, who)?);
            0
        }
        // It becomes another kind and begins anew, where it is.
        SET_KIND => {
            let n = an_npc(g, who)?;
            // Below 0 stand those that are another one with other numbers (a green slime).
            if a as i32 == 0 || !(-65..g.npcid.count.get() as i32).contains(&(a as i32)) {
                return Err(format!("there is no kind {a} of NPC"));
            }
            npc::set_defaults(g, &n, a as i32, Default::default());
            0
        }
        // One that walks goes up a step of one tile. `who`: an NPC; from 1000 on a projectile, which has no such values of its own.
        STEP_UP => {
            let (mut step, mut off) = (0.0, 0.0);
            if who >= 1000 {
                let p = a_projectile(g, who - 1000)?;
                let (mut at, mut speed) = (p.position.get(), p.velocity.get());
                collision::step_up(g, &mut at, &mut speed, p.width.get(), p.height.get(), &mut step, &mut off, 1, false, 0);
                p.position.set(at);
                p.velocity.set(speed);
            } else {
                let n = an_npc(g, who)?;
                let (mut at, mut speed) = (n.position.get(), n.velocity.get());
                (step, off) = (n.step_speed.get(), n.gfx_off_y.get());
                collision::step_up(g, &mut at, &mut speed, n.width.get(), n.height.get(), &mut step, &mut off, 1, false, 0);
                n.position.set(at);
                n.velocity.set(speed);
                n.step_speed.set(step);
                n.gfx_off_y.set(off);
            }
            0
        }
        RIDE => {
            let p = a_player(g, who)?;
            crate::state::mount::set_mount(g, &p.mount.get(), a as i32, p.clone());
            0
        }
        STAND_ALONE => {
            let p = a_player(g, who)?;
            crate::state::mount::dismount(g, &p.mount.get(), p.clone(), false);
            0
        }
        // Whether so many townspeople live around him, as a pylon needs them.
        NEIGHBOURS => {
            let v = a_player(g, who)?.position.get();
            crate::state::teleport_pylons_system::does_position_have_enough_np_cs(g, a as i32, crate::state::point16::Struct { x: (v.x / 16.0) as i16, y: (v.y / 16.0) as i16 }) as i64
        }
        // Whether a wire is being followed just now, and a place it is to pass over from here on.
        WIRE_RUNS => g.wiring.running.get() as i64,
        // As vanilla's generator does it near its end: every drop falls until nothing moves.
        SETTLE_WATER => {
            use crate::state::{liquid, world_gen};
            liquid::tiles_ignore_water(g, true);
            liquid::quick_water(g, -1, -1, -1);
            world_gen::water_check(g);
            g.liquid.quick_settle.set(true);
            for _ in 0..10 {
                let mut left = (g.liquid.num_liquid.get() + g.liquid_buffer.num_liquid_buffer.get()) * 5;
                while g.liquid.num_liquid.get() > 0 && left > 0 {
                    left -= 1;
                    liquid::update_liquid(g);
                }
                world_gen::water_check(g);
            }
            g.liquid.quick_settle.set(false);
            liquid::tiles_ignore_water(g, false);
            0
        }
        SKIP_WIRE => {
            crate::state::wiring::skip_wire_i32_i32(g, a as i32, b as i32);
            0
        }
        SHOW_HEALING => {
            npc::heal_effect_i32_bool(g, &an_npc(g, who)?, a as i32, true);
            0
        }
        CLEAR_NPC_BUFF => {
            let n = an_npc(g, who)?;
            let all = n.buff_type.get();
            if let Some(i) = (0..all.len() as usize).find(|i| all.at(*i).get() == a as i32) {
                npc::del_buff(g, &n, i as i32, false);
            }
            0
        }
        SOLID_TILES => collision::solid_tiles_i32_i32_i32_i32(g, a as i32, b as i32, c as i32, d as i32) as i64,
        SHOW_MANA => {
            player::mana_effect(g, &a_player(g, who)?, a as i32);
            0
        }
        USE_MANA => player::check_mana(g, &a_player(g, who)?, a as i32, b != 0.0, c != 0.0) as i64,
        CHECK_DEAD => {
            npc::check_dead(g, &an_npc(g, who)?);
            0
        }
        STOP_RAIN => {
            main::stop_rain(g, false);
            0
        }
        KILL_PLAYER => {
            player::kill_me(g, &a_player(g, who)?, player_death_reason::legacy_default(g), a as f64, b as i32, false);
            0
        }
        BEE => player::bee_type(g, &a_player(g, who)?) as i64,
        HAND => two(player::get_front_hand_position(g, &a_player(g, who)?, a as i32, b)),
        SENTRY | SENTRY_UP => {
            let (mut x, mut y, mut up) = (0, 0, 0);
            player::find_sentry_resting_spot(g, &a_player(g, who)?, a as i32, &mut x, &mut y, &mut up);
            if how == SENTRY { two(at(x as f32, y as f32)) } else { up as i64 }
        }
        DROWN_BOX => collision::drown_collision(g, p, w, t, e, false) as i64,
        // `a`: the item; its answer is read with `ANSWER`, two parts at a time: what is shot, how fast, damage, knock-back, the ammunition; and whether at all.
        TAKE_AMMO => {
            let (i, _) = an_item(g, a as i32)?;
            let (mut kind, mut speed, mut can, mut damage, mut knock, mut used) = (i.shoot.get(), i.shoot_speed.get(), false, i.damage.get(), i.knock_back.get(), 0);
            let p = a_player(g, who)?;
            damage = player::get_weapon_damage(g, &p, i.clone());
            player::pick_ammo(g, &p, i, &mut kind, &mut speed, &mut can, &mut damage, &mut knock, &mut used, b != 0.0);
            g.mods.answer.set([kind as f32, speed, damage as f32, knock, used as f32, 0.0]);
            can as i64
        }
        ANSWER => {
            let all = g.mods.answer.get();
            two(at(all[(who * 2).clamp(0, 4) as usize], all[(who * 2 + 1).clamp(1, 5) as usize]))
        }
        // In `projectile_NAME_damages`: knock-back, direction, whether it is critical.
        REST_OF_HIT => {
            g.mods.hit.set(super::hooks::Hit { knock_back: a, direction: b as i32, crit: c != 0.0, settled: false });
            0
        }
        n => return Err(format!("nothing is done by the number {n}")),
    })
}
/// `CombatText.NewText`.
pub fn rising_text(g: &Game, [x, y, width, height]: [i32; 4], color: u32, text: &str, dramatic: bool) {
    let [r, green, b, a] = color.to_be_bytes().map(i32::from);
    let mut c = Color::new_i32_i32_i32(r, green, b);
    c.set_a(a as u8);
    effects::combat_text(g, trs_worldgen::vals::Rectangle { x, y, width, height }, c, Str::new(text), dramatic, false);
}

pub fn solid(g: &Game, x: i32, y: i32) -> bool {
    world_gen::solid_tile_i32_i32_bool(g, x, y, false)
}
/// `Collision.CanHitLine` between two places without a size. Shots of mods that look for a target ask it thousands of times a tick, so it is written out here;
/// a test holds it against vanilla's (`mods_wasm.rs`).
pub fn clear_line(g: &Game, x: f32, y: f32, to_x: f32, to_y: f32) -> bool {
    let (wide, high) = (g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
    let across = |v: f32| trs_worldgen::rt::i32_f64((v / 16.0) as f64).max(1).min(wide - 1);
    let down = |v: f32| trs_worldgen::rt::i32_f64((v / 16.0) as f64).max(1).min(high - 40);
    let (mut x, mut y, to_x, to_y) = (across(x), down(y), across(to_x), down(to_y));
    let (mut left_x, mut left_y) = ((x - to_x).abs(), (y - to_y).abs());
    if left_x == 0 && left_y == 0 { return true; }
    // SAFETY: nothing is written while they are read.
    let (solid, tops) = unsafe { (g.main.tile_solid.r(), g.main.tile_solid_top.r()) };
    // Where there is nothing (past the edge) vanilla says no, and past the end of its array it fails, which is no as well.
    #[inline(always)]
    fn stops(g: &Game, solid: &Arr<bool>, tops: &Arr<bool>, x: i32, y: i32) -> bool {
        if x > 8400 || y > 2400 { return true; }
        let t = g.grid.at(x, y);
        if t.is_null() { return true; }
        if t.s_tile_header.get() & 96 != 32 { return false; }
        let kind = t.type_.get() as usize;
        kind as i32 >= solid.len() || (solid.at(kind).get() && !tops.at(kind).get())
    }
    let (a, b) = (left_x as f32, left_y as f32);
    let step_x = if a == 0.0 { 0.0 } else if b != 0.0 && a > b { a / b } else { 1.0 };
    let step_y = if b == 0.0 { 0.0 } else if a != 0.0 && a <= b { b / a } else { 1.0 };
    let (way_x, way_y) = ((to_x - x).signum(), (to_y - y).signum());
    let (mut rest_x, mut rest_y) = (0.0f32, 0.0f32);
    let mut sideways = y < to_y;
    let mut there = false;
    loop {
        let (rest, step) = if sideways { (&mut rest_x, step_x) } else { (&mut rest_y, step_y) };
        *rest += step;
        let steps = *rest as i32;
        *rest -= steps as f32;
        let (dx, dy) = if sideways { (0, 1) } else { (1, 0) };
        for _ in 0..steps {
            if stops(g, solid, tops, x, y) || stops(g, solid, tops, x - dx, y - dy) || stops(g, solid, tops, x + dx, y + dy) { return false; }
            if left_x == 0 && left_y == 0 { there = true; break; }
            if sideways { x += way_x; left_x -= 1 } else { y += way_y; left_y -= 1 }
            there |= left_x == 0 && left_y == 0 && steps == 1;
        }
        sideways = if sideways { left_y == 0 } else { left_x != 0 };
        // Vanilla looks here after each part of the way; the next part begins with the same place.
        if there { return !stops(g, solid, tops, x, y); }
    }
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

pub(super) fn tile_at(g: &Game, x: i32, y: i32) -> Option<trs_worldgen::tile::TileRef<'_>> {
    let inside = x >= 0 && y >= 0 && x < g.main.max_tiles_x.get() && y < g.main.max_tiles_y.get();
    inside.then(|| g.grid.at(x, y)).filter(|t| !t.is_null())
}
/// Its number, or -1.
pub fn tile(g: &Game, x: i32, y: i32) -> i32 {
    tile_at(g, x, y).filter(|t| tile::active(g, *t)).map_or(-1, |_| super::objects::own_kind(g, x, y))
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

/// What vanilla's generator does by its functions of one place; places outside of the world are passed over.
pub fn build(g: &Game, how: i32, x: i32, y: i32, kind: i32, a: i32, b: i32) -> Result<i32, String> {
    use numbers::build::*;
    let edge = 10;
    if x < edge || y < edge || x >= g.main.max_tiles_x.get() - edge || y >= g.main.max_tiles_y.get() - edge || tile_at(g, x, y).is_none() {
        return Ok(if how == CHEST { -1 } else { 0 });
    }
    let of_tiles = || if (0..g.tile_id.count.get() as i32).contains(&kind) { Ok(()) } else { Err(format!("there is no kind {kind} of tile")) };
    Ok(match how {
        PUT => {
            of_tiles()?;
            world_gen::place_tile(g, x, y, kind, true, b != 0, -1, a) as i32
        }
        OBJECT => {
            of_tiles()?;
            world_gen::place_object(g, x, y, kind, true, a, 0, -1, if b == 0 { -1 } else { b }) as i32
        }
        CHEST => {
            of_tiles()?;
            world_gen::place_chest(g, x, y, kind as u16, b != 0, a)
        }
        POT => {
            of_tiles()?;
            world_gen::place_pot(g, x, y, kind as u16, a) as i32
        }
        JUNGLE_PLANT => {
            of_tiles()?;
            world_gen::place_jungle_plant(g, x, y, kind as u16, a, b, false);
            1
        }
        TREE => world_gen::grow_tree(g, x, y, 0, false) as i32,
        PALM => world_gen::grow_palm_tree(g, x, y, 0, false) as i32,
        HERB => {
            world_gen::grow_alch(g, x, y);
            1
        }
        SLOPE => world_gen::slope_tile(g, x, y, kind, true, false) as i32,
        POUND => world_gen::pound_tile(g, x, y) as i32,
        SMOOTH => {
            tile::smooth_slope(g, x, y, kind != 0, false);
            1
        }
        PAINT => world_gen::paint_tile(g, x, y, kind as u8, false, false) as i32,
        PAINT_WALL => world_gen::paint_wall(g, x, y, kind as u8, false, false) as i32,
        FRAME => {
            world_gen::tile_frame(g, x, y, true, false);
            1
        }
        FRAME_WALL => {
            world_gen::square_wall_frame(g, x, y, true);
            1
        }
        CONVERT => {
            world_gen::convert_i32_i32_i32_i32_bool_bool(g, x, y, kind, a, true, true);
            1
        }
        GRASS => {
            world_gen::spread_grass(g, x, y, kind, a, b != 0, Default::default());
            1
        }
        CHEST_AT => chest::find_chest(g, x, y),
        CHEST_NEW => chest::create_chest(g, x, y, -1),
        _ => return Err(format!("there is no way {how} to build")),
    })
}
/// `how`: 0 its place across, 1 down (-1: there is none), 2 how many slots; 3 to 5 the kind, stack and prefix in a slot, 6 to 8 set them.
pub fn chest_part(g: &Game, how: i32, which: i32, at: i32, v: i32) -> Result<i32, String> {
    let all = g.main.chest.get();
    let none = Ok(if how < 2 { -1 } else { 0 });
    if which < 0 || which >= all.len() {
        return none;
    }
    let c = all.at(which as usize).get();
    if c.is_null() {
        return none;
    }
    let items = c.item.get();
    match how {
        0 => return Ok(c.x.get()),
        1 => return Ok(c.y.get()),
        2 => return Ok(items.len()),
        _ => {}
    }
    if at < 0 || at >= items.len() {
        return Err(format!("a chest has no slot {at}"));
    }
    let i = items.at(at as usize).get();
    match how {
        3 => return Ok(i.type_.get()),
        4 => return Ok(i.stack.get()),
        5 => return Ok(i.prefix.get() as i32),
        6 if (0..g.item_id.count.get() as i32).contains(&v) => crate::given::item_set_defaults(g, &i, v, Default::default()),
        6 => return Err(format!("there is no kind {v} of item")),
        7 => i.stack.set(v),
        8 => drop(crate::given::item_prefix_i32(g, &i, v)),
        _ => return Err(format!("a chest has no part {how}")),
    }
    Ok(0)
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

// ---- What mods that are only code need

/// From here on the items of the banks: 4,000 numbers for each player, 1,000 for each bank.
const BANKS: i32 = 100_000;
/// The one at the pointer, and from there on those that lie nowhere (`facts("loose", 0)` makes one).
const POINTER: i32 = 1_999_999;
const LOOSE: i32 = 2_000_000;
/// The numbers of `numbers::item`.
fn an_item(g: &Game, slot: i32) -> Result<(Ref<item::Object>, Option<Ref<world_item::Object>>), String> {
    let none = || format!("there is no item {slot}");
    if (0..400).contains(&slot) {
        let w = g.main.item.get().at(slot as usize).get();
        return Ok((w.inner.get(), Some(w)));
    }
    if slot == POINTER {
        let i = g.main.mouse_item.get();
        return if i.is_null() { Err(none()) } else { Ok((i, None)) };
    }
    if slot >= LOOSE {
        return g.mods.loose.borrow().get((slot - LOOSE) as usize).map(|i| (i.clone(), None)).ok_or_else(none);
    }
    // The piggy bank, the safe, the forge and the vault of a player.
    if slot >= BANKS {
        let (at, place) = ((slot - BANKS) / 1000, (slot - BANKS) % 1000);
        let p = a_player(g, at / 4)?;
        let bank = [&p.bank, &p.bank2, &p.bank3, &p.bank4][at as usize % 4].get().item.get();
        let i = if (place as usize) < bank.len() as usize { bank.at(place as usize).get() } else { Ref::default() };
        return if i.is_null() { Err(none()) } else { Ok((i, None)) };
    }
    let p = a_player(g, (slot - 1000).div_euclid(100))?;
    let i = match (slot - 1000).rem_euclid(100) {
        n @ 0..=58 => p.inventory.get().at(n as usize).get(),
        n @ 60..=79 => p.armor.get().at(n as usize - 60).get(),
        _ => return Err(none()),
    };
    if i.is_null() { Err(none()) } else { Ok((i, None)) }
}
/// The item itself, wherever it lies.
pub fn item_at(g: &Game, slot: i32) -> Result<Ref<item::Object>, String> {
    an_item(g, slot).map(|i| i.0)
}
/// The number of a new item that lies nowhere.
pub fn loose_item(g: &Game) -> i32 {
    let mut all = g.mods.loose.borrow_mut();
    all.push(item::new(g));
    LOOSE + all.len() as i32 - 1
}
/// This item is there now. What lies in the world stays what it is; what a player has only changes where one plays alone.
pub fn put_item(g: &Game, slot: i32, i: Ref<item::Object>) -> Result<(), String> {
    if slot >= LOOSE {
        return g.mods.loose.borrow_mut().get_mut((slot - LOOSE) as usize).map(|to| *to = i).ok_or(format!("there is no item {slot}"));
    }
    if slot < 1000 {
        return Err(format!("the item {slot} lies in the world"));
    }
    if g.main.net_mode.get() != 0 {
        return Ok(());
    }
    if slot == POINTER {
        g.main.mouse_item.set(i.clone());
        let p = a_player(g, g.main.my_player.get())?;
        if player::get_selected_item(g, &p) == 58 {
            p.inventory.get().at(58).set(i);
        }
        return Ok(());
    }
    if slot >= BANKS {
        let (at, place) = ((slot - BANKS) / 1000, (slot - BANKS) % 1000);
        let p = a_player(g, at / 4)?;
        let bank = [&p.bank, &p.bank2, &p.bank3, &p.bank4][at as usize % 4].get().item.get();
        if place < bank.len() {
            bank.at(place as usize).set(i);
        }
        return Ok(());
    }
    let p = a_player(g, (slot - 1000).div_euclid(100))?;
    match (slot - 1000).rem_euclid(100) {
        n @ 0..=58 => p.inventory.get().at(n as usize).set(i),
        n @ 60..=79 => p.armor.get().at(n as usize - 60).set(i),
        _ => return Err(format!("there is no item {slot}")),
    }
    Ok(())
}
fn item_value(g: &Game, slot: i32, field: i32, new: Option<f64>) -> Result<f64, String> {
    use numbers::item as n;
    let (i, w) = an_item(g, slot)?;
    if let Some(w) = &w {
        let part = |v: &trs_worldgen::rt::Var<Vector2>, y: bool| {
            let mut now = v.get();
            let at = if y { &mut now.y } else { &mut now.x };
            if let Some(new) = new {
                *at = new as f32;
            }
            let r = *at as f64;
            v.set(now);
            r
        };
        match field {
            n::X | n::Y => return Ok(part(&w.position, field == n::Y)),
            n::SPEED_X | n::SPEED_Y => return Ok(part(&w.velocity, field == n::SPEED_Y)),
            n::WIDTH => return Ok(w.width.get().out()),
            n::HEIGHT => return Ok(w.height.get().out()),
            // One that lies in the world goes when it is said not to be there any more.
            n::ACTIVE if new == Some(0.0) => {
                world_item::turn_to_air(g, w);
                return Ok(0.0);
            }
            _ => {}
        }
    }
    macro_rules! of {
        ($($n:ident $f:ident;)* | $($r:ident $q:ident;)*) => {
            match field {
                $(n::$n => {
                    new.into_iter().for_each(|v| i.$f.set(Number::into_it(v)));
                    i.$f.get().out()
                })*
                // What a player has must stay the item it is.
                $(n::$r if new.is_none() => i.$q.get() as i32 as f64,)*
                n::X | n::Y | n::SPEED_X | n::SPEED_Y | n::DIRECTION if new.is_none() => 0.0,
                n::ACTIVE if new.is_none() => (i.type_.get() > 0 && i.stack.get() > 0).out(),
                _ if new.is_some() => return Err(format!("the value {field} of an item cannot be changed")),
                _ => return Err(format!("an item has no value {field}")),
            }
        };
    }
    let r = of! {
        STACK stack; DAMAGE damage; DEFENSE defense; CRIT crit; KNOCK_BACK knock_back; USE_TIME use_time; USE_ANIMATION use_animation; SHOOT_SPEED shoot_speed; VALUE value; SCALE scale;
        PICK pick; AXE axe; HAMMER hammer; AUTO_USE auto_reuse; FAVORITE favorited; RARE rare; STACK_MOST max_stack; SHOOT shoot; MANA mana; HEAL_LIFE heal_life; HEAL_MANA heal_mana; |
        KIND type_; WIDTH width; HEIGHT height; USE_STYLE use_style; BUFF buff_type; BUFF_TIME buff_time; FISHING fishing_pole; TILE create_tile; WALL create_wall;
        ACCESSORY accessory; CONSUMABLE consumable; PREFIX prefix; AMMO ammo; USE_AMMO use_ammo; HEAD head_slot; BODY body_slot; LEGS leg_slot; MELEE melee; RANGED ranged; MAGIC magic; SUMMON summon;
        SHOE shoe_slot; WING wing_slot;
    };
    // The last one of a stack was taken.
    if field == n::STACK && new.is_some() && i.stack.get() <= 0 {
        item::turn_to_air(g, &i);
    }
    Ok(r)
}

/// The numbers of `numbers::tile`. Outside the world nothing is there, and nothing changes.
fn tile_value(g: &Game, x: i32, y: i32, field: i32, new: Option<f64>) -> Result<f64, String> {
    use numbers::tile as n;
    let Some(t) = tile_at(g, x, y) else { return Ok(0.0) };
    let count = |v: f64, most: i32, name: &str| if (0..most).contains(&(v as i32)) { Ok(v as i32) } else { Err(format!("there is no {name} {v}")) };
    if let Some(v) = new {
        match field {
            n::HAS => tile::active_bool(g, t, v != 0.0),
            n::KIND => t.type_.set(count(v, g.tile_id.count.get() as i32, "tile")? as u16),
            n::WALL => t.wall.set(count(v, g.wall_id.count.get() as i32, "wall")? as u16),
            n::SLOPE => tile::slope_u8(g, t, count(v, 5, "slope")? as u8),
            n::HALF => tile::half_brick_bool(g, t, v != 0.0),
            n::FRAME_X => t.frame_x.set(v as i16),
            n::FRAME_Y => t.frame_y.set(v as i16),
            n::ACTUATED => tile::in_active_bool(g, t, v != 0.0),
            n::ACTUATOR => tile::actuator_bool(g, t, v != 0.0),
            n::COLOR => tile::color_u8(g, t, count(v, 32, "color")? as u8),
            n::LIQUID => t.liquid.set(v as u8),
            n::LIQUID_KIND => tile::liquid_type_i32(g, t, count(v, 4, "liquid")?),
            n::RED_WIRE => tile::wire_bool(g, t, v != 0.0),
            n::BLUE_WIRE => tile::wire2_bool(g, t, v != 0.0),
            n::GREEN_WIRE => tile::wire3_bool(g, t, v != 0.0),
            n::YELLOW_WIRE => tile::wire4_bool(g, t, v != 0.0),
            _ => return Err(format!("a tile has no value {field}")),
        }
    }
    Ok(match field {
        n::HAS => tile::active(g, t) as i32,
        n::KIND => super::objects::own_kind(g, x, y),
        n::WALL => t.wall.get() as i32,
        n::SLOPE => tile::slope(g, t) as i32,
        n::HALF => tile::half_brick(g, t) as i32,
        n::FRAME_X => t.frame_x.get() as i32,
        n::FRAME_Y => t.frame_y.get() as i32,
        n::ACTUATED => tile::in_active(g, t) as i32,
        n::ACTUATOR => tile::actuator(g, t) as i32,
        n::COLOR => tile::color(g, t) as i32,
        n::LIQUID => t.liquid.get() as i32,
        n::LIQUID_KIND => tile::liquid_type(g, t) as i32,
        n::RED_WIRE => tile::wire(g, t) as i32,
        n::BLUE_WIRE => tile::wire2(g, t) as i32,
        n::GREEN_WIRE => tile::wire3(g, t) as i32,
        n::YELLOW_WIRE => tile::wire4(g, t) as i32,
        _ => return Err(format!("a tile has no value {field}")),
    } as f64)
}
/// How it and those around it lie against each other is found anew.
pub fn frame_tile(g: &Game, x: i32, y: i32) -> Result<(), String> {
    if world_gen::in_world_i32_i32_i32(g, x, y, 2) {
        world_gen::square_tile_frame(g, x, y, true);
    }
    Ok(())
}
/// Tells the others about a square of tiles, or that one was broken. Alone nothing happens.
pub fn tell_tiles(g: &Game, x: i32, y: i32, size: i32, broken: bool) -> Result<(), String> {
    let size = size.clamp(1, 100);
    let from = (size - 1) / 2;
    if g.main.net_mode.get() == 0 || !world_gen::in_world_i32_i32_i32(g, x, y, size) {
    } else if broken {
        net_message::send_data(g, 17, -1, -1, Default::default(), 0, x as f32, y as f32, 0.0, 0, 0, 0);
    } else {
        net_message::send_tile_square_i32_i32_i32_i32_i32_tile_change_type(g, -1, x - from, y - from, size, size, 0);
    }
    Ok(())
}
/// `WorldGen.OreRunner`: in the place of stone and earth, as the ores of hard worlds come.
pub fn dig_vein(g: &Game, x: i32, y: i32, strength: f64, steps: i32, kind: i32) -> Result<(), String> {
    if !(0..g.tile_id.count.get() as i32).contains(&kind) {
        return Err(format!("there is no kind {kind} of tile"));
    }
    if world_gen::in_world_i32_i32_i32(g, x, y, 0) {
        world_gen::ore_runner(g, x, y, strength.clamp(0.0, 1000.0), steps.min(10_000), kind, -1, None, -1, -1);
    }
    Ok(())
}
/// 0: to his bed or the world's start, 1: to the far sea, 2: to the underworld.
pub fn go_home(g: &Game, player: i32, how: i32) -> Result<(), String> {
    let p = a_player(g, player)?;
    match how {
        1 => player::magic_conch(g, &p),
        2 => player::demon_conch(g, &p),
        // Anywhere, as the potion does it.
        3 => player::teleportation_potion(g, &p),
        _ => player::spawn(g, &p, 2),
    }
    Ok(())
}
pub fn teleport(g: &Game, player: i32, x: f32, y: f32, style: i32) -> Result<(), String> {
    if !(x.is_finite() && y.is_finite()) {
        return Err("a place that is no number".into());
    }
    player::teleport(g, &a_player(g, player)?, at(x, y), style, 0);
    Ok(())
}
/// How many of its kind were killed in this world, as the bestiary counts them.
pub fn kills(g: &Game, npc: i32) -> Result<i32, String> {
    let n = an_npc(g, npc)?;
    let t = g.main.bestiary_tracker.get();
    Ok(if t.is_null() { 0 } else { npc_kills_tracker::get_kill_count_npc(g, &t.kills.get(), n) })
}
/// A number about a kind: 0 the stars of an NPC in the bestiary; of an item 1 its rarity, 2 its value, 3 how many lie in one place. -1000: there is no such.
pub fn about_kind(g: &Game, how: i32, kind: i32) -> i32 {
    const NONE: i32 = -1000;
    if how == 0 {
        let all = g.content_samples.npc_bestiary_rarity_stars.get();
        return if all.contains_key(&kind) { all.get(&kind) } else { NONE };
    }
    let own = terraria_rs::item::modded::record(kind).map(|r| r.0).or_else(|| crate::given::plain_item(kind).filter(|_| kind > 0));
    own.map_or(NONE, |r| match how {
        1 => if r.expert != 0 { -12 } else { r.rare },
        2 => r.value,
        3 => r.max_stack,
        _ => NONE,
    })
}
/// Whether one of vanilla's lists (`Main.tileSolid`, `TileID.Sets.Ore`) has this number.
pub fn marked_so(g: &Game, list: &str, kind: i32) -> Result<i32, String> {
    use trs_worldgen::check::Field;
    use trs_worldgen::rt::{Arr, Var};
    if let Some(a) = g.mods.lists.borrow().get(list) {
        return Ok(((0..a.len()).contains(&kind) && a.at(kind as usize).get()) as i32);
    }
    let name = match list.split_once(".Sets.") {
        Some((of, n)) => format!("Terraria.ID.{of}+Sets{}{n}", if n.contains('.') { "+" } else { "." }),
        None => format!("Terraria.{list}"),
    };
    let mut found: Option<Arr<bool>> = None;
    let mut look = |n: &str, v: &dyn Field| {
        if n == name {
            found = v.any().and_then(|v| v.downcast_ref::<Var<Arr<bool>>>()).map(|a| a.get()).filter(|a| !a.is_null());
        }
    };
    match list.split('.').next().unwrap_or_default() {
        "Main" => g.main.visit(&mut look),
        "TileID" if list.contains(".Conversion.") => g.tile_id_sets_conversion.visit(&mut look),
        "TileID" => g.tile_id_sets.visit(&mut look),
        "WallID" => g.wall_id_sets.visit(&mut look),
        "ItemID" => g.item_id_sets.visit(&mut look),
        "NPCID" => g.npcid_sets.visit(&mut look),
        "ProjectileID" => g.projectile_id_sets.visit(&mut look),
        "BuffID" => g.buff_id_sets.visit(&mut look),
        _ => {}
    }
    // tModLoader has lists of its own, and a mod asks for them: nothing of vanilla is in one.
    let found = found.unwrap_or_else(|| {
        println!("[MODS] there is no list {list}: it counts as empty");
        Arr::new(0)
    });
    g.mods.lists.borrow_mut().insert(list.to_string(), found);
    marked_so(g, list, kind)
}
/// What a kind is called, as players see it or (`inner`) as code does.
pub fn called(g: &Game, what: i32, kind: i32, inner: bool) -> Result<String, String> {
    use numbers::names;
    let of = |s: Str| s.0.as_deref().unwrap_or_default().to_string();
    Ok(match (what, inner) {
        (names::ITEM, false) => of(crate::given::item_name(g, kind)),
        (names::PLAYER, false) => of(a_player(g, kind)?.name.get()),
        // The name of one townsperson, by the slot.
        (names::TOWNSPERSON, false) => of(npc::get_given_name2(g, &an_npc(g, kind)?)),
        (names::ITEM, true) => of(super::item_key(g, kind)),
        (names::NPC, false) => of(crate::given::npc_name(g, kind)),
        (names::NPC, true) => of(super::npc_key(g, kind)),
        (names::PROJECTILE, false) => of(crate::given::projectile_name(g, kind)),
        (names::TILE, false) => trs_lang::map_legend::built_in().and_then(|l| l.name(kind, 0)).unwrap_or_default().to_string(),
        (names::TILE, true) => g.mods.loaded.tile(kind).map(|t| t.key.clone()).unwrap_or_else(|| of(tile_id::search_name(kind))),
        _ => return Err(format!("no names of the kind {what}")),
    })
}
/// A line in everybody's chat. Alone, in his own; one who has joined says nothing by himself.
pub fn tell_all(g: &Game, text: &str, color: u32) -> Result<(), String> {
    let [r, gr, b, _] = color.to_be_bytes().map(i32::from);
    match g.main.net_mode.get() {
        2 => crate::sync::broadcast_chat_message(g, Str::new(text), Color::new_i32_i32_i32(r, gr, b), -1),
        0 => message(g, text, r, gr, b),
        _ => {}
    }
    Ok(())
}
