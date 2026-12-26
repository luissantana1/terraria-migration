//! The generic projectile draw (plan 69, 7d1): the part of vanilla's `Main.DrawProjDirect` (pristine Main.cs 28421-35770)
//! that every projectile without a per-type case takes, in vanilla's call order and float order.
//!
//! Ported here:
//! * the projectile colour (`Lighting.GetColor` at the centre, or at the owner's `MountedCenter` for `usesOwnerLight`;
//!   type 14 white), Main.cs 30158-30166; the light values are inputs, so a check feeds both sides the same light;
//! * the offsets `num151`, `num152`, `num153` (30167-30618, every per-type line of them: they are plain assignments);
//! * the `SpriteEffects` (30619-30627) and the `aiStyle` 1 `PhoenixQuivered` sparkle (30628-30645, `Extra_91`);
//! * the final `else` branch's shared draws: the frame draw of `projFrames > 1` (35048-35258, the draw at 35161) and the
//!   single-sheet draw of a non-bobber with its glow mask (35567-35624: the `ownerHitCheck` facing under reversed gravity, the
//!   body, `GlowMask[glowMask]` in `(250, 250, 250, alpha)`);
//! * `Projectile.GetAlpha` in full (Projectile.cs 80614-81540; 7d2b) but its 350/351 and 601/602 cases;
//! * the `DespawnItemIcon` block (Main.cs 28590-28597; 7d2b): `TryDespawningProjectile` is the local player's hover and
//!   right-click despawn (the cursor's item icon, `Kill`, the item given back) and draws nothing; the draw goes on. The
//!   interaction itself belongs to the client's input and cursor UI, not to the projectile draw.
//!
//! Not ported (7d3-7d6): the other per-type cases of `DrawProjDirect`. [`route`] names the first case a
//! projectile can take (the generated [`crate::proj_draw_tables::draw_case`] / `alpha_case`, a conservative reading of
//! vanilla's conditions); [`draw`] draws nothing for such a projectile and returns the route.
//! `flag` (the display-doll flag) is false: the world's projectiles never have it.

use trs_render::{Blend, Sprite, TextureId};

use std::cell::RefCell;

use trs_world::rng::UnifiedRandom;

use crate::npc_draw::{clerp, cmul, hsl_to_rgb, wrapped_lerp, Rgba};
use crate::proj_draw_tables::{alpha_case, draw_case, is_a_phaseblade};

/// One entry of a projectile's trail (snapshot version 10, the trail side table): `oldPos[k]`, `oldRot[k]`,
/// `oldSpriteDirection[k]`, newest first as vanilla's arrays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProjTrailPoint {
    pub pos: [f32; 2],
    pub rot: f32,
    pub sprite_direction: i32,
}

/// The owner's state the projectile draws read through `Main.player[proj.owner]` (plan 69, 7d2; snapshot version 10: the
/// player's entity row and its player side-table row). Checked against pristine `DrawProjDirect` (Main.cs 28421-35770),
/// the `DrawProj_*` methods, `DrawProjWithStarryTrail`, `DrawWhip` (`Projectile.FillWhipControlPoints`), `DrawKite`,
/// `DrawContinuousTrail`, `Projectile.GetAlpha`, `GetLastPrismHue`, `GetFairyQueenWeaponsColorFull` and
/// `AI_019_Spears_GetExtensionHitbox`. [`ProjOwner::default`] is a fresh `Player` (what `Main.player[255]`, the world's
/// owner slot, holds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjOwner {
    /// The slot (`whoAmI`).
    pub index: i32,
    /// `active` (7d3c, 595): true for a player of the snapshot's player table, false for a fresh `Player`.
    pub active: bool,
    /// `position`, `width`, `height`, `velocity`, `direction`, `gravDir`, `dead` (the entity row).
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub velocity: [f32; 2],
    pub direction: i32,
    pub grav_dir: f32,
    pub dead: bool,
    /// `MountedCenter`, `gfxOffY`, `fullRotation`.
    pub mounted_center: [f32; 2],
    pub gfx_off_y: f32,
    pub full_rotation: f32,
    /// `mount.Type` when `mount.Active`, else -1; `mount.PlayerOffset`.
    pub mount_type: i32,
    pub mount_player_offset: i32,
    /// `GetArmPosition()`.
    pub arm_position: [f32; 2],
    /// `sleeping.isSleeping` and its offset; `sitting.isSitting`, its offset and seat adjustment (`RotatedRelativePoint`).
    pub sleeping: bool,
    pub sleep_offset: [f32; 2],
    pub sitting: bool,
    pub sit_offset: [f32; 2],
    pub sit_seat: f32,
    /// `bodyFrame` Y (pixels), Width, Height.
    pub body_frame: [i32; 3],
    pub item_animation: i32,
    pub item_animation_max: i32,
    /// The held item (`inventory[selectedItem]`): type, `holdStyle`, `useStyle`, the sample's `useAnimation`, `ranged`,
    /// `fishingPole != 0`, `ItemID.Sets.Yoyo`, `ItemID.Sets.IsAKite`.
    pub held_type: i32,
    /// `inventory[selectedItem].scale` (snapshot v37, plan 69 L2 item 4): the held item's draw scale (445's item).
    pub held_item_scale: f32,
    pub held_hold_style: i32,
    pub held_use_style: i32,
    pub held_use_animation: i32,
    pub held_ranged: bool,
    pub held_fishing_pole: bool,
    pub held_yoyo: bool,
    pub held_kite: bool,
    pub shirt_color: Rgba,
    pub under_shirt_color: Rgba,
    pub head: i32,
    pub body: i32,
    pub string_color: i32,
    pub stealth: f32,
    pub shroomite_stealth: bool,
    pub set_vortex: bool,
    pub ghost_fade: f32,
    pub melee_speed: f32,
    pub whip_range_multiplier: f32,
    pub max_minions: i32,
    /// `petting.proj` when `petting.isPetting`.
    pub petting: Option<i32>,
    /// `ownedProjectileCounts[722]`, `[970]`.
    pub owned_722: i32,
    pub owned_970: i32,
    pub c_pet: i32,
    /// `cMinion`, `cGrapple`, `cLight` (plan 69, 7g3 g item 3: `GetProjectileDesiredShader`, `proj_shader::desired_shader`).
    pub c_minion: i32,
    pub c_grapple: i32,
    pub c_light: i32,
    pub wet: bool,
    pub slow_magic_use: bool,
    pub display_doll: bool,
    /// The developer name index + 1 (`crate::proj_trail_readers::DEV_NAMES`), 0 for any other name.
    pub name_id: u8,
    /// `miscCounter` (snapshot version 11; `miscCounterNormalized` in `DrawWhip_RainbowWhip`).
    pub misc_counter: i32,
}

impl Default for ProjOwner {
    /// A fresh `Player`'s values (Player.cs field initialisers: 20x42, direction 1, gravDir 1, bodyFrame 40x56, stealth 1,
    /// meleeSpeed 1, maxMinions 1, head/body -1, the default shirt colours, no mount).
    fn default() -> Self {
        ProjOwner {
            index: 255,
            active: false,
            position: [0.0; 2],
            width: 20,
            height: 42,
            velocity: [0.0; 2],
            direction: 1,
            grav_dir: 1.0,
            dead: false,
            mounted_center: [10.0, 21.0],
            gfx_off_y: 0.0,
            full_rotation: 0.0,
            mount_type: -1,
            mount_player_offset: 0,
            arm_position: [0.0; 2],
            sleeping: false,
            sleep_offset: [0.0; 2],
            sitting: false,
            sit_offset: [0.0; 2],
            sit_seat: 0.0,
            body_frame: [0, 40, 56],
            item_animation: 0,
            item_animation_max: 0,
            held_type: 0,
            held_item_scale: 1.0,
            held_hold_style: 0,
            held_use_style: 0,
            // `ContentSamples.ItemsByType[0].useAnimation` (an empty hand: the `Item` default, 100; the probe prints it).
            held_use_animation: 100,
            held_ranged: false,
            held_fishing_pole: false,
            held_yoyo: false,
            held_kite: false,
            shirt_color: [175, 165, 140, 255],
            under_shirt_color: [160, 180, 215, 255],
            head: -1,
            body: -1,
            string_color: 0,
            stealth: 1.0,
            shroomite_stealth: false,
            set_vortex: false,
            ghost_fade: 0.0,
            melee_speed: 1.0,
            whip_range_multiplier: 0.0,
            max_minions: 1,
            petting: None,
            owned_722: 0,
            owned_970: 0,
            c_pet: 0,
            c_minion: 0,
            c_grapple: 0,
            c_light: 0,
            wet: false,
            slow_magic_use: false,
            display_doll: false,
            name_id: 0,
            misc_counter: 0,
        }
    }
}

/// What the projectile draw reads from the projectile, its owner and the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjDraw<'a> {
    pub proj_type: i32,
    /// `aiStyle` (the instance's value).
    pub ai_style: i32,
    /// `position` (top left of the hitbox) in world pixels; `width`, `height`.
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub velocity: [f32; 2],
    pub scale: f32,
    pub rotation: f32,
    pub sprite_direction: i32,
    pub direction: i32,
    pub gfx_offset_y: f32,
    pub alpha: i32,
    /// `frame` (the index; the sheet is `projFrames` cells high), `frameCounter` (687, 7d3a).
    pub frame: i32,
    pub frame_counter: i32,
    pub ai: [f32; 3],
    pub local_ai: [f32; 3],
    /// `glowMask` (-1: none).
    pub glow_mask: i32,
    pub bobber: bool,
    pub owner_hit_check: bool,
    pub uses_owner_light: bool,
    /// `isAPreviewDummy`, `isAPreviewDisplayDoll` (false for the world's projectiles).
    pub preview_dummy: bool,
    pub preview_display_doll: bool,
    /// `owner` (the slot), `whoAmI`, `IndexForVisuals`, `damage`, `extraUpdates`.
    pub owner_index: i32,
    pub who_am_i: i32,
    pub visual_index: i32,
    pub damage: i32,
    pub extra_updates: i32,
    /// `Lighting.GetColor` at the projectile's centre, and at the owner's `MountedCenter` (for `usesOwnerLight`).
    pub light: Rgba,
    pub owner_light: Rgba,
    /// `Main.player[owner]` (`ownerHitCheck` under reversed gravity reads its `direction` and `gravDir`).
    pub owner: ProjOwner,
    /// The trail (`oldPos`, `oldRot`, `oldSpriteDirection`); empty when the type's draw does not read it
    /// ([`crate::proj_trail_readers::is_trail_reader`]).
    pub trail: &'a [ProjTrailPoint],
    pub screen: [f32; 2],
    /// `Main.GlobalTimeWrappedHourly` (the `PhoenixQuivered` sparkle).
    pub global_time: f32,
    /// `timeLeft` (the snapshot's `life`): `GetAlpha` of 254, 263, 270, 274, 575, 596, 659.
    pub time_left: i32,
    /// `Main.mouseTextColor` (`GetAlpha` of 226, 227): the native client's own pulse (`npc_draw_boss::MouseTextPulse`).
    pub mouse_text_color: u8,
    /// `Main.DiscoR/G/B` (`GetAlpha` of 1089).
    pub disco: [i32; 3],
    /// The draw-time `Main.rand` (`GetAlpha` of 1099): the client's own draw stream; `None` draws from a stream seeded 0.
    pub rand: Option<&'a RefCell<UnifiedRandom>>,
}

/// Where a projectile's draw goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// The generic path only: [`draw`] draws it.
    Generic,
    /// A per-type case of `DrawProjDirect` at this pristine Main.cs line: not ported.
    Case(u32),
    /// A per-type case of `GetAlpha` at this pristine Projectile.cs line: not ported.
    AlphaCase(u32),
    /// A ported case whose extra sheet ([`crate::proj_draw_cases_a::textures_of`]) is not loaded yet: nothing drawn.
    Waiting,
}

/// What the per-type cases read beyond [`ProjDraw`] (plan 69, 7d3a): the extra sheets by asset name
/// (`Images/Extra_91`, `Images/Glow_35`, `Images/NPC_139`, `Images/Item_3930`, ...), `Lighting.GetColor(x, y)` at other
/// tiles (`None`: [`ProjDraw::light`] everywhere, as the sweep's uniform light), `Main.screenWidth` / `screenHeight`,
/// `Main.timeForVisualEffects` and `Main.tenthAnniversaryWorld`.
#[derive(Clone, Copy)]
pub struct ProjEnv<'a> {
    pub sheet: &'a dyn Fn(&str) -> Option<(TextureId, (i32, i32))>,
    pub light_at: Option<&'a dyn Fn(i32, i32) -> Rgba>,
    pub screen_size: [i32; 2],
    pub time_for_visual_effects: f64,
    pub tenth_anniversary_world: bool,
    /// `Main.TileFrameSeed` (1094/1113's glow jitter, 7d3b): the client's own copy (`npc_draw_boss::TileFrameSeed`).
    pub tile_frame_seed: u64,
    /// `Main.gamePaused` (623's shake and punches): the native client does not pause.
    pub game_paused: bool,
    /// `Main.CurrentDrawnEntityShader` (623): the dye shader of the drawn entity; 0 until the dye shaders (7g).
    pub entity_shader: i32,
    /// The result of `TryInteractingWithMoneyTrough` (525/960, 7d3c): the local player's hover over the projectile (0 none,
    /// 1 in range, 2 hovered). It is the client's input UI, not a draw; 0 until the client has a cursor UI.
    pub money_trough: i32,
    /// `NPC.ShouldEmpressBeEnraged()` (7d4: `AI_171_GetColor`, `AI_173_GetColor` of 873, 872): `Main.dayTime` outside a
    /// remix world.
    pub empress_enraged: bool,
    /// `Main.time` (7d4: the enraged colour's `GetLerpValue(0, 60, (int)Main.time)`).
    pub world_time: f64,
    /// `Lighting.AddLight(i, j, r, g, b)` from inside the draw (7d5a: 332's and 488's chains): the native client forwards
    /// the calls to its light engine before the next light frame, as vanilla's next lighting pass takes them. `None` drops
    /// them (the sweep: the probe's recorder sees only sprites).
    pub add_light: Option<&'a dyn Fn(i32, i32, [f32; 3])>,
    /// `Lighting.GetColor(x, y, oldColor)` (7d5a: the yoyo string, the fishing line): `None` is the tile's light
    /// ([`ProjEnv::light_at`]) times the colour with alpha 255, what vanilla computes in a world. The sweep passes the
    /// probe's own: under `Main.gameMenu` (its white states) vanilla returns `oldColor` unchanged, alpha included.
    pub light_old: Option<&'a dyn Fn(i32, i32, Rgba) -> Rgba>,
    /// `Main.WindForVisuals` (7d5a: the kites, `DrawKite`).
    pub wind_for_visuals: f32,
    /// The result of `TryInteractingWithVoidLens` (7d5a, 734): the local player's hover (0 none, 1 in range, 2 hovered),
    /// the client's input UI like [`ProjEnv::money_trough`]; 0 until the client has a cursor UI.
    pub void_lens: i32,
    /// `Main.moreLightningSeed` and `Main.noLightningSeed` (7d5a follow-up: `Projectile.GetLightningColor` of 1091): the
    /// world header's flags (`trs_world::World`).
    pub more_lightning_seed: bool,
    pub no_lightning_seed: bool,
    /// The projectile's `localAI[1]` and `localAI[2]` as its draw writes them (7d5a follow-up, 383: a running average of
    /// the velocity, Main.cs 29678-29690, read by the same draw and by the next frame's): the client's per-projectile
    /// copy, seeded from the snapshot row when the projectile appears (user decision 2026-12-08). The draw reads it and
    /// writes it back. `None`: the row's own values ([`ProjDraw::local_ai`]), the result dropped (the sweep: each draw
    /// state starts from the probe's values).
    pub draw_local_ai: Option<&'a std::cell::Cell<[f32; 2]>>,
    /// The local player's `miscCounter` (`LocalPlayer.miscCounter`, read by 1101/1102's glow colour, 35621, and 1025's sway):
    /// the snapshot's `PlayerSnap::misc_counter` of the local slot (the user's decision 2026-12-11), or the sweep's `localMisc`.
    pub local_misc_counter: i32,
    /// What the draws of plan 80, V-3 read of the rest of the world.
    pub late: crate::proj_draw_late::LateEnv<'a>,
}

/// No extra sheets, the centre's light everywhere, a 1920x1080 screen, clock 0, not a tenth-anniversary world.
pub const NO_ENV: ProjEnv<'static> = ProjEnv {
    sheet: &|_| None,
    light_at: None,
    screen_size: [1920, 1080],
    time_for_visual_effects: 0.0,
    tenth_anniversary_world: false,
    tile_frame_seed: 0,
    game_paused: false,
    entity_shader: 0,
    money_trough: 0,
    empress_enraged: false,
    world_time: 0.0,
    add_light: None,
    light_old: None,
    wind_for_visuals: 0.0,
    void_lens: 0,
    more_lightning_seed: false,
    no_lightning_seed: false,
    draw_local_ai: None,
    local_misc_counter: 0,
    late: crate::proj_draw_late::LateEnv { npc: None, projectile: None, solid: None, world_size: [0; 2], tool_mode: None },
};

/// `PortalHelper.GetPortalColor(player, portal)` (PortalHelper.cs 380-394) for a client, the branch of `Main.netMode` other
/// than 0 (the native client is always a client; the user's decision of 2026-12-11, L2 item 3): the hue
/// `(0.5 + player * 0.16 + portal * 0.08) % 1` at saturation 1 and lightness 0.5, alpha 66. Single player (`netMode` 0) has
/// fixed colours; that difference is the engine design (`VALIDATION_RULES.md`), not ported.
pub(crate) fn portal_colour(player: i32, portal: i32) -> Rgba {
    let num = 0.08f32;
    let h = (0.5f32 + player as f32 * (num * 2f32) + portal as f32 * num) % 1f32;
    let mut c = hsl_to_rgb(h, 1f32, 0.5f32);
    c[3] = 66;
    c
}

/// The first per-type case the projectile can take, or [`Route::Generic`].
pub fn route(p: &ProjDraw) -> Route {
    if let Some(l) = draw_case(p.proj_type, p.ai_style, p.bobber) {
        return Route::Case(l);
    }
    if let Some(l) = alpha_case(p.proj_type, p.ai_style) {
        return Route::AlphaCase(l);
    }
    Route::Generic
}

const WHITE: Rgba = [255, 255, 255, 255];

/// `Opacity`: `1f - (float)alpha / 255f`.
pub(crate) fn opacity(p: &ProjDraw) -> f32 {
    1f32 - p.alpha as f32 / 255f32
}

/// `AI_001_Features(ai[2])`: the bits of the float's representation (`FloatIntUnion`).
fn ai1_feature(p: &ProjDraw, bit: u32) -> bool {
    (p.ai[2].to_bits() as i32) & (1 << bit) != 0
}

/// `new Color(r, g, b, a)` with ints: each channel clamped to 0..255.
fn ci(r: i32, g: i32, b: i32, a: i32) -> Rgba {
    [r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8, a.clamp(0, 255) as u8]
}

/// `(byte)f` of a float (truncation to an int, then the low 8 bits, as the .NET conversion).
fn fbyte(v: f32) -> u8 {
    (v as i32) as u8
}

const TRANSPARENT: Rgba = [0, 0, 0, 0];
const BLACK: Rgba = [0, 0, 0, 255];
/// `Color.Purple` (XNA).
const PURPLE: Rgba = [128, 0, 128, 255];

/// `Projectile.GetAlpha(newColor)` (pristine Projectile.cs 80614-81540), every case in vanilla's order and float order
/// (plan 69, 7d2b), except three that read what the draw input lacks and that [`route`] sends away
/// (`proj_draw_tables::alpha_case`): 350/351 (`WorldGen.SolidTile` at the centre tile), 601 and 602
/// (`PortalHelper.GetPortalColor`, which reads `Main.netMode`). `Main.rand` (1099) is [`ProjDraw::rand`], `Main.DiscoR/G/B`
/// (1089) [`ProjDraw::disco`], `Main.mouseTextColor` (226, 227) [`ProjDraw::mouse_text_color`].
pub fn get_alpha(p: &ProjDraw, new_color: Rgba) -> Rgba {
    get_alpha_with_alpha(p, new_color).0
}

/// [`get_alpha`] and the projectile's `alpha` after it: vanilla writes `alpha` inside `GetAlpha` for 254, 575, 596 and 659
/// below 30 ticks left; the rest of the draw reads the written value. The port does not write it back to the projectile.
pub fn get_alpha_with_alpha(p: &ProjDraw, mut new_color: Rgba) -> (Rgba, i32) {
    let t = p.proj_type;
    let mut alpha = p.alpha;
    let op = opacity(p);
    let fade = 1f32 - alpha as f32 / 255f32;
    let white = WHITE;
    let a = alpha;
    // 80616-80623.
    if t == 1130 || t == 1135 {
        let num = 20;
        let amount = p.local_ai[0] / (num as f32 * 0.95f32);
        let m = |c: u8| 50.max(c as i32);
        let value = cmul(ci(m(new_color[0]), m(new_color[1]), m(new_color[2]), 0), op);
        let value2 = cmul(ci(m(new_color[0]), m(new_color[1]), m(new_color[2]), 255), op);
        return (clerp(value, value2, amount), alpha);
    }
    // 80624-80631: the aiStyle 1 features (PhoenixQuivered bit 2, SeraphNecklaced bit 3).
    if p.ai_style == 1 && (ai1_feature(p, 2) || ai1_feature(p, 3)) {
        return (cmul(WHITE, op), alpha);
    }
    if is_a_phaseblade(t) {
        return (white, alpha);
    }
    if t == 920 || t == 921 || t == 926 {
        return (cmul(clerp(new_color, white, 0.4f32), op), alpha);
    }
    if t == 47 && p.owner.wet {
        return (white, alpha);
    }
    if t == 1099 {
        if alpha > 0 {
            return (TRANSPARENT, alpha);
        }
        let mut fallback = None;
        let mut next = |max: i32| match p.rand {
            Some(r) => r.borrow_mut().next_max(max),
            None => fallback.get_or_insert_with(|| UnifiedRandom::new(0)).next_max(max),
        };
        let r = next(255);
        let g = next(255);
        let b = next(255);
        return (ci(r, g, b, 200), alpha);
    }
    if t == 1055 {
        return (ci(new_color[0] as i32, new_color[1] as i32, new_color[2] as i32, 255 - fbyte(p.local_ai[0]) as i32), alpha);
    }
    if t == 1090 {
        let num2 = p.local_ai[2];
        let color = ci(255, 255, 255, 255);
        if num2 == 0f32 {
            return (new_color, alpha);
        }
        if num2 == 1f32 {
            return (color, alpha);
        }
        return (clerp(new_color, color, num2), alpha);
    }
    if t == 937 {
        new_color[3] = fbyte(new_color[3] as i32 as f32 * 0.75f32);
    }
    if t == 880 || t == 929 {
        new_color[3] /= 2;
    }
    if t == 963 {
        let num3 = 0.85f32;
        new_color = cmul(new_color, num3);
        new_color[3] = fbyte(new_color[3] as i32 as f32 * num3);
        if p.ai[0] >= 2f32 {
            new_color[1] = fbyte(new_color[1] as i32 as f32 * 0.7f32);
            new_color[2] = fbyte(new_color[2] as i32 as f32 * 0.7f32);
        }
    }
    if t == 1021 || t == 1006 || t == 981 {
        return (white, alpha);
    }
    if t == 75 {
        return (cmul(clerp(new_color, white, 0.66f32), op), alpha);
    }
    if t == 969 {
        let num4 = 210;
        let (mut r, mut g, mut b) = (num4, num4, num4);
        if (new_color[0] as i32) < num4 {
            r = new_color[0] as i32;
        }
        if (new_color[1] as i32) < num4 {
            g = new_color[1] as i32;
        }
        if (new_color[2] as i32) < num4 {
            b = new_color[2] as i32;
        }
        return (cmul(ci(r, g, b, 185), op), alpha);
    }
    if t == 967 {
        return (cmul(white, op), alpha);
    }
    if t == 855 {
        new_color = clerp(new_color, [255, 200, 60, 255], 0.5f32);
    }
    if t == 933 || t == 1001 || t == 1100 {
        new_color = cmul(white, op);
    }
    if t == 270 {
        return (ci(255, 255, 255, wrapped_lerp(0f32, 255f32, (p.time_left % 40) as f32 / 40f32) as i32), alpha);
    }
    if t == 837 {
        if alpha > 0 {
            return (TRANSPARENT, alpha);
        }
        return (ci(255, 255, 255, 200), alpha);
    }
    if t == 180 || t == 345 {
        return (clerp(new_color, white, 0.75f32), alpha);
    }
    if t == 586 {
        if p.ai[2] == 1f32 {
            let value3 = ci(new_color[0] as i32 / 2, 0, new_color[1] as i32, 255);
            let amount2 = ((p.ai[0] % 120f32 * (std::f32::consts::PI * 2f32) / 120f32) as f64).sin() as f32 * 0.5f32 + 0.5f32;
            new_color = clerp(new_color, value3, amount2);
            return (clerp(new_color, clerp(white, value3, amount2), 0.75f32), alpha);
        }
        return (clerp(new_color, white, 0.75f32), alpha);
    }
    if t == 764 || t == 856 || t == 857 || t == 864 {
        return (white, alpha);
    }
    if t == 873 || t == 872 || t == 931 || t == 913 || t == 34 || t == 1039 {
        return (cmul(white, op), alpha);
    }
    if t == 756 || t == 961 {
        return (clerp(new_color, BLACK, 0.25f32), alpha);
    }
    if t == 1041 {
        if alpha == 255 {
            return (TRANSPARENT, alpha);
        }
        return (white, alpha);
    }
    if t == 895 {
        return (cmul(white, op), alpha);
    }
    if t == 893 || t == 907 {
        return (ci(255, 255, 255, 150), alpha);
    }
    if t == 833 || t == 834 || t == 835 || t == 912 {
        return (clerp(new_color, white, 0.25f32), alpha);
    }
    if t == 351 || t == 350 {
        // Not ported (`WorldGen.SolidTile` at the centre tile): `route` sends these types away; never reached from `draw`.
        return (new_color, alpha);
    }
    if t == 346 || t == 347 || t == 325 || t == 755 {
        return (clerp(new_color, white, 0.75f32), alpha);
    }
    let w = |x: i32| ci(255 - x, 255 - x, 255 - x, 255 - x);
    if t == 650 {
        // Its r, g, b (x1.5, capped) are overwritten by the tail.
    } else {
        if t == 948 {
            return (white, alpha);
        }
        if t == 604 || t == 631 {
            return (ci(255 - a, 255 - a, 255 - a, 0), alpha);
        }
        if t == 342 {
            return (cmul(clerp(new_color, white, 0.75f32), op), alpha);
        }
        if t == 636 {
            return (ci(255 - a, 255 - a, 255 - a, 64 - a / 4), alpha);
        }
        if t == 673 || t == 706 {
            return (ci(255 - a, 255 - a, 255 - a, 180 - a / 2 - a / 4), alpha);
        }
        if t == 603 || t == 633 {
            return (ci(255, 255, 255, 200), alpha);
        }
        if t == 623 || (625..=628).contains(&t) || t == 710 {
            return (w(a), alpha);
        }
        if t == 645 || t == 643 {
            return (ci(255 - a, 255 - a, 255 - a, 127 - a / 2), alpha);
        }
        if t == 611 {
            return (ci(255, 255, 255, 200), alpha);
        }
        if t == 640 || t == 644 || t == 658 {
            return (ci(255 - a, 255 - a, 255 - a, 0), alpha);
        }
        if t == 612 || t == 953 {
            return (ci(255, 255, 255, 127), alpha);
        }
        if t == 978 {
            return (cmul(ci(255, 255, 255, 127), op), alpha);
        }
        if t == 567 || t == 568 {
            return (w(a), alpha);
        }
        if t == 554 {
            return (ci(200, 200, 200, 200), alpha);
        }
        if t == 601 {
            // Projectile.cs 80889: `PortalHelper.GetPortalColor(owner, ai[0])`, alpha 66 (the client's branch of it).
            return (portal_colour(p.owner.index, p.ai[0] as i32), alpha);
        }
        if t == 602 {
            // Projectile.cs 80893: `GetPortalColor(owner, ai[1])` with alpha 227.
            let mut portal = portal_colour(p.owner.index, p.ai[1] as i32);
            portal[3] = 227;
            return (portal, alpha);
        }
        if t == 585 {
            let a1 = new_color[3];
            new_color = clerp(new_color, white, 0.5f32);
            new_color[3] = a1;
            return (new_color, alpha);
        }
        if t == 714 {
            let a2 = new_color[3];
            new_color = clerp(new_color, white, 0.8f32);
            new_color[3] = a2;
            new_color = cmul(new_color, a2 as i32 as f32 / 255f32);
            return (new_color, alpha);
        }
        if t == 573 || t == 578 || t == 579 || t == 617 || t == 641 || t == 707 || t == 813 {
            return (w(a), alpha);
        }
        if t == 490 {
            return (white, alpha);
        }
        if t == 575 || t == 596 || t == 659 {
            if p.time_left < 30 {
                let num5 = p.time_left as f32 / 30f32;
                alpha = (255f32 - 255f32 * num5) as i32;
            }
            return (ci(255 - alpha, 255 - alpha, 255 - alpha, 128 - alpha / 2), alpha);
        }
        if t == 546 {
            return (ci(255, 200, 255, 200), alpha);
        }
        if t == 553 {
            return (ci(255, 255, 200, 200), alpha);
        }
        if t == 540 {
            return (ci(255 - a, 255 - a, 255 - a, 0), alpha);
        }
        if t == 498 {
            return (ci(255, 100, 20, 200), alpha);
        }
        if t == 538 {
            return (w(a), alpha);
        }
        if t == 518 {
            let num6 = 1f32 - a as f32 / 255f32;
            return (ci((200f32 * num6) as i32, (200f32 * num6) as i32, (200f32 * num6) as i32, (100f32 * num6) as i32), alpha);
        }
        if t == 518 || t == 595 || t == 735 {
            let mut color2 = clerp(new_color, white, 0.85f32);
            color2[3] = 128;
            return (cmul(color2, 1f32 - a as f32 / 255f32), alpha);
        }
        if t == 536 || t == 607 || t == 591 {
            return (ci(255 - a, 255 - a, 255 - a, 63 - a / 4), alpha);
        }
        if t == 493 || t == 494 {
            return (w(a), alpha);
        }
        if t == 492 || t == 491 {
            return (ci(255, 255, 255, 255), alpha);
        }
        if t == 485 || t == 502 {
            return (ci(255, 255, 255, 200), alpha);
        }
        if t == 488 || t == 1047 {
            return (ci(255, 255, 255, 255), alpha);
        }
        if t == 477 || t == 478 || t == 479 {
            if a == 0 {
                return (ci(255, 255, 255, 200), alpha);
            }
            return (TRANSPARENT, alpha);
        }
        if t == 473 {
            return (ci(255, 255, 255, 255), alpha);
        }
        if t == 50 || t == 53 || t == 515 || t == 870 {
            return (ci(255, 255, 255, 0), alpha);
        }
        if t == 1089 {
            return (ci(p.disco[0], p.disco[1], p.disco[2], 70), alpha);
        }
        if t == 1024 {
            return (cmul(ci(255, 255, 255, 255), op), alpha);
        }
        if t == 723 || t == 724 || t == 725 || t == 726 || t == 728 || t == 9 || t == 1133 {
            return (cmul(ci(255, 255, 255, 0), op), alpha);
        }
        if t == 92 {
            return (ci(255, 255, 255, 0), alpha);
        }
        if t == 91 {
            return (ci(200, 200, 200, 0), alpha);
        }
        if t == 34 || t == 15 || t == 93 || t == 1114 || t == 94 || t == 95 || t == 96 || t == 253 || t == 258 || (t == 102 && a < 255) {
            return (ci(200, 200, 200, 25), alpha);
        }
        if t == 465 {
            return (cmul(ci(255, 255, 255, 0), fade), alpha);
        }
        if t == 503 {
            let value4 = cmul(clerp(new_color, white, 0.5f32), fade);
            let value5 = clerp(PURPLE, white, 0.33f32);
            let amount3 = 0.25f32 + (p.local_ai[0] as f64).cos() as f32 * 0.25f32;
            return (clerp(value4, value5, amount3), alpha);
        }
        if t == 467 {
            return (cmul(ci(255, 255, 255, 255), fade), alpha);
        }
        if t == 694 || t == 695 || t == 696 {
            return (cmul(ci(255, 255, 255, 127), fade), alpha);
        }
        if t == 634 || t == 635 {
            return (cmul(ci(255, 255, 255, 127), op), alpha);
        }
        if t == 671 {
            return (cmul(ci(255, 255, 255, 255), op), alpha);
        }
        if t == 664 || t == 666 || t == 668 {
            new_color = clerp(new_color, white, 0.5f32);
            return (cmul(ci(new_color[0] as i32, new_color[1] as i32, new_color[2] as i32, 200), op), alpha);
        }
        if t == 451 || t == 684 {
            return (cmul(ci(255, 255, 255, 200), (255f32 - a as f32) / 255f32), alpha);
        }
        if t == 454 || t == 452 {
            return (cmul(ci(255, 255, 255, 255), fade), alpha);
        }
        if t == 464 {
            return (cmul(ci(255, 255, 255, 255), (255f32 - a as f32) / 255f32), alpha);
        }
        if t == 450 {
            return (ci(200, 200, 200, 255 - a), alpha);
        }
        if t == 459 || t == 709 || t == 447 {
            return (ci(255, 255, 255, 200), alpha);
        }
        if t == 446 {
            return (cmul(clerp(new_color, white, 0.8f32), fade), alpha);
        }
        if t == 691 || t == 692 || t == 693 {
            return (cmul(clerp(new_color, white, 0.4f32), fade), alpha);
        }
        if (646..=649).contains(&t) {
            return (cmul(clerp(new_color, white, 0.8f32), fade), alpha);
        }
        if t == 445 {
            return (cmul(ci(255, 255, 255, 128), fade), alpha);
        }
        if t == 440 || t == 449 || t == 606 {
            // Its r, g, b (255 - alpha) are overwritten by the tail.
        } else {
            if t == 444 {
                return (cmul(new_color, fade), alpha);
            }
            if t == 443 || t == 675 || t == 686 || t == 711 || t == 1097 || t == 1110 {
                return (cmul(ci(255, 255, 255, 128), fade), alpha);
            }
            if t == 676 {
                return (cmul(new_color, op), alpha);
            }
            if t == 438 || t == 592 {
                return (cmul(ci(255, 255, 255, 128), fade), alpha);
            }
            if t == 437 || t == 700 {
                return (cmul(ci(255, 255, 255, 0), fade), alpha);
            }
            if t == 964 || t == 965 {
                return (cmul(ci(255, 255, 255, 255), op), alpha);
            }
            if t == 462 {
                return (cmul(ci(255, 255, 255, 128), fade), alpha);
            }
            if t == 352 {
                let mut color3 = clerp(new_color, white, 0.5f32);
                color3[3] = fbyte(color3[3] as i32 as f32 * (a as f32 / 255f32));
                return (color3, alpha);
            }
            if t == 435 || t == 732 || t == 731 || t == 436 {
                new_color = clerp(new_color, white, 0.8f32);
                return (ci(new_color[0] as i32, new_color[1] as i32, new_color[2] as i32, 25), alpha);
            }
            if t == 682 {
                new_color = clerp(new_color, white, 0.8f32);
                return (ci(new_color[0] as i32, new_color[1] as i32, new_color[2] as i32, 127), alpha);
            }
            if t == 409 {
                return (ci(250, 250, 250, 200), alpha);
            }
            if t == 348 || t == 349 {
                return (ci(200, 200, 200, a), alpha);
            }
            if t == 337 {
                return (ci(250, 250, 250, 150), alpha);
            }
            if (424..=426).contains(&t) {
                let b2 = 150u8;
                for ch in 0..3 {
                    if new_color[ch] < b2 {
                        new_color[ch] = b2;
                    }
                }
                return (ci(new_color[0] as i32, new_color[1] as i32, new_color[2] as i32, 255), alpha);
            }
            if t == 431 || t == 432 {
                return (ci(250, 250, 250, 255 - a), alpha);
            }
            if t == 343 || t == 344 {
                let num7 = 1f32 - a as f32 / 255f32;
                return (ci((250f32 * num7) as i32, (250f32 * num7) as i32, (250f32 * num7) as i32, (100f32 * num7) as i32), alpha);
            }
            if t == 332 {
                return (ci(255, 255, 255, 255), alpha);
            }
            if t == 329 {
                return (ci(200, 200, 200, 50), alpha);
            }
            if (326..=328).contains(&t) {
                return (TRANSPARENT, alpha);
            }
            if (400..=402).contains(&t) || (1107..=1109).contains(&t) {
                return (TRANSPARENT, alpha);
            }
            if t == 324 && p.frame >= 6 && p.frame <= 9 {
                return (ci(255, 255, 255, 255), alpha);
            }
            if t == 16 {
                return (ci(255, 255, 255, 0), alpha);
            }
            if t == 321 {
                return (ci(200, 200, 200, 0), alpha);
            }
            if t == 76 || t == 77 || t == 78 {
                return (ci(255, 255, 255, 0), alpha);
            }
            if t == 308 {
                return (ci(200, 200, 255, 125), alpha);
            }
            if t == 263 {
                if p.time_left < 255 {
                    return (ci(255, 255, 255, p.time_left as u8 as i32), alpha);
                }
                return (ci(255, 255, 255, 255), alpha);
            }
            if t == 274 {
                if p.time_left < 85 {
                    let b3 = (p.time_left * 3) as u8;
                    let b4 = fbyte(100f32 * (b3 as i32 as f32 / 255f32));
                    return (ci(b3 as i32, b3 as i32, b3 as i32, b4 as i32), alpha);
                }
                return (ci(255, 255, 255, 100), alpha);
            }
            if t == 5 {
                return (ci(255, 255, 255, 0), alpha);
            }
            if t == 300 {
                return (ci(250, 250, 250, 50), alpha);
            }
            if t == 301 {
                if p.ai[0] == 1f32 || p.ai[0] == -1000f32 {
                    return (new_color, alpha);
                }
                return (ci(250, 250, 250, 50), alpha);
            }
            if t == 712 {
                return (cmul(clerp(new_color, white, 0.4f32), op), alpha);
            }
            if t == 304 {
                return (ci(255 - a, 255 - a, 255 - a, fbyte((255 - a) as f32 / 3f32) as i32), alpha);
            }
            let fade_in = |a: i32| {
                if p.local_ai[1] >= 15f32 {
                    return ci(255, 255, 255, a);
                }
                if p.local_ai[1] < 5f32 {
                    return TRANSPARENT;
                }
                let n = ((p.local_ai[1] - 5f32) / 10f32 * 255f32) as i32;
                ci(n, n, n, n)
            };
            if t == 116 || t == 132 || t == 156 || t == 157 || t == 173 {
                return (fade_in(a), alpha);
            }
            if t == 254 {
                if p.time_left < 30 {
                    let num9 = p.time_left as f32 / 30f32;
                    alpha = (255f32 - 255f32 * num9) as i32;
                }
                return (ci(255 - alpha, 255 - alpha, 255 - alpha, 0), alpha);
            }
            if t == 265 || t == 355 {
                if a > 0 {
                    return (TRANSPARENT, alpha);
                }
                return (ci(255, 255, 255, 0), alpha);
            }
            if t == 257 || t == 259 {
                if a > 200 {
                    return (TRANSPARENT, alpha);
                }
                return (ci(255 - a, 255 - a, 255 - a, 0), alpha);
            }
            if (150..=152).contains(&t) {
                return (w(a), alpha);
            }
            if t == 250 {
                return (TRANSPARENT, alpha);
            }
            if t == 251 || t == 131 {
                return (ci(255 - a, 255 - a, 255 - a, 0), alpha);
            }
            if t == 211 {
                return (ci(255, 255, 255, 0), alpha);
            }
            if t == 229 {
                return (ci(255, 255, 255, 50), alpha);
            }
            if t == 221 || t == 729 || t == 977 {
                return (ci(255, 255, 255, 200), alpha);
            }
            if t == 1045 {
                return (cmul(ci(255, 255, 255, 200), op), alpha);
            }
            if t == 20 {
                if a <= 150 {
                    return (ci(255, 255, 255, 0), alpha);
                }
                return (TRANSPARENT, alpha);
            }
            if t == 207 {
                // Its r, g, b (255 - alpha) are overwritten by the tail.
            } else {
                if t == 242 {
                    if a < 140 {
                        return (ci(255, 255, 255, 100), alpha);
                    }
                    return (TRANSPARENT, alpha);
                }
                if t == 638 {
                    return (cmul(ci(255, 255, 255, 100), op), alpha);
                }
                if t == 660 {
                    return (cmul(ci(150, 255, 255, 0), op), alpha);
                }
                if t == 209 {
                    // Its r, g, b are overwritten by the tail.
                } else {
                    if t == 130 {
                        return (ci(255, 255, 255, 175), alpha);
                    }
                    if t == 182 {
                        return (ci(255, 255, 255, 200), alpha);
                    }
                    if t == 226 {
                        let (mut r, mut g, mut b) = (255, 255, 255);
                        let num10 = p.mouse_text_color as i32 as f32 / 200f32 - 0.3f32;
                        r = (r as f32 * num10) as i32;
                        g = (g as f32 * num10) as i32;
                        b = (b as f32 * num10) as i32;
                        r = (r + 50).min(255);
                        g = (g + 50).min(255);
                        b = (b + 50).min(255);
                        return (ci(r, g, b, 200), alpha);
                    }
                    if t == 227 {
                        let (mut r, mut g, mut b) = (255, 255, 255);
                        let num11 = p.mouse_text_color as i32 as f32 / 100f32 - 1.6f32;
                        r = (r as f32 * num11) as i32;
                        g = (g as f32 * num11) as i32;
                        b = (b as f32 * num11) as i32;
                        let num12 = (100f32 * num11) as i32;
                        r = (r + 50).min(255);
                        g = (g + 50).min(255);
                        b = (b + 50).min(255);
                        return (ci(r, g, b, num12), alpha);
                    }
                    if t == 114 || t == 115 {
                        return (fade_in(a), alpha);
                    }
                    if t == 83 || t == 88 || t == 89 || t == 90 || t == 1134 || t == 100 || t == 104 || t == 279 || (283..=287).contains(&t) || t == 876 {
                        if a < 200 {
                            return (ci(255 - a, 255 - a, 255 - a, 0), alpha);
                        }
                        return (TRANSPARENT, alpha);
                    }
                    if t == 34 || t == 35 || t == 15 || t == 19 || t == 44 || t == 45 {
                        return (white, alpha);
                    }
                    if t == 79 {
                        // `return default;`: (0, 0, 0, 0).
                        return (TRANSPARENT, alpha);
                    }
                    if t == 9 || t == 15 || t == 34 || t == 50 || t == 53 || t == 76 || t == 77 || t == 78 || t == 92 || t == 91 {
                        // Its r, g, b are overwritten by the tail.
                    } else {
                        if t == 18 {
                            return (ci(255, 255, 255, 130), alpha);
                        }
                        if t == 16 || t == 44 || t == 45 {
                            // Its r, g, b are overwritten by the tail.
                        } else if t == 12 || t == 72 || t == 86 || t == 87 || t == 955 {
                            return (ci(255, 255, 255, new_color[3] as i32 - a), alpha);
                        }
                    }
                }
            }
        }
    }
    // 81522-81525.
    if p.ai_style == 99 && p.owner.string_color == 29 && alpha == 0 {
        return (white, alpha);
    }
    // 81526-81539.
    let num14 = (255 - alpha) as f32 / 255f32;
    let r = (new_color[0] as i32 as f32 * num14) as i32;
    let g = (new_color[1] as i32 as f32 * num14) as i32;
    let b = (new_color[2] as i32 as f32 * num14) as i32;
    let num15 = (new_color[3] as i32 - alpha).clamp(0, 255);
    (ci(r, g, b, num15), alpha)
}

/// The offsets `num151`, `num152` (ints) and `num153` (float) of Main.cs 30167-30618, literally; `tex_w` is the sheet's width.
pub fn offsets(p: &ProjDraw, tex_w: i32) -> (i32, i32, f32) {
    let t = p.proj_type;
    let mut num151 = 0i32;
    let mut num152 = 0i32;
    if t == 1022 { num151 += 1; }
    if t == 175 { num151 = 10; }
    if t == 392 { num151 = -2; }
    if t == 1036 { num151 = -4; }
    if t == 1025 { num151 = 22; }
    if t == 499 { num151 = 12; }
    if t == 765 { num151 = 22; num152 = -16; }
    if t == 966 { num151 = -26; num152 = -6; }
    if p.bobber { num151 = 8; }
    if t == 519 { num151 = 6; num152 -= 6; }
    if t == 520 { num151 = 12; }
    if t == 492 { num152 -= 4; num151 += 5; }
    if t == 498 { num151 = 6; }
    if t == 489 { num151 = -2; }
    if t == 486 { num151 = -6; }
    if t == 525 { num151 = 5; }
    if t == 488 { num152 -= 8; }
    if t == 373 { num152 = -10; num151 = 6; }
    if t == 375 { num152 = -11; num151 = 12; }
    if t == 423 { num152 = -5; }
    if t == 346 { num151 = 4; }
    if t == 331 { num152 = -4; }
    if t == 254 { num151 = 3; }
    if t == 273 { num152 = 2; }
    if t == 335 { num151 = 6; }
    if t == 162 { num151 = 1; num152 = 1; }
    if t == 377 { num151 = -6; }
    if t == 353 { num151 = 36; num152 = -12; }
    if t == 324 { num151 = 22; num152 = -6; }
    if t == 266 { num151 = 6; num152 = -13; }
    if t == 319 { num151 = 10; num152 = -12; }
    if t == 315 { num151 = -13; num152 = -6; }
    if t == 313 && p.height != 54 { num152 = -12; num151 = 20; }
    if t == 314 { num152 = -8; num151 = 0; }
    if t == 269 { num151 = 18; num152 = -14; }
    if t == 268 { num151 = 22; num152 = -2; }
    if t == 18 { num151 = 3; num152 = 3; }
    if t == 16 { num151 = 6; }
    if t == 17 || t == 31 { num151 = 2; }
    if t == 25 || t == 26 || t == 35 || t == 63 || t == 154 { num151 = 6; num152 -= 6; }
    if t == 947 || t == 948 { num151 = 4; num152 -= 4; }
    if t == 28 || t == 37 || t == 75 || t == 1077 { num151 = 8; }
    if t == 29 || t == 470 || t == 637 { num151 = 11; }
    if t == 43 { num151 = 4; }
    if t == 208 { num151 = 2; num152 -= 12; }
    if t == 209 { num151 = 4; num152 -= 8; }
    if t == 210 { num151 = 2; num152 -= 22; }
    if t == 251 { num151 = 18; num152 -= 10; }
    if t == 163 || t == 310 || t == 1009 || t == 1010 || t == 1011 || t == 1008 { num151 = 10; }
    if t == 69 || t == 70 { num151 = 4; num152 = 4; }
    let mut num153 = (tex_w - p.width) as f32 * 0.5f32 + p.width as f32 * 0.5f32;
    if t == 50 || t == 53 || t == 515 || t == 870 { num152 = -8; }
    if t == 473 { num152 = -6; num151 = 2; }
    if t == 72 || t == 86 || t == 87 { num152 = -16; num151 = 8; }
    if t == 74 { num152 = -6; }
    if matches!(t, 99 | 727 | 1013 | 1014 | 1047 | 1048 | 1053 | 1054 | 1055 | 1057) { num151 = 1; }
    if t == 655 { num151 = 1; }
    if t == 111 { num151 = 18; num152 = -16; }
    if t == 875 { num151 = 16; num152 = -16; }
    if t == 881 { num151 = 14; num152 = -8; }
    if t == 934 { num151 = 14; num152 = -20; }
    if t == 884 { num151 = 16; num152 = -12; }
    if t == 890 { num151 = 26; num152 = -9; }
    if t == 891 { num151 = 30; num152 = -12; }
    if t == 897 { num151 = 38; num152 = -13; }
    if t == 899 { num151 = 28; num152 = -12; }
    if t == 900 { num151 = 54; num152 = -30; }
    if t == 334 { num152 = -18; num151 = 8; }
    if t == 816 { num152 = -19; num151 = 6; }
    if t == 821 { num152 = -10; num151 = 6; }
    if t == 825 { num152 = -19; num151 = 14; }
    if t == 854 { num152 = -14; num151 = 10; }
    if t == 858 { num152 = -8; num151 = 16; }
    if t == 859 { num152 = -8; num151 = 8; }
    if t == 860 { num152 = -8; num151 = 34; }
    if t == 958 { num152 = -20; num151 = 48; }
    if t == 960 { num152 = -14; num151 = 24; }
    if t == 956 { num152 = -12; num151 = 16; }
    if t == 959 { num152 = -14 + if p.sprite_direction == -1 { -8 } else { 0 }; num151 = 40; }
    if t == 1095 || t == 1096 { num152 = -14 + if p.sprite_direction == -1 { -8 } else { 0 }; num151 = 40; }
    if t == 994 { num152 = -10; num151 = 18; }
    if t == 998 { num152 = -10; num151 = 14; }
    if t == 1003 { num152 = -18 + if p.sprite_direction == 1 { 8 } else { 0 }; num151 = 22; }
    if t == 1004 { num152 = -18 + if p.sprite_direction == 1 { 6 } else { 0 }; num151 = 26; }
    if t == 1027 { num152 = -6; num151 = 4; }
    if t == 200 { num151 = 12; num152 = -12; }
    if t == 211 { num151 = 14; num152 = 0; }
    if t == 236 { num151 = 30; num152 = -14; }
    if (191..=194).contains(&t) { num151 = 26; num152 = if p.direction != 1 { -22 } else { -10 }; }
    if (390..=392).contains(&t) { num152 = 4 * p.direction; }
    if t == 112 { num151 = 14; num152 = -8 + 4 * p.sprite_direction; }
    if t == 517 || t == 681 { num151 = 6; }
    if t == 516 { num151 = 6; }
    if t == 127 { num151 = 8; }
    if t == 155 { num151 = 3; num152 = 3; }
    if t == 397 { num153 -= 1f32; num151 = -2; num152 = -2; }
    (num151, num152, num153)
}

/// The `SpriteEffects` of Main.cs 30619-30627: whether the draw is flipped horizontally.
pub fn flip_of(p: &ProjDraw) -> bool {
    let mut flip = p.sprite_direction == -1;
    if p.proj_type == 681 && p.velocity[0] > 0f32 {
        flip = !flip;
    }
    flip
}

/// The sheets [`draw`] may use besides the projectile's own.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sheets {
    /// `TextureAssets.GlowMask[glowMask]` and its size, when the projectile has one.
    pub glow: Option<(TextureId, (i32, i32))>,
    /// `TextureAssets.Extra[91]` and its size (the `PhoenixQuivered` sparkle).
    pub extra91: Option<(TextureId, (i32, i32))>,
}

/// One draw: the source rectangle at `pos` (where the origin lands), scaled per axis.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sprite(tex: TextureId, src: [f32; 4], pos: [f32; 2], color: Rgba, rot: f32, origin: [f32; 2], scale: [f32; 2], flip_x: bool) -> Sprite {
    Sprite {
        texture: tex,
        src,
        dst: [pos[0], pos[1], src[2] * scale[0], src[3] * scale[1]],
        color: [color[0] as f32 / 255f32, color[1] as f32 / 255f32, color[2] as f32 / 255f32, color[3] as f32 / 255f32],
        corners: None,
        rot,
        origin,
        flip_x,
        flip_y: false,
        blend: Blend::Alpha,
        shader: trs_render::ShaderId::NONE,
        params: [0.0; 8],
        dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point,
    }
}

/// `Vector2.SafeNormalize(Vector2.Zero)`.
fn safe_normalize(v: [f32; 2]) -> [f32; 2] {
    if v[0] == 0f32 && v[1] == 0f32 {
        return [0f32, 0f32];
    }
    let len = ((v[0] * v[0] + v[1] * v[1]) as f64).sqrt() as f32;
    let num = 1f32 / len;
    [v[0] * num, v[1] * num]
}

/// `Utils.PingPongFrom01To010`.
fn ping_pong(mut value: f32) -> f32 {
    value %= 1f32;
    if value < 0f32 {
        value += 1f32;
    }
    if value >= 0.5f32 {
        return 2f32 - value * 2f32;
    }
    value * 2f32
}

/// Main.cs 30628-30645: the `PhoenixQuivered` sparkle of an `aiStyle` 1 projectile (two `Extra_91` draws, before the body).
fn phoenix_sparkle(p: &ProjDraw, sheet: (TextureId, (i32, i32)), out: &mut Vec<Sprite>) {
    let (tex, (w, h)) = sheet;
    let src = [0f32, 0f32, w as f32, h as f32];
    let origin7 = [w as f32 / 2f32, 10f32];
    let vector35 = [0.6f32, 0.8f32];
    let num154 = 0.5f32 + 0.05f32 * ((p.global_time % 1f32 * (std::f32::consts::PI * 2f32)) as f64).sin() as f32;
    let vector36 = [0f32, p.gfx_offset_y];
    let center = [p.position[0] + p.width as f32 / 2f32, p.position[1] + p.height as f32 / 2f32];
    let n = safe_normalize(p.velocity);
    let vector37 = [center[0] + n[0] * 2f32, center[1] + n[1] * 2f32];
    let mut color37 = clerp([255, 165, 0, 255], [255, 231, 69, 255], ping_pong(p.global_time % 3f32));
    color37[3] = 127;
    let num155 = 0f32;
    let rotation23 = (p.velocity[1] as f64).atan2(p.velocity[0] as f64) as f32 + std::f32::consts::PI / 2f32;
    let pos = [vector37[0] - p.screen[0] + vector36[0], vector37[1] - p.screen[1] + vector36[1]];
    // `vector35 * (1.5f + num155) * (0.8f + num154 * 0.1f)`: per component, left to right.
    let a = 1.5f32 + num155;
    let b1 = 0.8f32 + num154 * 0.1f32;
    out.push(sprite(tex, src, pos, cmul([255, 40, 0, 180], 0.75f32), rotation23, origin7, [vector35[0] * a * b1, vector35[1] * a * b1], false));
    out.push(sprite(tex, src, pos, color37, rotation23, origin7, [vector35[0] * a * num154, vector35[1] * a * num154], false));
}

/// `DrawProjDirect` for a projectile on the generic path. Returns the route: for anything but [`Route::Generic`] nothing is
/// drawn (its case is not ported, or [`Route::Waiting`]: a ported case's sheet is not loaded). [`NO_ENV`] for the cases.
pub fn draw(p: &ProjDraw, tex: TextureId, tex_size: (i32, i32), sheets: &Sheets, out: &mut Vec<Sprite>) -> Route {
    draw_env(p, tex, tex_size, sheets, &NO_ENV, out)
}

/// [`draw`] with what the per-type cases read ([`ProjEnv`]).
pub fn draw_env(p: &ProjDraw, tex: TextureId, tex_size: (i32, i32), sheets: &Sheets, env: &ProjEnv, out: &mut Vec<Sprite>) -> Route {
    let r = route(p);
    if r != Route::Generic && !crate::proj_draw_late::covers(p.proj_type) {
        return r;
    }
    // 28421-29746: the early special branches (7d5a), before the generic preamble.
    // 28767-28778 (7g4 s5): EmpressBladeDrawer's sprites (`DrawProj_EmpressBlade` with the hue of `num22`); vanilla returns after
    // them. The strip is built by the caller (`strip_drawers`), before these sprites.
    if p.proj_type == 946 {
        let hue = crate::proj_draw_methods::empress_hue(p);
        return match crate::proj_draw_methods::empress_blade(p, env, hue, out) {
            Ok(()) => Route::Generic,
            Err(()) => Route::Waiting,
        };
    }
    let pole_pos = match crate::proj_draw_early::draw(p, env, out) {
        crate::proj_draw_early::Early::Return(r) => return r,
        crate::proj_draw_early::Early::Continue { pole_pos } => pole_pos,
    };
    let (tex_w, _) = tex_size;
    let t = p.proj_type;
    // 30158-30166.
    let mut projectile_color = p.light;
    if p.uses_owner_light {
        projectile_color = p.owner_light;
    }
    if t == 14 {
        projectile_color = WHITE;
    }
    if t == 350 || t == 351 {
        projectile_color = crate::proj_draw_late::frost_light(p, env, projectile_color);
    }
    let (num151, num152, num153) = offsets(p, tex_w);
    let flip = flip_of(p);
    if p.ai_style == 1 && ai1_feature(p, 2) {
        if let Some(sheet) = sheets.extra91 {
            phoenix_sparkle(p, sheet, out);
        }
    }
    let ctx = crate::proj_draw_cases_a::Ctx { tex, tex_size, projectile_color, num151, num152, num153, flip, env, pole_pos };
    // 30646-30697: 221's trail (7d5b), then the draw goes on.
    if t == 221 {
        crate::proj_draw_early::trail_221(p, &ctx, out);
    }
    // 30699-31747: the afterimage and glow group and 672 (7d4); the final branch is their `else`.
    if let Some(r) = crate::proj_draw_afterimage::draw(p, &ctx, out) {
        return r;
    }
    match crate::proj_draw_late::draw(p, &ctx, out) {
        crate::proj_draw_cases_a::CaseResult::Drawn => return Route::Generic,
        crate::proj_draw_cases_a::CaseResult::Waiting => return Route::Waiting,
        crate::proj_draw_cases_a::CaseResult::NotHere => {}
    }
    // 31748-33039: the final branch's cases, part 1 (7d3a).
    match crate::proj_draw_cases_a::draw(p, &ctx, out) {
        crate::proj_draw_cases_a::CaseResult::Drawn => return Route::Generic,
        crate::proj_draw_cases_a::CaseResult::Waiting => return Route::Waiting,
        crate::proj_draw_cases_a::CaseResult::NotHere => {}
    }
    // 33040-34736: the final branch's cases, part 2 (7d3b).
    match crate::proj_draw_cases_b::draw(p, &ctx, out) {
        crate::proj_draw_cases_a::CaseResult::Drawn => return Route::Generic,
        crate::proj_draw_cases_a::CaseResult::Waiting => return Route::Waiting,
        crate::proj_draw_cases_a::CaseResult::NotHere => {}
    }
    // 34737-35770: the rest of the final branch, its shared draws included (7d3c).
    crate::proj_draw_cases_c::draw(p, &ctx, sheets, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(t: i32) -> ProjDraw<'static> {
        ProjDraw {
            proj_type: t,
            ai_style: 1,
            position: [6496f32, 4800f32],
            width: 10,
            height: 10,
            velocity: [3f32, -1.5f32],
            scale: 1f32,
            rotation: 0f32,
            sprite_direction: 1,
            direction: 1,
            gfx_offset_y: 0f32,
            alpha: 0,
            frame: 0,
            frame_counter: 0,
            ai: [0f32; 3],
            local_ai: [0f32; 3],
            glow_mask: -1,
            bobber: false,
            owner_hit_check: false,
            uses_owner_light: false,
            preview_dummy: false,
            preview_display_doll: false,
            owner_index: 0,
            who_am_i: 0,
            visual_index: 0,
            damage: 0,
            extra_updates: 0,
            light: [0, 0, 0, 255],
            owner_light: [0, 0, 0, 255],
            owner: ProjOwner::default(),
            trail: &[],
            screen: [6000f32, 4500f32],
            global_time: 45.5f32,
            time_left: 3600,
            mouse_text_color: 222,
            disco: [255, 0, 0],
            rand: None,
        }
    }

    /// Projectile 1 (the wooden arrow) from the `p1` record: `proj 1s0` and `proj 1sl` (alpha 100, white light).
    #[test]
    fn arrow_matches_the_sweep_record() {
        let mut out = Vec::new();
        assert_eq!(draw(&base(1), TextureId(1), (14, 32), &Sheets::default(), &mut out), Route::Generic);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].dst[..2], [503f32, 305f32]);
        assert_eq!(out[0].origin, [7f32, 5f32]);
        let p = ProjDraw { alpha: 100, light: [255; 4], rotation: -0.5, ..base(1) };
        assert_eq!(get_alpha(&p, p.light), [155, 155, 155, 155]);
    }

    #[test]
    fn per_type_cases_are_routed_out() {
        // 7d5a: the yoyo string is ported; since the user's decision on zero-extent sources (2026-12-08) 541 too.
        assert_eq!(route(&ProjDraw { ai_style: 99, ..base(534) }), Route::Generic);
        assert_eq!(route(&ProjDraw { ai_style: 99, ..base(541) }), Route::Generic);
        assert_eq!(route(&base(229)), Route::Generic);
        // 9 is drawn since 7d3a; 456 (33076, 7d3b) is still routed.
        assert_eq!(route(&base(9)), Route::Generic);
        assert!(matches!(route(&base(456)), Route::Case(_)));
    }

    /// `ownerHitCheck` under the owner's reversed gravity flips by the owner's facing (35567-35574): a drill (57) of an
    /// owner facing right is drawn flipped, facing left not.
    #[test]
    fn owner_hit_check_reads_the_owner() {
        let up = ProjOwner { grav_dir: -1.0, direction: 1, ..ProjOwner::default() };
        let p = ProjDraw { ai_style: 20, owner_hit_check: true, uses_owner_light: true, owner: up, ..base(57) };
        let mut out = Vec::new();
        assert_eq!(draw(&p, TextureId(1), (22, 22), &Sheets::default(), &mut out), Route::Generic);
        assert!(out[0].flip_x);
        let mut out = Vec::new();
        draw(&ProjDraw { owner: ProjOwner { direction: -1, ..up }, ..p }, TextureId(1), (22, 22), &Sheets::default(), &mut out);
        assert!(!out[0].flip_x);
    }

    /// 7d2b: the `GetAlpha` cases route through the generic path; only 350/351 stay away (601 and 602 since 2026-12-11).
    /// `PortalHelper.GetPortalColor` (client branch): hue `(0.5 + player * 0.16 + portal * 0.08) % 1`, alpha 66; 602 at 227.
    #[test]
    fn portal_colour_is_the_client_hue() {
        let hue = |h: f32| {
            let mut c = hsl_to_rgb(h, 1f32, 0.5f32);
            c[3] = 66;
            c
        };
        assert_eq!(portal_colour(0, 0), hue(0.5));
        assert_eq!(portal_colour(0, 1), hue(0.58));
        assert_eq!(portal_colour(2, 1), hue((0.5f32 + 2f32 * 0.16 + 0.08) % 1f32));
        let p = ProjDraw { ai_style: 0, ai: [0.0, 1.0, 0.0], ..base(602) };
        assert_eq!(get_alpha(&p, [0, 0, 0, 255])[3], 227);
    }

    #[test]
    fn get_alpha_cases_are_ported() {
        assert_eq!(route(&ProjDraw { ai_style: 42, ..base(226) }), Route::Generic);
        assert_eq!(route(&ProjDraw { ai_style: 58, ..base(351) }), Route::AlphaCase(80800));
        // 226 at mouseTextColor 222: 255 * (222 / 200 - 0.3) = 206.55 -> 206, + 50 -> 255 (capped).
        let p = ProjDraw { ai_style: 42, mouse_text_color: 222, ..base(226) };
        assert_eq!(get_alpha(&p, [10, 20, 30, 255]), [255, 255, 255, 200]);
        // 254 below 30 ticks left writes alpha = (int)(255 - 255 * 15/30) = 127, and the colour uses it.
        let p = ProjDraw { ai_style: 47, time_left: 15, ..base(254) };
        assert_eq!(get_alpha_with_alpha(&p, [255; 4]), ([128, 128, 128, 0], 127));
        // 1099 draws three `Main.rand.Next(255)` from the given stream.
        let rand = RefCell::new(UnifiedRandom::new(7));
        let mut probe = UnifiedRandom::new(7);
        let want = [probe.next_max(255) as u8, probe.next_max(255) as u8, probe.next_max(255) as u8, 200];
        assert_eq!(get_alpha(&ProjDraw { rand: Some(&rand), ..base(1099) }, [0; 4]), want);
        // A `DespawnItemIcon` type (24, the spiky ball) draws on.
        assert_eq!(route(&ProjDraw { ai_style: 14, ..base(24) }), Route::Generic);
    }

    /// 7d3a: the final branch's cases of 31748-33039 are drawn by `proj_draw_cases_a`, but 651, 632, 642 and the 439
    /// group's 460 and 600 stay routed; a case whose extra sheet is missing waits.
    #[test]
    fn final_branch_cases_part_1() {
        assert_eq!(route(&ProjDraw { ai_style: 5, ..base(12) }), Route::Generic);
        assert_eq!(route(&base(439)), Route::Generic);
        assert_eq!(route(&base(460)), Route::Case(32697));
        // 600 is drawn since 2026-12-11 (the portal glow in the client's colour).
        assert_eq!(route(&base(600)), Route::Generic);
        assert_eq!(route(&base(651)), Route::Case(32223));
        assert_eq!(route(&base(632)), Route::Case(32928));
        assert_eq!(route(&base(642)), Route::Case(32957));
        let mut out = Vec::new();
        // 713 draws nothing.
        assert_eq!(draw(&base(713), TextureId(1), (16, 16), &Sheets::default(), &mut out), Route::Generic);
        assert!(out.is_empty());
        // 12 needs `Extra_91`: without it, it waits; with it, three spinning sparks, two pulses and the star.
        assert_eq!(draw(&ProjDraw { ai_style: 5, ..base(12) }, TextureId(1), (22, 24), &Sheets::default(), &mut out), Route::Waiting);
        assert!(out.is_empty());
        let lookup = |name: &str| (name == "Images/Extra_91").then_some((TextureId(2_000_091), (34, 90)));
        let env = ProjEnv { sheet: &lookup, ..NO_ENV };
        assert_eq!(draw_env(&ProjDraw { ai_style: 5, ..base(12) }, TextureId(1), (22, 24), &Sheets::default(), &env, &mut out), Route::Generic);
        assert_eq!(out.len(), 6);
        assert_eq!(out[5].texture, TextureId(1));
        // 591 flips its NPC_139 sheet vertically when moving right.
        let lookup = |name: &str| (name == "Images/NPC_139").then_some((TextureId(3_000_139), (40, 40)));
        let env = ProjEnv { sheet: &lookup, ..NO_ENV };
        let mut out = Vec::new();
        assert_eq!(draw_env(&base(591), TextureId(1), (20, 20), &Sheets::default(), &env, &mut out), Route::Generic);
        assert!(out[0].flip_y && !out[0].flip_x);
    }

    /// 7d3b: the cases of 33040-34736 are drawn by `proj_draw_cases_b` but 537, 456, 656/657 and 33808's 535, 644, 764,
    /// 856, 857, 908 (764, 856, 857 since 7d6); 1094 waits for its bubble and second sheet.
    #[test]
    fn final_branch_cases_part_2() {
        assert_eq!(route(&ProjDraw { ai_style: 26, ..base(1094) }), Route::Generic);
        assert_eq!(route(&ProjDraw { ai_style: 14, ..base(1089) }), Route::Generic);
        assert_eq!(route(&base(537)), Route::Case(33040));
        assert_eq!(route(&base(656)), Route::Case(33138));
        for t in [535, 644, 908] {
            assert_eq!(route(&base(t)), Route::Case(33808), "type {t}");
        }
        let mut out = Vec::new();
        assert_eq!(draw(&ProjDraw { ai_style: 14, ..base(1089) }, TextureId(1), (22, 6), &Sheets::default(), &mut out), Route::Waiting);
        // 443 draws twice with no extra sheet.
        assert_eq!(draw(&ProjDraw { ai_style: 77, ..base(443) }, TextureId(1), (38, 152), &Sheets::default(), &mut out), Route::Generic);
        assert_eq!(out.len(), 2);
    }

    /// 7d3c: the rest of the final branch (34737-35770) is drawn by `proj_draw_cases_c` but 466, 580, 1093, 1112,
    /// 1118, 966 and the bobbers (1025 and 1101/1102 since 2026-12-11); a spear (aiStyle 19) draws through `DrawProj_Spear`.
    /// 445 (34817, the laser drill) is drawn since L3 part D.
    #[test]
    fn final_branch_cases_part_3() {
        for (t, a, line) in [(466, 88, 34737), (580, 88, 34779), (1093, 67, 34903), (966, 53, 35153)] {
            assert_eq!(route(&ProjDraw { ai_style: a, ..base(t) }), Route::Case(line), "type {t}");
        }
        assert_eq!(route(&ProjDraw { ai_style: 75, ..base(445) }), Route::Generic);
        // 1025 (35084) and 1101/1102 (35621) are drawn since 2026-12-11 (the snapshot's `miscCounter` of the local slot).
        for t in [1025, 1101, 1102] {
            assert_eq!(route(&ProjDraw { ai_style: if t == 1025 { 197 } else { 3 }, ..base(t) }), Route::Generic, "type {t}");
        }
        // The bobber block is drawn since 7d5a (with the fishing line's `polePosX/Y`).
        assert_eq!(route(&ProjDraw { ai_style: 61, bobber: true, ..base(360) }), Route::Generic);
        for (t, a) in [(398, 26), (385, 65), (111, 26), (47, 19), (301, 3), (312, 1), (604, 115)] {
            assert_eq!(route(&ProjDraw { ai_style: a, ..base(t) }), Route::Generic, "type {t}");
        }
        // 47 (a spear without an extension box): one body draw, flipped by the owner's facing, origin at the sheet's width.
        let mut out = Vec::new();
        assert_eq!(draw(&ProjDraw { ai_style: 19, ..base(47) }, TextureId(1), (40, 40), &Sheets::default(), &mut out), Route::Generic);
        assert_eq!(out.len(), 1);
        assert!(out[0].flip_x);
        assert_eq!(out[0].origin, [40f32, 0f32]);
        // 326 draws its body and four `TileFrameSeed` copies.
        let mut out = Vec::new();
        assert_eq!(draw(&ProjDraw { ai_style: 14, ..base(326) }, TextureId(1), (14, 14), &Sheets::default(), &mut out), Route::Generic);
        assert_eq!(out.len(), 5);
    }
}
