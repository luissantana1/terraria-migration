//! ABI 33 unit 15 `styles`. **Ported** (every entry admitted).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_APPLY_USE_STYLE` (240): `ItemCheck_ApplyUseStyle(float mountOffset, Item sItem, Rectangle heldItemFrame)`
//! * `PLAYER_ENTRY_APPLY_HOLD_STYLE` (241): `ItemCheck_ApplyHoldStyle(float mountOffset, Item sItem, Rectangle heldItemFrame)`
//! * `PLAYER_ENTRY_APPLY_ITEM_POSITION_OFFSET_FROM_MOUNT` (242): `ApplyItemPositionOffsetFromMount(ref Vector2 pos)`
//! * `PLAYER_ENTRY_APPLY_HEAD_OFFSET_FROM_MOUNT` (243): `ApplyHeadOffsetFromMount(ref Vector2 pos)`
//! * `PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE` (244): `GetAdjustedItemScale(Item item) -> float`
//! * `PLAYER_ENTRY_APPLY_RANGE_COMPENSATION` (245): `ApplyRangeCompensation(float rangeCompensation, Vector2 startPos, Vector2 targetPos) -> Vector2`
//! * `PLAYER_ENTRY_CAN_VISUALLY_HOLD_ITEM` (246): `CanVisuallyHoldItem(Item item) -> bool`
//! * `PLAYER_ENTRY_FLIP_ITEM_LOCATION_FOR_GRAVITY` (247): `FlipItemLocationAndRotationForGravity()`
//! * `PLAYER_ENTRY_GET_ARM_POSITION` (248): `GetArmPosition() -> Vector2`
//!
//! Source (pristine Player.cs, ~1523 lines): ItemCheck_ApplyUseStyle 51378-52103, ItemCheck_ApplyHoldStyle 50931-51284, GetArmPosition 51294-51314, GetFrontHandPosition 51316-51346, GetBackHandPosition 51348-51376, ApplyItemPositionOffsetFromMount 52105-52262, ApplyHeadOffsetFromMount 52264-52365, FlipItemLocationAndRotationForGravity 52367-52375, CanVisuallyHoldItem 50887-50929, GetItemDrawFrame 42953-42975, GetAdjustedItemScale 42977-42985, ApplyMeleeScale 42987-42993, ApplyRangeCompensation 42995-43005.
//!
//! Ids: presentation and service `player_unit_id(15, 0..=999)` = 215000..=215999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit15Styles.cs` (`PresentationUnit15` / `ServiceUnit15`).
//!
//! # How the entries run
//!
//! The use and hold styles are native arithmetic on `itemLocation` / `itemRotation` plus a few host calls. The calls
//! whose answer the arithmetic needs are made first, in pristine order, while the record is still the one the entry
//! started with (every one of them reads only state the styles have not written yet): the facts service
//! [`U15_FACTS`] (`Main.dedServ`, `bodyFrame`, `mount.Frame`, `petting.isPetSmall`, `Item.claw` / `Item.staff`), then
//! `HandPosition` ([`U15_HAND_POSITION`], display dolls), the hold style's petting arm (`SetCompositeArmBack`), the
//! flare gun's `RotateRelativePoint` (CALL 558) and the marshmallow's campfire test ([`U15_CAMPFIRE_AT`]). The native
//! pass then runs the style and queues the calls that answer nothing (`SetCompositeArmFront/Back`, dust, gore, the
//! marshmallow spawn and stack use) in pristine order; they are emitted after the pass, before DONE. Those calls read
//! nothing the pass writes (the arm calls read `gravDir`; dust gets its positions as arguments) and every native
//! `Main.rand` draw of a style precedes the draws of its queued presentation, so the order of draws is pristine's.
//! `useStyle == 16` calls `ItemCheck_ApplyHoldStyle` through its entry CALL with `pulley` cleared, as pristine does.
//! `GetItemDrawFrame` returns `Rectangle.Empty` on a server and loads textures on a client: it stays managed (nothing in
//! the unit calls it). `GetBackHandPosition` has no caller in the unit and is not ported.
//!
//! Constant data ported natively: `Main.OffsetsPlayerOnhand` / `OffsetsPlayerHeadgear` (Main.cs 506-552) and
//! `MountID.Sets.DontHoldItems` (55, 56, 61).

use super::*;
use crate::npc::{rotated_by, to_rotation};

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED
        || matches!(
            entry,
            PLAYER_ENTRY_APPLY_USE_STYLE
                | PLAYER_ENTRY_APPLY_HOLD_STYLE
                | PLAYER_ENTRY_APPLY_ITEM_POSITION_OFFSET_FROM_MOUNT
                | PLAYER_ENTRY_APPLY_HEAD_OFFSET_FROM_MOUNT
                | PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE
                | PLAYER_ENTRY_APPLY_RANGE_COMPENSATION
                | PLAYER_ENTRY_CAN_VISUALLY_HOLD_ITEM
                | PLAYER_ENTRY_FLIP_ITEM_LOCATION_FOR_GRAVITY
                | PLAYER_ENTRY_GET_ARM_POSITION
        )
}

// ---------------------------------------------------------------------------------------------------------------------
// Ids (C# PlayerUnit15Styles.cs).

/// Presentation: flare gun dust (hold style 1, item 930). i1 = dust type, (f0, f1) = position (gfxOffY included).
pub const U15_FLARE_DUST: i32 = player_unit_id(15, 0);
/// Presentation: item 4049 dust (hold style 1). (f0, f1) = position; the C# draws `NextVector2Circular`.
pub const U15_STEALTH_DUST: i32 = player_unit_id(15, 1);
/// Presentation: `Gore.NewGore((f0, f1), (f2, f3), i1, 0.8f)` (use style 5, item 4262).
pub const U15_GORE: i32 = player_unit_id(15, 2);
/// Presentation: item 5065 dust and particles (use style 5). i1 = itemAnimation, (f0, f1) = vector4, (f2, f3) = vector5.
pub const U15_PRINCESS_WEAPON: i32 = player_unit_id(15, 3);
/// Presentation: item 4715 dust (use style 12). (f0, f1) = vector10.
pub const U15_DUST_4715: i32 = player_unit_id(15, 4);
/// Service: facts. i1 = item type (-1 none). int_value = `FACT_*` bits; ints[0..4] = `bodyFrame` (X, Y, Width, Height),
/// ints[4] = `mount.Frame`.
pub const U15_FACTS: i32 = player_unit_id(15, 100);
/// Service: `HandPosition.HasValue ? HandPosition.Value : Center` -> (floats[0], floats[1]).
pub const U15_HAND_POSITION: i32 = player_unit_id(15, 101);
/// Service: `Main.tile[i1, i2]` (created when null) is an active campfire with `frameY < 54` -> bool_value.
pub const U15_CAMPFIRE_AT: i32 = player_unit_id(15, 102);
/// Service: `QuickSpawnItem(GetItemSource_Item(item(i1)), 969)`.
pub const U15_QUICK_SPAWN_MARSHMALLOW: i32 = player_unit_id(15, 103);
/// Service: `Main.mouseItem.stack--`, `TurnToAir()` at 0.
pub const U15_MOUSE_ITEM_USE_ONE: i32 = player_unit_id(15, 104);

const FACT_DED_SERV: i32 = 1;
const FACT_PET_SMALL: i32 = 2;
const FACT_CLAW: i32 = 4;
const FACT_STAFF: i32 = 8;
/// The item type is outside `Item.claw` / `Item.staff` (pristine would throw when it reads them).
const FACT_TYPE_OUT_OF_RANGE: i32 = 16;

// `CompositeArmStretchAmount`.
const STRETCH_FULL: i32 = 0;
const STRETCH_NONE: i32 = 1;
const STRETCH_QUARTER: i32 = 2;
const STRETCH_THREE_QUARTERS: i32 = 3;

const PI: f32 = std::f32::consts::PI; // MathF.PI

// Phases.
const PH_START: u16 = 0;
const PH_FACTS: u16 = 1;
const PH_PETTING_ARM: u16 = 2;
const PH_ROTATED: u16 = 3;
const PH_CAMPFIRE: u16 = 4;
const PH_HAND: u16 = 5;
const PH_HOLD_CALL: u16 = 6;
const PH_FLUSH: u16 = 100;

// `state.locals` / `locals_f` slots (the entry's own; no body segment runs here).
const L_FLAGS: usize = 0;
const L_FRAME: usize = 1; // 1..=4
const L_MOUNT_FRAME: usize = 5;
const L_CAMPFIRE: usize = 6;
const L_PULLEY: usize = 7;
const L_QUEUE: usize = 8; // 8..32: the queued calls' ints
const LF_HAND: usize = 0; // 0, 1
const LF_ROTATED: usize = 2; // 2, 3
const LF_QUEUE: usize = 4; // 4..16: the queued calls' floats
// `state.scratch`: queue cursors.
const S_QI: usize = 0;
const S_QF: usize = 1;
const S_RI: usize = 2;
const S_RF: usize = 3;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_APPLY_USE_STYLE => apply_use_style(state, host, ctx, rng),
        PLAYER_ENTRY_APPLY_HOLD_STYLE => apply_hold_style(state, host, ctx, rng),
        PLAYER_ENTRY_APPLY_ITEM_POSITION_OFFSET_FROM_MOUNT => apply_item_position_offset_from_mount(state, host, ctx),
        PLAYER_ENTRY_APPLY_HEAD_OFFSET_FROM_MOUNT => apply_head_offset_from_mount(state, host),
        PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE => {
            let row = ArgReader::args(state).item()?;
            let item = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
            let c = OutWriter::done().float(adjusted_item_scale(&state.record, &item)).build()?;
            finish(state, c)
        }
        PLAYER_ENTRY_APPLY_RANGE_COMPENSATION => {
            let mut a = ArgReader::args(state);
            let rc = a.float()?;
            let start = a.vec2()?;
            let target = a.vec2()?;
            let c = OutWriter::done().vec2(range_compensation(rc, start, target)).build()?;
            finish(state, c)
        }
        PLAYER_ENTRY_CAN_VISUALLY_HOLD_ITEM => {
            let row = ArgReader::args(state).item()?;
            let item = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
            let c = OutWriter::done().bool(can_visually_hold_item(&state.record, &state.facts, &item)).build()?;
            finish(state, c)
        }
        PLAYER_ENTRY_FLIP_ITEM_LOCATION_FOR_GRAVITY => {
            flip_for_gravity(&mut state.record);
            finish(state, done())
        }
        PLAYER_ENTRY_GET_ARM_POSITION => get_arm_position(state, host, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Facts and the queue of answerless calls.

/// What the prefetch phases answered.
#[derive(Clone, Copy, Debug, Default)]
struct Extra {
    flags: i32,
    frame: [i32; 4],
    mount_frame: i32,
    campfire: bool,
    hand: (f32, f32),
    rotated: (f32, f32),
}

impl Extra {
    fn load(state: &PlayerState) -> Self {
        let l = state.locals;
        let lf = state.locals_f;
        Self {
            flags: l[L_FLAGS],
            frame: [l[L_FRAME], l[L_FRAME + 1], l[L_FRAME + 2], l[L_FRAME + 3]],
            mount_frame: l[L_MOUNT_FRAME],
            campfire: l[L_CAMPFIRE] != 0,
            hand: (lf[LF_HAND], lf[LF_HAND + 1]),
            rotated: (lf[LF_ROTATED], lf[LF_ROTATED + 1]),
        }
    }
    fn has(&self, bit: i32) -> bool {
        self.flags & bit != 0
    }
    fn ded_serv(&self) -> bool {
        self.has(FACT_DED_SERV)
    }
    /// `Item.claw[type]` / `Item.staff[type]` (`type > -1` checked by the caller); a type outside the arrays throws in
    /// pristine, so the entry fails and runs managed.
    fn claw(&self) -> Result<bool, i32> {
        if self.has(FACT_TYPE_OUT_OF_RANGE) { Err(PLAYER_ERR_BAD_STATE) } else { Ok(self.has(FACT_CLAW)) }
    }
    fn staff(&self) -> Result<bool, i32> {
        if self.has(FACT_TYPE_OUT_OF_RANGE) { Err(PLAYER_ERR_BAD_STATE) } else { Ok(self.has(FACT_STAFF)) }
    }
}

fn facts_command(item_type: i32) -> PlayerCommand {
    let mut c = service(U15_FACTS);
    c.ints[1] = item_type;
    c
}

fn store_facts(state: &mut PlayerState, h: &PlayerHostResult) {
    let ints = h.ints;
    let mut l = state.locals;
    l[L_FLAGS] = h.int_value;
    l[L_FRAME..L_FRAME + 4].copy_from_slice(&ints[0..4]);
    l[L_MOUNT_FRAME] = ints[4];
    state.locals = l;
}

/// Kinds of queued operations: a command (CALL / SERVICE / PRESENTATION with its id and arguments) or the native
/// `sItem.stack--` of the marshmallow (applied when it is reached, then `TurnToAir` at 0).
const Q_DEC_STACK: i32 = 0;

/// Calls that answer nothing, in pristine order: `[kind, id, ni, nf, ints..]` and the floats.
#[derive(Clone, Copy, Debug, Default)]
struct Queue {
    ints: [i32; 24],
    floats: [f32; 12],
    ni: usize,
    nf: usize,
}

impl Queue {
    fn push(&mut self, kind: u16, id: i32, ints: &[i32], floats: &[f32]) -> Result<(), i32> {
        if self.ni + 4 + ints.len() > self.ints.len() || self.nf + floats.len() > self.floats.len() {
            return Err(PLAYER_ERR_BAD_STATE);
        }
        for v in [kind as i32, id, ints.len() as i32, floats.len() as i32].into_iter().chain(ints.iter().copied()) {
            self.ints[self.ni] = v;
            self.ni += 1;
        }
        for &v in floats {
            self.floats[self.nf] = v;
            self.nf += 1;
        }
        Ok(())
    }
    /// `SetCompositeArmFront(true, stretch, rotation)` / `SetCompositeArmBack(..)`.
    fn arm(&mut self, front: bool, stretch: i32, rotation: f32) -> Result<(), i32> {
        let id = if front { PLAYER_CALL_SET_COMPOSITE_ARM_FRONT } else { PLAYER_CALL_SET_COMPOSITE_ARM_BACK };
        self.push(PLAYER_CMD_CALL, id, &[1, stretch], &[rotation])
    }
    fn save(&self, state: &mut PlayerState) {
        let mut l = state.locals;
        l[L_QUEUE..L_QUEUE + 24].copy_from_slice(&self.ints);
        state.locals = l;
        let mut lf = state.locals_f;
        lf[LF_QUEUE..LF_QUEUE + 12].copy_from_slice(&self.floats);
        state.locals_f = lf;
        state.scratch[S_QI] = self.ni as i32;
        state.scratch[S_QF] = self.nf as i32;
        state.scratch[S_RI] = 0;
        state.scratch[S_RF] = 0;
    }
}

/// Emit the queued calls one per resume, then DONE (`out`: the entry's outputs).
fn flush(state: &mut PlayerState, ctx: &PlayerContext, out: PlayerCommand) -> Result<PlayerCommand, i32> {
    loop {
        let (qi, ri) = (state.scratch[S_QI] as usize, state.scratch[S_RI] as usize);
        if ri >= qi {
            return finish(state, out);
        }
        let rf = state.scratch[S_RF] as usize;
        let (l, lf) = (state.locals, state.locals_f);
        let get = |k: usize| l.get(L_QUEUE + k).copied().ok_or(PLAYER_ERR_BAD_STATE);
        let (kind, id, ni, nf) = (get(ri)?, get(ri + 1)?, get(ri + 2)? as usize, get(ri + 3)? as usize);
        let mut c = PlayerCommand::new(kind as u16);
        let (mut ints, mut floats) = (c.ints, c.floats);
        ints[0] = id;
        for k in 0..ni {
            *ints.get_mut(1 + k).ok_or(PLAYER_ERR_BAD_STATE)? = get(ri + 4 + k)?;
        }
        for k in 0..nf {
            *floats.get_mut(k).ok_or(PLAYER_ERR_BAD_STATE)? = *lf.get(LF_QUEUE + rf + k).ok_or(PLAYER_ERR_BAD_STATE)?;
        }
        c.ints = ints;
        c.floats = floats;
        state.scratch[S_RI] = (ri + 4 + ni) as i32;
        state.scratch[S_RF] = (rf + nf) as i32;
        if kind == Q_DEC_STACK {
            // sItem.stack--; if (sItem.stack == 0) sItem.TurnToAir();
            let row = id;
            let mut it = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
            it.stack -= 1;
            set_item(state, ctx, row, it)?;
            if it.stack == 0 {
                return yield_at(state, PH_FLUSH, OutWriter::call(PLAYER_CALL_ITEM_TURN_TO_AIR).item(row).build()?);
            }
            continue;
        }
        return yield_at(state, PH_FLUSH, c);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Vector helpers (FNA / Terraria.Utils semantics).

/// `Utils.ToRotationVector2(float)`.
fn rot_vec(f: f32) -> (f32, f32) {
    ((f as f64).cos() as f32, (f as f64).sin() as f32)
}

/// `Utils.Floor(Vector2)`: an `(int)` cast per component.
fn floor_v(v: (f32, f32)) -> (f32, f32) {
    (v.0 as i32 as f32, v.1 as i32 as f32)
}

/// `MathHelper.Lerp`.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Utils.GetLerpValue`.
fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    (t - from) / (to - from)
}

/// `Main.OffsetsPlayerOnhand`.
const OFFSETS_PLAYER_ONHAND: [(f32, f32); 20] = [
    (6.0, 19.0), (5.0, 10.0), (12.0, 10.0), (13.0, 17.0), (12.0, 19.0), (5.0, 10.0), (7.0, 17.0), (6.0, 16.0), (6.0, 16.0), (6.0, 16.0),
    (6.0, 17.0), (7.0, 17.0), (7.0, 17.0), (7.0, 17.0), (8.0, 17.0), (9.0, 16.0), (9.0, 12.0), (8.0, 17.0), (7.0, 17.0), (7.0, 17.0),
];

/// `Main.OffsetsPlayerHeadgear`.
const OFFSETS_PLAYER_HEADGEAR: [(f32, f32); 20] = [
    (0.0, 2.0), (0.0, 2.0), (0.0, 2.0), (0.0, 2.0), (0.0, 2.0), (0.0, 2.0), (0.0, 2.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0),
    (0.0, 2.0), (0.0, 2.0), (0.0, 2.0), (0.0, 2.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 2.0), (0.0, 2.0), (0.0, 2.0),
];

/// `Main.OffsetsPlayerHeadgear[bodyFrame.Y / 56]` (an index outside the array throws in pristine).
fn headgear_offset(frame: [i32; 4]) -> Result<(f32, f32), i32> {
    usize::try_from(frame[1] / 56).ok().and_then(|i| OFFSETS_PLAYER_HEADGEAR.get(i).copied()).ok_or(PLAYER_ERR_BAD_STATE)
}

/// `MountID.Sets.DontHoldItems[type]`.
fn mount_dont_hold_items(mount_type: i32) -> bool {
    crate::content_sets::mount::DONT_HOLD_ITEMS.get(mount_type) != 0
}

/// `Player.MountedCenter`.
fn mounted_center(r: &PlayerRecord, f: &PlayerFacts) -> (f32, f32) {
    let base_height = (r.height - f.height_offset_boost()) as f32;
    (r.position_x + (r.width / 2) as f32, r.position_y + base_height / 2.0 + f.height_offset_hitbox_center())
}

/// `Player.Directions` applied to (x, y): `new Vector2(x, y) * Directions`.
fn dirs(r: &PlayerRecord, x: f32, y: f32) -> (f32, f32) {
    (x * r.direction as f32, y * r.grav_dir)
}

// ---------------------------------------------------------------------------------------------------------------------
// The small entries (also the unit's helpers).

/// `GetAdjustedItemScale(item)` with `ApplyMeleeScale`.
fn adjusted_item_scale(r: &PlayerRecord, item: &ItemRecord) -> f32 {
    let mut scale = item.scale;
    if item.melee != 0 && r.melee_scale_glove != 0 {
        scale *= 1.1;
    }
    scale
}

/// `ApplyRangeCompensation(rangeCompensation, startPos, targetPos)`.
fn range_compensation(rc: f32, start: (f32, f32), target: (f32, f32)) -> (f32, f32) {
    let v = (target.0 - start.0, target.1 - start.1);
    let mut vector = if (v.0 == 0.0 && v.1 == 0.0) || v.0.is_nan() || v.1.is_nan() { (0.0, 0.0) } else { crate::npc::xna_normalize(v.0, v.1) };
    vector.1 -= 1.0;
    let mut num = ((v.0 * v.0 + v.1 * v.1) as f64).sqrt() as f32;
    num = ((num / 700.0) as f64).powf(2.0) as f32 * 700.0;
    let mut t = target;
    t.1 += vector.1 * num * rc * 1.0;
    t.0 += (0.0 - vector.0) * num * rc * 1.0;
    t
}

/// `CanVisuallyHoldItem(item)`.
fn can_visually_hold_item(r: &PlayerRecord, f: &PlayerFacts, item: &ItemRecord) -> bool {
    can_visually_hold_style(r, f, item.hold_style)
}

/// `CanVisuallyHoldItem` for an item with this `holdStyle` (the method reads nothing else of the item); `PlayerFrame` (unit 58)
/// asks it with the held item's fact.
pub(super) fn can_visually_hold_style(r: &PlayerRecord, f: &PlayerFacts, hold_style: i32) -> bool {
    let mount_active = f.mount_active();
    if mount_active && f.mount_type >= 0 && mount_dont_hold_items(f.mount_type) {
        return false;
    }
    let petting = f.helper(PLAYER_HELPER_PETTING);
    let hold = hold_style;
    if hold == 4 && (petting || r.pulley != 0 || r.grav_dir == -1.0 || r.velocity_y != 0.0 || mount_active) {
        return false;
    }
    if hold == 6 && petting {
        return false;
    }
    if hold == 5 && petting {
        return false;
    }
    if hold == 8 && r.spectating < 0 {
        return false;
    }
    true
}

/// `FlipItemLocationAndRotationForGravity()`.
fn flip_for_gravity(r: &mut PlayerRecord) {
    if r.grav_dir == -1.0 {
        r.item_rotation = 0.0 - r.item_rotation;
        let num = r.position_y - r.item_location_y;
        r.item_location_y = (r.position_y + r.height as f32) + num;
    }
}

/// The styles' own gravity flip: `itemRotation = -itemRotation; itemLocation.Y = position.Y + height + (position.Y -
/// itemLocation.Y)`.
fn flip_style(r: &mut PlayerRecord) {
    if r.grav_dir == -1.0 {
        r.item_rotation = 0.0 - r.item_rotation;
        r.item_location_y = r.position_y + r.height as f32 + (r.position_y - r.item_location_y);
    }
}

/// `GetFrontHandPosition(stretch, rotation)`.
fn front_hand_position(r: &PlayerRecord, f: &PlayerFacts, stretch: i32, rotation: f32) -> (f32, f32) {
    let num = rotation + PI / 2.0;
    let mut v = ((num as f64).cos() as f32, (num as f64).sin() as f32);
    let m = match stretch {
        STRETCH_FULL => 10.0,
        STRETCH_NONE => 4.0,
        STRETCH_QUARTER => 6.0,
        STRETCH_THREE_QUARTERS => 8.0,
        _ => 1.0,
    };
    v = (v.0 * m, v.1 * m);
    let (a, b) = if r.direction == -1 { ((4.0, -2.0), -3.0) } else { ((-4.0, -2.0), 3.0) };
    v = (v.0 + a.0, v.1 + a.1);
    let w = rotated_by(0.0, b, (rotation + PI / 2.0) as f64);
    v = (v.0 + w.0, v.1 + w.1);
    let mc = mounted_center(r, f);
    (mc.0 + v.0, mc.1 + v.1)
}

/// `ApplyItemPositionOffsetFromMount(ref pos)`: `frame` is `bodyFrame` (read only when a mount is active).
fn item_position_offset_from_mount(r: &PlayerRecord, f: &PlayerFacts, ctx: &PlayerContext, held_row: i32, frame: [i32; 4], pos: (f32, f32)) -> Result<(f32, f32), i32> {
    if !f.mount_active() {
        return Ok(pos);
    }
    let num = frame[1].checked_div(frame[3]).ok_or(PLAYER_ERR_BAD_STATE)?;
    let held = ctx.item(held_row).ok_or(PLAYER_ERR_TABLE)?;
    let h = held.record;
    let flag = r.item_animation > 0;
    let flag2 = !flag && h.hold_style > 0;
    if !flag && !flag2 {
        return Ok(pos);
    }
    let flag3 = h.use_style == 5;
    let flag4 = h.use_style == 2;
    let flag5 = h.use_style == 9;
    let flag6 = h.fishing_pole != 0;
    let flag7 = h.use_style == 14;
    let flag8 = h.use_style == 8;
    let flag9 = h.type_ > 0 && held.set(PLAYER_ITEM_SET_YOYO);
    let flag10 = h.use_style == 11;
    let flag11 = h.type_ == 3542;
    let flag12 = h.type_ > 0 && held.set(PLAYER_ITEM_SET_IS_A_KITE);
    let flag13 = h.hold_style == 1;
    let flag14 = h.hold_style == 2;
    let flag15 = h.hold_style == 5;
    let mut zero = (0.0f32, 0.0f32);
    let mut add = |v: (f32, f32)| {
        zero = (zero.0 + v.0, zero.1 + v.1);
    };
    if f.mount_type == 54 {
        if flag4 {
            add(if flag { dirs(r, 7.0, -4.0) } else { dirs(r, 3.0, 2.0) });
        } else if flag6 {
            add(dirs(r, -2.0, 0.0));
        } else if flag5 {
            add(if flag { dirs(r, 14.0, -10.0) } else { dirs(r, 3.0, 2.0) });
        } else if flag10 {
            add(if flag { dirs(r, 4.0, 0.0) } else { dirs(r, 1.0, 0.0) });
        } else if flag8 {
            add(dirs(r, 6.0, 0.0));
        } else if flag7 {
            add(if flag { dirs(r, -6.0, 6.0) } else { dirs(r, -10.0, 10.0) });
        } else if flag12 {
            add(dirs(r, 4.0, -4.0));
        } else if flag15 {
            add(dirs(r, 6.0, 0.0));
        } else if flag13 && !flag {
            add(dirs(r, 1.0, 4.0));
        } else if flag14 {
            if flag && h.type_ == 186 {
                let c = r.center();
                add(rotated_by(-4.0, 0.0, to_rotation(pos.0 - c.0, pos.1 - c.1) as f64));
            } else {
                add(dirs(r, 6.0, 0.0));
            }
        } else if flag9 {
            match num {
                2 => add(dirs(r, 10.0, -10.0)),
                3 => add(dirs(r, 8.0, 0.0)),
                4 => add(dirs(r, 2.0, 2.0)),
                _ => {}
            }
        } else if flag11 {
            match num {
                2 => add(dirs(r, -10.0, 0.0)),
                3 | 4 => add(dirs(r, 10.0, 0.0)),
                _ => {}
            }
        } else if flag3 {
            add(dirs(r, 4.0, 0.0));
        } else {
            match num {
                1 => add(dirs(r, 1.0, -1.0)),
                2 => add(dirs(r, 4.0, 2.0)),
                3 => add(dirs(r, 2.0, 0.0)),
                _ => {}
            }
        }
    }
    Ok((pos.0 + zero.0, pos.1 + zero.1))
}

/// `ApplyHeadOffsetFromMount(ref pos)`: `frame` is `mount.Frame`.
fn head_offset_from_mount(r: &PlayerRecord, f: &PlayerFacts, frame: i32, pos: (f32, f32)) -> (f32, f32) {
    if !f.mount_active() {
        return pos;
    }
    let (vector, extra) = match f.mount_type {
        61 => (dirs(r, -2.0, 20.0), None),
        56 => (
            dirs(r, 6.0, 18.0),
            match frame {
                1 | 2 | 6..=9 => Some(dirs(r, 0.0, 2.0)),
                _ => None,
            },
        ),
        55 => (
            dirs(r, 0.0, 18.0),
            match frame {
                1 => Some(dirs(r, -2.0, 0.0)),
                2 | 3 => Some(dirs(r, -4.0, -2.0)),
                4..=11 | 15 => Some(dirs(r, 4.0, 2.0)),
                12 | 13 => Some(dirs(r, 6.0, 0.0)),
                14 => Some(dirs(r, 6.0, 2.0)),
                _ => None,
            },
        ),
        54 => (
            dirs(r, 23.0, -8.0),
            match frame {
                5 => Some(dirs(r, 0.0, 4.0)),
                6 => Some(dirs(r, 2.0, 2.0)),
                7 => Some(dirs(r, 2.0, 0.0)),
                8 | 9 | 11 | 12 | 13 | 15..=20 => Some(dirs(r, 4.0, 4.0)),
                10 | 14 => Some(dirs(r, 4.0, 2.0)),
                _ => None,
            },
        ),
        _ => ((0.0, 0.0), None),
    };
    let vector = match extra {
        Some(v) => (vector.0 + v.0, vector.1 + v.1),
        None => vector,
    };
    (pos.0 + vector.0, pos.1 + vector.1)
}

// ---------------------------------------------------------------------------------------------------------------------
// Entries with host calls.

/// `ApplyItemPositionOffsetFromMount(ref Vector2 pos)` (pristine 52105).
fn apply_item_position_offset_from_mount(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let pos = ArgReader::args(state).vec2()?;
    match (state.phase, host) {
        (PH_START, None) => {
            if !state.facts.mount_active() {
                return finish(state, OutWriter::done().vec2(pos).build()?);
            }
            yield_at(state, PH_FACTS, facts_command(-1))
        }
        (PH_FACTS, Some(h)) => {
            store_facts(state, h);
            let ex = Extra::load(state);
            let out = item_position_offset_from_mount(&state.record, &state.facts, ctx, held_row(state), ex.frame, pos)?;
            finish(state, OutWriter::done().vec2(out).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `ApplyHeadOffsetFromMount(ref Vector2 pos)` (pristine 52264).
fn apply_head_offset_from_mount(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    let pos = ArgReader::args(state).vec2()?;
    match (state.phase, host) {
        (PH_START, None) => {
            if !state.facts.mount_active() {
                return finish(state, OutWriter::done().vec2(pos).build()?);
            }
            yield_at(state, PH_FACTS, facts_command(-1))
        }
        (PH_FACTS, Some(h)) => {
            store_facts(state, h);
            let ex = Extra::load(state);
            let out = head_offset_from_mount(&state.record, &state.facts, ex.mount_frame, pos);
            finish(state, OutWriter::done().vec2(out).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `GetArmPosition()` (pristine 51294): `RotatedRelativePoint(pos)` is reflected CALL 519.
fn get_arm_position(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (PH_START, None) => yield_at(state, PH_FACTS, facts_command(-1)),
        (PH_FACTS, Some(h)) => {
            store_facts(state, h);
            let ex = Extra::load(state);
            let frame = ex.frame;
            let (r, f) = (&state.record, &state.facts);
            let k = usize::try_from(frame[1] / 56).map_err(|_| PLAYER_ERR_BAD_STATE)?;
            let o = *OFFSETS_PLAYER_ONHAND.get(k).ok_or(PLAYER_ERR_BAD_STATE)?;
            let mut v = (o.0 * 2.0, o.1 * 2.0);
            if r.direction != 1 {
                v.0 = frame[2] as f32 - v.0;
            }
            if r.grav_dir != 1.0 {
                v.1 = frame[3] as f32 - v.1;
            }
            let base_height = (r.height - f.height_offset_boost()) as f32;
            v.0 -= vector_div((frame[2] - r.width) as f32, 2.0);
            v.1 -= vector_div(frame[3] as f32 - base_height, 2.0);
            let mc = mounted_center(r, f);
            let mut pos = (mc.0 - vector_div(r.width as f32, 2.0) + v.0, mc.1 - vector_div(base_height, 2.0) + v.1);
            if f.mount_active() && f.mount_type == 52 {
                pos.1 -= f.mount_player_offset_hitbox as f32;
                pos = (pos.0 + (12 * r.direction) as f32, pos.1 + -12.0);
            }
            let pos = item_position_offset_from_mount(r, f, ctx, held_row(state), frame, pos)?;
            // Plan 72 10b-8 last stop: RotatedRelativePoint native unless sitting or sleeping (the CALL then; was always the CALL 519).
            if let Some(ret) = super::u63_small::rotated_relative_point(&state.record, &state.facts, pos, false, true, 0) {
                return finish(state, OutWriter::done().vec2(ret).build()?);
            }
            let c = OutWriter::call(PLAYER_CALL_ROTATED_RELATIVE_POINT).vec2(pos).bool(false).bool(true).int(0).build()?;
            yield_at(state, PH_ROTATED, c)
        }
        (PH_ROTATED, Some(h)) => {
            let ret = ArgReader::outputs(h).vec2()?;
            finish(state, OutWriter::done().vec2(ret).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// The arguments of the two style entries: (mountOffset, sItem row, heldItemFrame).
fn style_args(state: &PlayerState) -> Result<(f32, i32, [i32; 4]), i32> {
    let mut a = ArgReader::args(state);
    Ok((a.float()?, a.item()?, a.rect()?))
}

/// `ItemCheck_ApplyUseStyle(float mountOffset, Item sItem, Rectangle heldItemFrame)` (pristine 51378).
fn apply_use_style(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let (mount_offset, row, frame) = style_args(state)?;
    let item = ctx.item(row).ok_or(PLAYER_ERR_TABLE)?;
    match (state.phase, host) {
        (PH_START, None) => yield_at(state, PH_FACTS, facts_command(item.record.type_)),
        (PH_FACTS, Some(h)) => {
            store_facts(state, h);
            let ex = Extra::load(state);
            if ex.ded_serv() {
                return finish(state, done());
            }
            let s = item.record;
            if s.use_style == 1 && state.record.is_display_doll_or_inanimate != 0 && s.type_ > -1 && item.set(PLAYER_ITEM_SET_USES_HAND_POSITION_ON_DISPLAY_DOLLS) {
                return yield_at(state, PH_HAND, service(U15_HAND_POSITION));
            }
            if s.use_style == 16 {
                // bool flag2 = pulley; pulley = false; ItemCheck_ApplyHoldStyle(..); pulley = flag2;
                state.locals[L_PULLEY] = state.record.pulley as i32;
                state.record.pulley = 0;
                let c = OutWriter::call_entry(PLAYER_ENTRY_APPLY_HOLD_STYLE).float(mount_offset).item(row).rect(frame).build()?;
                return yield_at(state, PH_HOLD_CALL, c);
            }
            use_style_run(state, ctx, rng, mount_offset, &item, frame)
        }
        (PH_HAND, Some(h)) => {
            state.locals_f[LF_HAND] = h.floats[0];
            state.locals_f[LF_HAND + 1] = h.floats[1];
            use_style_run(state, ctx, rng, mount_offset, &item, frame)
        }
        (PH_HOLD_CALL, Some(_)) => {
            state.record.pulley = state.locals[L_PULLEY] as u8;
            finish(state, done())
        }
        (PH_FLUSH, Some(_)) => flush(state, ctx, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn use_style_run(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, mount_offset: f32, item: &PlayerItemRow, frame: [i32; 4]) -> Result<PlayerCommand, i32> {
    let ex = Extra::load(state);
    let mut q = Queue::default();
    let facts = state.facts;
    let wind = state.input.wind_speed_current;
    use_style_pass(&mut state.record, &facts, &ex, item, mount_offset, frame, wind, rng, &mut q)?;
    q.save(state);
    flush(state, ctx, done())
}

/// The native body of `ItemCheck_ApplyUseStyle` after the `Main.dedServ` return (style 16 is the entry CALL above).
#[allow(clippy::too_many_arguments)]
fn use_style_pass(r: &mut PlayerRecord, f: &PlayerFacts, ex: &Extra, item: &PlayerItemRow, mount_offset: f32, frame: [i32; 4], wind: f32, rng: &mut UnifiedRandom, q: &mut Queue) -> Result<(), i32> {
    let s = item.record;
    let t = s.type_;
    let dir = r.direction;
    let dirf = dir as f32;
    let anim = r.item_animation;
    let amax = r.item_animation_max;
    let (fw, fh) = (frame[2], frame[3]);
    let doll = r.is_display_doll_or_inanimate != 0;
    let swing_rotation = |anim: i32, amax: i32| (anim as f32 / amax as f32 - 0.5) * (-dir) as f32 * 3.5 - dirf * 0.3;
    match s.use_style {
        1 => {
            if doll && t > -1 && item.set(PLAYER_ITEM_SET_USES_HAND_POSITION_ON_DISPLAY_DOLLS) {
                (r.item_location_x, r.item_location_y) = ex.hand;
                r.item_rotation = swing_rotation(anim, amax);
            } else if t > -1 && ex.claw()? {
                let x0 = r.position_x + r.width as f32 * 0.5;
                if (anim as f64) < amax as f64 * 0.333 {
                    let num = 10.0;
                    r.item_location_x = x0 + (fw as f32 * 0.5 - num) * dirf;
                    r.item_location_y = r.position_y + 26.0 + mount_offset;
                } else if (anim as f64) < amax as f64 * 0.666 {
                    let num2 = 8.0;
                    r.item_location_x = x0 + (fw as f32 * 0.5 - num2) * dirf;
                    let num2 = 24.0;
                    r.item_location_y = r.position_y + num2 + mount_offset;
                } else {
                    let num3 = 6.0;
                    r.item_location_x = x0 - (fw as f32 * 0.5 - num3) * dirf;
                    let num3 = 20.0;
                    r.item_location_y = r.position_y + num3 + mount_offset;
                }
                r.item_rotation = swing_rotation(anim, amax);
            } else {
                let x0 = r.position_x + r.width as f32 * 0.5;
                let big = t == 2330 || t == 2320 || t == 2341;
                let zero;
                if (anim as f64) < amax as f64 * 0.333 {
                    let mut num4 = 10.0f32;
                    if fw > 32 {
                        num4 = 14.0;
                    }
                    if fw >= 52 {
                        num4 = 24.0;
                    }
                    if fw >= 64 {
                        num4 = 28.0;
                    }
                    if fw >= 92 {
                        num4 = 38.0;
                    }
                    if big {
                        num4 += 8.0;
                    }
                    if t == 671 {
                        num4 += 12.0;
                    }
                    r.item_location_x = x0 + (fw as f32 * 0.5 - num4) * dirf;
                    r.item_location_y = r.position_y + 24.0 + mount_offset;
                    zero = (-4.0f32, 1.0f32);
                } else if (anim as f64) < amax as f64 * 0.666 {
                    let mut num5 = 10.0f32;
                    if fw > 32 {
                        num5 = 18.0;
                    }
                    if fw >= 52 {
                        num5 = 24.0;
                    }
                    if fw >= 64 {
                        num5 = 28.0;
                    }
                    if fw >= 92 {
                        num5 = 38.0;
                    }
                    if big {
                        num5 += 4.0;
                    }
                    if t == 671 {
                        num5 += 6.0;
                    }
                    r.item_location_x = x0 + (fw as f32 * 0.5 - num5) * dirf;
                    num5 = 10.0;
                    if fh > 32 {
                        num5 = 8.0;
                    }
                    if fh > 52 {
                        num5 = 12.0;
                    }
                    if fh > 64 {
                        num5 = 14.0;
                    }
                    if big {
                        num5 += 4.0;
                    }
                    if t == 671 {
                        num5 += 10.0;
                    }
                    r.item_location_y = r.position_y + num5 + mount_offset;
                    zero = (-6.0, -4.0);
                } else {
                    let mut num6 = 6.0f32;
                    if fw > 32 {
                        num6 = 14.0;
                    }
                    if fw >= 48 {
                        num6 = 18.0;
                    }
                    if fw >= 52 {
                        num6 = 24.0;
                    }
                    if fw >= 64 {
                        num6 = 28.0;
                    }
                    if fw >= 92 {
                        num6 = 38.0;
                    }
                    if big {
                        num6 += 4.0;
                    }
                    if t == 671 {
                        num6 += 8.0;
                    }
                    r.item_location_x = x0 - (fw as f32 * 0.5 - num6) * dirf;
                    num6 = 10.0;
                    if fh > 32 {
                        num6 = 10.0;
                    }
                    if fh > 52 {
                        num6 = 12.0;
                    }
                    if fh > 64 {
                        num6 = 14.0;
                    }
                    if big {
                        num6 += 4.0;
                    }
                    if t == 671 {
                        num6 += 8.0;
                    }
                    r.item_location_y = r.position_y + num6 + mount_offset;
                    zero = (4.0, -2.0);
                }
                if t > -1 && item.set(PLAYER_ITEM_SET_USES_BETTER_MELEE_ITEM_LOCATION) {
                    let d = dirs(r, zero.0, zero.1);
                    r.item_location_x += d.0;
                    r.item_location_y += d.1;
                }
                r.item_rotation = swing_rotation(anim, amax);
            }
            flip_style(r);
        }
        7 => {
            r.item_rotation = anim as f32 / amax as f32 * dirf * 2.0 + -1.4 * dirf;
            let rot = r.item_rotation;
            let x0 = r.position_x + r.width as f32 * 0.5;
            if (anim as f64) < amax as f64 * 0.5 {
                r.item_location_x = x0 + (fw as f32 * 0.5 - 9.0 - rot * 12.0 * dirf) * dirf;
                r.item_location_y = r.position_y + 38.0 + rot * dirf * 4.0 + mount_offset;
            } else {
                r.item_location_x = x0 + (fw as f32 * 0.5 - 9.0 - rot * 16.0 * dirf) * dirf;
                r.item_location_y = r.position_y + 38.0 + rot * dirf + mount_offset;
            }
            flip_style(r);
        }
        9 => {
            let num7 = anim as f32 / amax as f32;
            let t1 = 1.0 - num7;
            let t1 = get_lerp_value(0.0, 0.7, t1, true);
            r.item_rotation = t1 * (-dir) as f32 * 2.0 + 0.7 * dirf;
            let mc = mounted_center(r, f);
            (r.item_location_x, r.item_location_y) = (mc.0 + (dir * 10) as f32 * (anim as f32 / amax as f32), mc.1 + 0.0);
            let num8 = 8.0f32;
            let num9 = 7.0f32;
            let num10 = PI * 2.0 / 5.0;
            let mut num11 = (0.0 - num10) * 0.5 + (1.0 - t1) * num10;
            num11 += PI / 10.0;
            let c = r.center();
            let rv = rot_vec(num11);
            let vector = (c.0 + dirf * num8 + rv.0 * num9 * dirf, c.1 + 0.0 + rv.1 * num9 * 1.0);
            (r.item_location_x, r.item_location_y) = vector;
            let mut num12 = num11 - PI / 2.0;
            if dir == -1 {
                num12 = 0.0 - num12;
            }
            q.arm(true, STRETCH_FULL, num12)?;
            let hand = front_hand_position(r, f, STRETCH_FULL, num12);
            let mc = mounted_center(r, f);
            let k = lerp(1.5, 1.2, t1);
            let mut loc = (hand.0 - mc.0, hand.1 - mc.1);
            loc = (loc.0 * k, loc.1 * k);
            loc = (loc.0 + mc.0, loc.1 + mc.1);
            loc.0 += dirf * lerp(8.0, 2.0, t1);
            (r.item_location_x, r.item_location_y) = loc;
            flip_style(r);
        }
        6 => {
            let mut num13 = 1.0 - anim as f32 / amax as f32;
            num13 *= 6.0;
            if num13 > 1.0 {
                num13 = 1.0;
            }
            r.item_rotation = (1.0 - num13) * dirf * 2.0 - 1.4 * dirf;
            let rot = r.item_rotation;
            let x0 = r.position_x + r.width as f32 * 0.5;
            if num13 >= 0.5 {
                r.item_location_x = x0 + (fw as f32 * 0.5 - 9.0 - rot * 12.0 * dirf) * dirf;
                r.item_location_y = r.position_y + 38.0 + rot * dirf * 4.0 + mount_offset;
            } else {
                r.item_location_x = x0 + (fw as f32 * 0.5 - 9.0 - rot * 16.0 * dirf) * dirf;
                r.item_location_y = r.position_y + 38.0 + rot * dirf + mount_offset;
            }
            flip_style(r);
        }
        2 => {
            let mc = mounted_center(r, f);
            let v = rotated_by((10 * dir) as f32, -10.0, (r.item_rotation + PI / 4.0 * dirf) as f64);
            (r.item_location_x, r.item_location_y) = (mc.0 + v.0, mc.1 + v.1);
            let num14 = 1.0 - anim as f32 / amax as f32;
            let mut stretch = STRETCH_FULL;
            if num14 > 0.25 && num14 <= 0.5 {
                stretch = STRETCH_THREE_QUARTERS;
            }
            if num14 > 0.5 && num14 <= 0.75 {
                stretch = STRETCH_QUARTER;
            }
            if num14 > 0.75 && num14 <= 1.0 {
                stretch = STRETCH_NONE;
            }
            q.arm(true, stretch, -PI / 2.0 * dirf)?;
            q.arm(false, stretch, -PI / 2.0 * dirf)?;
            let num15 = stretch_reach(stretch);
            (r.item_location_x, r.item_location_y) = (mc.0 + ((num15 + 10 - fw / 2) * dir) as f32, mc.1 + (fh / 2 - 4) as f32);
            flip_style(r);
        }
        11 => {
            let mut num16 = 1.0 - anim as f32 / amax as f32;
            num16 *= 2.0;
            let stretch = swing_stretch(num16);
            q.arm(true, stretch, -PI / 4.0 * dirf)?;
            q.arm(false, STRETCH_FULL, -PI / 16.0)?;
            let num17 = stretch_reach(stretch);
            let mc = mounted_center(r, f);
            (r.item_location_x, r.item_location_y) = (mc.0 + ((num17 + 22 - fw / 2) * dir) as f32, mc.1 + (fh / 2 - 8) as f32);
            flip_style(r);
        }
        3 => {
            if (anim as f64) > amax as f64 * 0.666 {
                r.item_location_x = -1000.0;
                r.item_location_y = -1000.0;
                r.item_rotation = -1.3 * dirf;
            } else {
                r.item_location_x = r.position_x + r.width as f32 * 0.5 + (fw as f32 * 0.5 - 4.0) * dirf;
                r.item_location_y = r.position_y + 24.0 + mount_offset;
                let mut num18 = anim as f32 / amax as f32 * fw as f32 * dirf * adjusted_item_scale(r, &s) * 1.2 - (10 * dir) as f32;
                if num18 > -4.0 && dir == -1 {
                    num18 = -8.0;
                }
                if num18 < 4.0 && dir == 1 {
                    num18 = 8.0;
                }
                r.item_location_x -= num18;
                r.item_rotation = 0.8 * dirf;
                if t == 946 || t == 4707 {
                    r.item_location_x -= (6 * dir) as f32;
                }
            }
            flip_style(r);
        }
        4 => {
            let mut num19 = 0;
            let mut num20 = 0;
            if t == 3601 {
                num19 = 10;
            }
            if t == 5114 {
                num19 = 10;
                num20 = -2;
            }
            if t == 5120 {
                num19 = 10;
            }
            r.item_rotation = 0.0;
            let rot = r.item_rotation;
            r.item_location_x = r.position_x + r.width as f32 * 0.5 + (fw as f32 * 0.5 - 9.0 - rot * 14.0 * dirf - 4.0 - num19 as f32) * dirf;
            r.item_location_y = r.position_y + fh as f32 * 0.5 + 4.0 + mount_offset + num20 as f32;
            flip_style(r);
        }
        5 => {
            if t == 3779 {
                r.item_rotation = 0.0;
                r.item_location_x = r.center().0 + (6 * dir) as f32;
                r.item_location_y = mounted_center(r, f).1 + 6.0;
            } else if t == 4262 {
                r.item_rotation = 0.0;
                r.item_location_x = r.center().0 + (dir * -6) as f32;
                r.item_location_y = mounted_center(r, f).1 - 6.0;
                let mut flag = true;
                if f.mount_active() && f.mount_type >= 0 && mount_dont_hold_items(f.mount_type) {
                    flag = false;
                }
                if flag && rng.next_max(20).map_err(|_| PLAYER_ERR_RNG)? == 0 {
                    let num21 = rng.next_range(570, 573).map_err(|_| PLAYER_ERR_RNG)?;
                    let mut v2 = (r.center().0 + (dir * 30) as f32 - 6.0, r.item_location_y - 30.0);
                    let mut v3 = (wind * 2.0 + dirf * 0.3, -0.5f32);
                    v3.0 *= 1.0 + rng.next_range(-50, 51).map_err(|_| PLAYER_ERR_RNG)? as f32 * 0.01;
                    v3.1 *= 1.0 + rng.next_range(-50, 51).map_err(|_| PLAYER_ERR_RNG)? as f32 * 0.01;
                    if num21 == 572 {
                        v2.0 -= 8.0;
                    }
                    if num21 == 571 {
                        v2.0 -= 4.0;
                    }
                    q.push(PLAYER_CMD_PRESENTATION, U15_GORE, &[num21], &[v2.0, v2.1, v3.0, v3.1])?;
                }
            } else if ex.staff()? {
                let mut num22 = 6.0f32;
                if t == 3476 {
                    num22 = 14.0;
                }
                let mc = mounted_center(r, f);
                let rv = rot_vec(r.item_rotation);
                let add = floor_v((rv.0 * num22 * dirf, rv.1 * num22 * dirf));
                (r.item_location_x, r.item_location_y) = (mc.0 + add.0, mc.1 + add.1);
            } else {
                r.item_location_x = r.position_x + r.width as f32 * 0.5 - (dir * 2) as f32;
                r.item_location_y = mounted_center(r, f).1 - fh as f32 * 0.5;
            }
            if doll || t != 5065 {
                return Ok(());
            }
            let rv = rot_vec(r.item_rotation);
            let v4 = (r.item_location_x + rv.0 * 38.0 * dirf, r.item_location_y + rv.1 * 38.0 * dirf);
            let v5 = (rv.0 * 5.0 * dirf, rv.1 * 5.0 * dirf);
            if anim % 2 == 0 {
                // itemAnimation % 2 == 0 (dust) and % 4 == 0 (particles): both decided again by the C#.
                q.push(PLAYER_CMD_PRESENTATION, U15_PRINCESS_WEAPON, &[anim], &[v4.0, v4.1, v5.0, v5.1])?;
            }
        }
        13 => {
            let mut use_animation = amax;
            if r.item_time_max != 0 {
                use_animation = r.item_time_max;
            }
            if use_animation == 0 {
                use_animation = s.use_animation;
            }
            let m = anim.checked_rem(use_animation).ok_or(PLAYER_ERR_BAD_STATE)?;
            let num24 = 1.0 - m as f32 / use_animation as f32;
            let mut stretch = STRETCH_QUARTER;
            if num24 > 0.33 && num24 <= 0.66 {
                stretch = STRETCH_THREE_QUARTERS;
            }
            if num24 > 0.66 && num24 <= 1.0 {
                stretch = STRETCH_FULL;
            }
            let rotation = r.item_rotation * r.grav_dir - PI / 2.0 * dirf;
            q.arm(true, stretch, rotation)?;
        }
        8 => {
            let ua = s.use_animation;
            let mc = mounted_center(r, f);
            if anim >= ua - 1 && anim <= ua {
                let num25 = to_rotation((10 * dir) as f32, 10.0) + PI / 4.0;
                r.item_rotation = num25;
                if dir == -1 {
                    r.item_rotation += PI / 2.0;
                }
                let mut num26 = -PI / 10.0;
                if dir == -1 {
                    num26 *= -1.0;
                }
                let mut num27 = r.item_rotation - PI / 4.0 + PI;
                if dir == 1 {
                    num27 += PI / 2.0;
                }
                let rotation2 = num27 + num26;
                let rotation3 = num27 - num26;
                let rv = rot_vec(num27 + PI / 2.0);
                let v6 = (rv.0 * -2.0, rv.1 * -2.0);
                (r.item_location_x, r.item_location_y) = floor_v((mc.0 + v6.0, mc.1 + v6.1));
                q.arm(true, STRETCH_FULL, rotation2)?;
                q.arm(false, STRETCH_THREE_QUARTERS, rotation3)?;
            } else if anim > ua {
                let num28 = 0.0 - get_lerp_value(amax as f32, (amax * 5) as f32, anim as f32, true);
                let mut num29 = -PI / 10.0;
                num29 *= 0.0 - num28;
                r.item_rotation = PI / 2.0 * (-dir) as f32 + PI + PI * num28 * (-dir) as f32;
                let num30 = -PI / 5.0 * dirf;
                if dir < 1 {
                    num29 *= -1.0;
                }
                let rotation4 = num30 + num29;
                let rotation5 = num30 - num29;
                let v7 = ((10 * dir) as f32, num28 * -6.0);
                (r.item_location_x, r.item_location_y) = floor_v((mc.0 + v7.0, mc.1 + v7.1));
                q.arm(true, STRETCH_FULL, rotation4)?;
                q.arm(false, STRETCH_THREE_QUARTERS, rotation5)?;
            } else {
                let num31 = 1.0 - anim as f32 / amax as f32;
                let stretch6 = STRETCH_FULL;
                let mut stretch7 = STRETCH_THREE_QUARTERS;
                if num31 > 0.6 {
                    stretch7 = STRETCH_QUARTER;
                }
                let mut num32 = -PI / 10.0;
                if dir == -1 {
                    num32 *= -1.0;
                }
                num32 *= 1.0 - num31 * 2.2;
                r.item_rotation = (num31 * PI * 1.6 + -PI / 2.0) * (-dir) as f32 + PI;
                let mut num33 = (num31 * PI * 0.6 + PI * 2.0 / 5.0) * (-dir) as f32 + PI - PI / 4.0 + PI;
                if dir == 1 {
                    num33 += PI / 2.0;
                }
                let rotation6 = num33 + num32;
                let rotation7 = num33 - num32;
                let k = -5.0 * (1.0 - num31);
                let rv = rot_vec(num33 + PI / 2.0);
                let v8 = (rv.0 * k, rv.1 * k);
                (r.item_location_x, r.item_location_y) = floor_v((mc.0 + v8.0, mc.1 + v8.1));
                q.arm(true, stretch6, rotation6)?;
                q.arm(false, stretch7, rotation7)?;
            }
            flip_for_gravity(r);
        }
        12 => {
            r.item_rotation = 0.0;
            r.item_location_x = mounted_center(r, f).0 - (8 * dir) as f32;
            r.item_location_y = r.position_y + 40.0 + mount_offset;
            let o = headgear_offset(ex.frame)?;
            r.item_location_x += o.0;
            r.item_location_y += o.1;
            let mut num34 = amax as f32;
            if num34 == 0.0 {
                num34 = s.use_animation as f32;
            }
            let mut num35 = 1.0 - anim as f32 / num34;
            num35 *= 2.0;
            let num36 = ((num35 * PI) as f64).cos() as f32 * 0.2;
            let stretch3 = swing_stretch(num35);
            q.arm(true, stretch3, (-PI / 4.0 + num36) * dirf)?;
            q.arm(false, STRETCH_QUARTER, (-PI / 4.0 - num36 * 0.5) * dirf)?;
            flip_for_gravity(r);
            if doll || t != 4715 || stretch3 != STRETCH_THREE_QUARTERS {
                return Ok(());
            }
            let v10 = (r.item_location_x + fw as f32 * dirf * 0.3, r.item_location_y + (-fh) as f32 * r.grav_dir * 0.3);
            q.push(PLAYER_CMD_PRESENTATION, U15_DUST_4715, &[], &[v10.0, v10.1])?;
        }
        14 => {
            // `if (!Main.dedServ)`: the entry returned already on a server.
            r.item_rotation = 0.0;
            r.item_location_x = r.center().0 + (6 * dir) as f32;
            r.item_location_y = r.position_y + 40.0 + mount_offset - 8.0;
            let o = headgear_offset(ex.frame)?;
            r.item_location_x += o.0;
            r.item_location_y += o.1;
            q.arm(false, STRETCH_FULL, PI * -3.0 / 4.0 * dirf)?;
            flip_for_gravity(r);
        }
        15 => {
            r.item_rotation = 0.0;
            r.item_location_x = r.center().0 + (6 * dir) as f32;
            r.item_location_y = r.position_y + 30.0 + mount_offset - 2.0;
            let o = headgear_offset(ex.frame)?;
            r.item_location_x += o.0;
            r.item_location_y += o.1;
            if t == 6154 {
                r.item_location_x += (dir * -4) as f32;
                r.item_location_y += 4.0;
            }
            q.arm(false, STRETCH_THREE_QUARTERS, PI * -2.0 / 5.0 * dirf)?;
            q.arm(true, STRETCH_FULL, PI * -2.0 / 5.0 * dirf)?;
            flip_for_gravity(r);
        }
        _ => {}
    }
    Ok(())
}

/// The arm reach of use styles 2 and 11 (`num15` / `num17`).
fn stretch_reach(stretch: i32) -> i32 {
    match stretch {
        STRETCH_FULL => 8,
        STRETCH_THREE_QUARTERS => 6,
        STRETCH_QUARTER => 4,
        STRETCH_NONE => 2,
        _ => 8,
    }
}

/// The out-and-back stretch of use styles 11 and 12 over `n` in 0..=2.
fn swing_stretch(n: f32) -> i32 {
    let mut s = STRETCH_FULL;
    if n > 0.25 && n <= 0.5 {
        s = STRETCH_THREE_QUARTERS;
    }
    if n > 0.5 && n <= 0.75 {
        s = STRETCH_QUARTER;
    }
    if n > 0.75 && n <= 1.25 {
        s = STRETCH_NONE;
    }
    if n > 1.25 && n <= 1.5 {
        s = STRETCH_QUARTER;
    }
    if n > 1.5 && n <= 1.75 {
        s = STRETCH_THREE_QUARTERS;
    }
    if n > 1.75 && n <= 2.0 {
        s = STRETCH_FULL;
    }
    s
}

/// `ItemCheck_ApplyHoldStyle(float mountOffset, Item sItem, Rectangle heldItemFrame)` (pristine 50931).
fn apply_hold_style(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let (mount_offset, row, frame) = style_args(state)?;
    let item = ctx.item(row).ok_or(PLAYER_ERR_TABLE)?;
    match (state.phase, host) {
        (PH_START, None) => yield_at(state, PH_FACTS, facts_command(-1)),
        (PH_FACTS, Some(h)) => {
            store_facts(state, h);
            let ex = Extra::load(state);
            let r = &state.record;
            let f = &state.facts;
            if f.helper(PLAYER_HELPER_PETTING) {
                let dir = r.direction as f32;
                let (stretch, rotation) = if f.mount_active() && matches!(f.mount_type, 62..=65) {
                    let num = r.misc_counter % 14 / 7;
                    let stretch = if num == 1 { STRETCH_FULL } else { STRETCH_THREE_QUARTERS };
                    let num2 = 0.36f32;
                    (stretch, PI * -2.0 * num2 * dir)
                } else {
                    let num3 = r.misc_counter % 14 / 7;
                    let stretch = if num3 == 1 { STRETCH_FULL } else { STRETCH_THREE_QUARTERS };
                    let mut num4 = 0.3f32;
                    if ex.has(FACT_PET_SMALL) {
                        num4 = 0.2;
                    }
                    (stretch, PI * -2.0 * num4 * dir)
                };
                let c = OutWriter::call(PLAYER_CALL_SET_COMPOSITE_ARM_BACK).bool(true).int(stretch).float(rotation).build()?;
                return yield_at(state, PH_PETTING_ARM, c);
            }
            hold_style_prefetch(state, ctx, rng, mount_offset, row, &item, frame)
        }
        (PH_PETTING_ARM, Some(_)) => hold_style_prefetch(state, ctx, rng, mount_offset, row, &item, frame),
        (PH_ROTATED, Some(h)) => {
            let out = ArgReader::outputs(h).vec2()?;
            state.locals_f[LF_ROTATED] = out.0;
            state.locals_f[LF_ROTATED + 1] = out.1;
            hold_style_run(state, ctx, rng, mount_offset, row, &item, frame)
        }
        (PH_CAMPFIRE, Some(h)) => {
            state.locals[L_CAMPFIRE] = (h.bool_value != 0) as i32;
            hold_style_run(state, ctx, rng, mount_offset, row, &item, frame)
        }
        (PH_FLUSH, Some(_)) => flush(state, ctx, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// The hold style's answered calls after the petting arm: the flare gun's `RotateRelativePoint(ref x, ref y)` and the
/// marshmallow's campfire test. Both read only state the style has not written yet.
fn hold_style_prefetch(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, mount_offset: f32, row: i32, item: &PlayerItemRow, frame: [i32; 4]) -> Result<PlayerCommand, i32> {
    let ex = Extra::load(state);
    let r = &state.record;
    let f = &state.facts;
    let s = item.record;
    if can_visually_hold_item(r, f, &s) && s.hold_style == 1 && r.pulley == 0 && !ex.ded_serv() {
        let dir = r.direction;
        if s.type_ == 930 {
            let mut x = r.position_x + (r.width / 2) as f32 + (38 * dir) as f32;
            if dir == 1 {
                x -= 10.0;
            }
            let mut y = mounted_center(r, f).1 - 4.0 * r.grav_dir;
            if r.grav_dir == -1.0 {
                y -= 8.0;
            }
            let c = OutWriter::call(PLAYER_CALL_ROTATE_RELATIVE_POINT).float(x).float(y).build()?;
            return yield_at(state, PH_ROTATED, c);
        }
        if s.type_ == 968 && (r.who_am_i == state.input.my_player) & (r.is_display_doll_or_inanimate == 0) {
            let loc_x = r.position_x + r.width as f32 * 0.5 + (8 * dir) as f32;
            let num7 = (loc_x + frame[2] as f32 * 0.8 * dir as f32) as i32 / 16;
            let num8 = (r.item_location_y + mount_offset + (frame[3] / 2) as f32) as i32 / 16;
            let mut c = service(U15_CAMPFIRE_AT);
            c.ints[1] = num7;
            c.ints[2] = num8;
            return yield_at(state, PH_CAMPFIRE, c);
        }
    }
    hold_style_run(state, ctx, rng, mount_offset, row, item, frame)
}

fn hold_style_run(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, mount_offset: f32, row: i32, item: &PlayerItemRow, frame: [i32; 4]) -> Result<PlayerCommand, i32> {
    let ex = Extra::load(state);
    let mut q = Queue::default();
    let facts = state.facts;
    let my_player = state.input.my_player;
    let mut r = state.record;
    hold_style_pass(&mut r, &facts, ctx, my_player, &ex, row, item, mount_offset, frame, rng, &mut q)?;
    state.record = r;
    q.save(state);
    flush(state, ctx, done())
}

/// The native body of `ItemCheck_ApplyHoldStyle` after the petting arm.
#[allow(clippy::too_many_arguments)]
fn hold_style_pass(r: &mut PlayerRecord, f: &PlayerFacts, ctx: &PlayerContext, my_player: i32, ex: &Extra, row: i32, item: &PlayerItemRow, mount_offset: f32, frame: [i32; 4], rng: &mut UnifiedRandom, q: &mut Queue) -> Result<(), i32> {
    let s = item.record;
    let t = s.type_;
    let flag = r.is_display_doll_or_inanimate == 0;
    if !can_visually_hold_item(r, f, &s) {
        return Ok(());
    }
    let dir = r.direction;
    let dirf = dir as f32;
    let (fw, fh) = (frame[2], frame[3]);
    let ded = ex.ded_serv();
    let pulley = r.pulley != 0;
    let x0 = |r: &PlayerRecord| r.position_x + r.width as f32 * 0.5;
    match s.hold_style {
        1 if !pulley => {
            if ded {
                r.item_location_x = x0(r) + 20.0 * dirf;
            } else if t == 930 {
                r.item_location_x = x0(r) - (2 * dir) as f32;
                let (x, y) = ex.rotated;
                let mut num5 = 0;
                for i in 54..58 {
                    let it = ctx.item_record(i).ok_or(PLAYER_ERR_TABLE)?;
                    if it.stack > 0 && it.ammo == 931 {
                        num5 = it.type_;
                        break;
                    }
                }
                if num5 == 0 {
                    for j in 0..54 {
                        let it = ctx.item_record(j).ok_or(PLAYER_ERR_TABLE)?;
                        if it.stack > 0 && it.ammo == 931 {
                            num5 = it.type_;
                            break;
                        }
                    }
                }
                num5 = match num5 {
                    931 => 127,
                    1614 => 187,
                    5377 => 169,
                    5378 => 75,
                    5379 => 66,
                    5380 => 310,
                    other => other,
                };
                if num5 > 0 {
                    q.push(PLAYER_CMD_PRESENTATION, U15_FLARE_DUST, &[num5], &[x, y + r.gfx_off_y])?;
                }
            } else if t == 968 {
                r.item_location_x = x0(r) + (8 * dir) as f32;
                if (r.who_am_i == my_player) & flag {
                    if ex.campfire {
                        r.misc_timer += 1;
                        if rng.next_max(5).map_err(|_| PLAYER_ERR_RNG)? == 0 {
                            r.misc_timer += 1;
                        }
                        if r.misc_timer > 900 {
                            r.misc_timer = 0;
                            q.push(PLAYER_CMD_SERVICE, U15_QUICK_SPAWN_MARSHMALLOW, &[row], &[])?;
                            q.push(Q_DEC_STACK as u16, row, &[], &[])?;
                            if f.selected_item == 58 {
                                q.push(PLAYER_CMD_SERVICE, U15_MOUSE_ITEM_USE_ONE, &[], &[])?;
                            }
                        }
                    } else {
                        r.misc_timer = 0;
                    }
                }
            } else if t == 856 {
                r.item_location_x = x0(r) + (4 * dir) as f32;
            } else if s.fishing_pole > 0 {
                r.item_location_x = x0(r) + ((fw as f32 * 0.18) as i32 * dir) as f32;
            } else {
                r.item_location_x = x0(r) + (fw as f32 * 0.5 + 2.0) * dirf;
                if t == 282 || t == 286 || t == 3112 || t == 4776 || t == 5643 {
                    r.item_location_x -= (dir * 2) as f32;
                    r.item_location_y += 4.0;
                } else if t == 3002 {
                    r.item_location_x -= (4 * dir) as f32;
                    r.item_location_y += 2.0;
                }
            }
            r.item_location_y = r.position_y + 24.0 + mount_offset;
            if t == 1304 {
                r.item_location_x = x0(r) + (6 * dir) as f32;
                r.item_location_y += 2.0;
            }
            if t == 856 {
                r.item_location_y = r.position_y + 34.0 + mount_offset;
            }
            if t == 930 {
                r.item_location_y = r.position_y + 9.0 + mount_offset;
            }
            let c = r.center();
            if s.fishing_pole > 0 {
                r.item_location_y += 4.0;
            } else if t == 3476 {
                r.item_location_x = c.0 + (14 * dir) as f32;
                r.item_location_y = mounted_center(r, f).1;
            } else if t == 3779 {
                r.item_location_x = c.0 + (6 * dir) as f32;
                r.item_location_y = mounted_center(r, f).1 + 6.0;
            } else if t == 4952 {
                r.item_location_x = c.0 + (2 * dir) as f32;
                r.item_location_y = mounted_center(r, f).1 + 26.0;
            } else if t == 353 {
                r.item_location_x = c.0 + (6 * dir) as f32;
                r.item_location_y = mounted_center(r, f).1 + 11.0;
            } else if item.set(PLAYER_ITEM_SET_IS_FOOD) {
                r.item_location_x = c.0 + (4 * dir) as f32;
                r.item_location_y = mounted_center(r, f).1 + (fh / 2) as f32;
            } else if t == 4049 && r.stealth >= 1.0 && rng.next_max(4).map_err(|_| PLAYER_ERR_RNG)? == 0 {
                q.push(PLAYER_CMD_PRESENTATION, U15_STEALTH_DUST, &[], &[c.0 + (dir * 23) as f32, c.1 + r.grav_dir * 6.0])?;
            }
            r.item_rotation = 0.0;
            if r.grav_dir == -1.0 {
                r.item_rotation = 0.0 - r.item_rotation;
                r.item_location_y = r.position_y + r.height as f32 + (r.position_y - r.item_location_y) + mount_offset;
                if t == 930 {
                    r.item_location_y -= 24.0;
                }
            }
        }
        2 if !pulley => {
            if t == 946 || t == 4707 {
                r.item_rotation = 0.0;
                r.item_location_x = x0(r) - (16 * dir) as f32;
                r.item_location_y = r.position_y + 22.0 + mount_offset;
                if flag {
                    r.fall_start = (r.position_y / 16.0) as i32;
                }
                if r.grav_dir == -1.0 {
                    r.item_rotation = 0.0 - r.item_rotation;
                    r.item_location_y = r.position_y + r.height as f32 + (r.position_y - r.item_location_y);
                    if r.velocity_y < -2.0 && r.control_down == 0 {
                        r.velocity_y = -2.0;
                    }
                } else if r.velocity_y > 2.0 && r.control_down == 0 {
                    r.velocity_y = 2.0;
                }
            } else {
                r.item_location_x = x0(r) + (6 * dir) as f32;
                r.item_location_y = r.position_y + 16.0 + mount_offset;
                r.item_rotation = 0.79 * (-dir) as f32;
                flip_style(r);
            }
        }
        3 if !pulley => {
            if !ded {
                r.item_location_x = x0(r) - (dir * 2) as f32;
                r.item_location_y = mounted_center(r, f).1 - fh as f32 * 0.5;
                r.item_rotation = 0.0;
            }
        }
        4 => {
            if !ded {
                let num9 = to_rotation((10 * dir) as f32, 10.0) + PI / 4.0;
                r.item_rotation = num9;
                if dir == -1 {
                    r.item_rotation += PI / 2.0;
                }
                let mut num10 = -PI / 10.0;
                if dir == -1 {
                    num10 *= -1.0;
                }
                let mut num11 = r.item_rotation - PI / 4.0 + PI;
                if dir == 1 {
                    num11 += PI / 2.0;
                }
                let rotation = num11 + num10;
                let rotation2 = num11 - num10;
                let rv = rot_vec(num11 + PI / 2.0);
                let v = (rv.0 * 2.0, rv.1 * 2.0);
                let mc = floor_v(mounted_center(r, f));
                (r.item_location_x, r.item_location_y) = (mc.0 + v.0, mc.1 + v.1);
                q.arm(true, STRETCH_FULL, rotation)?;
                q.arm(false, STRETCH_THREE_QUARTERS, rotation2)?;
                flip_for_gravity(r);
            }
        }
        5 if !pulley => {
            if !ded {
                r.item_rotation = 0.0;
                r.item_location_x = r.center().0 - (8 * dir) as f32;
                r.item_location_y = r.position_y + 40.0 + mount_offset;
                let o = headgear_offset(ex.frame)?;
                r.item_location_x += o.0;
                r.item_location_y += o.1;
                q.arm(false, STRETCH_QUARTER, -PI / 4.0 * dirf)?;
                q.arm(true, STRETCH_FULL, -0.39269912 * dirf)?;
                flip_for_gravity(r);
            }
        }
        6 if !pulley => {
            if !ded {
                r.item_rotation = 0.0;
                r.item_location_x = r.center().0 + (8 * dir) as f32;
                r.item_location_y = r.position_y + 40.0 + mount_offset - 2.0;
                let o = headgear_offset(ex.frame)?;
                r.item_location_x += o.0;
                r.item_location_y += o.1;
                q.arm(false, STRETCH_THREE_QUARTERS, PI * -3.0 / 5.0 * dirf)?;
                flip_for_gravity(r);
            }
        }
        8 => {
            r.item_rotation = 0.0;
            r.item_location_x = r.center().0 + (6 * dir) as f32;
            r.item_location_y = r.position_y + 30.0 + mount_offset - 2.0;
            let o = headgear_offset(ex.frame)?;
            r.item_location_x += o.0;
            r.item_location_y += o.1;
            q.arm(false, STRETCH_THREE_QUARTERS, PI * -2.0 / 5.0 * dirf)?;
            q.arm(true, STRETCH_FULL, PI * -2.0 / 5.0 * dirf)?;
            flip_for_gravity(r);
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};

    fn player() -> PlayerRecord {
        PlayerRecord { direction: 1, grav_dir: 1.0, width: 20, height: 42, position_x: 100.0, position_y: 200.0, spectating: -1, ..PlayerRecord::default() }
    }

    fn facts_answer(flags: i32, frame: [i32; 4], mount_frame: i32) -> PlayerHostResult {
        let mut h = PlayerHostResult { int_value: flags, ..PlayerHostResult::default() };
        let mut ints = [0; 8];
        ints[..4].copy_from_slice(&frame);
        ints[4] = mount_frame;
        h.ints = ints;
        h
    }

    #[test]
    fn small_entries() {
        let mut items = item_table();
        items[0].record.scale = 1.0;
        items[0].record.melee = 1;
        let record = PlayerRecord { melee_scale_glove: 1, ..player() };
        let (facts, input) = (PlayerFacts::default(), PlayerWorldInput::default());
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE, OutWriter::done().item(0).build().unwrap(), record, facts, input, &mut items);
        assert_eq!(({ c.kind }, { c.floats }[0]), (PLAYER_CMD_DONE, 1.1));
        let args = OutWriter::done().float(1.0).vec2((0.0, 0.0)).vec2((700.0, 0.0)).build().unwrap();
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_APPLY_RANGE_COMPENSATION, args, record, facts, input, &mut items);
        assert_eq!(({ c.floats }[0], { c.floats }[1]), (0.0, -700.0));
        items[0].record.hold_style = 4;
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_CAN_VISUALLY_HOLD_ITEM, OutWriter::done().item(0).build().unwrap(), record, facts, input, &mut items);
        assert_eq!({ c.ints }[0], 1);
        let falling = PlayerRecord { velocity_y: 1.0, ..record };
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_CAN_VISUALLY_HOLD_ITEM, OutWriter::done().item(0).build().unwrap(), falling, facts, input, &mut items);
        assert_eq!({ c.ints }[0], 0);
        let flipped = PlayerRecord { grav_dir: -1.0, item_rotation: 0.5, item_location_y: 210.0, ..record };
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_FLIP_ITEM_LOCATION_FOR_GRAVITY, done(), flipped, facts, input, &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        assert_eq!(({ state.record.item_rotation }, { state.record.item_location_y }), (-0.5, 232.0));
    }

    #[test]
    fn use_style_swing_and_server_return() {
        let mut items = item_table();
        items[0].record.use_style = 1;
        items[0].record.type_ = 1;
        let record = PlayerRecord { item_animation: 10, item_animation_max: 20, ..player() };
        let (facts, input) = (PlayerFacts::default(), PlayerWorldInput::default());
        let args = OutWriter::done().float(0.0).item(0).rect([0, 0, 32, 32]).build().unwrap();
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_APPLY_USE_STYLE, args, record, facts, input, &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_SERVICE, U15_FACTS, 1));
        // On a server the entry returns at once.
        let (_, s2, c) = resume_items(&state, facts_answer(FACT_DED_SERV, [0, 0, 40, 56], 0), &mut items);
        assert_eq!(({ c.kind }, { s2.record.item_location_x }), (PLAYER_CMD_DONE, 0.0));
        // A client swings: 10/20 >= 0.333 and < 0.666: the middle frame.
        let (_, s2, c) = resume_items(&state, facts_answer(0, [0, 0, 40, 56], 0), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        assert_eq!(({ s2.record.item_location_x }, { s2.record.item_location_y }, { s2.record.item_rotation }), (110.0 + 16.0 - 10.0, 210.0, -0.3));
    }

    #[test]
    fn use_style_2_queues_both_arms() {
        let mut items = item_table();
        items[0].record.use_style = 2;
        let record = PlayerRecord { item_animation: 20, item_animation_max: 20, ..player() };
        let args = OutWriter::done().float(0.0).item(0).rect([0, 0, 20, 20]).build().unwrap();
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_APPLY_USE_STYLE, args, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (_, state, c) = resume_items(&state, facts_answer(0, [0, 0, 40, 56], 0), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (PLAYER_CMD_CALL, PLAYER_CALL_SET_COMPOSITE_ARM_FRONT, 1, STRETCH_FULL));
        assert_eq!({ c.floats }[0], -PI / 2.0);
        // MountedCenter (110, 221) + ((8 + 10 - 10) * 1, 10 - 4).
        assert_eq!(({ state.record.item_location_x }, { state.record.item_location_y }), (118.0, 227.0));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_CALL, PLAYER_CALL_SET_COMPOSITE_ARM_BACK));
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn use_style_16_calls_hold_style_without_pulley() {
        let mut items = item_table();
        items[0].record.use_style = 16;
        let record = PlayerRecord { pulley: 1, ..player() };
        let args = OutWriter::done().float(2.0).item(0).rect([0, 0, 20, 20]).build().unwrap();
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_APPLY_USE_STYLE, args, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (_, state, c) = resume_items(&state, facts_answer(0, [0, 0, 40, 56], 0), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.floats }[0], { state.record.pulley }), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_APPLY_HOLD_STYLE, 0, 2.0, 0));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { state.record.pulley }), (PLAYER_CMD_DONE, 1));
    }

    #[test]
    fn hold_style_torch_and_arms() {
        let mut items = item_table();
        items[0].record.hold_style = 1;
        let args = OutWriter::done().float(0.0).item(0).rect([0, 0, 10, 12]).build().unwrap();
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_APPLY_HOLD_STYLE, args, player(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_SERVICE, U15_FACTS, -1));
        let (_, s2, c) = resume_items(&state, facts_answer(0, [0, 0, 40, 56], 0), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        assert_eq!(({ s2.record.item_location_x }, { s2.record.item_location_y }), (110.0 + 7.0, 224.0));
        // Hold style 8: arm back, then front.
        items[0].record.hold_style = 8;
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_APPLY_HOLD_STYLE, args, player(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (_, _, c) = resume_items(&state, facts_answer(0, [0, 0, 40, 56], 0), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE, "hold style 8 is held only while spectating");
        let spectator = PlayerRecord { spectating: 0, ..player() };
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_APPLY_HOLD_STYLE, args, spectator, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (_, state, c) = resume_items(&state, facts_answer(0, [0, 0, 40, 56], 0), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[2]), (PLAYER_CALL_SET_COMPOSITE_ARM_BACK, STRETCH_THREE_QUARTERS));
        assert_eq!(({ state.record.item_location_x }, { state.record.item_location_y }), (116.0, 230.0));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.ints }[0], PLAYER_CALL_SET_COMPOSITE_ARM_FRONT);
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn hold_style_marshmallow_roasts_and_uses_one() {
        let mut items = item_table();
        items[3].record.hold_style = 1;
        items[3].record.type_ = 968;
        items[3].record.stack = 1;
        let record = PlayerRecord { misc_timer: 900, who_am_i: 0, ..player() };
        let facts = PlayerFacts { selected_item: 3, ..PlayerFacts::default() };
        let input = PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() };
        let args = OutWriter::done().float(0.0).item(3).rect([0, 0, 10, 12]).build().unwrap();
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_APPLY_HOLD_STYLE, args, record, facts, input, &mut items);
        let (_, state, c) = resume_items(&state, facts_answer(0, [0, 0, 40, 56], 0), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_SERVICE, U15_CAMPFIRE_AT, (110.0f32 + 8.0 + 8.0) as i32 / 16));
        let (_, state, c) = resume_items(&state, PlayerHostResult { bool_value: 1, ..PlayerHostResult::default() }, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { state.record.misc_timer }), (PLAYER_CMD_SERVICE, U15_QUICK_SPAWN_MARSHMALLOW, 3, 0));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { state.item_dirty }), (PLAYER_CMD_CALL, PLAYER_CALL_ITEM_TURN_TO_AIR, 3, 1 << 3));
        assert_eq!({ items[3].record.stack }, 0);
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn arm_position_and_mount_offsets() {
        let mut items = item_table();
        let (facts, input) = (PlayerFacts::default(), PlayerWorldInput::default());
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_GET_ARM_POSITION, done(), player(), facts, input, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_SERVICE, U15_FACTS));
        let (_, state, c) = resume_items(&state, facts_answer(0, [0, 0, 40, 56], 0), &mut items);
        // Onhand[0] * 2 = (12, 38) - ((40 - 20) / 2, (56 - 42) / 2) = (2, 31); MountedCenter (110, 221) - (10, 21).
        // RotatedRelativePoint is native now (no rotation, no sitting): the point itself.
        assert_eq!(({ c.kind }, { c.floats }[0], { c.floats }[1]), (PLAYER_CMD_DONE, 102.0, 231.0));
        // Mount offsets: none without a mount; a mount 54 with a swinging use style 2 item.
        let args = OutWriter::done().vec2((1.0, 2.0)).build().unwrap();
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_APPLY_ITEM_POSITION_OFFSET_FROM_MOUNT, args, player(), facts, input, &mut items);
        assert_eq!(({ c.kind }, { c.floats }[0], { c.floats }[1]), (PLAYER_CMD_DONE, 1.0, 2.0));
        items[0].record.use_style = 2;
        let mounted = PlayerFacts { mount_type: 54, mount_flags: PLAYER_MOUNT_ACTIVE, ..facts };
        let record = PlayerRecord { item_animation: 3, ..player() };
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_APPLY_ITEM_POSITION_OFFSET_FROM_MOUNT, args, record, mounted, input, &mut items);
        let (_, _, c) = resume_items(&state, facts_answer(0, [0, 0, 40, 56], 0), &mut items);
        assert_eq!(({ c.kind }, { c.floats }[0], { c.floats }[1]), (PLAYER_CMD_DONE, 8.0, -2.0));
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_APPLY_HEAD_OFFSET_FROM_MOUNT, args, record, mounted, input, &mut items);
        let (_, _, c) = resume_items(&state, facts_answer(0, [0, 0, 40, 56], 6), &mut items);
        assert_eq!(({ c.kind }, { c.floats }[0], { c.floats }[1]), (PLAYER_CMD_DONE, 1.0 + 25.0, 2.0 - 6.0));
    }
}
