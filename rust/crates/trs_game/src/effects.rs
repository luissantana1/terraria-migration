//! What only a client shows: dust, gore, sounds. The game's code makes dust and gore as vanilla's does and goes on changing them, so they are objects of
//! the state (`Main.dust`, `Main.gore`). A server makes none: `NewDust` gives the spare one, 6000. With `Effects::wanted` they are made after all, from
//! a random stream of their own. Single player makes them from the game's stream, as vanilla does. They are handed over as they are at the end of the
//! tick, and `sweep` takes them away: the client moves them on.

use crate::game::Game;
use crate::given::{note, note_text};
use crate::state::{chest, framing, host_write, item, lightning_generator, particle_orchestra_settings, player, sound_style, tile, world_gen};
use crate::tell;
use trs_worldgen::rt::{Ref, Str};
use trs_worldgen::vals::{Color, Rectangle, Vector2};

/// `ReLogic.Utilities.SlotId`: which playing sound. No sound plays here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SlotId(pub u32);

impl SlotId {
    pub const INVALID: SlotId = SlotId(65535);
    pub fn is_valid(self) -> bool {
        self.0 & 0xFFFF != 65535
    }
    pub fn to_float(self) -> f32 {
        f32::from_bits(self.0)
    }
    pub fn from_float(v: f32) -> SlotId {
        SlotId(v.to_bits())
    }
}
impl Default for SlotId {
    fn default() -> Self {
        SlotId(0)
    }
}

/// The end of a tick: the dust and gore made in it are the client's from here.
pub fn sweep(g: &Game) {
    let (dust, gore) = (g.main.dust.get(), g.main.gore.get());
    (0..dust.len() as usize).for_each(|i| dust.at(i).get().active.set(false));
    (0..gore.len() as usize).for_each(|i| gore.at(i).get().active.set(false));
}

/// Runs vanilla's `NewDust` or `NewGore` as a client would, or gives the spare one.
fn made(g: &Game, spare: i32, make: impl FnOnce() -> i32) -> i32 {
    if g.main.net_mode.get() != 2 {
        return make();
    }
    let Some(stream) = g.effects.stream() else { return spare };
    let (rand, mode) = (g.main.rand.get(), g.main.net_mode.get());
    g.main.rand.set(stream);
    g.main.net_mode.set(0);
    let made = make();
    g.main.net_mode.set(mode);
    g.main.rand.set(rand);
    made
}

pub type NewDust = for<'a> fn(&'a Game, Vector2, i32, i32, i32, f32, f32, i32, Color, f32) -> i32;

#[allow(clippy::too_many_arguments)]
pub fn new_dust(g: &Game, make: NewDust, at: Vector2, width: i32, height: i32, kind: i32, x: f32, y: f32, alpha: i32, color: Color, scale: f32) -> i32 {
    let slot = made(g, 6000, || make(g, at, width, height, kind, x, y, alpha, color, scale));
    tell::dust(g, slot);
    slot
}

pub fn new_gore(g: &Game, make: for<'a> fn(&'a Game, Vector2, Vector2, i32, f32) -> i32, at: Vector2, velocity: Vector2, kind: i32, scale: f32) -> i32 {
    let slot = made(g, 600, || make(g, at, velocity, kind, scale));
    tell::gore(g, slot, at, velocity, kind, scale);
    slot
}

// ---- Sounds: which one, where, how loud and how high. The client plays them; which of several recordings it is, is drawn there.

type Style = Ref<sound_style::Object>;

fn sound(g: &Game, s: &Style, tracked: bool, x: i32, y: i32, pitch: f32, volume: f32) {
    if s.is_null() {
        return;
    }
    let (id, style, of) = (s.legacy_sound_style_sound_id.get(), s.legacy_sound_style_style.get(), s.legacy_sound_style_variations.get());
    let numbers = [id as f64, style as f64, of as f64, x as f64, y as f64, (s.volume.get() * volume) as f64, pitch as f64, s.pitch_variance.get() as f64];
    note(g, if tracked { "tracked sound" } else { "sound" }, &numbers);
}
pub fn sound_at(g: &Game, s: &Style, at: Vector2, pitch: f32, volume: f32) {
    sound(g, s, false, at.x as i32, at.y as i32, pitch, volume);
}
pub fn sound_near(g: &Game, s: &Style, x: i32, y: i32, pitch: f32, volume: f32) {
    sound(g, s, false, x, y, pitch, volume);
}
pub fn sound_of_near(g: &Game, id: i32, x: i32, y: i32, style: i32, volume: f32, pitch: f32) {
    note(g, "sound", &[id as f64, style as f64, 1.0, x as f64, y as f64, volume as f64, pitch as f64, 0.0]);
}
pub fn sound_of_at(g: &Game, id: i32, at: Vector2, style: i32, pitch: f32) {
    sound_of_near(g, id, at.x as i32, at.y as i32, style, 1.0, pitch);
}
pub fn tracked_sound_at(g: &Game, s: &Style, at: Vector2) -> SlotId {
    sound(g, s, true, at.x as i32, at.y as i32, 0.0, 1.0);
    SlotId::INVALID
}
pub fn tracked_sound_everywhere(g: &Game, s: &Style) -> SlotId {
    sound(g, s, true, -1, -1, 0.0, 1.0);
    SlotId::INVALID
}

// ---- Texts that float up, and particles.

/// `CombatText.NewText`: a server gives 100.
pub fn combat_text(g: &Game, place: Rectangle, color: Color, text: Str, dramatic: bool, dot: bool) -> i32 {
    let numbers = [place.x as f64, place.y as f64, place.width as f64, place.height as f64, color.packed() as f64, dramatic as i32 as f64, dot as i32 as f64];
    note_text(g, "combat text", &numbers, text);
    100
}
/// The colours of `CombatText`.
pub fn color(name: &str) -> Color {
    let (r, g, b) = match name {
        "DamagedFriendly" => (255, 80, 90),
        "DamagedFriendlyCrit" | "DamagedHostileCrit" => (255, 100, 30),
        "DamagedHostile" => (255, 160, 80),
        "OthersDamagedHostile" => return Color::op_multiply(color("DamagedHostile"), 0.4),
        "OthersDamagedHostileCrit" => return Color::op_multiply(color("DamagedHostileCrit"), 0.4),
        "HealLife" => (100, 255, 100),
        "HealMana" => (100, 100, 255),
        "LifeRegen" => (255, 60, 70),
        "LifeRegenNegative" => (255, 140, 40),
        _ => trs_worldgen::rt::throw(&format!("no colour of CombatText {name}")),
    };
    Color::new_i32_i32_i32(r, g, b)
}
/// `PopupText.NewText`: a server makes none.
pub fn popup_item(g: &Game, why: i32, item: &Ref<item::Object>, at: Vector2, stack: i32, no_stack: bool, long: bool) -> i32 {
    g.tell.popup(|b| host_write::picked_up(g, b, why, item.clone(), at, stack, no_stack, long));
    note(g, "popup of an item", &[why as f64, item.type_.get() as f64, item.prefix.get() as f64, at.x as f64, at.y as f64, stack as f64, no_stack as i32 as f64, long as i32 as f64]);
    -1
}
pub fn popup_npc(g: &Game, why: i32, npc: i32, at: Vector2, long: bool) -> i32 {
    g.tell.popup(|b| host_write::named(g, b, why, npc, at, long));
    note(g, "popup of an npc", &[why as f64, npc as f64, at.x as f64, at.y as f64, long as i32 as f64]);
    -1
}
/// A popup with words of its own (Lucy the Axe).
pub fn popup_text(g: &Game, what: crate::state::advanced_popup_request::Struct, at: Vector2) -> i32 {
    tell::popup_text(g, &what, at);
    let numbers = [at.x as f64, at.y as f64, what.velocity.x as f64, what.velocity.y as f64, what.duration_in_frames as f64, what.color.packed as f64];
    crate::given::note_text(g, "popup text", &numbers, what.text);
    -1
}
/// `PopupText.AssignAsSonarText`: the popup just made is the sonar's.
pub fn sonar_text(g: &Game, _: i32) {
    note(g, "the last popup is the sonar's", &[]);
}
/// `ParticleOrchestrator`: `own` ones only the player at this computer sees.
pub fn particles(g: &Game, own: bool, kind: u8, mut s: particle_orchestra_settings::Struct, who: Option<i32>) {
    s.index_of_player_who_invoked_this = who.unwrap_or(g.main.my_player.get()) as u8;
    show_particles(g, own, kind, &s);
    if !own && g.main.net_mode.get() != 0 {
        let p = crate::state::net_particles_module::serialize(g, kind, s);
        crate::net::send_to_server_or_broadcast(g, p);
    }
}
/// `ParticleOrchestrator.SpawnParticlesDirect`: they were asked for at another computer.
pub fn particles_here(g: &Game, kind: u8, s: particle_orchestra_settings::Struct) {
    show_particles(g, true, kind, &s);
}
fn show_particles(g: &Game, own: bool, kind: u8, s: &particle_orchestra_settings::Struct) {
    let who = s.index_of_player_who_invoked_this;
    tell_particles(g, own, kind, s.position_in_world, s.movement_vector, s.unique_info_piece, who);
    match kind {
        35 | 41 | 61 | 68 => ground(g, kind, s),
        66 => {
            let n = g.content_samples.npcs_by_net_id.get().get(&s.unique_info_piece);
            if !n.is_null() {
                sound_near(g, &n.hit_sound.get(), s.position_in_world.x as i32, s.position_in_world.y as i32, 0.0, 1.0);
            }
        }
        // `Chest.AskForChestToEatItem`: its lid moves. How long the client's item is on its way is the client's own throw of the dice.
        24 if s.unique_info_piece & 0xFF_FFFF != 0 => {
            let to = |at: f32, by: f32| ((at + by - 8.0) as i32) >> 4;
            let slot = chest::find_chest(g, to(s.position_in_world.x, s.movement_vector.x), to(s.position_in_world.y, s.movement_vector.y));
            if slot != -1 {
                let eats = &g.main.chest.get().at(slot as usize).get().eating_animation_time;
                eats.set(eats.get().max(80));
            }
        }
        // `Spawn_PlayerVoiceOverrideSound`.
        46 if who < 255 => {
            let p = g.main.player.get().at(who as usize).get();
            if p.active.get() && !p.dead.get() {
                let was = p.voice_override.get();
                p.voice_override.set(s.unique_info_piece as i8);
                player::play_hurt_sound(g, &p);
                p.voice_override.set(was);
            }
        }
        _ => {}
    }
}
fn tell_particles(g: &Game, own: bool, kind: u8, at: Vector2, movement: Vector2, info: i32, who: u8) {
    note(g, "particles", &[own as i32 as f64, kind as f64, at.x as f64, at.y as f64, movement.x as f64, movement.y as f64, info as f64, who as f64]);
}

/// What an effect does with the tiles near it (`Spawn_DeadCellsFlint`, `Spawn_DeadCellsDownDashExplosion`, `Spawn_PaladinsHammerShockwave`,
/// `Spawn_StormLightning`): their dust is made here, where the code of the tiles is; what else rises from a tile the client makes, told by the
/// numbers from 200 on. The dice are the effects' own.
fn ground(g: &Game, kind: u8, s: &particle_orchestra_settings::Struct) {
    let Some(stream) = g.effects.stream() else { return };
    let (rand, mode) = (g.main.rand.get(), g.main.net_mode.get());
    g.main.rand.set(stream);
    g.main.net_mode.set(0);
    let (at, reach) = (s.position_in_world, s.movement_vector.x);
    let tile = |x: i32, y: i32| framing::get_tile_safely_i32_i32(g, x, y);
    let place = |v: f32| (v as i32) >> 4;
    // The dust `KillTile` gives, thrown up; how much there was.
    let dust = |x: i32, y: i32, power: f32| {
        let t = tile(x, y);
        let n = world_gen::kill_tile_get_tile_dust_amount(g, true, t);
        for k in 0..(2 * n - 1).max(0) {
            let d = g.main.dust.get().at(world_gen::kill_tile_make_tile_dust(g, x, y, t) as usize).get();
            let (first, mut v) = (k < n, d.velocity.get());
            v.y -= if first { 3.0 + power * 1.5 } else { 1.0 + power };
            v.y *= g.rand().next_double() as f32 * 0.75;
            d.velocity.set(v);
            if first {
                d.scale.set(d.scale.get() + power * 0.03);
            }
        }
        n
    };
    let floor = |x: i32, y: i32, dash: bool| {
        let (t, up) = (tile(x, y), tile(x, y - 1));
        let (m, k, u) = (&g.main, t.type_.get() as usize, up.type_.get() as usize);
        let (solid, top) = (m.tile_solid.get().at(k).get(), m.tile_solid_top.get().at(k).get());
        let framed = m.tile_frame_important.get().at(k).get();
        let own = if dash { !(top && t.frame_y.get() != 0) && !(framed && !top) } else { !top && !framed };
        tile::active(g, t) && solid && own && !(tile::active(g, up) && m.tile_solid.get().at(u).get() && !m.tile_solid_top.get().at(u).get())
    };
    match kind {
        35 | 41 => {
            let flint = kind == 41;
            let out = if flint { 3 } else { 0 };
            let (x0, x1) = (place(at.x - reach) - out, place(at.x + reach) + out);
            let (y0, y1) = (place(at.y - 160.0) - out, place(at.y + 160.0) + out);
            let (middle, far) = (x0 / 2 + x1 / 2, (reach as i32 / 2 + 8 * out) as f32);
            let up = if s.movement_vector.y == 0.0 { 1.0 } else { s.movement_vector.y };
            let mut any = false;
            for x in x0..=x1 {
                for y in y0..=y1 {
                    let (dx, dy) = (at.x - (x * 16) as f32, at.y - (y * 16) as f32);
                    if (dx * dx + dy * dy).sqrt() > far || !floor(x, y, !flint) {
                        continue;
                    }
                    any = true;
                    if flint && x <= x0 + 3 && x >= x0 - 3 && y <= y0 + 3 && y >= y1 - 3 {
                        continue;
                    }
                    let n = dust(x, y, 3.0);
                    if n > 0 && g.rand().next_i32(if flint { 2 } else { 3 }) != 0 {
                        let aside = (middle - x).abs() as f32 / 20.0;
                        let (right, more, code) = if flint { (20.0 * up, up, 200) } else { (20.0, (s.unique_info_piece == 1) as i32 as f32, 201) };
                        tell_particles(g, true, code, Vector2 { x: (x * 16) as f32 + right, y: (y * 16) as f32 }, Vector2 { x: aside, y: more }, 0, 0);
                    }
                }
            }
            if flint && any {
                tell_particles(g, true, 203, at, Vector2::default(), 0, 0);
            }
        }
        68 => {
            let (cx, cy) = (place(at.x), place(at.y));
            for x in cx - 3..=cx + 3 {
                for y in cy - 3..=cy + 3 {
                    if tile::active(g, tile(x, y)) && dust(x, y, 4.0) > 0 && g.rand().next_i32(2) != 0 {
                        let aside = ((cx - x).abs() / 3) as f32;
                        tell_particles(g, true, 202, Vector2 { x: (x * 16 + 20) as f32, y: (y * 16) as f32 }, Vector2 { x: aside, y: 0.0 }, 0, 0);
                    }
                }
            }
        }
        61 => {
            let all = &g.lightning_generator;
            let from = if s.index_of_player_who_invoked_this != 255 { all.lightning_strike_weapon.get() } else { all.storm_lightning.get() };
            let bolt = lightning_generator::generate_main_bolt_path(g, &from, reach as i32 as u32, at, None);
            let path = bolt.positions.get();
            let end = path.at(path.len() as usize - 1).get();
            let (cx, cy) = (place(end.x), place(end.y));
            for x in cx - 1..=cx + 1 {
                for y in cy - 1..=cy + 1 {
                    if !tile::active(g, tile(x, y)) {
                        continue;
                    }
                    dust(x, y, 3.0);
                    if tile(x, y).type_.get() == 5 {
                        burning_tree(g, x, y);
                    }
                }
            }
        }
        _ => {}
    }
    g.main.rand.set(rand);
    g.main.net_mode.set(mode);
}
fn burning_tree(g: &Game, x: i32, y: i32) {
    for k in 0..9 {
        let fire = k < 6;
        let at = Vector2 { x: (x * 16) as f32, y: (y * 16) as f32 };
        let d = crate::state::dust::new_dust_direct(g, at, 16, 16, if fire { 6 } else { 31 }, 0.0, 0.0, 0, Color::default(), 1.0);
        let (v, by) = (d.velocity.get(), if fire { 2.0 } else { 3.0 });
        d.velocity.set(Vector2 { x: v.x * by, y: v.y * by });
        d.fade_in.set(d.fade_in.get() + g.rand().next_double() as f32 + if fire { 0.0 } else { 1.0 });
        if fire {
            d.no_light_emittance.set(true);
        } else {
            d.no_gravity.set(true);
        }
    }
}

/// `FinalFractalHelper._fractalProfiles`: the sword, the length of its blade, its colour.
pub const FRACTALS: [(i32, f32, u8, u8, u8); 21] = [
    (65, 60.0, 236, 62, 192),
    (1123, 75.0, 255, 231, 69),
    (46, 65.0, 122, 66, 191),
    (121, 110.0, 254, 158, 35),
    (190, 105.0, 107, 203, 0),
    (368, 75.0, 236, 200, 19),
    (674, 75.0, 236, 200, 19),
    (273, 70.0, 179, 54, 201),
    (675, 70.0, 179, 54, 201),
    (2880, 70.0, 84, 234, 245),
    (989, 48.0, 91, 158, 232),
    (1826, 76.0, 252, 95, 4),
    (3063, 76.0, 254, 194, 250),
    (3065, 70.0, 237, 63, 133),
    (757, 70.0, 80, 222, 122),
    (155, 70.0, 56, 78, 210),
    (795, 72.0, 237, 28, 36),
    (3018, 75.0, 143, 215, 29),
    (4144, 45.0, 178, 255, 180),
    (3507, 45.0, 235, 166, 135),
    (4956, 86.0, 178, 255, 180),
];
pub struct Fractal {
    pub width: f32,
    pub color: Color,
}
pub fn fractal(sword: i32) -> Fractal {
    let f = FRACTALS.iter().find(|f| f.0 == sword).copied().unwrap_or((0, 50.0, 255, 255, 255));
    Fractal { width: f.1 / 2.0, color: Color::new_i32_i32_i32(f.2 as i32, f.3 as i32, f.4 as i32) }
}
impl Fractal {
    /// `StripDust`.
    pub fn dust(&self, g: &Game, at: Vector2, rotation: f32, _: Vector2) {
        let r = g.rand();
        if r.next_i32(9) != 0 {
            return;
        }
        for _ in 0..r.next_i32_i32(1, 4) {
            let white = (r.next_double() as f32) * 0.3;
            let d = crate::state::dust::new_dust_perfect(g, at, 278, None, 100, Color::lerp(self.color, Color::white(), white), 1.0);
            d.scale.set(0.4);
            d.fade_in.set(0.4 + (r.next_double() as f32) * 0.3);
            d.no_gravity.set(true);
            let push = 3.0 + (r.next_double() as f32) * 4.0;
            let (sin, cos) = (rotation as f64).sin_cos();
            let v = d.velocity.get();
            d.velocity.set(Vector2 { x: v.x + cos as f32 * push, y: v.y + sin as f32 * push });
        }
    }
}
