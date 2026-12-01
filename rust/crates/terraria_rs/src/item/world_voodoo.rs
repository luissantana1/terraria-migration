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
}
