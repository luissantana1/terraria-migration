//! ABI 34 shared buff code (plans/player-abi34-brief.md): the `UpdateBuffs` segment chain (units 25..=27), the buff
//! table the host pushes once, and the buff-list operations every unit calls inline (ported, pristine Player.cs
//! 5239-5486, 12157-12167, 12315-12346).
//!
//! # The `UpdateBuffs` chain (entry 400)
//!
//! `UpdateBuffs(int i)` (pristine 9942-12155) is a short prologue, one `for (int j = 0; j < maxBuffs; j++)` loop whose
//! body is a ~2,120-line `if / else if` chain on `buffType[j]`, and a short epilogue. It is split by pristine line:
//! * segment A (unit 25, phases 0..=999): 9942-10687, the prologue (phase 0, [`SEGMENT_A`]), the loop head
//!   ([`LOOP_HEAD`], the `continue` test and the `buffTime[j]--`) and the chain branches up to `buffType[j] == 134`;
//! * segment B (unit 26, phases 1000..=1999): 10688-11393, the branches from `buffType[j] == 135` to `== 27 || 101 || 102`;
//! * segment C (unit 27, phases 2000..=2999): 11394-12131, the branches from `buffType[j] == 40` to the end of the chain
//!   (12131 closes the chain), and the epilogue after the loop ([`AFTER_LOOP`], 12133-12154, once per call; 12132 closes
//!   the `for`, verified by brace matching).
//!
//! `j` lives in `state.locals[`[`BUFF_J`]`]`. A segment whose branches do not match `buffType[j]` hands over to the next
//! segment's chain start with [`segment_next`] (`SEGMENT_B` / `SEGMENT_C`; C's last `else if` falls through to
//! [`next_buff`]). Every branch that matched ends with [`next_buff`] (`j++`, back to A's [`LOOP_HEAD`]); A's loop head
//! hands over to C's [`AFTER_LOOP`] when `j == maxBuffs`. A `continue` is [`next_buff`] too. Each segment owns a block of
//! `locals` / `locals_f` for its own locals across a yield ([`A_LOCALS`], [`B_LOCALS`], [`C_LOCALS`]); `scratch`,
//! `scratch_f` and `extra` are cleared at every hand-over.
//!
//! # Buff-list operations (ported)
//!
//! [`find_buff_index`], [`add_buff`] (+ its five helpers), [`del_buff`], [`clear_buff`], [`count_buffs`],
//! [`spawn_pet_if_needed`] / [`spawn_pet_if_needed_and_set_time`] (`BuffHandle_*`) and [`nebula_buffs`]. They work on the
//! record; the few host effects (AddBuff's PvP forward, the pet spawn) come back as a command for the caller to yield.
//! Units call them inline: they are the canonical implementation (unit 28 routes entries 448..=452 here).

use super::*;

// ---------------------------------------------------------------------------------------------------------------------
// The chain.

/// A command kind never sent to the host: "the segment ended, run the one at `state.phase`" (`player::buffs_chain`).
pub const SEGMENT_NEXT: u16 = 0xFFFD;
/// Segment A: phase 0 is the entry (the prologue).
pub const SEGMENT_A: u16 = 0;
/// Segment A: the loop head for `j = locals[BUFF_J]` (`j < maxBuffs`, the `continue` test, `buffTime[j]--`).
pub const LOOP_HEAD: u16 = 1;
/// Segment B: the chain from `else if (buffType[j] == 135)` (10688) for the same `j`.
pub const SEGMENT_B: u16 = 1000;
/// Segment C: the chain from `else if (buffType[j] == 40)` (11394) for the same `j`.
pub const SEGMENT_C: u16 = 2000;
/// Segment C: the epilogue after the loop (`UpdateHungerBuffs();` 12133 to 12154: the luck sync and the lava opacity
/// clamps), then the entry is done. Runs once per `UpdateBuffs` call, not once per buff.
pub const AFTER_LOOP: u16 = 2900;

/// `state.locals` slot of the loop index `j`.
pub const BUFF_J: usize = 0;
/// `state.locals` / `locals_f` blocks each segment may use for its own locals across a yield (8 ints, 5 floats each).
pub const A_LOCALS: (usize, usize) = (4, 0);
pub const B_LOCALS: (usize, usize) = (12, 5);
pub const C_LOCALS: (usize, usize) = (20, 10);

fn hand_over(state: &mut PlayerState, phase: u16) -> Result<PlayerCommand, i32> {
    state.phase = phase;
    state.waiting = 0;
    state.scratch = [0; 8];
    state.scratch_f = [0.0; 8];
    state.extra = [0; 16];
    Ok(PlayerCommand::new(SEGMENT_NEXT))
}

/// End the running segment and continue the chain for the same `j` in the segment at `phase` ([`SEGMENT_B`],
/// [`SEGMENT_C`]), or run the epilogue ([`AFTER_LOOP`]).
pub fn segment_next(state: &mut PlayerState, phase: u16) -> Result<PlayerCommand, i32> {
    if !matches!(phase, SEGMENT_B | SEGMENT_C | AFTER_LOOP) {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    hand_over(state, phase)
}

/// The end of one loop iteration (a matched branch, a `continue`, or no branch at all): `j++` and back to A's loop head.
pub fn next_buff(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    state.locals[BUFF_J] += 1;
    hand_over(state, LOOP_HEAD)
}

/// Hand slot `j` over to the buff hook registered for type `t` (`player::buffs_chain` runs it at `hooks::HOOK_PHASE`;
/// when it is done the loop goes on with `j++`).
pub fn enter_hook(state: &mut PlayerState, t: i32) -> Result<PlayerCommand, i32> {
    state.locals[super::hooks::HOOK_KEY] = t;
    hand_over(state, super::hooks::HOOK_PHASE)
}

/// `j` (`state.locals[BUFF_J]`).
pub fn buff_j(state: &PlayerState) -> i32 {
    state.locals[BUFF_J]
}

// ---------------------------------------------------------------------------------------------------------------------
// The buff table (`BuffID.Sets` and the `Main` buff arrays), pushed once by the host.

/// One buff type's facts (the C# mirror is `NativePlayerBuffInfo`, packed by `PlayerBridge.PushBuffTable`).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BuffInfo {
    /// `BUFF_*` bits.
    pub flags: u32,
    /// `BuffID.Sets.AddBuffTimeAdditivelyToCap[type]` (0 none).
    pub add_time_cap: i32,
    /// `BuffID.Sets.MountType[type]` (-1 none).
    pub mount_type: i32,
    /// `BuffID.Sets.SortingPriorityFoodBuffs[type]` (-1 none).
    pub sorting_priority_food: i32,
}

pub const BUFF_DEBUFF: u32 = 1 << 0; // Main.debuff
pub const BUFF_PVP: u32 = 1 << 1; // Main.pvpBuff
pub const BUFF_PERSISTENT: u32 = 1 << 2; // Main.persistentBuff
pub const BUFF_VANITY_PET: u32 = 1 << 3; // Main.vanityPet
pub const BUFF_LIGHT_PET: u32 = 1 << 4; // Main.lightPet
pub const BUFF_MELEE: u32 = 1 << 5; // Main.meleeBuff
pub const BUFF_NO_SAVE: u32 = 1 << 6; // Main.buffNoSave
pub const BUFF_NO_TIME_DISPLAY: u32 = 1 << 7; // Main.buffNoTimeDisplay
pub const BUFF_DOUBLE_APPLY: u32 = 1 << 8; // Main.buffDoubleApply
pub const BUFF_IS_WELL_FED: u32 = 1 << 9; // BuffID.Sets.IsWellFed
pub const BUFF_IS_FED_STATE: u32 = 1 << 10; // BuffID.Sets.IsFedState
pub const BUFF_IS_NPC_WHIP_DEBUFF: u32 = 1 << 11; // BuffID.Sets.IsAnNPCWhipDebuff
pub const BUFF_TIME_LEFT_DOES_NOT_DECREASE: u32 = 1 << 12; // BuffID.Sets.TimeLeftDoesNotDecrease
pub const BUFF_CAN_BE_REMOVED_BY_NET_MESSAGE: u32 = 1 << 13; // BuffID.Sets.CanBeRemovedByNetMessage
pub const BUFF_IS_A_FLASK: u32 = 1 << 14; // BuffID.Sets.IsAFlaskBuff
pub const BUFF_EXTENDED_WITH_DIFFICULTY: u32 = 1 << 15; // BuffID.Sets.BuffTimeIsExtendedWithGameDifficulty
pub const BUFF_EXTENDED_BY_DEAD_CELLS_STATION: u32 = 1 << 16; // BuffID.Sets.BuffTimeIsExtendedByDeadCellsPotionStationBuff
pub const BUFF_NURSE_CANNOT_REMOVE: u32 = 1 << 17; // BuffID.Sets.NurseCannotRemoveDebuff

impl BuffInfo {
    pub fn has(&self, bit: u32) -> bool {
        self.flags & bit != 0
    }
}

static BUFF_TABLE: std::sync::RwLock<Vec<BuffInfo>> = std::sync::RwLock::new(Vec::new());

/// The facts of buff type `t`. `PLAYER_ERR_TABLE` when the host has not pushed the table or `t` is outside it (the
/// managed arrays would throw: the entry then runs managed and throws there).
pub fn buff_info(t: i32) -> Result<BuffInfo, i32> {
    let table = BUFF_TABLE.read().map_err(|_| PLAYER_ERR_TABLE)?;
    usize::try_from(t).ok().and_then(|i| table.get(i).copied()).ok_or(PLAYER_ERR_TABLE)
}

/// `BuffID.Count` as pushed (0 before the host pushed the table).
pub fn buff_count() -> i32 {
    BUFF_TABLE.read().map(|t| t.len() as i32).unwrap_or(0)
}

/// `buff_info(t)?.has(bit)`.
pub fn buff_has(t: i32, bit: u32) -> Result<bool, i32> {
    Ok(buff_info(t)?.has(bit))
}

/// Push the buff table (`count` rows of `row_size` bytes, `BuffID.Count` rows). Returns 0, or
/// `PLAYER_ERR_BAD_ARGUMENT` for a null pointer, a bad count or a row size that is not `size_of::<BuffInfo>()`.
#[no_mangle]
pub extern "C" fn trs_player_set_buff_table(rows: *const BuffInfo, count: i32, row_size: i32) -> i32 {
    if rows.is_null() || !(1..=4096).contains(&count) || row_size as usize != std::mem::size_of::<BuffInfo>() {
        return PLAYER_ERR_BAD_ARGUMENT;
    }
    let mut v = Vec::with_capacity(count as usize);
    for k in 0..count as usize {
        v.push(unsafe { std::ptr::read_unaligned(rows.add(k)) });
    }
    match BUFF_TABLE.write() {
        Ok(mut t) => {
            *t = v;
            0
        }
        Err(_) => PLAYER_ERR_TABLE,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Record array helpers (the record is packed: copy the array, change it, store it back).

pub fn set_buff_type(r: &mut PlayerRecord, k: i32, value: i32) -> Result<(), i32> {
    let mut a = r.buff_type;
    *usize::try_from(k).ok().and_then(|i| a.get_mut(i)).ok_or(PLAYER_ERR_TABLE)? = value;
    r.buff_type = a;
    Ok(())
}

pub fn set_buff_time(r: &mut PlayerRecord, k: i32, value: i32) -> Result<(), i32> {
    let mut a = r.buff_time;
    *usize::try_from(k).ok().and_then(|i| a.get_mut(i)).ok_or(PLAYER_ERR_TABLE)? = value;
    r.buff_time = a;
    Ok(())
}

/// `buffType[k]` / `buffTime[k]`, failing (as the managed index would throw) out of range.
pub fn buff_type_checked(r: &PlayerRecord, k: i32) -> Result<i32, i32> {
    usize::try_from(k).ok().and_then(|i| { r.buff_type }.get(i).copied()).ok_or(PLAYER_ERR_TABLE)
}

pub fn buff_time_checked(r: &PlayerRecord, k: i32) -> Result<i32, i32> {
    usize::try_from(k).ok().and_then(|i| { r.buff_time }.get(i).copied()).ok_or(PLAYER_ERR_TABLE)
}

/// `buffImmune[t]`, failing out of the table's range (the managed `bool[BuffID.Count]` would throw).
pub fn buff_immune_checked(r: &PlayerRecord, t: i32) -> Result<bool, i32> {
    if t < 0 || t >= buff_count() {
        return Err(PLAYER_ERR_TABLE);
    }
    Ok(r.buff_immune_bit(t))
}

/// `ownedProjectileCounts[t]`, failing out of range.
pub fn owned_count_checked(r: &PlayerRecord, t: i32) -> Result<i32, i32> {
    usize::try_from(t).ok().and_then(|i| { r.owned_projectile_counts }.get(i).copied()).ok_or(PLAYER_ERR_TABLE)
}

// ---------------------------------------------------------------------------------------------------------------------
// Buff-list operations (ported).

const MAX_BUFFS: i32 = PLAYER_BUFF_SLOTS as i32;

/// `FindBuffIndex(int type)` (pristine 5239).
pub fn find_buff_index(r: &PlayerRecord, t: i32) -> Result<i32, i32> {
    if buff_immune_checked(r, t)? {
        return Ok(-1);
    }
    for i in 0..MAX_BUFFS {
        if r.buff_time_at(i) >= 1 && r.buff_type_at(i) == t {
            return Ok(i);
        }
    }
    Ok(-1)
}

/// `DelBuff(int b)` (pristine 5443).
pub fn del_buff(r: &mut PlayerRecord, b: i32) -> Result<(), i32> {
    set_buff_time(r, b, 0)?;
    set_buff_type(r, b, 0)?;
    let mut time = r.buff_time;
    let mut kind = r.buff_type;
    let mut num = 0usize;
    for i in 0..(MAX_BUFFS as usize - 1) {
        if time[i] != 0 && kind[i] != 0 {
            if num < i {
                time[num] = time[i];
                kind[num] = kind[i];
                time[i] = 0;
                kind[i] = 0;
            }
            num += 1;
        }
    }
    r.buff_time = time;
    r.buff_type = kind;
    Ok(())
}

/// `ClearBuff(int type)` (pristine 5464).
pub fn clear_buff(r: &mut PlayerRecord, t: i32) -> Result<(), i32> {
    for i in 0..MAX_BUFFS {
        if r.buff_type_at(i) == t {
            del_buff(r, i)?;
        }
    }
    Ok(())
}

/// `CountBuffs()` (pristine 5475; it tests `buffType[num]`, not `buffType[i]`, as pristine does).
pub fn count_buffs(r: &PlayerRecord) -> i32 {
    let mut num = 0;
    for _ in 0..MAX_BUFFS {
        if r.buff_type_at(num) > 0 {
            num += 1;
        }
    }
    num
}

/// `AddBuff(int type, int time, bool fromNetPvP)` (pristine 5255). Returns the command pristine's netMode-1 PvP
/// forward sends (`NetMessage.SendData(55, -1, -1, null, whoAmI, type, time)`), to be yielded by the caller; `None`
/// otherwise. Everything else is record work.
pub fn add_buff(r: &mut PlayerRecord, input: &PlayerWorldInput, t: i32, time: i32, from_net_pvp: bool) -> Result<Option<PlayerCommand>, i32> {
    let info = buff_info(t)?;
    if buff_immune_checked(r, t)? {
        return Ok(None);
    }
    if input.net_mode == 1 && input.my_player != r.who_am_i {
        if info.has(BUFF_PVP) {
            let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
            c.ints[0] = 55;
            c.ints[1] = -1;
            c.ints[2] = -1;
            c.ints[3] = r.who_am_i;
            c.floats[0] = t as f32;
            c.floats[1] = time as f32;
            return Ok(Some(c));
        }
        return Ok(None);
    }
    if info.has(BUFF_IS_FED_STATE) {
        for i in 0..MAX_BUFFS {
            if buff_has(r.buff_type_at(i), BUFF_IS_FED_STATE)? {
                del_buff(r, i)?;
            }
        }
    }
    let mut time = time;
    if !from_net_pvp {
        time = determine_buff_time_to_add(r, input, t, time)?;
    }
    if !try_updating_existing_buff_time(r, t, time, &info)? {
        remove_old_pet_buffs_of_matching_type(r, &info)?;
        remove_old_melee_buffs_of_matching_type(r, t, &info)?;
        reduce_time_of_related_buffs(r, t)?;
        actually_try_to_add_the_buff(r, t, time)?;
    }
    Ok(None)
}

/// `AddBuff_ReduceTimeOfRelatedBuffs` (pristine 5292).
fn reduce_time_of_related_buffs(r: &mut PlayerRecord, t: i32) -> Result<(), i32> {
    if t != 124 {
        return Ok(());
    }
    for i in 0..MAX_BUFFS {
        let num = r.buff_type_at(i);
        let mut num2 = r.buff_time_at(i);
        if num == 46 && num2 > 5 {
            num2 = 5.max(num2 / 4);
        }
        if num == 47 && num2 > 5 {
            num2 = 5.max(num2 / 2);
        }
        set_buff_time(r, i, num2)?;
    }
    Ok(())
}

/// `AddBuff_ActuallyTryToAddTheBuff` (pristine 5317).
fn actually_try_to_add_the_buff(r: &mut PlayerRecord, t: i32, time: i32) -> Result<bool, i32> {
    let mut num = -1;
    // Each pass either finds an empty slot or deletes one buff (which empties the last slot), so it ends; the bound only
    // guards a corrupt record.
    let mut passes = 0;
    while num == -1 {
        passes += 1;
        if passes > MAX_BUFFS + 2 {
            return Err(PLAYER_ERR_BAD_STATE);
        }
        let mut num2 = -1;
        for i in 0..MAX_BUFFS {
            if !buff_has(r.buff_type_at(i), BUFF_DEBUFF)? {
                num2 = i;
                break;
            }
        }
        if num2 == -1 {
            return Ok(false);
        }
        for j in num2..MAX_BUFFS {
            if r.buff_type_at(j) == 0 {
                num = j;
                break;
            }
        }
        if num == -1 {
            del_buff(r, num2)?;
        }
    }
    set_buff_type(r, num, t)?;
    set_buff_time(r, num, time)?;
    Ok(true)
}

/// `AddBuff_RemoveOldMeleeBuffsOfMatchingType` (pristine 5353; `i--` after a delete, as pristine).
fn remove_old_melee_buffs_of_matching_type(r: &mut PlayerRecord, t: i32, info: &BuffInfo) -> Result<(), i32> {
    if !info.has(BUFF_MELEE) {
        return Ok(());
    }
    let mut i = 0;
    while i < MAX_BUFFS {
        let bt = r.buff_type_at(i);
        if bt != t && buff_has(bt, BUFF_MELEE)? {
            del_buff(r, i)?;
            i -= 1;
        }
        i += 1;
    }
    Ok(())
}

/// `AddBuff_RemoveOldPetBuffsOfMatchingType` (pristine 5369).
fn remove_old_pet_buffs_of_matching_type(r: &mut PlayerRecord, info: &BuffInfo) -> Result<(), i32> {
    if info.has(BUFF_LIGHT_PET) {
        for i in 0..MAX_BUFFS {
            if buff_has(r.buff_type_at(i), BUFF_LIGHT_PET)? {
                del_buff(r, i)?;
            }
        }
    }
    if !info.has(BUFF_VANITY_PET) {
        return Ok(());
    }
    for j in 0..MAX_BUFFS {
        if buff_has(r.buff_type_at(j), BUFF_VANITY_PET)? {
            del_buff(r, j)?;
        }
    }
    Ok(())
}

/// `AddBuff_TryUpdatingExistingBuffTime` (pristine 5394).
fn try_updating_existing_buff_time(r: &mut PlayerRecord, t: i32, time: i32, info: &BuffInfo) -> Result<bool, i32> {
    for i in 0..MAX_BUFFS {
        if r.buff_type_at(i) != t {
            continue;
        }
        let num = info.add_time_cap;
        if num > 0 {
            let mut v = r.buff_time_at(i).wrapping_add(time);
            if v > num {
                v = num;
            }
            set_buff_time(r, i, v)?;
        } else if r.buff_time_at(i) < time {
            set_buff_time(r, i, time)?;
        }
        return Ok(true);
    }
    Ok(false)
}

/// `AddBuff_DetermineBuffTimeToAdd` (pristine 5420).
fn determine_buff_time_to_add(r: &PlayerRecord, input: &PlayerWorldInput, t: i32, time: i32) -> Result<i32, i32> {
    let info = buff_info(t)?;
    let mut time = time;
    if r.dead_cells_potion_station != 0 && info.has(BUFF_EXTENDED_BY_DEAD_CELLS_STATION) {
        time = (time as f32 * 1.2f32) as i32;
    }
    if input.has(PLAYER_WORLD_EXPERT) && info.has(BUFF_EXTENDED_WITH_DIFFICULTY) {
        time = (input.debuff_time_multiplier * time as f32) as i32;
    }
    if r.resist_cold != 0 {
        match t {
            46 => return Ok(time / 4),
            47 => return Ok(time / 2),
            _ => {}
        }
    }
    Ok(time)
}

/// `UpdateBuffs_NebulaBuffs(ref int nebulaLevel, int baseBuffId, int b)` (pristine 12157): returns the new `nebulaLevel`.
pub fn nebula_buffs(r: &mut PlayerRecord, base_buff_id: i32, b: i32) -> Result<i32, i32> {
    let mut level = 1 + buff_type_checked(r, b)? - base_buff_id;
    if buff_time_checked(r, b)? == 2 && level > 1 {
        level -= 1;
        set_buff_type(r, b, buff_type_checked(r, b)? - 1)?;
        set_buff_time(r, b, 480)?;
    }
    Ok(level)
}

/// `BuffHandle_SpawnPetIfNeeded(ref bool petBool, int petProjID, int buffIndex)` (pristine 12321). The caller sets its
/// `petBool` record field to true first (pristine's first statement; nothing in between reads it). Returns the pet's
/// SPAWN_PROJECTILE (source `GetProjectileSource_Buff(buffIndex)`) when pristine would spawn it, for the caller to yield.
pub fn spawn_pet_if_needed(r: &PlayerRecord, input: &PlayerWorldInput, pet_proj: i32, buff_index: i32) -> Result<Option<PlayerCommand>, i32> {
    let flag = owned_count_checked(r, pet_proj)? <= 0;
    let (mut cx, cy) = r.center();
    if buff_type_checked(r, buff_index)? == 341 {
        let num = 10.0f32;
        if pet_proj == 934 {
            cx += num * r.direction as f32;
        } else {
            cx -= num * r.direction as f32;
        }
    }
    if flag && r.who_am_i == input.my_player {
        let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
        c.floats[0] = cx;
        c.floats[1] = cy;
        c.ints[0] = pet_proj;
        c.ints[1] = 0;
        c.ints[2] = r.who_am_i;
        c.ints[3] = PROJ_SOURCE_BUFF;
        c.ints[4] = buff_index;
        return Ok(Some(c));
    }
    Ok(None)
}

/// `BuffHandle_SpawnPetIfNeededAndSetTime(int buffIndex, ref bool petBool, int petProjID, int buffTimeToGive = 18000)`
/// (pristine 12315): `buffTime[buffIndex] = buffTimeToGive`, then [`spawn_pet_if_needed`].
pub fn spawn_pet_if_needed_and_set_time(r: &mut PlayerRecord, input: &PlayerWorldInput, buff_index: i32, pet_proj: i32, buff_time_to_give: i32) -> Result<Option<PlayerCommand>, i32> {
    set_buff_time(r, buff_index, buff_time_to_give)?;
    spawn_pet_if_needed(r, input, pet_proj, buff_index)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A buff table for tests: `count` rows, with the pristine facts the tests below use (installed once; every test
    /// sees the same table, so parallel tests never race on it).
    pub(crate) fn install_test_table() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let mut rows = vec![BuffInfo { mount_type: -1, sorting_priority_food: -1, ..BuffInfo::default() }; 400];
            for t in [20, 21, 22, 23, 24, 30, 31, 32, 33, 39, 44, 46, 47, 69, 70, 80, 88, 94, 119] {
                rows[t].flags |= BUFF_DEBUFF;
            }
            for t in [20, 24, 30, 31, 39, 44, 46, 47, 69, 70] {
                rows[t].flags |= BUFF_PVP;
            }
            for t in [20, 22, 23, 24, 30, 31, 32, 33, 39, 44, 46, 47, 69, 70, 80] {
                rows[t].flags |= BUFF_EXTENDED_WITH_DIFFICULTY;
            }
            for t in 71..=79 {
                rows[t].flags |= BUFF_MELEE;
            }
            for t in [26, 206, 207, 332, 333, 334] {
                rows[t].flags |= BUFF_IS_FED_STATE;
            }
            rows[19].flags |= BUFF_LIGHT_PET;
            rows[27].flags |= BUFF_LIGHT_PET;
            rows[40].flags |= BUFF_VANITY_PET;
            rows[41].flags |= BUFF_VANITY_PET;
            rows[94].add_time_cap = 600;
            rows[383].add_time_cap = 43200;
            assert_eq!(trs_player_set_buff_table(rows.as_ptr(), rows.len() as i32, std::mem::size_of::<BuffInfo>() as i32), 0);
        });
    }

    fn rec() -> PlayerRecord {
        PlayerRecord { who_am_i: 0, ..PlayerRecord::default() }
    }

    fn buffs(r: &PlayerRecord) -> Vec<(i32, i32)> {
        (0..MAX_BUFFS).map(|i| (r.buff_type_at(i), r.buff_time_at(i))).filter(|&(t, _)| t != 0).collect()
    }

    #[test]
    fn add_buff_extends_replaces_and_respects_immunity() {
        install_test_table();
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let mut r = rec();
        assert_eq!(add_buff(&mut r, &input, 2, 600, false), Ok(None));
        assert_eq!(add_buff(&mut r, &input, 2, 300, false), Ok(None), "a shorter time does not shorten");
        assert_eq!(add_buff(&mut r, &input, 5, 900, false), Ok(None));
        assert_eq!(buffs(&r), vec![(2, 600), (5, 900)]);
        // Additive cap (type 94: 600).
        add_buff(&mut r, &input, 94, 400, false).unwrap();
        add_buff(&mut r, &input, 94, 400, false).unwrap();
        assert_eq!(buffs(&r)[2], (94, 600));
        // Melee buffs replace each other; fed states replace each other.
        add_buff(&mut r, &input, 71, 100, false).unwrap();
        add_buff(&mut r, &input, 73, 100, false).unwrap();
        assert!(buffs(&r).iter().all(|&(t, _)| t != 71) && buffs(&r).contains(&(73, 100)));
        add_buff(&mut r, &input, 26, 100, false).unwrap();
        add_buff(&mut r, &input, 206, 100, false).unwrap();
        assert!(buffs(&r).iter().all(|&(t, _)| t != 26) && buffs(&r).contains(&(206, 100)));
        // Immunity and expert scaling.
        r.set_buff_immune_bit(24, true);
        add_buff(&mut r, &input, 24, 100, false).unwrap();
        assert!(buffs(&r).iter().all(|&(t, _)| t != 24));
        let expert = PlayerWorldInput { world_flags: PLAYER_WORLD_EXPERT, debuff_time_multiplier: 2.0, ..input };
        add_buff(&mut r, &expert, 20, 100, false).unwrap();
        assert!(buffs(&r).contains(&(20, 200)));
        assert_eq!(find_buff_index(&r, 20), Ok(buffs(&r).iter().position(|&(t, _)| t == 20).unwrap() as i32));
        assert_eq!(find_buff_index(&r, 24), Ok(-1));
        assert_eq!(find_buff_index(&r, 9999), Err(PLAYER_ERR_TABLE));
        // A remote client forwards PvP buffs and changes nothing.
        let client = PlayerWorldInput { net_mode: 1, my_player: 3, ..input };
        let before = r;
        let c = add_buff(&mut r, &client, 20, 50, false).unwrap().unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[3], { c.floats }[0], { c.floats }[1]), (PLAYER_CMD_NET_SEND, 55, 0, 20.0, 50.0));
        assert_eq!(add_buff(&mut r, &client, 2, 50, false), Ok(None));
        assert!(r == before);
    }

    #[test]
    fn del_and_clear_compact_the_list_and_count_buffs_keeps_its_quirk() {
        install_test_table();
        let input = PlayerWorldInput::default();
        let mut r = rec();
        for t in [2, 3, 5, 3] {
            add_buff(&mut r, &input, t, 60, false).unwrap();
        }
        assert_eq!(buffs(&r), vec![(2, 60), (3, 60), (5, 60)]);
        del_buff(&mut r, 0).unwrap();
        assert_eq!(buffs(&r), vec![(3, 60), (5, 60)]);
        assert_eq!(({ r.buff_type }[0], { r.buff_type }[1], { r.buff_type }[2]), (3, 5, 0));
        assert_eq!(count_buffs(&r), 2);
        clear_buff(&mut r, 5).unwrap();
        assert_eq!(buffs(&r), vec![(3, 60)]);
        assert_eq!(del_buff(&mut r, 44), Err(PLAYER_ERR_TABLE));
        // A full list of debuffs: the new buff replaces nothing and is dropped.
        let mut full = rec();
        let debuffs = [20, 21, 22, 23, 24, 30, 31, 32, 33, 39, 44, 46, 47, 69, 70, 80, 88, 94, 119];
        for k in 0..MAX_BUFFS {
            set_buff_type(&mut full, k, debuffs[k as usize % debuffs.len()]).unwrap();
            set_buff_time(&mut full, k, 10).unwrap();
        }
        let before = full;
        add_buff(&mut full, &input, 2, 60, false).unwrap();
        assert!(full == before);
    }

    #[test]
    fn pets_and_nebula_helpers() {
        install_test_table();
        let input = PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() };
        let mut r = PlayerRecord { width: 20, height: 42, direction: 1, ..rec() };
        set_buff_type(&mut r, 3, 341).unwrap();
        let c = spawn_pet_if_needed_and_set_time(&mut r, &input, 3, 934, 18000).unwrap().unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[3], { c.ints }[4], { c.floats }[0], { c.floats }[1]), (PLAYER_CMD_SPAWN_PROJECTILE, 934, PROJ_SOURCE_BUFF, 3, 20.0, 21.0));
        assert_eq!(r.buff_time_at(3), 18000);
        let mut counts = r.owned_projectile_counts;
        counts[934] = 1;
        r.owned_projectile_counts = counts;
        assert_eq!(spawn_pet_if_needed(&r, &input, 934, 3), Ok(None));
        let mut n = rec();
        set_buff_type(&mut n, 0, 175).unwrap();
        set_buff_time(&mut n, 0, 2).unwrap();
        assert_eq!(nebula_buffs(&mut n, 173, 0), Ok(2));
        assert_eq!((n.buff_type_at(0), n.buff_time_at(0)), (174, 480));
    }

    #[test]
    fn chain_hand_overs_keep_j() {
        let mut state = PlayerState { phase: 7, scratch: [3; 8], ..PlayerState::default() };
        state.locals[BUFF_J] = 5;
        let c = segment_next(&mut state, SEGMENT_B).unwrap();
        assert_eq!(({ c.kind }, { state.phase }, { state.scratch }[0], buff_j(&state)), (SEGMENT_NEXT, SEGMENT_B, 0, 5));
        next_buff(&mut state).unwrap();
        assert_eq!(({ state.phase }, buff_j(&state)), (LOOP_HEAD, 6));
        assert_eq!(segment_next(&mut state, 3000), Err(PLAYER_ERR_BAD_STATE));
    }
}
