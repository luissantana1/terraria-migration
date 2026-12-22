//! `WorldGen.KillTile_GetItemDrops` (pristine `WorldGen.cs` 64608-66743), plan 72 10b-9b: which item (and secondary item) a broken tile drops,
//! with every `Main.rand` draw and every side effect in vanilla's order. The port is statement for statement: the per-tile-type switch is in
//! `part1`, `part2`, `part3` (generated from the pristine text by a mechanical translation); everything the method asks of the rest of the game
//! is one host operation (`DropEnv::call`): the managed table helpers (`GetItemDrop_Chests`, `_Dressers`, `GetCampfireItemDrop`, `_Bottles`,
//! `_Platforms`, `_Candles`, `GetStalactiteEchoDrop`, `Minecart.GetTrackItem`), the draw-making helpers (`KillTile_ShouldDropSeeds`,
//! `KillTile_GetTreeDrops`, `SetGemTreeDrops`, `IsHarvestableHerbWithSeed`), the closest player's `cordage` and `staffOfRegrowthBonus`, the world
//! flags (`netMode`, `tenthAnniversaryWorld`, `SpecialSeedFeatures.ShouldDropExtraWood`) and the side effects (`dropXmasTree`,
//! `TELogicSensor.Kill`, `PressurePlateHelper.DestroyPlate`, the honey write on `tileCache`, the bee `NPC.NewNPC`). Those helpers stay managed
//! (they are table lookups and world services owned by other rows); because they run in place, in order, on the same `Main.rand`, vanilla's
//! draw order is exact. `WorldGen.genRand` is `Main.rand`.
#![allow(
    unused_variables,
    unused_assignments,
    unused_mut,
    unused_parens,
    clippy::all
)]

pub mod ffi;
pub mod part1;
pub mod part2;
pub mod part3;

pub use crate::tile_dust::DustTile;

/// Host operation codes (`call` / `call4`); the arguments are named in the translated statements.
pub mod op {
    pub const RAND_NEXT: i32 = 1;
    pub const RAND_RANGE: i32 = 2;
    /// `Main.tile[a, b]`: -1 for null, else `type | active << 16 | tileSolid[type] << 17`.
    pub const TILE: i32 = 3;
    pub const NET_MODE: i32 = 4;
    pub const TENTH_ANNIVERSARY: i32 = 5;
    /// `SpecialSeedFeatures.ShouldDropExtraWood`.
    pub const EXTRA_WOOD: i32 = 6;
    /// `GetItemDrop_Chests(x = a, y = b, type = c)`.
    pub const CHESTS: i32 = 10;
    pub const DRESSERS: i32 = 11;
    pub const CAMPFIRE: i32 = 12;
    pub const BOTTLES: i32 = 13;
    pub const PLATFORMS: i32 = 14;
    pub const CANDLES: i32 = 15;
    /// `GetStalactiteEchoDrop(x = a, y = b, style = c)`.
    pub const STALACTITE: i32 = 16;
    /// `Minecart.GetTrackItem(tileCache)`.
    pub const MINECART: i32 = 17;
    /// `GetPlayerForTile(x = a, y = b).HasItem(c)`.
    pub const PLAYER_HAS_ITEM: i32 = 20;
    /// `KillTile_GetTreeDrops(x = a, y = b, tileCache, ref dropIsWood, ref bonusWood, ref dropItem = c, ref secondaryItem = d)`; outs: dropIsWood, bonusWood, dropItem, secondaryItem.
    pub const TREE_DROPS: i32 = 21;
    /// `IsHarvestableHerbWithSeed(type = a, style = b, y = c)`.
    pub const HERB: i32 = 23;
    /// `GetPlayerForTile(x = a, y = b).cordage`.
    pub const PLAYER_CORDAGE: i32 = 24;
    /// `GetPlayerForTile(x = a, y = b).staffOfRegrowthBonus`.
    pub const PLAYER_REGROWTH: i32 = 25;
    /// `dropXmasTree(x = a, y = b, obj = c)`.
    pub const XMAS: i32 = 26;
    pub const SENSOR_KILL: i32 = 27;
    pub const DESTROY_PLATE: i32 = 28;
    /// `tileCache.honey(honey: true); tileCache.liquid = byte.MaxValue;`.
    pub const HONEY_SET: i32 = 29;
    /// `NPC.NewNPC(GetNPCSource_TileBreak(a, b), a * 16 + 8, b * 16 + 15, type = c, 1)`; returns the npc index.
    pub const NEW_BEE: i32 = 30;
    /// `Main.npc[a].velocity = ((float)b * 0.002f, (float)c * 0.002f); Main.npc[a].netUpdate = true;`.
    pub const SET_NPC_VEL: i32 = 31;
    /// The k-th output (`a`) of the last helper operation.
    pub const OUT: i32 = 90;
}

/// The host: the random stream, the tile reads and every other operation.
pub trait DropEnv {
    /// `Main.rand.Next(max)` (also `WorldGen.genRand`).
    fn rand_next(&mut self, max: i32) -> i32;
    /// `Main.rand.Next(min, max)`.
    fn rand_range(&mut self, min: i32, max: i32) -> i32;
    /// `Main.tile[x, y]`; `None` for a null entry.
    fn tile(&mut self, x: i32, y: i32) -> Option<DustTile>;
    /// One host operation with up to four arguments.
    fn call4(&mut self, op: i32, a: i32, b: i32, c: i32, d: i32) -> i32;
    fn call(&mut self, op: i32, a: i32, b: i32, c: i32) -> i32 {
        self.call4(op, a, b, c, 0)
    }
    /// The k-th output of the last operation that has outputs.
    fn out(&mut self, k: i32) -> i32 {
        self.call4(op::OUT, k, 0, 0, 0)
    }
}

/// The arguments of `KillTile_GetItemDrops(x, y, tileCache, ..., includeLargeObjectDrops)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ctx {
    pub x: i32,
    pub y: i32,
    pub ty: i32,
    pub fx: i32,
    pub fy: i32,
    pub include_large: bool,
}

/// `WorldGen.KillTile_ShouldDropSeeds(x, y)`.
pub fn should_drop_seeds(env: &mut dyn DropEnv, x: i32, y: i32) -> bool {
    if env.rand_next(2) == 0 {
        if env.call(op::PLAYER_HAS_ITEM, x, y, 281) == 0 {
            return env.call(op::PLAYER_HAS_ITEM, x, y, 986) != 0;
        }
        return true;
    }
    false
}

/// `WorldGen.SetGemTreeDrops(gemType, seedType, tileCache, ref dropItem, ref secondaryItem)`.
pub fn set_gem_tree_drops(env: &mut dyn DropEnv, c: &mut Drops, fx: i32, fy: i32, gem_type: i32, seed_type: i32) {
    if env.rand_next(10) == 0 {
        c.drop_item = gem_type;
    } else {
        c.drop_item = 3;
    }
    if fx >= 22 && fy >= 198 && env.rand_next(2) == 0 {
        c.secondary_item = seed_type;
    }
}

/// The `out` arguments.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drops {
    pub drop_item: i32,
    pub drop_item_stack: i32,
    pub secondary_item: i32,
    pub secondary_item_stack: i32,
    pub no_prefix: bool,
}

impl Default for Drops {
    fn default() -> Self {
        Drops {
            drop_item: 0,
            drop_item_stack: 1,
            secondary_item: 0,
            secondary_item_stack: 1,
            no_prefix: false,
        }
    }
}

/// `WorldGen.KillTile_GetItemDrops`.
pub fn run(cx: &Ctx, env: &mut dyn DropEnv) -> Drops {
    let mut c = Drops::default();
    part1::run(&mut c, env, cx);
    part2::run(&mut c, env, cx);
    part3::run(&mut c, env, cx);
    c
}

/// A test host: queued random answers, a tile map and a scripted helper table. Draws and operations go into one event log, in order.
#[cfg(test)]
pub mod fake {
    use super::*;
    use std::collections::{HashMap, VecDeque};

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum Ev {
        Rand(i32, i32),
        Call(i32, i32, i32, i32, i32),
    }

    #[derive(Default)]
    pub struct Fake {
        pub answers: VecDeque<i32>,
        pub events: Vec<Ev>,
        pub tiles: HashMap<(i32, i32), DustTile>,
        /// The answer of an operation (default 0); `outs` are returned by `OUT`.
        pub calls: HashMap<i32, i32>,
        pub outs: Vec<i32>,
    }

    impl Fake {
        pub fn new(answers: &[i32]) -> Self {
            Fake {
                answers: answers.iter().copied().collect(),
                ..Default::default()
            }
        }
        pub fn draws(&self) -> Vec<(i32, i32)> {
            self.events
                .iter()
                .filter_map(|e| {
                    if let Ev::Rand(a, b) = e {
                        Some((*a, *b))
                    } else {
                        None
                    }
                })
                .collect()
        }
    }

    impl DropEnv for Fake {
        fn rand_next(&mut self, max: i32) -> i32 {
            self.events.push(Ev::Rand(0, max));
            self.answers
                .pop_front()
                .expect("a draw without a queued answer")
        }
        fn rand_range(&mut self, min: i32, max: i32) -> i32 {
            self.events.push(Ev::Rand(min, max));
            self.answers
                .pop_front()
                .expect("a draw without a queued answer")
        }
        fn tile(&mut self, x: i32, y: i32) -> Option<DustTile> {
            self.tiles.get(&(x, y)).copied()
        }
        fn call4(&mut self, op: i32, a: i32, b: i32, c: i32, d: i32) -> i32 {
            if op == super::op::OUT {
                return self.outs.get(a as usize).copied().unwrap_or(0);
            }
            self.events.push(Ev::Call(op, a, b, c, d));
            *self.calls.get(&op).unwrap_or(&0)
        }
    }

    pub fn ctx(ty: i32, fx: i32, fy: i32) -> Ctx {
        Ctx {
            x: 100,
            y: 200,
            ty,
            fx,
            fy,
            include_large: false,
        }
    }
}
