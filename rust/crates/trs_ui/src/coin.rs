//! CoinSlot animation state (plan 70, 8d3a; decision 53: client-kept, no snapshot field, no input bit).
//!
//! Port of pristine `Terraria/UI/CoinSlot.cs` (lines 9-38 constants and tables, 40-126 `CoinEntry`, 128-172 the
//! animation update, 180-229 `CoinDrawState` and the draw of a coin, 231-242 `Custom` (8g10c: the custom currency entries, `CoinSlotState::custom`), 274-308
//! `UpdateSlotAnims` and `ForceSlotState`, 310-330 `UpdateDrawState`). The arithmetic is f32 and follows vanilla's
//! operation order. The state is keyed on the tables only: no clock and no random draw.
//!
//! Scope of this module: the state, the animation step and the draw-state values. The drawing of the coin (texture,
//! `DrawItemCoin`) is 8d3b. Contexts 3 and 4 use `ChestEntries[200]` (plan 70, 8d5a; held here as `CoinSlotState::chest`):
//! the world chest's slots 0-39 draw through it. `Savings[4]` is held (state only); the bank-coin callers come with 8d5b and 8d5c.

use std::collections::BTreeMap;

use terraria_rs::item::id_sets::COMMON_COIN;
use terraria_rs::player::PLAYER_FX_COIN_STATE;
use terraria_rs::sim::effect::{Effect, FX_PLAYER};

use crate::draw::Assets;
use crate::glow::{apply_set_glow_effect, GlowState};

/// The four coin textures `TextureAssets.Coin[0..3]` (pristine `AssetInitializer.cs` 667-668: `Images/Coin_0..3`), with their
/// sizes read from the extracted `.xnb` headers (8d3c). Each is a 1 x 8 sheet of frames: `Coin_0` 12 x 112 (frames 12 x 14),
/// `Coin_1` 12 x 128 (12 x 16), `Coin_2` 12 x 144 (12 x 18), `Coin_3` 14 x 144 (14 x 18).
pub const COIN_TEXTURES: [(&str, u32, u32); 4] = [("Images/Coin_0", 12, 112), ("Images/Coin_1", 12, 128), ("Images/Coin_2", 12, 144), ("Images/Coin_3", 14, 144)];

/// Adds the four coin textures to a UI `Assets` table (the sizes of `COIN_TEXTURES`).
pub fn add_coin_textures(assets: &mut Assets) {
    for (name, w, h) in COIN_TEXTURES {
        assets.add(name, w, h);
    }
}

/// `CoinSlot.FadeAnimKeys` (21 keys).
pub const FADE_ANIM_KEYS: [f32; 21] = [
    0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.0, 1.0, //
    1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, //
    1.0,
];

/// `CoinSlot.TextAnimKeys` (17 keys).
pub const TEXT_ANIM_KEYS: [f32; 17] = [
    1.0, 1.0107, 1.0391, 1.0791, 1.125, 1.1709, 1.2109, 1.2393, 1.25, 1.2393, //
    1.2109, 1.1709, 1.125, 1.0791, 1.0391, 1.0107, 1.0,
];

/// `CoinSlot.JumpAnimKeys` (25 keys).
pub const JUMP_ANIM_KEYS: [f32; 25] = [
    0.0, 0.23748, 0.43408, 0.59366, 0.72007, 0.81717, 0.88881, 0.93885, 0.97115, 0.98955, //
    0.99793, 1.0, 1.0, 1.0, 0.99793, 0.98955, 0.97115, 0.93885, 0.88881, 0.81717, //
    0.72007, 0.59366, 0.43408, 0.23748, 0.0,
];

/// `CoinSlot.JumpApex`.
pub const JUMP_APEX: i32 = 12;
/// `CoinSlot.JumpTrigger_TextAnimRangeStart` / `End`: a stack change while the text animation is in this range starts a jump.
pub const JUMP_TRIGGER_TEXT_ANIM_RANGE_START: i32 = 9;
pub const JUMP_TRIGGER_TEXT_ANIM_RANGE_END: i32 = 13;
/// `CoinSlot.ItemSlotCoinJumpScale`.
pub const ITEM_SLOT_COIN_JUMP_SCALE: f32 = 10.0;
/// `CoinSlot.SavingsCoinJumpScale`.
pub const SAVINGS_COIN_JUMP_SCALE: f32 = 10.0;
/// `CoinSlot.JumpAnimHoldTime`.
pub const JUMP_ANIM_HOLD_TIME: i32 = 12;
/// `CoinSlot.SpinAnimRangeStart` / `End`: the spin runs while the jump frame is in this range.
pub const SPIN_ANIM_RANGE_START: i32 = 9;
pub const SPIN_ANIM_RANGE_END: i32 = 13;
/// The spin frame wraps at this count (`(SpinAnimFrame + 1) % 14`).
pub const SPIN_ANIM_MODULO: i32 = 14;
/// `Savings` length (`CoinSlot.Savings = new CoinEntry[4]`).
pub const SAVINGS_LEN: usize = 4;
/// `InventoryEntries` length (`CoinSlot.InventoryEntries = new CoinEntry[59]`): slots 0-58, contexts 0-2.
pub const INVENTORY_LEN: usize = 59;
/// `ChestEntries` length (`CoinSlot.ChestEntries = new CoinEntry[200]`): slots 0-199, contexts 3-4 (8d5a).
pub const CHEST_LEN: usize = 200;
/// `ItemID` of the 'Coins' item type that vanilla tests literally in `UpdateState` (`Type == 3817`).
const TYPE_3817: i32 = 3817;

/// `CoinSlot.CoinDrawState` (the values the draw of a coin slot reads).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoinDrawState {
    pub coin_anim_frame: i32,
    pub coin_y_offset: f32,
    pub stack_text_scale: f32,
    pub stack_text_draw_fade_overload: f32,
    pub fade_item: i32,
    pub fade_scale: f32,
}

impl Default for CoinDrawState {
    /// The state vanilla writes for a context without coin animation (`UpdateDrawState`, default branch).
    fn default() -> Self {
        CoinDrawState {
            coin_anim_frame: 0,
            coin_y_offset: 0.0,
            stack_text_scale: 1.0,
            stack_text_draw_fade_overload: -1.0,
            fade_item: 0,
            fade_scale: 1.0,
        }
    }
}

/// The item a slot holds, as far as the coin animation reads it (`item.type`, `item.stack`): the same row type as the custom
/// currency rules in `terraria_rs::player::custom_currency`.
pub use terraria_rs::player::custom_currency::CurrencyItem as CoinItem;

/// `CoinSlot.CoinEntry` (a private struct in vanilla; one per slot).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CoinEntry {
    pub item_type: i32,
    pub stack: i32,
    pub text_anim_frame: i32,
    pub jump_anim_frame: i32,
    pub spin_anim_frame: i32,
    pub draw_active: i32,
    pub jump_anim_hold: i32,
    pub fade_item_type: i32,
    /// Frames in which a change of the item is the answer to the player's own click: the game resets the slot for it
    /// (`CoinSlot.ForceSlotState`), and the answer comes a few frames after the click.
    pub quiet: i32,
}

/// How long the answer to a click may take, in frames.
const QUIET: i32 = 30;

fn is_common_coin(item_type: i32) -> bool {
    COMMON_COIN.get(item_type) != 0
}

impl CoinEntry {
    /// `CoinEntry.ForceState`: the slot's coin state is reset to the item (the animation counters go to 0; `draw_active`
    /// is not touched, as in vanilla).
    pub fn force_state(&mut self, item_type: i32, item_stack: i32) {
        self.item_type = item_type;
        self.stack = item_stack;
        self.text_anim_frame = 0;
        self.jump_anim_frame = 0;
        self.jump_anim_hold = 0;
        self.spin_anim_frame = 0;
        self.fade_item_type = 0;
    }

    /// `CoinEntry.UpdateState`: called once per draw of the slot (`ItemSlot.Draw`, contexts 0-2), with the item in it.
    /// `jump_scale` is `ItemSlotCoinJumpScale` or `SavingsCoinJumpScale`.
    pub fn update_state(&mut self, item_type: i32, item_stack: i32, jump_scale: f32) -> CoinDrawState {
        if self.quiet > 0 && (self.item_type, self.stack) != (item_type, item_stack) {
            self.force_state(item_type, item_stack);
        }
        if self.item_type != item_type || self.draw_active == 0 {
            let mut flag = true;
            if item_type != 0 && self.fade_item_type == item_type && self.draw_active != 0 {
                flag = false;
            }
            if item_type == 0 && self.draw_active != 0 && is_common_coin(self.item_type) {
                self.fade_item_type = self.item_type;
            } else {
                self.fade_item_type = 0;
            }
            if self.fade_item_type != 0 {
                flag = false;
            }
            self.item_type = item_type;
            if self.draw_active == 0 {
                self.stack = item_stack;
            }
            if flag {
                self.text_anim_frame = 0;
                self.jump_anim_frame = 0;
                self.jump_anim_hold = 0;
                self.spin_anim_frame = 0;
            }
        }
        self.draw_active = 2;

        if is_common_coin(self.item_type) || self.item_type == TYPE_3817 || self.fade_item_type != 0 {
            if self.stack != item_stack {
                self.stack = item_stack;
                if self.text_anim_frame == 0 {
                    self.text_anim_frame = TEXT_ANIM_KEYS.len() as i32 - 1;
                }
            }
            if self.text_anim_frame >= JUMP_TRIGGER_TEXT_ANIM_RANGE_START && self.text_anim_frame <= JUMP_TRIGGER_TEXT_ANIM_RANGE_END {
                self.jump_anim_hold = JUMP_ANIM_HOLD_TIME;
                if self.jump_anim_frame == 0 {
                    self.jump_anim_frame = JUMP_ANIM_KEYS.len() as i32 - 1;
                }
            }
        }

        let mut out = CoinDrawState::default();
        out.stack_text_scale = TEXT_ANIM_KEYS[self.text_anim_frame as usize];
        out.coin_y_offset = JUMP_ANIM_KEYS[self.jump_anim_frame as usize] * jump_scale;
        out.coin_anim_frame = self.spin_anim_frame / 2;
        out.fade_item = self.fade_item_type;
        out.fade_scale = 1.0;
        if self.fade_item_type != 0 {
            out.stack_text_draw_fade_overload = self.fade_overload();
            out.fade_scale = out.stack_text_draw_fade_overload;
        } else if self.stack == 1 && (self.text_anim_frame > 0 || self.jump_anim_frame != 0) {
            out.stack_text_draw_fade_overload = self.fade_overload();
        } else {
            out.stack_text_draw_fade_overload = -1.0;
        }
        out
    }

    /// The `stackTextDrawFadeOverload` value of vanilla's two branches (the same expression in both).
    fn fade_overload(&self) -> f32 {
        if self.text_anim_frame > 0 || self.jump_anim_frame >= JUMP_APEX || self.jump_anim_frame as usize >= FADE_ANIM_KEYS.len() {
            1.0
        } else {
            FADE_ANIM_KEYS[self.jump_anim_frame as usize]
        }
    }

    /// `CoinEntry.UpdateAnim`: one animation step per frame (`CoinSlot.UpdateSlotAnims`).
    pub fn update_anim(&mut self) {
        self.quiet = (self.quiet - 1).max(0);
        if self.draw_active > 0 {
            self.draw_active -= 1;
        }
        if self.fade_item_type > 0 && self.jump_anim_frame == 0 && self.text_anim_frame == 0 {
            self.fade_item_type = 0;
        }
        if self.text_anim_frame > 0 {
            self.text_anim_frame -= 1;
        }
        if self.jump_anim_hold > 0 {
            self.jump_anim_hold -= 1;
        }
        if self.jump_anim_frame > 0 {
            if self.jump_anim_hold > 0 {
                if self.jump_anim_frame != JUMP_APEX {
                    if self.jump_anim_frame < JUMP_APEX {
                        self.jump_anim_frame = JUMP_APEX + JUMP_APEX - self.jump_anim_frame;
                    }
                    self.jump_anim_frame -= 1;
                }
            } else {
                self.jump_anim_frame -= 1;
            }
        }
        if self.jump_anim_frame >= SPIN_ANIM_RANGE_START && self.jump_anim_frame <= SPIN_ANIM_RANGE_END {
            self.spin_anim_frame = (self.spin_anim_frame + 1) % SPIN_ANIM_MODULO;
        } else if self.spin_anim_frame != 0 {
            self.spin_anim_frame = (self.spin_anim_frame + 1) % SPIN_ANIM_MODULO;
        }
    }
}

/// The coin state the client keeps (decision 53): `CoinSlot.InventoryEntries`, `CoinSlot.ChestEntries` (8d5a) and `CoinSlot.Savings`.
#[derive(Clone, Debug, PartialEq)]
pub struct CoinSlotState {
    pub inventory: [CoinEntry; INVENTORY_LEN],
    pub chest: [CoinEntry; CHEST_LEN],
    pub savings: [CoinEntry; SAVINGS_LEN],
    /// `CoinSlot.Custom` (8g10c): one entry per custom currency, keyed by its coin item id (`CoinSlot.UpdateCustom`). Created on
    /// the first draw of the currency, as vanilla's `CoinEntryRef` dictionary.
    pub custom: BTreeMap<i32, CoinEntry>,
}

impl Default for CoinSlotState {
    fn default() -> Self {
        CoinSlotState {
            inventory: [CoinEntry::default(); INVENTORY_LEN],
            chest: [CoinEntry::default(); CHEST_LEN],
            savings: [CoinEntry::default(); SAVINGS_LEN],
            custom: BTreeMap::new(),
        }
    }
}

impl CoinSlotState {
    /// `CoinSlot.UpdateSavings(slot, count)`: the coin state of a savings line (`Savings[slot]`, type `71 + slot`).
    pub fn update_savings(&mut self, slot: usize, count: i32) -> CoinDrawState {
        self.savings[slot].update_state(71 + slot as i32, count, SAVINGS_COIN_JUMP_SCALE)
    }

    /// `CoinSlot.UpdateCustom(customCurrencyID, count)` (8g10c): the custom currency's coin state, savings jump scale.
    pub fn update_custom(&mut self, coin_item: i32, count: i32) -> CoinDrawState {
        self.custom.entry(coin_item).or_default().update_state(coin_item, count, SAVINGS_COIN_JUMP_SCALE)
    }

    /// `CoinSlot.UpdateSlotAnims`: one step for every entry held here, once per frame (`Main.Draw`, Main.cs 45869).
    /// The vanilla order is Savings, then the chest entries, then the inventory entries, then the custom entries.
    pub fn update_slot_anims(&mut self) {
        for e in self.savings.iter_mut() {
            e.update_anim();
        }
        for e in self.chest.iter_mut() {
            e.update_anim();
        }
        for e in self.inventory.iter_mut() {
            e.update_anim();
        }
        for e in self.custom.values_mut() {
            e.update_anim();
        }
    }

    /// `CoinSlot.ForceSlotState(slot, context, item)`: reset of a slot's coin animation, called by the slot clicks. Contexts
    /// 0-2 reset `InventoryEntries[slot]`, contexts 3-4 reset `ChestEntries[slot]` (8d5a). The reset reaches the client as an
    /// effect message from the sim (decision 54, part 8d3d), not from this call.
    pub fn force_slot_state(&mut self, slot: usize, context: i32, item: CoinItem) {
        match context {
            0..=2 => self.inventory[slot].force_state(item.item_type, item.stack),
            3 | 4 => self.chest[slot].force_state(item.item_type, item.stack),
            _ => {}
        }
    }

    /// The player clicked this slot: what changes in it now does not animate.
    pub fn clicked(&mut self, slot: usize, context: i32) {
        let entries: &mut [CoinEntry] = match context {
            0..=2 => &mut self.inventory,
            3 | 4 => &mut self.chest,
            _ => return,
        };
        if let Some(e) = entries.get_mut(slot) {
            e.quiet = QUIET;
        }
    }

    /// Loot All, and another chest (`ItemSlot.SetGlowForChest`): the same for every slot of the chest.
    pub fn chest_replaced(&mut self) {
        self.chest.iter_mut().for_each(|e| e.quiet = QUIET);
    }

    /// `CoinSlot.UpdateDrawState(slot, context, item)`: called on every `ItemSlot.Draw` (contexts 0-4, ItemSlot.cs 2333),
    /// air slots included. Other contexts return the default state.
    pub fn update_draw_state(&mut self, slot: usize, context: i32, item: CoinItem) -> CoinDrawState {
        match context {
            0..=2 => self.inventory[slot].update_state(item.item_type, item.stack, ITEM_SLOT_COIN_JUMP_SCALE),
            3 | 4 => self.chest[slot].update_state(item.item_type, item.stack, ITEM_SLOT_COIN_JUMP_SCALE),
            _ => CoinDrawState::default(),
        }
    }
}

/// The coin-state reset the sim queues for a `CoinSlot.ForceSlotState(slot, context, item)` (plan 70, 8d3d, decision 54):
/// effect source `FX_PLAYER`, kind `PLAYER_FX_COIN_STATE`, ints `[slot, context, item type, stack]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoinStateReset {
    pub slot: i32,
    pub context: i32,
    pub item: CoinItem,
}

/// Decodes a coin-state reset from an effect; `None` for any other effect. Every context decodes; [`apply_coin_state_effect`]
/// decides what applies.
pub fn decode_coin_state_effect(e: &Effect) -> Option<CoinStateReset> {
    let (source, kind) = ({ e.source }, { e.kind });
    if source != FX_PLAYER || kind != PLAYER_FX_COIN_STATE {
        return None;
    }
    let ints = { e.ints };
    Some(CoinStateReset { slot: ints[0], context: ints[1], item: CoinItem { item_type: ints[2], stack: ints[3] } })
}

/// Applies a coin-state reset to the client's coin state (`CoinSlotState::force_slot_state`). Returns whether it applied:
/// contexts 0-2 with a slot inside `InventoryEntries`, and contexts 3-4 with a slot inside `ChestEntries` (8d5a), do; a slot
/// outside its table and any other effect do not, and leave the state as it is.
pub fn apply_coin_state_effect(state: &mut CoinSlotState, e: &Effect) -> bool {
    let Some(r) = decode_coin_state_effect(e) else {
        return false;
    };
    let len = match r.context {
        0..=2 => INVENTORY_LEN as i32,
        3 | 4 => CHEST_LEN as i32,
        _ => return false,
    };
    if !(0..len).contains(&r.slot) {
        return false;
    }
    state.force_slot_state(r.slot as usize, r.context, r.item);
    true
}

/// Applies one tick's client-effect rows (plan 70 8d3d, decision 56: the section rows from
/// `trs_client::entities::client_effects_of`) in order: the coin-state resets through [`apply_coin_state_effect`] and the glow
/// rows (plan 70 8d5e, decision 69) through [`apply_set_glow_effect`]. Returns how many applied. Each kind is its own row, so one
/// row reaches at most one of the two.
pub fn apply_client_effects(coin: &mut CoinSlotState, glow: &mut GlowState, effects: &[Effect]) -> usize {
    effects.iter().filter(|e| apply_coin_state_effect(coin, e) || apply_set_glow_effect(glow, e)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A coin that is gone fades out and is gone for good; after a click it is gone at once.
    #[test]
    fn a_coin_that_is_gone_does_not_stay() {
        let mut s = CoinSlotState::default();
        let mut frame = |s: &mut CoinSlotState, t, n| {
            let d = s.update_draw_state(4, 3, coin(t, n));
            s.update_slot_anims();
            d.fade_item
        };
        frame(&mut s, 72, 5);
        assert_eq!(frame(&mut s, 0, 0), 72);
        let frames = (0..200).take_while(|_| frame(&mut s, 0, 0) != 0).count();
        assert!((10..60).contains(&frames), "{frames}");
        for by_hand in [true, false] {
            frame(&mut s, 72, 5);
            if by_hand { s.clicked(4, 3) } else { s.chest_replaced() }
            // The answer comes two frames later.
            frame(&mut s, 72, 5);
            assert_eq!([frame(&mut s, 72, 5), frame(&mut s, 0, 0), frame(&mut s, 0, 0)], [0; 3]);
        }
    }

    fn coin(t: i32, s: i32) -> CoinItem {
        CoinItem { item_type: t, stack: s }
    }

    /// One frame as vanilla runs it: `UpdateSlotAnims` (Main.Draw), then the slot's `UpdateDrawState` (ItemSlot.Draw).
    /// A frame without the draw lets `draw_active` reach 0, and the next draw resets the animation (vanilla's rule).
    fn frame(e: &mut CoinEntry, t: i32, s: i32) -> CoinDrawState {
        e.update_anim();
        e.update_state(t, s, ITEM_SLOT_COIN_JUMP_SCALE)
    }

    #[test]
    fn tables_have_the_vanilla_lengths_and_end_keys() {
        assert_eq!(FADE_ANIM_KEYS.len(), 21);
        assert_eq!(TEXT_ANIM_KEYS.len(), 17);
        assert_eq!(JUMP_ANIM_KEYS.len(), 25);
        // first, middle and last keys, read from CoinSlot.cs
        assert_eq!(FADE_ANIM_KEYS[0], 0.3);
        assert_eq!(FADE_ANIM_KEYS[7], 1.0);
        assert_eq!(FADE_ANIM_KEYS[20], 1.0);
        assert_eq!(TEXT_ANIM_KEYS[0], 1.0);
        assert_eq!(TEXT_ANIM_KEYS[8], 1.25);
        assert_eq!(TEXT_ANIM_KEYS[16], 1.0);
        assert_eq!(JUMP_ANIM_KEYS[0], 0.0);
        assert_eq!(JUMP_ANIM_KEYS[12], 1.0);
        assert_eq!(JUMP_ANIM_KEYS[23], 0.23748);
        assert_eq!(JUMP_ANIM_KEYS[24], 0.0);
    }

    #[test]
    fn first_stack_change_starts_text_anim_at_last_key_and_steps_down() {
        // Coin 71 with stack 1 is drawn once (draw_active 2), then the stack goes to 2.
        let mut e = CoinEntry::default();
        let d0 = e.update_state(71, 1, ITEM_SLOT_COIN_JUMP_SCALE);
        assert_eq!(d0.stack_text_scale, 1.0);
        assert_eq!(e.draw_active, 2);
        // Stack changed: the text animation starts at its last key (16), which is 1.0.
        let d1 = e.update_state(71, 2, ITEM_SLOT_COIN_JUMP_SCALE);
        assert_eq!(e.text_anim_frame, 16);
        assert_eq!(d1.stack_text_scale, 1.0);
        // Walk down to the middle key (8, 1.25): 8 frames, each with its draw.
        let mut d2 = d1;
        for _ in 0..8 {
            d2 = frame(&mut e, 71, 2);
        }
        assert_eq!(e.text_anim_frame, 8);
        assert_eq!(d2.stack_text_scale, 1.25);
        // Walk to the first key: 8 more frames reach 0, where the key is 1.0.
        let mut d3 = d2;
        for _ in 0..8 {
            d3 = frame(&mut e, 71, 2);
        }
        assert_eq!(e.text_anim_frame, 0);
        assert_eq!(d3.stack_text_scale, 1.0);
    }

    #[test]
    fn stack_change_in_the_jump_trigger_range_starts_the_jump() {
        let mut e = CoinEntry::default();
        e.update_state(71, 1, ITEM_SLOT_COIN_JUMP_SCALE);
        e.update_state(71, 2, ITEM_SLOT_COIN_JUMP_SCALE); // text 16
        // Three frames: text 13, which is inside the trigger range 9..=13 (the draw of the third frame sees it).
        for _ in 0..2 {
            frame(&mut e, 71, 2);
        }
        assert_eq!(e.text_anim_frame, 14);
        assert_eq!(e.jump_anim_frame, 0);
        let d = frame(&mut e, 71, 2);
        assert_eq!(e.text_anim_frame, 13);
        assert_eq!(e.jump_anim_hold, JUMP_ANIM_HOLD_TIME);
        assert_eq!(e.jump_anim_frame, 24);
        assert_eq!(d.coin_y_offset, 0.0); // JUMP[24] * 10
    }

    #[test]
    fn jump_step_moves_down_and_the_y_offset_is_the_key_times_scale() {
        let mut e = CoinEntry { item_type: 71, stack: 2, draw_active: 2, jump_anim_frame: 24, jump_anim_hold: 0, ..Default::default() };
        let d = frame(&mut e, 71, 2); // no hold: 24 -> 23
        assert_eq!(e.jump_anim_frame, 23);
        // JUMP[23] = 0.23748, times the scale 10 (f32)
        assert_eq!(d.coin_y_offset, 0.23748f32 * 10.0f32);
    }

    #[test]
    fn jump_holds_at_the_apex_while_the_hold_runs() {
        // At the apex (12) with the hold running, the frame does not move.
        let mut e = CoinEntry { jump_anim_frame: JUMP_APEX, jump_anim_hold: 3, ..Default::default() };
        e.update_anim();
        assert_eq!(e.jump_anim_hold, 2);
        assert_eq!(e.jump_anim_frame, 12);
        // Below the apex with the hold running: the frame is mirrored above the apex (12 + 12 - 5 = 19), then steps down.
        let mut f = CoinEntry { jump_anim_frame: 5, jump_anim_hold: 3, ..Default::default() };
        f.update_anim();
        assert_eq!(f.jump_anim_frame, 18);
    }

    #[test]
    fn spin_runs_in_the_jump_range_and_wraps_at_14() {
        // Jump frame 11 is inside 9..=13: the spin steps 0 -> 1.
        let mut e = CoinEntry { jump_anim_frame: 11, ..Default::default() };
        e.update_anim();
        assert_eq!(e.spin_anim_frame, 1);
        // Spin 13 outside the range (jump 0) still steps, and wraps to 0.
        let mut f = CoinEntry { spin_anim_frame: 13, jump_anim_frame: 0, ..Default::default() };
        f.update_anim();
        assert_eq!(f.spin_anim_frame, 0);
        // The draw reads spin / 2.
        let mut g = CoinEntry { item_type: 71, stack: 1, draw_active: 2, spin_anim_frame: 9, ..Default::default() };
        let d = g.update_state(71, 1, ITEM_SLOT_COIN_JUMP_SCALE);
        assert_eq!(d.coin_anim_frame, 4);
    }

    #[test]
    fn emptying_a_coin_starts_the_fade_and_the_fade_clears_after_the_text_runs_out() {
        let mut e = CoinEntry::default();
        e.update_state(71, 1, ITEM_SLOT_COIN_JUMP_SCALE); // coin on screen, draw_active 2
        // The slot empties: the coin becomes the fading item.
        let d = e.update_state(0, 0, ITEM_SLOT_COIN_JUMP_SCALE);
        assert_eq!(e.fade_item_type, 71);
        assert_eq!(d.fade_item, 71);
        assert_eq!(e.text_anim_frame, 16);
        assert_eq!(d.stack_text_draw_fade_overload, 1.0); // text > 0
        assert_eq!(d.fade_scale, 1.0);
        // The fade stays for 16 steps (the text counts down to 0), and clears on the 17th.
        for _ in 0..16 {
            e.update_anim();
        }
        assert_eq!(e.text_anim_frame, 0);
        assert_eq!(e.fade_item_type, 71);
        e.update_anim();
        assert_eq!(e.fade_item_type, 0);
    }

    #[test]
    fn fade_overload_reads_the_fade_keys_when_text_and_jump_are_at_rest() {
        // Fading, text 0, jump frame 3 (< apex, < 21): FADE[3] = 0.6 is the overload and the fade scale.
        let mut e = CoinEntry { item_type: 0, stack: 0, fade_item_type: 71, draw_active: 2, jump_anim_frame: 3, ..Default::default() };
        let d = e.update_state(0, 0, ITEM_SLOT_COIN_JUMP_SCALE);
        assert_eq!(d.stack_text_draw_fade_overload, 0.6);
        assert_eq!(d.fade_scale, 0.6);
    }

    #[test]
    fn single_coin_at_rest_has_no_overload() {
        let mut e = CoinEntry::default();
        e.update_state(71, 1, ITEM_SLOT_COIN_JUMP_SCALE);
        let d = e.update_state(71, 1, ITEM_SLOT_COIN_JUMP_SCALE);
        assert_eq!(d.stack_text_draw_fade_overload, -1.0);
        assert_eq!(d.fade_scale, 1.0);
        assert_eq!(d.fade_item, 0);
    }

    #[test]
    fn force_state_resets_the_animation_and_keeps_draw_active() {
        let mut e = CoinEntry {
            item_type: 72,
            stack: 9,
            text_anim_frame: 5,
            jump_anim_frame: 7,
            spin_anim_frame: 3,
            draw_active: 2,
            jump_anim_hold: 4,
            fade_item_type: 71,
            quiet: 0,
        };
        e.force_state(73, 4);
        assert_eq!(e, CoinEntry { item_type: 73, stack: 4, draw_active: 2, ..Default::default() });
    }

    #[test]
    fn slot_state_force_and_update_by_context() {
        let mut s = CoinSlotState::default();
        // Context 0 (inventory) is held; the force sets type and stack and resets the text animation.
        s.inventory[50].text_anim_frame = 7;
        s.force_slot_state(50, 1, coin(74, 3));
        assert_eq!(s.inventory[50].item_type, 74);
        assert_eq!(s.inventory[50].stack, 3);
        assert_eq!(s.inventory[50].text_anim_frame, 0);
        // Contexts 3 and 4 (chests) reset `ChestEntries`, not the inventory state.
        s.force_slot_state(5, 3, coin(71, 1));
        s.force_slot_state(6, 4, coin(72, 2));
        assert_eq!(s.inventory[5], CoinEntry::default());
        assert_eq!((s.chest[5].item_type, s.chest[5].stack), (71, 1));
        assert_eq!((s.chest[6].item_type, s.chest[6].stack), (72, 2));
        // Draw state of a non-coin context is the default.
        assert_eq!(s.update_draw_state(0, 5, coin(71, 1)), CoinDrawState::default());
        // Context 0 draw: a coin with draw state from the entry.
        let d = s.update_draw_state(10, 0, coin(71, 1));
        assert_eq!(d.stack_text_scale, 1.0);
        assert_eq!(d.stack_text_draw_fade_overload, -1.0);
    }

    #[test]
    fn update_slot_anims_steps_every_held_entry() {
        let mut s = CoinSlotState::default();
        s.savings[2] = CoinEntry { text_anim_frame: 4, draw_active: 2, ..Default::default() };
        s.inventory[58] = CoinEntry { spin_anim_frame: 13, jump_anim_frame: 0, ..Default::default() };
        s.update_slot_anims();
        assert_eq!(s.savings[2].text_anim_frame, 3);
        assert_eq!(s.savings[2].draw_active, 1);
        assert_eq!(s.inventory[58].spin_anim_frame, 0);
    }

    #[test]
    fn savings_use_type_71_plus_slot_and_the_savings_scale() {
        let mut s = CoinSlotState::default();
        let d = s.update_savings(2, 5);
        assert_eq!(s.savings[2].item_type, 73);
        assert_eq!(s.savings[2].stack, 5);
        assert_eq!(d.stack_text_scale, 1.0);
    }

    fn effect(source: u8, kind: u16, ints: [i32; 8]) -> Effect {
        Effect { source, kind, ints, ..Effect::default() }
    }

    fn reset_effect(slot: i32, context: i32, item_type: i32, stack: i32) -> Effect {
        effect(FX_PLAYER, PLAYER_FX_COIN_STATE, [slot, context, item_type, stack, 0, 0, 0, 0])
    }

    #[test]
    fn decode_reads_the_force_slot_state_args_and_skips_other_effects() {
        let r = decode_coin_state_effect(&reset_effect(52, 1, 71, 9)).unwrap();
        assert_eq!(r, CoinStateReset { slot: 52, context: 1, item: coin(71, 9) });
        // The host CALL kind (20, ints[0] = CALL 866) is a different effect and is not decoded here.
        assert!(decode_coin_state_effect(&effect(FX_PLAYER, 20, [866, 1, 52, 1, 71, 9, 0, 0])).is_none());
        // Same kind from another source (NPC) is not a coin reset.
        assert!(decode_coin_state_effect(&effect(1, PLAYER_FX_COIN_STATE, [0; 8])).is_none());
    }

    #[test]
    fn apply_matches_force_slot_state_for_contexts_0_to_2() {
        let mut a = CoinSlotState::default();
        let mut b = CoinSlotState::default();
        for _ in 0..5 {
            a.update_draw_state(3, 1, coin(71, 5));
            b.update_draw_state(3, 1, coin(71, 5));
            a.update_slot_anims();
            b.update_slot_anims();
        }
        assert!(apply_coin_state_effect(&mut a, &reset_effect(3, 1, 72, 2)));
        b.force_slot_state(3, 1, coin(72, 2));
        assert_eq!(a, b);
        assert_eq!(a.inventory[3].item_type, 72);
        assert_eq!(a.inventory[3].stack, 2);
        assert!(apply_coin_state_effect(&mut a, &reset_effect(54, 2, 71, 1)));
        assert!(apply_coin_state_effect(&mut a, &reset_effect(10, 0, 71, 4)));
        assert_eq!((a.inventory[54].item_type, a.inventory[10].stack), (71, 4));
    }

    #[test]
    fn apply_ignores_bad_slots_and_other_effects() {
        let mut s = CoinSlotState::default();
        let before = s.clone();
        assert!(!apply_coin_state_effect(&mut s, &reset_effect(200, 3, 72, 2)));
        assert!(!apply_coin_state_effect(&mut s, &reset_effect(200, 4, 72, 2)));
        assert!(!apply_coin_state_effect(&mut s, &reset_effect(59, 0, 72, 2)));
        assert!(!apply_coin_state_effect(&mut s, &reset_effect(3, 5, 72, 2)));
        assert!(!apply_coin_state_effect(&mut s, &reset_effect(-1, 0, 72, 2)));
        assert!(!apply_coin_state_effect(&mut s, &effect(FX_PLAYER, 20, [866, 1, 3, 1, 72, 2, 0, 0])));
        assert_eq!(s, before);
    }

    #[test]
    fn client_rows_apply_in_order_through_the_section() {
        use terraria_rs::sim::snapshot::pack_client_fx;
        let mut state = CoinSlotState::default();
        let rows = [reset_effect(3, 1, 72, 2), reset_effect(3, 3, 72, 2), reset_effect(54, 2, 71, 1), reset_effect(7, 4, 73, 5)];
        let sec = pack_client_fx(&rows, 0);
        let mut glow = GlowState::new();
        assert_eq!(apply_client_effects(&mut state, &mut glow, &sec.rows), 4, "all four rows apply: contexts 0-2 and 3-4 are held");
        assert_eq!((state.chest[7].item_type, state.chest[7].stack), (73, 5));
        assert_eq!(sec.rows.len(), 4);
    }
}
