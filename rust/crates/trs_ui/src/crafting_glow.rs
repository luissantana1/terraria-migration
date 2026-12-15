//! Plan 70, 8d6b: the crafting glow of the carried item (GameContent/CraftingEffects.cs 9-47: `_mouseItemGlow` and
//! `_justCraftedItemType`). Client-kept (decision 73, no snapshot field, no bump).
//!
//! Set by the craft (`OnCraft`, `CraftingRequests.cs` 119; the craft command is 8d6c): the crafted type is remembered, and a
//! non-quick craft sets the glow to 1. Decayed once per update step by 0.035 while it is above 0 (`CraftingEffects.Update`, called in
//! `Main.cs` 17235 after `ItemSlot.UpdateInterface`). Read by the carried item's draw: `ItemSlot.cs` 2508-2530 under
//! `Main.DoGlowingMouseItemDraw` (`Main.cs` 46125, the cursor draw in context 21). The glow is NOT a grid-cell glow: the
//! brief's "grid glow" is the carried item's, and that draw is the cursor layer (8e1), not ported here (slot.rs `MouseGlow`).

/// `CraftingEffects`' two statics. The default is vanilla's start: no glow, type 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CraftingGlow {
    mouse_item_glow: f32,
    just_crafted_type: i32,
}

impl CraftingGlow {
    /// `OnCraft(recipe, quickCraft)`: `_justCraftedItemType = createItem.type`; `_mouseItemGlow = 1` unless the craft was quick.
    pub fn on_craft(&mut self, created_type: i32, quick_craft: bool) {
        self.just_crafted_type = created_type;
        if !quick_craft {
            self.mouse_item_glow = 1.0;
        }
    }

    /// `CraftingEffects.Update()`: the glow falls by 0.035 per step while it is above 0 (the value may end below 0).
    pub fn update(&mut self) {
        if self.mouse_item_glow > 0.0 {
            self.mouse_item_glow -= 0.035;
        }
    }

    /// `GetGlow(cursorItem)`: the glow when the carried item is the crafted type and the glow is above 0, else 0.
    pub fn get_glow(&self, cursor_type: i32) -> f32 {
        if self.mouse_item_glow <= 0.0 || self.just_crafted_type != cursor_type {
            0.0
        } else {
            self.mouse_item_glow
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_craft_glows_the_crafted_type_and_decays() {
        let mut g = CraftingGlow::default();
        assert_eq!(g.get_glow(0), 0.0, "no glow at the start");
        g.on_craft(73, false);
        assert_eq!(g.get_glow(73), 1.0);
        assert_eq!(g.get_glow(74), 0.0, "another carried item does not glow");
        g.update();
        assert!((g.get_glow(73) - 0.965).abs() < 1e-6);
    }

    #[test]
    fn the_glow_ends_after_29_steps_and_stays_off() {
        let mut g = CraftingGlow::default();
        g.on_craft(73, false);
        for _ in 0..28 {
            g.update();
        }
        assert!(g.get_glow(73) > 0.0, "after 28 steps the glow is 0.02");
        g.update();
        assert_eq!(g.get_glow(73), 0.0, "after 29 steps it is below 0");
        g.update();
        assert_eq!(g.get_glow(73), 0.0);
    }

    #[test]
    fn a_quick_craft_remembers_the_type_but_does_not_glow() {
        let mut g = CraftingGlow::default();
        g.on_craft(73, true);
        assert_eq!(g.get_glow(73), 0.0);
    }
}
