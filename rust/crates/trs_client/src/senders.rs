//! Plan 71, 9e1: the live senders of command kinds 8-10 and the per-tick command queue (kinds 2-10 share it).
//!
//! The UI writes out events (`ChestPanelOut`, `InventorySortOut`, `ShopPanelOut`); this module turns them into
//! `PlayerLocalCommand` records. The records are pushed into a [`CommandQueue`] and copied into the local player's
//! [`PlayerLocalInput`] at most [`RECORDS_PER_TICK`] (4) per tick; the rest waits for the next tick and is never dropped
//! (plan 71 risk 3; a larger channel would be an ABI change).
//!
//! The wire formats are fixed in `terraria_rs::player` (kinds 8 to 10, `player.rs` 1837-1842); no layout is changed here.
//! Kinds 2-7 (slot clicks) are built by `item_inputs.rs` and chosen by `click_router.rs`.

use std::collections::VecDeque;

use terraria_rs::player::u56_slot::SLOT_FLAG_PENDING_ACTIONS;
use terraria_rs::player::dresser_cmd::{DresserWord, DRESSER_SAVE, DRESSER_CANCEL, DRESSER_VOICE_MAX, DRESSER_VOICE_SAMPLE};
use terraria_rs::player::elder_slime_free_cmd::FreeWord;
use terraria_rs::player::emote_cmd::EmoteWord;
use terraria_rs::player::hair_cmd::{pack_buy_colour, HairWord};
use terraria_rs::player::npc_talk_cmd::TalkWord;
use terraria_rs::player::power_cmd::PowerWord;
use terraria_rs::player::respawn_skip_cmd::SkipWord;
use terraria_rs::player::sacrifice_cmd::SacrificeWord;
use terraria_rs::player::clear_new_cmd::ClearWord;
use terraria_rs::player::hotbar_cmd::HotbarWord;
use terraria_rs::player::claim_banner_cmd::ClaimWord;
use terraria_rs::player::craft_cmd::CraftWord;
use terraria_rs::player::reforge_cmd::{price_words, ReforgeWord};
use terraria_rs::player::{
    PlayerLocalCommand, PlayerLocalInput, PLAYER_LOCAL_CMD_CRAFT, PLAYER_LOCAL_CMD_DRESSER_APPEARANCE, PLAYER_LOCAL_CMD_ELDER_SLIME_FREE, PLAYER_LOCAL_CMD_EMOTE_PICK,
    PLAYER_LOCAL_CMD_HAIR_BUY, PLAYER_LOCAL_CMD_HAIR_CHANGE, PLAYER_LOCAL_CMD_INV_SORT, PLAYER_LOCAL_CMD_NPC_TALK,
    PLAYER_LOCAL_CMD_PYLON_TELEPORT, PLAYER_LOCAL_CMD_RESPAWN_SKIP, PLAYER_LOCAL_CMD_SACRIFICE, PLAYER_LOCAL_CMD_SET_POWER,
    PLAYER_LOCAL_CMD_REFORGE, PLAYER_LOCAL_CMD_SHOP_BUY, PLAYER_LOCAL_COMMAND_SLOTS, PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY,
    PLAYER_LOCAL_CMD_HOTBAR_SELECT, PLAYER_LOCAL_CMD_CLAIM_BANNER, PLAYER_LOCAL_CMD_QUICK_STACK, PLAYER_LOCAL_CMD_NPC_INTERACT,
};
use trs_ui::chat::Rgba;
use trs_ui::crafting::CraftingPanelOut;
use trs_ui::reforge_panel::ReforgeOut;
use trs_ui::creative_powers_helper::PowerValue;
use trs_ui::creative_powers_menu::CreativeMenuOut;
use trs_ui::creative_sacrifice::SacrificeOut;
use trs_ui::dresser_window::{DresserCommit, DresserEvent, DresserOut};
use trs_ui::emote_menu::{EmoteMenuOut, EmoteUnlocks};
use trs_ui::hair_window::HairEvent;
use trs_ui::inworld::{ChestPanelOut, ShopButton, ShopPanelOut};
use trs_ui::map_pylons::PylonOut;
use trs_ui::mouse_over::NpcClick;
use trs_ui::you_died::YouDiedOut;

use crate::item_inputs::{chest_button_record, StackSplitClocks};

/// Command records the sim takes per tick (`PlayerLocalInput.commands`, [`PLAYER_LOCAL_COMMAND_SLOTS`]).
pub const RECORDS_PER_TICK: usize = PLAYER_LOCAL_COMMAND_SLOTS;

/// The chest panel's button ids that are native commands (kind 8): 0 loot all, 1 deposit all, 2 quick stack, 3 restock,
/// 4 sort. Ids 5 and 6 are the client's rename (`RenameChest`, `RenameChestCancel`): no record.
pub const CHEST_NATIVE_BUTTONS: usize = 5;

/// Records waiting for the sim channel, in push order. Filled by the UI's out events during a frame, drained once per tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommandQueue {
    pending: VecDeque<PlayerLocalCommand>,
}

impl CommandQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a record at the back of the queue.
    pub fn push(&mut self, rec: PlayerLocalCommand) {
        self.pending.push_back(rec);
    }

    /// Records still waiting (after the last [`CommandQueue::fill`]).
    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Copies waiting records into the free command slots of `input` (those after its `command_count`), in push order, up to
    /// [`RECORDS_PER_TICK`] in total. Records that do not fit stay queued for the next tick. Returns how many were copied.
    pub fn fill(&mut self, input: &mut PlayerLocalInput) -> usize {
        let mut n = (input.command_count as usize).min(RECORDS_PER_TICK);
        let start = n;
        while n < RECORDS_PER_TICK {
            let Some(rec) = self.pending.pop_front() else { break };
            input.commands[n] = rec;
            n += 1;
        }
        input.command_count = n as u8;
        n - start
    }
}

/// The client facts of the shop buy word (kind 10, `ints[2]`): bits 0..8 `Main.stackSplit`, bits 8..16 `Main.superFastStack`,
/// bit 16 `Main.cursorOverride == 2` (`PLAYER_LOCAL_CMD_SHOP_BUY` doc, `player.rs`). Bits 17..32 are zero.
pub fn shop_facts_word(clocks: &StackSplitClocks, cursor_override: i32) -> i32 {
    (clocks.stack_split & 0xFF) | ((clocks.super_fast_stack & 0xFF) << 8) | (((cursor_override == 2) as i32) << 16)
}

/// The kind 10 record (`SHOP_BUY`) for a buy click: `ints` are the shop slot (0..=39), the button (0 left, 1 right) and the facts
/// word of [`shop_facts_word`]. Vanilla: `ItemSlot.HandleShopSlot` (context 15), reached from `RightClick` and `LeftClick`.
pub fn shop_buy_record(slot: i32, button: ShopButton, clocks: &StackSplitClocks, cursor_override: i32) -> PlayerLocalCommand {
    let button = match button {
        ShopButton::Left => 0,
        ShopButton::Right => 1,
    };
    PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SHOP_BUY, reserved: 0, ints: [slot, button, shop_facts_word(clocks, cursor_override)] }
}

/// The kind 10 record for the shop panel's out event, if it made a buy candidate (`ShopPanelOut.buy`).
pub fn shop_buy_from_out(out: &ShopPanelOut, clocks: &StackSplitClocks, cursor_override: i32) -> Option<PlayerLocalCommand> {
    out.buy.map(|c| shop_buy_record(c.slot as i32, c.button, clocks, cursor_override))
}

/// The kind 9 record (`INV_SORT`) for a click on the sort button: `ints[0]` is `SLOT_FLAG_PENDING_ACTIONS` when
/// `Main.LocalPlayerHasPendingInventoryActions()` holds (the only bit the sim reads), `ints[1]` and `ints[2]` are zero.
pub fn inv_sort_record(pending_actions: bool) -> PlayerLocalCommand {
    let flags = if pending_actions { SLOT_FLAG_PENDING_ACTIONS } else { 0 };
    PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_INV_SORT, reserved: 0, ints: [flags, 0, 0] }
}

/// The kind 23 record (`CLEAR_NEW_AND_SHINY`, plan 71 9e follow-up, user answer 2): the hover clear of `newAndShiny` on the owner's
/// inventory slot `slot` in `context` (0 or 2), or the open chest or bank slot (context 3, 4 or 32). `ints` are the context, the slot
/// and the facts word (`ClearWord`: bit 0 pending). The router sends it only on a hovered tick whose item has the flag, and never
/// while pending actions hold.
pub fn clear_new_record(context: i32, slot: i32, pending: bool) -> PlayerLocalCommand {
    record(PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY, [context, slot, ClearWord { pending }.encode()])
}

/// The kind 24 record (`HOTBAR_SELECT`, plan 72 10a.6, user approval 2026-12-18): the hotbar click on slot `slot` (0..=9) from
/// `HotbarOut.change_item`. `ints` are the slot, a reserved 0 and the facts word (`HotbarWord`: bit 0 `locked`, the hotbar's
/// `hbLocked`). The router sends it only for a click the hotbar layer accepted (vanilla's `!hbLocked` and `!blockMouse` gate).
pub fn hotbar_select_record(slot: i32, locked: bool) -> PlayerLocalCommand {
    record(PLAYER_LOCAL_CMD_HOTBAR_SELECT, [slot, 0, HotbarWord { locked }.encode()])
}

/// The kind 25 record (`CLAIM_BANNER`, plan 72 10a.6, user decisions 2026-12-18): the claim of `amount` (1..=65535) of banner `banner`
/// (0..=292) from BannerClaimingUI's click; amount 0 with `clear_new` is the hover's clear alone (no grant). `ints` are the banner, the amount and the facts word (`ClaimWord`: bit 0 `clear_new`, the
/// host clears the banner's newBanner highlight).
pub fn claim_banner_record(banner: i32, amount: i32, clear_new: bool) -> PlayerLocalCommand {
    record(PLAYER_LOCAL_CMD_CLAIM_BANNER, [banner, amount, ClaimWord { clear_new }.encode()])
}

/// The kind 27 record (`NPC_INTERACT`, plan 72 10a.7 item 4, decision 8e3e): one click on an NPC chat choice; `index` is the
/// choice's registry index (`NPCInteractions.All`, the choice's `kind`). ints[1] and ints[2] are reserved (0).
pub fn npc_interact_record(index: i32) -> PlayerLocalCommand {
    record(PLAYER_LOCAL_CMD_NPC_INTERACT, [index, 0, 0])
}

/// The kind 26 record (`QUICK_STACK`, plan 72 10a.6 follow-up, user decision 2): one click on the quick stack button
/// (`QuickStackAllChests`, Main.cs 42741). All three ints are reserved (0); the mode is read from the managed settings.
pub fn quick_stack_record() -> PlayerLocalCommand {
    record(PLAYER_LOCAL_CMD_QUICK_STACK, [0, 0, 0])
}

/// The kind 8 record (`CHEST_BUTTON`) for the chest panel's clicked button, if it is one of the five native buttons.
pub fn chest_button_from_out(out: &ChestPanelOut) -> Option<PlayerLocalCommand> {
    match out.clicked_button {
        Some(b) if b < CHEST_NATIVE_BUTTONS => Some(chest_button_record(b as i32)),
        _ => None,
    }
}

// ---- Kinds 11 and 12 (plan 71 9e2) --------------------------------------------------------------------------------------

/// The kind 11 record (`CRAFT`) for a craft click: `ints` are the recipe index (the book order), the button (0 left, 1 right) and
/// the facts word [`CraftWord`] (stack split, superFastStack, the nearby setting, stackDelay, pending, ShiftInUse, quickCraft).
pub fn craft_record(recipe: i32, button: i32, word: CraftWord) -> PlayerLocalCommand {
    record(PLAYER_LOCAL_CMD_CRAFT, [recipe, button, word.encode()])
}

/// The kind 11 record for the crafting panel's out event (`CraftingPanelOut.craft`), with the sender's facts `word`.
pub fn craft_from_out(out: &CraftingPanelOut, word: CraftWord) -> Option<PlayerLocalCommand> {
    out.craft.map(|c| craft_record(c.recipe as i32, c.button, word))
}

/// The kind 11 record of the gamepad's quick craft (`UILinksInitializer.TryQuickCrafting`, `CraftItem(recipe, 1, quickCraft: true)`,
/// UILinksInitializer.cs 2228): the quick bit is set and the button stays 0 (`CraftItem` takes no button).
pub fn craft_quick_record(recipe: i32, word: CraftWord) -> PlayerLocalCommand {
    craft_record(recipe, 0, CraftWord { quick_craft: true, ..word })
}

/// The kind 12 record (`REFORGE`) for the reforge click: `ints[0]` and `ints[1]` are the price's low and high words, `ints[2]` the
/// facts word [`ReforgeWord`] (menu open, cooldown ready). A reforge price is never negative, so the high word is never negative.
pub fn reforge_record(price: i64, word: ReforgeWord) -> PlayerLocalCommand {
    let (low, high) = price_words(price);
    record(PLAYER_LOCAL_CMD_REFORGE, [low, high, word.encode()])
}

/// The kind 12 record for the reforge panel's out event: only for a click the managed gate accepted (`ReforgeOut.click`).
/// The menu is open and the cooldown is ready in the word, as the click requires.
pub fn reforge_from_out(out: &ReforgeOut) -> Option<PlayerLocalCommand> {
    if !out.click || out.price < 0 {
        return None;
    }
    Some(reforge_record(out.price, ReforgeWord { menu_open: true, cooldown_ready: true }))
}

// ---- Kinds 13-22 (plan 71 9e3) -------------------------------------------------------------------------------------------
//
// Each builder takes the UI out event and the sender facts the event does not carry, and packs the record with the word
// packers of `terraria_rs::player::*_cmd` (reused, not rewritten). The sender facts are the caller's: the builders encode
// the bits they are given, except where a bit is the event's own meaning (noted per kind). Kinds 16-22 decline in
// multiplayer in the sim (decision 113); the sender still sends.

fn record(kind: u16, ints: [i32; 3]) -> PlayerLocalCommand {
    PlayerLocalCommand { kind, reserved: 0, ints }
}

/// Kind 13 `RESPAWN_SKIP` for the death screen's jump edge (`YouDiedOut.skip_respawn_requested`, raised on the edge with
/// `AllowsRespawnTimerSkip`). `allowed` is the sender fact `AllowsRespawnTimerSkip()`; the edge bit is set by the event.
/// No event, no record.
pub fn respawn_skip_from_out(out: &YouDiedOut, allowed: bool) -> Option<PlayerLocalCommand> {
    if !out.skip_respawn_requested {
        return None;
    }
    let word = SkipWord { allowed, edge: true };
    Some(record(PLAYER_LOCAL_CMD_RESPAWN_SKIP, [word.encode(), 0, 0]))
}

/// Kind 14 `NPC_TALK` for `NpcClick::Talk(slot)`: `ints[0]` the slot, `ints[1]` the facts word the caller built (`click` set by
/// the caller on the click frame). Another click or an `ElderSlimeFree` gives no record here.
pub fn npc_talk_from_click(click: NpcClick, word: TalkWord) -> Option<PlayerLocalCommand> {
    match click {
        NpcClick::Talk(slot) => Some(record(PLAYER_LOCAL_CMD_NPC_TALK, [slot, word.encode(), 0])),
        NpcClick::ElderSlimeFree(_) => None,
    }
}

/// Kind 15 `ELDER_SLIME_FREE` for `NpcClick::ElderSlimeFree(slot)`: `ints[1]` the facts word [`FreeWord`].
pub fn elder_slime_free_from_click(click: NpcClick, word: FreeWord) -> Option<PlayerLocalCommand> {
    match click {
        NpcClick::ElderSlimeFree(slot) => Some(record(PLAYER_LOCAL_CMD_ELDER_SLIME_FREE, [slot, word.encode(), 0])),
        NpcClick::Talk(_) => None,
    }
}

/// `Color` as the 0xRRGGBB int of kind 16/17 (`hslToRgb` gives alpha 255; the alpha is not sent).
pub fn rgb_int(c: Rgba) -> i32 {
    ((c[0] as i32) << 16) | ((c[1] as i32) << 8) | (c[2] as i32)
}

/// Kind 16 `HAIR_CHANGE`: `ints[0]` the style, `ints[1]` the colour 0xRRGGBB, `ints[2]` the facts word (bit 4, the buy click, is
/// always 0 here: the word is masked).
pub fn hair_change_record(style: i32, colour: i32, word: HairWord) -> PlayerLocalCommand {
    let word = HairWord { buy_click: false, ..word };
    record(PLAYER_LOCAL_CMD_HAIR_CHANGE, [style, colour, word.encode()])
}

/// Kind 17 `HAIR_BUY`: `ints[0]` the style, `ints[1]` the colour in bits 0..24 and the facts word (buy click set) in bits 24..31,
/// `ints[2]` the price (`player/hair_cmd.rs` `pack_buy_colour`).
pub fn hair_buy_record(style: i32, colour: i32, price: i32, word: HairWord) -> PlayerLocalCommand {
    let word = HairWord { buy_click: true, ..word };
    record(PLAYER_LOCAL_CMD_HAIR_BUY, [style, pack_buy_colour(colour, word.encode()), price])
}

/// The hair window's client state for the senders: the style and colour the player has now (0xRRGGBB). Kept by the sender:
/// each event that changes them updates it. Colour changes send a record only when the colour differs from the last one sent
/// (the picker writes the colour every frame, vanilla `selColor`; a record per change, not per frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HairSender {
    style: i32,
    colour: i32,
}

impl HairSender {
    pub fn new(style: i32, colour: Rgba) -> Self {
        Self { style, colour: rgb_int(colour) }
    }

    pub fn style(&self) -> i32 {
        self.style
    }

    pub fn colour(&self) -> i32 {
        self.colour
    }

    /// The record of one hair event (`word` is the frame's facts; its buy bit is set by the purchase only). Events that are not
    /// a change, a restore or a purchase give nothing.
    pub fn on_event(&mut self, ev: &HairEvent, word: HairWord) -> Option<PlayerLocalCommand> {
        match *ev {
            HairEvent::SetHair(style) => {
                self.style = style;
                Some(hair_change_record(self.style, self.colour, word))
            }
            HairEvent::SetHairColor(c) => {
                let colour = rgb_int(c);
                if colour == self.colour {
                    return None;
                }
                self.colour = colour;
                Some(hair_change_record(self.style, self.colour, word))
            }
            HairEvent::RestoreHair { hair, color } => {
                self.style = hair;
                self.colour = rgb_int(color);
                Some(hair_change_record(self.style, self.colour, word))
            }
            HairEvent::Purchase(price) => Some(hair_buy_record(self.style, self.colour, price, word)),
            _ => None,
        }
    }
}

/// Kind 18 `DRESSER_APPEARANCE` for the dresser's frame out. The selector is the frame's explicit commit event
/// ([`DresserCommit`]: Save, Cancel or Sample); the markers (`NetAppearanceSync`, `CloseWindow`, `SetColors`) are not read.
/// `voice_variant` is the player's voice variant (used by the sample only, 0..=3, else 0). `word` is the caller's facts (its
/// click bits and `quiet` are the caller's). The first commit event of the frame gives the record; a frame with none gives None.
pub fn dresser_from_out(out: &DresserOut, voice_variant: i32, word: DresserWord) -> Option<PlayerLocalCommand> {
    let commit = out.events.iter().find_map(|e| match e {
        DresserEvent::Commit(c) => Some(*c),
        _ => None,
    })?;
    let selector = match commit {
        DresserCommit::Save => DRESSER_SAVE,
        DresserCommit::Cancel => DRESSER_CANCEL,
        DresserCommit::Sample => DRESSER_VOICE_SAMPLE,
    };
    let voice = if selector == DRESSER_VOICE_SAMPLE && (0..=DRESSER_VOICE_MAX).contains(&voice_variant) { voice_variant } else { 0 };
    Some(record(PLAYER_LOCAL_CMD_DRESSER_APPEARANCE, [selector, voice, word.encode()]))
}

/// Kind 19 `PYLON_TELEPORT` for the pylon layer's click: `ints[0]` the index in the v58 list, `ints[1]` the facts word
/// (`PylonClick::facts_word`), `ints[2]` reserved.
pub fn pylon_from_out(out: &PylonOut) -> Option<PlayerLocalCommand> {
    let click = out.click?;
    Some(record(PLAYER_LOCAL_CMD_PYLON_TELEPORT, [click.index as i32, click.facts_word(), 0]))
}

/// The 27 unlock flags of the emote menu as the word's bits, in `EmoteUnlocks` field order (`emote_cmd::UNLOCK_NAMES`).
pub fn emote_unlock_bits(u: &EmoteUnlocks) -> u32 {
    let flags = [
        u.downed_goblins,
        u.downed_frost,
        u.downed_pirates,
        u.downed_martians,
        u.downed_boss1,
        u.downed_boss2,
        u.downed_slime_king,
        u.downed_deerclops,
        u.downed_queen_bee,
        u.downed_boss3,
        u.hard_mode,
        u.downed_queen_slime,
        u.downed_mech1,
        u.downed_mech3,
        u.downed_mech2,
        u.downed_plant,
        u.downed_golem,
        u.downed_fishron,
        u.downed_empress,
        u.downed_ancient_cultist,
        u.downed_moonlord,
        u.downed_halloween_tree,
        u.downed_halloween_king,
        u.downed_christmas_tree,
        u.downed_christmas_ice_queen,
        u.downed_christmas_santank,
        u.dd2_invasion_any_difficulty,
    ];
    flags.iter().enumerate().fold(0u32, |acc, (i, &on)| acc | ((on as u32) << i))
}

/// Kind 20 `EMOTE_PICK` for the emote menu's pick: `ints[0]` the emote id, `ints[1]` the facts word (click set, the window and the
/// unlock flags are the caller's), `ints[2]` reserved.
pub fn emote_pick_record(id: i32, window_open: bool, unlocks: &EmoteUnlocks) -> PlayerLocalCommand {
    let word = EmoteWord { window_open, click: true, unlocks: emote_unlock_bits(unlocks) };
    record(PLAYER_LOCAL_CMD_EMOTE_PICK, [id, word.encode(), 0])
}

/// Kind 20 from the menu's out event (`EmoteMenuOut::PickEmote`); the other events give nothing.
pub fn emote_pick_from_out(out: &EmoteMenuOut, window_open: bool, unlocks: &EmoteUnlocks) -> Option<PlayerLocalCommand> {
    match *out {
        EmoteMenuOut::PickEmote { id } => Some(emote_pick_record(id, window_open, unlocks)),
        _ => None,
    }
}

/// The value word of kind 21 (`ints[1]`): a flag as 0 or 1, an int as itself, a float as its `f32` bits.
pub fn power_value_bits(v: PowerValue) -> i32 {
    match v {
        PowerValue::Flag(b) => b as i32,
        PowerValue::Int(i) => i,
        PowerValue::Float(f) => normalise_fraction(f).to_bits() as i32,
    }
}

/// `-0.0` is sent as `+0.0` (the sim reads the bits and a negative word is malformed).
fn normalise_fraction(f: f32) -> f32 {
    if f == 0.0 {
        0.0
    } else {
        f
    }
}

/// Kind 21 `SET_POWER`: `ints[0]` the power id, `ints[1]` the value ([`power_value_bits`]), `ints[2]` the facts word.
pub fn set_power_record(power_id: u16, value: PowerValue, word: PowerWord) -> PlayerLocalCommand {
    record(PLAYER_LOCAL_CMD_SET_POWER, [power_id as i32, power_value_bits(value), word.encode()])
}

/// Kind 21 from the powers menu's out event (`CreativeMenuOut::SetPower`, a click or a slider commit: the click bit is set); the
/// other events give nothing.
pub fn set_power_from_out(out: &CreativeMenuOut, word: PowerWord) -> Option<PlayerLocalCommand> {
    match *out {
        CreativeMenuOut::SetPower { power_id, value } => Some(set_power_record(power_id, value, PowerWord { click: true, ..word })),
        _ => None,
    }
}

/// The slider drag producer of kind 21: one record per change of the slider's fraction (the drag's frames that move it), never
/// per frame. The slider's value before the drag is the start ([`SliderDrag::new`]), so the first frame of an unmoved slider
/// gives nothing. A commit needs the click bit (the sim's verdict), so each record sets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliderDrag {
    power_id: u16,
    last_bits: i32,
}

impl SliderDrag {
    pub fn new(power_id: u16, current: f32) -> Self {
        Self { power_id, last_bits: normalise_fraction(current).to_bits() as i32 }
    }

    /// The record of this frame's fraction, if it changed. A fraction outside `0..=1` (or NaN) gives nothing.
    pub fn update(&mut self, fraction: f32, word: PowerWord) -> Option<PlayerLocalCommand> {
        if !(0.0..=1.0).contains(&fraction) {
            return None;
        }
        let fraction = normalise_fraction(fraction);
        let bits = fraction.to_bits() as i32;
        if bits == self.last_bits {
            return None;
        }
        self.last_bits = bits;
        Some(set_power_record(self.power_id, PowerValue::Float(fraction), PowerWord { click: true, ..word }))
    }
}

/// Kind 22 `SACRIFICE` for the confirm click's request: the count is `min(clamp(needed - have, 0, needed), slot stack)` (the
/// sacrifice's own rule, `CreativeMenuSacrifice`), `ints[0]` the item type, `ints[1]` the count, `ints[2]` the facts word
/// (`count_fits` is set by the count). No record when the count is 0 (vanilla's `CannotSacrifice`).
pub fn sacrifice_from_out(out: &SacrificeOut, word: SacrificeWord) -> Option<PlayerLocalCommand> {
    let SacrificeOut::Request(req) = *out else {
        return None;
    };
    if req.amount_needed <= 0 {
        return None;
    }
    let remainder = (req.amount_needed - req.amount_have).clamp(0, req.amount_needed);
    let count = remainder.min(req.slot_stack);
    if count <= 0 {
        return None;
    }
    let word = SacrificeWord { count_fits: true, ..word };
    Some(record(PLAYER_LOCAL_CMD_SACRIFICE, [req.item_id, count, word.encode()]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::player::u56_slot::{CHEST_BUTTON_QUICK_STACK, CHEST_BUTTON_SORT};
    use terraria_rs::player::{PLAYER_LOCAL_CMD_CHEST_BUTTON, PLAYER_ENTRY_SHOP_BUY};
    use trs_ui::inworld::ShopClick;

    fn rec(kind: u16, n: i32) -> PlayerLocalCommand {
        PlayerLocalCommand { kind, reserved: 0, ints: [n, 0, 0] }
    }

    #[test]
    fn the_queue_copies_at_most_four_records_and_carries_the_rest() {
        let mut q = CommandQueue::new();
        for i in 0..6 {
            q.push(rec(3, i));
        }
        let mut input = PlayerLocalInput::default();
        assert_eq!(q.fill(&mut input), 4, "the sim channel holds four");
        assert_eq!(input.command_count, 4);
        let first: Vec<i32> = input.commands.iter().map(|c| { let ints = c.ints; ints[0] }).collect();
        assert_eq!(first, vec![0, 1, 2, 3], "push order");
        assert_eq!(q.len(), 2, "the overflow waits, nothing is dropped");

        // The next tick: the two carried records come first, then the new one.
        q.push(rec(3, 6));
        let mut next = PlayerLocalInput::default();
        assert_eq!(q.fill(&mut next), 3);
        let order: Vec<i32> = next.commands[..3].iter().map(|c| { let ints = c.ints; ints[0] }).collect();
        assert_eq!(order, vec![4, 5, 6]);
        assert!(q.is_empty());
    }

    #[test]
    fn the_queue_fills_only_the_free_slots_after_records_already_in_the_input() {
        let mut q = CommandQueue::new();
        for i in 0..5 {
            q.push(rec(8, i));
        }
        let mut input = PlayerLocalInput { command_count: 3, ..Default::default() };
        assert_eq!(q.fill(&mut input), 1, "three slots are taken already");
        assert_eq!(input.command_count, 4);
        assert_eq!({ input.commands[3].ints }[0], 0);
        assert_eq!(q.len(), 4);
    }

    #[test]
    fn the_shop_word_packs_the_client_facts() {
        let clocks = StackSplitClocks { stack_split: 5, super_fast_stack: 3, ..StackSplitClocks::default() };
        assert_eq!(shop_facts_word(&clocks, 2), 0x1_0000 | (3 << 8) | 5, "cursor override 2 sets bit 16");
        assert_eq!(shop_facts_word(&clocks, 3), (3 << 8) | 5);
        let r = shop_buy_record(3, ShopButton::Right, &clocks, 2);
        assert_eq!({ r.kind }, PLAYER_LOCAL_CMD_SHOP_BUY);
        assert_eq!({ r.ints }, [3, 1, 0x1_0000 | (3 << 8) | 5]);
        assert_eq!(PLAYER_ENTRY_SHOP_BUY, 904);
    }

    #[test]
    fn a_shop_buy_candidate_becomes_the_kind_10_record_with_the_same_facts_the_fixture_uses() {
        // The fixture of `shop_buy.rs` (kind 10 test in u56_slot.rs): slot 3, right button, stackSplit 5, cursor override 2.
        let clocks = StackSplitClocks { stack_split: 5, ..StackSplitClocks::default() };
        let out = ShopPanelOut { buy: Some(ShopClick { slot: 3, button: ShopButton::Right }), ..Default::default() };
        let r = shop_buy_from_out(&out, &clocks, 2).expect("a candidate");
        assert_eq!({ r.ints }, [3, 1, 0x1_0005]);
        assert!(shop_buy_from_out(&ShopPanelOut::default(), &clocks, 0).is_none());
    }

    #[test]
    fn the_sort_record_carries_only_the_pending_flag() {
        let idle = inv_sort_record(false);
        assert_eq!(({ idle.kind }, { idle.ints }), (PLAYER_LOCAL_CMD_INV_SORT, [0, 0, 0]));
        assert_eq!(PLAYER_LOCAL_CMD_INV_SORT, 9);
        let busy = inv_sort_record(true);
        assert_eq!({ busy.ints }, [SLOT_FLAG_PENDING_ACTIONS, 0, 0]);
    }

    #[test]
    fn the_chest_out_maps_the_five_native_buttons_and_no_others() {
        for b in 0..CHEST_NATIVE_BUTTONS {
            let out = ChestPanelOut { clicked_button: Some(b), ..Default::default() };
            let r = chest_button_from_out(&out).expect("native");
            assert_eq!({ r.kind }, PLAYER_LOCAL_CMD_CHEST_BUTTON);
            assert_eq!({ r.ints }[0], b as i32);
        }
        assert_eq!(chest_button_from_out(&ChestPanelOut { clicked_button: Some(CHEST_NATIVE_BUTTONS), ..Default::default() }), None, "rename is the client's");
        assert_eq!(chest_button_from_out(&ChestPanelOut { clicked_button: Some(6), ..Default::default() }), None);
        assert_eq!(chest_button_from_out(&ChestPanelOut::default()), None);
        assert_eq!(CHEST_BUTTON_QUICK_STACK, 2);
        assert_eq!(CHEST_BUTTON_SORT, 4);
    }
}

#[cfg(test)]
mod tests_clear_new {
    use super::*;

    #[test]
    fn kind_23_record_is_context_slot_and_the_facts_word() {
        let r = clear_new_record(2, 57, false);
        assert_eq!(({ r.kind }, { r.ints }), (PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY, [2, 57, 0]));
        assert_eq!(ClearWord::decode(r.ints[2]), Some(ClearWord { pending: false }), "round trip");
        let p = clear_new_record(0, 0, true);
        assert_eq!({ p.ints }, [0, 0, 1]);
        assert_eq!(ClearWord::decode(p.ints[2]), Some(ClearWord { pending: true }));
        // The chest (3), the bank (4) and the void vault (32) round trip the same way: context, slot, word.
        for (context, slot) in [(3, 0), (3, 39), (4, 17), (32, 39)] {
            let c = clear_new_record(context, slot, false);
            assert_eq!(({ c.kind }, { c.ints }), (PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY, [context, slot, 0]), "context {context} slot {slot}");
            assert_eq!(ClearWord::decode(c.ints[2]), Some(ClearWord { pending: false }));
        }
        // The record is wired: the sim's input carries it and the registry row is kind 23.
        let input = PlayerLocalInput { command_count: 1, commands: [r, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY));
    }
}

#[cfg(test)]
mod tests_hotbar {
    use super::*;

    #[test]
    fn kind_25_record_is_banner_amount_and_the_clear_word() {
        let r = claim_banner_record(292, 3, true);
        assert_eq!(({ r.kind }, { r.ints }), (PLAYER_LOCAL_CMD_CLAIM_BANNER, [292, 3, 1]));
        assert_eq!(ClaimWord::decode(r.ints[2]), Some(ClaimWord { clear_new: true }), "round trip");
        assert_eq!({ claim_banner_record(0, 1, false).ints }, [0, 1, 0]);
        assert_eq!({ claim_banner_record(7, 0, true).ints }, [7, 0, 1], "the hover clear: amount 0, clear_new");
        assert_eq!(({ quick_stack_record().kind }, { quick_stack_record().ints }), (PLAYER_LOCAL_CMD_QUICK_STACK, [0, 0, 0]));
    }

    #[test]
    fn kind_24_record_is_slot_zero_and_the_locked_word() {
        let r = hotbar_select_record(9, false);
        assert_eq!(({ r.kind }, { r.ints }), (PLAYER_LOCAL_CMD_HOTBAR_SELECT, [9, 0, 0]));
        assert_eq!(HotbarWord::decode(r.ints[2]), Some(HotbarWord { locked: false }), "round trip");
        let l = hotbar_select_record(0, true);
        assert_eq!({ l.ints }, [0, 0, 1]);
        assert_eq!(HotbarWord::decode(l.ints[2]), Some(HotbarWord { locked: true }));
        let input = PlayerLocalInput { command_count: 1, commands: [r, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_HOTBAR_SELECT));
    }
}

mod tests_9e3 {
    use super::*;
    use terraria_rs::player::emote_cmd::EmoteWord as EW;
    use terraria_rs::player::pylon_cmd::PylonWord;
    use trs_ui::creative_sacrifice::SacrificeRequest;
    use trs_ui::creative_powers_menu::CreativeMenuOut as CMO;
    use trs_ui::map_pylons::PylonClick;

    fn parts(r: PlayerLocalCommand) -> (u16, [i32; 3]) {
        let k = r.kind;
        let i = r.ints;
        (k, i)
    }

    #[test]
    fn kind_13_the_skip_is_one_record_per_jump_edge_with_the_allowed_fact() {
        assert_eq!(respawn_skip_from_out(&YouDiedOut::default(), true), None, "no event, no record");
        let out = YouDiedOut { skip_respawn_requested: true, ..Default::default() };
        assert_eq!(parts(respawn_skip_from_out(&out, true).unwrap()), (PLAYER_LOCAL_CMD_RESPAWN_SKIP, [3, 0, 0]));
        assert_eq!(parts(respawn_skip_from_out(&out, false).unwrap()), (13, [2, 0, 0]), "allowed clear, edge set");
    }

    #[test]
    fn kinds_14_and_15_take_the_npc_slot_and_their_own_word() {
        let talk = TalkWord { hovered: true, click: true, in_reach: true, ..Default::default() };
        let r = npc_talk_from_click(NpcClick::Talk(7), talk).unwrap();
        assert_eq!(parts(r), (PLAYER_LOCAL_CMD_NPC_TALK, [7, talk.encode(), 0]));
        assert_eq!(TalkWord::decode(r.ints[1]), Some(talk));
        assert_eq!(npc_talk_from_click(NpcClick::ElderSlimeFree(7), talk), None);

        let free = FreeWord { hovered: true, click: true, has_slime: true, ..Default::default() };
        let r = elder_slime_free_from_click(NpcClick::ElderSlimeFree(4), free).unwrap();
        assert_eq!(parts(r), (PLAYER_LOCAL_CMD_ELDER_SLIME_FREE, [4, free.encode(), 0]));
        assert_eq!(FreeWord::decode(r.ints[1]), Some(free));
        assert_eq!(elder_slime_free_from_click(NpcClick::Talk(4), free), None);
    }

    #[test]
    fn kind_16_the_hair_change_carries_style_colour_and_the_word_without_the_buy_bit() {
        let mut s = HairSender::new(3, [10, 20, 30, 255]);
        assert_eq!((s.style(), s.colour()), (3, 0x0A141E));
        let w = HairWord { window_open: true, stylist: true, style_available: true, gate_clear: true, buy_click: true };
        let r = s.on_event(&HairEvent::SetHair(5), w).unwrap();
        assert_eq!(parts(r), (PLAYER_LOCAL_CMD_HAIR_CHANGE, [5, 0x0A141E, 0b1111]), "bit 4 masked");
        assert_eq!(HairWord::decode(r.ints[2]), Some(HairWord { buy_click: false, ..w }));

        // The picker writes the colour every frame: a record only when it changes.
        assert_eq!(s.on_event(&HairEvent::SetHairColor([10, 20, 30, 255]), w), None);
        let r = s.on_event(&HairEvent::SetHairColor([1, 2, 3, 255]), w).unwrap();
        assert_eq!(parts(r), (PLAYER_LOCAL_CMD_HAIR_CHANGE, [5, 0x010203, 0b1111]));
        assert_eq!(s.on_event(&HairEvent::SetHairColor([1, 2, 3, 255]), w), None);

        let r = s.on_event(&HairEvent::RestoreHair { hair: 2, color: [9, 9, 9, 255] }, w).unwrap();
        assert_eq!(parts(r), (PLAYER_LOCAL_CMD_HAIR_CHANGE, [2, 0x090909, 0b1111]));
        assert_eq!(s.on_event(&HairEvent::Sound(18), w), None);
    }

    #[test]
    fn kind_17_the_hair_buy_packs_the_colour_and_the_buy_word_and_the_price() {
        let mut s = HairSender::new(5, [1, 2, 3, 255]);
        let w = HairWord { window_open: true, stylist: true, style_available: true, gate_clear: true, buy_click: false };
        let r = s.on_event(&HairEvent::Purchase(30000), w).unwrap();
        let (kind, ints) = parts(r);
        assert_eq!(kind, PLAYER_LOCAL_CMD_HAIR_BUY);
        assert_eq!(ints[0], 5);
        assert_eq!(ints[1] & 0x00FF_FFFF, 0x010203, "colour in bits 0..24");
        let buy = HairWord::decode(ints[1] >> 24).expect("the buy word");
        assert_eq!(buy, HairWord { buy_click: true, ..w });
        assert_eq!(ints[2], 30000);
    }

    #[test]
    fn kind_18_the_dresser_selector_comes_from_the_event_and_the_voice_is_checked() {
        let w = DresserWord { window_open: true, click_save: true, ..Default::default() };
        let save = DresserOut { events: vec![DresserEvent::FixItemColours, DresserEvent::Sound(7), DresserEvent::Commit(DresserCommit::Save), DresserEvent::CloseWindow, DresserEvent::NetAppearanceSync], ..Default::default() };
        assert_eq!(parts(dresser_from_out(&save, 2, w).unwrap()), (PLAYER_LOCAL_CMD_DRESSER_APPEARANCE, [DRESSER_SAVE, 0, w.encode()]), "save sends no voice");

        let cancel = DresserOut {
            events: vec![DresserEvent::Commit(DresserCommit::Cancel), DresserEvent::CloseWindow, DresserEvent::Sound(11), DresserEvent::SetColors([[0; 4]; 6].into()), DresserEvent::SetSkinVariant(1), DresserEvent::FixItemColours],
            ..Default::default()
        };
        assert_eq!(parts(dresser_from_out(&cancel, 2, w).unwrap()).1[0], DRESSER_CANCEL);

        let sample = DresserOut { events: vec![DresserEvent::Commit(DresserCommit::Sample), DresserEvent::PlayVoiceSample], ..Default::default() };
        assert_eq!(parts(dresser_from_out(&sample, 2, w).unwrap()), (PLAYER_LOCAL_CMD_DRESSER_APPEARANCE, [DRESSER_VOICE_SAMPLE, 2, w.encode()]));
        assert_eq!(parts(dresser_from_out(&sample, 9, w).unwrap()).1[1], 0, "an unknown voice is 0");

        assert_eq!(dresser_from_out(&DresserOut { events: vec![DresserEvent::Sound(3)], ..Default::default() }, 0, w), None);
    }

    #[test]
    fn kind_18_reads_only_the_explicit_commit_not_the_markers() {
        let w = DresserWord { window_open: true, ..Default::default() };
        // The markers of a save or a cancel without their commit event: no record (the selector is explicit now).
        let markers = DresserOut {
            events: vec![DresserEvent::NetAppearanceSync, DresserEvent::CloseWindow, DresserEvent::SetColors([[0; 4]; 6].into())],
            ..Default::default()
        };
        assert_eq!(dresser_from_out(&markers, 0, w), None);
        // A PlayVoiceSample without the Sample commit: no record.
        let sound_only = DresserOut { events: vec![DresserEvent::PlayVoiceSample], ..Default::default() };
        assert_eq!(dresser_from_out(&sound_only, 1, w), None);
        // The commit alone gives the record with its selector; the first commit of the frame wins.
        let cancel_only = DresserOut { events: vec![DresserEvent::Commit(DresserCommit::Cancel)], ..Default::default() };
        assert_eq!(parts(dresser_from_out(&cancel_only, 0, w).unwrap()).1[0], DRESSER_CANCEL);
        let two = DresserOut {
            events: vec![DresserEvent::Commit(DresserCommit::Sample), DresserEvent::Commit(DresserCommit::Save)],
            ..Default::default()
        };
        assert_eq!(parts(dresser_from_out(&two, 2, w).unwrap()), (PLAYER_LOCAL_CMD_DRESSER_APPEARANCE, [DRESSER_VOICE_SAMPLE, 2, w.encode()]));
    }

    #[test]
    fn kind_19_the_pylon_index_and_the_facts_word() {
        assert_eq!(pylon_from_out(&PylonOut::default()), None);
        let click = PylonClick { index: 4, map_open: true, revealed: true, on_screen: true, click: true, listed: true };
        let out = PylonOut { click: Some(click), ..Default::default() };
        let r = pylon_from_out(&out).unwrap();
        assert_eq!(parts(r), (PLAYER_LOCAL_CMD_PYLON_TELEPORT, [4, 0b11111, 0]));
        let word = PylonWord::decode(r.ints[1]).unwrap();
        assert!(word.map_open && word.revealed && word.on_screen && word.click && word.listed);
    }

    #[test]
    fn kind_20_the_emote_pick_carries_the_id_and_the_27_unlock_bits_in_field_order() {
        assert_eq!(emote_unlock_bits(&EmoteUnlocks::default()), 0);
        let hard = EmoteUnlocks { hard_mode: true, ..Default::default() };
        assert_eq!(emote_unlock_bits(&hard), 1 << 10, "hardMode is the 11th flag (UNLOCK_NAMES index 10)");
        let dd2 = EmoteUnlocks { dd2_invasion_any_difficulty: true, ..Default::default() };
        assert_eq!(emote_unlock_bits(&dd2), 1 << 26, "the last flag");

        let r = emote_pick_from_out(&EmoteMenuOut::PickEmote { id: 9 }, true, &hard).unwrap();
        assert_eq!(parts(r), (PLAYER_LOCAL_CMD_EMOTE_PICK, [9, EW { window_open: true, click: true, unlocks: 1 << 10 }.encode(), 0]));
        assert_eq!(emote_pick_from_out(&EmoteMenuOut::CloseFancyUi, true, &hard), None);
    }

    #[test]
    fn kind_21_the_power_value_words_and_the_facts() {
        let w = PowerWord { window_open: true, click: false, permitted: true, journey: true };
        let r = set_power_from_out(&CMO::SetPower { power_id: 10, value: PowerValue::Flag(true) }, w).unwrap();
        assert_eq!(parts(r), (PLAYER_LOCAL_CMD_SET_POWER, [10, 1, 0b1101 | 2]), "a commit sets the click bit");
        assert_eq!(power_value_bits(PowerValue::Float(0.5)), 0x3F00_0000);
        assert_eq!(power_value_bits(PowerValue::Float(-0.0)), 0, "negative zero is sent as zero");
        assert_eq!(power_value_bits(PowerValue::Int(3)), 3);
    }

    #[test]
    fn kind_21_the_slider_drag_gives_one_record_per_change_and_the_queue_takes_four_per_tick() {
        let w = PowerWord { window_open: true, click: false, permitted: true, journey: true };
        let mut drag = SliderDrag::new(14, 0.25);
        assert_eq!(drag.update(0.25, w), None, "unmoved: nothing");
        let r = drag.update(0.5, w).unwrap();
        assert_eq!(parts(r), (PLAYER_LOCAL_CMD_SET_POWER, [14, 0.5f32.to_bits() as i32, PowerWord { click: true, ..w }.encode()]));
        assert_eq!(drag.update(0.5, w), None, "the same fraction is not a change");
        assert!(drag.update(1.0, w).is_some());
        assert_eq!(drag.update(1.5, w), None, "out of range");
        assert_eq!(drag.update(f32::NAN, w), None);

        // Six changes in one tick: four records go out, two wait for the next tick.
        let mut drag = SliderDrag::new(14, 0.0);
        let mut q = CommandQueue::new();
        for i in 1..=6 {
            if let Some(r) = drag.update(i as f32 / 10.0, w) {
                q.push(r);
            }
        }
        assert_eq!(q.len(), 6);
        let mut input = PlayerLocalInput::default();
        assert_eq!(q.fill(&mut input), 4);
        assert_eq!(q.len(), 2, "the overflow waits");
        let mut next = PlayerLocalInput::default();
        assert_eq!(q.fill(&mut next), 2);
        assert!(q.is_empty());
    }

    #[test]
    fn kind_22_the_count_is_the_remainder_capped_by_the_slot_stack() {
        let w = SacrificeWord { window_open: true, click: true, journey: true, research_page: true, numbers_ok: true, count_fits: false };
        let req = |have, needed, stack| SacrificeOut::Request(SacrificeRequest { item_id: 9, amount_have: have, amount_needed: needed, slot_stack: stack });
        let r = sacrifice_from_out(&req(2, 7, 4), w).unwrap();
        assert_eq!(parts(r), (PLAYER_LOCAL_CMD_SACRIFICE, [9, 4, SacrificeWord { count_fits: true, ..w }.encode()]), "min(5, 4)");
        assert_eq!(parts(sacrifice_from_out(&req(2, 7, 10), w).unwrap()).1[1], 5, "min(5, 10)");
        assert_eq!(sacrifice_from_out(&req(7, 7, 10), w), None, "nothing left to sacrifice");
        assert_eq!(sacrifice_from_out(&req(2, 7, 0), w), None, "an empty slot");
        assert_eq!(sacrifice_from_out(&req(2, 0, 4), w), None, "no needed count");
    }
}

#[cfg(test)]
mod tests_9e2 {
    use super::*;
    use terraria_rs::player::craft_cmd::CraftWord;
    use terraria_rs::player::reforge_cmd::{price_of, ReforgeWord};
    use trs_ui::crafting::CraftClick;

    fn word() -> CraftWord {
        CraftWord::default()
    }

    /// The kind 11 layout (`craft_cmd.rs` module doc): ints 0 recipe, 1 button, 2 the facts word. The fixture is hand-derived from
    /// the same bits (`Main.stackSplit` 0..8, `superFastStack` 8..16, nearby 16, `stackDelay` 17..25, pending 25, shift 26, quick 27).
    #[test]
    fn the_craft_record_packs_recipe_button_and_word_for_twenty_recipes_and_both_buttons() {
        for recipe in 0..20 {
            for button in 0..2 {
                let rec = craft_record(recipe, button, CraftWord { stack_split: 0, super_fast_stack: 0, ..word() });
                assert_eq!({ rec.kind }, PLAYER_LOCAL_CMD_CRAFT);
                assert_eq!({ rec.ints }, [recipe, button, 0], "a plain click packs a zero word");
            }
        }
        // superFastStack 2 and ShiftInUse: the word is 2 << 8 | 1 << 26.
        let w = CraftWord { super_fast_stack: 2, shift_held: true, stack_split: 0, ..word() };
        assert_eq!({ craft_record(5, 1, w).ints }, [5, 1, (2 << 8) | (1 << 26)]);
    }

    #[test]
    fn the_craft_click_becomes_a_record_and_nothing_else_does() {
        let out = CraftingPanelOut { craft: Some(CraftClick { recipe: 7, button: 1 }), ..Default::default() };
        assert_eq!(craft_from_out(&out, word()).map(|r| { r.ints }), Some([7, 1, 0]));
        assert_eq!(craft_from_out(&CraftingPanelOut::default(), word()), None);
    }

    #[test]
    fn the_quick_craft_sets_bit_27_and_keeps_button_zero() {
        let rec = craft_quick_record(3, CraftWord { stack_split: 4, ..word() });
        assert_eq!({ rec.ints }, [3, 0, (1 << 27) | 4]);
        let back = CraftWord::decode(rec.ints[2]).expect("the quick word decodes");
        assert!(back.quick_craft);
        assert_eq!(back.stack_split, 4);
    }

    #[test]
    fn the_reforge_price_words_round_trip() {
        let rec = reforge_record(0x1_0000_0005, ReforgeWord { menu_open: true, cooldown_ready: true });
        assert_eq!({ rec.kind }, PLAYER_LOCAL_CMD_REFORGE);
        assert_eq!({ rec.ints }, [5, 1, 0b11]);
        assert_eq!(price_of(rec.ints[0], rec.ints[1]), Some(0x1_0000_0005));
        let zero = reforge_record(0, ReforgeWord::default());
        assert_eq!({ zero.ints }, [0, 0, 0], "a free reforge sends a zero price");
    }

    #[test]
    fn only_an_accepted_reforge_click_sends_kind_12() {
        assert_eq!(reforge_from_out(&ReforgeOut::default()), None);
        let out = ReforgeOut { click: true, price: 33, ..Default::default() };
        assert_eq!(reforge_from_out(&out).map(|r| { r.ints }), Some([33, 0, 0b11]));
    }
}
