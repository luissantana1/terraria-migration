//! The players of the credits' scenes (`GameContent/Animations/Segments.cs`, `Actions.cs`; the scenes: `credits_scenes.rs`). The townspeople and
//! the player are the game's own, so their poses come from the game's own `FindFrame` and `PlayerFrame`: [`cast`] plays every part once, tick by
//! tick, before the roll needs it. What has no life of its own (drawings, emotes) is worked out while it is drawn ([`sprite_at`]).

use std::path::Path;

use crate::game::Game;
use crate::state::*;
use trs_worldgen::rt::{List, Ref, Str};
use trs_worldgen::vals::Vector2;

pub use crate::credits_scenes::SCENES;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Wait,
    /// `Fade` of a player or a sprite: to this opacity.
    Opacity(f32),
    /// `Fade` of an NPC: so much more `alpha` with every tick.
    Alpha(i32),
    LookAt(i32),
    Move([f32; 2]),
    Accelerate([f32; 2], [f32; 2]),
    Rotor([f32; 2], f32, [f32; 2]),
    ShowItem(i32),
    Blink,
    BunnyRest,
    Knock,
    PartyHat,
    AltTexture(i32),
    Variant(i32),
    /// `SimulateGravity`: velocity, gravity, turn per tick.
    Gravity([f32; 2], [f32; 2], f32),
    /// `SimulateGravity` of the bone that lands in the k-th direction (chance decides how it flies).
    Toss(i32),
    /// Rows of the sheet, each shown `each` ticks; `round`: from the start again.
    Frames { rows: &'static [i32], each: i32, gap: i32, round: bool },
    Frame(i32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Player,
    Npc(i32),
    Sprite { sheet: &'static str, src: [i32; 4], origin: [f32; 2], flip: bool, masked: bool },
    Emote { id: i32, flip: bool, velocity: [f32; 2] },
}

/// Something on stage from `at` for `lasts` ticks; each act: its delay, its length, and what it is.
#[derive(Debug)]
pub struct Segment {
    pub at: i32,
    pub lasts: i32,
    pub what: What,
    pub offset: [f32; 2],
    pub acts: &'static [(i32, i32, Act)],
}

/// The scene that follows the block of names `after`.
#[derive(Debug)]
pub struct Scene {
    pub after: &'static str,
    pub segments: &'static [Segment],
}

/// An NPC at one tick; the place is from the anchor of the roll to the top left of its hitbox.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub alpha: i32,
    pub frame: i32,
    pub direction: i32,
    pub sprite_direction: i32,
    pub rotation: f32,
    pub ai: [f32; 4],
    pub frame_counter: f64,
}

/// One NPC of a scene, for every tick it is on stage.
#[derive(Clone, Debug, Default)]
pub struct Actor {
    pub npc: i32,
    pub size: [i32; 2],
    pub scale: f32,
    pub color: [u8; 4],
    pub party_hat: bool,
    pub alt_texture: i32,
    pub variant: i32,
    pub poses: Vec<Pose>,
}

/// The player at one tick: the snapshot's own rows, and how much of him is seen.
#[derive(Clone, Debug, Default)]
pub struct PlayerPose {
    pub entity: Vec<u8>,
    pub side: Vec<u8>,
    pub beard: i32,
    pub opacity: f32,
}

/// Everybody who plays, in the order of the scenes' NPC segments.
#[derive(Clone, Debug, Default)]
pub struct Cast {
    pub actors: Vec<Actor>,
    pub player: Vec<PlayerPose>,
}

fn lerp(from: f32, to: f32, by: f32) -> f32 {
    from + (to - from) * by
}

fn part(t: f32, length: i32) -> f32 {
    (t / length as f32).clamp(0.0, 1.0)
}

fn moved(p: Vector2, by: [f32; 2]) -> Vector2 {
    Vector2 { x: p.x + by[0], y: p.y + by[1] }
}

fn vector(v: [f32; 2]) -> Vector2 {
    Vector2 { x: v[0], y: v[1] }
}

/// `Actions.NPCs.*.ApplyTo`, `n` ticks into an act of `length`.
fn act_npc(g: &Game, npc: &Ref<npc::Object>, act: Act, length: i32, passed: f32) {
    let n = passed.min(length as f32);
    let look = |x: f32| {
        if x != 0.0 {
            let d = if x > 0.0 { 1 } else { -1 };
            npc.sprite_direction.set(d);
            npc.direction.set(d);
        }
    };
    let ai = npc.ai.get();
    match act {
        Act::Alpha(by) => npc.alpha.set((npc.alpha.get() + if length == 0 { by } else { n as i32 * by }).clamp(0, 255)),
        Act::LookAt(d) => {
            npc.sprite_direction.set(d);
            npc.direction.set(d);
        }
        Act::Wait => npc.velocity.set(Vector2::zero()),
        Act::Move(v) => {
            npc.position.set(moved(npc.position.get(), [v[0] * n, v[1] * n]));
            npc.velocity.set(vector(v));
            look(v[0]);
        }
        Act::Accelerate(v, a) => {
            npc.position.set(moved(npc.position.get(), [0, 1].map(|k| v[k] * n + a[k] * (n * n * 0.5))));
            npc.velocity.set(vector([0, 1].map(|k| v[k] + a[k] * n)));
            look(v[0]);
        }
        Act::Rotor(radius, turn, by) => {
            let v = utils::rotated_by_vector2_f64_vector2(g, vector(radius), f64::from(turn * n), Vector2::zero());
            npc.position.set(moved(npc.position.get(), [v.x * by[0], v.y * by[1]]));
        }
        Act::ShowItem(item) => {
            if passed > length as f32 {
                if ai.at(0).get() == 23.0 {
                    npc.frame_counter.set(0.0);
                    (0..3).for_each(|k| ai.at(k).set(0.0));
                }
                return;
            }
            npc.velocity.set(Vector2::zero());
            npc.frame_counter.set(f64::from(n));
            ai.at(0).set(23.0);
            ai.at(1).set(length as f32 - n);
            ai.at(2).set(item as f32);
        }
        Act::Blink => {
            npc.velocity.set(Vector2::zero());
            ai.at(0).set(if passed > length as f32 { 0.0 } else { 1001.0 });
        }
        Act::BunnyRest => {
            let (mut row, mut left) = (10, n as i32);
            while left > 4 {
                left -= 4;
                row = (row + 1).min(13);
            }
            ai.at(0).set(21.0);
            ai.at(1).set(31.0);
            npc.frame_counter.set(f64::from(left));
            // The game counts frames in rows here, not in pixels.
            let mut f = npc.frame.get();
            f.y = row;
            npc.frame.set(f);
        }
        Act::Knock => {
            let bump = n as i32 % 60 / 4 <= 3;
            npc.position.set(moved(npc.position.get(), [if bump { -1.0 } else { 1.0 }, 0.0]));
            npc.velocity.set(vector([if bump { 0.75 } else { 0.0 }, 0.0]));
        }
        // Done once, when the act is bound; the others are not an NPC's.
        _ => {}
    }
}

fn play_npc(g: &Game, s: &Segment, type_: i32) -> Actor {
    let npc = npc::new(g);
    npc.is_a_bestiary_icon_dummy.set(true);
    npc::set_defaults(g, &npc, type_, npc_spawn_params::Struct { player_count_for_multiplayer_difficulty_override: Some(1), difficulty_override: Some(g.game_difficulty_level.classic.get()), ..Default::default() });
    for (_, _, act) in s.acts {
        match *act {
            Act::PartyHat => {
                npc.force_party_hat_on.set(true);
                npc::update_alt_texture(g, &npc);
            }
            Act::AltTexture(k) => npc.alt_texture.set(k),
            Act::Variant(k) => npc.town_npc_variation_index.set(k),
            _ => {}
        }
    }
    let (w, h, c) = (npc.width.get(), npc.height.get(), npc.color.get());
    let start = vector([s.offset[0] - w as f32 * 0.5, s.offset[1] - h as f32]);
    let mut a = Actor { npc: type_, size: [w, h], scale: npc.scale.get(), color: [c.r(), c.g(), c.b(), c.a()], party_hat: npc::uses_party_hat(g, &npc), alt_texture: npc.alt_texture.get(), variant: npc.town_npc_variation_index.get(), poses: Vec::new() };
    for t in 0..=s.lasts {
        npc.position.set(start);
        npc.alpha.set(0);
        npc.velocity.set(Vector2::zero());
        for &(delay, length, act) in s.acts.iter().filter(|a| t >= a.0) {
            act_npc(g, &npc, act, length, (t - delay) as f32);
        }
        // Who is not seen does not move his feet either.
        if npc.alpha.get() < 255 {
            npc::find_frame(g, &npc);
        }
        let (p, v, ai) = (npc.position.get(), npc.velocity.get(), npc.ai.get());
        a.poses.push(Pose {
            position: [p.x, p.y],
            velocity: [v.x, v.y],
            alpha: npc.alpha.get(),
            frame: npc.frame.get().y,
            direction: npc.direction.get(),
            sprite_direction: npc.sprite_direction.get(),
            rotation: npc.rotation.get(),
            ai: [0, 1, 2, 3].map(|k| ai.at(k).get()),
            frame_counter: npc.frame_counter.get(),
        });
    }
    a
}

fn bytes(f: impl FnOnce(List<u8>)) -> Vec<u8> {
    let l = List::new();
    f(l.clone());
    l.to_vec()
}

/// `PlayerSegment`: `p` plays with what he wears and empty hands.
fn play_player(g: &Game, s: &Segment, p: &Ref<player::Object>) -> Vec<PlayerPose> {
    g.main.player.get().at(0).set(p.clone());
    p.who_am_i.set(0);
    p.inventory.get().at(player::get_selected_item(g, p) as usize).set(Ref::new(item::Object::default()));
    let (looks, still) = (p.direction.get(), p.velocity.get());
    let mut out = Vec::new();
    for t in 0..=s.lasts {
        p.direction.set(looks);
        p.velocity.set(still);
        p.position.set(vector(s.offset));
        let mut opacity = 1.0;
        for &(delay, length, act) in s.acts.iter().filter(|a| t >= a.0) {
            let n = ((t - delay) as f32).min(length as f32);
            match act {
                Act::Opacity(to) => opacity = if length == 0 { to } else { lerp(opacity, to, part(n, length)) },
                Act::Wait => p.velocity.set(Vector2::zero()),
                Act::LookAt(d) => p.direction.set(d),
                Act::Accelerate(v, a) => {
                    p.position.set(moved(p.position.get(), [0, 1].map(|k| v[k] * n + a[k] * (n * n * 0.5))));
                    p.velocity.set(vector([0, 1].map(|k| v[k] + a[k] * n)));
                    if v[0] != 0.0 {
                        p.direction.set(if v[0] > 0.0 { 1 } else { -1 });
                    }
                }
                _ => {}
            }
        }
        player::reset_effects(g, p);
        player::reset_visible_accessories(g, p);
        player::update_misc_counter(g, p);
        player::update_dyes(g, p);
        player::player_frame(g, p);
        p.position.set(moved(p.position.get(), [-((p.width.get() / 2) as f32), -(p.height.get() as f32)]));
        let (e, side) = (host_write::player_row(g, 0), host_write::player_snap_of(g, 0));
        (e.prev_x.set(e.x.get()), e.prev_y.set(e.y.get()));
        out.push(PlayerPose { entity: bytes(|b| host_write_entity_snap::write(g, &e, b)), side: bytes(|b| host_write_player_snap::write(g, &side, b)), beard: i32::from(p.beard.get()), opacity });
    }
    out
}

/// Plays every scene once. `character`: the file of the character that was last chosen; without one it is who a new game has. Needs a thread with
/// a big stack, as every start of the game does.
pub fn cast(save_folder: &str, character: Option<&Path>) -> Cast {
    let g = Game::start(save_folder);
    g.initialize(crate::given::clock_random());
    // A game that has just started is a server, and a server has no looks.
    g.main.net_mode.set(0);
    g.main.ded_serv.set(false);
    g.main.game_menu.set(true);
    let mut out = Cast::default();
    for s in SCENES.iter().flat_map(|s| s.segments) {
        match s.what {
            What::Npc(type_) => out.actors.push(play_npc(&g, s, type_)),
            What::Player => {
                let chosen = character.map(|f| crate::files::load_player(&g, &Str::new(&f.to_string_lossy())).player_file_data_player.get());
                out.player = play_player(&g, s, &chosen.unwrap_or_else(|| player::new(&g)));
            }
            _ => {}
        }
    }
    out
}

/// How one bone flies: `SimulateGravity`'s velocity and turn.
pub type Flight = ([f32; 2], f32);

/// `LooseSprite` after its acts: where it is from its offset, its turn, its opacity and its part of the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loose {
    pub position: [f32; 2],
    pub rotation: f32,
    pub opacity: f32,
    pub src: [i32; 4],
}

/// `Actions.Sprites.*.ApplyTo` of a sprite segment, `t` ticks after its start. `flight` is the bone's own.
pub fn sprite_at(s: &Segment, src: [i32; 4], t: i32, flight: Flight) -> Loose {
    let mut l = Loose { position: [0.0; 2], rotation: 0.0, opacity: 1.0, src };
    for &(delay, length, act) in s.acts.iter().filter(|a| t >= a.0) {
        let n = ((t - delay) as f32).min(length as f32);
        let mut fly = |v: [f32; 2], a: [f32; 2], turn: f32| {
            l.position = [0, 1].map(|k| l.position[k] + (v[k] * n + a[k] * (n * n)));
            l.rotation += turn * n;
        };
        match act {
            Act::Opacity(to) => l.opacity = if length == 0 { to } else { lerp(l.opacity, to, part(n, length)) },
            Act::Gravity(v, a, turn) => fly(v, a, turn),
            Act::Toss(_) => fly(flight.0, [0.0, 0.1], flight.1),
            Act::Frame(row, gap) => (l.src[0], l.src[1]) = (0, (l.src[3] + gap) * row),
            Act::Frames { rows, each, gap, round } => {
                // A sequence that goes round counts from the start of the whole segment.
                let k = if round { t % (each * rows.len() as i32) / each } else { (n / each as f32) as i32 };
                (l.src[0], l.src[1]) = (0, (l.src[3] + gap) * rows[(k as usize).min(rows.len() - 1)]);
            }
            _ => {}
        }
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_plays_his_part_with_the_games_own_frames() {
        let dir = std::env::temp_dir().join(format!("trs-credits-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let folder = dir.to_string_lossy().into_owned();
        let new = crate::files::NewCharacter { name: "Anna".into(), hair: 5, colors: [[1, 2, 3, 255]; 7], life_and_mana: Some((100, 20)), ..Default::default() };
        let play = |f: Option<String>| {
            let folder = folder.clone();
            std::thread::Builder::new().stack_size(1 << 28).spawn(move || cast(&folder, f.as_deref().map(Path::new))).unwrap().join().unwrap()
        };
        let c = play(None);
        // The character that was chosen plays, with the same steps.
        let anna = play(Some(crate::files::new_character(&dir, &new).unwrap().path));
        assert_eq!(anna.actors.iter().map(|a| &a.poses).collect::<Vec<_>>(), c.actors.iter().map(|a| &a.poses).collect::<Vec<_>>());
        assert_eq!(anna.player.iter().map(|p| p.opacity).collect::<Vec<_>>(), c.player.iter().map(|p| p.opacity).collect::<Vec<_>>());
        assert_ne!(anna.player[100].side, c.player[100].side);
        let _ = std::fs::remove_dir_all(&dir);
        let parts: Vec<&Segment> = SCENES.iter().flat_map(|s| s.segments).filter(|s| matches!(s.what, What::Npc(_))).collect();
        assert_eq!(parts.len(), c.actors.len());
        for (s, a) in parts.iter().zip(&c.actors) {
            assert_eq!(a.poses.len() as i32, s.lasts + 1);
            assert!(a.poses.iter().any(|p| p.alpha == 0), "{} is never fully seen", a.npc);
            assert!(a.poses.iter().all(|p| (0..60).contains(&p.frame)), "{} {:?}", a.npc, a.poses.iter().map(|p| p.frame).max());
        }
        // The Guide of the first scene walks in from the left, waits, and runs away from the door.
        let guide = &c.actors[0];
        assert_eq!((guide.npc, guide.poses[30].sprite_direction, guide.poses[250].sprite_direction), (22, 1, -1));
        assert!(guide.poses[1..60].iter().any(|p| p.frame != guide.poses[100].frame));
        // The player falls from the sky: his row says so.
        assert!(c.player.len() > 400 && c.player[0].opacity == 0.0 && c.player[100].opacity == 1.0);
        assert_eq!(c.actors.iter().filter(|a| a.party_hat).count(), 11);
    }
}
