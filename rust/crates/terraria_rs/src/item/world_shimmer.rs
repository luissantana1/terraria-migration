//! `WorldItem.GetShimmered()` (plans/59 ABI 38, unit 50; pristine `WorldItem.cs` 1719-1882): what a world item becomes
//! when it shimmers. Native over the item and the recipe book; the NPC, coin, slime rain, achievement and network
//! effects are `ShimmerEnv` hooks (their bodies live in the NPC, Player and network modules, and stay managed).
//!
//! Inputs: the transform table (`ShimmerTransforms.GetTransformToItem`, which needs the moon phase), the NPC shimmer
//! table (`NPCID.Sets.ShimmerTransformToNPC`), the NPC spawn counts, and the world flags (`Main.slimeRain`,
//! `NPC.unlockedSlimeRainbowSpawn`, `WorldGen.crimson`).

use super::defaults::{apply_defaults, DefaultsEnv, DefaultsError};
use super::id_sets::COMMON_COIN;
use super::recipe::{RecipeBook, FAKE_ITEM_ID_OFFSET};
use super::recipe_shimmer::{decraft_item_id, decrafting_recipe_index, find_decraft_amount, shimmer_equivalent_type};
use super::recipe_table::{RECIPE_ALCHEMY, RECIPE_GROUPS};
use super::world::{Vec2, WorldItem};
use crate::item_record::ItemRecord;

/// The hooks `GetShimmered` calls outside the item. The production env is `item_fx::shimmer::HostShimmer` (plan 72 10b-11).
pub trait ShimmerEnv: DefaultsEnv {
    /// `Main.rand.Next(max)`.
    fn shimmer_rand(&mut self, max: i32) -> i32;
    /// `Main.myPlayer`, and `Main.maxNPCs`.
    fn owner(&self) -> i32;
    fn npc_slots(&self) -> i32;
    /// `me.SpawnShimmeredItem(number, type, stack)`.
    fn spawn_shimmered(&mut self, me: &WorldItem, number: i32, item_type: i32, stack: i32);
    /// `WorldItem.ShimmerEffect(position)`.
    fn shimmer_effect(&mut self, x: f32, y: f32);
    /// `me.SyncItem()`, and `me.TurnToAir()`.
    fn sync(&mut self, me: &WorldItem);
    fn to_air(&mut self, me: &mut WorldItem);
    /// The recipe book (`Main.recipe`, with the derived sets).
    fn recipe_book(&self) -> &RecipeBook;
    /// `WorldGen.crimson`.
    fn crimson(&self) -> bool;
    /// `ShimmerTransforms.GetTransformToItem(type)`: the item this one transforms into, or <= 0 (moon phase inside).
    fn transform_to_item(&self, shimmer_type: i32) -> i32;
    /// `Main.slimeRain`, and `Main.StartSlimeRain()`.
    fn slime_rain(&self) -> bool;
    fn start_slime_rain(&mut self);
    /// `NPC.unlockedSlimeRainbowSpawn` (a world flag), and its setter.
    fn slime_rainbow_unlocked(&self) -> bool;
    fn unlock_slime_rainbow(&mut self);
    /// `NPCID.Sets.ShimmerTransformToNPC[npc]`.
    fn shimmer_transform_to_npc(&self, npc: i32) -> i32;
    /// `NPC.GetAvailableAmountOfNPCsToSpawnUpToSlot(stack, maxNPCs)` (`maxNPCs` is `npc_slots`).
    fn npc_spawn_room(&mut self, stack: i32, max_npcs: i32) -> i32;
    /// `NPC.ReleaseNPC(x, y, type, style, owner)`: the NPC index, or -1.
    fn release_npc(&mut self, x: i32, y: i32, npc_type: i32, style: i32, owner: i32) -> i32;
    /// `Main.npc[index].shimmerTransparency = 1f`.
    fn npc_shimmer_transparent(&mut self, npc_index: i32);
    /// `NPC.NewNPC(source, x, y, type)`: the NPC index, or -1. The slime that comes out takes the item's velocity
    /// (`npc.velocity = velocity`) and the transparency (`shimmerTransparency = 1f`), through `npc_take_item_velocity`.
    fn new_npc(&mut self, x: i32, y: i32, npc_type: i32) -> i32;
    fn npc_take_item_velocity(&mut self, npc_index: i32, velocity: Vec2);
    /// `WorldGen.CheckAchievement_RealEstateAndTownSlimes()`.
    fn check_achievement_real_estate(&mut self);
    /// `Player.AddCoinLuck(Center, stack)` for the local player.
    fn add_coin_luck(&mut self, x: f32, y: f32, stack: i32);
    /// `NetMessage.SendData(146, ...)` (the coin pickup message). `unlock_slime_rainbow` sends its `SendData(7)`.
    fn send_coin_message(&mut self, x: f32, y: f32, stack: i32);
    /// `AchievementsHelper.NotifyProgressionEvent(id)`.
    fn notify_progression(&mut self, id: i32);
}

/// A failure of `GetShimmered` (a defaults statement the table does not express).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShimmerError {
    Defaults(DefaultsError),
    /// `RecipeGroup.DecraftItemId` of an empty group (pristine's `First()` throws).
    EmptyGroup,
}

impl From<DefaultsError> for ShimmerError {
    fn from(e: DefaultsError) -> Self {
        ShimmerError::Defaults(e)
    }
}

/// `ContentSamples.ItemsByType[t].maxStack` and `.value`, from the defaults of the type.
fn content_sample<E: DefaultsEnv>(env: &E, t: i32) -> Result<ItemRecord, DefaultsError> {
    let mut rec = ItemRecord::new_item();
    apply_defaults(&mut rec, t, env)?;
    Ok(rec)
}

/// `WorldItem.GetShimmered()`.
pub fn get_shimmered<E: ShimmerEnv>(env: &mut E, me: &mut WorldItem) -> Result<(), ShimmerError> {
    let t = me.inner.type_;
    let shimmer_type = shimmer_equivalent_type(t, false);
    let decraft_index = {
        let crimson = env.crimson();
        decrafting_recipe_index(env.recipe_book(), shimmer_equivalent_type(t, true), crimson)
    };
    let transform_to_item = env.transform_to_item(shimmer_type);
    let make_npc = me.inner.make_npc as i32;
    let center = me.center();

    if COMMON_COIN.get(shimmer_type) != 0 {
        match shimmer_type {
            72 => me.inner.stack *= 100,
            73 => me.inner.stack *= 10000,
            74 => {
                if me.inner.stack > 1 {
                    me.inner.stack = 1;
                }
                me.inner.stack *= 1000000;
            }
            _ => {}
        }
        env.add_coin_luck(center.x, center.y, me.inner.stack);
        env.send_coin_message(center.x, center.y, me.inner.stack);
        me.inner.type_ = 0;
        me.inner.stack = 0;
    } else if transform_to_item > 0 {
        let num = me.inner.stack;
        apply_defaults(&mut me.inner, transform_to_item, &*env)?;
        me.inner.stack = num;
        me.shimmered = true;
    } else if t == 4986 {
        if env.slime_rainbow_unlocked() {
            return Ok(());
        }
        env.unlock_slime_rainbow();
        let npc = env.new_npc(center.x as i32 + 4, center.y as i32, 681);
        if npc >= 0 {
            env.npc_take_item_velocity(npc, me.velocity);
        }
        env.check_achievement_real_estate();
        me.inner.stack -= 1;
        if me.inner.stack <= 0 {
            me.inner.type_ = 0;
        }
    } else if t == 560 {
        if env.slime_rain() {
            return Ok(());
        }
        env.start_slime_rain();
        me.inner.stack -= 1;
        if me.inner.stack <= 0 {
            me.inner.type_ = 0;
        } else {
            me.shimmered = true;
        }
    } else if make_npc > 0 {
        let mut num3 = 50;
        let max_npcs = env.npc_slots();
        let mut num4 = env.npc_spawn_room(me.inner.stack, max_npcs);
        while num3 > 0 && num4 > 0 && me.inner.stack > 0 {
            num3 -= 1;
            num4 -= 1;
            me.inner.stack -= 1;
            let bottom = me.bottom();
            let owner = env.owner();
            let transform = env.shimmer_transform_to_npc(make_npc);
            let num5 = if transform < 0 {
                env.release_npc(center.x as i32, bottom.y as i32, make_npc, me.inner.place_style, owner)
            } else {
                env.release_npc(center.x as i32, bottom.y as i32, transform, 0, owner)
            };
            if num5 >= 0 {
                env.npc_shimmer_transparent(num5);
            }
        }
        me.shimmered = true;
        if me.inner.stack <= 0 {
            me.inner.type_ = 0;
        }
    } else if decraft_index >= 0 {
        let crimson = env.crimson();
        let num6 = find_decraft_amount(env.recipe_book(), t, me.inner.stack, crimson);
        let index = decraft_index as usize;
        let (alchemy, result_stack, entries) = {
            let book = env.recipe_book();
            let recipe = &book.entries[index];
            let entries: Vec<(i32, i32)> = if !recipe.shimmer.is_empty() {
                recipe.shimmer.clone()
            } else {
                book.lookups[index].iter().map(|l| (l.key, l.stack)).collect()
            };
            (recipe.has_flag(RECIPE_ALCHEMY), recipe.result.1, entries)
        };
        let mut num7 = 0;
        for (key_raw, stack_each) in entries {
            if key_raw <= 0 {
                break;
            }
            let mut num8 = num6 * stack_each;
            let key = if key_raw >= FAKE_ITEM_ID_OFFSET {
                let group = &RECIPE_GROUPS[(key_raw - FAKE_ITEM_ID_OFFSET) as usize];
                // `RecipeGroup.DecraftItemId`: the member with the lowest value (`OrderBy(value).First()`).
                let mut values = Vec::with_capacity(group.items.len());
                for &item in group.items {
                    values.push((item, content_sample(&*env, item)?.value));
                }
                let value_of = |i: i32| values.iter().find(|(x, _)| *x == i).map(|(_, v)| *v).expect("a group member");
                decraft_item_id(group, value_of).ok_or(ShimmerError::EmptyGroup)?

            } else {
                key_raw
            };
            if alchemy {
                let loops = num8;
                for _ in 0..loops {
                    if env.shimmer_rand(3) == 0 {
                        num8 -= 1;
                    }
                }
            }
            while num8 > 0 {
                let max_stack = content_sample(&*env, key)?.max_stack;
                let num10 = num8.min(max_stack);
                num8 -= num10;
                env.spawn_shimmered(me, num7, key, num10);
                num7 += 1;
            }
        }
        me.inner.stack -= num6 * result_stack;
        if me.inner.stack <= 0 {
            me.inner.stack = 0;
            me.inner.type_ = 0;
        }
    }

    me.shimmer_time = if me.inner.stack > 0 { 1.0 } else { 0.0 };
    me.shimmer_wet = true;
    me.wet = true;
    me.velocity = me.velocity.scale(0.1);
    env.shimmer_effect(center.x, center.y);
    env.sync(me);
    env.notify_progression(27);
    if me.inner.stack == 0 {
        env.to_air(me);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::world::tests::FakeEnv;
    use crate::item::world::{Effect, Presentation, WorldEnv, NET_SINGLE};

    impl ShimmerEnv for FakeEnv {
        fn shimmer_rand(&mut self, max: i32) -> i32 {
            self.rand(max)
        }
        fn owner(&self) -> i32 {
            self.my_player()
        }
        fn npc_slots(&self) -> i32 {
            200
        }
        fn spawn_shimmered(&mut self, me: &WorldItem, item_number: i32, item_type: i32, stack: i32) {
            let c = me.center();
            self.effect(Effect::SpawnShimmered { x: c.x, y: c.y, item_number, item_type, stack });
        }
        fn shimmer_effect(&mut self, x: f32, y: f32) {
            self.effect(Effect::Presentation(Presentation::ShimmerEffect { x, y }));
        }
        fn sync(&mut self, me: &WorldItem) {
            me.sync_item(self);
        }
        fn to_air(&mut self, me: &mut WorldItem) {
            me.turn_to_air(self);
        }
        fn recipe_book(&self) -> &RecipeBook {
            &self.recipe
        }
        fn crimson(&self) -> bool {
            false
        }
        fn transform_to_item(&self, _shimmer_type: i32) -> i32 {
            self.transform_to_item
        }
        fn slime_rain(&self) -> bool {
            self.slime_rain
        }
        fn start_slime_rain(&mut self) {
            self.slime_rain = true;
        }
        fn slime_rainbow_unlocked(&self) -> bool {
            self.rainbow_unlocked
        }
        fn unlock_slime_rainbow(&mut self) {
            self.rainbow_unlocked = true;
        }
        fn shimmer_transform_to_npc(&self, _npc: i32) -> i32 {
            -1
        }
        fn npc_spawn_room(&mut self, stack: i32, _max_npcs: i32) -> i32 {
            stack
        }
        fn release_npc(&mut self, _x: i32, _y: i32, _npc_type: i32, _style: i32, _owner: i32) -> i32 {
            0
        }
        fn npc_shimmer_transparent(&mut self, _npc_index: i32) {}
        fn new_npc(&mut self, _x: i32, _y: i32, _npc_type: i32) -> i32 {
            5
        }
        fn npc_take_item_velocity(&mut self, _npc_index: i32, _velocity: Vec2) {}
        fn check_achievement_real_estate(&mut self) {}
        fn add_coin_luck(&mut self, _x: f32, _y: f32, stack: i32) {
            self.coin_luck.push(stack);
        }
        fn send_coin_message(&mut self, _x: f32, _y: f32, _stack: i32) {}
        fn notify_progression(&mut self, _id: i32) {}
    }

    fn item(env: &FakeEnv, t: i32, stack: i32) -> WorldItem {
        let mut rec = ItemRecord::new_item();
        crate::item::defaults::apply_defaults(&mut rec, t, env).unwrap();
        rec.stack = stack;
        WorldItem::new(rec, NET_SINGLE, NET_SINGLE)
    }

    #[test]
    fn a_silver_coin_becomes_its_luck_and_leaves_the_world() {
        let mut env = FakeEnv::new(NET_SINGLE);
        let mut me = item(&env, 72, 3);
        get_shimmered(&mut env, &mut me).unwrap();
        // Silver is worth 100 copper: 3 * 100 luck, then the item is gone.
        assert_eq!(env.coin_luck, vec![300]);
        assert!(!me.active());
        assert_eq!(me.shimmer_time, 0.0);
    }

    #[test]
    fn a_transforming_item_keeps_its_stack_and_shimmers() {
        let mut env = FakeEnv::new(NET_SINGLE);
        env.transform_to_item = 2;
        let mut me = item(&env, 8, 3);
        me.velocity = Vec2::new(10.0, 10.0);
        get_shimmered(&mut env, &mut me).unwrap();
        let (t, stack) = (me.inner.type_, me.inner.stack);
        assert_eq!((t, stack), (2, 3));
        assert!(me.shimmered && me.shimmer_wet && me.wet);
        assert_eq!(me.shimmer_time, 1.0);
        assert_eq!(me.velocity, Vec2::new(1.0, 1.0));
    }

    #[test]
    fn the_rainbow_slime_item_does_nothing_once_unlocked() {
        let mut env = FakeEnv::new(NET_SINGLE);
        env.rainbow_unlocked = true;
        let mut me = item(&env, 4986, 1);
        get_shimmered(&mut env, &mut me).unwrap();
        let t = me.inner.type_;
        assert_eq!(t, 4986);
        assert!(!me.shimmer_wet);
    }
}
