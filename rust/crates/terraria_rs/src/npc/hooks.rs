//! NPC per-type behaviour hooks (platform step 0b, PLATFORM_ARCHITECTURE §10 rule 3). The AI styles have their own
//! registry (`npc::register_npc_ai_style`); the registry type is `crate::hooks`.
//!
//! | table | keyed by | dispatch point | replaces | after it |
//! |-------|----------|----------------|----------|----------|
//! | [`NPC_BUFF_HOOKS`] | `buffType[i]` | `UpdateNPC_BuffSetFlags` (update entry 33), each slot after `buffTime[i]--` | the type's flag case (and the 398 / 353 checks) | the next slot |
//! | [`NPC_DEATH_HOOKS`] | `type` | `DoDeathEvents` (update entry 112), the `switch (type)` | the type's case | the boss block |
//! | [`NPC_SPAWN_POOL`] | (a list) | `Spawner.SpawnAnNPC` (update entry 176), before vanilla's chain | the chain, when a registered entry wins the roll | DONE |
//!
//! A buff or death hook returns at most one command; the host's answer to it is not passed back (the dispatch point
//! goes on as the table says). Mod data lives in the record's `ext` slot.
//!
//! The spawn pool works like tModLoader's `NPCLoader.ChooseSpawn`: vanilla's chain has weight 1, each registered entry
//! the weight its `chance` returns for this spawn attempt (0 or less: not in the pool). One draw picks; vanilla's chain
//! runs unchanged when it wins. While no entry is registered there is no draw at all, so a run without mods keeps
//! vanilla's random stream.

use super::*;
use crate::hooks::{HookList, TypeHooks};

/// A buff's per-tick effect on an NPC: slot `slot` of `record` (its time already lowered). A command, if any, is
/// yielded before the next slot.
pub type NpcBuffHook = fn(&mut NpcRecord, usize, &NpcAiInput) -> Result<Option<NpcCommand>, i32>;
/// An NPC type's death event (`state.record` is the dying NPC; `world` is the `W_*` world bits unit 7 asked the host
/// for). A command, if any, is yielded before the boss block.
pub type NpcDeathHook = fn(&mut NpcAiState, &NpcContext, i32, &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32>;

/// One entry of the spawn pool: `npc_type` spawns at the chosen tile with weight `chance(state, ctx)` (the spawner and
/// the entry's arguments are in `state`: tile x, y, tile type, wall type in `args.ints[0..4]`).
#[derive(Clone, Copy)]
pub struct NpcSpawnEntry {
    pub npc_type: i32,
    pub chance: fn(&NpcAiState, &NpcContext) -> f32,
}

pub static NPC_BUFF_HOOKS: TypeHooks<NpcBuffHook> = TypeHooks::new();
pub static NPC_DEATH_HOOKS: TypeHooks<NpcDeathHook> = TypeHooks::new();
pub static NPC_SPAWN_POOL: HookList<NpcSpawnEntry> = HookList::new();

/// Register (or replace) the hook of NPC buff type `t`; returns the one it replaced.
pub fn register_npc_buff_hook(t: i32, hook: NpcBuffHook) -> Option<NpcBuffHook> {
    NPC_BUFF_HOOKS.register(t, hook)
}

/// Register (or replace) the death event of NPC type `t`.
pub fn register_npc_death_hook(t: i32, hook: NpcDeathHook) -> Option<NpcDeathHook> {
    NPC_DEATH_HOOKS.register(t, hook)
}

/// Add an entry to the spawn pool.
pub fn register_npc_spawn(entry: NpcSpawnEntry) {
    NPC_SPAWN_POOL.push(entry);
}

/// The phase `Spawner.SpawnAnNPC` waits at after a pool spawn (no select segment uses it).
pub const SPAWN_POOL_PHASE: u16 = 9000;

/// The pool's pick for this spawn attempt: `Some(type)` when a registered entry wins, `None` for vanilla's chain. Draws
/// once only when some entry has a positive weight.
pub fn choose_spawn(state: &NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<i32>, i32> {
    let pool: Vec<(i32, f32)> = NPC_SPAWN_POOL.snapshot().iter().map(|e| (e.npc_type, (e.chance)(state, ctx))).filter(|(_, w)| *w > 0.0).collect();
    if pool.is_empty() {
        return Ok(None);
    }
    let total = 1.0 + pool.iter().map(|(_, w)| w).sum::<f32>();
    let mut roll = rng.next_double() as f32 * total;
    if roll < 1.0 {
        return Ok(None);
    }
    roll -= 1.0;
    for (t, w) in &pool {
        if roll < *w {
            return Ok(Some(*t));
        }
        roll -= w;
    }
    Ok(pool.last().map(|(t, _)| *t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_pool_draws_nothing() {
        let state = NpcAiState::default();
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &[], npcs: &[] };
        let mut rng = UnifiedRandom::new(7);
        let mut before = rng.clone();
        assert_eq!(choose_spawn(&state, &ctx, &mut rng).unwrap(), None);
        assert_eq!(rng.next_double(), before.next_double());
    }
}
