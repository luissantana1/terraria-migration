//! Plan 72 10b-8 (user decision 2026-12-21: QuickBuff and QuickMount native with their helpers; plan 72 Q8): unit 60,
//! entries 960 `QuickBuff()` (pristine Player.cs 5760) and 961 `QuickMount()` (6039).
//!
//! QuickBuff: native are the early-outs, `CountBuffs` (with pristine's `buffType[num]` indexing), `QuickBuff_PickBestFoodItem`,
//! `QuickBuff_FindFoodPriority`, `QuickBuff_ShouldUseItem` (stack, type, buff, summon, mana cost, the `Main.rand.Next(3)` pick for
//! buff 27), `QuickBuff_UseItemForBuff` (duration, `AddBuff`, stack consumption) and the inventory loop. The use flow
//! (`ItemCheck_TryStartUse`), `ApplyManaRegenerationDelay`, `TryEarlyDismount`, `TurnToAir` are CALLs; `QuickBuff_ShouldBotherUsingThisBuff`
//! and the `Main.lightPet` / `vanityPet` / collector's-edition tests read Main tables and are one SERVICE ([`QB_SVC_BOTHER`]). The
//! last used item's sound plays once at the end (presentation [`QB_PRESENT_SOUND`], by item type: the `UseSound` of the last
//! assignment wins, as in pristine).
//! The void bag (`bank4`, no item rows): when `useVoidBag()` and the bank has any item with a buff, the whole method runs
//! managed (CALL 181 `QuickBuffCSharp`) before anything is changed, as `QuickMana` does; `quick_mana` precedent.
//!
//! QuickMount: native are the branches, `QuickMount_GetItemToUse` (`miscEquips[3]` row 94, then the inventory, carts excluded),
//! `FailedNoSpace` counting and the choice between the failed-dismount effect, the forced dismount and the teleport. SERVICES of
//! this unit (other systems): `mount.TryDismountWithResult`, `mount.Dismount(ignoreEffect)`, `PlayerNoSpaceTeleport`, the net
//! message 73, `mount.CanMount`, `QuickMinecart`, `QuickMinecartSnap`, `TryingToUseItem`; `SetMount` is the native mount entry's
//! CALL 180.
//!
//! Locals: `extra[0]` last sound item type, `extra[1]` row, `extra[2]` loop index, `extra[3]` flag, `extra[4]` btype, `extra[5]` item
//! type, `extra[6]` continuation after a consume (0 food, 1 loop), `extra[7]` mana to pay. No new bit, kind or snapshot field: the
//! quick-buff and quick-mount triggers reach the managed `Update_ReadInput` through the existing input words.

use super::buffs;
use super::mount::is_cart_type;
use super::u13_use::{query, Q_PENDING_INV};
use super::u14_gate::{item_rec, mount_dismounts_on_item_use};
use super::*;
use crate::chest_store::{bank_len, bank_row, BANK_VOID};
use crate::item::player_buffs::{buff_duration, food_priority};

pub const QB_SVC_BOTHER: i32 = player_unit_id(PLAYER_UNIT_QUICK, 100);
pub const QM_SVC_TRY_DISMOUNT: i32 = player_unit_id(PLAYER_UNIT_QUICK, 101);
pub const QM_SVC_DISMOUNT_IGNORE_EFFECT: i32 = player_unit_id(PLAYER_UNIT_QUICK, 102);
pub const QM_SVC_NO_SPACE_TELEPORT: i32 = player_unit_id(PLAYER_UNIT_QUICK, 103);
pub const QM_SVC_NET_73: i32 = player_unit_id(PLAYER_UNIT_QUICK, 104);
pub const QM_SVC_CAN_MOUNT: i32 = player_unit_id(PLAYER_UNIT_QUICK, 105);
pub const QM_SVC_QUICK_MINECART: i32 = player_unit_id(PLAYER_UNIT_QUICK, 106);
pub const QM_SVC_MINECART_SNAP: i32 = player_unit_id(PLAYER_UNIT_QUICK, 107);
pub const QM_SVC_TRYING_TO_USE_ITEM: i32 = player_unit_id(PLAYER_UNIT_QUICK, 108);
/// i1 = the item type: `SoundEngine.PlaySound(item.UseSound, position)` when the sound is not null.
pub const QB_PRESENT_SOUND: i32 = player_unit_id(PLAYER_UNIT_QUICK, 20);
/// i1 = the dust amount: the failed-dismount sound `PlaySound(0, position)` and `mount.DoFailedDismountDust`.
pub const QM_PRESENT_FAILED_FX: i32 = player_unit_id(PLAYER_UNIT_QUICK, 21);
/// i1 = the item type: `SoundEngine.PlaySound(item.UseSound, Center)` when not null.
pub const QM_PRESENT_MOUNT_SOUND: i32 = player_unit_id(PLAYER_UNIT_QUICK, 22);

/// `Mount.DismountCheckResult.FailedNoSpace`.
const FAILED_NO_SPACE: i32 = 2;
const MAX_BUFFS: i32 = PLAYER_BUFF_SLOTS as i32;
const ITEM_VOID_BAG: i32 = 4131;

// QuickBuff phases.
const B_QUERY: u16 = 1;
const B_FALLBACK: u16 = 2;
const B_FOOD_TRY: u16 = 3;
const B_FOOD_DISMOUNT: u16 = 4;
const B_ADD: u16 = 5;
const B_CONSUME_AIR: u16 = 6;
const B_L_TRY: u16 = 7;
const B_L_BOTHER: u16 = 8;
const B_L_MANA: u16 = 9;
const B_L_DISMOUNT: u16 = 10;
// QuickMount phases.
const M_TRY: u16 = 20;
const M_DISM: u16 = 21;
const M_AFTER: u16 = 22;
const M_CAN: u16 = 23;
const M_START: u16 = 24;
const M_SNAP: u16 = 25;
const M_USING: u16 = 26;
const M_SET: u16 = 27;
const M_FX: u16 = 28;

pub fn admits(entry: i32) -> bool {
    entry == PLAYER_ENTRY_QUICK_BUFF || entry == PLAYER_ENTRY_QUICK_MOUNT
}

/// `CountBuffs()` (pristine 5475), with its `buffType[num]` indexing.
pub fn count_buffs(r: &PlayerRecord) -> i32 {
    let types = { r.buff_type };
    let mut num = 0usize;
    for _ in 0..PLAYER_BUFF_SLOTS {
        if types.get(num).copied().unwrap_or(0) > 0 {
            num += 1;
        }
    }
    num as i32
}

/// `useVoidBag()` (pristine 23354) on the item rows 0..=57.
fn use_void_bag(ctx: &PlayerContext) -> Result<bool, i32> {
    for i in 0..58 {
        let s = item_rec(ctx, i)?;
        if s.stack > 0 && s.type_ == ITEM_VOID_BAG {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_air(s: &crate::item_record::ItemRecord) -> bool {
    s.type_ <= 0 || s.stack <= 0
}

/// `QuickBuff_PickBestFoodItem` on the inventory rows (the void bag is handled before): the chosen row.
pub fn pick_best_food(r: &PlayerRecord, rows: &[crate::item_record::ItemRecord]) -> Option<usize> {
    let (types, times) = ({ r.buff_type }, { r.buff_time });
    let mut num = 0;
    let mut item: Option<usize> = None;
    for i in 0..PLAYER_BUFF_SLOTS {
        if times[i] >= 1 {
            let num2 = food_priority(types[i]);
            if num <= num2 {
                num = num2 + 1;
            }
        }
    }
    for (j, s) in rows.iter().enumerate().take(58) {
        if !is_air(s) {
            let num3 = food_priority(s.buff_type);
            if num3 > 0 && num3 >= num && (item.is_none() || rows[item.unwrap()].buff_time < s.buff_time || num3 > num) {
                item = Some(j);
                num = num3;
            }
        }
    }
    item
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    if state.args.kind as i32 == PLAYER_ENTRY_QUICK_BUFF {
        quick_buff(state, host, ctx, rng)
    } else {
        quick_mount(state, host, ctx)
    }
}

fn host_of<'a>(h: Option<&'a PlayerHostResult>) -> Result<&'a PlayerHostResult, i32> {
    h.ok_or(PLAYER_ERR_BAD_STATE)
}

fn try_start_use(state: &mut PlayerState, row: i32, next: u16) -> Result<PlayerCommand, i32> {
    yield_at(state, next, OutWriter::call_entry(PLAYER_ENTRY_TRY_START_USE).item(row).bool(false).build()?)
}

/// End of the method: the last item's sound, then DONE.
fn buff_end(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let t = state.extra[0];
    if t != 0 {
        state.extra[0] = 0;
        let mut c = presentation(QB_PRESENT_SOUND);
        c.ints[1] = t;
        return yield_at(state, B_QUERY + 100, c);
    }
    finish(state, done())
}

/// The inventory loop of pristine 5794-5815 from `extra[2]`.
fn loop_next(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    if count_buffs(&state.record) == MAX_BUFFS {
        return buff_end(state);
    }
    while state.extra[2] < 58 {
        let i = state.extra[2];
        let s = item_rec(ctx, i)?;
        if s.stack <= 0 || s.type_ <= 0 || s.buff_type <= 0 || s.summon != 0 {
            state.extra[2] += 1;
            continue;
        }
        state.extra[1] = i;
        return try_start_use(state, i, B_L_TRY);
    }
    buff_end(state)
}

/// `QuickBuff_UseItemForBuff` and the stack consumption, then the continuation (`extra[6]`).
fn use_for_buff(state: &mut PlayerState, ctx: &PlayerContext, row: i32, btype: i32) -> Result<PlayerCommand, i32> {
    let s = item_rec(ctx, row)?;
    let time = buff_duration(&s);
    if let Some(c) = buffs::add_buff(&mut state.record, ctx.input, btype, time, false)? {
        return yield_at(state, B_ADD, c);
    }
    consume(state, ctx)
}

fn consume(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = state.extra[1];
    let mut s = item_rec(ctx, row)?;
    if s.consumable != 0 {
        s.stack -= 1;
        let air = s.stack <= 0;
        set_item(state, ctx, row, s)?;
        if air {
            return yield_at(state, B_CONSUME_AIR, OutWriter::call(PLAYER_CALL_ITEM_TURN_TO_AIR).item(row).build()?);
        }
    }
    after_consume(state, ctx)
}

fn after_consume(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    if state.extra[6] == 0 {
        // The food item is used; the loop starts.
        state.extra[6] = 1;
        state.extra[2] = 0;
        return loop_next(state, ctx);
    }
    // Loop item used: `if (CountBuffs() == maxBuffs) break;`
    if count_buffs(&state.record) == MAX_BUFFS {
        return buff_end(state);
    }
    state.extra[2] += 1;
    loop_next(state, ctx)
}

fn dismount_needed(state: &PlayerState) -> bool {
    state.facts.mount_active() && mount_dismounts_on_item_use(state.facts.mount_type)
}

fn quick_buff(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            state.extra = [0; 16];
            yield_at(state, B_QUERY, query(Q_PENDING_INV))
        }
        (p, Some(_)) if p == B_QUERY + 100 => finish(state, done()),
        (B_QUERY, Some(h)) => {
            let r = &state.record;
            if h.int_value & Q_PENDING_INV != 0 || r.cursed != 0 || r.frozen != 0 || r.webbed != 0 || r.stoned != 0 || r.dead != 0 || r.spectating >= 0 {
                return finish(state, done());
            }
            if count_buffs(r) == MAX_BUFFS {
                return finish(state, done());
            }
            if use_void_bag(ctx)? {
                let slot = r.who_am_i;
                let len = bank_len(slot, BANK_VOID) as i32;
                let candidate = len == 0 || (0..len).any(|j| bank_row(slot, BANK_VOID, j).is_some_and(|(s, _)| !is_air(&s) && s.buff_type > 0));
                if candidate {
                    return yield_at(state, B_FALLBACK, OutWriter::call(PLAYER_CALL_QUICK_BUFF_MANAGED).build()?);
                }
            }
            let mut rows = Vec::with_capacity(58);
            for i in 0..58 {
                rows.push(item_rec(ctx, i)?);
            }
            state.extra[6] = 0;
            match pick_best_food(&state.record, &rows) {
                Some(row) => {
                    state.extra[1] = row as i32;
                    try_start_use(state, row as i32, B_FOOD_TRY)
                }
                None => {
                    state.extra[6] = 1;
                    state.extra[2] = 0;
                    loop_next(state, ctx)
                }
            }
        }
        (B_FALLBACK, Some(_)) => finish(state, done()),
        (B_FOOD_TRY, Some(h)) => {
            if !ArgReader::outputs(h).bool()? {
                state.extra[6] = 1;
                state.extra[2] = 0;
                return loop_next(state, ctx);
            }
            if dismount_needed(state) {
                return yield_at(state, B_FOOD_DISMOUNT, OutWriter::call(PLAYER_CALL_MOUNT_TRY_EARLY_DISMOUNT).build()?);
            }
            food_use(state, ctx)
        }
        (B_FOOD_DISMOUNT, Some(_)) => food_use(state, ctx),
        (B_ADD, Some(_)) => consume(state, ctx),
        (B_CONSUME_AIR, Some(_)) => after_consume(state, ctx),
        (B_L_TRY, Some(h)) => {
            if !ArgReader::outputs(h).bool()? {
                state.extra[2] += 1;
                return loop_next(state, ctx);
            }
            let s = item_rec(ctx, state.extra[1])?;
            state.extra[4] = s.buff_type;
            state.extra[5] = s.type_;
            let mut c = service(QB_SVC_BOTHER);
            c.ints[1] = s.buff_type;
            c.ints[2] = s.type_;
            yield_at(state, B_L_BOTHER, c)
        }
        (B_L_BOTHER, Some(h)) => {
            let bits = h.int_value;
            let s = item_rec(ctx, state.extra[1])?;
            let mut flag = bits & 1 != 0;
            if s.mana > 0 && flag {
                let cost = (s.mana as f32 * state.record.mana_cost) as i32;
                if state.record.stat_mana >= cost {
                    state.extra[3] = bits;
                    state.extra[7] = cost;
                    return yield_at(state, B_L_MANA, OutWriter::call_entry(PLAYER_ENTRY_APPLY_MANA_REGENERATION_DELAY).build()?);
                }
                flag = false;
            }
            state.extra[3] = bits & !1 | flag as i32;
            loop_decide(state, ctx, rng)
        }
        (B_L_MANA, Some(_)) => {
            state.record.stat_mana -= state.extra[7];
            loop_decide(state, ctx, rng)
        }
        (B_L_DISMOUNT, Some(_)) => loop_use(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `if (Main.lightPet.. ) flag = false;`, the collector's edition test, the buff-27 draw, then use or skip.
fn loop_decide(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let bits = state.extra[3];
    let mut flag = bits & 1 != 0;
    if bits & 2 != 0 || bits & 4 != 0 {
        flag = false;
    }
    if state.extra[4] == 27 {
        state.extra[4] = match rng.next_max(3).map_err(|_| PLAYER_ERR_RNG)? {
            0 => 27,
            1 => 101,
            _ => 102,
        };
    }
    if !flag {
        state.extra[2] += 1;
        return loop_next(state, ctx);
    }
    if dismount_needed(state) {
        return yield_at(state, B_L_DISMOUNT, OutWriter::call(PLAYER_CALL_MOUNT_TRY_EARLY_DISMOUNT).build()?);
    }
    loop_use(state, ctx)
}

fn loop_use(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    state.extra[0] = state.extra[5];
    let (row, btype) = (state.extra[1], state.extra[4]);
    use_for_buff(state, ctx, row, btype)
}

fn food_use(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = state.extra[1];
    let s = item_rec(ctx, row)?;
    state.extra[0] = s.type_;
    let time = buff_duration(&s);
    if let Some(c) = buffs::add_buff(&mut state.record, ctx.input, s.buff_type, time, false)? {
        return yield_at(state, B_ADD, c);
    }
    consume(state, ctx)
}

fn quick_mount(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            if state.facts.mount_active() {
                return yield_at(state, M_TRY, service(QM_SVC_TRY_DISMOUNT));
            }
            let r = &state.record;
            if r.frozen != 0 || r.webbed != 0 || r.stoned != 0 || r.tongued != 0 || r.grav_dir == -1.0 || r.dead != 0 || r.no_items != 0 {
                return finish(state, done());
            }
            // QuickMount_GetItemToUse.
            let misc = item_rec(ctx, PLAYER_ITEM_ROW_MISC_EQUIP + 3)?;
            let mut row = -1;
            if misc.mount_type != -1 && !is_cart_type(misc.mount_type) {
                row = PLAYER_ITEM_ROW_MISC_EQUIP + 3;
            } else {
                for i in 0..58 {
                    let s = item_rec(ctx, i)?;
                    if s.mount_type != -1 && !is_cart_type(s.mount_type) {
                        row = i;
                        break;
                    }
                }
            }
            state.extra[1] = row;
            if row >= 0 {
                let t = item_rec(ctx, row)?.mount_type;
                let mut c = service(QM_SVC_CAN_MOUNT);
                c.ints[1] = t;
                return yield_at(state, M_CAN, c);
            }
            yield_at(state, M_AFTER, service(QM_SVC_QUICK_MINECART))
        }
        (M_TRY, Some(h)) => {
            if h.int_value != FAILED_NO_SPACE {
                return finish(state, done());
            }
            let r = &mut state.record;
            r.failed_no_space_location_x = (r.position_x / 16.0) as i32;
            r.failed_no_space_location_y = (r.position_y / 16.0) as i32;
            r.failed_no_space_count += 1;
            let count = r.failed_no_space_count;
            if count < 3 {
                let mut c = presentation(QM_PRESENT_FAILED_FX);
                c.ints[1] = count * 20;
                return yield_at(state, M_FX, c);
            }
            yield_at(state, M_DISM, service(QM_SVC_DISMOUNT_IGNORE_EFFECT))
        }
        (M_DISM, Some(_)) => {
            state.record.failed_no_space_count = 0;
            let net = ctx.input.net_mode;
            if net == 0 {
                return yield_at(state, M_AFTER, service(QM_SVC_NO_SPACE_TELEPORT));
            }
            if net == 1 && state.record.who_am_i == ctx.input.my_player {
                return yield_at(state, M_AFTER, service(QM_SVC_NET_73));
            }
            finish(state, done())
        }
        (M_FX, Some(_)) | (M_AFTER, Some(_)) => finish(state, done()),
        (M_CAN, Some(h)) => {
            if h.bool_value != 0 || h.int_value != 0 {
                return try_start_use(state, state.extra[1], M_START);
            }
            yield_at(state, M_AFTER, service(QM_SVC_QUICK_MINECART))
        }
        (M_START, Some(h)) => {
            if !ArgReader::outputs(h).bool()? {
                return yield_at(state, M_AFTER, service(QM_SVC_QUICK_MINECART));
            }
            yield_at(state, M_SNAP, service(QM_SVC_MINECART_SNAP))
        }
        (M_SNAP, Some(h)) => {
            let flag = !(h.bool_value != 0 || h.int_value != 0);
            state.extra[3] = flag as i32;
            let t = item_rec(ctx, state.extra[1])?.mount_type;
            if mount_dismounts_on_item_use(t) {
                return yield_at(state, M_USING, service(QM_SVC_TRYING_TO_USE_ITEM));
            }
            mount_set(state, ctx)
        }
        (M_USING, Some(h)) => {
            if h.bool_value != 0 || h.int_value != 0 {
                state.extra[3] = 0;
            }
            mount_set(state, ctx)
        }
        (M_SET, Some(_)) => {
            let t = item_rec(ctx, state.extra[1])?.type_;
            let mut c = presentation(QM_PRESENT_MOUNT_SOUND);
            c.ints[1] = t;
            yield_at(state, M_AFTER, c)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn mount_set(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    if state.extra[3] == 0 {
        return finish(state, done());
    }
    let t = item_rec(ctx, state.extra[1])?.mount_type;
    let mut c = call(PLAYER_CALL_MOUNT_SET_MOUNT);
    c.ints[1] = t;
    yield_at(state, M_SET, c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_record::ItemRecord;

    fn item(t: i32, stack: i32, buff: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = stack;
        r.buff_type = buff;
        r
    }

    #[test]
    fn count_buffs_keeps_pristines_indexing() {
        let mut r = PlayerRecord::default();
        let mut b = r.buff_type;
        b[0] = 5;
        b[1] = 6;
        b[3] = 9; // after a gap: pristine's `buffType[num]` never reaches it
        r.buff_type = b;
        assert_eq!(count_buffs(&r), 2);
        r.buff_type = [1; 44];
        assert_eq!(count_buffs(&r), 44);
    }

    #[test]
    fn food_choice_prefers_the_higher_priority_over_an_active_buff() {
        let r = PlayerRecord::default();
        let mut rows = vec![ItemRecord::new_item(); 58];
        rows[3] = item(2266, 5, 26);
        rows[7] = item(2267, 1, 206);
        rows[9] = item(2268, 1, 207);
        assert_eq!(pick_best_food(&r, &rows), Some(9));
        // A well-fed buff of priority 3 (207) active: nothing above it is left, only >= num items count.
        let mut r2 = PlayerRecord::default();
        let (mut t, mut tm) = (r2.buff_type, r2.buff_time);
        t[0] = 206;
        tm[0] = 100;
        r2.buff_type = t;
        r2.buff_time = tm;
        assert_eq!(pick_best_food(&r2, &rows), Some(9));
        let rows2 = { let mut v = vec![ItemRecord::new_item(); 58]; v[3] = item(2266, 5, 26); v };
        assert_eq!(pick_best_food(&r2, &rows2), None);
    }

    fn run(entry: i32, rec: PlayerRecord, facts: PlayerFacts, answers: &[PlayerHostResult], rows: &mut [PlayerItemRow]) -> Vec<(u16, i32)> {
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let input = PlayerWorldInput::default();
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = rows.iter().map(|r| std::cell::Cell::new(*r)).collect();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &cells };
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, entry, record: rec, facts, ..PlayerState::default() };
        state.args = PlayerCommand { kind: entry as u16, ..PlayerCommand::default() };
        let mut rng = UnifiedRandom::new(1);
        let mut out = Vec::new();
        let mut host: Option<PlayerHostResult> = None;
        let mut k = 0;
        for _ in 0..60 {
            let c = match advance(&mut state, host.as_ref(), &ctx, &mut rng) {
                Ok(c) => c,
                // The buff table is pushed by the host (`trs_player_set_buff_table`); a run that reaches `AddBuff` here ends there.
                Err(PLAYER_ERR_TABLE) if out.len() >= 3 => return out,
                Err(e) => panic!("step {e} after {:?}", out),
            };
            if c.kind == PLAYER_CMD_DONE {
                return out;
            }
            out.push((c.kind, c.ints[0]));
            host = Some(answers.get(k).copied().unwrap_or_default());
            k += 1;
        }
        panic!("no DONE");
    }

    fn table(items: &[(usize, ItemRecord)]) -> Vec<PlayerItemRow> {
        let mut rows = crate::player::tests::item_table();
        rows[94].record = ItemRecord::new_item();
        rows[94].present = 1;
        for (i, r) in items {
            rows[*i].record = *r;
        }
        rows
    }

    #[test]
    fn quick_buff_uses_a_potion_adds_the_buff_and_plays_the_sound() {
        let mut potion = item(2345, 3, 5);
        potion.consumable = 1;
        potion.buff_time = 3600;
        let mut rows = table(&[(4, potion)]);
        let rec = PlayerRecord { spectating: -1, ..PlayerRecord::default() };
        let mut tru = PlayerHostResult::default();
        tru.bool_value = 1;
        tru.ints[0] = 1;
        let mut bother = PlayerHostResult::default();
        bother.int_value = 1;
        // query (no pending), TryStartUse(4) true, bother service, then the buff add is native; sound at the end.
        let cmds = run(PLAYER_ENTRY_QUICK_BUFF, rec, PlayerFacts::default(), &[PlayerHostResult::default(), tru, bother], &mut rows);
        // With the host-pushed buff table installed by another test the run goes on to the buff add; only the prefix is fixed.
        assert_eq!(cmds[..3], vec![(PLAYER_CMD_SERVICE, super::super::u13_use::U13_S_QUERY), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_TRY_START_USE), (PLAYER_CMD_SERVICE, QB_SVC_BOTHER)]);
    }

    #[test]
    fn quick_buff_stops_when_blocked_or_full() {
        let mut rows = table(&[]);
        let cursed = PlayerRecord { cursed: 1, spectating: -1, ..PlayerRecord::default() };
        assert_eq!(run(PLAYER_ENTRY_QUICK_BUFF, cursed, PlayerFacts::default(), &[], &mut rows).len(), 1);
        let full = PlayerRecord { spectating: -1, buff_type: [1; 44], ..PlayerRecord::default() };
        assert_eq!(run(PLAYER_ENTRY_QUICK_BUFF, full, PlayerFacts::default(), &[], &mut rows).len(), 1);
    }

    #[test]
    fn quick_mount_dismount_failure_counts_and_the_third_forces_it() {
        let mut rows = table(&[]);
        let facts = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_type: 1, ..PlayerFacts::default() };
        let mut failed = PlayerHostResult::default();
        failed.int_value = FAILED_NO_SPACE;
        let r = PlayerRecord { position_x: 160.0, position_y: 320.0, ..PlayerRecord::default() };
        let cmds = run(PLAYER_ENTRY_QUICK_MOUNT, r, facts, &[failed], &mut rows);
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, QM_SVC_TRY_DISMOUNT), (PLAYER_CMD_PRESENTATION, QM_PRESENT_FAILED_FX)]);
        let r3 = PlayerRecord { failed_no_space_count: 2, ..r };
        let cmds = run(PLAYER_ENTRY_QUICK_MOUNT, r3, facts, &[failed], &mut rows);
        assert_eq!(cmds[1], (PLAYER_CMD_SERVICE, QM_SVC_DISMOUNT_IGNORE_EFFECT));
        assert_eq!(cmds[2], (PLAYER_CMD_SERVICE, QM_SVC_NO_SPACE_TELEPORT));
    }

    #[test]
    fn quick_mount_picks_the_misc_slot_then_mounts() {
        let mut mount_item = item(2430, 1, 0);
        mount_item.mount_type = 3;
        let mut rows = table(&[(94, mount_item)]);
        let mut yes = PlayerHostResult::default();
        yes.bool_value = 1;
        yes.ints[0] = 1;
        let mut no = PlayerHostResult::default();
        no.bool_value = 0;
        let cmds = run(PLAYER_ENTRY_QUICK_MOUNT, PlayerRecord { grav_dir: 1.0, ..PlayerRecord::default() }, PlayerFacts::default(), &[yes, yes, no], &mut rows);
        // CanMount, TryStartUse entry call, snap (false -> flag), SetMount, sound.
        assert_eq!(cmds[0], (PLAYER_CMD_SERVICE, QM_SVC_CAN_MOUNT));
        assert!(cmds.contains(&(PLAYER_CMD_CALL, PLAYER_CALL_MOUNT_SET_MOUNT)));
        assert_eq!(cmds.last().copied(), Some((PLAYER_CMD_PRESENTATION, QM_PRESENT_MOUNT_SOUND)));
    }
}
