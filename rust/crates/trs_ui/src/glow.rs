//! Item slot glow state (plan 70, 8d5e; decision 69: client-kept, carried by the v51 client-effect section as kind 25).
//!
//! Port of the glow arrays of pristine `Terraria/UI/ItemSlot.cs`: `inventoryGlowTime` / `inventoryGlowHue` (58 slots, contexts 0
//! and 2), `inventoryGlowTimeChest` / `inventoryGlowHueChest` (sized by `PrepareForChest`, `ItemSlot.cs` 439-449), `SetGlow` (the
//! chest flag selects the chest arrays; a chest call with a negative hue clears the slot, 466-486) and the per-frame step of
//! `UpdateInterface` (494-516: a glow counts down from 300, its hue is cleared at 0; the chest hue is also cleared while
//! `forceClearGlowsOnChest` is set, and that flag is reset after the chest loop).
//!
//! The sim sends one row per `SetGlow` call (`PLAYER_FX_SET_GLOW`, `player.rs`): ints `[slot, chest flag]`, floats[0] the value.
//! The draw does not read this state yet: `slot.rs` takes the glow as zero (the named gap of the inventory draw, 2287-2296), so
//! the accessors [`GlowState::glow_for`] are for the panels that will pass it.

use terraria_rs::player::{PLAYER_FX_SET_GLOW, PLAYER_FX_SET_GLOW_CLEAR_CHEST};
use terraria_rs::sim::effect::{Effect, FX_PLAYER};

/// `ItemSlot.SetGlow` sets a glow to 300 ticks (`ItemSlot.cs` 477, 483).
pub const GLOW_TIME: i32 = 300;
/// The inventory glow arrays (`ItemSlot.Initialize`, `new int[58]`, `ItemSlot.cs` 331-333).
pub const INVENTORY_GLOW_LEN: usize = 58;

/// The client-kept glow state (decision 69). Chest arrays start empty, as vanilla's do, until [`GlowState::prepare_chest`].
#[derive(Clone, Debug, PartialEq)]
pub struct GlowState {
    inventory_time: Vec<i32>,
    inventory_hue: Vec<f32>,
    chest_time: Vec<i32>,
    chest_hue: Vec<f32>,
    /// `ItemSlot.forceClearGlowsOnChest` (set by `Player.cs` 29020): clears the chest hues in the next step. No effect carries it yet.
    force_clear_chest: bool,
}

impl Default for GlowState {
    fn default() -> Self {
        GlowState {
            inventory_time: vec![0; INVENTORY_GLOW_LEN],
            inventory_hue: vec![0.0; INVENTORY_GLOW_LEN],
            chest_time: Vec::new(),
            chest_hue: Vec::new(),
            force_clear_chest: false,
        }
    }
}

/// A decoded glow row: `ItemSlot.SetGlow(slot, hue, chest)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetGlow {
    pub slot: i32,
    pub chest: bool,
    pub hue: f32,
}

/// A decoded kind 25 row (plan 70 8d5g, decision 71): a `SetGlow`, or the glow-clear flag (`ints[2]` bit 0, slot -1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GlowRow {
    Set(SetGlow),
    /// `ItemSlot.forceClearGlowsOnChest = true`: the next [`GlowState::update`] clears the chest hues.
    ClearChest,
}

/// Decodes a kind 25 row. `ints[1]` is the chest flag (0 or 1); `ints[2]` is 0 for a `SetGlow` row or 1 for the glow-clear flag,
/// which needs `ints[0]` = -1 (no slot). `None` for any other effect or a malformed row.
pub fn decode_glow_effect(e: &Effect) -> Option<GlowRow> {
    let (source, kind) = ({ e.source }, { e.kind });
    if source != FX_PLAYER || kind != PLAYER_FX_SET_GLOW {
        return None;
    }
    let (ints, floats) = ({ e.ints }, { e.floats });
    let chest = match ints[1] {
        0 => false,
        1 => true,
        _ => return None,
    };
    match ints[2] {
        0 => Some(GlowRow::Set(SetGlow { slot: ints[0], chest, hue: floats[0] })),
        PLAYER_FX_SET_GLOW_CLEAR_CHEST if ints[0] == -1 => Some(GlowRow::ClearChest),
        _ => None,
    }
}

/// Decodes a `SetGlow` row; `None` for any other effect, the glow-clear flag, or a malformed row.
pub fn decode_set_glow_effect(e: &Effect) -> Option<SetGlow> {
    match decode_glow_effect(e)? {
        GlowRow::Set(s) => Some(s),
        GlowRow::ClearChest => None,
    }
}

impl GlowState {
    pub fn new() -> Self {
        Self::default()
    }

    /// `ItemSlot.PrepareForChest`: the chest arrays grow to `max_items` (they are never shrunk).
    pub fn prepare_chest(&mut self, max_items: usize) {
        if self.chest_time.len() < max_items {
            self.chest_time.resize(max_items, 0);
            self.chest_hue.resize(max_items, 0.0);
        }
    }

    /// `ItemSlot.SetGlow(index, hue, chest)`. A chest call with a negative hue clears the slot (time 0, hue 0); any other chest
    /// call starts the glow at 300. A non-chest call always starts it at 300 with that hue, as vanilla does. Returns false, and
    /// changes nothing, for a slot outside its array (vanilla would throw there; the chest array is sized by `prepare_chest`).
    pub fn set_glow(&mut self, slot: usize, hue: f32, chest: bool) -> bool {
        if chest {
            let (Some(t), Some(h)) = (self.chest_time.get_mut(slot), self.chest_hue.get_mut(slot)) else {
                return false;
            };
            if hue < 0.0 {
                *t = 0;
                *h = 0.0;
            } else {
                *t = GLOW_TIME;
                *h = hue;
            }
            return true;
        }
        let (Some(t), Some(h)) = (self.inventory_time.get_mut(slot), self.inventory_hue.get_mut(slot)) else {
            return false;
        };
        *t = GLOW_TIME;
        *h = hue;
        true
    }

    /// `ItemSlot.forceClearGlowsOnChest = true`: the next [`GlowState::update`] clears the chest hues.
    pub fn force_clear_chest_glows(&mut self) {
        self.force_clear_chest = true;
    }

    /// The glow of a slot as `(time, hue)`, as the draw reads `inventoryGlowTime[slot]` and `inventoryGlowHue[slot]` (or the chest
    /// arrays). A slot outside its array reads as no glow: `(0, 0.0)`.
    pub fn glow_for(&self, slot: usize, chest: bool) -> (i32, f32) {
        let (times, hues) = if chest { (&self.chest_time, &self.chest_hue) } else { (&self.inventory_time, &self.inventory_hue) };
        match (times.get(slot), hues.get(slot)) {
            (Some(t), Some(h)) => (*t, *h),
            _ => (0, 0.0),
        }
    }

    /// One frame of `ItemSlot.UpdateInterface`'s glow loops (494-516): a glow above 0 counts down by 1; when it reaches 0 its hue
    /// is cleared. The chest loop also clears a hue while `forceClearGlowsOnChest` is set, and the flag is reset after that loop.
    pub fn update(&mut self) {
        for (t, h) in self.inventory_time.iter_mut().zip(self.inventory_hue.iter_mut()) {
            if *t > 0 {
                *t -= 1;
                if *t == 0 {
                    *h = 0.0;
                }
            }
        }
        for (t, h) in self.chest_time.iter_mut().zip(self.chest_hue.iter_mut()) {
            if *t > 0 {
                *t -= 1;
                if *t == 0 || self.force_clear_chest {
                    *h = 0.0;
                }
            }
        }
        self.force_clear_chest = false;
    }
}

/// The glow inputs of one slot draw (plan 70, 8d5f-glow): `ItemSlot.Draw` reads `inventoryGlowTime[slot]` / `Hue[slot]` (contexts 0
/// and 2) or the chest arrays (3, 4, 32), and `Main.invAlpha` (the inventory fade, 180 to 240, `Main.cs` 46692; the caller's value,
/// not kept here). A draw with the default (time 0) is drawn as without a glow.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlotGlow {
    /// `inventoryGlowTime[slot]` (or the chest array's): the ticks left, 0 for no glow.
    pub time: i32,
    /// `inventoryGlowHue[slot]` (or the chest array's): the hue of `Main.hslToRgb`.
    pub hue: f32,
    /// `Main.invAlpha` as the draw sees it (0 to 255 scale, as the vanilla colour multiplies it by `invAlpha / 255`).
    pub inv_alpha: f32,
}

/// The glow state with the caller's `Main.invAlpha`: the value a slot grid or the chest panel takes to draw its glows.
#[derive(Clone, Copy, Debug)]
pub struct GlowInput<'a> {
    pub state: &'a GlowState,
    pub inv_alpha: f32,
}

impl GlowInput<'_> {
    /// The glow of slot `slot` (the inventory arrays for `chest` false, the chest arrays for true).
    pub fn slot_glow(&self, slot: usize, chest: bool) -> SlotGlow {
        let (time, hue) = self.state.glow_for(slot, chest);
        SlotGlow { time, hue, inv_alpha: self.inv_alpha }
    }
}

/// Plan 70 8d5g (decision 71): `Main.invAlpha`, the client-kept inventory fade (approved as a new client-kept value). Vanilla
/// `DrawInterface_24_InterfaceLogic2` (`Main.cs` 46678-46691) steps it once per interface draw: `invAlpha += invDir * 0.2`, then
/// clamped to 240 (with `invDir` -1) and to 180 (with `invDir` 1). It starts at 1.0 with `invDir` 1.0, so the first step gives 180.
/// It needs no other input. `inventoryBack` is `(byte)invAlpha` (the truncation of [`InvAlphaState::back_byte`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InvAlphaState {
    inv_alpha: f32,
    inv_dir: f32,
}

impl Default for InvAlphaState {
    fn default() -> Self {
        InvAlphaState { inv_alpha: 1.0, inv_dir: 1.0 }
    }
}

impl InvAlphaState {
    pub fn new() -> Self {
        Self::default()
    }

    /// One `DrawInterface_24_InterfaceLogic2` step, in vanilla's order (the high clamp first, then the low one).
    pub fn update(&mut self) {
        self.inv_alpha += self.inv_dir * 0.2;
        if self.inv_alpha > 240.0 {
            self.inv_alpha = 240.0;
            self.inv_dir = -1.0;
        }
        if self.inv_alpha < 180.0 {
            self.inv_alpha = 180.0;
            self.inv_dir = 1.0;
        }
    }

    /// `Main.invAlpha` as the draw reads it (0 to 255 scale).
    pub fn value(&self) -> f32 {
        self.inv_alpha
    }

    /// `(byte)Main.invAlpha`: the byte of `inventoryBack` (truncation, as the C# cast).
    pub fn back_byte(&self) -> u8 {
        self.inv_alpha as u8
    }

    /// The glow input of a slot draw: this keeper's `invAlpha` with the glow state.
    pub fn glow_input<'a>(&self, state: &'a GlowState) -> GlowInput<'a> {
        GlowInput { state, inv_alpha: self.inv_alpha }
    }
}

/// Applies a kind 25 row to the glow state: a `SetGlow` row (returns whether its slot is inside its array), or the glow-clear flag
/// (sets `forceClearGlowsOnChest`, returns true). Any other effect leaves the state unchanged.
pub fn apply_set_glow_effect(state: &mut GlowState, e: &Effect) -> bool {
    match decode_glow_effect(e) {
        Some(GlowRow::ClearChest) => {
            state.force_clear_chest_glows();
            true
        }
        Some(GlowRow::Set(g)) => {
            if g.slot < 0 {
                return false;
            }
            state.set_glow(g.slot as usize, g.hue, g.chest)
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::player::PLAYER_FX_COIN_STATE;

    fn glow_row(slot: i32, chest: i32, hue: f32) -> Effect {
        let mut floats = [0.0f32; 16];
        floats[0] = hue;
        Effect { source: FX_PLAYER, entity: 3, kind: PLAYER_FX_SET_GLOW, ints: [slot, chest, 0, 0, 0, 0, 0, 0], floats, ..Effect::default() }
    }

    #[test]
    fn decode_reads_slot_chest_and_value_and_skips_other_rows() {
        assert_eq!(decode_set_glow_effect(&glow_row(12, 1, 0.5)), Some(SetGlow { slot: 12, chest: true, hue: 0.5 }));
        assert_eq!(decode_set_glow_effect(&glow_row(0, 0, -1.0)), Some(SetGlow { slot: 0, chest: false, hue: -1.0 }));
        assert!(decode_set_glow_effect(&glow_row(0, 2, 0.5)).is_none(), "a chest flag other than 0 or 1 is malformed");
        let mut other_source = glow_row(0, 0, 0.5);
        other_source.source = 1;
        assert!(decode_set_glow_effect(&other_source).is_none());
        let coin = Effect { source: FX_PLAYER, kind: PLAYER_FX_COIN_STATE, ..Effect::default() };
        assert!(decode_set_glow_effect(&coin).is_none());
    }

    #[test]
    fn set_glow_follows_vanilla_for_inventory_and_chest() {
        let mut g = GlowState::new();
        assert!(g.set_glow(4, 0.25, false));
        assert_eq!(g.glow_for(4, false), (GLOW_TIME, 0.25));
        // A non-chest call with a negative hue still starts the glow (vanilla sets 300 and the hue).
        assert!(g.set_glow(5, -1.0, false));
        assert_eq!(g.glow_for(5, false), (GLOW_TIME, -1.0));
        g.prepare_chest(40);
        assert!(g.set_glow(7, 0.5, true));
        assert_eq!(g.glow_for(7, true), (GLOW_TIME, 0.5));
        // A chest call with a negative hue clears the slot.
        assert!(g.set_glow(7, -1.0, true));
        assert_eq!(g.glow_for(7, true), (0, 0.0));
    }

    #[test]
    fn the_chest_flag_selects_the_chest_array() {
        let mut g = GlowState::new();
        g.prepare_chest(40);
        assert!(apply_set_glow_effect(&mut g, &glow_row(5, 1, 0.75)));
        assert_eq!(g.glow_for(5, true), (GLOW_TIME, 0.75));
        assert_eq!(g.glow_for(5, false), (0, 0.0), "the inventory array of slot 5 is untouched");
        assert!(apply_set_glow_effect(&mut g, &glow_row(5, 0, 0.1)));
        assert_eq!(g.glow_for(5, false), (GLOW_TIME, 0.1));
        assert_eq!(g.glow_for(5, true), (GLOW_TIME, 0.75), "the chest glow of slot 5 is still set");
    }

    #[test]
    fn slots_outside_their_array_are_not_applied() {
        let mut g = GlowState::new();
        let before = g.clone();
        assert!(!apply_set_glow_effect(&mut g, &glow_row(0, 1, 0.5)), "no chest array before prepare_chest");
        assert!(!apply_set_glow_effect(&mut g, &glow_row(58, 0, 0.5)), "inventory has 58 slots (0-57)");
        assert!(!apply_set_glow_effect(&mut g, &glow_row(-1, 0, 0.5)));
        assert_eq!(g, before);
        g.prepare_chest(40);
        assert!(!apply_set_glow_effect(&mut g, &glow_row(40, 1, 0.5)));
        assert!(apply_set_glow_effect(&mut g, &glow_row(39, 1, 0.5)));
        assert_eq!(g.glow_for(99, true), (0, 0.0), "out of range reads as no glow");
    }

    #[test]
    fn the_per_frame_step_counts_down_and_expires_with_its_hue() {
        let mut g = GlowState::new();
        g.set_glow(2, 0.5, false);
        for _ in 0..(GLOW_TIME - 1) {
            g.update();
        }
        assert_eq!(g.glow_for(2, false), (1, 0.5), "one tick before the end: the hue is still set");
        g.update();
        assert_eq!(g.glow_for(2, false), (0, 0.0), "at 0 the hue is cleared");
        g.update();
        assert_eq!(g.glow_for(2, false), (0, 0.0), "a glow at 0 stays at 0");
    }

    #[test]
    fn the_chest_step_clears_the_hue_on_force_and_resets_the_flag() {
        let mut g = GlowState::new();
        g.prepare_chest(40);
        g.set_glow(9, 0.5, true);
        g.update();
        assert_eq!(g.glow_for(9, true), (GLOW_TIME - 1, 0.5));
        g.force_clear_chest_glows();
        g.update();
        assert_eq!(g.glow_for(9, true), (GLOW_TIME - 2, 0.0), "the forced clear drops the hue, the time keeps counting");
        g.update();
        assert_eq!(g.glow_for(9, true), (GLOW_TIME - 3, 0.0), "the flag was reset after the chest loop");
    }

    #[test]
    fn a_section_of_rows_applies_each_glow_once_through_apply_client_effects() {
        use crate::coin::{apply_client_effects, CoinSlotState};
        use terraria_rs::sim::snapshot::pack_client_fx;
        let mut coin = CoinSlotState::default();
        let mut glow = GlowState::new();
        glow.prepare_chest(40);
        let rows = [glow_row(3, 0, 0.5), glow_row(3, 1, 0.25), glow_row(99, 0, 0.5)];
        let sec = pack_client_fx(&rows, 0);
        assert_eq!(apply_client_effects(&mut coin, &mut glow, &sec.rows), 2, "the slot 99 row does not apply");
        assert_eq!(glow.glow_for(3, false), (GLOW_TIME, 0.5));
        assert_eq!(glow.glow_for(3, true), (GLOW_TIME, 0.25));
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;

    #[test]
    fn glow_input_reads_the_array_the_flag_names_with_the_caller_alpha() {
        let mut g = GlowState::new();
        g.prepare_chest(40);
        assert!(g.set_glow(5, 0.25, false));
        assert!(g.set_glow(5, 0.75, true));
        let input = GlowInput { state: &g, inv_alpha: 200.0 };
        let inv = input.slot_glow(5, false);
        assert_eq!((inv.time, inv.hue, inv.inv_alpha), (GLOW_TIME, 0.25, 200.0));
        let chest = input.slot_glow(5, true);
        assert_eq!((chest.time, chest.hue), (GLOW_TIME, 0.75));
        assert_eq!(input.slot_glow(99, true), SlotGlow { time: 0, hue: 0.0, inv_alpha: 200.0 }, "out of range reads no glow");
    }
}

#[cfg(test)]
mod flag_tests {
    use super::*;
    use terraria_rs::player::PLAYER_FX_COIN_STATE;

    fn row(slot: i32, chest: i32, flag: i32, hue: f32) -> Effect {
        let mut floats = [0.0f32; 16];
        floats[0] = hue;
        Effect { source: FX_PLAYER, entity: 3, kind: PLAYER_FX_SET_GLOW, ints: [slot, chest, flag, 0, 0, 0, 0, 0], floats, ..Effect::default() }
    }

    #[test]
    fn the_flag_row_decodes_only_with_no_slot_and_a_known_flag() {
        assert_eq!(decode_glow_effect(&row(-1, 1, 1, 0.0)), Some(GlowRow::ClearChest));
        assert_eq!(decode_glow_effect(&row(-1, 0, 1, 0.0)), Some(GlowRow::ClearChest), "the chest flag is not read for the clear");
        assert!(decode_glow_effect(&row(4, 1, 1, 0.0)).is_none(), "a flag row with a slot is malformed");
        assert!(decode_glow_effect(&row(-1, 1, 2, 0.0)).is_none(), "an unknown flag bit is malformed");
        assert!(decode_glow_effect(&row(-1, 2, 1, 0.0)).is_none(), "a chest flag other than 0 or 1 is malformed");
        assert_eq!(decode_glow_effect(&row(3, 0, 0, 0.5)), Some(GlowRow::Set(SetGlow { slot: 3, chest: false, hue: 0.5 })));
        assert!(decode_set_glow_effect(&row(-1, 1, 1, 0.0)).is_none(), "the SetGlow decode does not see the flag");
        let coin = Effect { source: FX_PLAYER, kind: PLAYER_FX_COIN_STATE, ints: [-1, 1, 1, 0, 0, 0, 0, 0], ..Effect::default() };
        assert!(decode_glow_effect(&coin).is_none());
    }

    #[test]
    fn the_flag_clears_the_chest_hues_on_the_next_step_and_leaves_the_inventory() {
        let mut g = GlowState::new();
        g.prepare_chest(40);
        assert!(g.set_glow(6, 0.5, true));
        assert!(g.set_glow(6, 0.25, false));
        assert!(apply_set_glow_effect(&mut g, &row(-1, 1, 1, 0.0)), "the flag applies");
        g.update();
        assert_eq!(g.glow_for(6, true), (GLOW_TIME - 1, 0.0), "the chest hue is cleared, the time keeps counting");
        assert_eq!(g.glow_for(6, false), (GLOW_TIME - 1, 0.25), "the inventory glow is untouched");
        g.update();
        assert_eq!(g.glow_for(6, true), (GLOW_TIME - 2, 0.0), "the flag was reset after one step");
    }

    #[test]
    fn a_flag_applies_without_a_chest_array_and_a_malformed_row_changes_nothing() {
        let mut g = GlowState::new();
        let before = g.clone();
        assert!(apply_set_glow_effect(&mut g, &row(-1, 1, 1, 0.0)), "no chest array is needed for the flag");
        assert!(!apply_set_glow_effect(&mut g, &row(4, 1, 1, 0.0)));
        assert!(!apply_set_glow_effect(&mut g, &row(-1, 1, 5, 0.0)));
        g.update();
        assert_eq!(g, before, "only a valid flag changes the state");
    }

    #[test]
    fn inv_alpha_starts_at_180_and_steps_as_vanilla_with_its_clamps() {
        let mut k = InvAlphaState::new();
        assert_eq!(k.value(), 1.0, "vanilla starts at 1");
        k.update();
        assert_eq!(k.value(), 180.0, "1.2 is below 180: clamped to 180 at once");
        assert_eq!(k.back_byte(), 180);
        k.update();
        assert!((k.value() - 180.2).abs() < 1e-4, "the step is +0.2 with invDir 1");
        let mut hit_top = false;
        for _ in 0..1000 {
            k.update();
            let v = k.value();
            assert!((180.0..=240.0).contains(&v), "value {v} is outside 180 to 240");
            if v == 240.0 {
                hit_top = true;
                break;
            }
        }
        assert!(hit_top, "the top is reached and is exactly 240");
        k.update();
        assert!(k.value() < 240.0, "after the top the fade goes down");
        assert_eq!(k.back_byte(), k.value() as u8);
    }

    #[test]
    fn inv_alpha_reverses_at_the_bottom_and_feeds_the_glow_input() {
        let mut k = InvAlphaState::new();
        k.update();
        k.update();
        k.update();
        // Walk down: invDir is -1 only after the top, so the bottom clamp is reached from above; check the keeper ends in range.
        let mut seen_low_again = false;
        let mut prev = k.value();
        for _ in 0..2000 {
            k.update();
            let v = k.value();
            if v == 180.0 && prev > 180.0 {
                seen_low_again = true;
                break;
            }
            prev = v;
        }
        assert!(seen_low_again, "the fade returns to 180 and reverses");
        let g = GlowState::new();
        let input = k.glow_input(&g);
        assert_eq!(input.inv_alpha, k.value());
        assert_eq!(input.slot_glow(0, false).inv_alpha, k.value());
    }
}
