//! The local player's commands from the client to the game ([`PlayerLocalInput`]: up to four [`PlayerLocalCommand`] a tick) and the words they
//! carry (one module per kind of click), with the mount, minecart, set bonus and currency tables the client asks.

use crate::npc::NpcCommand;

/// ABI 34 gate I5b: the set-bonus table (generated from the pristine `ArmorSetBonuses.Initialize`).
pub mod set_table;

/// The command struct is the NPC module's (`kind`, `ints[8]`, `floats[8]`); the kinds keep their NPC numbers.
pub(crate) type PlayerCommand = NpcCommand;

// Status codes (0 = ok), the NPC module's numbers.
pub(crate) const PLAYER_ERR_BAD_ARGUMENT: i32 = -1;

use crate::npc::NPC_CMD_DONE as PLAYER_CMD_DONE;

/// `ArmorSetBonuses.Benefits` methods, in the order the host's table uses (`PlayerBridge.ArmorSetBenefitNames`): the
/// answer of [`PLAYER_SERVICE_ARMOR_SET_BONUS`] indexes this list. Unit 34 runs the named effect natively.
pub const ARMOR_SET_BENEFITS: &[&str] = &[
    "Tiki", "Spooky", "Bee", "Spider", "Solar", "Vortex", "Nebula", "Stardust", "Forbidden", "SquireTier2",
    "ApprenticeTier2", "HuntressTier2", "MonkTier2", "SquireTier3", "ApprenticeTier3", "HuntressTier3", "MonkTier3",
    "ObsidianOutlaw", "ChlorophyteMelee", "ChlorophyteSummon", "Chlorophyte", "Angler", "Cactus", "Turtle",
    "CobaltCaster", "CobaltMelee", "CobaltRanged", "MythrilCaster", "MythrilMelee", "MythrilRanged",
    "AdamantiteCaster", "AdamantiteMelee", "AdamantiteRanged", "Palladium", "Orichalcum", "Titanium",
    "HallowedSummoner", "Hallowed", "CrystalAssassin", "Crimson", "SpectreHealing", "SpectreDamage", "Meteor",
    "Frost", "Jungle", "Molten", "Snow", "Mining", "Wizard", "MagicHat", "ShadowScale", "BeetleDefense",
    "BeetleDamage", "Gladiator", "Ninja", "Fossil", "Necro", "Pumpkin", "Platinum", "MetalTier2", "MetalTier1",
    "Shroomite", "Wood", "AshWood",
];

/// Kind J `SHOP_BUY` (plan 70 8d5c-2, decision 66): the NPC shop's buy click [`PLAYER_ENTRY_SHOP_BUY`].
pub const PLAYER_ENTRY_SHOP_BUY: i32 = 904;

/// Plan 70 8d3d (decision 54): the effect kind of a coin-state reset, queued as an effect beside the CALL above (the CALL
/// stays: the host runs the reset from it). Not a CALL and not a command the host executes: `PlayerBridge.PlayEffect`
/// returns at once for it (csharp/common/PortDiag/SimEffectsBridges.cs). Its ints are the CALL's args: `[slot, context,
/// item type, stack]`, the arguments of `CoinSlot.ForceSlotState`. 24 is past every command kind (`NPC_CMD_WALK_FALLBACK`
/// is 23), so no other effect of the player source has it.
pub const PLAYER_FX_COIN_STATE: u16 = 24;
/// Plan 70 8d5e (decision 69, glow effect kind): `ItemSlot.SetGlow(slot, value, chest)`, queued as an effect beside the host CALL
/// `SLOT_FX_SET_GLOW` (op 10), which stays (the host runs the glow from it). Operands: `ints[0]` slot, `ints[1]` chest flag (0 or 1),
/// `floats[0]` the glow value (vanilla's hue, `num4`); the other ints and floats are 0. `PlayerBridge.PlayEffect` ignores it. 25 is
/// the next kind after `PLAYER_FX_COIN_STATE` (no command kind of any module is 24 or above).
pub const PLAYER_FX_SET_GLOW: u16 = 25;
/// Plan 70 8d5g (decision 71): the glow-clear flag of kind 25, `ints[2]` bit 0 = `ItemSlot.forceClearGlowsOnChest = true` (`Player.cs`
/// 29020, `ChestChangeEvents`). A flag row has `ints[0]` = -1 (no slot), `ints[1]` = 1 (chest) and `ints[2]` = this flag; its
/// `floats` are 0. A row with `ints[2]` = 0 is a plain `SetGlow` row (as in 8d5e).
pub const PLAYER_FX_SET_GLOW_CLEAR_CHEST: i32 = 1;

/// Command kinds of [`PlayerLocalCommand`] (plan 70, 8d1a3, decision 29). Only the toggle is implemented; unknown kinds are
/// ignored by the module.
pub const PLAYER_LOCAL_CMD_NONE: u16 = 0;
/// Flips `hbLocked` once this tick (the same effect as `requests` bit 14, [`crate::sim::input::REQ_HOTBAR_LOCK_TOGGLE`]).
pub const PLAYER_LOCAL_CMD_TOGGLE_HB_LOCK: u16 = 1;
/// Kind C `SLOT_RIGHT` (plan 70 8d2a-4a, decision 33): `ItemSlot.RightClick` on the owner's inventory
///. `ints`: context, slot, and the packed word of [`u56_slot::pack_right_word`] (flags, the
/// client-kept clocks `stackSplit`, `stackDelay` and `superFastStack`).
pub const PLAYER_LOCAL_CMD_SLOT_RIGHT: u16 = 4;
/// Kind B `SLOT_LEFT` (plan 70 8d2a-4b, decision 33): `ItemSlot.LeftClick` on the owner's inventory
///. `ints`: context, slot, the `u56_slot::SLOT_L_FLAG_*` bits (the shift and control bits are decision 36's).
pub const PLAYER_LOCAL_CMD_SLOT_LEFT: u16 = 3;
/// Kind D `SLOT_ALT` (plan 70 8d2b, decision 33): the alternate click's trash action (`ItemSlot.OverrideLeftClick` case 6) on
/// the owner's inventory. `ints`: context, slot, and the packed word of
/// [`u56_slot::pack_alt_word`] (the cursor override that the client's choice made, and the `SLOT_ALT_FLAG_*` bits).
pub const PLAYER_LOCAL_CMD_SLOT_ALT: u16 = 5;
/// Kind A `SLOT_TOGGLE` (plan 70 8d2b, decision 33): the favourite toggle of `ItemSlot.OverrideLeftClick` (cursor 3) on the owner's
/// inventory. `ints`: context, slot, the `u56_slot::SLOT_T_FLAG_*` bits.
pub const PLAYER_LOCAL_CMD_SLOT_TOGGLE: u16 = 2;
/// Kind E `EQUIP_SWAP` (plan 70 8d2c, decision 33): the equipment branches of `ItemSlot.RightClick` on the owner's inventory,
/// context 0. `ints`: context, slot, the `u56_slot::SLOT_E_FLAG_*` bits.
pub const PLAYER_LOCAL_CMD_SLOT_EQUIP: u16 = 6;
/// Kind F `HIDE_TOGGLE` (plan 70 8d2d, decision 33): the hide-icon click of the equipment pages
///. `ints`: toggle (`u56_slot::SLOT_H_TOGGLE_*`), slot, the `u56_slot::SLOT_H_FLAG_*` bits.
pub const PLAYER_LOCAL_CMD_SLOT_HIDE: u16 = 7;
/// Kind G `CHEST_BUTTON` (plan 70 8d2e E-a, decision 43): one of the open container's panel buttons
///. `ints[0]` the button id (`u56_slot::CHEST_BUTTON_*`: 0 loot all, 1 deposit all, 2 quick stack,
/// 3 restock, 4 sort), `ints[1]` and `ints[2]` reserved (0). Wire format fixed in plan 70 8d2e E-a.
pub const PLAYER_LOCAL_CMD_CHEST_BUTTON: u16 = 8;
/// Kind I `INV_SORT` (plan 70 8d4b, decision 58): the inventory sort button. `ints[0]` the
/// flags (only `u56_slot::SLOT_FLAG_PENDING_ACTIONS` may be set: the pending inventory actions of `LocalPlayerHasPendingInventoryActions`),
/// `ints[1]` and `ints[2]` reserved (0). Wire format fixed in plan 70 8d4b. No input bit; the client sender does not exist yet (Q5).
pub const PLAYER_LOCAL_CMD_INV_SORT: u16 = 9;
/// Kind J `SHOP_BUY` (plan 70 8d5c-2, decision 66): the shop buy click (`ItemSlot.HandleShopSlot` on context 15)
/// [`PLAYER_ENTRY_SHOP_BUY`]. `ints[0]` the shop slot (0..=39), `ints[1]` the button (0 left, 1 right), `ints[2]` the client
/// facts: bits 0..8 `Main.stackSplit`, bits 8..16 `Main.superFastStack`, bit 16 `Main.cursorOverride == 2`; bits 17..32 reserved (0).
/// No input bit, no snapshot field: the shop rows are the open shop's (chest_store shop rows, pushed with the snapshot).
pub const PLAYER_LOCAL_CMD_SHOP_BUY: u16 = 10;
/// Kind K `CRAFT` (plan 70 8d6c, decision 85): the craft click. `ints[0]` the recipe index,
/// `ints[1]` the button (0 left, 1 right), `ints[2]` the facts word of `player/craft_cmd.rs` (`CraftWord`). No input bit.
pub const PLAYER_LOCAL_CMD_CRAFT: u16 = 11;
/// Kind L `REFORGE` (plan 70 8d6d, decisions 85-87 and 89; PENDING the user's confirmation of decision 89): the reforge click, run as
/// entry. `ints[0]` the price's low 32 bits, `ints[1]` its high 32 bits (the price is `i64`, never
/// negative), `ints[2]` the facts word of `player/reforge_cmd.rs` (`ReforgeWord`: bit 0 the reforge menu is open, bit 1
/// `reforgeCooldown <= 0`, bit 2 pending inventory actions). No input bit.
pub const PLAYER_LOCAL_CMD_REFORGE: u16 = 12;
/// Kind M `RESPAWN_SKIP` (plan 70 8e1 follow-up C, decision 95): the death screen's jump click (`Main.DrawInterface_35_YouDied`), run as
/// entry. `ints[0]` the facts word of `player/respawn_skip_cmd.rs` (`SkipWord`: bit 0 `AllowsRespawnTimerSkip()`,
/// bit 1 the jump edge), `ints[1]` and `ints[2]` reserved (0). No input bit.
pub const PLAYER_LOCAL_CMD_RESPAWN_SKIP: u16 = 13;
/// Kind N `NPC_TALK` (plan 70 8e1 follow-up C, decision 95): the town NPC chat click.
/// `ints[0]` the NPC slot, `ints[1]` the facts word of `player/npc_talk_cmd.rs` (`TalkWord`), `ints[2]` reserved (0). No input bit.
pub const PLAYER_LOCAL_CMD_NPC_TALK: u16 = 14;
/// Kind O `ELDER_SLIME_FREE` (plan 70 8e1 follow-up C, decision 95): the elder slime's click.
/// `ints[0]` the NPC slot, `ints[1]` the facts word of `player/elder_slime_free_cmd.rs` (`FreeWord`), `ints[2]` reserved (0). No input bit.
pub const PLAYER_LOCAL_CMD_ELDER_SLIME_FREE: u16 = 15;
/// Kind P `HAIR_CHANGE` (plan 70 8e3, decision 108). `ints[0]` the hair style (0..228),
/// `ints[1]` the colour as 0xRRGGBB (alpha 255, as `hslToRgb`), `ints[2]` the facts word of `player/hair_cmd.rs` (`HairWord`). No input bit.
pub const PLAYER_LOCAL_CMD_HAIR_CHANGE: u16 = 16;
/// Kind Q `HAIR_BUY` (plan 70 8e3, decision 108). `ints[0]` the hair style, `ints[1]` the colour
/// (bits 0..24) with the facts word in bits 24..31 (`player/hair_cmd.rs`), `ints[2]` the price in coins (> 0, trusted: decision 91).
/// No input bit.
pub const PLAYER_LOCAL_CMD_HAIR_BUY: u16 = 17;
/// Kind R `DRESSER_APPEARANCE` (plan 70 8e3, decision 108). `ints[0]` the selector (1 save, 2 cancel,
/// 3 voice sample), `ints[1]` the sample's voice variant (0..=3, else 0), `ints[2]` the facts word of `player/dresser_cmd.rs`. No input bit.
pub const PLAYER_LOCAL_CMD_DRESSER_APPEARANCE: u16 = 18;
/// Kind 19 `PYLON_TELEPORT` (plan 70 8f v58, decision 118). `ints[0]` the index into the v58
/// pylon list, `ints[1]` the facts word of `player/pylon_cmd.rs` (`PylonWord`), `ints[2]` reserved (0). No input bit.
pub const PLAYER_LOCAL_CMD_PYLON_TELEPORT: u16 = 19;
/// Kind 20 `EMOTE_PICK` (plan 70 8g, decision 129). `ints[0]` the emote id (0..151), `ints[1]` the
/// facts word of `player/emote_cmd.rs` (`EmoteWord`: window, click, 27 unlock flags), `ints[2]` reserved (0). No input bit.
pub const PLAYER_LOCAL_CMD_EMOTE_PICK: u16 = 20;
/// Kind 21 `SET_POWER` (plan 70 8g, decision 129). `ints[0]` the power id (0..15), `ints[1]` the value
/// (toggle 0/1, button 1, slider `f32` bits), `ints[2]` the facts word of `player/power_cmd.rs` (`PowerWord`). No input bit.
pub const PLAYER_LOCAL_CMD_SET_POWER: u16 = 21;
/// Kind 22 `SACRIFICE` (plan 70 8g, 2026-12-16). `ints[0]` the item type, `ints[1]` the count to
/// sacrifice, `ints[2]` the facts word of `player/sacrifice_cmd.rs` (`SacrificeWord`). No input bit.
pub const PLAYER_LOCAL_CMD_SACRIFICE: u16 = 22;
/// Kind 23 `CLEAR_NEW_AND_SHINY` (plan 71 9e follow-up, 2026-12-17; chests and banks 2026-12-18).
/// `ints[0]` the context (0 or 2: slot 0..=57; 3 chest, 4 bank, 32 void vault: slot 0..=39), `ints[1]` the slot, `ints[2]` the facts word of `player/clear_new_cmd.rs` (`ClearWord`: bit 0 pending). No input bit.
pub const PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY: u16 = 23;
/// Kind 24 `HOTBAR_SELECT` (plan 72 10a.6, 2026-12-18). `ints[0]` the hotbar slot (0..=9), `ints[1]`
/// reserved (0), `ints[2]` the facts word of `player/hotbar_cmd.rs` (`HotbarWord`: bit 0 `hbLocked`). No input bit.
pub const PLAYER_LOCAL_CMD_HOTBAR_SELECT: u16 = 24;
/// Kind 25 `CLAIM_BANNER` (plan 72 10a.6, user decisions 2026-12-18). `ints[0]` the banner
/// (0..=292), `ints[1]` the amount (1..=65535), `ints[2]` the facts word of `player/claim_banner_cmd.rs` (`ClaimWord`: bit 0 `clear_new`).
/// No input bit.
pub const PLAYER_LOCAL_CMD_CLAIM_BANNER: u16 = 25;
/// Kind 26 `QUICK_STACK` (plan 72 10a.6 follow-up, user decision 2, 2026-12-18). `ints` are
/// all reserved (0); the stack's mode is read from the managed settings. No input bit.
pub const PLAYER_LOCAL_CMD_QUICK_STACK: u16 = 26;
/// Kind 27 `NPC_INTERACT` (plan 72 10a.7 item 4, decision 8e3e). `ints[0]` the registry
/// index of the chosen `NPCInteraction` (the choice's `kind`), `ints[1]` and `ints[2]` reserved (0). No input bit.
pub const PLAYER_LOCAL_CMD_NPC_INTERACT: u16 = 27;
/// Kind 28 `HOUSE_EVICT` (plan 72 10b-12c, user decision 2026-12-23): the right click on a house banner, `WorldGen.kickOut(ints[0])`. Run by the
/// linked host itself (`LinkedLocal.ApplyHousing`); no entry.
pub const PLAYER_LOCAL_CMD_HOUSE_EVICT: u16 = 28;
/// Kind 29 `HOUSE_ASSIGN` (as kind 28): a click with an NPC on the cursor, tile `ints[0]`, `ints[1]`, NPC slot `ints[2]` (-1: the housing query).
pub const PLAYER_LOCAL_CMD_HOUSE_ASSIGN: u16 = 29;
/// Kind 32 `CRAFTING_WINDOW`: `ints[0]` 0, the crafting window opened (`NewCraftingUI.Open`: a shop and who is talked to close); 1, the crafting
/// grid was closed at its station (`CraftingUI.OpenCloseFilter`: the inventory closes too).
pub const PLAYER_LOCAL_CMD_CRAFTING_WINDOW: u16 = 32;
/// Kind 33 `SUMMON` (approved by the user, 2026-12-30): the summon buttons of Journey worlds (`trs_game::quality::summon`): `ints[0]` the net id, `ints[1]` 1 for an enemy.
pub const PLAYER_LOCAL_CMD_SUMMON: u16 = 33;
/// Kind 34 `BAG_SIDE` (asked for by the user, 2026-12-30): the item in the slot `ints[0]` of the bag goes from the hotbar to the rows under it, or from there to the
/// hotbar (`trs_game::quality::other_side`).
pub const PLAYER_LOCAL_CMD_BAG_SIDE: u16 = 34;
/// Kind 35 `EXCHANGE` (asked for by the user, 2026-12-30): what is in the slot `ints[1]` of the context `ints[0]` and in another slot, `ints[2]` (its context above the low
/// 16 bits), change places (`trs_game::quality::exchange`).
pub const PLAYER_LOCAL_CMD_EXCHANGE: u16 = 35;
/// Kind 36 `DEAL` (asked for by the user, 2026-12-30): with a shop open, the slot `ints[1]` of the context `ints[0]`: of the shop (15), so many (`ints[2]`, 1 to 10) of
/// it are bought into the bag; of the bag (0 to 2), its stack is sold.
pub const PLAYER_LOCAL_CMD_DEAL: u16 = 36;
/// Kind 37 `USE_SLOT` (asked for by the user, 2026-12-30): the item in the slot `ints[1]` of the context `ints[0]` is put on, opened, or used once from where it lies
/// (`trs_game::quality::use_from`).
pub const PLAYER_LOCAL_CMD_USE_SLOT: u16 = 37;
/// Kind 38 `TURN_ROWS` (asked for by the user, 2026-12-30): the hotbar and the first row of the bag under it change places, with the bag open or closed
/// (`trs_game::quality::turn_rows`).
pub const PLAYER_LOCAL_CMD_TURN_ROWS: u16 = 38;
/// Kind 39 `MAKE` (asked for by the user, 2026-12-30): the recipe `ints[0]` is made up to `ints[1]` times (1 to 10) straight into the bag, `ints[2]` 1 also from what
/// lies in the chests nearby (`trs_game::quality::make`).
pub const PLAYER_LOCAL_CMD_MAKE: u16 = 39;
/// Kind 40 `LOCK_ON` (asked for by the user, 2026-12-30): `ints[0]` 1: the client is told of the enemies it can lock on to with every tick (kind 0x98); 0: no longer.
pub const PLAYER_LOCAL_CMD_LOCK_ON: u16 = 40;
/// Kind 41 `BUFF_REMOVE` (`Main.TryRemovingBuff`, the right click on its icon): the effect of the kind `ints[0]` ends, unless it is a harmful one
/// (`trs_game::quality::remove_buff`).
pub const PLAYER_LOCAL_CMD_BUFF_REMOVE: u16 = 41;
/// Command slots in [`PlayerLocalInput`].
pub const PLAYER_LOCAL_COMMAND_SLOTS: usize = 4;

/// One command record of the local player's channel: `kind` (`PLAYER_LOCAL_CMD_*`) and three int arguments. 16 bytes.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerLocalCommand {
    pub kind: u16,
    pub reserved: u16,
    pub ints: [i32; 3],
}

/// The local player's input channel (plan 70, 8d1a3, decision 29), packed each tick by the host from the words that
/// `SimInput.Capture` records for the local player, with up to four command records. 80 bytes, 8-byte aligned. The module
/// applies it only to the player whose `who_am_i` is `player`.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerLocalInput {
    /// `whoAmI` of the owning client's player (`Main.myPlayer`).
    pub player: i32,
    /// `PlayerInput.controls` (`IN_*`).
    pub controls: u32,
    /// `PlayerInput.requests` (`REQ_*`).
    pub requests: u32,
    /// `PlayerInput.light_bits` (`LB_*`).
    pub light_bits: u8,
    /// Valid command records, 0 to [`PLAYER_LOCAL_COMMAND_SLOTS`].
    pub command_count: u8,
    pub reserved: [u8; 2],
    pub commands: [PlayerLocalCommand; PLAYER_LOCAL_COMMAND_SLOTS],
}

impl PlayerLocalInput {
    /// True when a command record of `kind` is in use (`command_count` records are read, the rest ignored).
    pub fn has_command(&self, kind: u16) -> bool {
        let n = (self.command_count as usize).min(PLAYER_LOCAL_COMMAND_SLOTS);
        self.commands[..n].iter().any(|c| c.kind == kind)
    }

}

/// Builds a DONE (outputs) or a CALL (arguments) by the same rule. Too many values is `PLAYER_ERR_BAD_ARGUMENT`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OutWriter {
    command: PlayerCommand,
    ni: usize,
    nf: usize,
    overflow: bool,
}

impl OutWriter {
    /// DONE: the return value first, then every `ref` / `out` parameter in declaration order.
    pub(crate) fn done() -> Self {
        Self { command: done(), ni: 0, nf: 0, overflow: false }
    }
    pub(crate) fn int(mut self, v: i32) -> Self {
        if self.ni < 8 { self.command.ints[self.ni] = v; self.ni += 1 } else { self.overflow = true }
        self
    }
    pub(crate) fn build(self) -> Result<PlayerCommand, i32> {
        if self.overflow { Err(PLAYER_ERR_BAD_ARGUMENT) } else { Ok(self.command) }
    }
}

/// A DONE command carrying an entry's return value.
pub(crate) fn done_with(int_value: i32, float_value: f32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_DONE);
    c.ints[0] = int_value;
    c.floats[0] = float_value;
    c
}

pub(crate) fn done() -> PlayerCommand {
    done_with(0, 0.0)
}

pub mod u56_slot;
pub mod craft_cmd;
pub mod reforge_cmd;
pub mod respawn_skip_cmd;
pub mod npc_talk_cmd;
pub mod elder_slime_free_cmd;
pub mod hair_cmd;
pub mod dresser_cmd;
pub mod pylon_cmd;
pub mod emote_cmd;
pub mod power_cmd;
pub mod sacrifice_cmd;
pub mod clear_new_cmd;
pub mod hotbar_cmd;
pub mod claim_banner_cmd;
pub mod custom_currency;
pub mod minecart_table;
pub mod mount_data_table;
