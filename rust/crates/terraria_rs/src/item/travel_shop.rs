//! `Chest.SetupTravelShop()` (plans/59 ABI 41, step 2): the travel merchant's stock. Pristine Chest.cs 702-1320.
//!
//! The rarity tables are data (`travel_shop_table.rs`, from `tools/gen-travel-shop.py`): `SetupTravelShop_GetItem` and
//! `SetupTravelShop_GetPainting` as statement trees, and `SetupTravelShop_AddToShop`'s extra rows and 3637 switch. This
//! file is native: the main body, `SetupTravelShop_CanAddItemToShop`, `SetupTravelShop_AdjustSlotRarities` and the
//! `AddToShop` steps. The draws are `Main.rand` (the `TravelRng` input, in pristine's order) and the luck of the player
//! with the highest luck (`luck`, an input: `Player.GetPlayerWithHighestLuck().luck`). The world flags are a
//! `TravelWorld` input. `Main.travelShop` is the `shop` slice (its length is `Main.TravelShopMaxSlots`).

use super::travel_shop_table::{TsCond, TsStmt, TsVal, ADD_TO_SHOP_3637, ADD_TO_SHOP_EXTRAS, GET_ITEM, GET_PAINTING};
pub use super::travel_shop_table::{TravelWorld, TsFlag};
use crate::unified_random::UnifiedRandom;

/// `Main.TravelShopMaxSlots` (Main.cs 1854, a readonly 40): the size of `Main.travelShop`.
pub const TRAVEL_SHOP_MAX_SLOTS: usize = 40;

/// The draws `SetupTravelShop` makes, as `Main.rand` answers them.
pub trait TravelRng {
    /// `Main.rand.Next(max)`.
    fn next_max(&mut self, max: i32) -> Result<i32, ()>;
    /// `Main.rand.Next(min, max)`.
    fn next_range(&mut self, min: i32, max: i32) -> Result<i32, ()>;
    /// `Main.rand.NextFloat()`: `(float)NextDouble()`.
    fn next_float(&mut self) -> f32;
}

impl TravelRng for UnifiedRandom {
    fn next_max(&mut self, max: i32) -> Result<i32, ()> {
        UnifiedRandom::next_max(self, max)
    }
    fn next_range(&mut self, min: i32, max: i32) -> Result<i32, ()> {
        UnifiedRandom::next_range(self, min, max)
    }
    fn next_float(&mut self) -> f32 {
        self.next_double() as f32
    }
}

/// A failure of the travel shop's body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TravelShopError {
    /// `Main.rand` refused a range (a negative maximum or min > max: ArgumentOutOfRange in C#).
    Rng,
    /// A write past the end of `Main.travelShop` (IndexOutOfRange): the index and the array length.
    Index(i64, usize),
}

/// `Luck.RollLuck(luck, range)` (GameContent/Luck.cs 5-16): a draw biased by the luck.
pub fn roll_luck<R: TravelRng>(rng: &mut R, luck: f32, range: i32) -> Result<i32, TravelShopError> {
    if luck > 0.0 && rng.next_float() < luck {
        let r = rng.next_range(range / 2, range).map_err(|_| TravelShopError::Rng)?;
        return rng.next_max(r).map_err(|_| TravelShopError::Rng);
    }
    if luck < 0.0 && rng.next_float() < 0.0 - luck {
        let r = rng.next_range(range, range * 2).map_err(|_| TravelShopError::Rng)?;
        return rng.next_max(r).map_err(|_| TravelShopError::Rng);
    }
    rng.next_max(range).map_err(|_| TravelShopError::Rng)
}

/// `SetupTravelShop_CanAddItemToShop(it)` (Chest.cs 791-813): not 0, not in the shop, and a 3637 (the painting's
/// shop pair) only where no 3621-3622 or 3633-3642 row is.
pub fn can_add_item_to_shop(shop: &[i32], it: i32) -> bool {
    if it == 0 {
        return false;
    }
    for &num in shop {
        if num == it {
            return false;
        }
        if it == 3637 && (((num.wrapping_sub(3621)) as u32) <= 1 || ((num.wrapping_sub(3633)) as u32) <= 9) {
            return false;
        }
    }
    true
}

/// `SetupTravelShop_AdjustSlotRarities(slotItemAttempts, ref rarity)` (Chest.cs 950-976): a rarity above 1 drops to 1
/// after 4200 + 100 * slot attempts (slot 0 after 4200, slot 5 after 4700).
pub fn adjust_slot_rarities(slot_item_attempts: i32, rarity: &mut [i32; 6]) {
    for (slot, limit) in [(5usize, 4700), (4, 4600), (3, 4500), (2, 4400), (1, 4300), (0, 4200)] {
        if rarity[slot] > 1 && slot_item_attempts > limit {
            rarity[slot] = 1;
        }
    }
}

fn put(shop: &mut [i32], count: &mut i32, value: i32) -> Result<(), TravelShopError> {
    let idx = *count;
    if idx < 0 || idx as usize >= shop.len() {
        return Err(TravelShopError::Index(idx as i64, shop.len()));
    }
    shop[idx as usize] = value;
    *count += 1;
    Ok(())
}

/// `SetupTravelShop_AddToShop(itemID, ref added, ref count)` (Chest.cs 702-789): the item, then its extra rows, then
/// for 3637 the switch (one draw) that replaces the item's own row with a pair.
pub fn add_to_shop<R: TravelRng>(rng: &mut R, shop: &mut [i32], item_id: i32, added: &mut i32, count: &mut i32) -> Result<(), TravelShopError> {
    if item_id == 0 {
        return Ok(());
    }
    *added += 1;
    put(shop, count, item_id)?;
    if let Some((_, rows)) = ADD_TO_SHOP_EXTRAS.iter().find(|(id, _)| *id == item_id) {
        for &row in rows.iter() {
            put(shop, count, row)?;
        }
    }
    if item_id == 3637 {
        *count -= 1;
        let k = rng.next_max(6).map_err(|_| TravelShopError::Rng)?;
        for &row in ADD_TO_SHOP_3637[k as usize].iter() {
            put(shop, count, row)?;
        }
    }
    Ok(())
}

/// The state of one run of a rarity table.
struct TableRun<'a, R: TravelRng> {
    rng: &'a mut R,
    luck: f32,
    world: &'a TravelWorld,
    rarity: &'a [i32; 6],
    minimum_rarity: i32,
    it: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Flow {
    Normal,
    Return,
}

impl<'a, R: TravelRng> TableRun<'a, R> {
    /// C# evaluation: `&&` and `||` short-circuit left to right, so a draw happens exactly when its term is reached.
    fn cond(&mut self, c: &TsCond) -> Result<bool, TravelShopError> {
        Ok(match *c {
            TsCond::And(parts) => {
                for p in parts {
                    if !self.cond(p)? {
                        return Ok(false);
                    }
                }
                true
            }
            TsCond::Or(parts) => {
                for p in parts {
                    if self.cond(p)? {
                        return Ok(true);
                    }
                }
                false
            }
            TsCond::Not(x) => !self.cond(x)?,
            TsCond::Flag(f) => self.world.flag(f),
            TsCond::MinRarityLe(k) => self.minimum_rarity <= k,
            TsCond::RollLuckIsZero(k) => roll_luck(self.rng, self.luck, self.rarity[k as usize])? == 0,
        })
    }

    fn exec(&mut self, stmts: &[TsStmt]) -> Result<Flow, TravelShopError> {
        for s in stmts {
            match *s {
                TsStmt::If(c, body) => {
                    if self.cond(c)? && self.exec(body)? == Flow::Return {
                        return Ok(Flow::Return);
                    }
                }
                TsStmt::Set(TsVal::Const(v)) => self.it = v,
                TsStmt::Set(TsVal::PlusNext(base, n)) => {
                    let draw = self.rng.next_max(n).map_err(|_| TravelShopError::Rng)?;
                    self.it = base + draw;
                }
                TsStmt::Return => return Ok(Flow::Return),
            }
        }
        Ok(Flow::Normal)
    }
}

fn run_table<R: TravelRng>(table: &[TsStmt], rng: &mut R, luck: f32, world: &TravelWorld, rarity: &[i32; 6], it: &mut i32, minimum_rarity: i32) -> Result<(), TravelShopError> {
    let mut run = TableRun { rng, luck, world, rarity, minimum_rarity, it: *it };
    run.exec(table)?;
    *it = run.it;
    Ok(())
}

/// `SetupTravelShop_GetItem(player, rarity, ref it, minimumRarity)` (the `GET_ITEM` table).
pub fn get_item<R: TravelRng>(rng: &mut R, luck: f32, world: &TravelWorld, rarity: &[i32; 6], it: &mut i32, minimum_rarity: i32) -> Result<(), TravelShopError> {
    run_table(GET_ITEM, rng, luck, world, rarity, it, minimum_rarity)
}

/// `SetupTravelShop_GetPainting(player, rarity, ref it, minimumRarity = 0)` (the `GET_PAINTING` table).
pub fn get_painting<R: TravelRng>(rng: &mut R, luck: f32, world: &TravelWorld, rarity: &[i32; 6], it: &mut i32, minimum_rarity: i32) -> Result<(), TravelShopError> {
    run_table(GET_PAINTING, rng, luck, world, rarity, it, minimum_rarity)
}

/// `Chest.SetupTravelShop()` (Chest.cs 1269-1318): fills `shop` (`Main.travelShop`, zeroed first) with the travel stock.
/// `luck` is the luck of `Player.GetPlayerWithHighestLuck()`.
pub fn setup_travel_shop<R: TravelRng>(rng: &mut R, luck: f32, world: &TravelWorld, shop: &mut [i32]) -> Result<(), TravelShopError> {
    for slot in shop.iter_mut() {
        *slot = 0;
    }
    let mut num = rng.next_range(4, 7).map_err(|_| TravelShopError::Rng)?;
    if roll_luck(rng, luck, 4)? == 0 {
        num += 1;
    }
    if roll_luck(rng, luck, 8)? == 0 {
        num += 1;
    }
    if roll_luck(rng, luck, 16)? == 0 {
        num += 1;
    }
    if roll_luck(rng, luck, 32)? == 0 {
        num += 1;
    }
    if world.flag(TsFlag::ExpertMode) && roll_luck(rng, luck, 2)? == 0 {
        num += 1;
    }
    if world.flag(TsFlag::PeddlersSatchelWasUsed) {
        num += 1;
    }
    if world.flag(TsFlag::TenthAnniversaryWorld) {
        if !world.flag(TsFlag::GetGoodWorld) {
            num += 1;
        }
        num += 1;
    }
    let mut count = 0i32;
    let mut added = 0i32;
    // `int[] array = { 100, 200, 300, 400, 500, 600 }; int[] rarity = array;`: one array, shared by every loop below.
    let mut rarity: [i32; 6] = [100, 200, 300, 400, 500, 600];
    let mut num2 = 0i32;
    if world.flag(TsFlag::HardMode) {
        let mut it = 0i32;
        while num2 < 5000 {
            num2 += 1;
            adjust_slot_rarities(num2, &mut rarity);
            get_item(rng, luck, world, &rarity, &mut it, 2)?;
            if can_add_item_to_shop(shop, it) {
                add_to_shop(rng, shop, it, &mut added, &mut count)?;
                break;
            }
        }
    }
    while added < num {
        let mut it2 = 0i32;
        get_item(rng, luck, world, &rarity, &mut it2, 0)?;
        if can_add_item_to_shop(shop, it2) {
            add_to_shop(rng, shop, it2, &mut added, &mut count)?;
        }
    }
    num2 = 0;
    let mut it3 = 0i32;
    while num2 < 5000 {
        num2 += 1;
        adjust_slot_rarities(num2, &mut rarity);
        get_painting(rng, luck, world, &rarity, &mut it3, 0)?;
        if can_add_item_to_shop(shop, it3) {
            add_to_shop(rng, shop, it3, &mut added, &mut count)?;
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `Main.rand` that answers each `Next(max)` with the next scripted value (0 after the script ends), records each
    /// requested maximum, and answers `Next(min, max)` with `min`. The luck tests use only `Next(max)`.
    #[derive(Default)]
    struct Script {
        values: Vec<i32>,
        pos: usize,
        requests: Vec<i32>,
    }

    impl Script {
        fn with(values: &[i32]) -> Self {
            Script { values: values.to_vec(), pos: 0, requests: Vec::new() }
        }
    }

    impl TravelRng for Script {
        fn next_max(&mut self, max: i32) -> Result<i32, ()> {
            self.requests.push(max);
            let v = self.values.get(self.pos).copied().unwrap_or(0);
            self.pos += 1;
            if max <= 0 {
                return Ok(0);
            }
            Ok(v.min(max - 1))
        }
        fn next_range(&mut self, min: i32, _max: i32) -> Result<i32, ()> {
            Ok(min)
        }
        fn next_float(&mut self) -> f32 {
            0.5
        }
    }

    /// `RollLuck` calls in pristine SetupTravelShop_GetItem (Chest.cs 978-1267) and _GetPainting (815-948).
    const PRISTINE_GET_ITEM_ROLLS: usize = 66;
    const PRISTINE_GET_PAINTING_ROLLS: usize = 31;

    #[test]
    fn get_item_at_minimum_zero_with_every_draw_zero_takes_the_last_row() {
        // Every RollLuck is 0, so every row whose terms hold sets `it`; with no world flags set the last row that
        // holds is the final `it = 3099` of the rarity-0 block (Chest.cs 1262-1265).
        let mut rng = Script::default();
        let mut it = 0;
        get_item(&mut rng, 0.0, &TravelWorld::default(), &[100, 200, 300, 400, 500, 600], &mut it, 0).unwrap();
        assert_eq!(it, 3099);
        // The draws, in order: rarity[4] first (the first row is `minimumRarity <= 4 && RollLuck(rarity[4]) == 0`).
        assert_eq!(rng.requests[0], 500);
        assert_eq!(rng.requests[1], 400, "the second row rolls rarity[3]");
        assert_eq!(rng.requests[2], 600, "the third row rolls rarity[5]");
        // One draw per RollLuck, plus the one `2281 + Main.rand.Next(3)` row (its roll is 0, so it runs).
        assert_eq!(rng.requests.len(), PRISTINE_GET_ITEM_ROLLS + 1);
        assert_eq!(rng.requests.iter().filter(|&&r| r == 3).count(), 1, "the Next(3) of the 2281 row");
    }

    #[test]
    fn get_item_above_the_minimum_stops_at_its_return() {
        // minimumRarity 5: the rarity-4 and rarity-3 rows are gated off (no draw); the rarity-5 row (1987) draws and
        // sets it; then `if (minimumRarity > 4) return;` stops the body.
        let mut rng = Script::default();
        let mut it = 0;
        get_item(&mut rng, 0.0, &TravelWorld::default(), &[100, 200, 300, 400, 500, 600], &mut it, 5).unwrap();
        assert_eq!(it, 1987);
        assert_eq!(rng.requests, vec![600]);
    }

    #[test]
    fn get_item_keeps_an_it_that_no_row_sets() {
        // `ref int it` keeps its value when no row holds: minimumRarity 5 with every draw non-zero sets nothing.
        let mut rng = Script::with(&[1, 1, 1, 1, 1, 1, 1, 1]);
        let mut it = 777;
        get_item(&mut rng, 0.0, &TravelWorld::default(), &[100, 200, 300, 400, 500, 600], &mut it, 5).unwrap();
        assert_eq!(it, 777);
        assert_eq!(rng.requests, vec![600], "the one row that rolled");
    }

    #[test]
    fn get_painting_at_minimum_zero_with_every_draw_zero_takes_the_last_row() {
        // The last row of the file is `if (minimumRarity <= 1) { ... it = 5531 }` (Chest.cs 944-946).
        let mut rng = Script::default();
        let mut it = 0;
        get_painting(&mut rng, 0.0, &TravelWorld::default(), &[100, 200, 300, 400, 500, 600], &mut it, 0).unwrap();
        assert_eq!(it, 5531);
        assert_eq!(rng.requests[0], 400, "the first row rolls rarity[3]");
        assert_eq!(rng.requests.len(), PRISTINE_GET_PAINTING_ROLLS);
    }

    #[test]
    fn a_flagged_row_draws_whether_or_not_its_flag_holds() {
        // minimumRarity 4 with every draw 0: the rows that run are 3309 (roll 500), the rarity-5 row 1987 (roll 600),
        // then the rarity-4 rows 2270 (hard mode), 4760 (hard mode), 2278 and 2271, and `if (minimumRarity > 3) return;`.
        // The hard mode rows roll before their flag is read, so the draws do not depend on the flag, and the last row
        // that holds is 2271 either way.
        let expected_draws = vec![500, 600, 500, 500, 500, 500];
        let mut off = Script::default();
        let mut it_off = 0;
        get_item(&mut off, 0.0, &TravelWorld::default(), &[100, 200, 300, 400, 500, 600], &mut it_off, 4).unwrap();
        assert_eq!(it_off, 2271);
        assert_eq!(off.requests, expected_draws);
        let world = TravelWorld { hard_mode: true, ..TravelWorld::default() };
        let mut on = Script::default();
        let mut it_on = 0;
        get_item(&mut on, 0.0, &world, &[100, 200, 300, 400, 500, 600], &mut it_on, 4).unwrap();
        assert_eq!(it_on, 2271);
        assert_eq!(on.requests, expected_draws);
    }

    #[test]
    fn a_draw_happens_only_when_its_term_is_reached() {
        // `minimumRarity <= 4 && RollLuck(rarity[4]) == 0` at minimumRarity 5: the first term is false, so the
        // rarity-4 roll is not drawn (C# short-circuit).
        let mut rng = Script::default();
        let mut it = 0;
        get_item(&mut rng, 0.0, &TravelWorld::default(), &[100, 200, 300, 400, 500, 600], &mut it, 5).unwrap();
        assert!(!rng.requests.contains(&500));
    }

    #[test]
    fn can_add_refuses_zero_duplicates_and_the_painting_pair_rule() {
        assert!(!can_add_item_to_shop(&[], 0));
        assert!(!can_add_item_to_shop(&[5, 6], 6));
        assert!(can_add_item_to_shop(&[5, 6], 7));
        // 3637 is refused next to 3621-3622 and 3633-3642 (uint(num - 3621) <= 1, uint(num - 3633) <= 9).
        assert!(!can_add_item_to_shop(&[3622], 3637));
        assert!(can_add_item_to_shop(&[3623], 3637));
        assert!(!can_add_item_to_shop(&[3642], 3637));
        assert!(!can_add_item_to_shop(&[3633], 3637));
        assert!(can_add_item_to_shop(&[3632], 3637));
        // The rule is only for 3637.
        assert!(can_add_item_to_shop(&[3633], 3634));
    }

    #[test]
    fn adjust_slot_rarities_drops_each_slot_past_its_attempt_limit() {
        let mut r = [100, 200, 300, 400, 500, 600];
        adjust_slot_rarities(4250, &mut r);
        assert_eq!(r, [1, 200, 300, 400, 500, 600], "slot 0 drops after 4200 attempts, slot 1 does not until 4300");
        adjust_slot_rarities(4750, &mut r);
        assert_eq!(r, [1, 1, 1, 1, 1, 1], "every slot is past its limit");
        let mut low = [1, 1, 1, 1, 1, 1];
        adjust_slot_rarities(9999, &mut low);
        assert_eq!(low, [1; 6], "a rarity of 1 stays 1");
    }

    #[test]
    fn add_to_shop_adds_the_extra_rows_after_the_item() {
        let mut rng = Script::default();
        let mut shop = vec![0; TRAVEL_SHOP_MAX_SLOTS];
        let (mut added, mut count) = (0, 0);
        add_to_shop(&mut rng, &mut shop, 2260, &mut added, &mut count).unwrap();
        assert_eq!(&shop[..3], &[2260, 2261, 2262]);
        assert_eq!((added, count), (1, 3));
        assert!(rng.requests.is_empty(), "no draw for a plain item");
    }

    #[test]
    fn add_to_shop_3637_takes_the_switch_row_for_its_draw() {
        // Next(6) answers 2: the case 2 pair (3634, 3639) replaces the item's own row (count-- then two rows).
        let mut rng = Script::with(&[2]);
        let mut shop = vec![0; TRAVEL_SHOP_MAX_SLOTS];
        let (mut added, mut count) = (0, 0);
        add_to_shop(&mut rng, &mut shop, 3637, &mut added, &mut count).unwrap();
        assert_eq!(&shop[..2], &[3634, 3639]);
        assert_eq!((added, count), (1, 2));
        assert_eq!(rng.requests, vec![6]);
    }

    #[test]
    fn add_to_shop_past_the_array_is_an_index_error() {
        let mut rng = Script::default();
        let mut shop = vec![0; 2];
        let (mut added, mut count) = (0, 2);
        assert_eq!(add_to_shop(&mut rng, &mut shop, 5, &mut added, &mut count), Err(TravelShopError::Index(2, 2)));
    }

    #[test]
    fn the_luck_roll_is_biased_as_pristine_luck_is() {
        // Luck > 0 and the draw under luck: Next(Next(range / 2, range)). With NextFloat 0.5 < luck 0.9: range 8 gives
        // Next(4, 8) (4), then Next(4) (0 from the script).
        struct Biased(Script);
        impl TravelRng for Biased {
            fn next_max(&mut self, max: i32) -> Result<i32, ()> {
                self.0.next_max(max)
            }
            fn next_range(&mut self, min: i32, max: i32) -> Result<i32, ()> {
                self.0.requests.push(-1000 - min * 10 - max);
                Ok(min)
            }
            fn next_float(&mut self) -> f32 {
                0.5
            }
        }
        let mut b = Biased(Script::default());
        assert_eq!(roll_luck(&mut b, 0.9, 8), Ok(0));
        assert_eq!(b.0.requests, vec![-1000 - 40 - 8, 4]);
        // Luck below 0 with NextFloat 0.5 < -luck (-0.9 gives 0.9): Next(Next(range, 2 * range)).
        let mut c = Biased(Script::default());
        assert_eq!(roll_luck(&mut c, -0.9, 8), Ok(0));
        assert_eq!(c.0.requests, vec![-1000 - 80 - 16, 8]);
        // Zero luck draws once, with no NextFloat (the float is not read when luck is 0).
        let mut z = Script::default();
        assert_eq!(roll_luck(&mut z, 0.0, 8), Ok(0));
        assert_eq!(z.requests, vec![8]);
    }

    #[test]
    fn setup_travel_shop_with_a_fixed_seed_fills_the_shop() {
        // The main body on a fixed seed: the stock is non-zero and distinct, at least Next(4, 7) items. The exact stock
        // is pinned below; the draw order it depends on is the one the scripted traces above check against pristine.
        let mut rng = UnifiedRandom::new(12345);
        let mut shop = vec![0; TRAVEL_SHOP_MAX_SLOTS];
        setup_travel_shop(&mut rng, 0.0, &TravelWorld::default(), &mut shop).unwrap();
        let filled: Vec<i32> = shop.iter().copied().take_while(|&x| x != 0).collect();
        assert!(filled.len() >= 4, "at least Next(4, 7) items: {filled:?}");
        // Regression pin of this port's run (seed 12345, luck 0, no flags): 4321 adds its extra 4322, 2260 adds 2261 and
        // 2262 (ADD_TO_SHOP_EXTRAS).
        assert_eq!(filled, vec![4321, 4322, 2260, 2261, 2262, 2279, 2266, 4559, 5530]);
        let mut sorted = filled.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), filled.len(), "no item twice");
        assert!(shop[filled.len()..].iter().all(|&x| x == 0));
    }

    #[test]
    fn setup_travel_shop_with_the_same_seed_is_the_same_stock() {
        let world = TravelWorld { hard_mode: true, downed_mech_boss_any: true, ..TravelWorld::default() };
        let run = |seed: i32| {
            let mut rng = UnifiedRandom::new(seed);
            let mut shop = vec![0; TRAVEL_SHOP_MAX_SLOTS];
            setup_travel_shop(&mut rng, 0.25, &world, &mut shop).unwrap();
            shop
        };
        assert_eq!(run(777), run(777));
    }

    #[test]
    fn the_world_flags_read_their_fields() {
        let w = TravelWorld { hard_mode: true, shadow_orb_smashed: true, ..TravelWorld::default() };
        assert!(w.flag(TsFlag::HardMode));
        assert!(w.flag(TsFlag::ShadowOrbSmashed));
        assert!(!w.flag(TsFlag::DontStarveWorld));
    }
}
