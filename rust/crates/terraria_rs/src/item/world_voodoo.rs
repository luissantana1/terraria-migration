//! `WorldItem.VoodooDollLavaDeath()` (plans/59 ABI 38; pristine `WorldItem.cs` 706-761). A voodoo doll in lava strikes
//! every Bunny (NPC type 22) and, with the rest of its stack, random town NPCs. The NPC state and the
//! strikes are `NpcStrikeEnv` hooks: `StrikeNPCNoInteraction`, the bestiary kill credit and `NPC.SpawnWOF` are NPC
//! module services.

use super::world::{WorldEnv, WorldError, WorldItem};
use super::world_owner::find_owner;
use super::world::NET_CLIENT;

/// The NPC view and the strikes the voodoo doll uses (`Main.npc[i]` and its methods).
pub trait NpcStrikeEnv {
    /// `Main.maxNPCs`.
    fn max_npcs(&self) -> i32;
    /// `Main.npc[i].active`, `.type`, `.direction`, `.isLikeATownNPC`.
    fn npc_active(&self, index: i32) -> bool;
    fn npc_type(&self, index: i32) -> i32;
    fn npc_direction(&self, index: i32) -> i32;
    fn npc_is_town_like(&self, index: i32) -> bool;
    /// `Main.npc[i].IsNPCValidForBestiaryKillCredit()`.
    fn npc_valid_for_kill_credit(&self, index: i32) -> bool;
    /// `Main.BestiaryTracker.Kills.RegisterKill(Main.npc[i])`.
    fn register_kill(&mut self, index: i32);
    /// `Main.npc[i].StrikeNPCNoInteraction(damage, knockback, hitDirection)`.
    fn strike_npc_no_interaction(&mut self, index: i32, damage: i32, knockback: f32, hit_direction: i32);
    /// `NPC.SpawnWOF(position)`.
    fn spawn_wof(&mut self, x: f32, y: f32);
}

/// NPC slots the voodoo candidate set holds: the vanilla `Main.maxNPCs` (200) rounded up to whole words. A host with more
/// NPC slots than this is refused by the pump.
pub const VOODOO_NPC_WORDS: usize = 7;
pub const VOODOO_NPC_SLOTS: usize = VOODOO_NPC_WORDS * 32;

/// Adds NPC slot `i` to the set.
pub fn set_npc_bit(set: &mut [u32; VOODOO_NPC_WORDS], i: usize) {
    set[i / 32] |= 1 << (i % 32);
}

/// The number of NPC slots in the set (`list.Count` of the direct run).
pub fn npc_bit_count(set: &[u32; VOODOO_NPC_WORDS]) -> i32 {
    set.iter().map(|w| w.count_ones()).sum::<u32>() as i32
}

/// Removes and returns the `k`-th slot of the set in ascending order (`list.remove(k)` of the direct run), or `None`
/// when `k` is out of range.
pub fn take_npc_nth(set: &mut [u32; VOODOO_NPC_WORDS], k: i32) -> Option<usize> {
    let mut k = u32::try_from(k).ok()?;
    for (w, word) in set.iter_mut().enumerate() {
        let c = word.count_ones();
        if k < c {
            let mut bits = *word;
            for _ in 0..k {
                bits &= bits - 1;
            }
            let b = bits.trailing_zeros();
            *word &= !(1 << b);
            return Some(w * 32 + b as usize);
        }
        k -= c;
    }
    None
}

/// `WorldItem.VoodooDollLavaDeath()`.
pub fn voodoo_doll_lava_death<E: WorldEnv>(env: &mut E, me: &mut WorldItem) -> Result<(), WorldError> {
    if env.net_mode() == NET_CLIENT {
        return find_owner(env, me, true);
    }
    let mut num = me.inner.stack;
    me.turn_to_air_and_sync(env);
    let mut flag = false;
    for i in 0..env.max_npcs() {
        if env.npc_active(i) && env.npc_type(i) == 22 {
            // `num2 = -direction`, and the strike passes `-num2`, which is the direction again.
            let hit_direction = env.npc_direction(i);
            if env.npc_valid_for_kill_credit(i) {
                env.register_kill(i);
            }
            env.strike_npc_no_interaction(i, 9999, 10.0, hit_direction);
            num -= 1;
            flag = true;
            let p = me.position;
            env.spawn_wof(p.x, p.y);
        }
    }
    if !flag {
        return Ok(());
    }
    let mut list: Vec<i32> = Vec::new();
    for j in 0..env.max_npcs() {
        if num <= 0 {
            break;
        }
        if env.npc_active(j) && env.npc_is_town_like(j) {
            list.push(j);
        }
    }
    while num > 0 && !list.is_empty() {
        let index = env.rand(list.len() as i32) as usize;
        let npc = list.remove(index);
        let hit_direction = env.npc_direction(npc);
        if env.npc_valid_for_kill_credit(npc) {
            env.register_kill(npc);
        }
        env.strike_npc_no_interaction(npc, 9999, 10.0, hit_direction);
        num -= 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::world::tests::{FakeEnv, FakeNpc};
    use crate::item::world::NET_SINGLE;
    use crate::item_record::ItemRecord;

    fn doll(stack: i32) -> WorldItem {
        let mut rec = ItemRecord::new_item();
        rec.type_ = 267;
        rec.stack = stack;
        WorldItem::new(rec, 0, NET_SINGLE)
    }

    fn npc(npc_type: i32, town: bool) -> FakeNpc {
        FakeNpc { active: true, npc_type, direction: 1, town, struck: false, hit_direction: 0 }
    }

    #[test]
    fn a_bunny_takes_the_doll_and_a_wall_of_flesh_appears() {
        let mut env = FakeEnv::new(NET_SINGLE);
        env.npcs = vec![npc(22, false)];
        let mut me = doll(1);
        voodoo_doll_lava_death(&mut env, &mut me).unwrap();
        assert!(env.npcs[0].struck);
        assert_eq!(env.npcs[0].hit_direction, 1);
        assert_eq!(env.wof.len(), 1);
        assert!(!me.active());
    }

    #[test]
    fn the_rest_of_the_stack_strikes_town_npcs_only() {
        let mut env = FakeEnv::new(NET_SINGLE);
        env.npcs = vec![npc(22, false), npc(1, true), npc(2, true), FakeNpc { active: false, ..npc(3, true) }];
        let mut me = doll(3);
        voodoo_doll_lava_death(&mut env, &mut me).unwrap();
        // Stack 3: one bunny, then two town NPCs (the inactive one is never chosen).
        assert!(env.npcs[0].struck);
        assert!(env.npcs[1].struck && env.npcs[2].struck);
        assert!(!env.npcs[3].struck);
    }

    #[test]
    fn one_town_npc_is_struck_when_the_stack_has_one_left() {
        let mut env = FakeEnv::new(NET_SINGLE);
        env.npcs = vec![npc(22, false), npc(1, true), npc(2, true)];
        let mut me = doll(2);
        voodoo_doll_lava_death(&mut env, &mut me).unwrap();
        let struck_town = env.npcs[1..].iter().filter(|n| n.struck).count();
        assert_eq!(struck_town, 1);
    }

    #[test]
    fn without_a_bunny_nothing_is_struck() {
        let mut env = FakeEnv::new(NET_SINGLE);
        env.npcs = vec![npc(1, true)];
        let mut me = doll(1);
        voodoo_doll_lava_death(&mut env, &mut me).unwrap();
        assert!(!env.npcs[0].struck);
        assert!(env.wof.is_empty());
        assert!(!me.active());
    }

    #[test]
    fn the_bitset_picks_in_the_same_order_as_the_direct_list() {
        // Scattered slots across all words, including the last word's top bit: the k-th pick equals `list.remove(k)`.
        let slots = [0usize, 1, 31, 32, 63, 64, 100, 127, 128, 150, 199, 223];
        let mut set = [0u32; VOODOO_NPC_WORDS];
        for &s in &slots {
            set_npc_bit(&mut set, s);
        }
        let mut list: Vec<usize> = slots.to_vec();
        assert_eq!(npc_bit_count(&set), list.len() as i32);
        let mut k = 0;
        while !list.is_empty() {
            let index = (k * 5 + 3) % list.len();
            let want = list.remove(index);
            assert_eq!(take_npc_nth(&mut set, index as i32), Some(want));
            assert_eq!(npc_bit_count(&set), list.len() as i32);
            k += 1;
        }
        assert_eq!(set, [0u32; VOODOO_NPC_WORDS]);
        assert_eq!(take_npc_nth(&mut set, 0), None);
        assert_eq!(take_npc_nth(&mut set, -1), None);
    }
}
