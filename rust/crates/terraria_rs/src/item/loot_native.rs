//! Loot bags, crates and the dev armor roll as one native run per call (plans/59 ABI 39, part 6b; pristine `Player.cs`
//! `OpenBossBag`, `OpenFishingCrate`, `TryGettingDevArmor`, `QuickSpawnItem`).
//!
//! The run is pure over its inputs: the player's inventory and bank rows, `Main.rand`, the flags, and the NPC values the
//! coin tail needs. It writes nothing of the world. Its outputs are the final rows, the final RNG state and an ordered
//! list of effects that the caller applies in that order:
//! - presentation (sound, log, popup, achievement, Lucy message): the same records the pickup path produces;
//! - `Item.RequestNewItem` for what did not fit (an `Overflow`): the caller runs the managed spawn itself. The spawn's
//!   own RNG draws are simulated here (two velocity draws, none when the type is cached), with the state before and after
//!   them, so the caller checks that the managed spawn drew the same.
//!
//! Anything the run cannot express returns `LOOT_FAULT` (the caller runs managed for that call). A coin-tail NPC value the
//! caller did not pass returns `LOOT_NEED_NPC` with the NPC type: the caller computes it and runs again.

use std::cell::{Cell, RefCell};

use super::defaults::DefaultsEnv;
use super::inventory::{InventoryEnv, LogTarget};
use super::loot::{Loot, LootEnv, LootError};
use super::loot_table::LFlag;
use super::native_lookups;
use super::stacking::ItemLookups;
use super::world_native::{NativeDefaults, PickupEffect};
use crate::item_record::ItemRecord;
use crate::npc::NpcRng;
use crate::unified_random::UnifiedRandom;

/// `LootInput::kind`.
pub const LOOT_BOSS_BAG: i32 = 0;
pub const LOOT_FISHING_CRATE: i32 = 1;
pub const LOOT_DEV_ARMOR: i32 = 2;

/// Return codes of `trs_loot_run` (0 is success).
pub const LOOT_OK: i32 = 0;
/// The coin tail needs `npc_value(need_npc)` and the caller did not pass it: compute it and run again.
pub const LOOT_NEED_NPC: i32 = 1;
/// The run cannot be expressed natively (a lookup with no native copy, a refused item, a loot error): run managed.
pub const LOOT_FAULT: i32 = -1;
pub const LOOT_NULL: i32 = -2;
pub const LOOT_CAP: i32 = -3;
pub const LOOT_KIND: i32 = -4;

/// `LootInput::flags` bits.
pub const LOOT_FLAG_REMIX: u32 = 1 << 0;
pub const LOOT_FLAG_MASTER: u32 = 1 << 1;
pub const LOOT_FLAG_CRIMSON: u32 = 1 << 2;
pub const LOOT_FLAG_EXTRA_ACCESSORY: u32 = 1 << 3;
pub const LOOT_FLAG_TENTH: u32 = 1 << 4;
pub const LOOT_FLAG_SKYBLOCK_LOW: u32 = 1 << 5;
/// `Main.myPlayer == whoAmI`.
pub const LOOT_FLAG_MY_PLAYER: u32 = 1 << 6;
/// `useVoidBag()`.
pub const LOOT_FLAG_USE_VOID_BAG: u32 = 1 << 7;
/// `IsVoidVaultEnabled`.
pub const LOOT_FLAG_VOID_VAULT: u32 = 1 << 8;
/// `Main.halloween`.
pub const LOOT_FLAG_HALLOWEEN: u32 = 1 << 9;
/// `Main.xMas`.
pub const LOOT_FLAG_XMAS: u32 = 1 << 10;

/// Effect kinds of `LootEffectRow::kind`.
pub const EFFECT_SOUND: i32 = 1;
pub const EFFECT_LOG: i32 = 2;
pub const EFFECT_POPUP: i32 = 3;
pub const EFFECT_NOTIFY: i32 = 4;
pub const EFFECT_LUCY_AXE: i32 = 5;
pub const EFFECT_OVERFLOW: i32 = 6;

/// One NPC value for the coin tail: `new NPC().SetDefaults(npc).value`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LootNpcValue {
    pub npc: i32,
    pub value: f32,
}

/// The per-call inputs (C# packs them from the player and the world on each call).
#[repr(C)]
pub struct LootInput {
    pub kind: i32,
    /// The bag type, the crate's item id (unused for the dev armor roll).
    pub arg: i32,
    pub flags: u32,
    pub npc_count: i32,
    pub npcs: *const LootNpcValue,
    /// `cachedItemSpawnsByType[t] != -1` per item type (1 when cached: the spawn draws nothing).
    pub cached_len: i32,
    pub cached: *const u8,
}

/// One effect, in the order the caller applies it. `a` to `d` and `item` depend on `kind` (see `to_row`).
#[repr(C)]
pub struct LootEffectRow {
    pub kind: i32,
    pub a: i32,
    pub b: i32,
    pub c: i32,
    pub d: i32,
    pub item: ItemRecord,
    /// Overflow only: the RNG state before and after the spawn's simulated draws.
    pub before: NpcRng,
    pub after: NpcRng,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LootEffect {
    Pickup(PickupEffect),
    Overflow { item: ItemRecord, before: NpcRng, after: NpcRng },
}

/// Why a run did not finish.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RunStop {
    NeedNpc(i32),
    Fault,
}

/// The production env of one run: the defaults (native lookups, remix from the flags), the pickup effects recorded in
/// order with the overflow spawns, the NPC values, and the cached spawn types.
struct LootNative<'a> {
    remix: bool,
    fault: &'a Cell<i32>,
    flags: u32,
    npcs: &'a [LootNpcValue],
    npc_missing: &'a Cell<Option<i32>>,
    cached: &'a [u8],
    effects: &'a RefCell<Vec<LootEffect>>,
}

impl LootNative<'_> {
    fn has(&self, bit: u32) -> bool {
        self.flags & bit != 0
    }
    fn defaults(&self) -> NativeDefaults<'_> {
        NativeDefaults::new(self.remix, self.fault)
    }
    fn push(&self, e: LootEffect) {
        self.effects.borrow_mut().push(e);
    }
}

impl DefaultsEnv for LootNative<'_> {
    fn item_count(&self) -> i32 {
        DefaultsEnv::item_count(&self.defaults())
    }
    fn proj_hook(&self, id: i32) -> bool {
        native_lookups::proj_hook(id)
    }
    fn variant_condition(&self, condition: u8) -> bool {
        DefaultsEnv::variant_condition(&self.defaults(), condition)
    }
    fn infected_seed(&self) -> bool {
        DefaultsEnv::infected_seed(&self.defaults())
    }
    fn is_a_material(&self, id: i32) -> bool {
        DefaultsEnv::is_a_material(&self.defaults(), id)
    }
    fn dye_armor(&self, id: i32) -> i32 {
        native_lookups::dye_armor(id)
    }
    fn dye_hair(&self, id: i32) -> i32 {
        native_lookups::dye_hair(id)
    }
}

impl ItemLookups for LootNative<'_> {
    fn proj_hook(&self, id: i32) -> bool {
        native_lookups::proj_hook(id)
    }
    fn vanity_pet(&self, buff: i32) -> bool {
        native_lookups::vanity_pet(buff)
    }
    fn light_pet(&self, buff: i32) -> bool {
        native_lookups::light_pet(buff)
    }
}

impl InventoryEnv for LootNative<'_> {
    fn play_sound(&mut self, id: i32) {
        self.push(LootEffect::Pickup(PickupEffect::Sound(id)));
    }
    fn popup_pickup(&mut self, item: &ItemRecord, count: i32, long_text: bool) {
        self.push(LootEffect::Pickup(PickupEffect::Popup { item: *item, count, long_text, void: false }));
    }
    fn popup_void(&mut self, item: &ItemRecord, count: i32, long_text: bool) {
        self.push(LootEffect::Pickup(PickupEffect::Popup { item: *item, count, long_text, void: true }));
    }
    fn log_add(&mut self, target: LogTarget, slot: usize, context: i32, count: i32) {
        self.push(LootEffect::Pickup(PickupEffect::Log { target, slot, context, count }));
    }
    fn notify_pickup(&mut self, item: &ItemRecord, count: Option<i32>) {
        self.push(LootEffect::Pickup(PickupEffect::Notify { item: *item, count }));
    }
    fn lucy_axe_message(&mut self) {
        self.push(LootEffect::Pickup(PickupEffect::LucyAxe));
    }
    fn is_my_player(&self) -> bool {
        self.has(LOOT_FLAG_MY_PLAYER)
    }
    fn use_void_bag(&self) -> bool {
        self.has(LOOT_FLAG_USE_VOID_BAG)
    }
    fn void_vault_enabled(&self) -> bool {
        self.has(LOOT_FLAG_VOID_VAULT)
    }
}

impl LootEnv for LootNative<'_> {
    fn flag(&self, flag: LFlag) -> bool {
        self.has(match flag {
            LFlag::MasterMode => LOOT_FLAG_MASTER,
            LFlag::Crimson => LOOT_FLAG_CRIMSON,
            LFlag::ExtraAccessory => LOOT_FLAG_EXTRA_ACCESSORY,
            LFlag::RemixWorld => LOOT_FLAG_REMIX,
            LFlag::TenthAnniversary => LOOT_FLAG_TENTH,
            LFlag::SkyblockLowTiles => LOOT_FLAG_SKYBLOCK_LOW,
        })
    }
    fn npc_value(&self, npc_type: i32) -> f32 {
        match self.npcs.iter().find(|v| v.npc == npc_type) {
            Some(v) => v.value,
            None => {
                if self.npc_missing.get().is_none() {
                    self.npc_missing.set(Some(npc_type));
                }
                0.0
            }
        }
    }
    /// `Item.RequestNewItem` (the managed spawn runs in the caller). `NewItem` draws two velocity values for a type that
    /// is not cached, and none when it is (the cache takes the count). The tenth anniversary and holiday swaps of types
    /// 58 and 184 draw or remap in the managed code: refused here.
    fn request_new_item(&mut self, item: &ItemRecord, rng: &mut UnifiedRandom) -> Result<(), LootError> {
        let cached = match usize::try_from(item.type_).ok().and_then(|i| self.cached.get(i)) {
            Some(v) => *v != 0,
            None => {
                self.fault.set(-1);
                return Err(LootError::Index);
            }
        };
        if matches!(item.type_, 58 | 184) && (self.has(LOOT_FLAG_TENTH) || self.has(LOOT_FLAG_HALLOWEEN) || self.has(LOOT_FLAG_XMAS)) {
            self.fault.set(-1);
            return Err(LootError::Prefix);
        }
        let before = NpcRng::from_rng(rng);
        if !cached {
            rng.next_range(-30, 31).map_err(|_| LootError::Rng)?;
            rng.next_range(-30, 31).map_err(|_| LootError::Rng)?;
        }
        let after = NpcRng::from_rng(rng);
        self.push(LootEffect::Overflow { item: *item, before, after });
        Ok(())
    }
}

/// One run of the loot code over the caller's rows and RNG. `inv` and `bank` and `rng` are the caller's copies: they hold
/// the final state after an `Ok`.
pub(crate) fn run(
    kind: i32,
    arg: i32,
    flags: u32,
    npcs: &[LootNpcValue],
    cached: &[u8],
    inv: &mut [ItemRecord],
    bank: &mut [ItemRecord],
    rng: &mut UnifiedRandom,
) -> Result<Vec<LootEffect>, RunStop> {
    let fault = Cell::new(0);
    let npc_missing = Cell::new(None);
    let effects = RefCell::new(Vec::new());
    let mut env = LootNative {
        remix: flags & LOOT_FLAG_REMIX != 0,
        fault: &fault,
        flags,
        npcs,
        npc_missing: &npc_missing,
        cached,
        effects: &effects,
    };
    let res = {
        let mut lp = Loot::new(&mut env, rng, inv, bank);
        match kind {
            LOOT_BOSS_BAG => lp.open_boss_bag(arg),
            LOOT_FISHING_CRATE => lp.open_fishing_crate(arg),
            LOOT_DEV_ARMOR => lp.try_getting_dev_armor(),
            _ => Err(LootError::Index),
        }
    };
    if let Some(t) = npc_missing.get() {
        return Err(RunStop::NeedNpc(t));
    }
    if res.is_err() || fault.get() != 0 {
        return Err(RunStop::Fault);
    }
    Ok(effects.into_inner())
}

fn to_row(e: &LootEffect) -> LootEffectRow {
    let mut row = LootEffectRow {
        kind: 0,
        a: 0,
        b: 0,
        c: 0,
        d: 0,
        item: ItemRecord::new_item(),
        before: NpcRng::default(),
        after: NpcRng::default(),
    };
    match *e {
        LootEffect::Pickup(PickupEffect::Sound(id)) => {
            row.kind = EFFECT_SOUND;
            row.a = id;
        }
        LootEffect::Pickup(PickupEffect::Log { target, slot, context, count }) => {
            row.kind = EFFECT_LOG;
            row.a = (target == LogTarget::Void) as i32;
            row.b = slot as i32;
            row.c = context;
            row.d = count;
        }
        LootEffect::Pickup(PickupEffect::Popup { item, count, long_text, void }) => {
            row.kind = EFFECT_POPUP;
            row.item = item;
            row.a = count;
            row.b = long_text as i32;
            row.c = void as i32;
        }
        LootEffect::Pickup(PickupEffect::Notify { item, count }) => {
            row.kind = EFFECT_NOTIFY;
            row.item = item;
            row.a = count.is_some() as i32;
            row.b = count.unwrap_or(0);
        }
        LootEffect::Pickup(PickupEffect::LucyAxe) => row.kind = EFFECT_LUCY_AXE,
        LootEffect::Overflow { item, before, after } => {
            row.kind = EFFECT_OVERFLOW;
            row.item = item;
            row.before = before;
            row.after = after;
        }
    }
    row
}

/// The export: one loot run for a call. `inv` and `bank` are in/out rows (written only on `LOOT_OK`), `rng` is in/out
/// (written only on `LOOT_OK`), `effects` receives up to `cap` rows and `out_count` their number.
///
/// # Safety
/// Every pointer is valid for the lengths given (`inv_len`, `bank_len`, `cap`, `npc_count`, `cached_len`).
#[no_mangle]
pub unsafe extern "C" fn trs_loot_run(
    input: *const LootInput,
    inv: *mut ItemRecord,
    inv_len: i32,
    bank: *mut ItemRecord,
    bank_len: i32,
    rng: *mut NpcRng,
    effects: *mut LootEffectRow,
    cap: i32,
    out_count: *mut i32,
    need_npc: *mut i32,
) -> i32 {
    if input.is_null() || inv.is_null() || bank.is_null() || rng.is_null() || effects.is_null() || out_count.is_null() || need_npc.is_null() {
        return LOOT_NULL;
    }
    let input = &*input;
    if !(0..=2).contains(&input.kind) {
        return LOOT_KIND;
    }
    if input.npc_count < 0 || input.cached_len < 0 || (input.npc_count > 0 && input.npcs.is_null()) || (input.cached_len > 0 && input.cached.is_null()) {
        return LOOT_NULL;
    }
    let npcs = if input.npc_count == 0 { &[][..] } else { std::slice::from_raw_parts(input.npcs, input.npc_count as usize) };
    let cached = if input.cached_len == 0 { &[][..] } else { std::slice::from_raw_parts(input.cached, input.cached_len as usize) };
    let inv_rows = std::slice::from_raw_parts_mut(inv, inv_len.max(0) as usize);
    let bank_rows = std::slice::from_raw_parts_mut(bank, bank_len.max(0) as usize);
    let mut inv_copy = inv_rows.to_vec();
    let mut bank_copy = bank_rows.to_vec();
    let mut managed = match (*rng).to_rng() {
        Ok(r) => r,
        Err(_) => return LOOT_FAULT,
    };
    let list = match run(input.kind, input.arg, input.flags, npcs, cached, &mut inv_copy, &mut bank_copy, &mut managed) {
        Ok(list) => list,
        Err(RunStop::NeedNpc(t)) => {
            *need_npc = t;
            *out_count = 0;
            return LOOT_NEED_NPC;
        }
        Err(RunStop::Fault) => {
            *out_count = 0;
            return LOOT_FAULT;
        }
    };
    if list.len() as i64 > cap as i64 {
        *out_count = 0;
        return LOOT_CAP;
    }
    for (k, e) in list.iter().enumerate() {
        std::ptr::write(effects.add(k), to_row(e));
    }
    inv_rows.copy_from_slice(&inv_copy);
    bank_rows.copy_from_slice(&bank_copy);
    *rng = NpcRng::from_rng(&managed);
    *out_count = list.len() as i32;
    LOOT_OK
}

/// The sizes of `LootInput` and `LootEffectRow` (the C# mirror checks them at its first call).
///
/// # Safety
/// `input_size` and `row_size` are valid for one `i32` each.
#[no_mangle]
pub unsafe extern "C" fn trs_loot_layout(input_size: *mut i32, row_size: *mut i32) -> i32 {
    if input_size.is_null() || row_size.is_null() {
        return LOOT_NULL;
    }
    *input_size = std::mem::size_of::<LootInput>() as i32;
    *row_size = std::mem::size_of::<LootEffectRow>() as i32;
    LOOT_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<ItemRecord> {
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        vec![ItemRecord::new_item(); 59]
    }

    /// Every type is uncached: the spawn draws two velocity values.
    fn uncached() -> Vec<u8> {
        vec![0u8; 6000]
    }

    fn boss_bag(bag: i32, npcs: &[LootNpcValue], cached: &[u8], seed: i32, flags: u32) -> Result<(Vec<LootEffect>, Vec<ItemRecord>, UnifiedRandom), RunStop> {
        let mut inv = rows();
        let mut bank = vec![ItemRecord::new_item(); 40];
        let mut rng = UnifiedRandom::new(seed);
        let list = run(LOOT_BOSS_BAG, bag, flags, npcs, cached, &mut inv, &mut bank, &mut rng)?;
        Ok((list, inv, rng))
    }

    #[test]
    fn boss_bag_needs_its_npc_value_then_runs() {
        // The coin tail's NPC type is not known before the table runs: the first run asks for it.
        let first = boss_bag(3318, &[], &uncached(), 7, 0);
        let t = match first {
            Err(RunStop::NeedNpc(t)) => t,
            other => panic!("expected NeedNpc, got {other:?}"),
        };
        let npcs = [LootNpcValue { npc: t, value: 1000.0 }];
        let (list, _, _) = boss_bag(3318, &npcs, &uncached(), 7, 0).expect("runs once the value is given");
        assert!(!list.is_empty());
        assert!(list.iter().all(|e| matches!(e, LootEffect::Pickup(_) | LootEffect::Overflow { .. })));
    }

    #[test]
    fn same_seed_same_bag_same_effects() {
        let npcs = [LootNpcValue { npc: 1, value: 500.0 }, LootNpcValue { npc: 2, value: 900.0 }, LootNpcValue { npc: 3, value: 3000.0 }];
        let a = boss_bag(3318, &npcs, &uncached(), 42, 0);
        let b = boss_bag(3318, &npcs, &uncached(), 42, 0);
        assert_eq!(a.as_ref().map(|x| &x.0).ok(), b.as_ref().map(|x| &x.0).ok());
    }

    #[test]
    fn unknown_loot_kind_is_a_fault_not_a_spawn() {
        let mut inv = rows();
        let mut bank = vec![ItemRecord::new_item(); 40];
        let mut rng = UnifiedRandom::new(1);
        let r = run(99, 0, 0, &[], &uncached(), &mut inv, &mut bank, &mut rng);
        assert_eq!(r, Err(RunStop::Fault));
    }

    #[test]
    fn overflow_draws_two_values_unless_cached() {
        // A full inventory: every spawn overflows. Uncached types draw the velocity pair, cached ones draw nothing.
        let npcs = [LootNpcValue { npc: 0, value: 0.0 }];
        let mut full = rows();
        for r in full.iter_mut() {
            r.type_ = 1;
            r.stack = 1;
        }
        let mut bank = vec![ItemRecord::new_item(); 40];
        let mut rng = UnifiedRandom::new(5);
        let before = NpcRng::from_rng(&rng);
        let list = run(LOOT_FISHING_CRATE, 2, 0, &npcs, &uncached(), &mut full, &mut bank, &mut rng).expect("crate runs");
        let overflows: Vec<_> = list.iter().filter(|e| matches!(e, LootEffect::Overflow { .. })).collect();
        assert!(!overflows.is_empty());
        if let LootEffect::Overflow { before: b, after: a, .. } = overflows[0] {
            let mut r = b.to_rng().unwrap();
            r.next_range(-30, 31).unwrap();
            r.next_range(-30, 31).unwrap();
            assert_eq!(NpcRng::from_rng(&r), *a);
        }
        let _ = before;
        // Cached: the same crate draws nothing for the spawn.
        let mut full2 = vec![ItemRecord::new_item(); 59];
        for r in full2.iter_mut() {
            r.type_ = 1;
            r.stack = 1;
        }
        let mut cached_all = vec![0u8; 6000];
        for c in cached_all.iter_mut() {
            *c = 1;
        }
        let mut bank2 = vec![ItemRecord::new_item(); 40];
        let mut rng2 = UnifiedRandom::new(5);
        let list2 = run(LOOT_FISHING_CRATE, 2, 0, &npcs, &cached_all, &mut full2, &mut bank2, &mut rng2).expect("crate runs");
        for e in list2.iter() {
            if let LootEffect::Overflow { before: b, after: a, .. } = e {
                assert_eq!(b, a);
            }
        }
    }

    /// Runs one call, answering each coin-tail NPC request with a fixed value (the caller's job in the live path).
    fn run_answering(kind: i32, arg: i32, flags: u32, seed: i32) -> Result<(Vec<LootEffect>, NpcRng, NpcRng), RunStop> {
        let mut npcs: Vec<LootNpcValue> = Vec::new();
        for _ in 0..8 {
            let mut inv = rows();
            let mut bank = vec![ItemRecord::new_item(); 40];
            let mut rng = UnifiedRandom::new(seed);
            let before = NpcRng::from_rng(&rng);
            match run(kind, arg, flags, &npcs, &uncached(), &mut inv, &mut bank, &mut rng) {
                Ok(list) => return Ok((list, before, NpcRng::from_rng(&rng))),
                Err(RunStop::NeedNpc(t)) => npcs.push(LootNpcValue { npc: t, value: 1000.0 }),
                Err(e) => return Err(e),
            }
        }
        Err(RunStop::Fault)
    }

    #[test]
    fn every_bag_crate_and_dev_armor_runs_native_and_advances_the_stream() {
        // The ids are the table's labels: the boss bags (3318..=3332 and the four later bags), the fishing crates (the
        // base, hardmode and biome ones), and the dev armor roll. Flags: expert/master, and remix with tenth anniversary.
        let bags = [3318, 3319, 3320, 3321, 3322, 3323, 3324, 3325, 3326, 3327, 3328, 3329, 3330, 3331, 3332, 3860, 4782, 4957, 5111];
        let crates = [2334, 2335, 2336, 3979, 3980, 3981, 3983, 3986];
        let flag_sets = [0, LOOT_FLAG_MASTER, LOOT_FLAG_MASTER | LOOT_FLAG_TENTH | LOOT_FLAG_REMIX];
        let mut ok = 0;
        let mut faults = 0;
        for &flags in &flag_sets {
            for seed in 1..=3 {
                for &b in &bags {
                    match run_answering(LOOT_BOSS_BAG, b, flags, seed) {
                        Ok((list, before, after)) => {
                            ok += 1;
                            assert_ne!(before, after, "bag {b} drew nothing");
                            assert!(!list.is_empty(), "bag {b} spawned nothing");
                        }
                        Err(_) => faults += 1,
                    }
                }
                for &c in &crates {
                    match run_answering(LOOT_FISHING_CRATE, c, flags, seed) {
                        Ok((_, before, after)) => {
                            ok += 1;
                            assert_ne!(before, after, "crate {c} drew nothing");
                        }
                        Err(_) => faults += 1,
                    }
                }
                match run_answering(LOOT_DEV_ARMOR, 0, flags, seed) {
                    Ok((_, before, after)) => {
                        ok += 1;
                        assert_ne!(before, after);
                    }
                    Err(_) => faults += 1,
                }
            }
        }
        // D8 (variants as data): the variant spawns (157, 2623) run with the world's remix condition; no fault is expected.
        assert_eq!(faults, 0, "ok {ok} faults {faults}");
    }
}
