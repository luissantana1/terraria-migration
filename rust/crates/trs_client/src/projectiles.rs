//! Projectile drawing in the native client (plan 69, 7d1; owner and trail since 7d2). Behind `TRS_PROJ=1`.
//!
//! The source is the projectile rows of the snapshot dump named by `TRS_SNAPSHOT_DUMP` (one held tick, as the NPC layer).
//! A row is drawn by `trs_present::proj_draw::draw` when its type is in [`PORTED_DRAW`] (generated from the projectile sweep,
//! `tools/gen-proj-ported-draw.py`: the types whose draw equals vanilla's in the sweep); every other row keeps the entity
//! stand-in box ([`Projs::stand_in_views`]).
//!
//! What the snapshot (version 10) gives a projectile row: type, previous and current position, velocity, size, direction,
//! spriteDirection, rotation, frame, `ai[0..3]`, alpha, scale, `timeLeft` (as `life`), `frameCounter`, `localAI[0..3]`,
//! `gfxOffY`, `hide`, and (version 10) the instance's `aiStyle`, `glowMask`, `bobber`, `ownerHitCheck`, `usesOwnerLight`,
//! the preview flags, `owner`, `IndexForVisuals`, `damage`, `extraUpdates`; the trail side table gives the trail of the
//! types whose draw reads it, and the player side table the owner's state ([`owner_of`]). The owner of a row whose
//! `owner` slot has no player row (255, the world's projectiles) is a fresh `Player` ([`ProjOwner::default`]), as
//! vanilla's `Main.player[255]` is. `Main.GlobalTimeWrappedHourly` (the `PhoenixQuivered` sparkle): the dump's world clock,
//! held. The light is `Lighting.GetColor` at the centre (and, for `usesOwnerLight`, at the owner's `MountedCenter`) from the
//! presented light map (white when unlit), as the NPC layer reads it. The owner's state is the tick's, not interpolated
//! (the projectile is drawn interpolated, the 2026-12-06 decision).
//!
//! `GetAlpha` (ported in full, 7d2b) reads three client clocks: `Main.mouseTextColor` (226, 227) from the layer's own
//! [`MouseTextPulse`] (vanilla's `DoUpdate_AnimateCursorColors`, one step per tick from the client's start, as the NPC
//! layer's: the 2026-12-08 decision), `Main.DiscoR/G/B` (1089) from the world view's `anim.disco` (what the dust layer
//! reads), and the draw-time `Main.rand` (1099) from the layer's own draw stream ([`DRAW_SEED`]; `VALIDATION_RULES.md`).
//! The `DespawnItemIcon` types draw on (their despawn interaction, the cursor icon and right-click, is the client's input,
//! not this layer).
//!
//! The final branch's cases of 7d3a (`trs_present::proj_draw_cases_a`) read more ([`ProjEnv`]): their extra sheets
//! (`textures_of`, requested with the row's own), `Lighting.GetColor` at other tiles (754, 586) from the same light map,
//! the screen size (the drawable's pixels), `Main.timeForVisualEffects` (the dump's clock, held, as the NPC layer's), the
//! world's `Main.tenthAnniversaryWorld` (from the world file's header) and the row's `frameCounter` (687). A row whose
//! extra sheet is not loaded yet waits (counted as waiting).
//!
//! The cases of 7d3b (`trs_present::proj_draw_cases_b`) add their sheets (`textures_of_b`), the layer's own
//! `Main.TileFrameSeed` (1094/1113, stepped once per drawn frame as `Main.DoDraw` steps it), the draw-time `Main.rand`
//! (896, 623; the same draw stream as 1099), `Main.gamePaused` false and `Main.CurrentDrawnEntityShader` 0 (no dye
//! shaders before 7g).
//!
//! The cases of 7d3c (`trs_present::proj_draw_cases_c`, the rest of the final branch) add their sheets (`textures_of_c`),
//! the owner's `active` (true for a player-table row; 595), the same `TileFrameSeed` (312, 326-328) and the money
//! trough's interaction result 0 (525/960: the client has no cursor UI yet).
//!
//! The afterimage and glow group of 7d4 (`trs_present::proj_draw_afterimage`, 30699-31747 and 672) adds its sheets
//! (`textures_of_d`) and the dump's `Main.dayTime` / `Main.time` (held) for the Empress projectiles' enraged colour
//! (`NPC.ShouldEmpressBeEnraged()` taken as `Main.dayTime`: the snapshot has no remix flag). The golf balls' aiming
//! block and outline (the local player holding a club) wait for the client's input UI.
//!
//! The early branches of 7d5a (`trs_present::proj_draw_early`, 28421-29746: the hook chains, ropes and the 29591 list) add
//! their sheets (`textures_of_e`) and the `Lighting.AddLight` calls 332's and 488's chains make inside the draw: collected
//! per frame and handed to the light engine ([`Projs::take_lights`]) before its next frame. 383's draw writes
//! `localAI[1..2]` (a running average of the velocity the next frame's draw reads): the layer keeps a copy per slot,
//! seeded from the snapshot row when the projectile appears (the user's decision of 2026-12-08, `VALIDATION_RULES.md`).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use terraria_rs::sim::snapshot::{
    player_of, trail_of_kind, EntitySnap, PlayerSnap, TrailPoint, TrailRow, PLAYER_SNAP_DISPLAY_DOLL, PLAYER_SNAP_HELD_FISHING_POLE,
    PLAYER_SNAP_HELD_KITE, PLAYER_SNAP_HELD_RANGED, PLAYER_SNAP_HELD_YOYO, PLAYER_SNAP_PETTING, PLAYER_SNAP_SET_VORTEX,
    PLAYER_SNAP_SHROOMITE_STEALTH, PLAYER_SNAP_SITTING, PLAYER_SNAP_SLEEPING, PLAYER_SNAP_SLOW_MAGIC_USE, PLAYER_SNAP_WET, SNAP_PLAYER,
    SNAP_PROJECTILE, SNAP_STATUS_DEAD, SNAP_STATUS_PROJ_BOBBER, SNAP_STATUS_PROJ_OWNER_HIT_CHECK, SNAP_STATUS_PROJ_PREVIEW_DISPLAY_DOLL,
    SNAP_STATUS_PROJ_PREVIEW_DUMMY, SNAP_STATUS_PROJ_USES_OWNER_LIGHT,
};
use terraria_rs::item::modded;
use trs_present::dust::DustWorld;
use trs_present::entity::EntityView;
use trs_present::interp;
use trs_present::npc_draw_boss::MouseTextPulse;
use trs_present::proj_draw::{draw_env, ProjDraw, ProjEnv, ProjOwner, ProjTrailPoint, Route, Sheets};
use trs_present::npc_draw_boss::TileFrameSeed;
use trs_present::proj_draw_cases_a::textures_of;
use trs_present::proj_draw_cases_b::textures_of as textures_of_b;
use trs_present::proj_draw_cases_c::textures_of as textures_of_c;
use trs_present::proj_draw_afterimage::textures_of as textures_of_d;
use trs_present::proj_draw_early::{textures_of as textures_of_e, writes_draw_local_ai};
use trs_present::proj_trail_readers::is_trail_reader;
use trs_render::{Blend, MiscCull, MiscDraw, MiscImageId, MiscS0, MiscSampler, MiscVertex, Renderer, ShaderId, Sprite, TextureId};
use trs_present::strip_drawers::{normalized_view_matrix, strip_draw, strip_images, strip_misc, StripState, STRIP_TYPES};
use trs_world::rng::UnifiedRandom;

use crate::content::Content;
use crate::effects::{zoomed, Effects};
use crate::entities::view_of;
use crate::looks::Looks;
use crate::native_world::NativeWorld;
use crate::proj_ported_draw::{is_ported, PORTED_DRAW};
use crate::world_view::WorldView;

/// The seed of the layer's draw-time `Main.rand` stream (`GetAlpha` of 1099).
pub const DRAW_SEED: i32 = 5;

const TICKS_PER_SECOND: f64 = 60.0;
const MAX_TICKS_PER_FRAME: u32 = 8;

/// The draws that hold in the sweep's stead since plan 80 (V-3): the new ones, and those only the sweep could not compare.
const SINCE_V3: [i32; 9] = [23, 445, 600, 601, 602, 974, 995, 1025, 1101];

/// Where in the picture a projectile is drawn (`Projectile.drawLayer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    BehindTiles,
    BehindNpcs,
    /// Behind the other projectiles.
    Behind,
    Usual,
    OverPlayers,
    OverWires,
    /// This one, which a player holds (layers 7 and 8): drawn from inside the player's draw.
    Held(i32),
}

/// Whether the layer draws a row of this type: its draw is ported (the owner and the trail come from the snapshot).
pub fn drawable(t: i32) -> bool {
    modded::is_projectile(t) || is_ported(t) || trs_present::proj_draw_late::covers(t) || t == 1102 || SINCE_V3.contains(&t)
}

/// A mod's projectile without a picture is drawn as the one it is like; one with a picture has its own frames and nothing laid over it.
fn of_mod(mut r: EntitySnap) -> EntitySnap {
    if let Some(m) = Some(r.type_).filter(|t| modded::is_projectile(*t)).and_then(modded::projectile) {
        if m.image.is_empty() {
            r.type_ = m.like;
        } else {
            r.glow_mask = -1;
            r.frame = r.frame.rem_euclid(m.frames.max(1));
        }
    }
    r
}

/// The owner state of slot `slot` from the snapshot's player row and player side-table row; a fresh `Player`
/// ([`ProjOwner::default`]) when the slot has no player row (255, or an inactive player).
pub fn owner_of(players: &[EntitySnap], table: &[PlayerSnap], slot: i32) -> ProjOwner {
    let (Some(r), Some(t)) = (players.iter().find(|r| r.kind == SNAP_PLAYER && r.index == slot), player_of(table, slot)) else {
        return ProjOwner { index: slot, ..ProjOwner::default() };
    };
    let flags = t.flags;
    let on = |bit: u32| flags & bit != 0;
    let owned = t.owned_counts;
    ProjOwner {
        index: slot,
        active: true,
        position: [r.x, r.y],
        width: r.width,
        height: r.height,
        velocity: [r.velocity_x, r.velocity_y],
        direction: i32::from(r.direction),
        grav_dir: t.grav_dir,
        dead: r.status & SNAP_STATUS_DEAD != 0,
        mounted_center: t.mounted_center,
        gfx_off_y: t.gfx_off_y,
        full_rotation: t.full_rotation,
        mount_type: t.mount_type,
        mount_player_offset: t.mount_player_offset,
        arm_position: t.arm_position,
        sleeping: on(PLAYER_SNAP_SLEEPING),
        sleep_offset: t.sleep_offset,
        sitting: on(PLAYER_SNAP_SITTING),
        sit_offset: t.sit_offset,
        sit_seat: t.sit_seat,
        body_frame: [r.frame, i32::from(t.body_frame_width), i32::from(t.body_frame_height)],
        item_animation: t.item_animation,
        item_animation_max: t.item_animation_max,
        held_type: r.held_type,
        held_item_scale: t.held_item_scale,
        held_hold_style: t.held_hold_style,
        held_use_style: t.held_use_style,
        held_use_animation: t.held_use_animation,
        held_ranged: on(PLAYER_SNAP_HELD_RANGED),
        held_fishing_pole: on(PLAYER_SNAP_HELD_FISHING_POLE),
        held_yoyo: on(PLAYER_SNAP_HELD_YOYO),
        held_kite: on(PLAYER_SNAP_HELD_KITE),
        shirt_color: t.shirt_color,
        under_shirt_color: t.under_shirt_color,
        head: t.head,
        body: t.body,
        string_color: t.string_color,
        stealth: t.stealth,
        shroomite_stealth: on(PLAYER_SNAP_SHROOMITE_STEALTH),
        set_vortex: on(PLAYER_SNAP_SET_VORTEX),
        ghost_fade: t.ghost_fade,
        melee_speed: t.melee_speed,
        whip_range_multiplier: t.whip_range_multiplier,
        max_minions: t.max_minions,
        petting: on(PLAYER_SNAP_PETTING).then_some(t.petting_proj),
        owned_722: i32::from(owned[0]),
        owned_970: i32::from(owned[1]),
        c_pet: t.c_pet,
        c_minion: t.c_minion,
        c_grapple: t.c_grapple,
        c_light: t.c_light,
        wet: on(PLAYER_SNAP_WET),
        slow_magic_use: on(PLAYER_SNAP_SLOW_MAGIC_USE),
        display_doll: on(PLAYER_SNAP_DISPLAY_DOLL),
        name_id: t.name_id,
        misc_counter: t.misc_counter,
    }
}

/// The trail of projectile slot `slot` from the trail side table, as the draw reads it (empty when the slot has no row).
pub fn trail_for(rows: &[TrailRow], points: &[TrailPoint], slot: i32) -> Vec<ProjTrailPoint> {
    trail_of_kind(rows, points, SNAP_PROJECTILE, slot)
        .unwrap_or(&[])
        .iter()
        .map(|p| ProjTrailPoint { pos: [p.x, p.y], rot: p.rot, sprite_direction: i32::from(p.dir) })
        .collect()
}

/// The counts of a frame or of the run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub drawn: u32,
    pub waiting: u32,
    pub hidden: u32,
    pub stand_in: u32,
    /// Vertex strips handed to the renderer (7g4 s4), and strips skipped because an `Extra_N` image was not loaded.
    pub strips: u32,
    pub strips_waiting: u32,
}

/// One vertex strip of the frame, owning its vertices, to be lent to the renderer as a [`MiscDraw`] (plan 69, 7g4 s4).
pub struct MiscOwned {
    pass: ShaderId,
    vertices: Vec<MiscVertex>,
    indices: Vec<u16>,
    registers: [[f32; 4]; 16],
    matrix: [[f32; 4]; 4],
    images: [Option<MiscImageId>; 3],
    after_sprites: usize,
    /// `LinearWrap` (the default), `LinearClamp` (plan 69, L4: 995's `MaskedFade` pans past the texture's edge) or the batch's
    /// `PointClamp` (a pass without `UseImage0` leaves sampler 0 as it is).
    sampler: MiscSampler,
}

impl MiscOwned {
    /// A strip with its pictures; `view` is (zoom, width, height).
    pub fn strip(d: &trs_present::strip_drawers::StripDraw, time: f32, images: &[Option<(MiscImageId, (i32, i32))>; 3], view: [f32; 3], after_sprites: usize) -> Option<Self> {
        let size = |k: usize| images[k].map_or((0, 0), |i| i.1);
        let m = strip_misc(d, time, [size(0), size(1)]).ok()?;
        Some(MiscOwned {
            pass: ShaderId::misc(m.pass as u16),
            vertices: m.vertices,
            indices: m.indices,
            registers: m.registers,
            matrix: trs_present::misc_draw::matrix_columns(normalized_view_matrix(view[1], view[2], view[0])),
            images: images.map(|i| i.map(|i| i.0)),
            after_sprites,
            sampler: MiscSampler::LinearWrap,
        })
    }
}

/// The key of the Titanium Storm's sheet among the images `Images/Extra_N`.
const SHARDS: u16 = u16::MAX;

/// The misc quad of a sprite drawn with the misc pass `pass_name` (plan 69, L4: 995's `MaskedFade`, part 4: the lunar pillars'
/// `ForceField`): the sprite's destination rectangle, its source rectangle as uv, `uShaderSpecificData` from `params[0..4]`,
/// `uColor` from `params[4..7]` (a zero colour keeps the pass default, (1, 1, 1): the `MaskedFade` sprite carries none), the
/// images as samplers 0 and 1 (their sizes as `uImageSize0/1`). `None` when the sprite is not drawn with that pass.
pub fn misc_quad(s: &Sprite, pass_name: &str, images: &[(MiscImageId, (i32, i32))], view: [f32; 3], after_sprites: usize, clamp: bool) -> Option<MiscOwned> {
    let pass = trs_present::misc_draw::misc_pass_index(pass_name)?;
    if s.shader != ShaderId::misc(pass as u16) {
        return None;
    }
    let &(img0, size0) = images.first()?;
    let (img1, size1) = images.get(1).map_or((None, (0, 0)), |&(i, sz)| (Some(i), sz));
    let (src, dst) = (s.src, s.dst);
    let (tw, th) = (size0.0 as f32, size0.1 as f32);
    // vanilla's uDrawPosition is the DrawData position: the destination's top left plus the origin scaled.
    let scale = [dst[2] / src[2], dst[3] / src[3]];
    let colour_uniform = [s.params[4], s.params[5], s.params[6]];
    let params = trs_present::misc_draw::MiscParams {
        shader_specific_data: [s.params[0], s.params[1], s.params[2], s.params[3]],
        color: if colour_uniform == [0.0; 3] { [1.0; 3] } else { colour_uniform },
        source_rect: src,
        draw_position: [dst[0] + s.origin[0] * scale[0], dst[1] + s.origin[1] * scale[1]],
        image_size0: [tw, th],
        image_size1: [size1.0 as f32, size1.1 as f32],
        ..Default::default()
    };
    let registers = trs_present::misc_draw::misc_registers(pass, &params).ok()?;
    let corners = [(0f32, 0f32), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)];
    let colour = s.color.map(|c| (c * 255.0).round() as u8);
    let vertices = corners
        .iter()
        .map(|&(cx, cy)| trs_render::MiscVertex {
            position: [dst[0] + cx * dst[2], dst[1] + cy * dst[3], 0.0],
            color: colour,
            uv: [(src[0] + cx * src[2]) / tw, (src[1] + cy * src[3]) / th, 0.0],
        })
        .collect();
    Some(MiscOwned {
        pass: ShaderId::misc(pass as u16),
        vertices,
        indices: vec![0, 1, 2, 2, 1, 3],
        registers,
        matrix: trs_present::misc_draw::matrix_columns(trs_present::strip_drawers::normalized_view_matrix(view[1], view[2], view[0])),
        images: [Some(img0), img1, None],
        after_sprites,
        sampler: if clamp { MiscSampler::LinearClamp } else { MiscSampler::LinearWrap },
    })
}

/// A round shield that fills the sprite's place (a picture of a mod with `flip` 4): the noise of the lunar pillars' `ForceField` in the sprite's color.
/// The pass draws its ball 1 / 1.4 of the quad high and 1 / 2.1 wide. The sprite is in the window's own pixels already.
pub fn shield_quad(s: &Sprite, perlin: (MiscImageId, (i32, i32)), time: f32, window: [f32; 2], after_sprites: usize) -> Option<MiscOwned> {
    let pass = trs_present::misc_draw::misc_pass_index("ForceField")?;
    let (d, size) = (s.dst, [s.dst[2] * 2.1, s.dst[3] * 1.4]);
    let part = [0.0, 0.0, 600.0, 600.0];
    let ball = Sprite { shader: ShaderId::misc(pass as u16), rot: 0.0, ..Sprite::plain(s.texture, part, [d[0] + (d[2] - size[0]) / 2.0, d[1] + (d[3] - size[1]) / 2.0, size[0], size[1]], s.color) };
    let mut q = misc_quad(&ball, "ForceField", &[perlin], [1.0, window[0], window[1]], after_sprites, false)?;
    let params = trs_present::misc_draw::MiscParams { time, color: [1.0; 3], source_rect: part, image_size0: [perlin.1 .0 as f32, perlin.1 .1 as f32], ..Default::default() };
    q.registers = trs_present::misc_draw::misc_registers(pass, &params).ok()?;
    Some(q)
}

/// A sprite through the pass `name`, whose picture vanilla makes on a sheet of its own first (`PlayerRainbowWings`, `QueenSlimeMount`): the whole sheet is
/// the pass's picture, and the sprite takes its part.
pub fn sheet_quad(s: &Sprite, name: &str, images: [Option<(MiscImageId, (i32, i32))>; 3], time: f32, view: [f32; 3], after_sprites: usize) -> Option<MiscOwned> {
    let mut q = rainbow_slime_quad(s, images[0]?, time, view, after_sprites)?;
    let pass = trs_present::misc_draw::misc_pass_index(name)?;
    let size = |k: usize| images[k].map_or([0.0; 2], |(_, (w, h))| [w as f32, h as f32]);
    let params = trs_present::misc_draw::MiscParams { time, image_size0: size(0), image_size1: size(1), ..Default::default() };
    (q.pass, q.registers) = (ShaderId::misc(pass as u16), trs_present::misc_draw::misc_registers(pass, &params).ok()?);
    (q.images, q.sampler) = (images.map(|i| i.map(|i| i.0)), MiscSampler::LinearWrap);
    Some(q)
}

/// A still picture through `MaskedFade` (`SpriteSegment.MaskedFadeEffect` without frames or panning): `images` are the picture and the mask that
/// takes its edges away.
pub fn masked_quad(s: &Sprite, images: [(MiscImageId, (i32, i32)); 2], view: [f32; 3], after_sprites: usize) -> Option<MiscOwned> {
    let mut q = rainbow_slime_quad(s, images[0], 0.0, view, after_sprites)?;
    let pass = trs_present::misc_draw::misc_pass_index("MaskedFade")?;
    let size = |k: usize| [images[k].1 .0 as f32, images[k].1 .1 as f32];
    let params = trs_present::misc_draw::MiscParams { shader_specific_data: [1.0, 0.0, 0.0, 0.0], source_rect: s.src, draw_position: [s.dst[0], s.dst[1]], image_size0: size(0), image_size1: size(1), ..Default::default() };
    (q.pass, q.registers) = (ShaderId::misc(pass as u16), trs_present::misc_draw::misc_registers(pass, &params).ok()?);
    (q.images, q.sampler) = ([Some(images[0].0), Some(images[1].0), None], MiscSampler::LinearClamp);
    Some(q)
}

/// The misc quad of a `SpriteBatch` sprite drawn with the `RainbowTownSlime` pass (Main.cs 25778-25798: the bodies of 676 and 681): the
/// sprite's own geometry (`dst` is where the origin lands; rotation and mirroring as the sprite pipeline applies them), its texture as
/// image 0, and the batch's `PointClamp`. `time` is `Main.GlobalTimeWrappedHourly`.
pub fn rainbow_slime_quad(s: &Sprite, image: (MiscImageId, (i32, i32)), time: f32, view: [f32; 3], after_sprites: usize) -> Option<MiscOwned> {
    let pass = trs_present::misc_draw::misc_pass_index("RainbowTownSlime")?;
    let (img, size) = image;
    let (src, dst) = (s.src, s.dst);
    let (tw, th) = (size.0 as f32, size.1 as f32);
    let scale = [dst[2] / src[2], dst[3] / src[3]];
    let params = trs_present::misc_draw::MiscParams { time, source_rect: src, draw_position: [dst[0], dst[1]], image_size0: [tw, th], ..Default::default() };
    let registers = trs_present::misc_draw::misc_registers(pass, &params).ok()?;
    let (sin, cos) = s.rot.sin_cos();
    let colour = s.color.map(|c| (c * 255.0).round() as u8);
    let vertices = [(0f32, 0f32), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
        .iter()
        .map(|&(cx, cy)| {
            let (x, y) = (cx * dst[2] - s.origin[0] * scale[0], cy * dst[3] - s.origin[1] * scale[1]);
            let (u, v) = (if s.flip_x { 1.0 - cx } else { cx }, if s.flip_y { 1.0 - cy } else { cy });
            trs_render::MiscVertex {
                position: [dst[0] + x * cos - y * sin, dst[1] + x * sin + y * cos, 0.0],
                color: colour,
                uv: [(src[0] + u * src[2]) / tw, (src[1] + v * src[3]) / th, 0.0],
            }
        })
        .collect();
    Some(MiscOwned {
        pass: ShaderId::misc(pass as u16),
        vertices,
        indices: vec![0, 1, 2, 2, 1, 3],
        registers,
        matrix: trs_present::misc_draw::matrix_columns(trs_present::strip_drawers::normalized_view_matrix(view[1], view[2], view[0])),
        images: [Some(img), None, None],
        after_sprites,
        sampler: MiscSampler::PointClamp,
    })
}

impl MiscOwned {
    /// `n` sprites came into the list at `at`.
    pub fn make_room(&mut self, at: usize, n: usize) {
        if self.after_sprites > at {
            self.after_sprites += n;
        }
    }

    /// Drawn into a list that is put at `by` in the whole picture.
    pub fn shift(&mut self, by: usize) {
        self.after_sprites += by;
    }

    /// The draw: `UseImage0..2` bound as samplers 0-2 (`LinearWrap`, the default), alpha blend and `CullCounterClockwise` (the
    /// batch's `Main.Rasterizer` for the upright view; the gravity-flipped view is a local-player value the client does not have).
    pub fn draw(&self) -> MiscDraw<'_> {
        MiscDraw {
            pass: self.pass,
            vertices: &self.vertices,
            indices: &self.indices,
            registers: self.registers,
            matrix: self.matrix,
            s0: self.images[0].map_or(MiscS0::White, MiscS0::Image),
            s1: self.images[1],
            s2: self.images[2],
            sampler: self.sampler,
            blend: Blend::Alpha,
            cull: MiscCull::CounterClockwise,
            after_sprites: self.after_sprites,
        }
    }
}

pub struct Projs {
    rows: Vec<EntitySnap>,
    /// The snapshot's player rows and player side table (the owners), and its trail side table.
    players: Vec<EntitySnap>,
    player_table: Vec<PlayerSnap>,
    /// The client's `my_player` slot (the local player's row; `NativeWorld::my_player`, 0 until the client sets another).
    local_slot: i32,
    trail_rows: Vec<TrailRow>,
    trail_points: Vec<TrailPoint>,
    tex: BTreeMap<String, (TextureId, (i32, i32))>,
    global_time: f32,
    /// `Main.timeForVisualEffects` (the dump's clock, held).
    time_for_visual_effects: f64,
    /// `Main.mouseTextColor` (the client's own pulse) and the tick accumulator that steps it.
    mouse_text: MouseTextPulse,
    accumulator: f64,
    /// The draw-time `Main.rand`.
    draw_rand: RefCell<UnifiedRandom>,
    /// The layer's own `Main.TileFrameSeed` (1094/1113), stepped as `Main.DoDraw` steps it, from the same start as the
    /// NPC layer's (`VALIDATION_RULES.md`, the 2026-12-08 row on `TileFrameSeed`).
    tile_frame_seed: TileFrameSeed,
    /// Slots a mod draws itself.
    pub without: Vec<i32>,
    /// `Main.dayTime` and `Main.time` (the dump's world part, held; 7d4: the Empress projectiles' enraged colour).
    day_time: bool,
    world_time: f64,
    /// `Lighting.AddLight` calls made by the draws (7d5a), for the light engine's next frame ([`Projs::take_lights`]).
    light_calls: RefCell<Vec<(i32, i32, [f32; 3])>>,
    /// The client's copy of `localAI[1..2]` that 383's draw writes (7d5a follow-up, the user's decision of 2026-12-08),
    /// per slot with the type it belongs to: seeded from the snapshot row when the slot's projectile appears (a new slot
    /// or another type; a spawn that keeps the type cannot be seen in one held tick, as the NPC layer's frame state).
    draw_local_ai: BTreeMap<i32, (i32, Cell<[f32; 2]>)>,
    /// See [`Projs::tie`].
    tied: BTreeMap<i32, ([f32; 2], f32)>,
    /// The `Images/Extra_N` of the strips (by N), once loaded, with their sizes (`uImageSize0/1`).
    misc_images: BTreeMap<u16, (MiscImageId, (i32, i32))>,
    /// The frame's strips ([`Projs::take_misc`]).
    misc: Vec<MiscOwned>,
    /// The NPCs' middles and `gfxOffY` ([`Projs::feed_npcs`]).
    npcs: BTreeMap<i32, ([f32; 2], f32)>,
    pub frame: Counts,
    pub total: Counts,
}

/// `ProjectileKey.TryGetActive`: the row of one of `types` with this key.
fn keyed(rows: &[EntitySnap], looks: Option<&Looks>, types: &[i32], key: u32) -> Option<usize> {
    let looks = looks?;
    rows.iter().position(|r| types.contains(&{ r.type_ }) && looks.projectiles.get(&{ r.index }).is_some_and(|p| p.1 == key))
}

/// `WorldGen.SolidTile3`.
fn solid3(w: &trs_world::World, x: i32, y: i32) -> bool {
    use trs_world::tables::main::{TILE_SOLID, TILE_SOLID_TOP};
    if x < 1 || y < 1 || x >= w.width as i32 - 1 || y >= w.height as i32 - 1 {
        return false;
    }
    let t = w.tile(x, y);
    t.active() && !t.in_active() && TILE_SOLID.has(t.tile_type as u32) && !TILE_SOLID_TOP.has(t.tile_type as u32)
}

impl Projs {
    /// The layer when `TRS_PROJ=1`, else `None`.
    pub fn from_env() -> Option<Self> {
        if !crate::switches::layer_on("TRS_PROJ", &["1"]) {
            return None;
        }
        let snap = crate::entities::source_snapshot();
        let rows: Vec<EntitySnap> = snap.entities.iter().filter(|r| r.kind == SNAP_PROJECTILE).copied().collect();
        let n = rows.iter().filter(|r| drawable(r.type_)).count();
        eprintln!("[client] projectiles on (TRS_PROJ=1): {} rows, {} drawable ({} ported types)", rows.len(), n, PORTED_DRAW.len());
        let players: Vec<EntitySnap> = snap.entities.iter().filter(|r| r.kind == SNAP_PLAYER).copied().collect();
        let global_time = if snap.has_clocks { snap.world.global_time_wrapped_hourly } else { 0.0 };
        let mut layer = Self::new(rows, global_time).with_owners(players, snap.players).with_trails(snap.trail_rows, snap.trail_points);
        if snap.has_clocks {
            layer.time_for_visual_effects = snap.world.time_for_visual_effects;
        }
        layer.day_time = snap.world.day_time != 0;
        layer.world_time = snap.world.time;
        Some(layer)
    }

    pub fn new(rows: Vec<EntitySnap>, global_time: f32) -> Self {
        Self {
            rows,
            players: Vec::new(),
            local_slot: 0,
            player_table: Vec::new(),
            trail_rows: Vec::new(),
            trail_points: Vec::new(),
            tex: BTreeMap::new(),
            global_time,
            time_for_visual_effects: 0.0,
            mouse_text: MouseTextPulse::default(),
            accumulator: 0.0,
            draw_rand: RefCell::new(UnifiedRandom::new(DRAW_SEED)),
            tile_frame_seed: TileFrameSeed::default(),
            without: vec![],
            day_time: true,
            world_time: 13500.0,
            light_calls: RefCell::new(Vec::new()),
            draw_local_ai: BTreeMap::new(),
            tied: BTreeMap::new(),
            misc_images: BTreeMap::new(),
            misc: Vec::new(),
            npcs: BTreeMap::new(),
            frame: Counts::default(),
            total: Counts::default(),
        }
    }

    /// Steps the client clocks the draw reads (`Main.mouseTextColor`) for the ticks due for `elapsed`.
    pub fn advance(&mut self, elapsed: Duration) {
        self.accumulator += elapsed.as_secs_f64();
        let due = ((self.accumulator * TICKS_PER_SECOND).floor() as u32).min(MAX_TICKS_PER_FRAME);
        self.accumulator -= f64::from(due) / TICKS_PER_SECOND;
        if self.accumulator > 1.0 {
            self.accumulator = 0.0;
        }
        for _ in 0..due {
            self.mouse_text.update();
        }
    }

    /// The owners: the snapshot's player rows and player side table.
    pub fn with_owners(mut self, players: Vec<EntitySnap>, table: Vec<PlayerSnap>) -> Self {
        self.players = players;
        self.player_table = table;
        self
    }

    /// The trail side table (only its projectile rows are read).
    pub fn with_trails(mut self, rows: Vec<TrailRow>, points: Vec<TrailPoint>) -> Self {
        self.trail_rows = rows;
        self.trail_points = points;
        self
    }

    pub fn has_rows(&self) -> bool {
        !self.rows.is_empty()
    }

    /// The number of projectile rows the layer holds (plan 72, 10a.2: the real-host check counts them against the snapshot).
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// The number of player rows the layer holds (its owners' side table).
    pub fn player_row_count(&self) -> usize {
        self.players.len()
    }

    /// Plan 72, 10a.1: the linked client's per-tick feed. Replaces the snapshot's projectile and player rows, the owners,
    /// the trails and the world clocks with `snap`'s (as [`Projs::from_env`] reads them), keeping the layer's state.
    pub fn feed_snapshot(&mut self, snap: &terraria_rs::sim::snapshot::Snapshot) {
        self.rows = snap.entities.iter().filter(|r| r.kind == SNAP_PROJECTILE).copied().map(of_mod).collect();
        self.players = snap.entities.iter().filter(|r| r.kind == SNAP_PLAYER).copied().collect();
        self.player_table = snap.players.clone();
        self.trail_rows = snap.trail_rows.clone();
        self.trail_points = snap.trail_points.clone();
        self.global_time = if snap.has_clocks { snap.world.global_time_wrapped_hourly } else { 0.0 };
        if snap.has_clocks {
            self.time_for_visual_effects = snap.world.time_for_visual_effects;
        }
        self.day_time = snap.world.day_time != 0;
        self.world_time = snap.world.time;
    }

    /// The kites on anchors: where each is tied, and its wind.
    pub fn tie(&mut self, kites: &BTreeMap<i32, ([f32; 2], f32)>) {
        self.tied = kites.clone();
    }

    /// The sheets a row draws with: its `Images/Projectile_<type>`, the instance's glow mask, `Extra_91` for `aiStyle` 1.
    fn names_of(r: &EntitySnap) -> Vec<String> {
        let (t, glow) = (r.type_, r.glow_mask);
        let mut v = vec![format!("Images/Projectile_{t}")];
        if glow >= 0 {
            v.push(format!("Images/Glow_{glow}"));
        }
        if r.ai_style == 1 {
            v.push("Images/Extra_91".to_string());
        }
        v.extend(textures_of(t).iter().map(|n| n.to_string()));
        v.extend(textures_of_b(t).iter().map(|n| n.to_string()));
        v.extend(textures_of_c(t).iter().map(|n| n.to_string()));
        v.extend(textures_of_d(t).iter().map(|n| n.to_string()));
        v.extend(textures_of_e(t));
        v.extend(trs_present::proj_draw_late::textures_of(t).iter().map(|n| n.to_string()));
        v.extend(trs_present::proj_draw_whips::textures_of(t));
        v.extend(trs_present::proj_draw_methods::textures_of(t).iter().map(|n| n.to_string()));
        // 7d5a: the yoyo string and the fishing line; a bobber's catch (`Item_<ai[1]>` at `ai[0]` 1, the bobber block).
        if r.ai_style == 99 || r.status & SNAP_STATUS_PROJ_BOBBER != 0 {
            v.push("Images/FishingLine".to_string());
        }
        // 7g4 s4: the Zenith and its clone draw the sword `ai[1]` names (`Item_<ai[1]>`; the display doll's sheets are in `textures_of_d`).
        if (t == 933 || t == 1100) && r.ai[1] >= 0.0 && r.ai[1] < terraria_rs::item::modded::count() as f32 {
            v.push(format!("Images/Item_{}", r.ai[1] as i32));
        }
        if r.status & SNAP_STATUS_PROJ_BOBBER != 0 && r.ai[0] == 1.0 && r.ai[1] > 0.0 && r.ai[1] < terraria_rs::item::modded::count() as f32 {
            v.push(format!("Images/Item_{}", r.ai[1] as i32));
        }
        v
    }

    /// Requests the sheets of the drawable rows (`Images/Projectile_<type>`, its glow mask, `Extra_91` for `aiStyle` 1).
    pub fn prepare(&mut self, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        self.frame = Counts::default();
        let names: BTreeSet<String> = self.rows.iter().filter(|r| drawable(r.type_)).flat_map(Self::names_of).collect();
        {
            for name in names {
                if self.tex.contains_key(&name) {
                    continue;
                }
                if let Some(id) = content.texture(&name, renderer) {
                    if let Some((w, h)) = size_of(id) {
                        self.tex.insert(name, (id, (w as i32, h as i32)));
                    }
                }
            }
        }
    }

    /// Loads the `Images/Extra_N` the strips of the drawable rows bind (7g4 s4), once each, as standalone misc images.
    pub fn prepare_misc(&mut self, content: &mut Content, renderer: &mut dyn Renderer) {
        let mut wanted: BTreeSet<u16> = self.rows.iter().filter(|r| drawable(r.type_) && STRIP_TYPES.contains(&{ r.type_ })).flat_map(|r| strip_images(r.type_)).flatten().collect();
        // plan 69, L4 (995): segment 1's image and its mask (`StardewValleyFade`).
        if self.rows.iter().any(|r| drawable(r.type_) && r.type_ == 995) {
            wanted.extend([247, 248]);
        }
        // The Titanium Storm's shards and their gradient (`PlayerTitaniumStormBuffTextureContent`).
        if self.rows.iter().any(|r| r.type_ == 908) {
            wanted.extend([SHARDS, 156]);
        }
        for n in wanted {
            if self.misc_images.contains_key(&n) {
                continue;
            }
            if let Some(img) = content.misc_image(&if n == SHARDS { "Images/Projectile_908".to_string() } else { format!("Images/Extra_{n}") }, renderer) {
                self.misc_images.insert(n, img);
            }
        }
    }

    /// The strips of the last [`Projs::draw`], each placed before the sprites of its projectile (vanilla draws the strip, then the
    /// sprites). Empty when the layer is off or no strip projectile is on screen.
    pub fn take_misc(&mut self) -> Vec<MiscOwned> {
        std::mem::take(&mut self.misc)
    }

    /// The rows a part draws, in vanilla's order, and how far some are moved (the Stardust Dragon's parts, `SortStardustDragonProjectiles`).
    fn order(&self, looks: Option<&Looks>, part: Part) -> (Vec<usize>, BTreeMap<usize, [f32; 2]>) {
        let layer = |r: &EntitySnap| looks.map_or(0, |l| l.layer(r.index));
        let wanted = match part {
            Part::BehindTiles => 1,
            Part::BehindNpcs => 2,
            Part::Behind => 3,
            Part::Usual => 0,
            Part::OverPlayers => 4,
            Part::OverWires => 5,
            Part::Held(slot) => return ((0..self.rows.len()).filter(|i| self.rows[*i].index == slot).collect(), BTreeMap::new()),
        };
        let mut list: Vec<usize> = (0..self.rows.len()).filter(|i| layer(&self.rows[*i]) == wanted && (wanted != 0 || self.rows[*i].hide == 0)).collect();
        let mut moved = BTreeMap::new();
        if part == Part::OverPlayers {
            // The bats' staff's dome comes last.
            list.sort_by_key(|i| self.rows[*i].type_ == 759);
        }
        if part == Part::Behind {
            let head = |i: usize| self.keyed(looks, &[625, 626, 627, 628], self.rows[i].ai[0].to_bits());
            let mut sorted = Vec::new();
            while let Some(k) = list.iter().position(|i| self.rows[*i].type_ == 628) {
                let mut dragon = vec![list.remove(k)];
                while let Some(next) = head(dragon[dragon.len() - 1]).filter(|n| !dragon.contains(n)) {
                    dragon.push(next);
                    list.retain(|i| *i != next);
                }
                let last = dragon.pop();
                sorted.extend(dragon.into_iter().rev().chain(last));
            }
            sorted.extend(list);
            list = sorted;
            let middle = |i: usize, moved: &BTreeMap<usize, [f32; 2]>| {
                let (r, d) = (&self.rows[i], moved.get(&i).copied().unwrap_or_default());
                [r.x + r.width as f32 * 0.5 + d[0], r.y + r.height as f32 * 0.5 + d[1]]
            };
            for &i in &list {
                let Some(n) = Some(i).filter(|i| (626..=628).contains(&{ self.rows[*i].type_ })).and_then(head) else { continue };
                let (a, b) = (middle(i, &moved), middle(n, &moved));
                let d = [b[0] - a[0], b[1] - a[1]];
                let l = d[0].hypot(d[1]);
                if l > 0.0 {
                    let k = (l - self.rows[n].scale * 16.0) / l;
                    moved.insert(i, [d[0] * k, d[1] * k]);
                }
            }
        }
        // Drawn from inside another's draw.
        let mut out = Vec::new();
        for i in list {
            out.push(i);
            let r = &self.rows[i];
            match r.type_ {
                460 if r.ai[0] > 180.0 => out.extend(self.keyed(looks, &[461], r.ai[1].to_bits())),
                535 => out.extend((0..self.rows.len()).filter(|k| self.rows[*k].type_ == 536 && self.rows[*k].owner == r.owner)),
                _ => {}
            }
        }
        (out, moved)
    }

    /// `ProjectileKey.TryGetActive`.
    fn keyed(&self, looks: Option<&Looks>, types: &[i32], key: u32) -> Option<usize> {
        keyed(&self.rows, looks, types, key)
    }

    /// What the draws read of the NPCs.
    pub fn feed_npcs(&mut self, npcs: &[crate::npcs::Row], alpha: f32) {
        self.npcs = npcs
            .iter()
            .map(|r| {
                let p = interp::position(r.prev, r.cur, alpha);
                (r.index as i32, ([p[0] + r.width as f32 / 2.0, p[1] + r.height as f32 / 2.0], r.gfx_offset_y))
            })
            .collect();
    }

    pub fn draw(&mut self, v: &WorldView, px: (u32, u32), alpha: f32, looks: Option<&Looks>, part: Part, out: &mut Vec<Sprite>) {
        let (cam, _, _) = Effects::screen(v, px);
        let nw = v.env.light.clone().map(|light| NativeWorld::new(&v.world, light));
        // The start of vanilla's `DoDraw`: `TileFrameSeed` steps on every fifth frame.
        if part == Part::BehindTiles {
            self.tile_frame_seed.on_draw();
        }
        let mut frame = Counts::default();
        self.misc.clear();
        let (mut order, moved) = self.order(looks, part);
        order.retain(|i| !self.without.contains(&{ self.rows[*i].index }));
        if part == Part::Usual {
            frame.hidden = self.rows.iter().filter(|r| r.hide != 0 && looks.map_or(0, |l| l.layer(r.index)) == 0).count() as u32;
        }
        let (rows, npcs) = (&self.rows, &self.npcs);
        let solid = |x: i32, y: i32| solid3(&v.world, x, y);
        for (at, r) in order.into_iter().map(|i| (i, &self.rows[i])).filter(|(_, r)| drawable(r.type_)) {
            let ty = r.type_;
            let (ai, lai) = (r.ai, r.local_ai);
            let glow_mask = i32::from(r.glow_mask);
            let Some(&(tex, size)) = self.tex.get(&format!("Images/Projectile_{ty}")) else {
                frame.waiting += 1;
                continue;
            };
            let glow = if glow_mask >= 0 { self.tex.get(&format!("Images/Glow_{glow_mask}")).copied() } else { None };
            if glow_mask >= 0 && glow.is_none() {
                frame.waiting += 1;
                continue;
            }
            let d = moved.get(&at).copied().unwrap_or_default();
            let position = interp::position([r.prev_x, r.prev_y], [r.x, r.y], alpha);
            let position = [position[0] + d[0], position[1] + d[1]];
            let centre = [position[0] + r.width as f32 * 0.5, position[1] + r.height as f32 * 0.5];
            let light_at = |x: f32, y: f32| match &nw {
                Some(nw) => {
                    let c = DustWorld::light_color(nw, (x / 16.0).floor() as i32, (y / 16.0).floor() as i32);
                    [c.r, c.g, c.b, c.a]
                }
                None => [255, 255, 255, 255],
            };
            let light = if modded::is_projectile(ty) && modded::projectile(ty).is_some_and(|m| m.glow) { [255; 4] } else { light_at(centre[0], centre[1]) };
            // `Lighting.GetColor(x, y)` at a tile (the 7d3a cases).
            let light_tile = |x: i32, y: i32| match &nw {
                Some(nw) => {
                    let c = DustWorld::light_color(nw, x, y);
                    [c.r, c.g, c.b, c.a]
                }
                None => [255, 255, 255, 255],
            };
            let mut owner = owner_of(&self.players, &self.player_table, i32::from(r.owner));
            let tied = self.tied.get(&{ r.index }).copied();
            if let Some((at, _)) = tied {
                owner.arm_position = at;
            }
            let lights = &self.light_calls;
            let add_light = |i: i32, j: i32, rgb: [f32; 3]| lights.borrow_mut().push((i, j, rgb));
            let uses_owner_light = r.status & SNAP_STATUS_PROJ_USES_OWNER_LIGHT != 0;
            // 30160: `Lighting.GetColor((int)mountedCenter.X / 16, (int)(mountedCenter.Y / 16f))`.
            let owner_light = if uses_owner_light { light_at(owner.mounted_center[0], owner.mounted_center[1]) } else { light };
            let trail = if is_trail_reader(ty, r.ai_style) { trail_for(&self.trail_rows, &self.trail_points, r.index) } else { Vec::new() };
            let p = ProjDraw {
                proj_type: ty,
                ai_style: r.ai_style,
                position,
                width: r.width,
                height: r.height,
                velocity: [r.velocity_x, r.velocity_y],
                scale: r.scale,
                rotation: r.rotation,
                sprite_direction: i32::from(r.sprite_direction),
                direction: i32::from(r.direction),
                gfx_offset_y: r.gfx_offset_y,
                alpha: r.alpha,
                frame: r.frame,
                frame_counter: r.frame_counter as i32,
                ai: [ai[0], ai[1], ai[2]],
                local_ai: [lai[0], lai[1], lai[2]],
                glow_mask,
                bobber: r.status & SNAP_STATUS_PROJ_BOBBER != 0,
                owner_hit_check: r.status & SNAP_STATUS_PROJ_OWNER_HIT_CHECK != 0,
                uses_owner_light,
                preview_dummy: r.status & SNAP_STATUS_PROJ_PREVIEW_DUMMY != 0,
                preview_display_doll: r.status & SNAP_STATUS_PROJ_PREVIEW_DISPLAY_DOLL != 0,
                owner_index: i32::from(r.owner),
                who_am_i: r.index,
                visual_index: i32::from(r.visual_index),
                damage: r.damage,
                extra_updates: i32::from(r.extra_updates),
                light,
                owner_light,
                owner,
                trail: &trail,
                screen: [cam.x, cam.y],
                global_time: self.global_time,
                time_left: r.life,
                mouse_text_color: self.mouse_text.color,
                disco: v.env.anim.disco,
                rand: Some(&self.draw_rand),
            };
            let local_copy = if writes_draw_local_ai(ty) {
                let seed = || (ty, Cell::new([lai[1], lai[2]]));
                let e = self.draw_local_ai.entry(r.index).or_insert_with(seed);
                if e.0 != ty {
                    *e = seed();
                }
                Some(&e.1)
            } else {
                None
            };
            let sheets = Sheets { glow, extra91: self.tex.get("Images/Extra_91").copied() };
            let tex_map = &self.tex;
            let lookup = |name: &str| tex_map.get(name).copied();
            let env = ProjEnv {
                sheet: &lookup,
                light_at: Some(&light_tile),
                screen_size: [px.0 as i32, px.1 as i32],
                time_for_visual_effects: self.time_for_visual_effects,
                tenth_anniversary_world: v.world.tenth_anniversary_world,
                tile_frame_seed: self.tile_frame_seed.seed,
                // The native client does not pause.
                game_paused: false,
                // plan 69, 7g3 g item 3: `Main.GetProjectileDesiredShader` from the owner's dye ids (the type's flags, the row's
                // damage; the owner-less projectile has none). The dye is not drawn yet (7g4): the value feeds the type rules (623, 211).
                entity_shader: trs_present::proj_shader::desired_shader(
                    ty,
                    trs_present::proj_shader::type_flags(ty).3,
                    r.damage,
                    (r.owner != 255).then(|| trs_present::proj_shader::OwnerDyes { c_minion: owner.c_minion, c_grapple: owner.c_grapple, c_pet: owner.c_pet, c_light: owner.c_light }),
                ),
                // No cursor UI yet: the money trough's hover (`TryInteractingWithMoneyTrough`) is never on.
                money_trough: 0,
                // `NPC.ShouldEmpressBeEnraged()` is `Main.dayTime` outside a remix world (the snapshot carries no remix
                // flag nor the remix rage state: plan 69, 7d4 status); `Main.time` from the dump, held.
                empress_enraged: self.day_time,
                world_time: self.world_time,
                // 7d5a: `Lighting.AddLight` from inside the draw (332, 488), forwarded to the light engine by `take_lights`.
                add_light: Some(&add_light),
                // `Lighting.GetColor(x, y, oldColor)`: the light map's tile times the colour (`light_at`).
                light_old: None,
                // `Main.WindForVisuals` (the kites): the world view's wind, as the dust and gore layers read it.
                wind_for_visuals: tied.map_or(v.env.wind_for_visuals, |t| t.1),
                // No cursor UI yet: the void lens's hover (`TryInteractingWithVoidLens`) is never on.
                void_lens: 0,
                more_lightning_seed: v.world.more_lightning_seed,
                no_lightning_seed: v.world.no_lightning_seed,
                // 383: the slot's own copy of the draw-written `localAI[1..2]`.
                draw_local_ai: local_copy,
                // 1101/1102 (35621) and 1025 (35084): the local player's `miscCounter`, the snapshot's `PlayerSnap::misc_counter`
                // of the local slot (2026-12-11, the user's decision: replaces the client-kept copy).
                late: trs_present::proj_draw_late::LateEnv {
                    npc: Some(&|i| npcs.get(&i).copied()),
                    projectile: Some(&|t, key| {
                        let r = &rows[keyed(rows, looks, &[t], key)?];
                        Some([r.x + r.width as f32 * 0.5, r.y + r.height as f32 * 0.5])
                    }),
                    solid: Some(&solid),
                    world_size: [v.world.width as i32, v.world.height as i32],
                    // The wire menu is not connected yet (plan 80, V-9): the tool stays as it starts, on red.
                    tool_mode: (i32::from(r.owner) == self.local_slot).then_some(1),
                },
                local_misc_counter: owner_of(&self.players, &self.player_table, self.local_slot).misc_counter,
            };
            let mut local = Vec::new();
            match draw_env(&p, tex, size, &sheets, &env, &mut local) {
                Route::Generic => {}
                Route::Waiting => {
                    frame.waiting += 1;
                    continue;
                }
                _ => continue,
            }
            // 7g4 s4: the drawer's vertex strip comes before the projectile's sprites (Main.cs 28705-28767). The sprites that the
            // sprite-only layer drew before this are unchanged; a strip whose image is not loaded yet is skipped (counted).
            if STRIP_TYPES.contains(&ty) {
                let doll = p.preview_display_doll || p.owner.display_doll;
                match self.strip_of(&p, doll, [v.zoom, px.0 as f32, px.1 as f32], out.len()) {
                    Some(Ok(m)) => {
                        self.misc.push(m);
                        frame.strips += 1;
                    }
                    Some(Err(())) => frame.strips_waiting += 1,
                    None => {}
                }
            }
            // plan 69, L4: a sprite with a misc pass (995's segment 1) is a misc quad, drawn in order with the sprites around it.
            let mut kept = Vec::with_capacity(local.len());
            for s in local {
                if ty == 908 {
                    match self.shard_quad(&s, [v.zoom, px.0 as f32, px.1 as f32], out.len() + kept.len()) {
                        Some(m) => self.misc.push(m),
                        None => frame.waiting += 1,
                    }
                } else if s.shader.is_misc() {
                    match self.stardew_quad(&s, [v.zoom, px.0 as f32, px.1 as f32], out.len() + kept.len()) {
                        Some(m) => self.misc.push(m),
                        None => frame.waiting += 1,
                    }
                } else {
                    kept.push(s);
                }
            }
            out.extend(zoomed(kept, v.zoom));
            frame.drawn += 1;
        }
        if part == Part::BehindTiles {
            self.frame = Counts { stand_in: self.frame.stand_in, ..Counts::default() };
        }
        self.frame.drawn += frame.drawn;
        self.frame.waiting += frame.waiting;
        self.frame.hidden += frame.hidden;
        self.frame.strips += frame.strips;
        self.frame.strips_waiting += frame.strips_waiting;
        self.total.strips += frame.strips;
        self.total.strips_waiting += frame.strips_waiting;
        self.total.drawn += frame.drawn;
        self.total.waiting += frame.waiting;
        self.total.hidden += frame.hidden;
    }

    /// A shard of the Titanium Storm through its pass: the colours of `Extra_156` run over the sheet.
    fn shard_quad(&self, s: &Sprite, view: [f32; 3], after_sprites: usize) -> Option<MiscOwned> {
        let images = [self.misc_images.get(&SHARDS).copied(), self.misc_images.get(&156).copied(), None];
        let mut q = sheet_quad(s, "TitaniumStorm", images, self.global_time, view, after_sprites)?;
        let pass = trs_present::misc_draw::misc_pass_index("TitaniumStorm")?;
        // `UpdateSettingsForRendering(0.6, 0, GlobalTimeWrappedHourly, 0.3)`.
        let params = trs_present::misc_draw::MiscParams { color: [0.0, 0.6, 0.3], opacity: self.global_time, time: self.global_time, ..Default::default() };
        q.registers = trs_present::misc_draw::misc_registers(pass, &params).ok()?;
        Some(q)
    }

    /// The misc quad of a sprite drawn with the `MaskedFade` misc pass (plan 69, L4: 995's segment 1, `StardewValleyFade`): the
    /// sprite's destination rectangle, its source rectangle as uv, `uShaderSpecificData` from the sprite's `params[0..4]`, the
    /// texture `Extra_247` as sampler 0 and the mask `Extra_248` as sampler 1. `None` while an image is not loaded.
    fn stardew_quad(&self, s: &Sprite, view: [f32; 3], after_sprites: usize) -> Option<MiscOwned> {
        let &(img0, size0) = self.misc_images.get(&247)?;
        let &(img1, size1) = self.misc_images.get(&248)?;
        misc_quad(s, "MaskedFade", &[(img0, size0), (img1, size1)], view, after_sprites, true)
    }

    /// The strip of one drawn row (`strip_drawers::strip_draw`): `None` when the drawer makes none for this state (a display doll
    /// for 106, 933 and 1100; fewer than three vertices), `Some(Err)` while an image is missing. `view` is (zoom, width, height).
    fn strip_of(&self, p: &ProjDraw, doll: bool, view: [f32; 3], after_sprites: usize) -> Option<Result<MiscOwned, ()>> {
        // Main.cs 28755 and 28759: `!flag` for the light disc and the fractal.
        if doll && matches!(p.proj_type, 106 | 933 | 1100) {
            return None;
        }
        let old_pos: Vec<[f32; 2]> = p.trail.iter().map(|t| t.pos).collect();
        let old_rot: Vec<f32> = p.trail.iter().map(|t| t.rot).collect();
        let st = StripState {
            type_id: p.proj_type,
            old_pos: &old_pos,
            old_rot: &old_rot,
            size: [p.width as f32, p.height as f32],
            screen: p.screen,
            ai1: p.ai[1],
            local_ai0: p.local_ai[0],
            gt: p.global_time,
            empress: (p.proj_type == 946).then(|| trs_present::proj_draw_methods::empress_colours(p)),
        };
        let d = strip_draw(&st)?;
        let names = strip_images(p.proj_type);
        let mut images = [None; 3];
        let mut sizes = [(0, 0); 2];
        for (k, n) in names.iter().enumerate() {
            if let Some(n) = n {
                let Some(&(id, size)) = self.misc_images.get(n) else { return Some(Err(())) };
                images[k] = Some(id);
                if k < 2 {
                    sizes[k] = size;
                }
            }
        }
        let m = strip_misc(&d, p.global_time, sizes).ok()?;
        Some(Ok(MiscOwned {
            pass: ShaderId::misc(m.pass as u16),
            vertices: m.vertices,
            indices: m.indices,
            registers: m.registers,
            matrix: trs_present::misc_draw::matrix_columns(normalized_view_matrix(view[1], view[2], view[0])),
            images,
            after_sprites,
            sampler: MiscSampler::LinearWrap,
        }))
    }

    /// The `Lighting.AddLight` calls the last [`Projs::draw`] made (7d5a: 332, 488), for the light engine.
    pub fn take_lights(&mut self) -> Vec<(i32, i32, [f32; 3])> {
        std::mem::take(self.light_calls.get_mut())
    }

    /// The stand-in boxes of the rows the layer does not draw.
    pub fn stand_in_views(&mut self) -> Vec<EntityView> {
        let views: Vec<EntityView> = self.rows.iter().filter(|r| !drawable(r.type_)).filter_map(view_of).collect();
        self.frame.stand_in = views.len() as u32;
        self.total.stand_in += views.len() as u32;
        views
    }

    pub fn report(&self) -> String {
        let t = self.total;
        format!(
            "projectiles: drawn {}, waiting for a texture {} (frames), hidden {}, stand-in boxes {}, vertex strips {} ({} waiting for an image), rows {} ({} drawable)",
            t.drawn,
            t.waiting,
            t.hidden,
            t.stand_in,
            t.strips,
            t.strips_waiting,
            self.rows.len(),
            self.rows.iter().filter(|r| drawable(r.type_)).count()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rainbow_slime_quad_keeps_the_sprites_geometry() {
        let pass = trs_present::misc_draw::misc_pass_index("RainbowTownSlime").unwrap();
        let s = Sprite { origin: [15.0, 10.0], flip_x: true, ..Sprite::plain(TextureId(1), [0.0, 40.0, 30.0, 20.0], [100.0, 200.0, 30.0, 20.0], [1.0; 4]) };
        let q = rainbow_slime_quad(&s, (MiscImageId(0), (30, 80)), 2.0, [1.0, 800.0, 600.0], 5).unwrap();
        assert_eq!((q.pass, q.after_sprites, q.sampler), (ShaderId::misc(pass as u16), 5, MiscSampler::PointClamp));
        // `dst` is where the origin lands; the mirror turns the texture only.
        assert_eq!(q.vertices[0].position, [85.0, 190.0, 0.0]);
        assert_eq!(q.vertices[3].position, [115.0, 210.0, 0.0]);
        assert_eq!((q.vertices[0].uv, q.vertices[3].uv), ([1.0, 0.5, 0.0], [0.0, 0.75, 0.0]));
        // The preshader: the source rectangle's corner in uv, its inverse size in uv, and `uTime * 0.16`.
        assert_eq!((q.registers[0][1], q.registers[1][0], q.registers[1][1]), (0.5, 1.0, 4.0));
        assert!((q.registers[2][0] - 0.32).abs() < 1e-6);
        // A quarter turn, clockwise on screen: the top left corner goes to the top right.
        let q = rainbow_slime_quad(&Sprite { rot: std::f32::consts::FRAC_PI_2, ..s }, (MiscImageId(0), (30, 80)), 2.0, [1.0, 800.0, 600.0], 5).unwrap();
        let p = q.vertices[0].position;
        assert!((p[0] - 110.0).abs() < 1e-3 && (p[1] - 185.0).abs() < 1e-3, "{p:?}");
    }

    #[test]
    fn owner_types_are_drawn_and_read_their_owner() {
        // 57 (aiStyle 20, usesOwnerLight and ownerHitCheck) was held back until 7d2; it draws now.
        assert!(is_ported(1) && drawable(1));
        assert!(is_ported(57) && drawable(57));
        let row = EntitySnap { kind: SNAP_PLAYER, index: 3, x: 100.0, y: 200.0, width: 20, height: 42, direction: -1, held_type: 7, ..EntitySnap::default() };
        let table = [PlayerSnap { index: 3, grav_dir: -1.0, mounted_center: [110.0, 221.0], flags: PLAYER_SNAP_PETTING, petting_proj: 9, owned_counts: [0, 2, 0, 0], ..PlayerSnap::default() }];
        let o = owner_of(&[row], &table, 3);
        assert_eq!((o.direction, o.grav_dir, o.mounted_center, o.held_type, o.petting, o.owned_970), (-1, -1.0, [110.0, 221.0], 7, Some(9), 2));
        // The world's slot (255) and a slot without a row: a fresh Player.
        let fresh = owner_of(&[row], &table, 255);
        assert_eq!((fresh.direction, fresh.grav_dir, fresh.index), (1, 1.0, 255));
    }

    #[test]
    fn a_projectile_trail_is_read_by_kind_and_slot() {
        let rows = [TrailRow { kind: terraria_rs::sim::snapshot::SNAP_NPC, index: 2, type_: 4, len: 1 }, TrailRow { kind: SNAP_PROJECTILE, index: 2, type_: 34, len: 2 }];
        let points = [TrailPoint::default(), TrailPoint { x: 1.0, y: 2.0, rot: 0.5, dir: -1 }, TrailPoint { x: 3.0, y: 4.0, rot: 0.25, dir: 1 }];
        let t = trail_for(&rows, &points, 2);
        assert_eq!(t, vec![ProjTrailPoint { pos: [1.0, 2.0], rot: 0.5, sprite_direction: -1 }, ProjTrailPoint { pos: [3.0, 4.0], rot: 0.25, sprite_direction: 1 }]);
        assert!(trail_for(&rows, &points, 3).is_empty());
    }

    fn proj<'a>(t: i32, trail: &'a [ProjTrailPoint]) -> ProjDraw<'a> {
        ProjDraw {
            proj_type: t, ai_style: 0, position: [0.0; 2], width: 16, height: 16, velocity: [0.0; 2], scale: 1.0, rotation: 0.0, sprite_direction: 1,
            direction: 1, gfx_offset_y: 0.0, alpha: 0, frame: 0, frame_counter: 0, ai: [0.0; 3], local_ai: [0.0; 3], glow_mask: -1, bobber: false,
            owner_hit_check: false, uses_owner_light: false, preview_dummy: false, preview_display_doll: false, owner_index: 0, who_am_i: 0,
            visual_index: 0, damage: 0, extra_updates: 0, light: [255; 4], owner_light: [255; 4], owner: ProjOwner::default(), trail,
            screen: [100.0, 50.0], global_time: 1.0, time_left: 100, mouse_text_color: 0, disco: [0; 3], rand: None,
        }
    }

    /// 7g4 s4: a strip projectile hands the renderer its vertex strip with the registers, the images and the placement; a missing
    /// image waits; the light disc and the fractal draw no strip for a display doll.
    #[test]
    fn a_strip_projectile_gives_a_misc_draw() {
        let trail: Vec<ProjTrailPoint> = (0..30).map(|k| ProjTrailPoint { pos: [200.0 - 6.0 * k as f32, 300.0], rot: 0.1, sprite_direction: 1 }).collect();
        let mut layer = Projs::new(Vec::new(), 1.0);
        let p = proj(16, &trail);
        assert!(matches!(layer.strip_of(&p, false, [1.0, 640.0, 360.0], 7), Some(Err(()))));
        for (k, n) in [192u16, 194, 193].into_iter().enumerate() {
            layer.misc_images.insert(n, (MiscImageId(k as u16), (64, 64)));
        }
        let m = layer.strip_of(&p, false, [1.0, 640.0, 360.0], 7).expect("a strip").ok().expect("images loaded");
        let d = m.draw();
        assert_eq!((d.after_sprites, d.cull, d.blend), (7, MiscCull::CounterClockwise, Blend::Alpha));
        assert!(d.vertices.len() >= 3 && d.indices.len() % 3 == 0 && d.indices.iter().all(|&i| (i as usize) < d.vertices.len()));
        assert_eq!((d.s0, d.s1, d.s2), (MiscS0::Image(MiscImageId(0)), Some(MiscImageId(1)), Some(MiscImageId(2))));
        // c0 = uOpacity 2 (MagicMissile reads it as its first register).
        assert_eq!(d.registers[0][0], 2.0);
        // The fractal: no strip for a display doll; 106 likewise.
        assert!(layer.strip_of(&proj(933, &trail), true, [1.0, 640.0, 360.0], 0).is_none());
        assert!(layer.strip_of(&proj(106, &trail), true, [1.0, 640.0, 360.0], 0).is_none());
        // A type without a drawer builds nothing.
        assert!(layer.strip_of(&proj(1, &trail), false, [1.0, 640.0, 360.0], 0).is_none());
    }

    #[test]
    fn strip_types_read_their_trail() {
        for t in STRIP_TYPES {
            assert!(is_trail_reader(t, 0), "{t}");
        }
    }
}
