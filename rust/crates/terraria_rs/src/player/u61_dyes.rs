//! Plan 72 10b-8 part 5 (a) stop 3 (unit 61, entry 987): `Player.UpdateDyes()` (pristine Player.cs 9868) and `UpdateItemDye` (9702),
//! ported. The item rows give the armour (`GetEffectiveArmor(i)`, rows 61..=80), the effective dyes (`GetEffectiveDye(k)`, rows 81..=90:
//! the host resolves the loadout sharing when it packs them) and the misc dyes (rows 96..=100), so the entry has the 101-row table and the
//! body still reaches it through its CALL (66; the Update entry has no item rows, the user's decision for buffs and equips applies).
//!
//! Statement for statement: the two reset chains (pristine's first chain names `cBalloon` twice and never resets `cBalloonFront`: kept),
//! `skinDyePacked`, the head, body and legs dyes with the robe rule, the misc dyes, then `UpdateItemDye` for each unlocked slot of the
//! 20 (`IsItemSlotUnlockedAndUsable`, native in `u30_equips`), with `hideVisibleAccessory[i % 10]` from the facts. No draw, no service.
//! The `ArmorIDs.*.Count` limits and the back and face layer sets are pristine's constants.

use super::u14_gate::item_rec;
use super::u30_equips::slot_unlocked;
use super::u58_player_frame::{back_in_backpack_layer, back_in_tail_layer};
use super::*;
use crate::item_record::ItemRecord;

pub fn admits(entry: i32) -> bool {
    entry == PLAYER_ENTRY_UPDATE_DYES
}

const HAND_ON_COUNT: i32 = 33;
const HAND_OFF_COUNT: i32 = 19;
const BACK_COUNT: i32 = 42;
const FRONT_COUNT: i32 = 18;
const SHOE_COUNT: i32 = 31;
const WAIST_COUNT: i32 = 18;
const WING_COUNT: i32 = 52;
const SHIELD_COUNT: i32 = 13;
const NECK_COUNT: i32 = 15;
const FACE_COUNT: i32 = 24;
const BALLOON_COUNT: i32 = 20;
const BEARD_COUNT: i32 = 5;

fn face_head_layer(f: i32) -> bool {
    matches!(f, 12 | 10 | 13 | 11)
}
fn face_mask_layer(f: i32) -> bool {
    f == 22
}
fn face_flower_layer(f: i32) -> bool {
    matches!(f, 1 | 6 | 9 | 8)
}
fn balloon_front_layer(b: i32) -> bool {
    b == 18
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    if host.is_some() {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    let mut armor = Vec::with_capacity(20);
    for i in 0..20 {
        armor.push(item_rec(ctx, PLAYER_ITEM_ROW_ARMOR + i)?);
    }
    let mut dyes = Vec::with_capacity(10);
    for k in 0..10 {
        dyes.push(item_rec(ctx, PLAYER_ITEM_ROW_DYE + k)?);
    }
    let mut misc = Vec::with_capacity(5);
    for k in 0..5 {
        misc.push(item_rec(ctx, PLAYER_ITEM_ROW_MISC_DYE + k)?);
    }
    let hide = state.facts.hide_visible_accessory;
    update_dyes(&mut state.record, ctx.input, hide, &armor, &dyes, &misc);
    finish(state, done())
}

/// `UpdateDyes()` over the three row groups.
pub fn update_dyes(r: &mut PlayerRecord, input: &PlayerWorldInput, hide: u32, armor: &[ItemRecord], dyes: &[ItemRecord], misc: &[ItemRecord]) {
    r.c_shield_fallback = -1;
    r.c_head = 0;
    r.c_body = 0;
    r.c_legs = 0;
    r.c_hand_on = 0;
    r.c_hand_off = 0;
    r.c_back = 0;
    r.c_front = 0;
    r.c_shoe = 0;
    r.c_waist = 0;
    r.c_shield = 0;
    r.c_neck = 0;
    r.c_face = 0;
    r.c_face_head = 0;
    r.c_face_flower = 0;
    r.c_face_mask = 0;
    r.c_balloon = 0;
    r.c_wings = 0;
    r.c_carpet = 0;
    r.c_floating_tube = 0;
    r.c_backpack = 0;
    r.c_tail = 0;
    r.c_grapple = 0;
    r.c_mount = 0;
    r.c_minecart = 0;
    r.c_pet = 0;
    r.c_light = 0;
    r.c_yorai = 0;
    r.c_portable_stool = 0;
    r.c_unicorn_horn = 0;
    r.c_angel_halo = 0;
    r.c_beard = 0;
    r.c_minion = 0;
    r.c_lein_shampoo = 0;
    r.c_flame_waker = 0;
    r.c_coat = 0;
    r.skin_dye_packed = 0;
    r.c_head = dyes[0].dye as i32;
    r.c_body = dyes[1].dye as i32;
    r.c_legs = dyes[2].dye as i32;
    if r.wears_robe != 0 {
        r.c_legs = r.c_body;
    }
    r.c_pet = misc[0].dye as i32;
    r.c_light = misc[1].dye as i32;
    r.c_minecart = misc[2].dye as i32;
    r.c_mount = misc[3].dye as i32;
    r.c_grapple = misc[4].dye as i32;
    for i in 0..20 {
        if slot_unlocked(r, input, i as i32) {
            let num = i % 10;
            update_item_dye(r, i < 10, hide >> num & 1 != 0, &armor[i], dyes[num].dye as i32);
        }
    }
    r.c_yorai = r.c_pet;
}

/// `UpdateItemDye(isNotInVanitySlot, isSetToHidden, armorItem, dyeItem)` (pristine 9702); `dye` is `dyeItem.dye`.
fn update_item_dye(r: &mut PlayerRecord, is_not_in_vanity_slot: bool, is_set_to_hidden: bool, a: &ItemRecord, dye: i32) {
    if a.type_ <= 0 || a.stack <= 0 {
        return; // armorItem.IsAir
    }
    let t = a.type_;
    let num = a.wing_slot > 0 || t == 934 || t == 4341 || t == 5126 || t == 4563 || t == 1987;
    let flag = is_not_in_vanity_slot & is_set_to_hidden;
    let slot = |v: i8, count: i32| v > 0 && (v as i32) < count;
    if slot(a.shield_slot, SHIELD_COUNT) && (r.c_shield_fallback == -1 || !flag) {
        r.c_shield_fallback = dye;
    }
    if !num && flag {
        return;
    }
    if slot(a.hand_on_slot, HAND_ON_COUNT) {
        r.c_hand_on = dye;
    }
    if slot(a.hand_off_slot, HAND_OFF_COUNT) {
        r.c_hand_off = dye;
    }
    if slot(a.back_slot, BACK_COUNT) {
        let b = a.back_slot as i32;
        if back_in_backpack_layer(b) {
            r.c_backpack = dye;
        } else if back_in_tail_layer(b) {
            r.c_tail = dye;
        } else {
            r.c_back = dye;
        }
    }
    if slot(a.front_slot, FRONT_COUNT) {
        r.c_front = dye;
    }
    if slot(a.shoe_slot, SHOE_COUNT) {
        if t == 4874 {
            r.c_flame_waker = dye;
            r.c_shoe = dye;
        } else if t == 4822 {
            r.c_flame_waker = dye;
        } else {
            r.c_shoe = dye;
        }
    }
    if slot(a.waist_slot, WAIST_COUNT) {
        r.c_waist = dye;
    }
    if slot(a.shield_slot, SHIELD_COUNT) {
        r.c_shield = dye;
    }
    if slot(a.neck_slot, NECK_COUNT) {
        r.c_neck = dye;
    }
    if slot(a.face_slot, FACE_COUNT) {
        let f = a.face_slot as i32;
        if face_head_layer(f) {
            r.c_face_head = dye;
        } else if face_mask_layer(f) {
            r.c_face_mask = dye;
        } else if face_flower_layer(f) {
            r.c_face_flower = dye;
        } else {
            r.c_face = dye;
        }
    }
    if slot(a.beard_slot, BEARD_COUNT) {
        r.c_beard = dye;
    }
    if slot(a.balloon_slot, BALLOON_COUNT) {
        if balloon_front_layer(a.balloon_slot as i32) {
            r.c_balloon_front = dye;
        } else {
            r.c_balloon = dye;
        }
    }
    if slot(a.wing_slot, WING_COUNT) {
        r.c_wings = dye;
    }
    if t == 934 {
        r.c_carpet = dye;
    }
    if t == 4404 {
        r.c_floating_tube = dye;
    }
    if t == 4341 || t == 5126 {
        r.c_portable_stool = dye;
    }
    if t == 4563 {
        r.c_unicorn_horn = dye;
    }
    if t == 1987 {
        r.c_angel_halo = dye;
    }
    if t == 4762 {
        r.c_minion = dye;
    }
    if t == 3929 {
        r.c_lein_shampoo = dye;
    }
    if t == 5587 {
        r.c_coat = dye;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(t: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = 1;
        r.wing_slot = -1;
        r.back_slot = -1;
        r.front_slot = -1;
        r.shoe_slot = -1;
        r.waist_slot = -1;
        r.shield_slot = -1;
        r.neck_slot = -1;
        r.face_slot = -1;
        r.balloon_slot = -1;
        r.beard_slot = -1;
        r.hand_on_slot = -1;
        r.hand_off_slot = -1;
        r
    }

    fn dye_of(d: u8) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.dye = d;
        r
    }

    fn run(armor: &[(usize, ItemRecord)], dyes: &[(usize, u8)], misc: &[u8], hide: u32, rec: PlayerRecord) -> PlayerRecord {
        let mut a = vec![ItemRecord::new_item(); 20];
        for (i, it) in armor {
            a[*i] = *it;
        }
        let mut d = vec![ItemRecord::new_item(); 10];
        for (i, v) in dyes {
            d[*i] = dye_of(*v);
        }
        let mut m: Vec<ItemRecord> = (0..5).map(|k| dye_of(*misc.get(k).unwrap_or(&0))).collect();
        m.truncate(5);
        let mut r = rec;
        update_dyes(&mut r, &PlayerWorldInput::default(), hide, &a, &d, &m);
        r
    }

    #[test]
    fn the_reset_chains_keep_the_balloon_front_and_the_armour_dyes_follow_the_effective_dyes() {
        let rec = PlayerRecord { c_balloon_front: 7, c_head: 9, c_wings: 3, ..PlayerRecord::default() };
        let r = run(&[], &[(0, 5), (1, 6), (2, 7)], &[11, 12, 13, 14, 15], 0, rec);
        assert_eq!(({ r.c_head }, { r.c_body }, { r.c_legs }, { r.c_wings }, { r.c_balloon_front }), (5, 6, 7, 0, 7), "cBalloonFront is not reset by pristine's chain");
        assert_eq!(({ r.c_pet }, { r.c_light }, { r.c_minecart }, { r.c_mount }, { r.c_grapple }, { r.c_yorai }, { r.c_shield_fallback }), (11, 12, 13, 14, 15, 11, -1));
        let robe = run(&[], &[(1, 6), (2, 7)], &[], 0, PlayerRecord { wears_robe: 1, ..rec });
        assert_eq!(({ robe.c_legs }, { robe.c_body }), (6, 6));
    }

    #[test]
    fn items_dye_their_layers_and_hidden_armour_slots_skip_all_but_the_exceptions() {
        // A back item in the backpack layer, a face item in the flower layer, wings, a carpet (934) and a shield in slot 3 with its dye 4.
        let mut backpack = item(100);
        backpack.back_slot = 7;
        let mut flower = item(101);
        flower.face_slot = 6;
        let mut wings = item(102);
        wings.wing_slot = 3;
        let carpet = item(934);
        let mut shield = item(103);
        shield.shield_slot = 2;
        let armor = [(3usize, backpack), (4, flower), (5, wings), (6, carpet), (7, shield)];
        let dyes = [(3usize, 31u8), (4, 32), (5, 33), (6, 34), (7, 35)];
        let r = run(&armor, &dyes, &[], 0, PlayerRecord::default());
        assert_eq!(({ r.c_backpack }, { r.c_face_flower }, { r.c_wings }, { r.c_carpet }, { r.c_shield }, { r.c_shield_fallback }, { r.c_back }), (31, 32, 33, 34, 35, 35, 0));
        // Slots 3..=7 hidden: only wings, the carpet and the shield fallback survive the `!num && flag` return.
        let r = run(&armor, &dyes, &[], 0b1111111000, PlayerRecord::default());
        assert_eq!(({ r.c_backpack }, { r.c_face_flower }, { r.c_wings }, { r.c_carpet }, { r.c_shield }, { r.c_shield_fallback }), (0, 0, 33, 34, 0, 35));
    }

    #[test]
    fn shoes_and_vanity_slots_follow_pristines_special_cases() {
        let mut flame = item(4874);
        flame.shoe_slot = 5;
        let mut waker = item(4822);
        waker.shoe_slot = 5;
        let mut boots = item(128);
        boots.shoe_slot = 2;
        let r = run(&[(3, flame)], &[(3, 8)], &[], 0, PlayerRecord::default());
        assert_eq!(({ r.c_flame_waker }, { r.c_shoe }), (8, 8));
        let r = run(&[(3, waker)], &[(3, 9)], &[], 0, PlayerRecord::default());
        assert_eq!(({ r.c_flame_waker }, { r.c_shoe }), (9, 0));
        // The vanity slot 13 shares the dye of slot 3 (i % 10); the hide flag of slot 3 does not apply to the vanity row (`i < 10` only).
        let r = run(&[(13, boots)], &[(3, 10)], &[], 0b1000, PlayerRecord::default());
        assert_eq!({ r.c_shoe }, 10);
        // A slot the player has not unlocked (accessory 8 without the extra slot) is skipped.
        let r = run(&[(8, boots)], &[(8, 12)], &[], 0, PlayerRecord::default());
        assert_eq!({ r.c_shoe }, 0);
        assert!(admits(PLAYER_ENTRY_UPDATE_DYES) && player_admitted(PLAYER_ENTRY_UPDATE_DYES));
        assert_eq!(player_item_rows(PLAYER_ENTRY_UPDATE_DYES), PLAYER_ITEM_ROWS);
    }
}
