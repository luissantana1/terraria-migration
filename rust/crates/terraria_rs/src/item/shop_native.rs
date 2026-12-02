//! The native shop and travel shop exports (plans/59 ABI 41, part 1): `Chest.SetupShop(type)` over a packed context, the
//! `Chest.SetupTravelShop` body over `Main.rand` in and out, and the chest operations with managed callers.
//!
//! The shop body reads the world, the player, the NPCs and the bestiary through `ShopEnv`. The bridge packs those reads
//! once per call as typed values (`ShopInputC::atoms`, one slot per `ShopAtom` in the enum's order, floats as their bits)
//! and the presence arrays (`npc_active`, `any_inventory`, `town`). Nothing is defaulted: an index past a packed array is
//! an error (`ERR_ENV_RANGE`), and the bridge then runs the managed body for that call.
//!
//! The per-id dye tables are packed in full (`dye_armor`, `dye_hair`, one value per item id): the defaults FFI's
//! two-entry dye pair with its retry protocol is not needed for the shop, whose SetDefaults calls cover many ids.

use std::cell::Cell;

use super::bestiary::{BestiaryEnv, BestiaryError, BestiaryUnlockState};
use super::chest;
use super::defaults::DefaultsEnv;
use super::defaults_env::{ERR_ENV_RANGE, ERR_NULL};
use super::shop::{setup_shop, SVal, ShopEnv};
use super::shop_table::{atom_kind, SKind, ShopAtom, ShopCall, ATOM_NAMES};
use super::travel_shop::{setup_travel_shop, TravelShopError, TRAVEL_SHOP_MAX_SLOTS};
use super::travel_shop_table::{TravelWorld, TsFlag};
use crate::item_record::ItemRecord;
use crate::unified_random::UnifiedRandom;

/// One slot per `ShopAtom` (the enum has 69 variants; the last is `WorldGenSavedOreTiersSilver`).
pub const ATOM_SLOTS: usize = 80;
/// `TsFlag` variants: one byte each in `trs_travel_shop_setup`'s flag array.
pub const TS_FLAG_COUNT: usize = 20;
/// The bestiary entries the shop reads (`BestiaryGirl_IsFairyTorchAvailable`): 585, 584, 583 in that order.
pub const BESTIARY_IDS: [i32; 3] = [585, 584, 583];
/// A bestiary byte for an entry the registry does not have (`FindEntryByNPCID` null).
pub const BESTIARY_NO_ENTRY: u8 = 255;

/// The error of a shop run that is not a range failure (index, divide, kind, defaults, bestiary).
pub const ERR_SHOP_FAILED: i32 = -20;
/// The error of a travel shop run (its RNG refused a range, or a write past `Main.travelShop`).
pub const ERR_TRAVEL_FAILED: i32 = -21;

/// A town NPC of the pylon check (`TeleportPylonsSystem.DoesPositionHaveEnoughNPCs`): the bridge packs the NPCs that are
/// active, `isLikeATownNPC` and not homeless. `cx`/`cy` are `Center.X / 16f` and `Center.Y / 16f` (f32).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TownNpcC {
    pub home_x: i32,
    pub home_y: i32,
    pub cx: f32,
    pub cy: f32,
}

/// The packed inputs of one `SetupShop` call. Every pointer is read for the call only (the caller pins it). `atoms` is
/// indexed by `ShopAtom as usize`; the value is the declared kind (bool 0/1, int, long, float bits in the low 32 bits,
/// double bits). `bestiary` holds the unlock states of `BESTIARY_IDS` (`BestiaryUnlockState` as a byte, or
/// `BESTIARY_NO_ENTRY`). `scan_w`/`scan_h` are `SceneMetrics.ZoneScanSize`.
#[repr(C)]
pub struct ShopInputC {
    pub shop_type: i32,
    pub max_items: i32,
    /// Bit k-1 is `CONDITION_*` k (Remix, Get Good, Mechdusa, Skyblock), as in `trs_item_set_defaults`.
    pub conditions: u32,
    pub infected_seed: i32,
    pub item_count: i32,
    pub atoms: [i64; ATOM_SLOTS],
    pub bestiary: [u8; 3],
    pub proj_hook: *const u8,
    pub proj_len: i32,
    pub is_a_material: *const u8,
    pub material_len: i32,
    pub dye_armor: *const i32,
    pub dye_hair: *const i32,
    pub dye_len: i32,
    /// `NPC.AnyNPCs(type)` per NPC type (one byte each; the caller packs the active types).
    pub npc_active: *const u8,
    pub npc_len: i32,
    /// `LocalPlayerHasItemInAnyInventory(id)` per item id.
    pub any_inventory: *const u8,
    pub any_len: i32,
    pub town: *const TownNpcC,
    pub town_len: i32,
    pub scan_w: i32,
    pub scan_h: i32,
    /// `Main.travelShop` (`TravelShopItem(j)`), `TRAVEL_SHOP_MAX_SLOTS` long.
    pub travel: *const i32,
    pub travel_len: i32,
}

/// The shop environment over the packed inputs. A lookup outside its array sets `out_of_range` (the run fails).
pub struct NativeShopEnv<'a> {
    item_count: i32,
    conditions: u32,
    infected_seed: bool,
    proj_hook: &'a [u8],
    is_a_material: &'a [u8],
    dye_armor: &'a [i32],
    dye_hair: &'a [i32],
    atoms: [i64; ATOM_SLOTS],
    bestiary: [u8; 3],
    npc_active: &'a [u8],
    any_inventory: &'a [u8],
    town: &'a [TownNpcC],
    scan: (i32, i32),
    travel: &'a [i32],
    out_of_range: Cell<bool>,
}

impl NativeShopEnv<'_> {
    fn byte_at(&self, table: &[u8], id: i32) -> bool {
        match usize::try_from(id).ok().and_then(|i| table.get(i)) {
            Some(v) => *v != 0,
            None => {
                self.out_of_range.set(true);
                false
            }
        }
    }

    fn dye_at(&self, table: &[i32], id: i32) -> i32 {
        match usize::try_from(id).ok().and_then(|i| table.get(i)) {
            Some(v) => *v,
            None => {
                self.out_of_range.set(true);
                0
            }
        }
    }

    /// `TeleportPylonsSystem.DoesPositionHaveEnoughNPCs(necessary, centre)` (GameContent/TeleportPylonsSystem.cs 224-245):
    /// the scan rectangle is `Utils.CenteredRectangle(centre, ZoneScanSize)` (Point form: integer halves).
    fn enough_npcs(&self, necessary: i32, cx: i32, cy: i32) -> bool {
        let (w, h) = self.scan;
        let left = cx.wrapping_sub(w / 2);
        let top = cy.wrapping_sub(h / 2);
        let mut num = necessary;
        for t in self.town {
            let inside = t.home_x >= left && t.home_x < left.wrapping_add(w) && t.home_y >= top && t.home_y < top.wrapping_add(h);
            if !inside {
                continue;
            }
            // Vector2.Distance(home, centre) < 100f: f32 squared distance, then sqrt (MathF).
            let dx = t.home_x as f32 - t.cx;
            let dy = t.home_y as f32 - t.cy;
            if (dx * dx + dy * dy).sqrt() < 100.0 {
                num = num.wrapping_sub(1);
                if num == 0 {
                    return true;
                }
            }
        }
        false
    }
}

impl DefaultsEnv for NativeShopEnv<'_> {
    fn item_count(&self) -> i32 {
        self.item_count
    }
    fn proj_hook(&self, id: i32) -> bool {
        self.byte_at(self.proj_hook, id)
    }
    fn variant_condition(&self, condition: u8) -> bool {
        condition >= 1 && condition <= 32 && (self.conditions >> (condition - 1)) & 1 != 0
    }
    fn infected_seed(&self) -> bool {
        self.infected_seed
    }
    fn is_a_material(&self, id: i32) -> bool {
        self.byte_at(self.is_a_material, id)
    }
    fn dye_armor(&self, id: i32) -> i32 {
        self.dye_at(self.dye_armor, id)
    }
    fn dye_hair(&self, id: i32) -> i32 {
        self.dye_at(self.dye_hair, id)
    }
}

impl BestiaryEnv for NativeShopEnv<'_> {
    fn unlock_state(&self, npc_id: i32) -> Result<BestiaryUnlockState, BestiaryError> {
        let k = BESTIARY_IDS.iter().position(|&id| id == npc_id).ok_or(BestiaryError::NoEntry(npc_id))?;
        match self.bestiary[k] {
            0 => Ok(BestiaryUnlockState::NotKnownAtAll),
            1 => Ok(BestiaryUnlockState::CanShowPortraitOnly),
            2 => Ok(BestiaryUnlockState::CanShowStats),
            3 => Ok(BestiaryUnlockState::CanShowDropsWithoutDropRates),
            4 => Ok(BestiaryUnlockState::CanShowDropsWithDropRates),
            _ => Err(BestiaryError::NoEntry(npc_id)),
        }
    }
}

impl ShopEnv for NativeShopEnv<'_> {
    fn atom(&self, atom: ShopAtom) -> SVal {
        let v = self.atoms[atom as usize];
        match atom_kind(atom) {
            SKind::Bool => SVal::Bool(v != 0),
            SKind::Int => SVal::I32(v as i32),
            SKind::Long => SVal::I64(v),
            SKind::Float => SVal::F32(f32::from_bits(v as u32)),
            SKind::Double => SVal::F64(f64::from_bits(v as u64)),
        }
    }

    fn call(&self, call: ShopCall, args: &[i64]) -> SVal {
        // The arguments are C# ints (widened by the body), so the narrowing is exact.
        match call {
            ShopCall::LocalPlayerHasItemInAnyInventory => SVal::Bool(self.byte_at(self.any_inventory, args[0] as i32)),
            ShopCall::NPCAnyNPCs => {
                // NPC.AnyNPCs(type) is false for a type with no NPC (any int is a valid argument in C#).
                let id = args[0];
                SVal::Bool(usize::try_from(id).ok().and_then(|i| self.npc_active.get(i)).map_or(false, |v| *v != 0))
            }
            ShopCall::TeleportPylonsSystemDoesPositionHaveEnoughNPCs => {
                SVal::Bool(self.enough_npcs(args[0] as i32, args[1] as i32, args[2] as i32))
            }
            ShopCall::TravelShopItem => match usize::try_from(args[0]).ok().and_then(|i| self.travel.get(i)) {
                Some(v) => SVal::I32(*v),
                None => {
                    self.out_of_range.set(true);
                    SVal::I32(0)
                }
            },
            // The inventory reads, MainPlayerHasItem and the fairy torch are native in the body (`shop.rs`); they are
            // not sent here. Reaching this arm is a bridge or generator bug: the run fails.
            _ => {
                self.out_of_range.set(true);
                SVal::Bool(false)
            }
        }
    }
}

/// Views a packed array. A zero length is an empty slice (the pointer may be null); a negative length or a null
/// pointer with a length is an error.
unsafe fn packed<'a, T>(p: *const T, len: i32) -> Result<&'a [T], i32> {
    if len < 0 {
        return Err(ERR_ENV_RANGE);
    }
    if len == 0 {
        return Ok(&[]);
    }
    if p.is_null() {
        return Err(ERR_NULL);
    }
    Ok(std::slice::from_raw_parts(p, len as usize))
}

/// Runs `Chest.SetupShop(type)` over the packed inputs and the player's inventory, and writes the `max_items` slots:
/// the item records, the custom price (`out_custom_has` 0 for null, else `out_custom`), and the special currency.
/// Returns 0, `ERR_ENV_RANGE` (a packed lookup outside its array, or a count that disagrees), `ERR_NULL`, or
/// `ERR_SHOP_FAILED` (the body raised, e.g. an index past `maxItems`). On failure nothing is written.
///
/// # Safety
/// Every pointer is valid for its length for the call (the bridge pins the managed arrays).
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn trs_shop_setup(
    input: *const ShopInputC,
    inventory: *const ItemRecord,
    inv_len: i32,
    out_items: *mut ItemRecord,
    out_custom: *mut i32,
    out_custom_has: *mut u8,
    out_currency: *mut i32,
    out_len: i32,
) -> i32 {
    crate::guard(std::panic::AssertUnwindSafe(|| {
        if input.is_null() || out_items.is_null() || out_custom.is_null() || out_custom_has.is_null() || out_currency.is_null() {
            return ERR_NULL;
        }
        let inp = &*input;
        if out_len != inp.max_items || out_len < 0 || inp.item_count <= 0 {
            return ERR_ENV_RANGE;
        }
        let item_count = inp.item_count;
        let inv = match packed(inventory, inv_len) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let proj = match packed(inp.proj_hook, inp.proj_len) { Ok(s) => s, Err(e) => return e };
        let material = match packed(inp.is_a_material, inp.material_len) { Ok(s) => s, Err(e) => return e };
        let dye_a = match packed(inp.dye_armor, inp.dye_len) { Ok(s) => s, Err(e) => return e };
        let dye_h = match packed(inp.dye_hair, inp.dye_len) { Ok(s) => s, Err(e) => return e };
        let npc = match packed(inp.npc_active, inp.npc_len) { Ok(s) => s, Err(e) => return e };
        let any = match packed(inp.any_inventory, inp.any_len) { Ok(s) => s, Err(e) => return e };
        let town = match packed(inp.town, inp.town_len) { Ok(s) => s, Err(e) => return e };
        let travel = match packed(inp.travel, inp.travel_len) { Ok(s) => s, Err(e) => return e };
        // The per-id tables cover every item id, and the defaults body requires `is_a_material` to cover them all.
        if material.len() != item_count as usize || dye_a.len() != item_count as usize || dye_h.len() != item_count as usize {
            return ERR_ENV_RANGE;
        }
        let env = NativeShopEnv {
            item_count,
            conditions: inp.conditions,
            infected_seed: inp.infected_seed != 0,
            proj_hook: proj,
            is_a_material: material,
            dye_armor: dye_a,
            dye_hair: dye_h,
            atoms: inp.atoms,
            bestiary: inp.bestiary,
            npc_active: npc,
            any_inventory: any,
            town,
            scan: (inp.scan_w, inp.scan_h),
            travel,
            out_of_range: Cell::new(false),
        };
        let slots = match setup_shop(&env, inv, inp.shop_type, out_len as usize) {
            Ok(s) => s,
            Err(_) if env.out_of_range.get() => return ERR_ENV_RANGE,
            Err(_) => return ERR_SHOP_FAILED,
        };
        if env.out_of_range.get() {
            return ERR_ENV_RANGE;
        }
        for i in 0..out_len as usize {
            *out_items.add(i) = slots.items[i];
            *out_custom_has.add(i) = slots.custom_price[i].is_some() as u8;
            *out_custom.add(i) = slots.custom_price[i].unwrap_or(0);
            *out_currency.add(i) = slots.special_currency[i];
        }
        0
    }))
}

/// `Main.rand` as the bridge carries it: `inext` and the 56-entry `SeedArray` (`UnifiedRandom`'s state).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TravelRngC {
    pub inext: u32,
    pub seed_array: [i32; 56],
}

/// Builds the travel world from `TS_FLAG_COUNT` bytes indexed by `TsFlag as usize`.
fn travel_world(flags: &[u8]) -> TravelWorld {
    let f = |k: TsFlag| flags[k as usize] != 0;
    TravelWorld {
        dont_starve_world: f(TsFlag::DontStarveWorld),
        expert_mode: f(TsFlag::ExpertMode),
        get_good_world: f(TsFlag::GetGoodWorld),
        hard_mode: f(TsFlag::HardMode),
        tenth_anniversary_world: f(TsFlag::TenthAnniversaryWorld),
        downed_boss1: f(TsFlag::DownedBoss1),
        downed_boss2: f(TsFlag::DownedBoss2),
        downed_boss3: f(TsFlag::DownedBoss3),
        downed_deerclops: f(TsFlag::DownedDeerclops),
        downed_frost: f(TsFlag::DownedFrost),
        downed_martians: f(TsFlag::DownedMartians),
        downed_mech_boss1: f(TsFlag::DownedMechBoss1),
        downed_mech_boss2: f(TsFlag::DownedMechBoss2),
        downed_mech_boss3: f(TsFlag::DownedMechBoss3),
        downed_mech_boss_any: f(TsFlag::DownedMechBossAny),
        downed_moonlord: f(TsFlag::DownedMoonlord),
        downed_queen_bee: f(TsFlag::DownedQueenBee),
        downed_slime_king: f(TsFlag::DownedSlimeKing),
        peddlers_satchel_was_used: f(TsFlag::PeddlersSatchelWasUsed),
        shadow_orb_smashed: f(TsFlag::ShadowOrbSmashed),
    }
}

/// `Chest.SetupTravelShop()`'s body over `Main.rand` (in and out) and `Main.travelShop` (`shop`, read and written in
/// place, `TRAVEL_SHOP_MAX_SLOTS` long). `luck` is `Player.GetPlayerWithHighestLuck().luck`; `flags` holds the
/// `TS_FLAG_COUNT` world flags. Returns 0, `ERR_ENV_RANGE` (a count or length that disagrees), `ERR_NULL`, or
/// `ERR_TRAVEL_FAILED`. On failure `rng` and `shop` are left as they were.
///
/// # Safety
/// `rng`, `flags` and `shop` are valid for the call.
#[no_mangle]
pub unsafe extern "C" fn trs_travel_shop_setup(rng: *mut TravelRngC, luck: f32, flags: *const u8, flags_len: i32, shop: *mut i32, shop_len: i32) -> i32 {
    crate::guard(std::panic::AssertUnwindSafe(|| {
        if rng.is_null() || shop.is_null() {
            return ERR_NULL;
        }
        if flags_len != TS_FLAG_COUNT as i32 || shop_len != TRAVEL_SHOP_MAX_SLOTS as i32 {
            return ERR_ENV_RANGE;
        }
        let flags = match packed(flags, flags_len) {
            Ok(f) => f,
            Err(e) => return e,
        };
        let world = travel_world(flags);
        let state = &mut *rng;
        let mut r = match UnifiedRandom::from_state(state.inext, state.seed_array) {
            Ok(r) => r,
            Err(()) => return ERR_ENV_RANGE,
        };
        let slots = std::slice::from_raw_parts_mut(shop, shop_len as usize);
        let mut work = slots.to_vec();
        match setup_travel_shop(&mut r, luck, &world, &mut work) {
            Ok(()) => {}
            Err(TravelShopError::Rng) | Err(TravelShopError::Index(..)) => return ERR_TRAVEL_FAILED,
        }
        let (inext, seed) = r.export_state();
        state.inext = inext;
        state.seed_array = seed;
        slots.copy_from_slice(&work);
        0
    }))
}

/// `Chest.IsEmpty()` over the `len` slots: 1 when every slot is air, 0 otherwise.
///
/// # Safety
/// `items` is valid for `len` records.
#[no_mangle]
pub unsafe extern "C" fn trs_chest_is_empty(items: *const ItemRecord, len: i32, out: *mut u8) -> i32 {
    crate::guard(std::panic::AssertUnwindSafe(|| {
        if out.is_null() {
            return ERR_NULL;
        }
        match packed(items, len) {
            Ok(s) => {
                *out = chest::is_empty(s) as u8;
                0
            }
            Err(e) => e,
        }
    }))
}

/// `Chest.FillWithEmptyInstances()` over the `len` slots (each becomes a new air item). `out_got_set` is 1 (the caller
/// sets `_itemsGotSet`, as pristine does).
///
/// # Safety
/// `items` is valid and writable for `len` records.
#[no_mangle]
pub unsafe extern "C" fn trs_chest_fill_with_empty(items: *mut ItemRecord, len: i32, out_got_set: *mut u8) -> i32 {
    crate::guard(std::panic::AssertUnwindSafe(|| {
        if out_got_set.is_null() {
            return ERR_NULL;
        }
        if len < 0 {
            return ERR_ENV_RANGE;
        }
        if len == 0 {
            *out_got_set = 1;
            return 0;
        }
        if items.is_null() {
            return ERR_NULL;
        }
        let s = std::slice::from_raw_parts_mut(items, len as usize);
        *out_got_set = chest::fill_with_empty_instances(s) as u8;
        0
    }))
}

/// The sizes the bridge checks its mirrors against: `ShopInputC`, the item record and `TravelRngC`.
///
/// # Safety
/// The out pointers are valid.
#[no_mangle]
pub unsafe extern "C" fn trs_shop_layout(input_size: *mut i32, record_size: *mut i32, rng_size: *mut i32) -> i32 {
    if input_size.is_null() || record_size.is_null() || rng_size.is_null() {
        return ERR_NULL;
    }
    *input_size = std::mem::size_of::<ShopInputC>() as i32;
    *record_size = std::mem::size_of::<ItemRecord>() as i32;
    *rng_size = std::mem::size_of::<TravelRngC>() as i32;
    0
}

/// The number of atoms (the `ShopAtom` variants, the length of the packed atom array's used part).
#[no_mangle]
pub extern "C" fn trs_shop_atom_count() -> i32 {
    ATOM_NAMES.len() as i32
}

/// Writes the name of atom `index` (enum order) into `buf` (at most `cap` bytes, not NUL-terminated) and returns its
/// length, or `ERR_ENV_RANGE` for an index past the enum or a buffer too small.
///
/// # Safety
/// `buf` is valid for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn trs_shop_atom_name(index: i32, buf: *mut u8, cap: i32) -> i32 {
    let name = match usize::try_from(index).ok().and_then(|i| ATOM_NAMES.get(i)) {
        Some(n) => n.as_bytes(),
        None => return ERR_ENV_RANGE,
    };
    if buf.is_null() || cap < 0 || (cap as usize) < name.len() {
        return ERR_ENV_RANGE;
    }
    std::ptr::copy_nonoverlapping(name.as_ptr(), buf, name.len());
    name.len() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_views_check_their_lengths() {
        unsafe {
            assert_eq!(packed::<u8>(std::ptr::null(), 0).unwrap(), &[] as &[u8]);
            assert_eq!(packed::<u8>(std::ptr::null(), 1), Err(ERR_NULL));
            assert_eq!(packed::<u8>(std::ptr::null(), -1), Err(ERR_ENV_RANGE));
        }
    }

    #[test]
    fn the_atom_slots_cover_every_atom() {
        assert!((ShopAtom::WorldGenSavedOreTiersSilver as usize) < ATOM_SLOTS);
    }

    #[test]
    fn the_atom_names_are_exported_in_enum_order() {
        assert_eq!(trs_shop_atom_count() as usize, ATOM_NAMES.len());
        let mut buf = [0u8; 128];
        let n = unsafe { trs_shop_atom_name(ShopAtom::MainHardMode as i32, buf.as_mut_ptr(), 128) };
        assert_eq!(&buf[..n as usize], b"MainHardMode");
        assert_eq!(unsafe { trs_shop_atom_name(ATOM_NAMES.len() as i32, buf.as_mut_ptr(), 128) }, ERR_ENV_RANGE);
        assert_eq!(unsafe { trs_shop_atom_name(0, buf.as_mut_ptr(), 3) }, ERR_ENV_RANGE);
    }

    #[test]
    fn the_travel_flag_count_is_the_enum_size() {
        assert_eq!(TsFlag::ShadowOrbSmashed as usize + 1, TS_FLAG_COUNT);
    }

    #[test]
    fn the_travel_world_takes_each_flag_by_its_index() {
        let mut flags = [0u8; TS_FLAG_COUNT];
        flags[TsFlag::HardMode as usize] = 1;
        flags[TsFlag::ShadowOrbSmashed as usize] = 1;
        let w = travel_world(&flags);
        assert!(w.hard_mode && w.shadow_orb_smashed);
        assert!(!w.expert_mode && !w.downed_boss1);
    }

    #[test]
    fn the_pylon_scan_counts_town_npcs_in_the_rectangle_and_range() {
        let env = test_env();
        let town = [
            TownNpcC { home_x: 100, home_y: 100, cx: 100.0, cy: 100.0 },
            TownNpcC { home_x: 101, home_y: 100, cx: 101.0, cy: 100.0 },
            TownNpcC { home_x: 300, home_y: 100, cx: 300.0, cy: 100.0 },
        ];
        let env = NativeShopEnv { town: &town, scan: (169, 124), ..env };
        // Centre (100,100): the rectangle is x in [16, 185), y in [38, 162): the first two count.
        assert!(env.enough_npcs(2, 100, 100));
        assert!(!env.enough_npcs(3, 100, 100));
        // Centre (300,100): only the third.
        assert!(env.enough_npcs(1, 300, 100));
        assert!(!env.enough_npcs(2, 300, 100));
    }

    #[test]
    fn a_packed_lookup_outside_its_array_fails_the_run_and_an_absent_npc_is_false() {
        let env = test_env();
        assert!(!env.npc_active_at(999));
        assert!(!env.out_of_range.get());
        let _ = env.proj_hook(-1);
        assert!(env.out_of_range.get());
    }

    #[test]
    fn the_bestiary_bytes_map_to_their_states_and_a_missing_entry_is_an_error() {
        let mut env = test_env();
        env.bestiary = [4, 0, BESTIARY_NO_ENTRY];
        assert_eq!(env.unlock_state(585), Ok(BestiaryUnlockState::CanShowDropsWithDropRates));
        assert_eq!(env.unlock_state(584), Ok(BestiaryUnlockState::NotKnownAtAll));
        assert_eq!(env.unlock_state(583), Err(BestiaryError::NoEntry(583)));
    }

    #[test]
    fn the_travel_shop_writes_back_the_rng_and_the_stock() {
        let mut rng = TravelRngC { inext: 0, seed_array: [0; 56] };
        let r = UnifiedRandom::new(12345);
        let (inext, seed) = r.export_state();
        rng.inext = inext;
        rng.seed_array = seed;
        let flags = [0u8; TS_FLAG_COUNT];
        let mut shop = [0i32; TRAVEL_SHOP_MAX_SLOTS];
        let before = rng.seed_array;
        let rc = unsafe { trs_travel_shop_setup(&mut rng, 0.0, flags.as_ptr(), TS_FLAG_COUNT as i32, shop.as_mut_ptr(), TRAVEL_SHOP_MAX_SLOTS as i32) };
        assert_eq!(rc, 0);
        assert_ne!(rng.seed_array, before, "the draws must advance Main.rand");
        assert!(shop.iter().any(|&v| v != 0));
        let bad = unsafe { trs_travel_shop_setup(&mut rng, 0.0, flags.as_ptr(), 3, shop.as_mut_ptr(), TRAVEL_SHOP_MAX_SLOTS as i32) };
        assert_eq!(bad, ERR_ENV_RANGE);
    }

    #[test]
    fn the_chest_exports_check_their_arguments() {
        let mut out = 9u8;
        assert_eq!(unsafe { trs_chest_is_empty(std::ptr::null(), 0, &mut out) }, 0);
        assert_eq!(out, 1);
        assert_eq!(unsafe { trs_chest_is_empty(std::ptr::null(), 2, &mut out) }, ERR_NULL);
        assert_eq!(unsafe { trs_chest_fill_with_empty(std::ptr::null_mut(), -1, &mut out) }, ERR_ENV_RANGE);
    }

    #[test]
    fn the_shop_export_runs_over_packed_tables_and_checks_their_lengths() {
        let n = 6196usize;
        let zeros = vec![0u8; n];
        let zi = vec![0i32; n];
        let inv = vec![ItemRecord::new_item(); 58];
        let mut items = vec![ItemRecord::new_item(); 40];
        let mut custom = vec![0i32; 40];
        let mut has = vec![0u8; 40];
        let mut cur = vec![0i32; 40];
        let mut inp = ShopInputC {
            shop_type: 1,
            max_items: 40,
            conditions: 0,
            infected_seed: 0,
            item_count: n as i32,
            atoms: [0; ATOM_SLOTS],
            bestiary: [0; 3],
            proj_hook: zeros.as_ptr(),
            proj_len: n as i32,
            is_a_material: zeros.as_ptr(),
            material_len: n as i32,
            dye_armor: zi.as_ptr(),
            dye_hair: zi.as_ptr(),
            dye_len: n as i32,
            npc_active: zeros.as_ptr(),
            npc_len: 0,
            any_inventory: zeros.as_ptr(),
            any_len: n as i32,
            town: std::ptr::null(),
            town_len: 0,
            scan_w: 169,
            scan_h: 124,
            travel: std::ptr::null(),
            travel_len: 0,
        };
        let rc = unsafe {
            trs_shop_setup(&inp, inv.as_ptr(), 58, items.as_mut_ptr(), custom.as_mut_ptr(), has.as_mut_ptr(), cur.as_mut_ptr(), 40)
        };
        assert_eq!(rc, 0);
        let first = items[0].type_;
        assert_eq!(first, 88, "shop 1 starts with pristine's first row");
        inp.dye_len = (n - 1) as i32;
        let bad = unsafe {
            trs_shop_setup(&inp, inv.as_ptr(), 58, items.as_mut_ptr(), custom.as_mut_ptr(), has.as_mut_ptr(), cur.as_mut_ptr(), 40)
        };
        assert_eq!(bad, ERR_ENV_RANGE);
    }

    fn test_env() -> NativeShopEnv<'static> {
        NativeShopEnv {
            item_count: 2,
            conditions: 0,
            infected_seed: false,
            proj_hook: &[0, 0],
            is_a_material: &[0, 0],
            dye_armor: &[0, 0],
            dye_hair: &[0, 0],
            atoms: [0; ATOM_SLOTS],
            bestiary: [0; 3],
            npc_active: &[0; 4],
            any_inventory: &[0, 0],
            town: &[],
            scan: (0, 0),
            travel: &[],
            out_of_range: Cell::new(false),
        }
    }

    impl NativeShopEnv<'_> {
        fn npc_active_at(&self, id: i32) -> bool {
            usize::try_from(id).ok().and_then(|i| self.npc_active.get(i)).map_or(false, |v| *v != 0)
        }
    }
}
