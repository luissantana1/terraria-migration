//! ABI 34 unit 30 `equips`. **Partly ported**: `IsItemSlotUnlockedAndUsable` (admitted per entry).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_UPDATE_EQUIPS` (480): `UpdateEquips(int i)`
//! * `PLAYER_ENTRY_GRANT_PREFIX_BENEFITS` (481): `GrantPrefixBenefits(Item item)`
//! * `PLAYER_ENTRY_APPLY_EQUIP_VANITY` (482): `ApplyEquipVanity(int itemSlot, Item currentItem)`
//! * `PLAYER_ENTRY_IS_ITEM_SLOT_UNLOCKED` (483): `IsItemSlotUnlockedAndUsable(int slot) -> bool` (**ported**)
//! * `PLAYER_ENTRY_REFRESH_INFO_ACCS_FROM_ITEM_TYPE` (484): `RefreshInfoAccsFromItemType(int accType)`
//! * `PLAYER_ENTRY_REFRESH_MECHANICAL_ACCS` (485): `RefreshMechanicalAccsFromItemType(int accType)`
//! * `PLAYER_ENTRY_REFRESH_AUTO_KITING` (486): `RefreshAutoKitingFromItemTypeAndSlot(int accType, int slot)`
//! * `PLAYER_ENTRY_REFRESH_INFO_ACCS_FROM_TEAM` (487): `RefreshInfoAccsFromTeamPlayers()`
//! * `PLAYER_ENTRY_CAN_USE_STRESS_BALL` (488): `CanUseStressBall() -> bool`
//! * `PLAYER_ENTRY_SPAWN_HALLUCINATION` (489): `SpawnHallucination(Item item)`
//!
//! Source (pristine Player.cs, ~870 lines): UpdateEquips 12987-13199, UpdateEquips_CanItemGrantBenefits 12964-12985, IsItemSlotUnlockedAndUsable 12668-12693, RefreshInfoAccsFromTeamPlayers 12741-12814, RefreshInfoAccsFromItemType 12816-12892, RefreshMechanicalAccsFromItemType 12894-12936, RefreshAutoKitingFromItemTypeAndSlot 12938-12944, GrantPrefixBenefits 14052-14146, SpawnHallucination 14148-14176, DoBootsEffect 14178-14186, DoBootsEffect_PlaceFlamesOnTile 14188-14200, DoBootsEffect_PlaceFlowersOnTile 14202-14296, ApplyEquipVanity 14298-14345, DoEyebrellaRainEffect 14409-14436 (reflected CALL 576 if it stays presentation), CanUseStressBall 14447-14471.
//!
//! Ids: presentation and service `player_unit_id(30, 0..=999)` = 230000..=230999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit30Equips.cs` (`PresentationUnit30` / `ServiceUnit30`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_IS_ITEM_SLOT_UNLOCKED)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_UPDATE_EQUIPS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_GRANT_PREFIX_BENEFITS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_APPLY_EQUIP_VANITY => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_IS_ITEM_SLOT_UNLOCKED => is_item_slot_unlocked(state, host, ctx, rng),
        PLAYER_ENTRY_REFRESH_INFO_ACCS_FROM_ITEM_TYPE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_REFRESH_MECHANICAL_ACCS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_REFRESH_AUTO_KITING => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_REFRESH_INFO_ACCS_FROM_TEAM => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CAN_USE_STRESS_BALL => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_SPAWN_HALLUCINATION => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `IsItemSlotUnlockedAndUsable(int slot)` (pristine 12668). Ported (N34-001).
fn is_item_slot_unlocked(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let slot = ArgReader::args(state).int()?;
    let r = &state.record;
    let input = &state.input;
    let result = match slot {
        8 | 18 => {
            if r.extra_accessory != 0 {
                if !input.has(PLAYER_WORLD_EXPERT) { input.has(PLAYER_WORLD_GAME_MENU) } else { true }
            } else {
                false
            }
        }
        9 | 19 => {
            if !input.has(PLAYER_WORLD_MASTER) { input.has(PLAYER_WORLD_GAME_MENU) } else { true }
        }
        _ => true,
    };
    finish(state, OutWriter::done().bool(result).build()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_unlocks() {
        let run = |slot: i32, extra: u8, flags: u64| {
            let r = PlayerRecord { extra_accessory: extra, ..PlayerRecord::default() };
            let args = PlayerCommand { ints: [slot, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
            let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_IS_ITEM_SLOT_UNLOCKED, args, r, PlayerFacts::default(), PlayerWorldInput { world_flags: flags, ..PlayerWorldInput::default() });
            assert_eq!(status, 0);
            let ints = c.ints;
            ints[0]
        };
        assert_eq!((run(3, 0, 0), run(8, 0, PLAYER_WORLD_EXPERT), run(8, 1, PLAYER_WORLD_EXPERT), run(18, 1, 0), run(9, 0, 0), run(19, 0, PLAYER_WORLD_MASTER)), (1, 0, 1, 0, 0, 1));
    }
}
