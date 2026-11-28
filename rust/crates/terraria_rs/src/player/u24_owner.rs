//! ABI 33 unit 24 `owner`. **Stub** (not ported).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_OWNER_ONLY_CODE` (384): `ItemCheck_OwnerOnlyCode(ref ItemCheckContext context, Item sItem, int weaponDamage, Rectangle heldItemFrame)`
//! * `PLAYER_ENTRY_APPLY_PET_BUFFS` (385): `ItemCheck_ApplyPetBuffs(Item sItem)`
//! * `PLAYER_ENTRY_FREE_UP_PETS_AND_MINIONS` (386): `FreeUpPetsAndMinions(Item sItem)`
//! * `PLAYER_ENTRY_USE_BOSS_SPAWNERS` (387): `ItemCheck_UseBossSpawners(int onWhichPlayer, Item sItem)`
//! * `PLAYER_ENTRY_USE_EVENT_ITEMS` (388): `ItemCheck_UseEventItems(Item sItem)`
//!
//! Source (pristine Player.cs, ~1191 lines): ItemCheck_OwnerOnlyCode 43871-44139, ItemCheck_UseBossSpawners 44179-44347, ItemCheck_UseEventItems 44349-44483, ItemCheck_UseDemonHeart 45663-45671, ItemCheck_UseMinecartPowerUp 45673-45685, ItemCheck_UseArtisanLoaf 45687-45695, ItemCheck_UseTorchGodsFavor 45697-45714, ItemCheck_UseManaCrystal 45745-45759, ItemCheck_UseLifeFruit 45761-45775, ItemCheck_UseLifeCrystal 45777-45791, ItemCheck_UseCombatBook 45793-45821, ItemCheck_UsePetLicenses 45823-45837, ItemCheck_UsePeddlersSatchel 45839-45854, ItemCheck_UseShimmerPermanentItems 45856-45894, ItemCheck_UsePlayerSoundOverrideAccessory 45896-45907, LicenseOrExchangePet 45909-45916, FreeUpPetsAndMinions 52421-52571, ItemCheck_ApplyPetBuffs 53820-54073.
//!
//! Ids: presentation and service `player_unit_id(24, 0..=999)` = 224000..=224999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit24Owner.cs` (`PresentationUnit24` / `ServiceUnit24`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    let _ = entry;
    ADMITTED
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (host, ctx, rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_OWNER_ONLY_CODE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_APPLY_PET_BUFFS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_FREE_UP_PETS_AND_MINIONS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_USE_BOSS_SPAWNERS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_USE_EVENT_ITEMS => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}
