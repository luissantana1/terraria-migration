//! Shared helpers of the ItemCheck units (ABI 33, plans/player-itemcheck-brief.md). Shared file: porters do not edit it;
//! a helper you need that is not here goes in your own unit file.
//!
//! Ported here (they are outside the ItemCheck family's line range but every unit calls them):
//! * `SetItemTime` 4391, `ApplyItemTime` 4401 / 4406, `SetDummyItemTime` 4417, `SetItemAnimation` 4428 / 4438,
//!   `ApplyItemAnimation` 4448 (pristine Player.cs);
//! * the properties `ItemTimeIsZero` 4048, `ItemAnimationJustStarted` 4050, `UsingOrReusingItem` 4052;
//! * `GetSlowMagicMultiplier` 47539 (the constant 2.5).
//!
//! `DebugOptions.LogItemUse` (a chat line per call) is off in release builds and not ported. `DebugOptions.ManaV2` is a
//! mutable static that defaults to `true` (Testing/DebugOptions.cs); it is read as `true` here (validation notes).

use super::*;

/// `DebugOptions.ManaV2` as shipped.
pub const DEBUG_MANA_V2: bool = true;

/// `Player.GetSlowMagicMultiplier()`.
pub fn slow_magic_multiplier() -> f32 {
    2.5
}

/// `SetItemTime(frames)`.
pub fn set_item_time(r: &mut PlayerRecord, frames: i32) {
    r.item_time = frames;
    r.item_time_max = frames;
}

/// `ApplyItemTime(sItem)`.
pub fn apply_item_time(r: &mut PlayerRecord, item: &ItemRecord) {
    set_item_time(r, item.use_time);
}

/// `ApplyItemTime(sItem, multiplier)`.
pub fn apply_item_time_mult(r: &mut PlayerRecord, item: &ItemRecord, multiplier: f32) {
    let use_time = item.use_time;
    let mut val = (use_time as f32 * multiplier) as i32;
    if use_time > 0 {
        val = val.max(1);
    }
    set_item_time(r, val);
}

/// `SetDummyItemTime(frames)`.
pub fn set_dummy_item_time(r: &mut PlayerRecord, frames: i32) {
    r.item_animation = frames;
    r.item_time = frames;
    r.item_time_max = frames + 1;
}

/// `SetItemAnimation(frames)`.
pub fn set_item_animation(r: &mut PlayerRecord, frames: i32) {
    r.item_animation = frames;
    r.item_animation_max = frames;
}

/// `SetItemAnimation(baseFrames, multiplier)`.
pub fn set_item_animation_mult(r: &mut PlayerRecord, base_frames: i32, multiplier: f32) {
    let mut val = (base_frames as f32 * multiplier) as i32;
    if base_frames > 0 {
        val = val.max(1);
    }
    set_item_animation(r, val);
}

/// `ApplyItemAnimation(sItem)`; `row` is the item's table row (its `ItemID.Sets` facts).
pub fn apply_item_animation(r: &mut PlayerRecord, row: &PlayerItemRow) {
    let item = row.record;
    let mut num = 0;
    if item.auto_reuse != 0 && item.reuse_delay == 0 && item.use_time <= item.use_animation && item.shoot > 0 && item.use_style == 5 {
        num = 1;
    }
    if item.melee != 0 && !row.set(PLAYER_ITEM_SET_NO_MELEE_SPEED_BONUS) {
        let m = r.melee_speed;
        set_item_animation_mult(r, item.use_animation, m);
    } else if item.summon != 0 && row.set(PLAYER_ITEM_SET_SUMMONER_WEAPON_SCALES_WITH_ATTACK_SPEED) {
        let m = r.summoner_weapon_speed_bonus * r.whip_use_time_multiplier;
        set_item_animation_mult(r, item.use_animation, m);
    } else if DEBUG_MANA_V2 && item.mana > 0 && r.slow_magic_use != 0 {
        set_item_animation_mult(r, item.use_animation, slow_magic_multiplier());
        r.item_animation += num;
        r.item_animation_max += num;
    } else if item.create_tile >= 0 {
        let m = r.tile_speed;
        set_item_animation_mult(r, item.use_animation, m);
    } else if item.create_wall >= 0 {
        let m = r.wall_speed;
        set_item_animation_mult(r, item.use_animation, m);
    } else {
        set_item_animation(r, item.use_animation + num);
    }
    r.reuse_delay = item.reuse_delay;
}

/// `ItemTimeIsZero`.
pub fn item_time_is_zero(r: &PlayerRecord) -> bool {
    r.item_time == 0
}

/// `ItemAnimationJustStarted`.
pub fn item_animation_just_started(r: &PlayerRecord) -> bool {
    r.item_animation == r.item_animation_max - 1
}

/// `UsingOrReusingItem`.
pub fn using_or_reusing_item(r: &PlayerRecord) -> bool {
    if r.item_animation <= 0 && r.reuse_delay <= 0 && r.channel == 0 {
        return r.pending_item_reuse != 0;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_time_and_animation_follow_pristine() {
        let mut r = PlayerRecord::default();
        let mut item = ItemRecord::new_item();
        item.use_time = 10;
        item.use_animation = 20;
        apply_item_time_mult(&mut r, &item, 0.01);
        assert_eq!(({ r.item_time }, { r.item_time_max }), (1, 1), "a positive use time never rounds to 0");
        set_dummy_item_time(&mut r, 5);
        assert_eq!(({ r.item_animation }, { r.item_time }, { r.item_time_max }), (5, 5, 6));
        // Melee with a speed bonus; a gun-style auto-reuse shooter gets one extra frame.
        let mut row = PlayerItemRow { record: item, ..PlayerItemRow::default() };
        row.record.melee = 1;
        row.record.reuse_delay = 3;
        r.melee_speed = 0.5;
        apply_item_animation(&mut r, &row);
        assert_eq!(({ r.item_animation }, { r.item_animation_max }, { r.reuse_delay }), (10, 10, 3));
        row.sets = PLAYER_ITEM_SET_NO_MELEE_SPEED_BONUS;
        row.record.reuse_delay = 0;
        row.record.auto_reuse = 1;
        row.record.shoot = 14;
        row.record.use_style = 5;
        apply_item_animation(&mut r, &row);
        assert_eq!({ r.item_animation }, 21);
        assert!(!item_animation_just_started(&r));
        r.item_animation = 20;
        assert!(item_animation_just_started(&r));
        assert!(using_or_reusing_item(&r));
    }
}
