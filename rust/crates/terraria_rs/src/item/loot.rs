//! Loot bags, crates and the dev armor roll (plans/59 ABI 39, unit 52; pristine `Player.cs` `OpenBossBag`,
//! `OpenFishingCrate`, `TryGettingDevArmor`, `QuickSpawnItem`, `GetOrDropItem`).
//!
//! The switch bodies are generated (`loot_table.rs`, from `tools/gen-loot.py`) and run here over the caller's RNG and the
//! player's inventory. `QuickSpawnItem` is native: `SetDefaults`, the random prefix roll (`Item.Prefix(-1)`, one roll
//! from the caller's stream), `GetItem` into the inventory (`PickupItemFromWorld`), and the overflow request
//! (`Item.RequestNewItem`) for what does not fit. The NPC coin tail of `OpenBossBag` reads the NPC's value, which is an
//! input (`LootEnv::npc_value`).

use super::defaults::DefaultsError;
use super::inventory::{self, get_item, GetItemSettings, InventoryEnv};
use super::loot_table::{
    LCase, LExpr, LFlag, LBin, LStmt, BOSS_BAG_NUM10_SLOT, LOOT_LIST_SLOTS, LOOT_LOCAL_SLOTS, OPEN_BOSS_BAG,
    OPEN_FISHING_CRATE, TRY_GETTING_DEV_ARMOR,
};
use super::prefix::prefix_item;
use crate::item_record::ItemRecord;
use crate::unified_random::UnifiedRandom;

/// The per-player and world inputs the loot code reads, beyond the inventory (see `InventoryEnv`).
pub trait LootEnv: InventoryEnv {
    /// The pristine flag: `Main.masterMode`, `WorldGen.crimson`, `extraAccessory`, `Main.remixWorld`,
    /// `Main.tenthAnniversaryWorld`, `WorldGen.Skyblock.lowTiles`.
    fn flag(&self, flag: LFlag) -> bool;
    /// `new NPC().SetDefaults(npc_type).value`, the coin tail's base value (NPC defaults are read from the NPC module).
    fn npc_value(&self, npc_type: i32) -> f32;
    /// `Item.RequestNewItem(GetItemSource_InventoryOverflow(), Center, type, stack, prefix, ReserveForLocalPlayer)`:
    /// what did not fit into the inventory is spawned in the world. `rng` is the caller's stream: the spawn's own draws
    /// come from it (`NewItem`'s velocity), in pristine order.
    fn request_new_item(&mut self, item: &ItemRecord, rng: &mut UnifiedRandom) -> Result<(), LootError>;
}

/// A failure of the loot code (a C# exception in pristine, or a defaults statement the table does not express).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LootError {
    Defaults(DefaultsError),
    /// `Main.rand.Next` with a negative bound, or `Random.Next` range errors.
    Rng,
    /// A list index past its end.
    Index,
    /// Integer division or remainder by zero.
    DivideByZero,
    /// A prefix roll the item code refused.
    Prefix,
}

impl From<DefaultsError> for LootError {
    fn from(e: DefaultsError) -> Self {
        LootError::Defaults(e)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ctrl {
    Normal,
    Break,
    Continue,
    Return,
}

/// One loot roll: the frame (locals and lists) and the inputs it writes to.
pub struct Loot<'a, E: LootEnv> {
    pub env: &'a mut E,
    pub rng: &'a mut UnifiedRandom,
    pub inventory: &'a mut [ItemRecord],
    pub bank: &'a mut [ItemRecord],
    locals: Vec<i32>,
    lists: Vec<Vec<i32>>,
}

impl<'a, E: LootEnv> Loot<'a, E> {
    pub fn new(env: &'a mut E, rng: &'a mut UnifiedRandom, inventory: &'a mut [ItemRecord], bank: &'a mut [ItemRecord]) -> Self {
        Loot {
            env,
            rng,
            inventory,
            bank,
            locals: vec![0; LOOT_LOCAL_SLOTS],
            lists: vec![Vec::new(); LOOT_LIST_SLOTS],
        }
    }

    /// `QuickSpawnItem(source, item, stack)` (stack defaults to 1 in pristine; `None` means the default).
    pub fn quick_spawn(&mut self, item_type: i32, stack: Option<i32>) -> Result<(), LootError> {
        let stack = stack.unwrap_or(1);
        if stack <= 0 {
            return Ok(());
        }
        let mut item = ItemRecord::new_item();
        super::defaults::apply_defaults(&mut item, item_type, &*self.env)?;
        // `item2.Prefix(-1)`: a random prefix from the caller's stream (one roll for a prefixable item).
        let accessory = item.accessory != 0;
        let vanity = item.vanity != 0;
        prefix_item(&mut item, -1, &mut *self.rng, accessory, vanity).map_err(|_| LootError::Prefix)?;
        item.stack = stack;
        // `QuickSpawnItem(source, Item)`: newAndShiny, then GetOrDropItem with PickupItemFromWorld.
        item.new_and_shiny = 1;
        let left = get_item(&mut *self.env, &mut *self.inventory, &mut *self.bank, item, GetItemSettings::PICKUP_ITEM_FROM_WORLD)?;
        if !super::stacking::is_air(left.type_, left.stack) {
            self.env.request_new_item(&left, &mut *self.rng)?;
        }
        Ok(())
    }

    fn eval(&mut self, e: &LExpr) -> Result<i32, LootError> {
        Ok(match *e {
            LExpr::I(v) => v,
            LExpr::L(s) => self.locals[s as usize],
            LExpr::Flag(f) => self.env.flag(f) as i32,
            LExpr::Next(max) => {
                let m = self.eval(max)?;
                self.rng.next_max(m).map_err(|_| LootError::Rng)?
            }
            LExpr::NextRange(lo, hi) => {
                let a = self.eval(lo)?;
                let b = self.eval(hi)?;
                self.rng.next_range(a, b).map_err(|_| LootError::Rng)?
            }
            LExpr::Not(x) => (self.eval(x)? == 0) as i32,
            LExpr::Bin(op, a, b) => {
                let x = self.eval(a)?;
                let y = self.eval(b)?;
                match op {
                    LBin::Add => x.wrapping_add(y),
                    LBin::Sub => x.wrapping_sub(y),
                    LBin::Mul => x.wrapping_mul(y),
                    LBin::Div => {
                        if y == 0 {
                            return Err(LootError::DivideByZero);
                        }
                        x.wrapping_div(y)
                    }
                    LBin::Rem => {
                        if y == 0 {
                            return Err(LootError::DivideByZero);
                        }
                        x.wrapping_rem(y)
                    }
                    LBin::Eq => (x == y) as i32,
                    LBin::Ne => (x != y) as i32,
                    LBin::Lt => (x < y) as i32,
                    LBin::Le => (x <= y) as i32,
                    LBin::Gt => (x > y) as i32,
                    LBin::Ge => (x >= y) as i32,
                    LBin::BitAnd => x & y,
                    LBin::BitOr => x | y,
                }
            }
            LExpr::AndAlso(a, b) => {
                if self.eval(a)? == 0 {
                    0
                } else {
                    (self.eval(b)? != 0) as i32
                }
            }
            LExpr::OrElse(a, b) => {
                if self.eval(a)? != 0 {
                    1
                } else {
                    (self.eval(b)? != 0) as i32
                }
            }
            LExpr::Cond(c, a, b) => {
                if self.eval(c)? != 0 {
                    self.eval(a)?
                } else {
                    self.eval(b)?
                }
            }
            LExpr::Has(t) => {
                let t = self.eval(t)?;
                inventory::has_item(self.inventory, t) as i32
            }
            LExpr::Select(values) => {
                let idx = self.rng.next_max(values.len() as i32).map_err(|_| LootError::Rng)?;
                values[idx as usize]
            }
            LExpr::InSet(set, id) => {
                let id = self.eval(id)?;
                set.get(id)
            }
            LExpr::ListCount(s) => self.lists[s as usize].len() as i32,
            LExpr::ListAt(s, idx) => {
                let idx = self.eval(idx)?;
                *self.lists[s as usize].get(idx as usize).ok_or(LootError::Index)?
            }
            LExpr::Match(subject, arms, default) => {
                let v = self.eval(subject)?;
                match arms.iter().find(|(label, _)| *label == v) {
                    Some((_, value)) => self.eval(value)?,
                    None => self.eval(default)?,
                }
            }
        })
    }

    fn run(&mut self, stmts: &[LStmt]) -> Result<Ctrl, LootError> {
        for s in stmts {
            match self.exec(s)? {
                Ctrl::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Ctrl::Normal)
    }

    fn exec(&mut self, s: &LStmt) -> Result<Ctrl, LootError> {
        match *s {
            LStmt::Set(slot, e) => {
                let v = self.eval(e)?;
                self.locals[slot as usize] = v;
            }
            LStmt::Block(body) => return self.run(body),
            LStmt::If(c, then, otherwise) => {
                return if self.eval(c)? != 0 { self.run(then) } else { self.run(otherwise) };
            }
            LStmt::While(c, body) => loop {
                if self.eval(c)? == 0 {
                    break;
                }
                match self.run(body)? {
                    Ctrl::Break => break,
                    Ctrl::Return => return Ok(Ctrl::Return),
                    Ctrl::Normal | Ctrl::Continue => {}
                }
            },
            LStmt::For(init, cond, step, body) => {
                self.run(init)?;
                loop {
                    if self.eval(cond)? == 0 {
                        break;
                    }
                    match self.run(body)? {
                        Ctrl::Break => break,
                        Ctrl::Return => return Ok(Ctrl::Return),
                        Ctrl::Normal | Ctrl::Continue => {}
                    }
                    self.run(step)?;
                }
            }
            LStmt::Switch(subject, cases, default) => {
                let v = self.eval(subject)?;
                let hit: Option<&LCase> = cases.iter().find(|c| c.labels.contains(&v));
                let body: &[LStmt] = match hit {
                    Some(c) => c.body,
                    None => default,
                };
                return match self.run(body)? {
                    Ctrl::Break => Ok(Ctrl::Normal),
                    other => Ok(other),
                };
            }
            LStmt::Break => return Ok(Ctrl::Break),
            LStmt::Continue => return Ok(Ctrl::Continue),
            LStmt::Return => return Ok(Ctrl::Return),
            LStmt::Spawn(item, stack) => {
                let t = self.eval(item)?;
                let n = match stack {
                    Some(e) => Some(self.eval(e)?),
                    None => None,
                };
                self.quick_spawn(t, n)?;
            }
            LStmt::TryGettingDevArmor => {
                // The dev armor body has no locals of its own: it runs on this frame.
                return self.run(TRY_GETTING_DEV_ARMOR).map(|_| Ctrl::Normal);
            }
            LStmt::ListInit(slot, values) => self.lists[slot as usize] = values.to_vec(),
            LStmt::ListRemoveAt(slot, idx) => {
                let i = self.eval(idx)?;
                let list = &mut self.lists[slot as usize];
                if i < 0 || i as usize >= list.len() {
                    return Err(LootError::Index);
                }
                list.remove(i as usize);
            }
        }
        Ok(Ctrl::Normal)
    }

    /// `Player.TryGettingDevArmor(source)`.
    pub fn try_getting_dev_armor(&mut self) -> Result<(), LootError> {
        self.run(TRY_GETTING_DEV_ARMOR).map(|_| ())
    }

    /// `Player.OpenFishingCrate(crateItemID)`.
    pub fn open_fishing_crate(&mut self, crate_item_id: i32) -> Result<(), LootError> {
        self.locals[0] = crate_item_id;
        self.run(OPEN_FISHING_CRATE).map(|_| ())
    }

    /// `Player.OpenBossBag(type)`: the generated switch and its `num10` table, then the native coin tail.
    pub fn open_boss_bag(&mut self, bag_type: i32) -> Result<(), LootError> {
        self.locals[0] = bag_type;
        if self.run(OPEN_BOSS_BAG)? == Ctrl::Return {
            return Ok(());
        }
        let num10 = self.locals[BOSS_BAG_NUM10_SLOT as usize];
        self.coin_tail(num10)
    }

    /// The tail of `OpenBossBag` after the table: `nPC.SetDefaults(num10)`, the value's random scaling, and the coins
    /// it becomes (71 copper up to 74 platinum), in pristine's order.
    fn coin_tail(&mut self, npc_type: i32) -> Result<(), LootError> {
        let mut value: f32 = self.env.npc_value(npc_type);
        value *= 1f32 + (self.rng.next_range(-20, 21).map_err(|_| LootError::Rng)? as f32) * 0.01f32;
        if self.rng.next_max(5).map_err(|_| LootError::Rng)? == 0 {
            value *= 1f32 + (self.rng.next_range(5, 11).map_err(|_| LootError::Rng)? as f32) * 0.01f32;
        }
        if self.rng.next_max(10).map_err(|_| LootError::Rng)? == 0 {
            value *= 1f32 + (self.rng.next_range(10, 21).map_err(|_| LootError::Rng)? as f32) * 0.01f32;
        }
        if self.rng.next_max(15).map_err(|_| LootError::Rng)? == 0 {
            value *= 1f32 + (self.rng.next_range(15, 31).map_err(|_| LootError::Rng)? as f32) * 0.01f32;
        }
        if self.rng.next_max(20).map_err(|_| LootError::Rng)? == 0 {
            value *= 1f32 + (self.rng.next_range(20, 41).map_err(|_| LootError::Rng)? as f32) * 0.01f32;
        }
        while (value as i32) > 0 {
            if value > 1000000f32 {
                let n = (value / 1000000f32) as i32;
                value -= (1000000 * n) as f32;
                self.quick_spawn(74, Some(n))?;
                continue;
            }
            if value > 10000f32 {
                let n = (value / 10000f32) as i32;
                value -= (10000 * n) as f32;
                self.quick_spawn(73, Some(n))?;
                continue;
            }
            if value > 100f32 {
                let n = (value / 100f32) as i32;
                value -= (100 * n) as f32;
                self.quick_spawn(72, Some(n))?;
                continue;
            }
            let mut n = value as i32;
            if n < 1 {
                n = 1;
            }
            value -= n as f32;
            self.quick_spawn(71, Some(n))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::defaults::{apply_defaults, DefaultsEnv};
    use crate::item::id_sets::IdSet;
    use crate::item::inventory::LogTarget;
    use crate::item::stacking::ItemLookups;

    #[derive(Default)]
    struct Fake {
        flags: Vec<LFlag>,
        npc_value: f32,
        requests: Vec<ItemRecord>,
        popups: u32,
        void_on: bool,
    }

    impl DefaultsEnv for Fake {
        fn item_count(&self) -> i32 {
            6196
        }
        fn variant_condition(&self, _condition: u8) -> bool {
            false
        }
        fn infected_seed(&self) -> bool {
            false
        }
        fn is_a_material(&self, _id: i32) -> bool {
            false
        }
        fn proj_hook(&self, _id: i32) -> bool {
            false
        }
        fn dye_armor(&self, _id: i32) -> i32 {
            0
        }
        fn dye_hair(&self, _id: i32) -> i32 {
            0
        }
    }

    impl ItemLookups for Fake {
        fn proj_hook(&self, _id: i32) -> bool {
            false
        }
        fn vanity_pet(&self, _buff: i32) -> bool {
            false
        }
        fn light_pet(&self, _buff: i32) -> bool {
            false
        }
    }

    impl InventoryEnv for Fake {
        fn play_sound(&mut self, _id: i32) {}
        fn popup_pickup(&mut self, _item: &ItemRecord, _count: i32, _long: bool) {
            self.popups += 1;
        }
        fn popup_void(&mut self, _item: &ItemRecord, _count: i32, _long: bool) {
            self.popups += 1;
        }
        fn log_add(&mut self, _target: LogTarget, _slot: usize, _context: i32, _count: i32) {}
        fn notify_pickup(&mut self, _item: &ItemRecord, _count: Option<i32>) {}
        fn lucy_axe_message(&mut self) {}
        fn is_my_player(&self) -> bool {
            true
        }
        fn use_void_bag(&self) -> bool {
            self.void_on
        }
        fn void_vault_enabled(&self) -> bool {
            self.void_on
        }
    }

    impl LootEnv for Fake {
        fn flag(&self, flag: LFlag) -> bool {
            self.flags.contains(&flag)
        }
        fn npc_value(&self, _npc_type: i32) -> f32 {
            self.npc_value
        }
        fn request_new_item(&mut self, item: &ItemRecord, _rng: &mut UnifiedRandom) -> Result<(), LootError> {
            self.requests.push(*item);
            Ok(())
        }
    }

    fn empty() -> Vec<ItemRecord> {
        vec![ItemRecord::new_item(); 59]
    }

    /// The coin value (copper 1, silver 100, gold 10000, platinum 1000000) of the inventory's coins.
    fn coin_total(inv: &[ItemRecord]) -> i64 {
        inv.iter()
            .take(58)
            .map(|s| {
                let (t, n) = (s.type_, s.stack as i64);
                match t {
                    71 => n,
                    72 => n * 100,
                    73 => n * 10000,
                    74 => n * 1000000,
                    _ => 0,
                }
            })
            .sum()
    }

    #[test]
    fn the_coin_tail_pays_out_close_to_the_npc_value() {
        for seed in [1, 7, 99, 12345] {
            let mut env = Fake { npc_value: 1000.0, ..Fake::default() };
            let mut rng = UnifiedRandom::new(seed);
            let mut inv = empty();
            let mut bank: Vec<ItemRecord> = Vec::new();
            Loot::new(&mut env, &mut rng, &mut inv, &mut bank).coin_tail(0).unwrap();
            let total = coin_total(&inv);
            // The base is 1000; the scalings only raise it (the first one drops it by at most 20%).
            assert!((700..=4000).contains(&total), "seed {seed}: total {total}");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_bag() {
        let run = |seed: i32| {
            let mut env = Fake { npc_value: 1000.0, ..Fake::default() };
            let mut rng = UnifiedRandom::new(seed);
            let mut inv = empty();
            let mut bank: Vec<ItemRecord> = Vec::new();
            Loot::new(&mut env, &mut rng, &mut inv, &mut bank).open_fishing_crate(2334).unwrap();
            inv.iter().map(|s| (s.type_, s.stack)).collect::<Vec<_>>()
        };
        assert_eq!(run(42), run(42));
    }

    #[test]
    fn a_full_inventory_sends_the_spawn_to_the_world() {
        let mut env = Fake::default();
        let mut rng = UnifiedRandom::new(3);
        let mut inv = empty();
        for slot in inv.iter_mut().take(50) {
            *slot = {
                let mut r = ItemRecord::new_item();
                apply_defaults(&mut r, 1, &env).unwrap();
                r
            };
        }
        let mut bank: Vec<ItemRecord> = Vec::new();
        {
            let mut loot = Loot::new(&mut env, &mut rng, &mut inv, &mut bank);
            // A non-stackable item into a full inventory (every main slot holds a sword): it goes to the world.
            loot.quick_spawn(1, Some(1)).unwrap();
        }
        assert_eq!(env.requests.len(), 1);
        let t = env.requests[0].type_;
        assert_eq!(t, 1);
    }

    #[test]
    fn quick_spawn_with_no_stack_does_nothing() {
        let mut env = Fake::default();
        let mut rng = UnifiedRandom::new(3);
        let mut inv = empty();
        let mut bank: Vec<ItemRecord> = Vec::new();
        Loot::new(&mut env, &mut rng, &mut inv, &mut bank).quick_spawn(8, Some(0)).unwrap();
        assert!(inv.iter().all(|s| s.type_ == 0));
        assert!(env.requests.is_empty());
    }

    static SUM_PROGRAM: &[LStmt] = &[
        // local 0 = 0; for (local 1 = 0; local 1 < 6; local 1++) { if (local 1 == 2) continue; if (local 1 == 5) break; local 0 += local 1 }
        LStmt::Set(0, &LExpr::I(0)),
        LStmt::For(
            &[LStmt::Set(1, &LExpr::I(0))],
            &LExpr::Bin(LBin::Lt, &LExpr::L(1), &LExpr::I(6)),
            &[LStmt::Set(1, &LExpr::Bin(LBin::Add, &LExpr::L(1), &LExpr::I(1)))],
            &[
                LStmt::If(&LExpr::Bin(LBin::Eq, &LExpr::L(1), &LExpr::I(2)), &[LStmt::Continue], &[]),
                LStmt::If(&LExpr::Bin(LBin::Eq, &LExpr::L(1), &LExpr::I(5)), &[LStmt::Break], &[]),
                LStmt::Set(0, &LExpr::Bin(LBin::Add, &LExpr::L(0), &LExpr::L(1))),
            ],
        ),
    ];

    #[test]
    fn for_loops_run_the_step_after_continue_and_stop_on_break() {
        let mut env = Fake::default();
        let mut rng = UnifiedRandom::new(1);
        let mut inv = empty();
        let mut bank: Vec<ItemRecord> = Vec::new();
        let mut loot = Loot::new(&mut env, &mut rng, &mut inv, &mut bank);
        loot.run(SUM_PROGRAM).unwrap();
        // 0 + 1 + 3 + 4 (2 is skipped, 5 breaks).
        assert_eq!(loot.locals[0], 8);
    }

    static SWITCH_PROGRAM: &[LStmt] = &[LStmt::Switch(
        &LExpr::I(7),
        &[LCase { labels: &[3, 7], body: &[LStmt::Set(0, &LExpr::I(70)), LStmt::Break, LStmt::Set(0, &LExpr::I(-1))] }],
        &[LStmt::Set(0, &LExpr::I(9))],
    )];

    #[test]
    fn switch_breaks_out_and_default_runs_when_no_label_matches() {
        let mut env = Fake::default();
        let mut rng = UnifiedRandom::new(1);
        let mut inv = empty();
        let mut bank: Vec<ItemRecord> = Vec::new();
        let mut loot = Loot::new(&mut env, &mut rng, &mut inv, &mut bank);
        loot.run(SWITCH_PROGRAM).unwrap();
        assert_eq!(loot.locals[0], 70);
        static MISS: &[LStmt] = &[LStmt::Switch(&LExpr::I(1), &[LCase { labels: &[2], body: &[LStmt::Set(0, &LExpr::I(5))] }], &[LStmt::Set(0, &LExpr::I(9))])];
        loot.run(MISS).unwrap();
        assert_eq!(loot.locals[0], 9);
    }

    #[test]
    fn divide_by_zero_and_list_errors_are_reported() {
        let mut env = Fake::default();
        let mut rng = UnifiedRandom::new(1);
        let mut inv = empty();
        let mut bank: Vec<ItemRecord> = Vec::new();
        let mut loot = Loot::new(&mut env, &mut rng, &mut inv, &mut bank);
        static DIV: &[LStmt] = &[LStmt::Set(0, &LExpr::Bin(LBin::Div, &LExpr::I(1), &LExpr::I(0)))];
        assert_eq!(loot.run(DIV), Err(LootError::DivideByZero));
        static EMPTY_LIST: &[LStmt] = &[LStmt::Set(0, &LExpr::ListCount(0)), LStmt::ListRemoveAt(0, &LExpr::I(0))];
        assert_eq!(loot.run(EMPTY_LIST), Err(LootError::Index));
    }

    #[test]
    fn the_set_lookup_reads_the_generated_sets() {
        static IS: IdSet = IdSet { default: 0, entries: &[(3, 1)] };
        let mut env = Fake::default();
        let mut rng = UnifiedRandom::new(1);
        let mut inv = empty();
        let mut bank: Vec<ItemRecord> = Vec::new();
        let mut loot = Loot::new(&mut env, &mut rng, &mut inv, &mut bank);
        assert_eq!(loot.eval(&LExpr::InSet(&IS, &LExpr::I(3))), Ok(1));
        assert_eq!(loot.eval(&LExpr::InSet(&IS, &LExpr::I(4))), Ok(0));
    }
}
