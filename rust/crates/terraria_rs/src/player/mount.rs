//! Mounts (plans/61-mount-abi42.md, ABI 42). Unit 43: the generated data table (`mount_data_table`) and record
//! (`mount_record`), and the exports the C# side checks them with at start-up (`MountRecordBridge.SelfCheck`) and, under
//! `MOUNT_DATA_SWEEP=1`, compares every mount type's managed `MountData` against (`MountRecordBridge.SweepData`).

use super::mount_data_table::{
    delegate_by_name, mount_data, scalar_by_name, MountDataRow, DRILL_TEXTURE_SIZE, MOUNT_DATA, SANTANK_TEXTURE_SIZE,
    SCUTLIX_EYE_POSITIONS, SCUTLIX_TEXTURE_SIZE,
};
use super::mount_record::MountRecord;
use super::record::PlayerRecord;

/// No row for that mount type.
pub const MOUNT_ERR_NO_ROW: i32 = 1;
/// A field, slot or static name the table does not have.
pub const MOUNT_ERR_NAME: i32 = 2;
/// A null pointer or a buffer too small.
pub const MOUNT_ERR_ARG: i32 = 3;

fn name_of<'a>(ptr: *const u8, len: i32) -> Option<&'a str> {
    if ptr.is_null() || len < 0 {
        return None;
    }
    // SAFETY: the caller passes `len` readable bytes (a managed UTF-8 buffer pinned for the call).
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len as usize) }).ok()
}

/// The table's row count (the mount registry's count; vanilla's `MountID.Count` until mods add rows).
#[no_mangle]
pub extern "C" fn trs_mount_data_count() -> i32 {
    MOUNT_DATA.len() as i32
}

/// A scalar `MountData` field of mount type `t` by its pristine name, as f64 (bools 0/1).
#[no_mangle]
pub extern "C" fn trs_mount_data_scalar(t: i32, name: *const u8, len: i32, out: *mut f64) -> i32 {
    let Some(row) = mount_data(t) else { return MOUNT_ERR_NO_ROW };
    let (Some(name), false) = (name_of(name, len), out.is_null()) else { return MOUNT_ERR_ARG };
    match scalar_by_name(row, name) {
        Some(v) => {
            // SAFETY: checked non-null above; the caller owns one f64.
            unsafe { *out = v };
            0
        }
        None => MOUNT_ERR_NAME,
    }
}

/// The delegate name in `MountDelegatesData` slot `slot` of mount type `t` (UTF-8, static; length 0 for null).
#[no_mangle]
pub extern "C" fn trs_mount_data_delegate(t: i32, slot: *const u8, len: i32, out_ptr: *mut *const u8, out_len: *mut i32) -> i32 {
    let Some(row) = mount_data(t) else { return MOUNT_ERR_NO_ROW };
    let (Some(slot), false, false) = (name_of(slot, len), out_ptr.is_null(), out_len.is_null()) else { return MOUNT_ERR_ARG };
    match delegate_by_name(row, slot) {
        Some(s) => {
            // SAFETY: checked non-null; `s` is static data.
            unsafe {
                *out_ptr = s.as_ptr();
                *out_len = s.len() as i32;
            }
            0
        }
        None => MOUNT_ERR_NAME,
    }
}

/// `playerYOffsets` of mount type `t` into `out` (capacity `cap`); `count` is the array's length (0 when unset).
#[no_mangle]
pub extern "C" fn trs_mount_data_y_offsets(t: i32, out: *mut i32, cap: i32, count: *mut i32) -> i32 {
    let Some(row) = mount_data(t) else { return MOUNT_ERR_NO_ROW };
    if count.is_null() || (cap > 0 && out.is_null()) || (row.player_y_offsets.len() as i32) > cap.max(0) {
        return MOUNT_ERR_ARG;
    }
    // SAFETY: `out` holds `cap` i32s and the array fits (checked); `count` is non-null.
    unsafe {
        std::ptr::copy_nonoverlapping(row.player_y_offsets.as_ptr(), out, row.player_y_offsets.len());
        *count = row.player_y_offsets.len() as i32;
    }
    0
}

/// `lightColor` of mount type `t` (three floats).
#[no_mangle]
pub extern "C" fn trs_mount_data_light(t: i32, out: *mut f32) -> i32 {
    let Some(row) = mount_data(t) else { return MOUNT_ERR_NO_ROW };
    if out.is_null() {
        return MOUNT_ERR_ARG;
    }
    // SAFETY: the caller owns three floats.
    unsafe { std::ptr::copy_nonoverlapping(row.light_color.as_ptr(), out, 3) };
    0
}

/// A static mount vector by name (`scutlixEyePositions` index `k`, or `scutlixTextureSize`, `drillTextureSize`,
/// `santankTextureSize` with `k` 0) into `out` (two floats).
#[no_mangle]
pub extern "C" fn trs_mount_static_vector(name: *const u8, len: i32, k: i32, out: *mut f32) -> i32 {
    let (Some(name), false) = (name_of(name, len), out.is_null()) else { return MOUNT_ERR_ARG };
    let v = match (name, k) {
        ("scutlixEyePositions", k) if k >= 0 && (k as usize) < SCUTLIX_EYE_POSITIONS.len() => SCUTLIX_EYE_POSITIONS[k as usize],
        ("scutlixTextureSize", 0) => SCUTLIX_TEXTURE_SIZE,
        ("drillTextureSize", 0) => DRILL_TEXTURE_SIZE,
        ("santankTextureSize", 0) => SANTANK_TEXTURE_SIZE,
        _ => return MOUNT_ERR_NAME,
    };
    // SAFETY: the caller owns two floats.
    unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out, 2) };
    0
}

/// `MathHelper.WrapAngle`.
pub(super) fn wrap_angle(angle: f32) -> f32 {
    let pi = std::f32::consts::PI;
    if angle > -pi && angle <= pi {
        return angle;
    }
    let a = angle % std::f32::consts::TAU;
    if a <= -pi {
        a + std::f32::consts::TAU
    } else if a > pi {
        a - std::f32::consts::TAU
    } else {
        a
    }
}

/// `Utils.AngleLerp`.
fn angle_lerp(cur: f32, target: f32, amount: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let angle = if target < cur {
        let n = target + tau;
        if n - cur > cur - target { lerp(cur, target, amount) } else { lerp(cur, n, amount) }
    } else if !(target > cur) {
        return cur;
    } else {
        let n = target - tau;
        if target - cur > cur - n { lerp(cur, n, amount) } else { lerp(cur, target, amount) }
    };
    wrap_angle(angle)
}

// ---------------------------------------------------------------------------------------------------------------------
// Unit 44: the mount core (pristine Mount.cs). Methods on the record; `row()` is `_data`, read through `data_type` (the
// row `_data` holds, which after a dismount is still the old mount's: `Reset` leaves `_data`). A read of a null `_data`
// (pristine's NullReferenceException) is `Err(MOUNT_ERR_NO_ROW)`; callers fail the entry, which runs managed.

/// `_mountSpecificData` kinds (`spec_kind`, tools/gen-mount-record.py).
pub const SPEC_NONE: i32 = 0;
pub const SPEC_BOOL: i32 = 1;
pub const SPEC_DRILL: i32 = 2;
pub const SPEC_EXTRA_FRAME: i32 = 3;
pub const SPEC_SELECTIVE_FLYING: i32 = 4;
/// A cast of `_mountSpecificData` to the wrong class (pristine's InvalidCastException).
pub const MOUNT_ERR_SPECIFIC: i32 = 4;

// ---- mount behaviour hooks (platform step 0b, PLATFORM_ARCHITECTURE §10 rule 3) ------------------------------------
//
// One dispatch point per type-switched mount behaviour. A registered hook for a mount type runs instead of that type's
// case of vanilla's `switch (_type)`; a type without one runs vanilla's case. The mod loader (step 14) registers here.

/// UpdateFrame's `switch (_type)` before the state switch (`u55_mount_frame`): may change `locals[0]` (the state) and
/// the mount, and returns the command to yield after it (an effect), if any.
pub type MountFrameHook = fn(&mut super::PlayerState, (f32, f32)) -> Result<Option<super::PlayerCommand>, i32>;
/// UpdateEffects' `switch (_type)`: the command it returns, if any, is the last of the entry.
pub type MountEffectsHook = fn(&mut super::PlayerState) -> Result<Option<super::PlayerCommand>, i32>;
/// UseAbility's `switch (_type)`: the commands to send in order (projectiles, sounds), drawing from `rng` in place.
pub type MountUseAbilityHook = fn(&mut super::PlayerState, &mut crate::unified_random::UnifiedRandom) -> Result<Vec<super::PlayerCommand>, i32>;

/// The hooks registered for one mount type; `None` runs vanilla's case.
#[derive(Clone, Copy, Default)]
pub struct MountHooks {
    pub update_frame: Option<MountFrameHook>,
    pub update_effects: Option<MountEffectsHook>,
    pub use_ability: Option<MountUseAbilityHook>,
}

fn mount_hook_registry() -> &'static std::sync::RwLock<std::collections::HashMap<i32, MountHooks>> {
    static REGISTRY: std::sync::OnceLock<std::sync::RwLock<std::collections::HashMap<i32, MountHooks>>> = std::sync::OnceLock::new();
    REGISTRY.get_or_init(|| std::sync::RwLock::new(std::collections::HashMap::new()))
}

/// Register (or replace) the hooks of mount type `t`; returns the ones it replaced.
pub fn register_mount_hooks(t: i32, hooks: MountHooks) -> Option<MountHooks> {
    mount_hook_registry().write().unwrap_or_else(|e| e.into_inner()).insert(t, hooks)
}

/// The hooks registered for mount type `t` (none for vanilla's own types).
pub fn mount_hooks(t: i32) -> Option<MountHooks> {
    mount_hook_registry().read().unwrap_or_else(|e| e.into_inner()).get(&t).copied()
}

/// `DrillMountData.beams.Length`.
pub const DRILL_BEAMS: usize = 8;

/// `MountID.Sets.DontDismountWhenCCed` (MountID.cs: `CreateBoolSet(55, 56, 61)`).
pub fn dont_dismount_when_cced(t: i32) -> bool {
    crate::content_sets::mount::DONT_DISMOUNT_WHEN_CCED.get(t) != 0
}

/// `Main.DamageVar(dmg, luck)` (pristine Main.cs 67610; `DebugOptions.NoDamageVar` is false), as u16_melee.
pub fn damage_var(dmg: f32, luck: f32, rng: &mut crate::unified_random::UnifiedRandom) -> Result<i32, i32> {
    let err = |_| super::PLAYER_ERR_RNG;
    let roll = |rng: &mut crate::unified_random::UnifiedRandom| -> Result<f32, i32> { Ok(dmg * (1.0 + rng.next_range(-15, 16).map_err(err)? as f32 * 0.01)) };
    let mut num = roll(rng)?;
    if luck > 0.0 {
        if (rng.next_double() as f32) < luck {
            let num2 = roll(rng)?;
            if num2 > num {
                num = num2;
            }
        }
    } else if luck < 0.0 && (rng.next_double() as f32) < -luck {
        let num3 = roll(rng)?;
        if num3 < num {
            num = num3;
        }
    }
    Ok((num as f64).round_ties_even() as i32)
}

/// `Player.GetMinecartDamage(currentSpeed, out damage, out knockback)` (pristine 29496): `mount_type` is `mount.Type`,
/// `super_cart` `UsingSuperCart`.
pub fn minecart_damage(mount_type: i32, super_cart: bool, luck: f32, hard_mode: bool, expert: bool, current_speed: f32, rng: &mut crate::unified_random::UnifiedRandom) -> Result<(i32, f32), i32> {
    let mut damage = if mount_type == 13 { damage_var(15.0 + 30.0 * current_speed, luck, rng)? } else { damage_var(25.0 + 55.0 * current_speed, luck, rng)? };
    if super_cart {
        damage = damage_var(50.0 + 100.0 * current_speed, luck, rng)?;
    }
    let knockback = 10.0 + 40.0 * current_speed;
    if hard_mode {
        damage = (damage as f64 * 1.5) as i32;
    }
    if expert {
        damage = (damage as f64 * 1.5) as i32;
    }
    Ok((damage, knockback))
}

/// `MountID.Count`: the table's row count (the registry's, once mods add rows).
pub fn mount_count() -> i32 {
    MOUNT_DATA.len() as i32
}

/// `MountDelegatesData.PlayerSize` (DelegateMethods.Mount): the player size of delegate id `id` (1-based in
/// `PLAYER_SIZE_NAMES`), or `None` for no delegate. Bat (20, 18), Pixie (8, 14), Rat (14, 14); each returns true.
pub fn player_size(id: u8) -> Result<Option<(f32, f32)>, i32> {
    match id {
        0 => Ok(None),
        1 => Ok(Some((20.0, 18.0))),
        2 => Ok(Some((8.0, 14.0))),
        3 => Ok(Some((14.0, 14.0))),
        _ => Err(MOUNT_ERR_NAME),
    }
}

/// `Mount.SuperCartJumpHeight` / `SuperCartJumpSpeed` (public statics that nothing in pristine writes).
pub const SUPER_CART_JUMP_HEIGHT: i32 = 15;
pub const SUPER_CART_JUMP_SPEED: f32 = 5.15;
/// `Mount.SuperCartRunSpeed` / `SuperCartDashSpeed` (public statics that nothing in pristine writes).
pub const SUPER_CART_RUN_SPEED: f32 = 20.0;
pub const SUPER_CART_DASH_SPEED: f32 = 20.0;
/// `Mount.idleFrames_Rat`.
pub const IDLE_FRAMES_RAT: [i32; 11] = [0, 1, 3, 2, 3, 2, 3, 2, 1, 0, 0];
/// `MountID.Sets.Cart`.
pub fn is_cart_type(t: i32) -> bool {
    crate::content_sets::mount::CART.get(t) != 0
}
/// `ArmorIDs.Wing.Sets.AlwaysAnimated`.
pub fn wing_always_animated(w: i32) -> bool {
    crate::content_sets::wing::ALWAYS_ANIMATED.get(w) != 0
}

impl MountRecord {
    /// `_data`.
    pub fn row(&self) -> Result<&'static MountDataRow, i32> {
        mount_data(self.data_type).ok_or(MOUNT_ERR_NO_ROW)
    }

    /// `Mount.Active` / `Type`.
    pub fn is_active(&self) -> bool {
        self.active != 0
    }

    /// `FatigueRecovery()`.
    pub fn fatigue_recovery(&mut self) {
        let f = self.fatigue;
        self.fatigue = if f > 2.0 { f - 2.0 } else { 0.0 };
    }

    /// `AbilityRecovery()`.
    pub fn ability_recovery(&mut self) -> Result<(), i32> {
        if self.ability_charging != 0 {
            if self.ability_charge < self.row()?.ability_charge_max {
                self.ability_charge += 1;
            }
        } else if self.ability_charge > 0 {
            self.ability_charge -= 1;
        }
        if self.ability_cooldown > 0 {
            self.ability_cooldown -= 1;
        }
        if self.ability_duration > 0 {
            self.ability_duration -= 1;
        }
        Ok(())
    }

    /// `Flight()`.
    pub fn flight(&mut self) -> bool {
        if self.fly_time <= 0 {
            return false;
        }
        self.fly_time -= 1;
        true
    }

    /// `ResetFlightTime(mountedPlayer)`: `velocity_x` and `wing_time_max` are the player's.
    pub fn reset_flight_time(&mut self, velocity_x: f32, wing_time_max: i32) -> Result<(), i32> {
        self.fly_time = if self.is_active() { self.row()?.flight_time_max } else { 0 };
        if self.type_ == 0 {
            self.fly_time += (velocity_x.abs() * 20.0) as i32;
        }
        if self.type_ == 54 {
            self.fly_time = wing_time_max;
        }
        Ok(())
    }

    /// `JumpHeight(xVelocity)`.
    pub fn jump_height(&self, x_velocity: f32) -> Result<i32, i32> {
        let mut num = self.row()?.jump_height;
        match self.type_ {
            0 => num += (x_velocity.abs() / 4.0) as i32,
            1 => num += (x_velocity.abs() / 2.5) as i32,
            4 | 49 if self.frame_state == 4 => num += 5,
            _ => {}
        }
        if self.should_super_cart != 0 {
            num = SUPER_CART_JUMP_HEIGHT;
        }
        Ok(num)
    }

    /// `JumpSpeed(xVelocity)`.
    pub fn jump_speed(&self, x_velocity: f32) -> Result<f32, i32> {
        let mut num = self.row()?.jump_speed;
        match self.type_ {
            0 | 1 => num += x_velocity.abs() / 7.0,
            4 | 49 if self.frame_state == 4 => num += 2.5,
            _ => {}
        }
        if self.should_super_cart != 0 {
            num = SUPER_CART_JUMP_SPEED;
        }
        Ok(num)
    }

    /// `CanFly(mountedPlayer)`.
    pub fn can_fly(&self) -> Result<bool, i32> {
        if !self.is_active() {
            return Ok(false);
        }
        if self.type_ == 54 {
            if self.spec_kind != SPEC_SELECTIVE_FLYING {
                return Err(MOUNT_ERR_SPECIFIC);
            }
            if self.fly_allowed_to_fly != 0 {
                return Ok(true);
            }
        }
        let row = self.row()?;
        Ok(row.flight_time_max != 0 && self.type_ != 48)
    }

    /// `CanHover()`.
    pub fn can_hover(&self) -> Result<bool, i32> {
        if !self.is_active() || !self.row()?.uses_hover {
            return Ok(false);
        }
        if self.type_ == 49 {
            return Ok(self.frame_state == 4);
        }
        Ok(true)
    }

    /// `StopAbilityCharge()`.
    pub fn stop_ability_charge(&mut self) -> Result<(), i32> {
        if self.type_ == 9 || self.type_ == 46 {
            let row = self.row()?;
            self.ability_charging = 0;
            self.ability_cooldown = row.ability_cooldown;
            self.ability_duration = row.ability_duration;
        }
        Ok(())
    }

    /// `CheckBuff(buffID)`.
    pub fn check_buff(&self, buff_id: i32) -> Result<bool, i32> {
        Ok(self.row()?.buff == buff_id)
    }

    /// `UpdateAfterEquips(mountedPlayer)` (pristine Mount.cs 2995): the Witch's Broom (54) flight allowance and the
    /// Snail mount's (55) wall rotation, on the player record `r`.
    pub fn update_after_equips(&mut self, r: &mut PlayerRecord) -> Result<(), i32> {
        if !self.is_active() {
            return Ok(());
        }
        if self.type_ == 54 {
            let flag = r.wings_logic > 0;
            if self.spec_kind != SPEC_SELECTIVE_FLYING {
                return Err(MOUNT_ERR_SPECIFIC);
            }
            self.fly_allowed_to_fly = flag as u8;
            if flag && r.empress_brooch != 0 {
                self.fly_time = r.wing_time_max;
            }
        }
        if self.type_ != 55 {
            return Ok(());
        }
        r.spiked_boots += 1;
        r.full_rotation_origin_x = r.width as f32 / 2.0;
        r.full_rotation_origin_y = r.height as f32 / 2.0;
        let half_pi = std::f32::consts::PI / 2.0;
        let fr = r.full_rotation;
        r.full_rotation = if r.slide_dir >= 1 {
            if half_pi - fr.abs() <= 0.1 { -half_pi } else { angle_lerp(fr, -half_pi, 0.5) }
        } else if r.slide_dir <= -1 {
            if half_pi - fr.abs() <= 0.1 { half_pi } else { angle_lerp(fr, half_pi, 0.5) }
        } else if fr.abs() <= 0.1 {
            0.0
        } else {
            angle_lerp(fr, 0.0, 0.5)
        };
        Ok(())
    }

    /// `Reset()` (pristine Mount.cs 680): `_data`, `_fatigue` and the ability cooldown, duration and active flag stay.
    pub fn reset(&mut self) {
        self.active = 0;
        self.type_ = -1;
        self.flip_draw = 0;
        self.frame = 0;
        self.frame_counter = 0.0;
        self.frame_extra = 0;
        self.frame_extra_counter = 0.0;
        self.frame_state = 0;
        self.fly_time = 0;
        self.idle_time = 0;
        self.idle_time_next = -1;
        self.walking_grace_time_left = 0;
        self.fatigue_max = 0.0;
        self.ability_charging = 0;
        self.ability_charge = 0;
        self.aiming = 0;
        self.should_super_cart = 0;
    }

    /// `_mountSpecificData = null` (`SPEC_NONE`) or a new object of `kind` (its constructor's values: a new
    /// `DrillMountData` has eight beams aimed at `Point16.NegativeOne`). Every flattened field of the other kinds is zero,
    /// as the host packs them.
    pub fn set_specific(&mut self, kind: i32) {
        let start = std::mem::offset_of!(MountRecord, spec_kind);
        let end = std::mem::offset_of!(MountRecord, ext);
        let base = self as *mut MountRecord as *mut u8;
        // SAFETY: `MountRecord` is packed plain old data; the range lies inside it and zero is a valid value of every field.
        unsafe { std::ptr::write_bytes(base.add(start), 0, end - start) };
        self.spec_kind = kind;
        if kind == SPEC_DRILL {
            let first = std::mem::offset_of!(MountRecord, drill_beam0_cur_tile_target_x);
            for k in 0..DRILL_BEAMS {
                for f in 0..2 {
                    // SAFETY: beam k's target x / y (four i32 fields per beam, in order), written unaligned.
                    unsafe { std::ptr::write_unaligned(base.add(first + k * 16 + f * 4) as *mut i32, -1) };
                }
            }
        }
    }

    /// `RunSpeed`.
    pub fn run_speed(&self) -> Result<f32, i32> {
        let row = self.row()?;
        let (t, fs) = (self.type_, self.frame_state);
        Ok(if t == 4 && fs == 4 {
            row.swim_speed
        } else if (t == 12 || t == 44 || t == 49) && fs == 4 {
            row.swim_speed
        } else if t == 12 && fs == 2 {
            row.run_speed + 13.5
        } else if t == 44 && fs == 2 {
            row.run_speed + 4.0
        } else if t == 5 && fs == 2 {
            let num = self.fatigue / self.fatigue_max;
            row.run_speed + 4.0 * (1.0 - num)
        } else if t == 50 && fs == 2 {
            row.run_speed + 2.0
        } else if self.should_super_cart != 0 {
            SUPER_CART_RUN_SPEED
        } else {
            row.run_speed
        })
    }

    /// `DashSpeed`.
    pub fn dash_speed(&self) -> Result<f32, i32> {
        if self.should_super_cart != 0 {
            return Ok(SUPER_CART_DASH_SPEED);
        }
        Ok(self.row()?.dash_speed)
    }

    /// `Cart`: an active mount whose `_data` is a minecart (`_data == null` reads false).
    pub fn cart(&self) -> bool {
        self.is_active() && self.row().map_or(false, |r| r.minecart)
    }

    /// `AnyTrackRider`: an active minecart or rail-grinding mount.
    pub fn any_track_rider(&self) -> bool {
        self.is_active() && self.row().map_or(false, |r| r.minecart || r.can_ride_minecart_tracks)
    }

    /// `ResetHeadPosition()`.
    pub fn reset_head_position(&mut self) {
        if self.aiming != 0 {
            self.aiming = 0;
            if self.type_ != 46 {
                self.frame_extra = 0;
            }
            self.flip_draw = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar(t: i32, name: &str) -> Result<f64, i32> {
        let mut v = 0.0;
        match trs_mount_data_scalar(t, name.as_ptr(), name.len() as i32, &mut v) {
            0 => Ok(v),
            e => Err(e),
        }
    }

    #[test]
    fn rows_match_pristine_spot_values() {
        // Mount 0 (Rudolph): Mount.cs Initialize, the first block.
        assert_eq!(scalar(0, "buff"), Ok(90.0));
        assert_eq!(scalar(0, "runSpeed"), Ok(5.5f32 as f64));
        assert_eq!(scalar(0, "jumpSpeed"), Ok(5.31f32 as f64));
        assert_eq!(scalar(0, "idleFrameLoop"), Ok(1.0));
        // `swimFrameCount = inAirFrameCount` copies the value set earlier in the block.
        assert_eq!(scalar(0, "swimFrameCount"), scalar(0, "inAirFrameCount"));
        let row = mount_data(0).unwrap();
        assert_eq!(row.player_y_offsets.len(), 12);
        assert_eq!((row.player_y_offsets[0], row.player_y_offsets[1], row.player_y_offsets[11]), (30, 32, 32));
        assert_eq!(scalar(0, "textureWidth"), Err(MOUNT_ERR_NAME), "presentation fields are not in the table");
        assert_eq!(scalar(-1, "buff"), Err(MOUNT_ERR_NO_ROW));
        assert_eq!(scalar(MOUNT_DATA.len() as i32, "buff"), Err(MOUNT_ERR_NO_ROW));
    }

    fn mounted(t: i32) -> MountRecord {
        let mut m = MountRecord::default();
        m.type_ = t;
        m.data_type = t;
        m.active = 1;
        m
    }

    #[test]
    fn core_methods_follow_pristine() {
        // FatigueRecovery: -2 down to 0.
        let mut m = mounted(0);
        m.fatigue = 3.0;
        m.fatigue_recovery();
        assert_eq!({ m.fatigue }, 1.0);
        m.fatigue_recovery();
        assert_eq!({ m.fatigue }, 0.0);
        // JumpHeight / JumpSpeed of Rudolph (type 0): jumpHeight 17 + |vx|/4, jumpSpeed 5.31 + |vx|/7.
        assert_eq!(m.jump_height(-8.5), Ok(17 + 2));
        assert_eq!(m.jump_speed(7.0), Ok(5.31f32 + 1.0));
        m.should_super_cart = 1;
        assert_eq!((m.jump_height(0.0), m.jump_speed(0.0)), (Ok(15), Ok(5.15)));
        // ResetFlightTime: Rudolph's flightTimeMax 160 + |vx| * 20; inactive 0; type 54 takes the wings' time.
        let mut m = mounted(0);
        assert_eq!(m.reset_flight_time(2.0, 0), Ok(()));
        assert_eq!({ m.fly_time }, 200);
        m.active = 0;
        m.reset_flight_time(2.0, 0).unwrap();
        assert_eq!({ m.fly_time }, 40, "type 0 adds the speed even when inactive");
        // Flight counts down.
        assert!(m.flight());
        assert_eq!({ m.fly_time }, 39);
        // A null _data is an error, not a default.
        let mut none = MountRecord::default();
        none.data_type = -1;
        none.ability_charging = 1;
        assert_eq!(none.ability_recovery(), Err(MOUNT_ERR_NO_ROW));
        // CanFly of type 54 needs its SelectiveFlyingMountData.
        let mut sel = mounted(54);
        assert_eq!(sel.can_fly(), Err(MOUNT_ERR_SPECIFIC));
        sel.spec_kind = SPEC_SELECTIVE_FLYING;
        sel.fly_allowed_to_fly = 1;
        assert_eq!(sel.can_fly(), Ok(true));
    }

    #[test]
    fn minecart_damage_scales_by_kind_and_mode() {
        use crate::unified_random::UnifiedRandom;
        // Same seed: the DamageVar roll is the same multiplier, so the bases compare (25 + 55 s vs 15 + 30 s at s = 1).
        let (d, kb) = minecart_damage(6, false, 0.0, false, false, 1.0, &mut UnifiedRandom::new(7)).unwrap();
        let (d13, _) = minecart_damage(13, false, 0.0, false, false, 1.0, &mut UnifiedRandom::new(7)).unwrap();
        let (dh, _) = minecart_damage(6, false, 0.0, true, true, 1.0, &mut UnifiedRandom::new(7)).unwrap();
        assert!((68..=92).contains(&d) && (38..=52).contains(&d13), "{d} {d13}");
        assert_eq!((kb, dh), (50.0, ((d as f64 * 1.5) as i32 as f64 * 1.5) as i32));
        // The super cart draws twice (both rolls run) and uses the larger base.
        let (ds, _) = minecart_damage(6, true, 0.0, false, false, 1.0, &mut UnifiedRandom::new(7)).unwrap();
        assert!((127..=173).contains(&ds));
    }

    #[test]
    fn every_vanilla_type_has_a_row_and_a_buff() {
        assert_eq!(trs_mount_data_count() as usize, super::super::mount_data_table::VANILLA_MOUNT_COUNT);
        for t in 0..trs_mount_data_count() {
            assert!(scalar(t, "buff").unwrap() > 0.0, "mount {t} has no buff");
        }
    }
}
