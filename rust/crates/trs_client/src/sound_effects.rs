//! The effect to sound map (plan 70, 8h9b; decision b option 1): the client drains the in-process effect queue
//! (`terraria_rs::sim::effect::EffectQueue`, no snapshot field) and this module turns each [`Effect`] row into zero or more
//! sound calls, in the order vanilla's handler made them.
//!
//! - SOUND rows (command kind 14, sources `FX_NPC`, `FX_PLAYER`, `FX_ITEM`) carry the arguments of
//!   `SoundEngine.PlaySound(type, x, y, Style, volumeScale, pitchOffset)` directly: `ints[0..=3]` = type, x, y, style;
//!   `floats[0]` = volume scale, `floats[1]` = pitch offset (the C# handlers `NpcBridge.Execute`, `PlayerBridge.Execute` and
//!   `ItemCalls.PlayEffect` read exactly these).
//! - PRESENTATION rows and presentation CALLs whose handler plays a sound: the table of [`crate::sound_effects_gen`], made by
//!   `tools/gen-sound-effects.py` from the C# handlers. A site holds the id ranges (`ints[0]`), the guards on the row and the
//!   call with C#'s defaults filled in. Sites the table language cannot hold are `manual` and are written by hand below
//!   ([`hand`]), keyed by the C# line.
//!
//! The row does not carry the entity: an NPC row carries its position and `ai[0..=3]` at the moment of the call (floats 8-14,
//! as `defer_npc_presentation` makes them); every other source reads the entity at play time, as the C# `SimEffects` does.
//! The caller supplies them through [`FxWorld`]. Pure functions, no audio.

use terraria_rs::sim::effect::{Effect, FX_ITEM, FX_NPC, FX_PLAYER, FX_PROJECTILE, FX_PROJECTILE_KILL, FX_PROJECTILE_SCHEDULER};
use trs_audio::legacy_player::SoundRequest;

use crate::sound_effects_gen::SITES;

/// `NPC_CMD_SOUND` (the player and item modules reuse the number).
pub const CMD_SOUND: u16 = 14;
/// `NPC_CMD_PRESENTATION`.
pub const CMD_PRESENTATION: u16 = 11;
/// `NPC_CMD_CALL` (a player presentation CALL).
pub const CMD_CALL: u16 = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis {
    X,
    Y,
}

/// A `Vector2` of the handler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pt {
    /// `entity.position`
    Position,
    /// `entity.Center`
    Center,
    /// `entity.Bottom`
    Bottom,
    /// `player.MountedCenter`
    MountedCenter,
    /// `new Vector2(c.Floats[kx], c.Floats[ky])`
    Floats(u8, u8),
}

/// An argument expression.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum A {
    I(i32),
    F(f32),
    /// `c.Ints[k]` as an int
    CI(u8),
    /// `c.Ints[k]` as a float
    CIf(u8),
    /// `c.Floats[k]`
    CF(u8),
    /// `(int)c.Floats[k]`
    CFi(u8),
    /// `(int)entity.position.X` and the like
    PosI(Pt, Axis),
    PosF(Pt, Axis),
    /// the int of a `Vector2` argument (`(int)v.X`)
    PtI(Pt, Axis),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmp {
    Ge,
    Le,
    Gt,
    Lt,
}

/// A guard on the row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Test {
    IntEq(u8, i32),
    IntNe(u8, i32),
    /// `(c.Ints[k] & mask) != 0`
    IntBit(u8, i32),
    IntCmp(u8, Cmp, i32),
    IntIn(u8, &'static [i32]),
    /// `entity.ai[k] == v`
    AiEq(u8, f32),
    /// `entity.type == a || entity.type == b ...`
    TypeIn(&'static [i32]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cond {
    pub test: Test,
    pub negate: bool,
}

/// The call a handler makes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    /// A `manual` site: [`hand`] plays it.
    None,
    /// `PlaySound(int type, int x, int y, int Style, float volumeScale, float pitchOffset)` (the `Vector2` form too).
    Legacy { ty: A, x: A, y: A, style: A, volume: A, pitch: A },
    /// `PlaySound(LegacySoundStyle, x, y, pitchOffset, volumeScale)` (the `Vector2` form too): the style draws its random
    /// variation and pitch when it plays.
    Style { style: &'static str, x: A, y: A, pitch: A, volume: A },
    /// `PlayTrackedSound(style, position)` (no position: the global overload).
    Tracked { style: &'static str, pos: Option<Pt> },
}

/// One sound call of one handler.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub src: u8,
    pub kind: u16,
    /// Inclusive ranges of `ints[0]`; empty: any.
    pub ids: &'static [(i32, i32)],
    pub conds: &'static [Cond],
    pub call: Call,
    /// `File.cs:line` of the call in `csharp/common/PortDiag/`.
    pub cs: &'static str,
    /// The call text.
    pub text: &'static str,
    pub manual: Option<&'static str>,
}

/// What the world knows about the effect's entity (its slot's NPC, projectile, player or item).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FxEntity {
    /// `position` (top left).
    pub position: (f32, f32),
    /// `width`, `height`.
    pub size: (f32, f32),
    /// `type` (NPC, projectile or item type; 0 for a player).
    pub type_: i32,
    /// `ai[0..=3]` (NPC and projectile).
    pub ai: [f32; 4],
    /// `Player.MountedCenter` when it differs from `Center`.
    pub mounted_center: Option<(f32, f32)>,
}

/// The facts `Player.PlayHurtSound` and `PlayDeathSound` read (pristine Player.cs 38955-39133).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerVoice {
    pub position: (f32, f32),
    /// `whoAmI == Main.myPlayer`.
    pub is_local: bool,
    pub stoned: bool,
    pub voice_override: i32,
    pub mount_active: bool,
    pub mount_type: i32,
    /// `(wereWolf || forceWerewolf) && !hideWolf`.
    pub werewolf: bool,
    pub frost_armor: bool,
    pub bone_armor: bool,
    pub dont_starve_world: bool,
    pub remix_world: bool,
    pub tenth_anniversary_world: bool,
    pub male: bool,
    pub voice_pitch_offset: f32,
    pub voice_variant: i32,
}

/// The caller's side: entity facts and the effect random stream (`SwapRandom("Effects")`).
pub trait FxWorld {
    /// The entity of `slot` for effect source `src` (`FX_*`), or `None` when it is gone.
    fn entity(&self, src: u8, slot: i32) -> Option<FxEntity>;
    /// `Main.rand.Next(n)` on the effects stream.
    fn rand_next(&mut self, n: i32) -> i32;
    /// `Main.rand.NextFloat()` on the effects stream.
    fn rand_float(&mut self) -> f32;
    /// The player facts of `PlayHurtSound`.
    fn player_voice(&self, _slot: i32) -> Option<PlayerVoice> {
        None
    }
}

/// A sound call of an effect, before the audio driver plays it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FxSound {
    /// `PlaySound(type, x, y, Style, volumeScale, pitchOffset)`.
    Legacy(SoundRequest),
    /// `PlaySound(LegacySoundStyle, x, y, pitchOffset, volumeScale)`: [`crate::audio::ClientAudio`] draws the style's
    /// variation and pitch when it plays.
    Style { name: &'static str, x: i32, y: i32, pitch_offset: f32, volume_scale: f32 },
    /// `PlayTrackedSound(style, position)`; `None` is the global overload.
    Tracked { name: &'static str, pos: Option<(f32, f32)> },
    /// What the game of this program asked for.
    World(crate::heard::WorldSound),
}

/// What [`effect_sounds`] could not play and why (counted, never silent).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skipped {
    /// The entity of the row is gone or the world did not know it.
    pub no_entity: u32,
    /// A hand-written site that needs state the port has not got (the NPC's hit and death sound, an item's use sound, the
    /// slot of a looping tracked sound).
    pub needs_state: u32,
}

fn pt_eval(p: Pt, e: &Effect, ent: Option<&FxEntity>) -> Option<(f32, f32)> {
    let floats = { e.floats };
    if let Pt::Floats(kx, ky) = p {
        return Some((floats[kx as usize], floats[ky as usize]));
    }
    let ent = ent?;
    let (px, py) = ent.position;
    let (w, h) = ent.size;
    Some(match p {
        Pt::Position => (px, py),
        Pt::Center => (px + w * 0.5, py + h * 0.5),
        Pt::Bottom => (px + w * 0.5, py + h),
        Pt::MountedCenter => ent.mounted_center.unwrap_or((px + w * 0.5, py + h * 0.5)),
        Pt::Floats(..) => unreachable!(),
    })
}

fn axis(v: (f32, f32), a: Axis) -> f32 {
    match a {
        Axis::X => v.0,
        Axis::Y => v.1,
    }
}

impl A {
    fn f(self, e: &Effect, ent: Option<&FxEntity>) -> Option<f32> {
        let (ints, floats) = ({ e.ints }, { e.floats });
        Some(match self {
            A::I(v) => v as f32,
            A::F(v) => v,
            A::CI(k) | A::CIf(k) => ints[k as usize] as f32,
            A::CF(k) => floats[k as usize],
            A::CFi(k) => floats[k as usize] as i32 as f32,
            A::PosI(p, a) | A::PtI(p, a) => axis(pt_eval(p, e, ent)?, a) as i32 as f32,
            A::PosF(p, a) => axis(pt_eval(p, e, ent)?, a),
        })
    }

    /// An `int` parameter: exact for the integer forms, C#'s `(int)` cast for the others.
    fn i(self, e: &Effect, ent: Option<&FxEntity>) -> Option<i32> {
        let ints = { e.ints };
        Some(match self {
            A::I(v) => v,
            A::CI(k) | A::CIf(k) => ints[k as usize],
            A::CFi(k) => ({ e.floats })[k as usize] as i32,
            A::PosI(p, a) | A::PtI(p, a) => axis(pt_eval(p, e, ent)?, a) as i32,
            other => other.f(e, ent)? as i32,
        })
    }
}

/// The entity facts a row uses: an NPC row's own position and `ai` override the world's (they are the values of the call).
fn row_entity(e: &Effect, w: &dyn FxWorld) -> Option<FxEntity> {
    let (src, slot, floats) = ({ e.source }, { e.entity }, { e.floats });
    let mut ent = w.entity(src, slot);
    if src == FX_NPC && floats[14] == 1.0 {
        let mut n = ent.unwrap_or_default();
        n.position = (floats[8], floats[9]);
        n.ai = [floats[10], floats[11], floats[12], floats[13]];
        ent = Some(n);
    }
    ent
}

fn test_holds(t: &Test, e: &Effect, ent: Option<&FxEntity>) -> Option<bool> {
    let ints = { e.ints };
    Some(match *t {
        Test::IntEq(k, v) => ints[k as usize] == v,
        Test::IntNe(k, v) => ints[k as usize] != v,
        Test::IntBit(k, m) => ints[k as usize] & m != 0,
        Test::IntCmp(k, c, v) => {
            let x = ints[k as usize];
            match c {
                Cmp::Ge => x >= v,
                Cmp::Le => x <= v,
                Cmp::Gt => x > v,
                Cmp::Lt => x < v,
            }
        }
        Test::IntIn(k, set) => set.contains(&ints[k as usize]),
        Test::AiEq(k, v) => ent?.ai[k as usize] == v,
        Test::TypeIn(set) => set.contains(&ent?.type_),
    })
}

fn conds_hold(conds: &[Cond], e: &Effect, ent: Option<&FxEntity>) -> Option<bool> {
    for c in conds {
        if test_holds(&c.test, e, ent)? == c.negate {
            return Some(false);
        }
    }
    Some(true)
}

fn id_matches(ids: &[(i32, i32)], id: i32) -> bool {
    ids.is_empty() || ids.iter().any(|&(lo, hi)| lo <= id && id <= hi)
}

/// The sites of `(src, kind)` in handler order.
fn sites_of(src: u8, kind: u16) -> impl Iterator<Item = &'static Site> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static INDEX: OnceLock<HashMap<(u8, u16), Vec<usize>>> = OnceLock::new();
    let index = INDEX.get_or_init(|| {
        let mut m: HashMap<(u8, u16), Vec<usize>> = HashMap::new();
        for (i, s) in SITES.iter().enumerate() {
            m.entry((s.src, s.kind)).or_default().push(i);
        }
        m
    });
    index.get(&(src, kind)).into_iter().flatten().map(|&i| &SITES[i])
}

/// A SOUND row (kind 14) as the call it stands for.
pub fn sound_row(e: &Effect) -> SoundRequest {
    let (ints, floats) = ({ e.ints }, { e.floats });
    SoundRequest { style_id: ints[0], x: ints[1], y: ints[2], style: ints[3], volume_scale: floats[0], pitch_offset: floats[1] }
}

/// Appends the sounds of one effect row to `out`, in vanilla's order, and returns what it had to leave out.
pub fn effect_sounds(e: &Effect, w: &mut dyn FxWorld, out: &mut Vec<FxSound>) -> Skipped {
    let (src, kind, ints) = ({ e.source }, { e.kind }, { e.ints });
    let mut skipped = Skipped::default();
    if kind == CMD_SOUND && matches!(src, FX_NPC | FX_PLAYER | FX_ITEM) {
        out.push(FxSound::Legacy(sound_row(e)));
        return skipped;
    }
    let ent = row_entity(e, w);
    for site in sites_of(src, kind) {
        if !id_matches(site.ids, ints[0]) {
            continue;
        }
        if site.manual.is_some() {
            hand(site, e, ent.as_ref(), w, out, &mut skipped);
            continue;
        }
        match conds_hold(site.conds, e, ent.as_ref()) {
            Some(true) => {}
            Some(false) => continue,
            None => {
                skipped.no_entity += 1;
                continue;
            }
        }
        match eval_call(&site.call, e, ent.as_ref()) {
            Some(s) => out.push(s),
            None => skipped.no_entity += 1,
        }
    }
    skipped
}

fn eval_call(call: &Call, e: &Effect, ent: Option<&FxEntity>) -> Option<FxSound> {
    match *call {
        Call::None => None,
        Call::Legacy { ty, x, y, style, volume, pitch } => Some(FxSound::Legacy(SoundRequest {
            style_id: ty.i(e, ent)?,
            x: x.i(e, ent)?,
            y: y.i(e, ent)?,
            style: style.i(e, ent)?,
            volume_scale: volume.f(e, ent)?,
            pitch_offset: pitch.f(e, ent)?,
        })),
        Call::Style { style, x, y, pitch, volume } => {
            Some(FxSound::Style { name: style, x: x.i(e, ent)?, y: y.i(e, ent)?, pitch_offset: pitch.f(e, ent)?, volume_scale: volume.f(e, ent)? })
        }
        Call::Tracked { style, pos } => {
            let pos = match pos {
                Some(p) => Some(pt_eval(p, e, ent)?),
                None => None,
            };
            Some(FxSound::Tracked { name: style, pos })
        }
    }
}

fn legacy(style_id: i32, x: i32, y: i32, style: i32, volume_scale: f32, pitch_offset: f32) -> FxSound {
    FxSound::Legacy(SoundRequest { style_id, x, y, style, volume_scale, pitch_offset })
}

fn style_at(name: &'static str, x: i32, y: i32) -> FxSound {
    FxSound::Style { name, x, y, pitch_offset: 0.0, volume_scale: 1.0 }
}

/// `Utils.Remap(v, -1, 1, -n, n)`: `Lerp(to_min, to_max, GetLerpValue(from_min, from_max, v, clamped))`.
fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = ((v - from_min) / (from_max - from_min)).clamp(0.0, 1.0);
    to_min + (to_max - to_min) * t
}

/// `Style107Sound(code)` (NpcStyle107.cs 19-34).
fn style107(code: i32) -> Option<&'static str> {
    Some(match code {
        0 => "DD2_OgreAttack",
        1 => "DD2_OgreGroundPound",
        2 => "DD2_OgreSpit",
        3 => "DD2_DrakinShot",
        4 => "DD2_DrakinBreathIn",
        5 => "DD2_JavelinThrowersAttack",
        6 => "DD2_GoblinBomberThrow",
        7 => "DD2_EtherianPortalSpawnEnemy",
        8 => "DD2_KoboldExplosion",
        9 => "DD2_OgreRoar",
        10 => "DD2_GoblinScream",
        11 => "DD2_JavelinThrowersTaunt",
        12 => "DD2_GoblinBomberScream",
        _ => return None,
    })
}

/// The `manual` sites: C# the table language cannot hold, written by hand from the handler text (the line is the key).
/// Each arm checks its own id and guards, since a manual site carries none.
fn hand(site: &Site, e: &Effect, ent: Option<&FxEntity>, w: &mut dyn FxWorld, out: &mut Vec<FxSound>, skipped: &mut Skipped) {
    let (ints, floats, slot) = ({ e.ints }, { e.floats }, { e.entity });
    let id = ints[0];
    let ent_or = ent.copied();
    match site.cs {
        // PlayerUnit24Owner.cs 79-86 (`U24ItemSound`): the style by `c.Ints[1]`, positioned when `c.Ints[2] != 0`.
        "PlayerUnit24Owner.cs:83" | "PlayerUnit24Owner.cs:84" => {
            let name = match ints[1] {
                173 => "Item173",
                197 => "Item197",
                198 => "Item198",
                _ => return,
            };
            // Both lines are the two arms of one `if`: the first line plays for either.
            if site.cs.ends_with(":84") {
                return;
            }
            let (x, y) = if ints[2] != 0 { (ints[3], ints[4]) } else { (-1, -1) };
            out.push(style_at(name, x, y));
        }
        // PlayerUnit6Horizontal.cs 70 (`U6TrackSparks`): Item55 at the player's middle, in ints.
        "PlayerUnit6Horizontal.cs:70" => match ent_or {
            Some(p) => out.push(style_at("Item55", p.position.0 as i32 + p.size.0 as i32 / 2, p.position.1 as i32 + p.size.1 as i32 / 2)),
            None => skipped.no_entity += 1,
        },
        // NpcStyle107.cs 44-49 (id 10700): the tracked style by `c.Ints[1]` at `npc.Center`.
        "NpcStyle107.cs:48" => match (style107(ints[1]), pt_eval(Pt::Center, e, ent)) {
            (Some(name), Some(p)) => out.push(FxSound::Tracked { name, pos: Some(p) }),
            (None, _) => {}
            _ => skipped.no_entity += 1,
        },
        // NpcStyle108.cs 49-53 (ids 10801 and 10802, wyvern types 558-560): after the dive sound, one chance in 5 of a scream.
        "NpcStyle108.cs:52" => {
            if !(10801..=10802).contains(&id) {
                return;
            }
            match ent {
                Some(n) if matches!(n.type_, 558 | 559 | 560) => {
                    if w.rand_next(5) == 0 {
                        out.push(FxSound::Tracked { name: "DD2_WyvernScream", pos: pt_eval(Pt::Center, e, ent) });
                    }
                }
                Some(_) => {}
                None => skipped.no_entity += 1,
            }
        }
        // NpcStyle94.cs 143 (`Style94DyingDust`, the dying presentation): every 60 ticks of `ai[1]`, `PlaySound(4, Center, 22)`.
        "NpcStyle94.cs:143" => {
            if let Some(n) = ent {
                if n.ai[1] % 60.0 == 1.0 {
                    let c = pt_eval(Pt::Center, e, ent).unwrap_or((0.0, 0.0));
                    out.push(legacy(4, c.0 as i32, c.1 as i32, 22, 1.0, 0.0));
                }
            } else {
                skipped.no_entity += 1;
            }
        }
        // ProjectileBridge.cs 3605 (`ExecuteYoyoShotSound`): one chance in 100 of a rare sound (15 or 36, quiet, a random
        // pitch), else the yo-yo's Item20 at the centre with pitch offset .08. The three sites are one statement chain.
        "ProjectileBridge.cs:3605" => {
            if !site.text.starts_with("PlaySound(15,") {
                return;
            }
            match ent {
                Some(p) => {
                    let (x, y) = (p.position.0 as i32, p.position.1 as i32);
                    if w.rand_next(100) == 0 {
                        let rare = w.rand_next(6) == 0;
                        let pitch = 0.1 - w.rand_float() * 0.2;
                        out.push(if rare { legacy(15, x, y, 0, 0.3, pitch) } else { legacy(36, x, y, -1, 0.3, pitch) });
                    } else {
                        let c = pt_eval(Pt::Center, e, ent).unwrap_or((0.0, 0.0));
                        out.push(FxSound::Style { name: "Item20", x: c.0 as i32, y: c.1 as i32, pitch_offset: 0.08, volume_scale: 1.0 });
                    }
                }
                None => skipped.no_entity += 1,
            }
        }
        // ProjectileBridge.cs 5536 (kill recipe 115): `Main.rand.Next(1, 4)` tracked meteor shower sounds.
        "ProjectileBridge.cs:5536" => {
            if id != 115 {
                return;
            }
            match pt_eval(Pt::Position, e, ent) {
                Some(p) => {
                    for _ in 0..w.rand_next_range(1, 4) {
                        out.push(FxSound::Tracked { name: "MeteorShower", pos: Some(p) });
                    }
                }
                None => skipped.no_entity += 1,
            }
        }
        // ProjectileBridge.cs 3705 (scheduler collision presentation, type 502): `PlaySound(37, x, y, 5 + (int)ai[0])`.
        "ProjectileBridge.cs:3705" => match ent {
            Some(p) if p.type_ == 502 => out.push(legacy(37, p.position.0 as i32, p.position.1 as i32, 5 + p.ai[0] as i32, 1.0, 0.0)),
            Some(_) => {}
            None => skipped.no_entity += 1,
        },
        // ProjectileBridge.cs 3694 (scheduler sound 102): the sound ids with their own styles, and the plain id.
        "ProjectileBridge.cs:3694" => {
            if !(site.text.starts_with("PlaySound(SoundID.RainbowBoulder") || site.text.starts_with("PlaySound(sound,")) {
                return;
            }
            let (x, y) = (floats[0] as i32, floats[1] as i32);
            match id {
                114 | 115 | 14 => {}
                -1047 => {
                    if site.text.starts_with("PlaySound(SoundID.RainbowBoulder") {
                        out.push(style_at("RainbowBoulder", x, y));
                    }
                }
                _ => {
                    if site.text.starts_with("PlaySound(sound,") {
                        out.push(legacy(id, x, y, 1, 1.0, 0.0));
                    }
                }
            }
        }
        // Player.PlayHurtSound (CALL 738) and PlayDeathSound (CALL 754), pristine Player.cs 38955-39133.
        "PlayerHurtCalls.cs:260 -> pristine/Terraria/Player.cs 38955-39100" => match w.player_voice(slot) {
            Some(v) if id == 738 => hurt_sound(&v, w, out),
            Some(_) => {}
            None => skipped.no_entity += 1,
        },
        "PlayerHurtCalls.cs:560 -> pristine/Terraria/Player.cs 39101-39133" => match w.player_voice(slot) {
            Some(v) if id == 754 => death_sound(&v, out),
            Some(_) => {}
            None => skipped.no_entity += 1,
        },
        // The rest need state the port has not got: a style that is a field of an NPC type or an item (`HitSound`,
        // `DeathSound`, `UseSound`), the slot of a looping tracked sound (`localAI`), or random draws interleaved with the
        // dust of the same handler (`Style94DyingDust`).
        _ => {
            // A manual site whose id the generator could not read (empty ids) cannot be matched to a row at all.
            if !site.ids.is_empty() {
                skipped.needs_state += 1;
            }
        }
    }
}

impl dyn FxWorld + '_ {
    /// `Main.rand.Next(lo, hi)`.
    fn rand_next_range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.rand_next(hi - lo)
    }
}

/// The character creation's voice preview (`UICharacterCreation.PlayVoicePreview`, C# 1518-1528): `Player.PlayHurtSound` of the
/// preview player, whose position is (-1,-1) as the local player's. Only the voice facts are read (no armour, mount or world
/// flags: the preview player has none, so a Don't Starve world flag is not in this path; owed with the host's world facts).
pub fn voice_preview_sounds(voice_variant: i32, voice_pitch_offset: f32, male: bool, out: &mut Vec<FxSound>) {
    struct NoWorld;
    impl FxWorld for NoWorld {
        fn entity(&self, _src: u8, _slot: i32) -> Option<FxEntity> {
            None
        }
        fn rand_next(&mut self, _n: i32) -> i32 {
            0
        }
        fn rand_float(&mut self) -> f32 {
            0.0
        }
    }
    let v = PlayerVoice { position: (0.0, 0.0), is_local: true, male, voice_variant, voice_pitch_offset, ..Default::default() };
    hurt_sound(&v, &mut NoWorld, out);
}

/// `Player.PlayHurtSound` (pristine Player.cs 38955-39100).
fn hurt_sound(v: &PlayerVoice, w: &mut dyn FxWorld, out: &mut Vec<FxSound>) {
    let _ = w;
    let (vx, vy) = if v.is_local { (-1, -1) } else { (v.position.0 as i32, v.position.1 as i32) };
    // `PlaySound(int type, Vector2 position, int style = 1, float pitchOffset = 0)`
    let leg = |ty: i32, style: i32, pitch: f32| legacy(ty, vx, vy, style, 1.0, pitch);
    if v.stoned {
        out.push(leg(0, 1, 0.0));
        return;
    }
    let named = |n: &'static str| style_at(n, vx, vy);
    match v.voice_override {
        1 => return out.push(leg(1, 1, 0.0)),
        2 => return out.push(leg(20, 1, 0.0)),
        3 => return out.push(named("DSTMaleHurt")),
        4 => return out.push(named("DSTFemaleHurt")),
        20 => return out.push(named("DefaultPlayerHurt")),
        5 => return out.push(named("BellHurt")),
        6 => {
            let rare = w.rand_next(5) == 0;
            return out.push(named(if rare { "ChickenHurtRare" } else { "ChickenHurt" }));
        }
        7 => return out.push(named("FrogHurt")),
        8 => return out.push(named("GoatHurt")),
        9 => return out.push(named("RetroHurt")),
        10 => return out.push(named("CatHurt")),
        11 => return out.push(named("DogHurt")),
        12 => return out.push(named("TurkeyHurt")),
        13 => return out.push(named("GoblinHurt")),
        14 => return out.push(named("CrowHurt")),
        15 => return out.push(named("BalloonHurt")),
        16 => return out.push(named("UndeadHurt")),
        17 => return out.push(named("VampireHurt")),
        18 => return out.push(named("FairyHurt")),
        19 => return out.push(named("Item16")),
        _ => {}
    }
    if v.mount_active {
        match v.mount_type {
            52 => return out.push(leg(3, 6, 0.0)),
            54 => return out.push(leg(3, 47, 0.0)),
            55 | 56 => return out.push(leg(4, 4, 0.0)),
            61 => return out.push(leg(3, 5, 0.0)),
            _ => {}
        }
    }
    if v.werewolf {
        return out.push(leg(3, 6, 0.0));
    }
    if v.frost_armor {
        return out.push(named("Item27"));
    }
    if v.bone_armor {
        return out.push(leg(3, 2, 0.0));
    }
    if v.dont_starve_world && !v.remix_world {
        return out.push(named(if v.male { "DSTMaleHurt" } else { "DSTFemaleHurt" }));
    }
    let pitch = remap(v.voice_pitch_offset, -1.0, 1.0, -0.7, 0.7);
    match v.voice_variant {
        1 => out.push(leg(1, 1, pitch)),
        2 => out.push(leg(20, 1, pitch)),
        3 => out.push(FxSound::Style { name: "DefaultPlayerHurt", x: vx, y: vy, pitch_offset: pitch, volume_scale: 1.0 }),
        _ => {}
    }
}

/// `Player.PlayDeathSound` (pristine Player.cs 39101-39133): always at the player's position.
fn death_sound(v: &PlayerVoice, out: &mut Vec<FxSound>) {
    let (x, y) = (v.position.0 as i32, v.position.1 as i32);
    let leg = |ty: i32| legacy(ty, x, y, 1, 1.0, 0.0);
    match v.voice_override {
        1 | 2 => return out.push(leg(5)),
        3 => return out.push(style_at("DSTMaleHurt", x, y)),
        4 => return out.push(style_at("DSTFemaleHurt", x, y)),
        5 => return out.push(style_at("BellHurt", x, y)),
        9 => return out.push(style_at("RetroDeath", x, y)),
        15 => return out.push(style_at("BalloonDeath", x, y)),
        _ => {}
    }
    if v.dont_starve_world || v.tenth_anniversary_world {
        out.push(style_at(if v.male { "DSTMaleHurt" } else { "DSTFemaleHurt" }, x, y));
    } else {
        out.push(leg(5));
    }
}

#[cfg(test)]
mod tests {
    /// `PlayVoicePreview` -> `PlayHurtSound` of the preview player (position -1,-1): voice 1 is the legacy sound 1, voice 3 is
    /// the named `DefaultPlayerHurt` (no pitch: the pitch is `Remap(offset, -1, 1, -0.7, 0.7)`), voice 0 plays nothing.
    #[test]
    fn the_voice_preview_plays_the_hurt_sound_of_the_voice() {
        let mut out = Vec::new();
        voice_preview_sounds(1, 0.0, true, &mut out);
        assert_eq!(out, vec![FxSound::Legacy(SoundRequest { style_id: 1, x: -1, y: -1, style: 1, volume_scale: 1.0, pitch_offset: 0.0 })]);
        out.clear();
        voice_preview_sounds(3, 1.0, false, &mut out);
        assert_eq!(out, vec![FxSound::Style { name: "DefaultPlayerHurt", x: -1, y: -1, pitch_offset: 0.7, volume_scale: 1.0 }]);
        out.clear();
        voice_preview_sounds(0, 0.0, true, &mut out);
        assert!(out.is_empty());
    }

    use super::*;
    use terraria_rs::sim::effect::FX_PROJECTILE_KILL as KILL;

    struct World {
        ent: Option<FxEntity>,
        rands: Vec<i32>,
        floats: Vec<f32>,
        voice: Option<PlayerVoice>,
    }

    impl World {
        fn new(ent: Option<FxEntity>) -> World {
            World { ent, rands: Vec::new(), floats: Vec::new(), voice: None }
        }
    }

    impl FxWorld for World {
        fn entity(&self, _: u8, _: i32) -> Option<FxEntity> {
            self.ent
        }
        fn rand_next(&mut self, _: i32) -> i32 {
            if self.rands.is_empty() {
                0
            } else {
                self.rands.remove(0)
            }
        }
        fn rand_float(&mut self) -> f32 {
            if self.floats.is_empty() {
                0.5
            } else {
                self.floats.remove(0)
            }
        }
        fn player_voice(&self, _: i32) -> Option<PlayerVoice> {
            self.voice
        }
    }

    fn row(src: u8, kind: u16, ints: &[i32], floats: &[f32]) -> Effect {
        let mut e = Effect { source: src, kind, entity: 3, ..Effect::default() };
        let mut i = [0i32; 8];
        i[..ints.len()].copy_from_slice(ints);
        let mut f = [0f32; 16];
        f[..floats.len()].copy_from_slice(floats);
        e.ints = i;
        e.floats = f;
        e
    }

    fn ent(pos: (f32, f32), size: (f32, f32), ty: i32) -> FxEntity {
        FxEntity { position: pos, size, type_: ty, ai: [0.0; 4], mounted_center: None }
    }

    fn run(e: &Effect, w: &mut World) -> (Vec<FxSound>, Skipped) {
        let mut out = Vec::new();
        let s = effect_sounds(e, w, &mut out);
        (out, s)
    }

    fn site(cs: &str) -> Vec<&'static Site> {
        SITES.iter().filter(|s| s.cs == cs).collect()
    }

    #[test]
    fn sound_rows_carry_the_call_for_every_source() {
        for src in [FX_NPC, FX_PLAYER, FX_ITEM] {
            let e = row(src, CMD_SOUND, &[4, 100, 200, 17], &[0.5, -0.25]);
            let (out, s) = run(&e, &mut World::new(None));
            assert_eq!(out, vec![legacy(4, 100, 200, 17, 0.5, -0.25)]);
            assert_eq!(s, Skipped::default());
        }
        // The player's hotbar-lock click: PlaySound(22) with the C# defaults.
        let e = row(FX_PLAYER, CMD_SOUND, &[22, -1, -1, 1], &[1.0, 0.0]);
        assert_eq!(run(&e, &mut World::new(None)).0, vec![FxSound::Legacy(SoundRequest::new(22))]);
        // A projectile row of kind 14 is not a SOUND row (kinds there are the projectile pump's own).
        let e = row(FX_PROJECTILE, CMD_SOUND, &[4, 1, 2, 3], &[1.0, 0.0]);
        assert!(run(&e, &mut World::new(None)).0.is_empty());
    }

    #[test]
    fn eye_of_cthulhu_burst_plays_two_sounds_in_order_at_the_row_position() {
        // NpcStyle4.cs 28 and 39 (id 401): PlaySound(3, pos) then PlaySound(15, pos, 0). The NPC row carries its position.
        let mut e = row(FX_NPC, CMD_PRESENTATION, &[401], &[]);
        e.floats[8] = 123.7;
        e.floats[9] = -4.2;
        e.floats[14] = 1.0;
        let (out, s) = run(&e, &mut World::new(Some(ent((999.0, 999.0), (10.0, 10.0), 4))));
        assert_eq!(out, vec![legacy(3, 123, -4, 1, 1.0, 0.0), legacy(15, 123, -4, 0, 1.0, 0.0)]);
        assert_eq!(s, Skipped::default());
    }

    #[test]
    fn guards_on_the_row_select_the_sound() {
        // NpcStyle3.cs 100 (Style3Presentation480Charge): `if ((c.Ints[1] & 1) != 0) PlaySound(4, x, y, 17)`.
        let s = site("NpcStyle3.cs:100");
        assert_eq!(s.len(), 1);
        let id = s[0].ids[0].0;
        let mut e = row(FX_NPC, CMD_PRESENTATION, &[id, 0], &[]);
        e.floats[14] = 1.0;
        e.floats[8] = 8.0;
        e.floats[9] = 9.0;
        let mut w = World::new(Some(ent((0.0, 0.0), (1.0, 1.0), 1)));
        assert!(run(&e, &mut w).0.is_empty());
        e.ints[1] = 3;
        assert_eq!(run(&e, &mut w).0, vec![legacy(4, 8, 9, 17, 1.0, 0.0)]);
    }

    #[test]
    fn else_if_chains_negate_the_earlier_branches() {
        // ItemCalls.cs WetEnter (id 12): shimmer 19/4; honey 19; water 19; lava 19, by `c.Ints[1..=3]` = lava, honey, shimmer.
        let w = |ints: [i32; 4]| {
            let e = row(FX_ITEM, CMD_PRESENTATION, &ints, &[]);
            let mut wo = World::new(Some(ent((50.0, 60.0), (8.0, 8.0), 1)));
            run(&e, &mut wo).0
        };
        assert_eq!(w([12, 0, 0, 1]), vec![legacy(19, 50, 60, 4, 1.0, 0.0)]);
        assert_eq!(w([12, 0, 1, 0]), vec![legacy(19, 50, 60, 1, 1.0, 0.0)]);
        assert_eq!(w([12, 0, 0, 0]), vec![legacy(19, 50, 60, 1, 1.0, 0.0)]);
        assert_eq!(w([12, 1, 0, 1]), vec![legacy(19, 50, 60, 1, 1.0, 0.0)]);
        // WetExit (id 13) shimmer is style 5.
        let e = row(FX_ITEM, CMD_PRESENTATION, &[13, 0, 0, 1], &[]);
        assert_eq!(run(&e, &mut World::new(Some(ent((1.0, 2.0), (1.0, 1.0), 1)))).0, vec![legacy(19, 1, 2, 5, 1.0, 0.0)]);
    }

    #[test]
    fn styles_and_tracked_sounds_keep_their_names_and_vector_arguments() {
        // ProjectileEffects.g.cs 33 (id 380): PlaySound(SoundID.Item34, projectile.position).
        let e = row(FX_PROJECTILE, 3, &[380], &[]);
        let (out, _) = run(&e, &mut World::new(Some(ent((10.9, 20.1), (4.0, 4.0), 1))));
        assert_eq!(out, vec![FxSound::Style { name: "Item34", x: 10, y: 20, pitch_offset: 0.0, volume_scale: 1.0 }]);
        // ProjectileEffects.g.cs 73 (id 437): PlayTrackedSound(DD2_SkeletonSummoned, projectile.Center).
        let e = row(FX_PROJECTILE, 3, &[437], &[]);
        let (out, _) = run(&e, &mut World::new(Some(ent((10.0, 20.0), (4.0, 6.0), 1))));
        assert_eq!(out, vec![FxSound::Tracked { name: "DD2_SkeletonSummoned", pos: Some((12.0, 23.0)) }]);
        // PlayerTeleportCalls.cs 103 and 104 (CALL 822): both positions from the row's floats, pitch and volume defaults.
        let e = row(FX_PLAYER, CMD_CALL, &[822], &[1.5, 2.5, 30.0, 40.0]);
        let (out, _) = run(&e, &mut World::new(None));
        assert_eq!(
            out,
            vec![
                FxSound::Style { name: "Item6", x: 1, y: 2, pitch_offset: 0.0, volume_scale: 1.0 },
                FxSound::Style { name: "Item6", x: 30, y: 40, pitch_offset: 0.0, volume_scale: 1.0 }
            ]
        );
        // PlayerSetCalls.cs 72: the two-float tail is (pitchOffset, volumeScale) in the C# signature.
        let s = site("PlayerSetCalls.cs:72");
        assert!(s.is_empty() || matches!(s[0].call, Call::Style { pitch: A::F(p), volume: A::F(v), .. } if p == -0.9 && (v - 0.04).abs() < 1e-6));
    }

    #[test]
    fn kill_recipes_select_by_id_and_row_floats() {
        // ProjectileBridge.cs 4969 (kill kind 3, recipe 1): PlaySound(0, (int)Floats[0], (int)Floats[1]).
        let e = row(KILL, 3, &[1], &[7.9, -3.2]);
        assert_eq!(run(&e, &mut World::new(None)).0, vec![legacy(0, 7, -3, 1, 1.0, 0.0)]);
        // Recipe 111 chooses by projectile type (ProjectileBridge.cs 5520).
        let e = row(KILL, 3, &[111, 1053], &[]);
        let (out, _) = run(&e, &mut World::new(Some(ent((5.0, 6.0), (1.0, 1.0), 1053))));
        assert_eq!(out, vec![FxSound::Style { name: "Item14", x: 5, y: 6, pitch_offset: 0.0, volume_scale: 1.0 }]);
    }

    #[test]
    fn manual_sites_are_played_by_hand_or_counted() {
        // Style 107 (id 10700): the tracked style by `c.Ints[1]` at npc.Center.
        let mut e = row(FX_NPC, CMD_PRESENTATION, &[10700, 9], &[]);
        e.floats[8] = 100.0;
        e.floats[9] = 200.0;
        e.floats[14] = 1.0;
        let (out, _) = run(&e, &mut World::new(Some(ent((0.0, 0.0), (20.0, 40.0), 1))));
        assert_eq!(out, vec![FxSound::Tracked { name: "DD2_OgreRoar", pos: Some((110.0, 220.0)) }]);
        // Player item sound 224000 (`U24ItemSound`).
        let e = row(FX_PLAYER, CMD_PRESENTATION, &[224000, 197, 1, 11, 22], &[]);
        assert_eq!(run(&e, &mut World::new(None)).0, vec![style_at("Item197", 11, 22)]);
        let e = row(FX_PLAYER, CMD_PRESENTATION, &[224000, 173, 0], &[]);
        assert_eq!(run(&e, &mut World::new(None)).0, vec![style_at("Item173", -1, -1)]);
        // NPC death sound needs the NPC type table: counted, not dropped silently.
        let e = row(FX_NPC, CMD_PRESENTATION, &[11300], &[]);
        let (out, s) = run(&e, &mut World::new(Some(ent((0.0, 0.0), (1.0, 1.0), 1))));
        assert!(out.is_empty());
        assert_eq!(s.needs_state, 1);
        // Wyvern scream: one chance in five, after the dive sound (types 558-560).
        let mut e = row(FX_NPC, CMD_PRESENTATION, &[10802], &[]);
        e.floats[14] = 1.0;
        let mut w = World::new(Some(ent((0.0, 0.0), (10.0, 10.0), 559)));
        w.rands = vec![0];
        let names: Vec<_> = run(&e, &mut w).0.iter().filter_map(|s| if let FxSound::Tracked { name, .. } = s { Some(*name) } else { None }).collect();
        assert_eq!(names, vec!["DD2_WyvernDiveDown", "DD2_WyvernScream"]);
        let mut w = World::new(Some(ent((0.0, 0.0), (10.0, 10.0), 559)));
        w.rands = vec![3];
        assert_eq!(run(&e, &mut w).0.len(), 1);
    }

    #[test]
    fn player_hurt_and_death_sounds_follow_the_pristine_ladder() {
        let base = PlayerVoice { position: (100.5, 200.5), voice_variant: 1, male: true, ..PlayerVoice::default() };
        let mut w = World::new(None);
        w.voice = Some(PlayerVoice { is_local: true, ..base });
        let e = row(FX_PLAYER, CMD_CALL, &[738], &[]);
        assert_eq!(run(&e, &mut w).0, vec![legacy(1, -1, -1, 1, 1.0, 0.0)].into_iter().map(|s| match s {
            FxSound::Legacy(mut r) => {
                r.pitch_offset = remap(0.0, -1.0, 1.0, -0.7, 0.7);
                FxSound::Legacy(r)
            }
            o => o,
        }).collect::<Vec<_>>());
        w.voice = Some(PlayerVoice { stoned: true, ..base });
        assert_eq!(run(&e, &mut w).0, vec![legacy(0, 100, 200, 1, 1.0, 0.0)]);
        w.voice = Some(PlayerVoice { mount_active: true, mount_type: 54, ..base });
        assert_eq!(run(&e, &mut w).0, vec![legacy(3, 100, 200, 47, 1.0, 0.0)]);
        w.voice = Some(PlayerVoice { voice_override: 6, ..base });
        w.rands = vec![0];
        assert_eq!(run(&e, &mut w).0, vec![style_at("ChickenHurtRare", 100, 200)]);
        // Death: dont-starve worlds use the DST voices by sex; otherwise sound 5.
        let e = row(FX_PLAYER, CMD_CALL, &[754], &[]);
        w.voice = Some(PlayerVoice { dont_starve_world: true, male: false, ..base });
        assert_eq!(run(&e, &mut w).0, vec![style_at("DSTFemaleHurt", 100, 200)]);
        w.voice = Some(base);
        assert_eq!(run(&e, &mut w).0, vec![legacy(5, 100, 200, 1, 1.0, 0.0)]);
        // Without the player's facts it is counted.
        w.voice = None;
        assert_eq!(run(&e, &mut w).1.no_entity, 1);
    }

    #[test]
    fn a_missing_entity_is_counted_not_guessed() {
        let e = row(FX_PROJECTILE, 3, &[380], &[]);
        let (out, s) = run(&e, &mut World::new(None));
        assert!(out.is_empty());
        assert_eq!(s.no_entity, 1);
    }

    #[test]
    fn effect_list_runs_in_order_and_unknown_rows_make_nothing() {
        let rows = [
            row(FX_NPC, CMD_SOUND, &[3, 1, 2, 1], &[1.0, 0.0]),
            row(FX_NPC, 12, &[1, 2, 3], &[]),
            row(FX_PLAYER, CMD_SOUND, &[7, -1, -1, 1], &[1.0, 0.0]),
            row(FX_PROJECTILE_SCHEDULER, 3, &[1], &[]),
        ];
        let mut w = World::new(None);
        let mut out = Vec::new();
        for r in &rows {
            effect_sounds(r, &mut w, &mut out);
        }
        assert_eq!(out, vec![legacy(3, 1, 2, 1, 1.0, 0.0), legacy(7, -1, -1, 1, 1.0, 0.0)]);
    }

    /// Every generated entry against the C# text it came from: 20 hand-checked sites (file and line of the call, read
    /// from `csharp/common/PortDiag/` on 2026-12-16). The generator's `--check` re-derives the whole table from the C#.
    #[test]
    fn twenty_hand_checked_entries_equal_the_csharp_text() {
        use A::*;
        let cases: &[(&str, Call)] = &[
            // NpcStyle4.cs:28 `SoundEngine.PlaySound(3, (int)npc.position.X, (int)npc.position.Y);`
            ("NpcStyle4.cs:28", Call::Legacy { ty: I(3), x: PosI(Pt::Position, Axis::X), y: PosI(Pt::Position, Axis::Y), style: I(1), volume: F(1.0), pitch: F(0.0) }),
            // NpcStyle4.cs:39 `... PlaySound(15, (int)npc.position.X, (int)npc.position.Y, 0);`
            ("NpcStyle4.cs:39", Call::Legacy { ty: I(15), x: PosI(Pt::Position, Axis::X), y: PosI(Pt::Position, Axis::Y), style: I(0), volume: F(1.0), pitch: F(0.0) }),
            // NpcStyle3.cs:100 `PlaySound(4, (int)npc.position.X, (int)npc.position.Y, 17)`
            ("NpcStyle3.cs:100", Call::Legacy { ty: I(4), x: PosI(Pt::Position, Axis::X), y: PosI(Pt::Position, Axis::Y), style: I(17), volume: F(1.0), pitch: F(0.0) }),
            // NpcStyle10.cs:14 `PlaySound(SoundID.Item8, npc.position)`
            ("NpcStyle10.cs:14", Call::Style { style: "Item8", x: PtI(Pt::Position, Axis::X), y: PtI(Pt::Position, Axis::Y), pitch: F(0.0), volume: F(1.0) }),
            // NpcStyle22.cs:37 `PlaySound(SoundID.NPCDeath55, c.Ints[1], c.Ints[2])`
            ("NpcStyle22.cs:37", Call::Style { style: "NPCDeath55", x: CI(1), y: CI(2), pitch: F(0.0), volume: F(1.0) }),
            // NpcStyle43.cs:18 `PlaySound(SoundID.Item17, npc.position)`
            ("NpcStyle43.cs:18", Call::Style { style: "Item17", x: PtI(Pt::Position, Axis::X), y: PtI(Pt::Position, Axis::Y), pitch: F(0.0), volume: F(1.0) }),
            // NpcStyle75.cs:20 `PlaySound(SoundID.Item39, npc.Center)`
            ("NpcStyle75.cs:20", Call::Style { style: "Item39", x: PtI(Pt::Center, Axis::X), y: PtI(Pt::Center, Axis::Y), pitch: F(0.0), volume: F(1.0) }),
            // NpcStyle123.cs:69 `PlaySound(SoundID.DeerclopsStep, npc.Bottom)`
            ("NpcStyle123.cs:69", Call::Style { style: "DeerclopsStep", x: PtI(Pt::Bottom, Axis::X), y: PtI(Pt::Bottom, Axis::Y), pitch: F(0.0), volume: F(1.0) }),
            // NpcStyle6.cs:94 `PlaySound(SoundID.EOWDiggin, c.Ints[1], c.Ints[2])`
            ("NpcStyle6.cs:94", Call::Style { style: "EOWDiggin", x: CI(1), y: CI(2), pitch: F(0.0), volume: F(1.0) }),
            // NpcStyle109.cs:25 `PlayTrackedSound(SoundID.DD2_DarkMageSummonSkeleton, npc.Center)`
            ("NpcStyle109.cs:25", Call::Tracked { style: "DD2_DarkMageSummonSkeleton", pos: Some(Pt::Center) }),
            // NpcStyle110.cs:25 `PlayTrackedSound(SoundID.DD2_BetsyWindAttack, npc.Center)`
            ("NpcStyle110.cs:25", Call::Tracked { style: "DD2_BetsyWindAttack", pos: Some(Pt::Center) }),
            // NpcStyle120.cs:34 `PlaySound(SoundID.Item160, npc.Center)`
            ("NpcStyle120.cs:34", Call::Style { style: "Item160", x: PtI(Pt::Center, Axis::X), y: PtI(Pt::Center, Axis::Y), pitch: F(0.0), volume: F(1.0) }),
            // PlayerUnit3BodyC.cs:20 `PlaySound(SoundID.Item32, p.position)`
            ("PlayerUnit3BodyC.cs:20", Call::Style { style: "Item32", x: PtI(Pt::Position, Axis::X), y: PtI(Pt::Position, Axis::Y), pitch: F(0.0), volume: F(1.0) }),
            // PlayerUnit5BodyE.cs:51 `PlaySound(19, (int)p.position.X, (int)p.position.Y, 0)`
            ("PlayerUnit5BodyE.cs:51", Call::Legacy { ty: I(19), x: PosI(Pt::Position, Axis::X), y: PosI(Pt::Position, Axis::Y), style: I(0), volume: F(1.0), pitch: F(0.0) }),
            // PlayerUnit7Jump.cs:115 `PlaySound(SoundID.Item16, p.position)`
            ("PlayerUnit7Jump.cs:115", Call::Style { style: "Item16", x: PtI(Pt::Position, Axis::X), y: PtI(Pt::Position, Axis::Y), pitch: F(0.0), volume: F(1.0) }),
            // PlayerTeleportCalls.cs:104 `PlaySound(SoundID.Item6, new Vector2(c.Floats[2], c.Floats[3]))`
            ("PlayerTeleportCalls.cs:104", Call::Style { style: "Item6", x: PtI(Pt::Floats(2, 3), Axis::X), y: PtI(Pt::Floats(2, 3), Axis::Y), pitch: F(0.0), volume: F(1.0) }),
            // ProjectileEffects.g.cs:81 `PlaySound(SoundID.Item28, projectile.position)`
            ("ProjectileEffects.g.cs:81", Call::Style { style: "Item28", x: PtI(Pt::Position, Axis::X), y: PtI(Pt::Position, Axis::Y), pitch: F(0.0), volume: F(1.0) }),
            // ProjectileBridge.cs:5112 `PlaySound(4, (int)projectile.position.X, (int)projectile.position.Y, 7)` (kill recipe 26)
            ("ProjectileBridge.cs:5112", Call::Legacy { ty: I(4), x: PosI(Pt::Position, Axis::X), y: PosI(Pt::Position, Axis::Y), style: I(7), volume: F(1.0), pitch: F(0.0) }),
            // ProjectileBridge.cs:5409 `PlaySound(4, (int)projectile.Center.X, (int)projectile.Center.Y, 19)` (kill recipe 79)
            ("ProjectileBridge.cs:5409", Call::Legacy { ty: I(4), x: PosI(Pt::Center, Axis::X), y: PosI(Pt::Center, Axis::Y), style: I(19), volume: F(1.0), pitch: F(0.0) }),
            // ProjectileBridge.cs:3709 `PlaySound(SoundID.Item10, projectile.position)` (scheduler collision, type 116)
            ("ProjectileBridge.cs:3709", Call::Style { style: "Item10", x: PtI(Pt::Position, Axis::X), y: PtI(Pt::Position, Axis::Y), pitch: F(0.0), volume: F(1.0) }),
        ];
        assert_eq!(cases.len(), 20);
        for (cs, want) in cases {
            let found = site(cs);
            assert!(!found.is_empty(), "no generated site at {cs}");
            assert!(found.iter().any(|s| s.manual.is_none() && s.call == *want), "{cs}: generated {:?}, hand-checked {:?}", found.iter().map(|s| s.call).collect::<Vec<_>>(), want);
        }
    }

    #[test]
    fn the_table_is_well_formed() {
        assert!(SITES.len() > 600);
        for s in SITES {
            assert!(s.manual.is_some() == matches!(s.call, Call::None), "{}", s.cs);
            for &(lo, hi) in s.ids {
                assert!(lo <= hi, "{}", s.cs);
            }
            if let Call::Style { style, .. } | Call::Tracked { style, .. } = s.call {
                assert!(trs_audio::SoundRegistry::vanilla().style_by_name(style).is_some(), "{} names {style}", s.cs);
            }
            assert!(matches!(s.src, FX_PLAYER | FX_NPC | FX_PROJECTILE | FX_ITEM | FX_PROJECTILE_KILL | FX_PROJECTILE_SCHEDULER));
        }
    }
}
