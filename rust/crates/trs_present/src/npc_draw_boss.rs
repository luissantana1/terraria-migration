//! The bosses and singles with their own draws in `Main.DrawNPCDirect` (plan 69, 7c part 5): the chains, extra sheets,
//! trails and glows of the types that do not take the generic branch alone. Each type is ported literally from pristine
//! `Main.cs` (line ranges at each branch), in vanilla's call order and float operation order.
//!
//! [`boss_draw`] draws a covered type completely (its extras and its body), instead of the generic chain of
//! [`crate::npc_draw`]. The caller gives the other NPCs a draw reads (`Main.npc[i]`, `NPC.golemBoss`), the light at a tile
//! (`Lighting.GetColor`), the trail (`oldPos`, `oldRot`) and the named sheets.

use trs_render::{ShaderId, Sprite, TextureId};

use std::cell::RefCell;

use trs_world::rng::UnifiedRandom;

use crate::misc_draw::misc_pass_index;
use crate::npc_draw::{body_place, clerp, cmul, generic_draw, get_alpha, get_color, half_size, item_draw_frame, slime_item_draw, sprite, NpcDraw, Rgba};
use crate::npc_draw_echo::{place, Named};
use crate::npc_frame_count::frame_count;

const PI: f32 = std::f32::consts::PI;
const WHITE: Rgba = [255, 255, 255, 255];
const WHITE_ALPHA0: Rgba = [255, 255, 255, 0];
/// `EmoteID.Count` (the emote sheet's rows, as the client's emote pool).
pub(crate) const EMOTE_COUNT: i32 = 151;

/// Another NPC a draw reads (`Main.npc[i]`): vanilla reads the slot whether it is active or not (an empty slot is a blank
/// NPC at position 0 with size 0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OtherNpc {
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub type_: i32,
    pub active: bool,
    /// `frame.Y` in pixels (its draw-time frame).
    pub frame_y: i32,
}

/// What [`boss_draw`] reads besides the NPC.
pub struct BossCtx<'a> {
    /// `oldPos` and `oldRot`, newest first (a missing rotation is 0).
    pub trail: &'a [[f32; 2]],
    pub rots: &'a [f32],
    /// The sheets by asset name.
    pub named: Named<'a>,
    /// `Lighting.GetColor(x, y)` at a tile.
    pub light_at: &'a dyn Fn(i32, i32) -> Rgba,
    /// `Main.npc[i]` (a blank NPC for an empty slot).
    pub npc: &'a dyn Fn(i32) -> OtherNpc,
    /// `direction` (the draw's `spriteDirection` is in [`NpcDraw`]).
    pub direction: i32,
    /// `life` and `lifeMax`.
    pub life: (i32, i32),
    /// `Main.expertMode` (440's `GetAlpha`).
    pub expert: bool,
    /// `NPC.golemBoss`: the slot of Golem's body (245), or -1. 247/248's chain runs to its centre.
    pub golem_boss: i32,
    /// `Main.mouseTextColor` (the UI pulse, see [`MouseTextPulse`]): Golem's head lights and overlays (246, 249).
    pub mouse_text_color: u8,
    /// `Main.getGoodWorld`: Golem's chain lower (247, 248), no head lights (246, 249).
    pub good_world: bool,
    /// `frameCounter` (its draw-time value): 249's `Extra_106` cell.
    pub frame_counter: f64,
    /// `Main.rand` as the draw reads it: the face copies' jitter of 325 and 327. The client gives its own presentation stream
    /// (`VALIDATION_RULES.md`, the 2026-12-08 row on `Main.rand` in `FindFrame` and the draw); the sweep the probe's.
    pub rand: &'a RefCell<UnifiedRandom>,
    /// `Main.TileFrameSeed` (see [`TileFrameSeed`]): 696's copies' jitter.
    pub tile_frame_seed: u64,
    /// 594's slave slime (`AI_113_WindyBalloon_GetSlaveNPC`: `Main.npc[(int)ai[3]]` when it is an active type 1 with
    /// `ai[0] == -999`), or `None`.
    pub slave: Option<&'a SlaveSlime>,
    /// `dontTakeDamageFromHostiles`: 548's flare is squashed while it is set.
    pub dont_take_damage_from_hostiles: bool,
    /// `NPC.ShouldEmpressBeEnraged()` (the Empress's colour: the world's `dayTime`, or the remix rule): 636's phase-2 glow.
    pub empress_enraged: bool,
    /// The lunar pillars' shield strengths and `ShieldStrengthTowerMax` (plan 69, L4 part 4: the snapshot's world row).
    pub pillar_shields: PillarShields,
}

/// `Images/Misc/Perlin`: the lunar pillars' force field texture (`ForceField` misc draw, Main.cs 24541-24593).
pub const PERLIN: &str = "Images/Misc/Perlin";

/// The lunar pillars' shield state as the draw reads it (plan 69, L4 part 4): `NPC.ShieldStrengthTowerSolar`, `Vortex`,
/// `Nebula`, `Stardust` (the snapshot's world row, version 38) and `NPC.ShieldStrengthTowerMax`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PillarShields {
    pub solar: i32,
    pub vortex: i32,
    pub nebula: i32,
    pub stardust: i32,
    pub max: i32,
}

impl PillarShields {
    /// The strength the force field of pillar `npc_type` reads (Main.cs 24542-24557: 422 vortex, 507 nebula, 517 solar,
    /// 493 stardust); 0 for other types.
    pub fn strength(&self, npc_type: i32) -> i32 {
        match npc_type {
            422 => self.vortex,
            507 => self.nebula,
            517 => self.solar,
            493 => self.stardust,
            _ => 0,
        }
    }

    /// `NPC.ShieldStrengthTowerMax`: `LunarShieldPowerNormal` (100, NPC.cs 6421), halved once Moon Lord is down
    /// (`downedMoonlord`, the event bit 22 of the snapshot).
    pub fn max_for(downed_moonlord: bool) -> i32 {
        if downed_moonlord { 100 / 2 } else { 100 }
    }
}

/// The misc pass of the force field (`GameShaders.Misc["ForceField"]`).
const FORCE_FIELD_PASS: &str = "ForceField";

/// The lunar pillar's force field (Main.cs 24541-24593), as one misc quad of the `ForceField` pass, or `None` when no shield
/// is up and the pillar is not breaking (`ai[3] == 0`). The shielded branch (strength > 0): the quad's colour `White * (num318 *
/// 0.8 + 0.2)` with `num318` the strength over the max, the scale `1 + num319 * 0.05` (`num319` the pulse of `ai[3]` in 1..=30),
/// uniform colour `1 + num319 * 0.5`. The breaking branch (`ai[3] > 0`): colour `1 - sqrt(num321)` on all four channels, the
/// scale `1 + num321` (`num321 = min(ai[3] / 30, 1)`), uniform colour 2. The quad's top left is the draw position (the centre
/// of the NPC minus 10 in y, Main.cs 24489-24490) less the origin (300, 300) times the scale; the texture is 600 x 600.
/// `params[4..7]` carry the uniform colour (`uColor`), the rest is zero (`uShaderSpecificData` is not read by the pass).
pub fn force_field(n: &NpcDraw, tex: TextureId, shields: &PillarShields) -> Option<Sprite> {
    let strength = shields.strength(n.npc_type);
    let ai3 = n.ai3;
    let (scale_k, colour, uniform) = if strength > 0 {
        let num318 = if shields.max > 0 { strength as f32 / shields.max as f32 } else { 0f32 };
        let num319 = if ai3 > 0f32 && ai3 <= 30f32 { 1f32 - ai3 / 30f32 } else { 0f32 };
        let a = ((255f32 * (num318 * 0.8f32 + 0.2f32)) as i32).clamp(0, 255) as u8;
        (1f32 + num319 * 0.05f32, [a, a, a, a], 1f32 + num319 * 0.5f32)
    } else if ai3 > 0f32 {
        let num321 = (ai3 / 30f32).min(1f32);
        let v = ((1f32 - num321.sqrt()).clamp(0f32, 1f32) * 255f32) as u8;
        (1f32 + num321, [v, v, v, v], 2f32)
    } else {
        return None;
    };
    let pass = misc_pass_index(FORCE_FIELD_PASS)?;
    let centre = [n.position[0] + n.width as f32 * 0.5f32 - n.screen[0], n.position[1] + n.height as f32 * 0.5f32 - n.screen[1] - 10f32];
    let scale = n.scale * scale_k;
    let origin = [300f32, 300f32];
    let top_left = [centre[0] - origin[0] * scale, centre[1] - origin[1] * scale];
    let mut s = sprite(tex, [0f32, 0f32, 600f32, 600f32], top_left, colour, n.rotation, origin, scale, n.sprite_direction == 1);
    s.shader = ShaderId::misc(pass as u16);
    s.params = [0f32, 0f32, 0f32, 0f32, uniform, uniform, uniform, 0f32];
    Some(s)
}

/// 594's slave slime as its draw reads it: the slime as an [`NpcDraw`] (its position, scale, frame in pixels, `ai[]`, alpha,
/// colour; the screen and the light of the balloon's draw), its sheet's size (`NPC_1`), its held item's sheet and frame
/// rectangle (`ai[1] > 0`, else `None`) and its `direction`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlaveSlime {
    pub draw: NpcDraw,
    pub tex_size: (i32, i32),
    pub item: Option<(TextureId, [f32; 4])>,
    pub direction: i32,
}

/// `Main.TileFrameSeed` and `Main._drawCycleCounter` as `Main.DoDraw` steps them (Main.cs 63067-63071): on every fifth drawn
/// frame, starting with the first, the seed takes one `Utils.RandomNextSeed` step. Vanilla starts the seed from a `Guid` hash
/// once per session (Main.cs 421); the native client starts it from [`TileFrameSeed::START`] (`VALIDATION_RULES.md`, the
/// 2026-12-08 row on `TileFrameSeed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileFrameSeed {
    pub seed: u64,
    pub draw_cycle_counter: u64,
}

impl TileFrameSeed {
    /// The client's start value (fixed, so headless runs repeat).
    pub const START: u64 = 20261208;
}

impl Default for TileFrameSeed {
    fn default() -> Self {
        Self { seed: Self::START, draw_cycle_counter: 0 }
    }
}

impl TileFrameSeed {
    /// The start of one `DoDraw`.
    pub fn on_draw(&mut self) {
        if self.draw_cycle_counter == 0 {
            self.seed = random_next_seed(self.seed);
        }
        self.draw_cycle_counter = (self.draw_cycle_counter + 1) % 5;
    }
}

/// `Utils.RandomNextSeed` (Utils.cs 2421): the 48-bit linear congruential step.
pub fn random_next_seed(seed: u64) -> u64 {
    seed.wrapping_mul(25214903917).wrapping_add(11) & 0xFFFF_FFFF_FFFF
}

/// `Utils.RandomNext(ref seed, bits)` (Utils.cs 2415).
fn random_next(seed: &mut u64, bits: i32) -> i32 {
    *seed = random_next_seed(*seed);
    (*seed >> (48 - bits)) as i32
}

/// `Utils.RandomInt(ref seed, min, max)` (Utils.cs 2431-2451), with vanilla's unchecked `int` arithmetic.
pub fn random_int(seed: &mut u64, min: i32, max: i32) -> i32 {
    let max_ = max.wrapping_sub(min);
    if (max_ & max_.wrapping_neg()) == max_ {
        return ((i64::from(max_) * i64::from(random_next(seed, 31))) >> 31) as i32 + min;
    }
    loop {
        let num = random_next(seed, 31);
        let num2 = num % max_;
        if num.wrapping_sub(num2).wrapping_add(max_ - 1) >= 0 {
            return num2 + min;
        }
    }
}

/// `Main.mouseTextColor` and `Main.mouseTextColorChange` as `Main.DoUpdate_AnimateCursorColors` (Main.cs 18412-18423) steps
/// them once per update: up by one to 255, down by one to 190, and so on. [`Default`] is vanilla's start (0, rising): the
/// first 255 ticks climb from 0 before the pulse settles in 190-255. The native client keeps its own copy, started with the
/// client (the user's decision of 2026-12-08, `VALIDATION_RULES.md`): its phase can differ from a vanilla client's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseTextPulse {
    /// `Main.mouseTextColor`.
    pub color: u8,
    /// `Main.mouseTextColorChange` (1 or -1).
    pub change: i32,
}

impl Default for MouseTextPulse {
    fn default() -> Self {
        Self { color: 0, change: 1 }
    }
}

impl MouseTextPulse {
    /// One update: `mouseTextColor += (byte)mouseTextColorChange` (a byte add, so -1 adds 255 and wraps), then the turns.
    pub fn update(&mut self) {
        self.color = self.color.wrapping_add(self.change as u8);
        if self.color >= 255 {
            self.change = -1;
        }
        if self.color <= 190 {
            self.change = 1;
        }
    }
}

/// The types [`boss_draw`] draws.
pub fn covers(npc_type: i32) -> bool {
    matches!(npc_type, 83 | 84 | 179 | 488 | 267 | 519 | 522 | 693 | 71 | 520 | 685 | 70 | 43 | 56 | 175 | 259 | 260 | 328 | 345 | 101 | 50 | 69 | 36 | 315 | 346 | 356 | 655 | 360 | 690 | 518 | 437 | 439 | 440 | 551 | 370 | 372 | 373 | 392 | 393 | 394 | 395 | 399 | 491 | 549 | 246 | 247 | 248 | 249 | 325 | 327 | 594 | 696 | 636 | 657 | 548 | 681 | 422 | 493 | 507 | 517)
}

/// The sheets [`boss_draw`] reads for the type (asset names), for the caller to load.
pub fn textures_of(npc_type: i32) -> &'static [&'static str] {
    match npc_type {
        522 => &["Images/Extra_57"],
        693 => &["Images/Extra_289"],
        71 => &["Images/Item_327"],
        520 => &["Images/Glow_164", "Images/Extra_56", "Images/Glow_165"],
        70 => &["Images/Chain", "Images/Spike_Base"],
        43 => &["Images/Chain4"],
        56 => &["Images/Chain4", "Images/Chain5"],
        175 => &["Images/Chain14"],
        259 => &["Images/Chain24"],
        260 => &["Images/Chain25"],
        328 => &["Images/PumpkingArm"],
        325 => &["Images/TreeFace"],
        327 => &["Images/PumpkingCloak", "Images/PumpkingFace"],
        696 => &["Images/Extra_48"],
        345 => &["Images/IceQueen"],
        101 => &["Images/Chain10", "Images/Chain11"],
        50 => &["Images/Ninja", "Images/Extra_39"],
        69 => &["Images/AntlionBody"],
        36 => &["Images/Arm_Bone", "Images/Arm_Bone_3"],
        315 => &["Images/Glow_255"],
        346 => &["Images/Glow_254", "Images/SantaTank"],
        690 => &["Images/Tiles_105"],
        518 => &["Images/Glow_163"],
        437 => &["Images/Glow_109", "Images/Glow_108"],
        439 | 440 => &["Images/Extra_30"],
        551 => &["Images/Extra_81", "Images/Extra_82", "Images/Glow_226"],
        370 => &["Images/DukeFishron"],
        392 => &["Images/Glow_48"],
        394 => &["Images/Glow_50"],
        395 => &["Images/Glow_49"],
        491 => &["Images/Extra_40", "Images/Extra_41", "Images/Extra_42", "Images/Extra_43", "Images/Extra_44", "Images/Extra_45", "Images/NPC_492"],
        549 => &["Images/Extra_78"],
        246 => &["Images/GolemLights1", "Images/GolemLights2", "Images/Extra_107"],
        247 | 248 => &["Images/Chain21"],
        249 => &["Images/GolemLights1", "Images/Extra_106", "Images/Extra_107"],
        636 => &["Images/Extra_159", "Images/Extra_157", "Images/Extra_158", "Images/Extra_160", "Images/Extra_187", "Images/Extra_188"],
        657 => &["Images/Extra_185", "Images/Extra_186", "Images/Extra_177"],
        548 => &["Images/Glow_239", "Images/Extra_89"],
        681 => &["Images/Extra_250"],
        422 => &["Images/Glow_149", PERLIN],
        493 => &["Images/Glow_132", PERLIN],
        507 => &["Images/Glow_143", PERLIN],
        517 => &["Images/Glow_162", PERLIN],
        399 => &["Images/Extra_27", "Images/Glow_100", "Images/Extra_20", "Images/Glow_101"],
        _ => &[],
    }
}

fn src_of(n: &NpcDraw) -> [f32; 4] {
    [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32]
}

fn full(size: (i32, i32)) -> [f32; 4] {
    [0f32, 0f32, size.0 as f32, size.1 as f32]
}

/// The generic place from the bottom without `num46` and `gfxOffY` (the post-body sheets' place): `position - screenPos +
/// (width / 2) - texW * scale / 2 + halfSize.X * scale`, `.. + height - texH * scale / frames + 4 + halfSize.Y * scale + num47`.
fn post_place(n: &NpcDraw, tex_size: (i32, i32), half: [f32; 2]) -> [f32; 2] {
    let frames = frame_count(n.npc_type).max(1);
    [
        n.position[0] - n.screen[0] + (n.width / 2) as f32 - tex_size.0 as f32 * n.scale / 2f32 + half[0] * n.scale,
        n.position[1] - n.screen[1] + n.height as f32 - tex_size.1 as f32 * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47,
    ]
}

/// `Color(float r, float g, float b, float a)` (XNA): each channel `(int)(v * 255)`, clamped.
fn color_f(r: f32, g: f32, b: f32, a: f32) -> Rgba {
    let c = |v: f32| (v * 255f32).clamp(0f32, 255f32) as u8;
    [c(r), c(g), c(b), c(a)]
}

/// `NPC.GetAlpha(newColor)` with 440's case (NPC.cs 94833-94842: 180, or 210 in expert mode, times the opacity, on all four
/// channels), which reads `Main.expertMode`.
fn alpha_of(n: &NpcDraw, ctx: &BossCtx, new_color: Rgba) -> Rgba {
    if n.npc_type == 440 {
        let num = (255 - n.alpha) as f32 / 255f32;
        let b: u8 = if ctx.expert { 210 } else { 180 };
        let b = (b as i32 as f32 * num) as u8;
        return [b, b, b, b];
    }
    get_alpha(n, new_color)
}

/// The covered type's draw (see [`covers`]); `false` and nothing drawn for the others. `tex` is the NPC's sheet.
pub fn boss_draw(n: &NpcDraw, tex: TextureId, tex_size: (i32, i32), ctx: &BossCtx, out: &mut Vec<Sprite>) -> bool {
    let t = n.npc_type;
    if !covers(t) {
        return false;
    }
    let half = half_size(t, tex_size, n.frame, n.wet);
    let flip = n.sprite_direction == 1;
    let npc_color = n.light;
    match t {
        // Main.cs 24982-24985: the body in white, from the bottom with `num46` and without `gfxOffY`.
        83 | 84 | 179 => {
            let mut p = post_place(n, tex_size, half);
            p[1] += n.num46;
            out.push(sprite(tex, src_of(n), p, WHITE, n.rotation, half, n.scale, flip));
        }
        // Main.cs 24483-24530: the lunar pillars. The body at the centre (`GetAlpha`), then their `GlowMask` in four (64, 64, 64, 0) copies
        // along the velocity turned by k * pi / 2 (`4 + |GetAlpha - 0.5| * 4`, 517: `2 + .. * 9` and `+ (2, 0)`), times the opacity.
        // The force field (`ForceField` misc draw of `Images/Misc/Perlin`, [`force_field`]) runs only while a shield strength or
        // `ai[3]` is above 0 (plan 69, L4 part 4: the strengths are the snapshot's); the quiet branch only sets the filter's
        // intensity and progress to 0.
        422 | 493 | 507 | 517 => {
            let v = place(n, tex_size, half, n.num47, [0f32, 0f32]);
            let lit = get_alpha(n, npc_color);
            out.push(sprite(tex, src_of(n), v, lit, n.rotation, half, n.scale, flip));
            let name = match t {
                493 => "Images/Glow_132",
                507 => "Images/Glow_143",
                422 => "Images/Glow_149",
                _ => "Images/Glow_162",
            };
            if let Some((glow, _)) = (ctx.named)(name) {
                let v3 = [lit[0] as f32 / 255f32 - 0.5f32, lit[1] as f32 / 255f32 - 0.5f32, lit[2] as f32 / 255f32 - 0.5f32];
                let len = (f64::from(v3[0] * v3[0] + v3[1] * v3[1] + v3[2] * v3[2])).sqrt() as f32;
                let k = if t == 517 { 2f32 + len * 9f32 } else { 4f32 + len * 4f32 };
                let opacity = 1f32 - n.alpha as f32 / 255f32;
                for i in 0..4 {
                    let r = i as f32 * (PI / 2f32);
                    let (c, sn) = ((r as f64).cos() as f32, (r as f64).sin() as f32);
                    let vel = n.velocity;
                    let rv = [vel[0] * c - vel[1] * sn, vel[0] * sn + vel[1] * c];
                    let mut at = [v[0] + rv[0] * k, v[1] + rv[1] * k];
                    if t == 517 {
                        at[0] += 2f32;
                    }
                    out.push(sprite(glow, src_of(n), at, cmul([64, 64, 64, 0], opacity), n.rotation, half, n.scale, flip));
                }
            }
            // Main.cs 24541-24593: the force field after the glows (its filter is set by the caller, `FilterScene::pillar_shield`).
            if let Some((perlin, _)) = (ctx.named)(PERLIN) {
                out.extend(force_field(n, perlin, &ctx.pillar_shields));
            }
        }
        // Main.cs 24262-24383: the Eternia crystal. Drawn from the bottom with its own origin, four copies of the body (alpha 0)
        // round it twice (pulsing offset by `0.625 +- sin * 0.125`), the body, the win flash (`ai[1] == 2`: the `CrystalWin`
        // filter belongs to the filter wiring, not here), then, while visible, the purple glow of `GlowMask[239]` (three pulses)
        // and the star flare of `Extra[89]`.
        548 => {
            let frames = frame_count(t).max(1);
            let bottom = [n.position[0] + n.width as f32 / 2f32 - n.screen[0], n.position[1] + n.height as f32 - n.screen[1]];
            let rect = full(tex_size);
            let origin = [tex_size.0 as f32 / 2f32 - 1f32, tex_size.1 as f32 / 2f32 + 30f32 + 8f32];
            let flip_c = !flip;
            let alpha4 = get_alpha(n, npc_color);
            let at = |i: usize, k: f32, a: f32| -> [f32; 2] {
                let mut p = [bottom[0] - tex_size.0 as f32 * n.scale / 2f32, bottom[1] - (tex_size.1 / frames) as f32 * n.scale / 2f32];
                p = [p[0] + half[0] * n.scale, p[1] + (half[1] * n.scale + (n.num46 + n.num47 + n.gfx_offset_y))];
                let r = i as f32 / 4f32 * (PI * 2f32);
                let (c, sn) = ((r as f64).cos() as f32, (r as f64).sin() as f32);
                [p[0] + c * k * a, p[1] + sn * k * a]
            };
            let time = n.global_time;
            let mut num122 = 0.625f32 + (((time * (PI * 2f32) * 0.75f32 + PI) as f64).sin() as f32) * 0.125f32;
            for i in 0..4 {
                let mut c = alpha4;
                c[3] = 0;
                c = cmul(c, 1f32 - num122);
                out.push(sprite(tex, rect, at(i, 4f32, num122), c, n.rotation, origin, n.scale, flip_c));
            }
            out.push(sprite(tex, rect, bottom, alpha4, n.rotation, origin, n.scale, flip_c));
            if n.ai1 == 2f32 {
                let num126 = (n.ai0 / 120f32).min(1f32);
                out.push(sprite(tex, rect, bottom, cmul(color_f(1f32, 1f32, 1f32, 0f32), num126), n.rotation, origin, n.scale, flip_c));
            }
            num122 = 0.625f32 + (((time * (PI * 2f32) * 0.75f32) as f64).sin() as f32) * 0.125f32;
            for i in 0..4 {
                let mut c = alpha4;
                c[3] = 0;
                c = cmul(c, 0.3f32);
                c = cmul(c, 1f32 - num122);
                out.push(sprite(tex, rect, at(i, 4f32, num122), c, n.rotation, origin, n.scale, flip_c));
            }
            if n.alpha < 255 {
                let num128 = time % 3f32 / 3f32;
                let mut num129 = num128;
                if num129 > 0.5f32 {
                    num129 = 1f32 - num128;
                }
                if num129 < 0f32 {
                    num129 = 0f32;
                }
                let num130 = (num128 + 0.5f32) % 1f32;
                let mut num131 = num130;
                if num131 > 0.5f32 {
                    num131 = 1f32 - num130;
                }
                if num131 < 0f32 {
                    num131 = 0f32;
                }
                let mut pos = [bottom[0], bottom[1] + -40f32];
                let color28 = cmul([140, 50, 255, 0], 0.6f32);
                if let Some((glow, gs)) = (ctx.named)("Images/Glow_239") {
                    let g_rect = full(gs);
                    let g_origin = [gs.0 as f32 / 2f32, gs.1 as f32 / 2f32];
                    out.push(sprite(glow, g_rect, pos, color28, n.rotation, g_origin, n.scale * 0.75f32, flip_c));
                    let s2 = 1f32 + num128 * 0.75f32;
                    out.push(sprite(glow, g_rect, pos, cmul(color28, num129), n.rotation, g_origin, n.scale * 0.75f32 * s2, flip_c));
                    let s3 = 1f32 + num130 * 0.75f32;
                    out.push(sprite(glow, g_rect, pos, cmul(color28, num131), n.rotation, g_origin, n.scale * 0.75f32 * s3, flip_c));
                    if let Some((flare, fs)) = (ctx.named)("Images/Extra_89") {
                        let f_rect = full(fs);
                        let f_origin = [fs.0 as f32 / 2f32, fs.1 as f32 / 2f32];
                        let mut scale6 = [0.75f32 * 1.5f32, (1f32 + s3) * 1.5f32];
                        if ctx.dont_take_damage_from_hostiles {
                            scale6[1] *= 0.6f32;
                        }
                        pos[1] -= 6f32;
                        let mut a = sprite(flare, f_rect, pos, cmul(color28, num131), n.rotation + PI / 2f32, f_origin, 1f32, flip_c);
                        a.dst[2] = f_rect[2] * scale6[0];
                        a.dst[3] = f_rect[3] * scale6[1];
                        out.push(a);
                        out.push(sprite(flare, f_rect, pos, clerp(color28, WHITE, 0.5f32), n.rotation + PI / 2f32, f_origin, 1.5f32, flip_c));
                    }
                }
            }
        }
        // Main.cs 25778-25800 and 27684-27687: the rainbow town slime (the body through the `RainbowTownSlime` misc pass, which the
        // record does not carry as a shader), then `Extra[250]` (`DrawNPCExtras`) in the same place, frame and colour.
        681 => {
            generic_draw(n, tex, tex_size, out);
            if let Some((extra, _)) = (ctx.named)("Images/Extra_250") {
                let p = body_place(n, tex_size, half);
                out.push(sprite(extra, src_of(n), p, get_alpha(n, npc_color), n.rotation, half, n.scale, flip));
            }
        }
        // Main.cs 23909-24070 and 22710-22735: Queen Slime. The wings (`Extra[185]`, once at half life), the crown (`Extra[186]`,
        // nudged by the frame), the dash trail (eight afterimages while `ai[0] == 4` and airborne), the body (`GetAlpha`) from the
        // bottom and the gem (`Extra[177]`). The `QueenSlime` misc pass the body and the trail draw with is the 7g4 misc passes' (the
        // record carries no shader for it).
        657 => {
            let frames = frame_count(t).max(1);
            let bottom = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32];
            let center = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
            let top = [bottom[0], n.position[1]];
            let flip_c = !flip;
            let idx = if n.frame[3] != 0 { n.frame[1] / n.frame[3] } else { 0 };
            let fw = tex_size.0 / 2;
            let fh = tex_size.1 / 16;
            let rect = [((idx / frames) * fw) as f32, ((idx % frames) * fh + 2) as f32, fw as f32, (fh - 4) as f32];
            let origin = [rect[2] * 0.5f32, rect[3] * 1f32];
            let rotate = |p: [f32; 2]| -> [f32; 2] {
                if n.rotation == 0f32 {
                    return p;
                }
                let (c, sn) = ((n.rotation as f64).cos() as f32, (n.rotation as f64).sin() as f32);
                let d = [p[0] - bottom[0], p[1] - bottom[1]];
                [bottom[0] + (d[0] * c - d[1] * sn), bottom[1] + (d[0] * sn + d[1] * c)]
            };
            let color19 = clerp(WHITE, npc_color, 0.5f32);
            let nudge = |i: i32, crown: bool| -> f32 {
                let mut v = 0f32;
                match i {
                    1 => v -= 10f32,
                    3 | 5 => v += 10f32,
                    6 => {
                        if crown {
                            v -= 10f32
                        } else {
                            v += 10f32
                        }
                    }
                    4 | 12 | 13 | 14 | 15 => v += 18f32,
                    7 | 8 => v -= 14f32,
                    9 => v -= 16f32,
                    10 => v -= 18f32,
                    11 => v += 20f32,
                    20 => v -= 14f32,
                    21 | 23 => v -= 18f32,
                    22 => v -= 22f32,
                    _ => {}
                }
                v
            };
            if ctx.life.0 <= ctx.life.1 / 2 {
                if let Some((wing, ws)) = (ctx.named)("Images/Extra_185") {
                    let wh = ws.1 / 4;
                    let row = (n.local_ai[3] as i32) / 6;
                    let wr = [0f32, (row * wh) as f32, ws.0 as f32, wh as f32];
                    for i in 0..2 {
                        let (x, mut num, eff) = if i == 1 { (0f32, 0f32, true) } else { (1f32, 0f32, false) };
                        if i == 1 {
                            num = 0f32 - num + 2f32;
                        }
                        let o = [wr[2] * x, wr[3] * 0.5f32];
                        let mut v = rotate([center[0] + num, center[1]]);
                        v = [v[0] - n.screen[0], v[1] - n.screen[1]];
                        let mut num2 = n.velocity[1].clamp(-6f32, 6f32) * -0.1f32;
                        if i == 0 {
                            num2 *= -1f32;
                        }
                        out.push(sprite(wing, wr, v, color19, n.rotation + num2, o, 0.8f32, eff));
                    }
                }
            }
            let mut position11 = [bottom[0] - n.screen[0], bottom[1] - n.screen[1] + 2f32];
            if let Some((crown, cs)) = (ctx.named)("Images/Extra_186") {
                let cr = full(cs);
                let mut v = [center[0], center[1] + nudge(idx, true)];
                v = rotate(v);
                v = [v[0] - n.screen[0], v[1] - n.screen[1]];
                // The trail is drawn before the crown, in vanilla's order.
                if n.ai0 == 4f32 && n.velocity[1] != 0f32 {
                    let k = if n.ai2 == 1f32 { 6f32 } else { 1f32 };
                    for i in (0..8usize).rev() {
                        let num104 = 1f32 - i as f32 / 8f32;
                        let old = ctx.trail.get(i).copied().unwrap_or([0f32, 0f32]);
                        let mut p = [old[0] + n.width as f32 * 0.5f32, old[1] + n.height as f32];
                        let lerp = [p[0] + (bottom[0] - p[0]) * 0.75f32, p[1] + (bottom[1] - p[1]) * 0.75f32];
                        p = [p[0] - (bottom[0] - lerp[0]) * k, p[1] - (bottom[1] - lerp[1]) * k];
                        p = [p[0] - n.screen[0], p[1] - n.screen[1]];
                        out.push(sprite(tex, rect, p, cmul(color19, num104), n.rotation, origin, n.scale, flip_c));
                    }
                }
                out.push(sprite(crown, cr, v, color19, n.rotation, [cr[2] * 0.5f32, cr[3] * 0.5f32], 1f32, flip_c));
            }
            out.push(sprite(tex, rect, position11, get_alpha(n, color19), n.rotation, origin, n.scale, flip_c));
            if let Some((gem, gs)) = (ctx.named)("Images/Extra_177") {
                let gr = full(gs);
                position11 = [center[0], top[1] - gr[3] + 44f32 + nudge(idx, false)];
                position11 = rotate(position11);
                position11 = [position11[0] - n.screen[0], position11[1] - n.screen[1]];
                out.push(sprite(gem, gr, position11, color19, n.rotation, [gr[2] * 0.5f32, gr[3] * 0.5f32], 1f32, flip_c));
            }
        }
        // Main.cs 24475 and 26889-27210: the Empress of Light (see `empress_draw`).
        636 => empress_draw(n, tex, half, ctx, npc_color, ctx.empress_enraged, out),
        // Main.cs 26709: 488 draws nothing.
        488 => {}
        // Main.cs 25849-25856: the body (and its tint) at the centre.
        267 => {
            let c = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
            let p = [c[0] + 0f32 - n.screen[0], c[1] + (n.num47 + n.num46 + n.gfx_offset_y) - n.screen[1]];
            out.push(sprite(tex, src_of(n), p, get_alpha(n, npc_color), n.rotation, half, n.scale, flip));
            if n.color != [0, 0, 0, 0] {
                out.push(sprite(tex, src_of(n), p, get_color(n, npc_color), n.rotation, half, n.scale, flip));
            }
        }
        // Main.cs 24643-24665: the body at the centre, then the pink trail (whole sheet) from `oldPos[len - 1]` to `oldPos[0]`.
        519 => {
            let v = place(n, tex_size, half, n.num47, [0f32, 0f32]);
            out.push(sprite(tex, src_of(n), v, get_alpha(n, npc_color), n.rotation, half, n.scale, flip));
            let len = ctx.trail.len();
            let num357 = 1f32 / len as f32 * 0.7f32;
            for k in (0..len).rev() {
                let num359 = (len - k) as f32 / len as f32;
                let mut pink = cmul([255, 192, 203, 255], 1f32 - num357 * k as f32 / 1f32);
                pink[3] = (pink[3] as i32 as f32 * (1f32 - num359)) as u8;
                let old = ctx.trail[k];
                let p = [v[0] + old[0] - n.position[0], v[1] + old[1] - n.position[1]];
                let rot = ctx.rots.get(k).copied().unwrap_or(0f32);
                out.push(sprite(tex, full(tex_size), p, pink, rot, half, n.scale * (0.3f32 + (1.1f32 - 0.3f32) * num359), flip));
            }
        }
        // Main.cs 24666-24688: the white trail (whole sheet), then `Extra_57` at the centre; no body.
        522 => {
            let v = place(n, tex_size, half, n.num47, [0f32, 0f32]);
            let len = ctx.trail.len();
            let num374 = 1f32 / len as f32 * 1.1f32;
            for k in (0..len).rev() {
                let num376 = (len - k) as f32 / len as f32;
                let mut white = cmul(WHITE, 1f32 - num374 * k as f32 / 1f32);
                white[3] = (white[3] as i32 as f32 * (1f32 - num376)) as u8;
                let old = ctx.trail[k];
                let p = [v[0] + old[0] - n.position[0], v[1] + old[1] - n.position[1]];
                let rot = ctx.rots.get(k).copied().unwrap_or(0f32);
                out.push(sprite(tex, full(tex_size), p, white, rot, half, n.scale * (0.8f32 + (0.3f32 - 0.8f32) * num376), flip));
            }
            if let Some((sheet, size)) = (ctx.named)("Images/Extra_57") {
                let origin = [size.0 as f32 / 2f32, size.1 as f32 / 2f32];
                out.push(sprite(sheet, full(size), v, WHITE_ALPHA0, 0f32, origin, n.scale, flip));
            }
        }
        // Main.cs 23068-23101: `Extra_289` at `Top` (the ring of `localAI[]`), then the generic body.
        693 => {
            if let Some((sheet, size)) = (ctx.named)("Images/Extra_289") {
                let num25 = n.local_ai[1];
                let num26 = num25 - 60f32;
                let num27 = n.local_ai[0];
                let mut num28 = 1f32;
                let num29 = n.local_ai[3];
                let mut num30 = num27 * 0.016f32 * num29;
                let mut num31 = 1f32;
                let num32 = n.local_ai[2] / 10f32;
                if num32 > 0f32 {
                    num28 += num32 * 0.2f32;
                    num31 -= num32 * 0.25f32;
                }
                let mut color8 = color_f(num31, num31, num31, num31 / 2f32);
                if num27 < 60f32 {
                    let num33 = crate::npc_draw::remap(num27, 0f32, 60f32, 0f32, 1f32);
                    num28 = num33 * num33;
                    let b = (num28 * 255f32) as u8;
                    color8 = [b, b, b, b / 2];
                } else if num27 > num26 {
                    let mut num34 = crate::npc_draw::remap(num27, num26, num25, 0f32, 1f32);
                    num34 *= num34;
                    num30 += num34 * 1.7f32 * num29;
                    num28 += num34;
                    let b = ((1f32 - num34) * 255f32) as u8;
                    color8 = [b, b, b, b / 2];
                }
                let top = [n.position[0] + n.width as f32 / 2f32 - n.screen[0], n.position[1] - n.screen[1]];
                let origin = [size.0 as f32 * 0.5f32, size.1 as f32 * 0.5f32];
                out.push(sprite(sheet, full(size), top, color8, num30, origin, num28, false));
            }
            generic_draw(n, tex, tex_size, out);
        }
        // Main.cs 23207-23228: the golden key (`Item_327`) behind the body, then the generic body.
        71 => {
            if let Some((sheet, size)) = (ctx.named)("Images/Item_327") {
                let mut zero2 = [0f32, 0f32];
                let mut num44 = 0f32;
                zero2[1] -= n.velocity[1] * 0.3f32;
                zero2[0] -= n.velocity[0] * 0.6f32;
                num44 += n.velocity[0] * 0.09f32;
                if n.frame[1] == 120 {
                    zero2[1] += 2f32;
                }
                if n.frame[1] == 360 {
                    zero2[1] -= 2f32;
                }
                if n.frame[1] == 480 {
                    zero2[1] -= 6f32;
                }
                let rect = item_draw_frame(327, size, 0);
                let p = [
                    n.position[0] - n.screen[0] + (n.width / 2) as f32 + zero2[0],
                    n.position[1] - n.screen[1] + (n.height / 2) as f32 + zero2[1],
                ];
                out.push(sprite(sheet, rect, p, npc_color, num44, [rect[2] / 2f32, rect[3] / 2f32], 1f32, false));
            }
            generic_draw(n, tex, tex_size, out);
        }
        // Main.cs 26327-26348: the body, `GlowMask[164]`, then the gun (`Extra_56` and `GlowMask[165]`) at `Top + (0, 20)`,
        // turned by `localAI[3]`.
        520 => {
            generic_draw(n, tex, tex_size, out);
            if let Some((glow, _)) = (ctx.named)("Images/Glow_164") {
                out.push(sprite(glow, src_of(n), body_place(n, tex_size, half), WHITE_ALPHA0, n.rotation, half, n.scale, flip));
            }
            let mut origin = [4f32, 4f32];
            let gun = (ctx.named)("Images/Extra_56");
            if flip {
                if let Some((_, size)) = gun {
                    origin[0] = size.0 as f32 - origin[0];
                }
            }
            let top = [n.position[0] + n.width as f32 / 2f32, n.position[1]];
            let mut zero6 = [0f32 + (top[0] + 0f32), 0f32 + (top[1] + 20f32)];
            zero6 = [zero6[0] - n.screen[0], zero6[1] - n.screen[1]];
            zero6[1] += n.gfx_offset_y;
            let mut num278 = n.local_ai[3];
            if flip {
                num278 += PI;
            }
            if let Some((sheet, size)) = gun {
                out.push(sprite(sheet, full(size), zero6, npc_color, num278, origin, n.scale, flip));
            }
            if let Some((glow, size)) = (ctx.named)("Images/Glow_165") {
                out.push(sprite(glow, full(size), zero6, WHITE_ALPHA0, num278, origin, n.scale, flip));
            }
        }
        // Main.cs 25813-25848: the body squashed by `oldPos[9]` while on the ground, snapped near the tile grid.
        685 => {
            let mut scale7 = [n.scale, n.scale];
            let mut num238 = n.rotation;
            if let Some(&v59) = ctx.trail.get(9) {
                if v59 != [0f32, 0f32] && n.velocity[1] == 0f32 {
                    let v60 = [v59[0] - n.position[0], v59[1] - n.position[1]];
                    let num240 = ((v60[0] / 30f32 * (PI * 2f32)) as f64).sin() as f32;
                    let num241 = ((v60[1] / 30f32 * (PI * 2f32)) as f64).sin() as f32;
                    let len = (f64::from(v60[0] * v60[0] + v60[1] * v60[1])).sqrt() as f32;
                    let num242 = crate::npc_draw::remap(len, 0f32, 30f32, 0f32, 1f32);
                    scale7[0] += num240 * num242 * 0.25f32;
                    scale7[1] += num241 * num242 * 0.25f32;
                    let num243 = ((crate::npc_draw::remap(len, 0f32, 20f32, 0f32, 1f32) * (PI * 2f32)) as f64).sin() as f32;
                    num238 += num243 * (PI / 4f32) * 0.1f32 * n.sprite_direction as f32;
                }
            }
            let frames = frame_count(t).max(1);
            let mut v61 = [
                n.position[0] - n.screen[0] + (n.width / 2) as f32 - tex_size.0 as f32 * n.scale / 2f32 + half[0] * n.scale,
                n.position[1] - 2f32 - n.screen[1] + n.height as f32 - tex_size.1 as f32 * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47 + n.num46 + n.gfx_offset_y,
            ];
            if n.velocity[1] == 0f32 {
                v61 = [v61[0].floor(), v61[1].floor()];
                let num244 = 2;
                let num245 = v61[0] % 16f32;
                if num245 < num244 as f32 {
                    v61[0] -= num245;
                }
                if num245 > (16 - num244) as f32 {
                    v61[0] += 16f32 - num245;
                }
            }
            let mut s = sprite(tex, src_of(n), v61, get_alpha(n, npc_color), num238, half, scale7[0], flip);
            s.dst[3] = n.frame[3] as f32 * scale7[1];
            out.push(s);
        }
        // Main.cs 23102-23128: the chain from the centre to (`ai[1]`, `ai[2]`), the base there; the body takes the chain's
        // angle as its rotation (vanilla writes `rotation` in the draw).
        70 => {
            let mut v8 = [n.position[0] + (n.width / 2) as f32, n.position[1] + (n.height / 2) as f32];
            let mut num35 = n.ai1 - v8[0];
            let mut num36 = n.ai2 - v8[1];
            let num37 = (f64::from(num36)).atan2(f64::from(num35)) as f32 - 1.57f32;
            if let Some((chain, size)) = (ctx.named)("Images/Chain") {
                let origin = [size.0 as f32 * 0.5f32, size.1 as f32 * 0.5f32];
                loop {
                    let mut height2 = 12;
                    let mut num38 = (f64::from(num35 * num35 + num36 * num36)).sqrt() as f32;
                    let last = num38 < 20f32;
                    if last {
                        height2 = num38 as i32 - 20 + 12;
                    }
                    num38 = 12f32 / num38;
                    num35 *= num38;
                    num36 *= num38;
                    v8[0] += num35;
                    v8[1] += num36;
                    num35 = n.ai1 - v8[0];
                    num36 = n.ai2 - v8[1];
                    let c = (ctx.light_at)(v8[0] as i32 / 16, (v8[1] / 16f32) as i32);
                    out.push(sprite(chain, [0f32, 0f32, size.0 as f32, height2 as f32], [v8[0] - n.screen[0], v8[1] - n.screen[1]], c, num37, origin, 1f32, false));
                    if last {
                        break;
                    }
                }
            }
            if let Some((base, size)) = (ctx.named)("Images/Spike_Base") {
                let c = (ctx.light_at)(n.ai1 as i32 / 16, (n.ai2 / 16f32) as i32);
                let origin = [size.0 as f32 * 0.5f32, size.1 as f32 * 0.5f32];
                out.push(sprite(base, full(size), [n.ai1 - n.screen[0], n.ai2 - n.screen[1]], c, num37 - 0.75f32, origin, 1f32, false));
            }
            let body = NpcDraw { rotation: num37, ..*n };
            generic_draw(&body, tex, tex_size, out);
        }
        // Main.cs 22818-22889 (aiStyle 13): the vine from the centre to the anchor tile (`ai[0]`, `ai[1]`), then the body.
        43 | 56 | 175 | 259 | 260 => {
            let mut v2 = [n.position[0] + (n.width / 2) as f32, n.position[1] + (n.height / 2) as f32];
            let ax = n.ai0 * 16f32 + 8f32;
            let ay = n.ai1 * 16f32 + 8f32;
            let mut num5 = ax - v2[0];
            let mut num6 = ay - v2[1];
            let rotation2 = (f64::from(num6)).atan2(f64::from(num5)) as f32 - 1.57f32;
            // 56 draws `Chain5` cut and centred with `Chain4`'s size.
            let (sheet_name, size_name) = match t {
                56 => ("Images/Chain5", "Images/Chain4"),
                175 => ("Images/Chain14", "Images/Chain14"),
                259 => ("Images/Chain24", "Images/Chain24"),
                260 => ("Images/Chain25", "Images/Chain25"),
                _ => ("Images/Chain4", "Images/Chain4"),
            };
            if let (Some((sheet, _)), Some((_, size))) = ((ctx.named)(sheet_name), (ctx.named)(size_name)) {
                let origin = [size.0 as f32 * 0.5f32, size.1 as f32 * 0.5f32];
                loop {
                    let mut num7 = 28;
                    let mut num8 = 40;
                    if t == 259 || t == 260 {
                        num8 = 20;
                        num7 = 12;
                    }
                    let mut num9 = (f64::from(num5 * num5 + num6 * num6)).sqrt() as f32;
                    let last = num9 < num8 as f32;
                    if last {
                        num7 = num9 as i32 - num8 + num7;
                    }
                    num9 = num7 as f32 / num9;
                    num5 *= num9;
                    num6 *= num9;
                    v2[0] += num5;
                    v2[1] += num6;
                    num5 = ax - v2[0];
                    num6 = ay - v2[1];
                    let mut c = (ctx.light_at)(v2[0] as i32 / 16, (v2[1] / 16f32) as i32);
                    if t == 259 || t == 260 {
                        c[2] = 255;
                        c[0] = c[0].max(100);
                        c[1] = c[1].max(150);
                    }
                    out.push(sprite(sheet, [0f32, 0f32, size.0 as f32, num7 as f32], [v2[0] - n.screen[0], v2[1] - n.screen[1]], c, rotation2, origin, 1f32, false));
                    if last {
                        break;
                    }
                }
            }
            generic_draw(n, tex, tex_size, out);
        }
        // Main.cs 22899-22932: the two arms from the body towards `Main.npc[ai[1]]` (Pumpking's head; no `active` test), each
        // lit at its place; then the body.
        328 => {
            if let Some((arm, size)) = (ctx.named)("Images/PumpkingArm") {
                let head = (ctx.npc)(n.ai1 as i32);
                let mut v4 = [n.position[0] + n.width as f32 * 0.5f32 - 5f32 * n.ai0, n.position[1] + 20f32];
                for i in 0..2 {
                    let mut num11 = head.position[0] + (head.width / 2) as f32 - v4[0];
                    let mut num12 = head.position[1] + (head.height / 2) as f32 - 30f32 - v4[1];
                    let num13;
                    if i == 0 {
                        num11 -= 200f32 * n.ai0;
                        num12 += 130f32;
                        let d = (f64::from(num11 * num11 + num12 * num12)).sqrt() as f32;
                        num13 = 92f32 / d;
                    } else {
                        num11 -= 50f32 * n.ai0;
                        num12 += 80f32;
                        let d = (f64::from(num11 * num11 + num12 * num12)).sqrt() as f32;
                        num13 = 60f32 / d;
                    }
                    v4[0] += num11 * num13;
                    v4[1] += num12 * num13;
                    let rotation4 = (f64::from(num12)).atan2(f64::from(num11)) as f32 - 1.57f32;
                    let c = (ctx.light_at)(v4[0] as i32 / 16, (v4[1] / 16f32) as i32);
                    let origin = [size.0 as f32 * 0.5f32, size.1 as f32 * 0.5f32];
                    out.push(sprite(arm, full(size), [v4[0] - n.screen[0], v4[1] - n.screen[1]], c, rotation4, origin, 1f32, false));
                    if i == 0 {
                        v4[0] += num11 * num13 / 2f32;
                        v4[1] += num12 * num13 / 2f32;
                    }
                }
            }
            generic_draw(n, tex, tex_size, out);
        }
        // 325, 327 (Mourning Wood, Pumpking). 327 first draws its cloak (Main.cs 22891-22898): `PumpkingCloak`'s cell
        // `localAI[1]` (of 5) at `Center + (0, 80)`, lit there, unflipped. Then the body, then (26060-26077) the face sheet
        // (`TreeFace`, `PumpkingFace`) in white at the body's frame, and nine fading copies, each jittered by
        // `Main.rand.Next(-10, 11) * 0.2` in x, then in y.
        325 | 327 => {
            if t == 327 {
                if let Some((cloak, size)) = (ctx.named)("Images/PumpkingCloak") {
                    let v3 = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32 + 80f32];
                    let num10 = n.local_ai[1] as i32;
                    let c = (ctx.light_at)(v3[0] as i32 / 16, (v3[1] / 16f32) as i32);
                    let cell = size.1 / 5;
                    let src = [0f32, (cell * num10) as f32, size.0 as f32, cell as f32];
                    let origin = [size.0 as f32 * 0.5f32, size.1 as f32 * 0.5f32 / 5f32];
                    out.push(sprite(cloak, src, [v3[0] - n.screen[0], v3[1] - n.screen[1]], c, 0f32, origin, 1f32, false));
                }
            }
            generic_draw(n, tex, tex_size, out);
            let face = if t == 327 { "Images/PumpkingFace" } else { "Images/TreeFace" };
            if let Some((sheet, _)) = (ctx.named)(face) {
                let p = post_place(n, tex_size, half);
                out.push(sprite(sheet, src_of(n), p, WHITE, n.rotation, half, n.scale, flip));
                let mut rand = ctx.rand.borrow_mut();
                for k in 1..10 {
                    let v = (110 - k * 10) as u8;
                    let jx = rand.next_range(-10, 11) as f32 * 0.2f32;
                    let jy = rand.next_range(-10, 11) as f32 * 0.2f32;
                    out.push(sprite(sheet, src_of(n), [p[0] + jx, p[1] + jy], [v, v, v, v], n.rotation, half, n.scale, flip));
                }
            }
        }
        // 594 (the windy balloon, Main.cs 24156-24170): from `Top`, origin at the top centre, the cell `frame.Y` of the 8-column
        // sheet. With a slave slime: its held item (`DrawNPC_SlimeItem` with the balloon's light and rotation), the sheet's
        // first cell in the slime's `GetAlpha` and `GetColor`, all at the slime's scale; then the balloon's cell.
        594 => {
            let top = [n.position[0] + n.width as f32 / 2f32 - n.screen[0], n.position[1] - n.screen[1]];
            let w = tex_size.0 / 8;
            let h = tex_size.1;
            let rect8 = [(w * n.frame[1]) as f32, 0f32, w as f32, h as f32];
            let value26 = [0f32, 0f32, w as f32, h as f32];
            let origin = [rect8[2] * 0.5f32, rect8[3] * 0f32];
            let mut scale5 = 1f32;
            if let Some(slave) = ctx.slave {
                scale5 = slave.draw.scale;
                if slave.draw.ai1 > 0f32 {
                    if let Some((item_tex, item_frame)) = slave.item {
                        slime_item_draw(&slave.draw, slave.tex_size, item_tex, item_frame, slave.direction, npc_color, n.rotation, out);
                    }
                }
                out.push(sprite(tex, value26, top, get_alpha(&slave.draw, npc_color), n.rotation, origin, scale5, flip));
                out.push(sprite(tex, value26, top, get_color(&slave.draw, npc_color), n.rotation, origin, scale5, flip));
            }
            out.push(sprite(tex, rect8, top, get_alpha(n, npc_color), n.rotation, origin, scale5, flip));
        }
        // 696 (Main.cs 24118-24145): from `Bottom`, the cell (`frame.Y / 9`, `frame.Y % 9`) of the 6 x 27 sheet, origin at the
        // bottom centre 4 px up, in `GetAlpha`; then the cell 18 rows down twice in (255, 255, 255, 127) times the opacity, the
        // second jittered by `Utils.RandomInt(ref seed, -1, 2)` in x, then y, from `Main.TileFrameSeed` (the first's draws are
        // made and dropped). With `ai[0] == 2` and `ai[1] < 60`, the temporary bubble with emote 0 (`DrawTemporaryBubble`,
        // the player's gravity not reversed, as the client's emote layer).
        696 => {
            let bottom = [n.position[0] + n.width as f32 / 2f32 - n.screen[0], n.position[1] + n.height as f32 - n.screen[1]];
            let w = tex_size.0 / 6;
            let h = tex_size.1 / 27;
            let mut rect = [(w * (n.frame[1] / 9)) as f32, (h * (n.frame[1] % 9)) as f32, w as f32, h as f32];
            let mut origin = [rect[2] * 0.5f32, rect[3] * 1f32];
            origin[1] -= 4f32;
            out.push(sprite(tex, rect, bottom, get_alpha(n, npc_color), n.rotation, origin, n.scale, flip));
            rect[1] = (h * (n.frame[1] % 9) + h * 18) as f32;
            let mut seed = ctx.tile_frame_seed;
            let opacity = 1f32 - n.alpha as f32 / 255f32;
            let c = cmul([255, 255, 255, 127], opacity);
            for i in 0..2 {
                let mut v = [random_int(&mut seed, -1, 2) as f32, 0f32];
                v[1] = random_int(&mut seed, -1, 2) as f32;
                if i == 0 {
                    v = [0f32, 0f32];
                }
                out.push(sprite(tex, rect, [bottom[0] + v[0], bottom[1] + v[1]], c, n.rotation, origin, n.scale, flip));
            }
            if n.ai0 == 2f32 {
                let num112 = 60;
                if n.ai1 < num112 as f32 {
                    if let Some((sheet, size)) = (ctx.named)("Images/Extra_48") {
                        let pose = crate::emote::EntityPose { top_x: n.position[0] + n.width as f32 / 2f32, visual_y: n.position[1], direction: ctx.direction, width: n.width };
                        let env = crate::emote::EmoteEnv { screen_position: crate::dust::Vec2::new(n.screen[0], n.screen[1]), screen_width: 0, screen_height: 0, reverse_gravity: false };
                        let sheet = crate::emote::EmoteSheet { texture: sheet, width: size.0, height: size.1 };
                        let vertical = crate::emote::sheet_vertical_frames(EMOTE_COUNT);
                        crate::emote::draw_temporary_bubble(0, num112, num112 - n.ai1 as i32, pose, &env, &sheet, vertical, out);
                    }
                }
            }
        }
        // Main.cs 26078-26087: the body, then `IceQueen` in white and four fading copies back along the velocity.
        345 => {
            generic_draw(n, tex, tex_size, out);
            if let Some((sheet, _)) = (ctx.named)("Images/IceQueen") {
                let p = post_place(n, tex_size, half);
                out.push(sprite(sheet, src_of(n), p, WHITE, n.rotation, half, n.scale, flip));
                for k in 1..5 {
                    let v = (100 - k * 10) as u8;
                    let back = [n.velocity[0] * k as f32 * 0.2f32, n.velocity[1] * k as f32 * 0.2f32];
                    out.push(sprite(sheet, src_of(n), [p[0] - back[0], p[1] - back[1]], [v, v, v, v], n.rotation, half, n.scale, flip));
                }
            }
        }
        // Main.cs 22783-22817: the chain from the centre to the anchor tile (`ai[0]`, `ai[1]`), `Chain11` and `Chain10` in turn
        // (both cut and centred with `Chain10`'s size, 28 px tall), at 0.75; then the body.
        101 => {
            let mut flag3 = true;
            let mut v = [n.position[0] + (n.width / 2) as f32, n.position[1] + (n.height / 2) as f32];
            let ax = n.ai0 * 16f32 + 8f32;
            let ay = n.ai1 * 16f32 + 8f32;
            let mut num = ax - v[0];
            let mut num2 = ay - v[1];
            let rotation = (f64::from(num2)).atan2(f64::from(num)) as f32 - 1.57f32;
            if let (Some((c10, size)), Some((c11, _))) = ((ctx.named)("Images/Chain10"), (ctx.named)("Images/Chain11")) {
                let origin = [size.0 as f32 * 0.5f32, size.1 as f32 * 0.5f32];
                loop {
                    let num3 = 0.75f32;
                    let mut height = 28;
                    let mut num4 = (f64::from(num * num + num2 * num2)).sqrt() as f32;
                    let last = num4 < 28f32 * num3;
                    if last {
                        height = num4 as i32 - 40 + 28;
                    }
                    num4 = 20f32 * num3 / num4;
                    num *= num4;
                    num2 *= num4;
                    v[0] += num;
                    v[1] += num2;
                    num = ax - v[0];
                    num2 = ay - v[1];
                    let c = (ctx.light_at)(v[0] as i32 / 16, (v[1] / 16f32) as i32);
                    let sheet = if !flag3 { c10 } else { c11 };
                    flag3 = !flag3;
                    out.push(sprite(sheet, [0f32, 0f32, size.0 as f32, height as f32], [v[0] - n.screen[0], v[1] - n.screen[1]], c, rotation, origin, num3, false));
                    if last {
                        break;
                    }
                }
            }
            generic_draw(n, tex, tex_size, out);
        }
        // Main.cs 23187-23206 and 26472-26500: the ninja behind the body, the body, then the crown (`Extra_39`) by the frame.
        50 => {
            if let Some((ninja, size)) = (ctx.named)("Images/Ninja") {
                let mut zero = [0f32, 0f32];
                let mut num43 = 0f32;
                zero[1] -= n.velocity[1];
                zero[0] -= n.velocity[0] * 2f32;
                num43 += n.velocity[0] * 0.05f32;
                if n.frame[1] == 120 {
                    zero[1] += 2f32;
                }
                if n.frame[1] == 360 {
                    zero[1] -= 2f32;
                }
                if n.frame[1] == 480 {
                    zero[1] -= 6f32;
                }
                let p = [n.position[0] - n.screen[0] + (n.width / 2) as f32 + zero[0], n.position[1] - n.screen[1] + (n.height / 2) as f32 + zero[1]];
                out.push(sprite(ninja, full(size), p, npc_color, num43, [(size.0 / 2) as f32, (size.1 / 2) as f32], 1f32, false));
            }
            generic_draw(n, tex, tex_size, out);
            if let Some((crown, size)) = (ctx.named)("Images/Extra_39") {
                let cell = tex_size.1 / frame_count(t).max(1);
                let num307 = match if cell > 0 { n.frame[1] / cell } else { 0 } {
                    0 => 2f32,
                    1 => -6f32,
                    2 => 2f32,
                    3 => 10f32,
                    4 => 2f32,
                    _ => 0f32,
                };
                let mut c4 = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
                c4[1] += n.gfx_offset_y - (70f32 - num307) * n.scale;
                out.push(sprite(crown, full(size), [c4[0] - n.screen[0], c4[1] - n.screen[1]], npc_color, 0f32, [size.0 as f32 / 2f32, size.1 as f32 / 2f32], 1f32, flip));
            }
        }
        // Main.cs 23229-23232: the antlion's body below it (turned against the head), then the head.
        69 => {
            if let Some((body, size)) = (ctx.named)("Images/AntlionBody") {
                let p = [n.position[0] - n.screen[0] + (n.width / 2) as f32, n.position[1] - n.screen[1] + n.height as f32 + 14f32];
                out.push(sprite(body, full(size), p, npc_color, (0f32 - n.rotation) * 0.3f32, [(size.0 / 2) as f32, (size.1 / 2) as f32], 1f32, false));
            }
            generic_draw(n, tex, tex_size, out);
        }
        // Main.cs 22933-22979: the two bones from the hand towards `Main.npc[ai[1]]` (the head; no `active` test), `Arm_Bone_3` while
        // `localAI[3] == 1`, cut and centred with `Arm_Bone`'s size, each lit at its place; then the body. The dust of the second
        // bone is spawned by the caller once a tick ([`crate::npc_draw::PrimeArm::dust`]: kind 5, scale 2).
        36 => {
            let sheet = if n.local_ai[3] == 1f32 { "Images/Arm_Bone_3" } else { "Images/Arm_Bone" };
            if let (Some((bone, _)), Some((_, size))) = ((ctx.named)(sheet), (ctx.named)("Images/Arm_Bone")) {
                let head = (ctx.npc)(n.ai1 as i32);
                let arm = crate::npc_draw::prime_arm(n.position, n.width, n.ai0, head.position, (head.width, head.height));
                crate::npc_draw::prime_arm_draw(n, &arm, bone, size, ctx.light_at, out);
            }
            generic_draw(n, tex, tex_size, out);
        }
        // Main.cs 26639-26658: the body, then the glow four times at `UnitX.RotatedBy(i * pi / 2) * k` in (64, 64, 64, 0) (k 2 for
        // 315, 4 for 346) and once in (200, 200, 200, 200) (315) or (200, 200, 200, 100) (346), from the bottom. 346 below half its
        // life draws `SantaTank` instead of the body (Main.cs 25659-25662).
        315 | 346 => {
            let p = post_place(n, tex_size, half);
            if t == 346 && f64::from(ctx.life.0) < f64::from(ctx.life.1) * 0.5 {
                if let Some((tank, _)) = (ctx.named)("Images/SantaTank") {
                    let body = [p[0], p[1] + n.num46 + n.gfx_offset_y];
                    out.push(sprite(tank, src_of(n), body, get_alpha(n, npc_color), n.rotation, half, n.scale, flip));
                }
            } else {
                generic_draw(n, tex, tex_size, out);
            }
            let (name, k, main) = if t == 315 { ("Images/Glow_255", 2f32, [200, 200, 200, 200]) } else { ("Images/Glow_254", 4f32, [200, 200, 200, 100]) };
            if let Some((glow, _)) = (ctx.named)(name) {
                let at = [p[0], p[1] + n.gfx_offset_y];
                for i in 0..4 {
                    let r = i as f32 * (PI / 2f32);
                    let (c, s) = ((r as f64).cos() as f32, (r as f64).sin() as f32);
                    let rv = [1f32 * c - 0f32 * s, 1f32 * s + 0f32 * c];
                    out.push(sprite(glow, src_of(n), [at[0] + rv[0] * k, at[1] + rv[1] * k], [64, 64, 64, 0], n.rotation, half, n.scale, flip));
                }
                out.push(sprite(glow, src_of(n), at, main, n.rotation, half, n.scale, flip));
            }
        }
        // Main.cs 25663-25667: the body one pixel shorter, no tint.
        356 => {
            let mut src = src_of(n);
            src[3] -= 1f32;
            out.push(sprite(tex, src, body_place(n, tex_size, half), get_alpha(n, npc_color), n.rotation, half, n.scale, flip));
        }
        // Main.cs 25668-25706: at `ai[2] == 0`, upside down (`rotation` +-3.14) takes `num47 = 2`, and on a wall (1.57, 4.71) one pixel
        // towards it; 360 in `GetAlpha(npcColor)`, 655 in `GetAlpha(Color.Orange)`; no tint.
        360 | 655 => {
            let mut num227 = 0f32;
            let mut m = *n;
            if n.ai2 == 0f32 {
                if n.rotation == 3.14f32 || n.rotation == -3.14f32 {
                    m.num47 = 2f32;
                }
                if ctx.direction < 0 && (n.rotation == 1.57f32 || n.rotation == 4.71f32) {
                    num227 = 1f32;
                }
                if ctx.direction > 0 && (n.rotation == 1.57f32 || n.rotation == 4.71f32) {
                    num227 = -1f32;
                }
            }
            let frames = frame_count(t).max(1);
            let p = [
                m.position[0] - m.screen[0] + (m.width / 2) as f32 - tex_size.0 as f32 * m.scale / 2f32 + half[0] * m.scale + num227,
                m.position[1] - m.screen[1] + m.height as f32 - tex_size.1 as f32 * m.scale / frames as f32 + 4f32 + half[1] * m.scale + m.num47 + m.num46 + m.gfx_offset_y,
            ];
            let c = if t == 655 { get_alpha(n, [255, 165, 0, 255]) } else { get_alpha(n, npc_color) };
            out.push(sprite(tex, src_of(n), p, c, n.rotation, half, n.scale, flip));
        }
        // Main.cs 23877-23906: the statue's six tiles of `Tiles_105` (style `ai[1]`, the right-facing column at `direction == 1`)
        // around the centre, 3 px up; no body.
        690 => {
            if let Some((tiles, _)) = (ctx.named)("Images/Tiles_105") {
                let c = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
                let mut p10 = [c[0] - n.screen[0], c[1] - n.screen[1]];
                p10[1] -= 3f32;
                let alpha2 = get_alpha(n, npc_color);
                let num92 = n.ai1 as i32;
                let num93 = 55;
                let num94 = 3;
                let num95 = num92 % num93;
                let mut num96 = num92 / num93;
                if ctx.direction == 1 {
                    num96 += num94;
                }
                for num97 in 0..2 {
                    for num98 in 0..3 {
                        let x = num95 * 36 + num97 * 18;
                        let y2 = num96 * 54 + num98 * 18;
                        let origin = [(1f32 - num97 as f32) * 16f32, (1.5f32 - num98 as f32) * 16f32];
                        out.push(sprite(tiles, [x as f32, y2 as f32, 16f32, 16f32], p10, alpha2, n.rotation, origin, 1f32, false));
                    }
                }
            }
        }
        // Main.cs 25767-25776 and 26625-26634: the body (and tint) with the origin 10 px left, then `GlowMask[163]` from the bottom in
        // (255 - alpha) and four (64, 64, 64, 0) copies along the velocity (`k = 0.5 + |GetAlpha(npcColor) - 0.5| * 0.5`).
        518 => {
            let origin = [half[0] + -10f32, half[1] + 0f32];
            let body = body_place(n, tex_size, half);
            out.push(sprite(tex, src_of(n), body, get_alpha(n, npc_color), n.rotation, origin, n.scale, flip));
            if n.color != [0, 0, 0, 0] {
                out.push(sprite(tex, src_of(n), body, get_color(n, npc_color), n.rotation, origin, n.scale, flip));
            }
            if let Some((glow, _)) = (ctx.named)("Images/Glow_163") {
                let p = post_place(n, tex_size, half);
                let at = [p[0], p[1] + n.gfx_offset_y];
                let a = (255 - n.alpha).clamp(0, 255) as u8;
                out.push(sprite(glow, src_of(n), at, [a, a, a, a], n.rotation, origin, n.scale, flip));
                let lit = get_alpha(n, npc_color);
                let v3 = [lit[0] as f32 / 255f32 - 0.5f32, lit[1] as f32 / 255f32 - 0.5f32, lit[2] as f32 / 255f32 - 0.5f32];
                let k = 0.5f32 + (f64::from(v3[0] * v3[0] + v3[1] * v3[1] + v3[2] * v3[2])).sqrt() as f32 * 0.5f32;
                for i in 0..4 {
                    let r = i as f32 * (PI / 2f32);
                    let (c, s) = ((r as f64).cos() as f32, (r as f64).sin() as f32);
                    let v = n.velocity;
                    let rv = [v[0] * c - v[1] * s, v[0] * s + v[1] * c];
                    out.push(sprite(glow, src_of(n), [at[0] + rv[0] * k, at[1] + rv[1] * k], [64, 64, 64, 0], n.rotation, origin, n.scale, flip));
                }
            }
        }
        // Main.cs 26387-26393: the body, then `GlowMask[109]` (the frame) and `GlowMask[108]` (the whole sheet) in (255, 255, 255, 200).
        437 => {
            generic_draw(n, tex, tex_size, out);
            let at = body_place(n, tex_size, half);
            if let Some((glow, _)) = (ctx.named)("Images/Glow_109") {
                out.push(sprite(glow, src_of(n), at, [255, 255, 255, 200], n.rotation, half, n.scale, flip));
            }
            if let Some((glow, size)) = (ctx.named)("Images/Glow_108") {
                out.push(sprite(glow, full(size), at, [255, 255, 255, 200], n.rotation, half, n.scale, flip));
            }
        }
        // Main.cs 24873-24952: the cultist's afterimages (`Extra_30`, its top or bottom half by the cell) at `ai[0]` -1 (`ai[1]` in
        // 320-960) or 1, the four clones of `ai[0]` 5 (`ai[1]` < 30), then the body at the centre.
        439 | 440 => {
            let cell = tex_size.1 / frame_count(t).max(1);
            let num322 = if cell > 0 { n.frame[1] / cell } else { 0 };
            if let Some((cloak, size)) = (ctx.named)("Images/Extra_30") {
                let mut rect = full(size);
                rect[3] = (size.1 / 2) as f32;
                if num322 >= 4 {
                    rect[1] += rect[3];
                }
                let mut white8 = WHITE;
                let mut amount10 = 0f32;
                let mut num323 = 0;
                let mut num324 = 0;
                let mut num325 = 0;
                if n.ai0 == -1f32 {
                    if n.ai1 >= 320f32 && n.ai1 < 960f32 {
                        white8 = WHITE;
                        amount10 = 0.5f32;
                        num323 = 6;
                        num324 = 2;
                        num325 = 1;
                    }
                } else if n.ai0 == 1f32 {
                    white8 = WHITE;
                    amount10 = 0.5f32;
                    num323 = 4;
                    num324 = 2;
                    num325 = 1;
                }
                let mut k = num325;
                while k < num323 {
                    let old = ctx.trail.get(k as usize).copied().unwrap_or([0f32, 0f32]);
                    let mut v74 = crate::npc_draw::clerp(npc_color, white8, amount10);
                    v74 = alpha_of(n, ctx, v74);
                    v74 = cmul(v74, (num323 - k) as f32 / num323 as f32);
                    v74[3] = 100;
                    let mut p = [old[0] + n.width as f32 / 2f32 - n.screen[0], old[1] + n.height as f32 / 2f32 - n.screen[1]];
                    p = [p[0] - rect[2] * n.scale / 2f32, p[1] - rect[3] * n.scale / 2f32];
                    p = [p[0] + (half[0] * n.scale + 0f32), p[1] + (half[1] * n.scale + (n.num46 + n.num47 + n.gfx_offset_y))];
                    out.push(sprite(cloak, rect, p, v74, n.rotation, half, n.scale, flip));
                    k += num324;
                }
                let mut num327 = 0;
                let mut num328 = 0f32;
                let mut num329 = 0f32;
                if n.ai0 == 5f32 && n.ai1 >= 0f32 && n.ai1 < 30f32 {
                    num327 = 4;
                    num328 = 1f32 - (((n.ai1 - 0f32) / 30f32 * PI) as f64).cos() as f32;
                    num328 /= 2f32;
                    num329 = 70f32;
                }
                for i in 0..num327 {
                    let mut v75 = crate::npc_draw::clerp(npc_color, white8, amount10);
                    v75 = alpha_of(n, ctx, v75);
                    v75 = cmul(v75, 1f32 - num328);
                    let a = i as f32 / num327 as f32 * (PI * 2f32) + n.rotation;
                    let rv = [(a as f64).cos() as f32, (a as f64).sin() as f32];
                    let c = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
                    let off = [rv[0] * num329 * num328, rv[1] * num329 * num328];
                    let mut p = [c[0] + off[0] - n.screen[0], c[1] + off[1] - n.screen[1]];
                    p = [p[0] - tex_size.0 as f32 * n.scale / 2f32, p[1] - (tex_size.1 / frame_count(t).max(1)) as f32 * n.scale / 2f32];
                    p = [p[0] + (half[0] * n.scale + 0f32), p[1] + (half[1] * n.scale + (n.num46 + n.num47 + n.gfx_offset_y))];
                    out.push(sprite(cloak, rect, p, v75, n.rotation, half, n.scale, flip));
                }
            }
            let v = place(n, tex_size, half, n.num47, [0f32, 0f32]);
            out.push(sprite(tex, src_of(n), v, alpha_of(n, ctx, npc_color), n.rotation, half, n.scale, flip));
        }
        // Main.cs 23809-23876 (Betsy): her wings (`Extra_82` behind, `Extra_81` in front, cells by `localAI[0] / 4`) turned with the
        // body around its pivot, three afterimages from `oldPos` 9, 6, 3 (with `oldRot`), then the body, `GlowMask[226]` and the wings.
        551 => {
            let (Some((w82, s82)), Some((w81, s81))) = ((ctx.named)("Images/Extra_82"), (ctx.named)("Images/Extra_81")) else {
                return true;
            };
            let flip2 = !flip;
            let c = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
            let v12 = [c[0] - n.screen[0], c[1] - n.screen[1]];
            let frame = src_of(n);
            let rotation8 = n.rotation;
            let color16 = npc_color;
            let mut color17 = crate::npc_draw::clerp(color16, WHITE, 0.6f32);
            color17[3] = 66;
            let v13 = [171f32, 44f32];
            let v14 = [230f32, 52f32];
            let mut v15 = [v13[0] + (v14[0] - v13[0]) * 0.5f32 + -50f32, v13[1] + (v14[1] - v13[1]) * 0.5f32 + 30f32];
            let num87 = n.local_ai[0] as i32 / 4;
            let mut sp = [v13[0] - v15[0], v13[1] - v15[1]];
            let mut sp2 = [v14[0] - v15[0], v14[1] - v15[1]];
            // `Texture.Frame(2, 5, x, y)`.
            let cell = |size: (i32, i32)| {
                let (w, h) = (size.0 / 2, size.1 / 5);
                [((num87 / 5) * w) as f32, ((num87 % 5) * h) as f32, w as f32, h as f32]
            };
            if flip2 {
                sp2[0] *= -1f32;
            }
            let r12 = cell(s82);
            let mut origin4 = [16f32, 176f32];
            if flip2 {
                origin4[0] = r12[2] - origin4[0];
            }
            if flip2 {
                v15[0] = frame[2] - v15[0];
            }
            if flip2 {
                sp[0] *= -1f32;
            }
            let r14 = cell(s81);
            let mut origin5 = [215f32, 170f32];
            if flip2 {
                origin5[0] = r14[2] - origin5[0];
            }
            let lerp2 = 2f32;
            let rot = |v: [f32; 2], a: f32| {
                let (co, si) = ((a as f64).cos() as f32, (a as f64).sin() as f32);
                [0f32 + (v[0] * co - v[1] * si), 0f32 + (v[0] * si + v[1] * co)]
            };
            let v16 = [n.width as f32 / 2f32 - n.screen[0], n.height as f32 / 2f32 - n.screen[1]];
            let mut k = 9i32;
            while k > 0 {
                let old = ctx.trail.get(k as usize).copied().unwrap_or([0f32, 0f32]);
                let v17 = [old[0] + v16[0], old[1] + v16[1]];
                let num91 = ctx.rots.get(k as usize).copied().unwrap_or(0f32);
                let mut color18 = cmul(cmul(color16, 1f32 - k as f32 / 10f32), 0.35f32);
                color18[3] /= 2;
                let a = rot(sp2, num91);
                out.push(sprite(w82, r12, [v17[0] + a[0], v17[1] + a[1]], color18, num91, origin4, 1f32, flip2));
                out.push(sprite(tex, frame, v17, color18, num91, v15, 1f32, flip2));
                let b = rot(sp, num91);
                out.push(sprite(w81, r14, [v17[0] + b[0], v17[1] + b[1]], color18, num91, origin5, 1f32, flip2));
                k += -3;
            }
            let a = rot(sp2, rotation8);
            out.push(sprite(w82, r12, [v12[0] + a[0], v12[1] + a[1]], color16, rotation8, origin4, 1f32, flip2));
            out.push(sprite(tex, frame, v12, color16, rotation8, v15, 1f32, flip2));
            if let Some((glow, _)) = (ctx.named)("Images/Glow_226") {
                out.push(sprite(glow, frame, v12, cmul(color17, 0.7f32 + 0.3f32 * lerp2), rotation8, v15, 1f32, flip2));
            }
            let b = rot(sp, rotation8);
            out.push(sprite(w81, r14, [v12[0] + b[0], v12[1] + b[1]], color16, rotation8, origin5, 1f32, flip2));
        }
        // Main.cs 24689-24872 (Duke Fishron and the sharkrons): the afterimages from `oldPos` (blue at `ai[0]` 1), 370's clones of
        // the dash and spin states, the body at the centre; 370 from `ai[0] >= 4` then draws the `DukeFishron` overlay (yellow) with
        // its own afterimages and clones.
        370 | 372 | 373 => {
            let buff = |c: Rgba, r: f32, g: f32, b: f32, a: f32| -> Rgba {
                [(c[0] as i32 as f32 * r) as u8, (c[1] as i32 as f32 * g) as u8, (c[2] as i32 as f32 * b) as u8, (c[3] as i32 as f32 * a) as u8]
            };
            let mut npc_color = npc_color;
            let mut value77 = WHITE;
            let mut amount11 = 0f32;
            let flag12 = t == 370 && n.ai0 > 4f32;
            let num331 = t == 370 && n.ai0 > 9f32;
            let num332 = 120;
            let num333 = 60;
            let mut color46 = npc_color;
            if num331 {
                npc_color = buff(npc_color, 0.4f32, 0.8f32, 0.4f32, 1f32);
            } else if flag12 {
                npc_color = buff(npc_color, 0.5f32, 0.7f32, 0.5f32, 1f32);
            } else if t == 370 && n.ai0 == 4f32 && n.ai2 > num332 as f32 {
                let mut num334 = n.ai2 - num332 as f32;
                num334 /= num333 as f32;
                npc_color = buff(npc_color, 1f32 - 0.5f32 * num334, 1f32 - 0.3f32 * num334, 1f32 - 0.5f32 * num334, 1f32);
            }
            let mut num335 = 10;
            let mut num336 = 2;
            if t == 370 {
                if n.ai0 == -1f32 {
                    num335 = 0;
                }
                if n.ai0 == 0f32 || n.ai0 == 5f32 || n.ai0 == 10f32 {
                    num335 = 7;
                }
                if n.ai0 == 1f32 {
                    value77 = [0, 0, 255, 255];
                    amount11 = 0.5f32;
                } else {
                    color46 = npc_color;
                }
            } else if n.ai0 == 1f32 {
                value77 = [0, 0, 255, 255];
                amount11 = 0.5f32;
            }
            let frames = frame_count(t).max(1);
            let at_old = |old: [f32; 2]| {
                let mut p = [old[0] + n.width as f32 / 2f32 - n.screen[0], old[1] + n.height as f32 / 2f32 - n.screen[1]];
                p = [p[0] - tex_size.0 as f32 * n.scale / 2f32, p[1] - (tex_size.1 / frames) as f32 * n.scale / 2f32];
                [p[0] + (half[0] * n.scale + 0f32), p[1] + (half[1] * n.scale + (n.num46 + n.num47 + n.gfx_offset_y))]
            };
            let clone_at = |i: i32, count: i32, dist: f32, k: f32| {
                let a = i as f32 / count as f32 * (PI * 2f32) + n.rotation;
                let rv = [(a as f64).cos() as f32, (a as f64).sin() as f32];
                place(n, tex_size, half, n.num47, [rv[0] * dist * k, rv[1] * dist * k])
            };
            let mut k = 1;
            while k < num335 {
                let old = ctx.trail.get(k as usize).copied().unwrap_or([0f32, 0f32]);
                let mut v78 = crate::npc_draw::clerp(color46, value77, amount11);
                v78 = get_alpha(n, v78);
                v78 = cmul(v78, (num335 - k) as f32 / 15f32);
                out.push(sprite(tex, src_of(n), at_old(old), v78, n.rotation, half, n.scale, flip));
                k += num336;
            }
            let mut num338 = 0;
            let mut num339 = 0f32;
            let mut num340 = 0f32;
            if t == 370 {
                if n.ai0 == -1f32 {
                    num338 = 0;
                }
                if n.ai0 == 3f32 || n.ai0 == 8f32 {
                    let num341 = 60;
                    let num342 = 30;
                    if n.ai2 > num341 as f32 {
                        num338 = 6;
                        num339 = 1f32 - (((n.ai2 - num341 as f32) / num342 as f32 * (PI * 2f32)) as f64).cos() as f32;
                        num339 /= 3f32;
                        num340 = 40f32;
                    }
                }
                if (n.ai0 == 4f32 || n.ai0 == 9f32) && n.ai2 > num332 as f32 {
                    num338 = 6;
                    num339 = 1f32 - (((n.ai2 - num332 as f32) / num333 as f32 * (PI * 2f32)) as f64).cos() as f32;
                    num339 /= 3f32;
                    num340 = 60f32;
                }
                if n.ai0 == 12f32 {
                    num338 = 6;
                    num339 = 1f32 - ((n.ai2 / 30f32 * (PI * 2f32)) as f64).cos() as f32;
                    num339 /= 3f32;
                    num340 = 20f32;
                }
            }
            for i in 0..num338 {
                let mut v79 = crate::npc_draw::clerp(npc_color, value77, amount11);
                v79 = get_alpha(n, v79);
                v79 = cmul(v79, 1f32 - num339);
                out.push(sprite(tex, src_of(n), clone_at(i, num338, num340, num339), v79, n.rotation, half, n.scale, flip));
            }
            let position36 = place(n, tex_size, half, n.num47, [0f32, 0f32]);
            out.push(sprite(tex, src_of(n), position36, get_alpha(n, npc_color), n.rotation, half, n.scale, flip));
            if t != 370 || !(n.ai0 >= 4f32) {
                return true;
            }
            let Some((duke, _)) = (ctx.named)("Images/DukeFishron") else { return true };
            let mut color47 = crate::npc_draw::clerp(WHITE, [255, 255, 0, 255], 0.5f32);
            value77 = [255, 255, 0, 255];
            amount11 = 1f32;
            num339 = 0.5f32;
            num340 = 10f32;
            num336 = 1;
            if n.ai0 == 4f32 {
                let mut num344 = n.ai2 - num332 as f32;
                num344 /= num333 as f32;
                value77 = cmul(value77, num344);
                color47 = cmul(color47, num344);
            }
            if n.ai0 == 12f32 {
                let mut num345 = n.ai2;
                num345 /= 30f32;
                if num345 > 0.5f32 {
                    num345 = 1f32 - num345;
                }
                num345 *= 2f32;
                num345 = 1f32 - num345;
                value77 = cmul(value77, num345);
                color47 = cmul(color47, num345);
            }
            let mut k = 1;
            while k < num335 {
                let old = ctx.trail.get(k as usize).copied().unwrap_or([0f32, 0f32]);
                let mut v80 = crate::npc_draw::clerp(color47, value77, amount11);
                v80 = cmul(v80, (num335 - k) as f32 / 15f32);
                out.push(sprite(duke, src_of(n), at_old(old), v80, n.rotation, half, n.scale, flip));
                k += num336;
            }
            for i in 1..num338 {
                let mut v81 = crate::npc_draw::clerp(color47, value77, amount11);
                v81 = get_alpha(n, v81);
                v81 = cmul(v81, 1f32 - num339);
                out.push(sprite(duke, src_of(n), clone_at(i, num338, num340, num339), v81, n.rotation, half, n.scale, flip));
            }
            out.push(sprite(duke, src_of(n), position36, color47, n.rotation, half, n.scale, flip));
        }
        // Main.cs 24954-24980 (the Martian Saucer's parts): the body at the floored centre (393 with its origin 8 px up), then
        // 392, 394 and 395's glow (`GlowMask[48]`, `[50]`, `[49]`) in (200, 200, 200, 0).
        392..=395 => {
            let c = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
            let mut vec = [c[0] - n.screen[0] + 0f32 * n.gfx_offset_y, c[1] - n.screen[1] + 1f32 * n.gfx_offset_y];
            vec = [vec[0].floor(), vec[1].floor()];
            let num377 = if t == 393 { -8f32 } else { 0f32 };
            let origin = [half[0] + 0f32 * num377, half[1] + 1f32 * num377];
            out.push(sprite(tex, src_of(n), vec, get_alpha(n, npc_color), n.rotation, origin, n.scale, flip));
            let glow = match t {
                392 => Some("Images/Glow_48"),
                395 => Some("Images/Glow_49"),
                394 => Some("Images/Glow_50"),
                _ => None,
            };
            if let Some((g, _)) = glow.and_then(|name| (ctx.named)(name)) {
                out.push(sprite(g, src_of(n), vec, [200, 200, 200, 0], n.rotation, origin, n.scale, flip));
            }
        }
        // Main.cs 25452-25486 (399): five pulsing `Extra_27` rings (each drawn twice;
        // lime green, towards red by `ai[1]` at `ai[0]` 1, red at 2) on `GlobalTimeWrappedHourly`, the body, `GlowMask[100]`, then the
        // `Extra_20` light cell `ai[0] + 1` and `GlowMask[101]` below it.
        399 => {
            let num201 = 5f32;
            if let Some((ring, size)) = (ctx.named)("Images/Extra_27") {
                let c = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
                let at = [c[0] - n.screen[0] + 0f32 * (n.gfx_offset_y - 4f32 + 6f32), c[1] - n.screen[1] + 1f32 * (n.gfx_offset_y - 4f32 + 6f32)];
                for k in 0..5 {
                    let num203 = 1f32 - (n.global_time + k as f32) % num201 / num201;
                    let mut color29 = [50, 205, 50, 255];
                    if n.ai0 == 1f32 {
                        color29 = crate::npc_draw::clerp([50, 205, 50, 255], [255, 0, 0, 255], (n.ai1 / 20f32).clamp(0f32, 1f32));
                    }
                    if n.ai0 == 2f32 {
                        color29 = [255, 0, 0, 255];
                    }
                    color29 = cmul(color29, 1f32 - num203);
                    color29[3] = 0;
                    for _ in 0..2 {
                        out.push(sprite(ring, full(size), at, color29, PI / 2f32, [10f32, 48f32], num203 * 4f32, false));
                    }
                }
            }
            let body = body_place(n, tex_size, half);
            out.push(sprite(tex, src_of(n), body, get_alpha(n, npc_color), n.rotation, half, n.scale, flip));
            let a = (127 - n.alpha / 2).clamp(0, 255) as u8;
            if let Some((glow, _)) = (ctx.named)("Images/Glow_100") {
                out.push(sprite(glow, src_of(n), body, [a, a, a, 0], n.rotation, half, n.scale, flip));
            }
            if let Some((light, size)) = (ctx.named)("Images/Extra_20") {
                let h = size.1 / 4;
                let cell = [0f32, ((n.ai0 as i32 + 1) * h) as f32, size.0 as f32, h as f32];
                let frames = frame_count(t).max(1);
                let p25 = [
                    n.position[0] - n.screen[0] + (n.width / 2) as f32 - size.0 as f32 * n.scale / 2f32 + half[0] * n.scale,
                    n.position[1] - n.screen[1] + n.height as f32 - tex_size.1 as f32 * n.scale / frames as f32 + 4f32 + half[1] * n.scale + n.num47 + n.num46 + n.gfx_offset_y + 18f32 + 6f32,
                ];
                out.push(sprite(light, cell, p25, get_alpha(n, npc_color), n.rotation, half, n.scale, flip));
                if let Some((glow, _)) = (ctx.named)("Images/Glow_101") {
                    out.push(sprite(glow, cell, p25, [a, a, a, 0], n.rotation, half, n.scale, flip));
                }
            }
        }
        // Main.cs 25012-25071 (the Flying Dutchman): the hull (origin (208, 460), mirrored), then its animated parts (`Extra_40`-`45`,
        // cells by `localAI[3] / 8`) and the four cannons (`NPC_492` with the frame of `Main.npc[ai[i]]`, for `ai[i] >= 0`), placed
        // on the hull turned by `rotation`.
        491 => {
            let frame2 = src_of(n);
            let mut origin15 = [208f32, 460f32];
            if flip {
                origin15[0] = frame2[2] - origin15[0];
            }
            let c = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
            let v25 = [c[0] - n.screen[0], c[1] - n.screen[1]];
            let v26 = [if !flip { 1f32 } else { -1f32 }, 1f32];
            let alpha5 = get_alpha(n, npc_color);
            out.push(sprite(tex, frame2, v25, alpha5, n.rotation, origin15, n.scale, flip));
            let num132 = n.local_ai[3] as i32 / 8;
            let (co, si) = ((n.rotation as f64).cos() as f32, (n.rotation as f64).sin() as f32);
            let at = |x: f32, y: f32| {
                let v = [x * v26[0], y * v26[1]];
                [v25[0] + (0f32 + (v[0] * co - v[1] * si)), v25[1] + (0f32 + (v[0] * si + v[1] * co))]
            };
            // `Texture.Frame(1, rows, 0, row)`.
            let cell = |size: (i32, i32), rows: i32, row: i32| {
                let h = size.1 / rows;
                [0f32, (row * h) as f32, size.0 as f32, h as f32]
            };
            let mut part = |name: &str, rows: i32, row: i32, oy: f32, extra: f32, places: &[(f32, f32)]| {
                if let Some((sheet, size)) = (ctx.named)(name) {
                    let r = cell(size, rows, row);
                    let origin = [r[2] * 0.5f32 + 0f32, r[3] * oy + extra];
                    for &(x, y) in places {
                        out.push(sprite(sheet, r, at(x, y), alpha5, n.rotation, origin, n.scale, flip));
                    }
                }
            };
            part("Images/Extra_40", 4, num132 % 4, 1f32, 0f32, &[(102f32, -384f32)]);
            let p41: Vec<(f32, f32)> = (0..5).map(|i| ((-96 + 34 * i) as f32, 40f32)).collect();
            part("Images/Extra_41", 8, num132 % 8, 0f32, 10f32, &p41);
            let p42: Vec<(f32, f32)> = (0..2).map(|i| ((158 - 106 * i) as f32, -302f32)).collect();
            part("Images/Extra_42", 4, num132 % 4, 0f32, 0f32, &p42);
            let p43: Vec<(f32, f32)> = (0..2).map(|i| ((42 - 178 * i) as f32, -444f32)).collect();
            part("Images/Extra_43", 4, num132 % 4, 0f32, 0f32, &p43);
            part("Images/Extra_44", 4, num132 % 4, 0f32, 0f32, &[(-134f32, -302f32)]);
            part("Images/Extra_45", 4, (2 + num132) % 4, 0f32, 0f32, &[(-60f32, -330f32)]);
            if let Some((cannon, size)) = (ctx.named)("Images/NPC_492") {
                let mut r = cell(size, 9, 0);
                let origin = [r[2] * 0.5f32 + 0f32, r[3] * 0f32 + 10f32];
                for i in 0..4 {
                    let ai = [n.ai0, n.ai1, n.ai2, n.ai3][i];
                    let num137 = ai as i32;
                    if num137 >= 0 {
                        r[1] = (ctx.npc)(num137).frame_y as f32;
                        out.push(sprite(cannon, r, at((-122 + 68 * i as i32) as f32, -20f32), alpha5, n.rotation, origin, n.scale, flip));
                    }
                }
            }
        }
        // Main.cs 24396-24473 (the Mysterious Portal): the portal growing in over `localAI[0]` 0-120 (scale and colour), its pulse after
        // that, the elder eye above it (`DrawElderEye`, Main.cs 22535: `Extra_78` cell by the frame, origin (68, 94)) with its blink
        // by `ai[0]`, and the three spinning copies while it grows.
        549 => {
            let v75 = [n.position[0] + n.width as f32 / 2f32 - n.screen[0], n.position[1] + n.height as f32 / 2f32 - n.screen[1]];
            let frame9 = src_of(n);
            let origin27 = [70f32, 127f32 + 8f32];
            let mut scale10 = n.scale;
            let num360 = n.local_ai[0];
            if num360 < 120f32 {
                scale10 *= num360 / 240f32 + 0.5f32;
            }
            let alpha10 = get_alpha(n, npc_color);
            let lerp3 = crate::npc_draw::lerp_value(0f32, 120f32, num360, true);
            let mut num361 = 32f32 + (0f32 - 32f32) * lerp3;
            let mut color48 = alpha10;
            color48[3] = (color48[3] as i32 as f32 + (0f32 - color48[3] as i32 as f32) * lerp3) as u8;
            color48 = cmul(color48, lerp3);
            if num360 >= 120f32 {
                color48 = alpha10;
            }
            out.push(sprite(tex, frame9, v75, color48, n.rotation, origin27, scale10, flip));
            let rv = |a: f32| [(a as f64).cos() as f32, (a as f64).sin() as f32];
            let y4 = rv(((n.ai0 + 54f32) % 180f32 - 120f32) / 180f32 * 2f32 * (PI * 2f32))[1];
            if num360 >= 120f32 {
                num361 = y4 * 0f32;
                color48[3] = (color48[3] as i32 as f32 * 0.5f32) as u8;
                color48 = cmul(color48, y4 / 2f32 + 0.5f32);
                let num362 = 1f32;
                let mut k = 0f32;
                while k < num362 {
                    let d = rv(PI * 2f32 / num362 * k);
                    out.push(sprite(tex, frame9, [v75[0] + d[0] * num361, v75[1] + d[1] * num361], color48, n.rotation, origin27, scale10, flip));
                    k += 1f32;
                }
            }
            let mut num364 = n.ai0 / 180f32 - 0.76f32;
            if num364 < 0f32 {
                num364 += 1f32;
            }
            let mut num365 = 0f32;
            let mut num366 = 0f32;
            let mut num367 = 0.6f32;
            let mut num368 = 0.8f32;
            if num364 >= num367 && num364 <= num368 {
                num365 = crate::npc_draw::lerp_value(num367, num368, num364, false);
                num366 = 0.75f32 + (0.85f32 - 0.75f32) * num365;
            }
            num367 = num368;
            num368 = num367 + 0.13f32;
            if num364 >= num367 && num364 <= num368 {
                num365 = 1f32 - crate::npc_draw::lerp_value(num367, num368, num364, false);
                num366 = 1.3f32 + (0.85f32 - 1.3f32) * num365;
            }
            let eye_at = [n.position[0] + n.width as f32 / 2f32 + 0f32, n.position[1] + n.height as f32 / 2f32 + -150f32];
            let frame_number = if frame9[3] != 0f32 { n.frame[1] / n.frame[3] } else { 0 };
            let num369 = ((num360 - 100f32) / 40f32).clamp(0f32, 1f32);
            if let Some((eye, size)) = (ctx.named)("Images/Extra_78") {
                let h = size.1 / 8;
                let cell = [0f32, (frame_number * h) as f32, size.0 as f32, h as f32];
                let pos = [eye_at[0] - n.screen[0], eye_at[1] - n.screen[1]];
                let mut elder = |opacity: f32, scale: f32, color: Rgba| {
                    out.push(sprite(eye, cell, pos, cmul(color, opacity), 0f32, [68f32, 94f32], scale, false));
                };
                elder(0.75f32 * num369, 0.75f32, WHITE);
                elder(0.75f32 * num369, 0.75f32, cmul([255, 255, 255, 127], y4 / 2f32 + 0.5f32));
                if num365 > 0f32 && num366 > 0f32 {
                    elder(num365 * 0.5f32, num366, [255, 255, 255, 127]);
                }
            }
            if num360 < 120f32 {
                let num370 = PI * 2f32 * lerp3 * (f64::from(lerp3).powf(2.0) as f32) * 2f32 + lerp3;
                color48[3] = (alpha10[3] as i32 as f32 * (f64::from(lerp3).powf(2.0) as f32) * 0.5f32) as u8;
                let num371 = 3f32;
                let mut k = 0f32;
                while k < num371 {
                    let d = rv(num370 + PI * 2f32 / num371 * k);
                    out.push(sprite(tex, frame9, [v75[0] + d[0] * num361, v75[1] + d[1] * num361], color48, n.rotation, origin27, scale10, flip));
                    k += 1f32;
                }
            }
        }
        // Golem's fists (aiStyle 47). Main.cs 22985-23021: the chain (`Chain21`) from the fist towards `NPC.golemBoss`'s centre
        // (its own centre while -1), 70 px left of it for 247 and 66 px right for 248, 7 px up (8 px lower in `getGoodWorld` from
        // the second link), each link lit at its place, turned by the first link's angle. Then the body, and Main.cs 25913-25947:
        // at `ai[0] == 1` three growing white copies (by `ai[1]` 0-15, 5-20, 10-25), at `ai[0] == 2` three copies back along the
        // velocity and three larger ones, fading over `ai[1]` 0-30.
        247 | 248 => {
            let scale = n.scale;
            let own = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
            let mut v6 = own;
            let mut center = own;
            if ctx.golem_boss != -1 {
                let g = (ctx.npc)(ctx.golem_boss);
                center = [g.position[0] + g.width as f32 / 2f32, g.position[1] + g.height as f32 / 2f32];
            }
            let mut num18 = center[0] - v6[0];
            let mut num19 = center[1] - v6[1];
            num19 -= 7f32 * scale;
            num18 = if t != 247 { num18 + 66f32 * scale } else { num18 - 70f32 * scale };
            let rotation6 = (f64::from(num19)).atan2(f64::from(num18)) as f32 - 1.57f32;
            if let Some((chain, size)) = (ctx.named)("Images/Chain21") {
                let origin = [size.0 as f32 * 0.5f32, size.1 as f32 * 0.5f32];
                loop {
                    let mut num20 = (f64::from(num18 * num18 + num19 * num19)).sqrt() as f32;
                    if num20 < 16f32 {
                        break;
                    }
                    num20 = 16f32 * scale / num20;
                    num18 *= num20;
                    num19 *= num20;
                    v6[0] += num18;
                    v6[1] += num19;
                    num18 = center[0] - v6[0];
                    num19 = center[1] - v6[1];
                    num19 -= 7f32 * scale;
                    num18 = if t != 247 { num18 + 66f32 * scale } else { num18 - 70f32 * scale };
                    if ctx.good_world {
                        num19 += 8f32;
                    }
                    let c = (ctx.light_at)(v6[0] as i32 / 16, (v6[1] / 16f32) as i32);
                    out.push(sprite(chain, full(size), [v6[0] - n.screen[0], v6[1] - n.screen[1]], c, rotation6, origin, scale, false));
                }
            }
            generic_draw(n, tex, tex_size, out);
            let mut v63 = post_place(n, tex_size, half);
            v63[1] += n.num46;
            v63[1] += n.gfx_offset_y;
            let frame6 = src_of(n);
            if n.ai0 == 1f32 {
                for num247 in 0..3 {
                    let num248 = num247 * 5;
                    let num249 = num248 + 15;
                    let num250 = crate::npc_draw::remap(n.ai1, num248 as f32, num249 as f32, 0f32, 1f32);
                    if num250 != 0f32 {
                        let num251 = crate::npc_draw::remap(num250, 0f32, 1f32, 2f32, 1.1f32 + 0.1f32 * num247 as f32);
                        let num252 = num250;
                        out.push(sprite(tex, frame6, v63, cmul(WHITE_ALPHA0, num252), n.rotation, half, n.scale * num251, flip));
                    }
                }
            }
            if n.ai0 == 2f32 {
                let color32 = cmul(WHITE_ALPHA0, crate::npc_draw::remap(n.ai1, 0f32, 30f32, 1f32, 0f32));
                for num253 in 0..3 {
                    let num254 = 1f32;
                    let back = [n.velocity[0] * num253 as f32 * -2f32, n.velocity[1] * num253 as f32 * -2f32];
                    let position30 = [v63[0] + back[0], v63[1] + back[1]];
                    let num255 = crate::npc_draw::remap(num253 as f32, 0f32, 3f32, 1f32, 0f32);
                    out.push(sprite(tex, frame6, position30, cmul(color32, num255), n.rotation, half, n.scale * num254, flip));
                }
                for num256 in 0..3 {
                    let num257 = 1.1f32 + 0.1f32 * num256 as f32;
                    out.push(sprite(tex, frame6, v63, color32, n.rotation, half, n.scale * num257, flip));
                }
            }
        }
        // Golem's head (246, attached; 249, free). The body, then (not in `getGoodWorld`) Main.cs 26124-26164 in
        // `(mouseTextColor, mouseTextColor, mouseTextColor, 0)`: 246 at `frame.Y < 222` the eyes (`GolemLights1`'s top half at
        // the centre - (20, 27)) and `Extra_107`'s first cell at the body's place, below 444 the right light (`GolemLights2`'s
        // first quarter at the centre + (26, -28)), else the left one (its third quarter at the centre - (38, 28)); 249 the eyes
        // (at the centre - (20, 47)), `Extra_106`'s cell (two cells per `frameCounter / 4` step, plus `frame.Y`) and `Extra_107`
        // at the frame.
        246 | 249 => {
            generic_draw(n, tex, tex_size, out);
            if ctx.good_world {
                return true;
            }
            let m = ctx.mouse_text_color;
            let color36: Rgba = [m, m, m, 0];
            let center = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32 / 2f32];
            let mut at = post_place(n, tex_size, half);
            at[1] += n.num46;
            at[1] += n.gfx_offset_y;
            let frame6 = src_of(n);
            let eyes = |dy: f32, out: &mut Vec<Sprite>| {
                if let Some((l1, size)) = (ctx.named)("Images/GolemLights1") {
                    let p = [center[0] - n.screen[0] - 20f32, center[1] - n.screen[1] - dy];
                    out.push(sprite(l1, [0f32, 0f32, size.0 as f32, (size.1 / 2) as f32], p, color36, 0f32, [0f32, 0f32], 1f32, false));
                }
            };
            if t == 246 {
                if n.frame[1] < 222 {
                    eyes(27f32, out);
                    if let Some((e107, _)) = (ctx.named)("Images/Extra_107") {
                        let mut value63 = frame6;
                        value63[1] = 0f32;
                        out.push(sprite(e107, value63, at, color36, n.rotation, half, n.scale, flip));
                    }
                } else if let Some((l2, size)) = (ctx.named)("Images/GolemLights2") {
                    let (dx, y) = if n.frame[1] < 444 { (26f32, 0) } else { (-38f32, size.1 / 2) };
                    let p = [center[0] - n.screen[0] + dx, center[1] - n.screen[1] - 28f32];
                    out.push(sprite(l2, [0f32, y as f32, size.0 as f32, (size.1 / 4) as f32], p, color36, 0f32, [0f32, 0f32], 1f32, false));
                }
            } else {
                eyes(47f32, out);
                let num270 = ctx.frame_counter as i32 / 4;
                if let Some((e106, size)) = (ctx.named)("Images/Extra_106") {
                    let h = size.1 / 8;
                    let y = h * 2 * num270 + n.frame[1];
                    out.push(sprite(e106, [0f32, y as f32, size.0 as f32, h as f32], at, color36, n.rotation, half, n.scale, flip));
                }
                if let Some((e107, _)) = (ctx.named)("Images/Extra_107") {
                    out.push(sprite(e107, frame6, at, color36, n.rotation, half, n.scale, flip));
                }
            }
        }
        _ => return false,
    }
    true
}

/// The sheets of [`mechanic_wrench_draw`] and [`town_glow_draw`] by type (both variants), for the caller to load.
pub fn town_variant_textures(npc_type: i32) -> &'static [&'static str] {
    match npc_type {
        124 => &["Images/Projectile_582", "Images/Extra_263"],
        160 => &["Images/Glow_166", "Images/Glow_352"],
        209 => &["Images/Glow_167", "Images/Glow_350", "Images/Glow_351"],
        _ => &[],
    }
}

/// The Mechanic's wrench (Main.cs 23377-23410), before the body while `localAI[0] == 0`: `Projectile_582`, or `Extra_263` for the
/// shimmered Mechanic (`townNpcVariationIndex == 1`), at the head-gear height of her frame (`OffsetsPlayerHeadgear`, by
/// `frame.Y / 56`), in `GetAlpha(npcColor)`, turned by `rotation` around its left middle. `variant` is the snapshot's
/// `town_variant`.
pub fn mechanic_wrench_draw(n: &NpcDraw, variant: i32, named: Named, out: &mut Vec<Sprite>) {
    if n.npc_type != 124 || n.local_ai[0] != 0f32 {
        return;
    }
    // Main.OffsetsPlayerHeadgear (Main.cs 530): y 2, but 0 at 7-9 and 14-16.
    const HEADGEAR_Y: [f32; 20] = [2., 2., 2., 2., 2., 2., 2., 0., 0., 0., 2., 2., 2., 2., 0., 0., 0., 2., 2., 2.];
    let mut num51 = 0;
    if n.frame[1] > 56 {
        num51 += 4;
    }
    num51 += n.frame[1] / 56;
    if !(0..20).contains(&num51) {
        num51 = 0;
    }
    let y = HEADGEAR_Y[num51 as usize];
    let name = if variant == 1 { "Images/Extra_263" } else { "Images/Projectile_582" };
    let Some((sheet, size)) = named(name) else { return };
    let sd = n.sprite_direction as f32;
    let mut zero3 = [0f32, n.num46 + n.num47 + n.gfx_offset_y + y];
    zero3[1] -= (n.height / 2) as f32;
    zero3[0] -= (size.0 / 2) as f32;
    zero3[0] += -sd * 2f32;
    zero3[1] += -2f32;
    zero3[0] += -1f32 * sd;
    zero3[1] += 1f32;
    zero3 = [zero3[0] * n.scale, zero3[1] * n.scale];
    if n.scale == 2f32 {
        zero3[1] += -6f32;
    }
    if n.scale == 3f32 {
        zero3[1] += -12f32;
    }
    let bottom = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32];
    let p = [bottom[0] - n.screen[0] + zero3[0], bottom[1] - n.screen[1] + zero3[1]];
    out.push(sprite(sheet, full(size), p, get_alpha(n, n.light), n.rotation, [0f32, size.1 as f32 * 0.5f32], n.scale, n.sprite_direction == 1));
}

/// The Truffle's (160) and the Cyborg's (209) glow masks (Main.cs 26671-26700), after the body at the bottom place, in
/// `(128 - alpha / 2, .., 0)`: 160 `GlowMask[166]` (`[352]` shimmered), dimmed by the shimmer transparency; 209 `GlowMask[167]`
/// (shimmered: `[350]`, `[351]` with `altTexture == 1`). `variant` and `alt` are the snapshot's `town_variant` and `alt_texture`.
pub fn town_glow_draw(n: &NpcDraw, tex_size: (i32, i32), variant: i32, alt: i32, named: Named, out: &mut Vec<Sprite>) {
    let name = match (n.npc_type, variant == 1, alt == 1) {
        (160, false, _) => "Images/Glow_166",
        (160, true, _) => "Images/Glow_352",
        (209, false, _) => "Images/Glow_167",
        (209, true, false) => "Images/Glow_350",
        (209, true, true) => "Images/Glow_351",
        _ => return,
    };
    let Some((glow, _)) = named(name) else { return };
    let v = (128 - n.alpha / 2).clamp(0, 255) as u8;
    let mut color: Rgba = [v, v, v, 0];
    if n.npc_type == 160 && n.shimmer > 0f32 {
        let m = 1f32 - n.shimmer;
        for c in color.iter_mut().take(3) {
            *c = (*c as i32 as f32 * m) as u8;
        }
    }
    let half = half_size(n.npc_type, tex_size, n.frame, n.wet);
    let at = crate::npc_draw::bottom_place(n, tex_size, half);
    out.push(sprite(glow, src_of(n), at, color, n.rotation, half, n.scale, n.sprite_direction == 1));
}

#[cfg(test)]
mod tests {
    use super::MouseTextPulse;

    #[test]
    fn the_mouse_text_pulse_climbs_from_0_then_runs_190_to_255_one_step_a_tick() {
        let mut p = MouseTextPulse::default();
        for _ in 0..255 {
            p.update();
        }
        assert_eq!(p, MouseTextPulse { color: 255, change: -1 });
        for _ in 0..65 {
            p.update();
        }
        assert_eq!(p, MouseTextPulse { color: 190, change: 1 });
        p.update();
        assert_eq!(p.color, 191);
        // One whole period is 130 ticks.
        let start = p;
        for _ in 0..130 {
            p.update();
        }
        assert_eq!(p, start);
    }

    #[test]
    fn the_tile_frame_seed_steps_on_every_fifth_draw_and_random_int_follows_vanilla() {
        use super::{random_int, random_next_seed, TileFrameSeed};
        let mut s = TileFrameSeed { seed: 7, draw_cycle_counter: 0 };
        let mut steps = Vec::new();
        for frame in 0..11 {
            let before = s.seed;
            s.on_draw();
            if s.seed != before {
                steps.push(frame);
            }
        }
        assert_eq!(steps, vec![0, 5, 10]);
        assert_eq!(random_next_seed(1), 25214903928);
        // The sweep's vanilla record of 696 (state f0, `Main.TileFrameSeed` 20266775, run `j1`): the second copy sits at
        // (1, 1) from the first, after the first copy's two dropped draws.
        let mut seed = 20266775u64;
        let _ = (random_int(&mut seed, -1, 2), random_int(&mut seed, -1, 2));
        assert_eq!((random_int(&mut seed, -1, 2), random_int(&mut seed, -1, 2)), (1, 1));
        // A power of two range takes the multiply path; every value stays in [min, max).
        let mut seed = 99u64;
        for _ in 0..200 {
            assert!((-4..4).contains(&random_int(&mut seed, -4, 4)));
            assert!((-1..2).contains(&random_int(&mut seed, -1, 2)));
        }
    }
}

// ---- Empress of Light (636): `DrawNPCDirect_HallowBoss`, Main.cs 26889-27330 ----

/// `Main.hslToRgb(hue, saturation, luminosity)`.
fn hsl_to_rgb(hue: f32, saturation: f32, luminosity: f32) -> Rgba {
    fn hue2rgb(c: f64, t1: f64, t2: f64) -> f64 {
        let mut c = c;
        if c < 0.0 {
            c += 1.0;
        }
        if c > 1.0 {
            c -= 1.0;
        }
        if 6.0 * c < 1.0 {
            return t1 + (t2 - t1) * 6.0 * c;
        }
        if 2.0 * c < 1.0 {
            return t2;
        }
        if 3.0 * c < 2.0 {
            return t1 + (t2 - t1) * (2.0 / 3.0 - c) * 6.0;
        }
        t1
    }
    let r = |v: f64| (v * 255.0).round_ties_even() as u8;
    if saturation == 0.0 {
        let v = r(f64::from(luminosity));
        return [v, v, v, 255];
    }
    let num = f64::from(hue);
    let l = f64::from(luminosity);
    let s = f64::from(saturation);
    let num2 = if !(l < 0.5) { f64::from(luminosity + saturation - luminosity * saturation) } else { l * (1.0 + s) };
    let t = 2.0 * l - num2;
    [r(hue2rgb(num + 1.0 / 3.0, t, num2)), r(hue2rgb(num, t, num2)), r(hue2rgb(num - 1.0 / 3.0, t, num2)), 255]
}

type M4 = [[f32; 4]; 4];

fn mat_mul(a: &M4, b: &M4) -> M4 {
    let mut o = [[0f32; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            o[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] + a[i][3] * b[3][j];
        }
    }
    o
}

fn rot_m(axis: u8, radians: f32) -> M4 {
    let (c, s) = ((radians as f64).cos() as f32, (radians as f64).sin() as f32);
    let mut m: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    match axis {
        0 => {
            m[1][1] = c;
            m[1][2] = s;
            m[2][1] = -s;
            m[2][2] = c;
        }
        1 => {
            m[0][0] = c;
            m[0][2] = -s;
            m[2][0] = s;
            m[2][2] = c;
        }
        _ => {
            m[0][0] = c;
            m[0][1] = s;
            m[1][0] = -s;
            m[1][1] = c;
        }
    }
    m
}

fn lerp_v(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    crate::npc_draw::lerp_value(from, to, t, clamped)
}

fn rot2(v: [f32; 2], radians: f32) -> [f32; 2] {
    let (c, s) = ((radians as f64).cos() as f32, (radians as f64).sin() as f32);
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

/// `DrawNPCDirect_GetHallowBossArmFrame`: (frame count, left frame, right frame).
fn empress_arm_frames(n: &NpcDraw, expert: bool) -> (i32, i32, i32) {
    let (f0, f1, f2, f3, f4, f5, f6) = (0, 1, 2, 3, 4, 5, 6);
    let mut left = f0;
    let mut right = f0;
    let a1 = n.ai1;
    match n.ai0 as i32 {
        6 => {
            let v = if a1 < 6.0 { f2 } else if a1 < 174.0 { f3 } else if !(a1 < 180.0) { f0 } else { f2 };
            left = v;
            right = v;
        }
        0 => {
            let v = if a1 < 106.0 { f1 } else if !(a1 < 110.0) { f0 } else { f2 };
            left = v;
            right = v;
        }
        2 | 11 => left = if a1 < 5.0 { f2 } else if !(a1 < 65.0) { f2 } else { f3 },
        5 => right = if a1 < 6.0 { f2 } else if !(a1 < 54.0) { f2 } else { f3 },
        4 | 10 => {
            let v = if a1 < 6.0 { f2 } else if !(a1 < 54.0) { f2 } else { f3 };
            left = v;
            right = v;
        }
        8 | 9 => {
            let num9 = if a1 < 10.0 { f2 } else if a1 < 20.0 { f3 } else if !(a1 < 30.0) { f5 } else { f2 };
            let mut num13 = num9;
            let mut num14 = num9;
            let num15 = n.ai3 as i32;
            let num16 = -1;
            if a1 < 30.0 {
                if num15 == -num16 {
                    num14 = f1;
                }
                if num15 == num16 {
                    num13 = f1;
                }
            }
            if num15 == num16 && num14 == f5 {
                num14 = f6;
            }
            if num15 == -num16 && num13 == f5 {
                num13 = f6;
            }
            left = num14;
            right = num13;
        }
        7 => {
            let num10: f32 = if expert { 40.0 } else { 60.0 };
            let mut num11 = 0f32;
            let num12 = 5f32;
            'seq: {
                if a1 < num11 + num12 {
                    left = f2;
                    break 'seq;
                }
                num11 += num12;
                if a1 < num11 + num10 - num12 {
                    left = f3;
                    break 'seq;
                }
                num11 += num10 - num12;
                if a1 < num11 + num12 {
                    left = f3;
                    right = f2;
                    break 'seq;
                }
                num11 += num12;
                if a1 < num11 + num10 - num12 {
                    left = f3;
                    right = f3;
                    break 'seq;
                }
                num11 += num10 - num12;
                if a1 < num11 + num10 {
                    left = f4;
                    right = f3;
                    break 'seq;
                }
                num11 += num10;
                if a1 < num11 + num10 {
                    left = f4;
                    right = f4;
                    break 'seq;
                }
                num11 += num10;
                if expert {
                    if a1 < num11 + num12 {
                        left = f3;
                        right = f4;
                        break 'seq;
                    }
                    num11 += num12;
                    if a1 < num11 + num10 - num12 {
                        left = f1;
                        right = f4;
                        break 'seq;
                    }
                    num11 += num10 - num12;
                    if a1 < num11 + num12 {
                        left = f1;
                        right = f3;
                        break 'seq;
                    }
                    num11 += num12;
                    if a1 < num11 + num10 - num12 {
                        left = f1;
                        right = f1;
                        break 'seq;
                    }
                    num11 += num10 - num12;
                }
                if a1 >= num11 {
                    left = f2;
                    right = f2;
                }
            }
        }
        _ => {}
    }
    (7, left, right)
}

/// The Empress's draw (see above). `enraged` is `NPC.ShouldEmpressBeEnraged()`. The `HallowBoss` misc pass the second wing-body
/// quad draws through is the 7g4 misc passes' (the record carries no shader for it).
fn empress_draw(n: &NpcDraw, tex: TextureId, half: [f32; 2], ctx: &BossCtx, npc_color: Rgba, enraged: bool, out: &mut Vec<Sprite>) {
    let flip = n.sprite_direction == 1;
    let vector = [n.position[0] + n.width as f32 / 2f32 - n.screen[0], n.position[1] + n.height as f32 / 2f32 - n.screen[1]];
    let phase2 = n.ai3 == 1f32 || n.ai3 == 3f32;
    let num = n.ai0 as i32;
    let (Some((e159, s159)), Some((e157, _)), Some((e158, s158)), Some((e160, s160))) = ((ctx.named)("Images/Extra_159"), (ctx.named)("Images/Extra_157"), (ctx.named)("Images/Extra_158"), (ctx.named)("Images/Extra_160")) else { return };
    let frame_of = |size: (i32, i32), rows: i32, row: i32| -> [f32; 4] {
        let h = size.1 / rows;
        [0f32, (row * h) as f32, size.0 as f32, h as f32]
    };
    let rectangle = frame_of(s159, 11, (n.local_ai[0] / 4f32) as i32 % 11);
    let mut color = get_alpha(n, npc_color);
    let (arm_count, arm_l, arm_r) = empress_arm_frames(n, ctx.expert);
    let rect2 = frame_of(s158, arm_count, arm_l);
    let rect3 = frame_of(s160, arm_count, arm_r);
    let origin = [rect2[2] / 2f32, rect2[3] / 2f32];
    let origin2 = [rect3[2] / 2f32, rect3[3] / 2f32];
    let rect_origin = [rectangle[2] / 2f32, rectangle[3] / 2f32];
    let num2 = if arm_l == 5 { 1 } else { 0 };
    let num3 = if arm_r == 5 { 1 } else { 0 };
    let mut num4 = 1f32;
    let (mut num5, mut num6) = (0i32, 0i32);
    let (mut num7, mut num8, mut num9) = (0f32, 0f32, 0f32);
    let a1 = n.ai1;
    if num == 8 || num == 9 {
        num7 = lerp_v(0f32, 30f32, a1, true) * lerp_v(90f32, 30f32, a1, true);
        num8 = lerp_v(0f32, 30f32, a1, true) * lerp_v(90f32, 70f32, a1, true);
        num9 = lerp_v(0f32, 15f32, a1, true) * lerp_v(45f32, 30f32, a1, true);
        color = clerp(color, WHITE, num7);
        num4 *= 1f32 - num9;
        num5 = 4;
        num6 = 3;
    }
    if num == 10 {
        num7 = lerp_v(30f32, 90f32, a1, true) * lerp_v(165f32, 90f32, a1, true);
        num8 = lerp_v(0f32, 60f32, a1, true) * lerp_v(180f32, 120f32, a1, true);
        num9 = lerp_v(0f32, 60f32, a1, true) * lerp_v(180f32, 120f32, a1, true);
        color = clerp(color, WHITE, num7);
        num4 *= 1f32 - num9;
        num6 = 4;
    }
    let scale2 = n.scale * 2f32;
    let rect_of = |n: &NpcDraw| src_of(n);
    let e187 = (ctx.named)("Images/Extra_187");
    let e187_rect = e187.map(|(_, s)| frame_of(s, 8, (n.local_ai[0] / 4f32) as i32 % 8));
    if num6 + num5 > 0 {
        let time = n.visual_time as f32;
        for i in -num6..=(num6 + num5) {
            if i == 0 {
                continue;
            }
            let mut color2 = WHITE;
            let mut position = vector;
            if num == 8 || num == 9 {
                let hue = (i as f32 + 5f32) / 10f32;
                let mut num10 = 200f32;
                let num11 = time / 60f32;
                let mx = mat_mul(
                    &mat_mul(&rot_m(0, (num11 - 0.3f32 + i as f32 * 0.1f32) * 0.7f32 * (PI * 2f32)), &rot_m(1, (num11 - 0.8f32 + i as f32 * 0.3f32) * 0.7f32 * (PI * 2f32))),
                    &rot_m(2, (num11 + i as f32 * 0.5f32) * 0.1f32 * (PI * 2f32)),
                );
                // `Vector3.Transform(Vector3.Forward = (0, 0, -1), m)`
                let v = [0f32 * mx[0][0] + 0f32 * mx[1][0] + -1f32 * mx[2][0] + mx[3][0], 0f32 * mx[0][1] + 0f32 * mx[1][1] + -1f32 * mx[2][1] + mx[3][1], 0f32 * mx[0][2] + 0f32 * mx[1][2] + -1f32 * mx[2][2] + mx[3][2]];
                num10 += lerp_v(-1f32, 1f32, v[2], true) * 150f32;
                let sp = [v[0] * num10 * num7, v[1] * num10 * num7];
                let lerp_value = lerp_v(90f32, 0f32, a1, true);
                let l = 0.5f32 + (1f32 - 0.5f32) * lerp_value;
                color2 = cmul(hsl_to_rgb(hue, 1f32, l), 0.8f32);
                color2 = cmul(color2, num8);
                color2[3] /= 3;
                let r = rot2(sp, a1 / 180f32 * (PI * 2f32));
                position = [position[0] + r[0], position[1] + r[1]];
            }
            if num == 10 {
                if a1 >= 90f32 {
                    let num12 = time / 90f32;
                    let mut num13 = i;
                    if num13 < 0 {
                        num13 += 1;
                    }
                    let ang = (num13 as f32 + 0.5f32) * (PI / 4f32) + PI * 2f32 * num12;
                    let v3 = [(ang as f64).cos() as f32, (ang as f64).sin() as f32];
                    position = [position[0] + v3[0] * (600f32 * num7), position[1] + v3[1] * (150f32 * num7)];
                } else {
                    let o = [200f32 * i as f32, 200f32 * 0f32];
                    position = [position[0] + o[0] * num7, position[1] + o[1] * num7];
                }
                color2 = cmul(cmul(cmul(WHITE, 0.8f32), num8), num4);
                color2[3] /= 3;
            }
            if i > num6 {
                let lerp_value2 = lerp_v(30f32, 70f32, a1, true);
                if lerp_value2 == 0f32 {
                    continue;
                }
                let k = (n.velocity[0] * -3f32 * (i as f32 - 4f32) * lerp_value2, n.velocity[1] * -3f32 * (i as f32 - 4f32) * lerp_value2);
                position = [vector[0] + k.0, vector[1] + k.1];
                color2 = cmul(color2, 1f32 - num9);
            }
            out.push(sprite(e159, rectangle, position, color2, n.rotation, rect_origin, scale2, flip));
            out.push(sprite(e157, rectangle, position, color2, n.rotation, rect_origin, scale2, flip));
            if phase2 {
                if let (Some((e, _)), Some(r)) = (e187, e187_rect) {
                    out.push(sprite(e, r, position, color2, n.rotation, half, n.scale, flip));
                }
            }
            out.push(sprite(tex, rect_of(n), position, color2, n.rotation, half, n.scale, flip));
            for j in 0..2 {
                if j == num2 {
                    out.push(sprite(e158, rect2, position, color2, n.rotation, origin, n.scale, flip));
                }
                if j == num3 {
                    out.push(sprite(e160, rect3, position, color2, n.rotation, origin2, n.scale, flip));
                }
            }
        }
    }
    color = cmul(color, num4);
    out.push(sprite(e159, rectangle, vector, color, n.rotation, rect_origin, scale2, flip));
    out.push(sprite(e157, rectangle, vector, color, n.rotation, rect_origin, scale2, flip));
    let num14 = (((n.global_time * (PI * 2f32) * 0.5f32) as f64).sin() as f32) * 0.5f32 + 0.5f32;
    let mut color3 = hsl_to_rgb((num14 * 0.08f32 + 0.6f32) % 1f32, 1f32, 0.5f32);
    color3[3] = 0;
    color3 = cmul(color3, 0.6f32);
    if enraged {
        color3 = [255, 231, 69, 0];
        color3 = cmul(color3, 0.3f32);
    }
    color3 = cmul(color3, num4 * (1f32 - n.alpha as f32 / 255f32));
    let ring = |k: f32| -> [f32; 2] {
        let r = n.rotation;
        let v = [(r as f64).cos() as f32, (r as f64).sin() as f32];
        let rv = rot2(v, k * (PI * 2f32) + PI / 4f32);
        let m = 2f32 + (8f32 - 2f32) * num14;
        [rv[0] * m, rv[1] * m]
    };
    if phase2 {
        if let (Some((e, _)), Some(r)) = (e187, e187_rect) {
            out.push(sprite(e, r, vector, color, n.rotation, half, n.scale, flip));
            let mut k = 0f32;
            while k < 1f32 {
                let o = ring(k);
                out.push(sprite(e, r, [vector[0] + o[0], vector[1] + o[1]], color3, n.rotation, half, n.scale, flip));
                k += 0.25f32;
            }
        }
    }
    out.push(sprite(tex, rect_of(n), vector, color, n.rotation, half, n.scale, flip));
    if phase2 {
        if let Some((e188, s188)) = (ctx.named)("Images/Extra_188") {
            let mut k = 0f32;
            while k < 1f32 {
                let o = ring(k);
                out.push(sprite(e188, full(s188), [vector[0] + o[0], vector[1] + o[1]], color3, n.rotation, half, n.scale, flip));
                k += 0.25f32;
            }
        }
    }
    for k in 0..2 {
        if k == num2 {
            out.push(sprite(e158, rect2, vector, color, n.rotation, origin, n.scale, flip));
        }
        if k == num3 {
            out.push(sprite(e160, rect3, vector, color, n.rotation, origin2, n.scale, flip));
        }
    }
}
