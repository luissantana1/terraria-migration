//! ABI 33 unit 16 `melee`. **Partly ported**: the melee hit cooldown entries (`ResetMeleeHitCooldowns`,
//! `UpdateMeleeHitCooldowns`, `CanHitNPCWithMeleeHit`, `SetMeleeHitCooldown`) and `ApplyAttackCooldown()` (admitted per entry).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_GET_MELEE_HITBOX` (256): `ItemCheck_GetMeleeHitbox(Item sItem, Rectangle heldItemFrame, out bool dontAttack, out Rectangle itemRectangle)`
//! * `PLAYER_ENTRY_MELEE_HIT_NPCS` (257): `ItemCheck_MeleeHitNPCs(Item sItem, Rectangle itemRectangle, int originalDamage, float knockBack)`
//! * `PLAYER_ENTRY_MELEE_HIT_PVP` (258): `ItemCheck_MeleeHitPVP(Item sItem, Rectangle itemRectangle, int damage, float knockBack)`
//! * `PLAYER_ENTRY_PROCESS_HIT_AGAINST_NPC` (259): `ProcessHitAgainstNPC(Item sItem, Rectangle itemRectangle, int originalDamage, float knockBack, int npcIndex)`
//! * `PLAYER_ENTRY_EMIT_HAMMUSH_PROJECTILES` (260): `ItemCheck_EmitHammushProjectiles(int i, Item sItem, Rectangle itemRectangle, int damage)`
//! * `PLAYER_ENTRY_CATCH_CRITTERS` (261): `ItemCheck_CatchCritters(Item sItem, Rectangle itemRectangle)`
//! * `PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS` (262): `ResetMeleeHitCooldowns()`
//! * `PLAYER_ENTRY_UPDATE_MELEE_HIT_COOLDOWNS` (263): `UpdateMeleeHitCooldowns()`
//! * `PLAYER_ENTRY_APPLY_ATTACK_COOLDOWN` (264): `ApplyAttackCooldown()`
//! * `PLAYER_ENTRY_CAN_HIT_NPC_WITH_MELEE_HIT` (265): `CanHitNPCWithMeleeHit(int npcIndex) -> bool`
//! * `PLAYER_ENTRY_SET_MELEE_HIT_COOLDOWN` (266): `SetMeleeHitCooldown(int npcIndex, int timeInFrames)`
//! * `PLAYER_ENTRY_TAKE_DAMAGE_FROM_JELLYFISH` (267): `TakeDamageFromJellyfish(int npcIndex)`
//! * `PLAYER_ENTRY_HAS_NPC_BANNER_BUFF` (268): `HasNPCBannerBuff(int bannerType) -> bool`
//!
//! Source (pristine Player.cs, ~786 lines): ItemCheck_GetMeleeHitbox 45570-45661, ItemCheck_MeleeHitNPCs 44679-44691, ItemCheck_MeleeHitPVP 44506-44582, ProcessHitAgainstNPC 44701-44872, ApplyNPCOnHitEffects 44892-45007, Volcano_TrySpawningVolcano 44584-44593, TentacleSpike_TrySpiking 44595-44608, BloodButcherer_TryButchering 44610-44624, BatBat_TryLifeLeeching 44626-44633, HasNPCBannerBuff 44635-44638, ResetNPCSlotData 44640-44648, ResetMeleeHitCooldowns 44650-44656, UpdateMeleeHitCooldowns 44658-44667, CanHitNPCWithMeleeHit 44669-44672, SetMeleeHitCooldown 44674-44677, TakeDamageFromJellyfish 44693-44699, GetNanoFlaskDamageBoost 44874-44877, ApplyAttackCooldown 44879-44882, ApplyAttackCooldown 44884-44890, ItemCheck_EmitHammushProjectiles 45009-45076, ItemCheck_GetTileCutIgnoreList 45078-45087, GetTileCutIgnorance 45089-45101, ItemCheck_CutTiles 45103-45167, ItemCheck_CatchCritters 45169-45202, GetPointOnSwungItemPath 45204-45214, CanHit 42944-42951.
//!
//! Ids: presentation and service `player_unit_id(16, 0..=999)` = 216000..=216999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit16Melee.cs` (`PresentationUnit16` / `ServiceUnit16`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED
        || matches!(entry, PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS | PLAYER_ENTRY_UPDATE_MELEE_HIT_COOLDOWNS | PLAYER_ENTRY_APPLY_ATTACK_COOLDOWN | PLAYER_ENTRY_CAN_HIT_NPC_WITH_MELEE_HIT | PLAYER_ENTRY_SET_MELEE_HIT_COOLDOWN)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (host, ctx, rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_GET_MELEE_HITBOX => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_MELEE_HIT_NPCS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_MELEE_HIT_PVP => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PROCESS_HIT_AGAINST_NPC => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_EMIT_HAMMUSH_PROJECTILES => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CATCH_CRITTERS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS => melee_hit_cooldowns(state, false),
        PLAYER_ENTRY_UPDATE_MELEE_HIT_COOLDOWNS => melee_hit_cooldowns(state, true),
        PLAYER_ENTRY_APPLY_ATTACK_COOLDOWN => apply_attack_cooldown(state),
        PLAYER_ENTRY_CAN_HIT_NPC_WITH_MELEE_HIT => can_hit_npc_with_melee_hit(state),
        PLAYER_ENTRY_SET_MELEE_HIT_COOLDOWN => set_melee_hit_cooldown(state),
        PLAYER_ENTRY_TAKE_DAMAGE_FROM_JELLYFISH => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_HAS_NPC_BANNER_BUFF => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `ResetMeleeHitCooldowns()` (pristine 44650, `update` false) and `UpdateMeleeHitCooldowns()` (44658, `update` true):
/// both only for the local player.
fn melee_hit_cooldowns(state: &mut PlayerState, update: bool) -> Result<PlayerCommand, i32> {
    if state.input.my_player == state.record.who_am_i {
        let mut cooldowns = state.record.melee_npc_hit_cooldown;
        for c in cooldowns.iter_mut() {
            *c = if update { c.wrapping_sub(1) } else { 0 };
        }
        state.record.melee_npc_hit_cooldown = cooldowns;
    }
    finish(state, done())
}

/// `ApplyAttackCooldown()` (pristine 44879): `Math.Max(1, (int)((double)itemAnimationMax * 0.33))`.
fn apply_attack_cooldown(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    state.record.attack_cd = std::cmp::max(1, (state.record.item_animation_max as f64 * 0.33) as i32);
    finish(state, done())
}

/// `meleeNPCHitCooldown[npcIndex]`, or the error that makes the host run the managed body (which throws the same
/// IndexOutOfRangeException pristine would).
fn cooldown_slot(npc: i32) -> Result<usize, i32> {
    usize::try_from(npc).ok().filter(|&i| i < 200).ok_or(PLAYER_ERR_BAD_ARGUMENT)
}

/// `CanHitNPCWithMeleeHit(int npcIndex)` (pristine 44669).
fn can_hit_npc_with_melee_hit(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let i = cooldown_slot(ArgReader::args(state).int()?)?;
    let ok = { state.record.melee_npc_hit_cooldown }[i] <= 0;
    let c = OutWriter::done().bool(ok).build()?;
    finish(state, c)
}

/// `SetMeleeHitCooldown(int npcIndex, int timeInFrames)` (pristine 44674).
fn set_melee_hit_cooldown(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let i = cooldown_slot(a.int()?)?;
    let frames = a.int()?;
    let mut cooldowns = state.record.melee_npc_hit_cooldown;
    cooldowns[i] = frames;
    state.record.melee_npc_hit_cooldown = cooldowns;
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, run_item_entry};

    #[test]
    fn melee_cooldowns_follow_pristine() {
        let mut items = item_table();
        let input = PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() };
        let mut record = PlayerRecord { item_animation_max: 20, ..PlayerRecord::default() };
        let mut cd = record.melee_npc_hit_cooldown;
        cd[5] = 3;
        record.melee_npc_hit_cooldown = cd;
        let facts = PlayerFacts::default();
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_UPDATE_MELEE_HIT_COOLDOWNS, PlayerCommand::default(), record, facts, input, &mut items);
        assert_eq!(({ state.record.melee_npc_hit_cooldown }[5], { state.record.melee_npc_hit_cooldown }[6]), (2, -1));
        let remote = PlayerWorldInput { my_player: 255, ..input };
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS, PlayerCommand::default(), record, facts, remote, &mut items);
        assert_eq!({ state.record.melee_npc_hit_cooldown }[5], 3, "a remote player keeps its cooldowns");
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_RESET_MELEE_HIT_COOLDOWNS, PlayerCommand::default(), record, facts, input, &mut items);
        assert_eq!({ state.record.melee_npc_hit_cooldown }[5], 0);
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_APPLY_ATTACK_COOLDOWN, PlayerCommand::default(), record, facts, input, &mut items);
        assert_eq!({ state.record.attack_cd }, 6);
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_CAN_HIT_NPC_WITH_MELEE_HIT, OutWriter::done().int(5).build().unwrap(), record, facts, input, &mut items);
        assert_eq!({ c.ints }[0], 0);
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_SET_MELEE_HIT_COOLDOWN, OutWriter::done().int(7).int(12).build().unwrap(), record, facts, input, &mut items);
        assert_eq!({ state.record.melee_npc_hit_cooldown }[7], 12);
        let (status, _, _) = run_item_entry(PLAYER_ENTRY_CAN_HIT_NPC_WITH_MELEE_HIT, OutWriter::done().int(200).build().unwrap(), record, facts, input, &mut items);
        assert_eq!(status, PLAYER_ERR_BAD_ARGUMENT);
    }
}
