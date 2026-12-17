//! `Main.DrawInterface_26_InterfaceLogic3` (Main.cs 46665, layer "Vanilla: Interface Logic 3") and
//! `Main.DrawInterface_41_InterfaceLogic4` (Main.cs 45933, layer "Vanilla: Interface Logic 4"): the two logic-only layers (no
//! draw). Plan 70, `## 8i follow-up status`. Inputs are the values the layers read; every write vanilla makes is a field of the
//! result (an out event: the caller applies it to the player or the client).

/// What `DrawInterface_26_InterfaceLogic3` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InterfaceLogic3In {
    /// `player[myPlayer].dead`.
    pub dead: bool,
    /// `Main.playerInventory`.
    pub player_inventory: bool,
}

/// What `DrawInterface_26_InterfaceLogic3` writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InterfaceLogic3Out {
    /// `Main.playerInventory` after the layer (false when the player is dead).
    pub player_inventory: bool,
    /// With the inventory closed: `player[myPlayer].chest = -1`.
    pub set_chest_none: bool,
    /// `Main.InGuideCraftMenu = false`.
    pub clear_in_guide_craft_menu: bool,
    /// `Main.InReforgeMenu = false`.
    pub clear_in_reforge_menu: bool,
    /// `NewCraftingUI.Close(quiet: true)`.
    pub close_new_crafting_ui_quiet: bool,
    /// `ItemSlot.ResetInventoryStateCounters()` (`dyeSwapCounter = 0`).
    pub reset_inventory_state_counters: bool,
    /// `Main.hoverItemName = ""` (always).
    pub clear_hover_item_name: bool,
}

/// `DrawInterface_26_InterfaceLogic3`. The layer returns true (the chain goes on).
pub fn interface_logic3(i: InterfaceLogic3In) -> InterfaceLogic3Out {
    let player_inventory = if i.dead { false } else { i.player_inventory };
    let closed = !player_inventory;
    InterfaceLogic3Out {
        player_inventory,
        set_chest_none: closed,
        clear_in_guide_craft_menu: closed,
        clear_in_reforge_menu: closed,
        close_new_crafting_ui_quiet: closed,
        reset_inventory_state_counters: closed,
        clear_hover_item_name: true,
    }
}

/// `DrawInterface_41_InterfaceLogic4`: `npcChatRelease = !mouseRight`. Returns the new `Main.npcChatRelease`.
pub fn interface_logic4(mouse_right: bool) -> bool {
    !mouse_right
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_inventory_keeps_state_and_clears_only_the_hover_name() {
        let o = interface_logic3(InterfaceLogic3In { dead: false, player_inventory: true });
        assert!(o.player_inventory && o.clear_hover_item_name);
        assert!(!o.set_chest_none && !o.clear_in_guide_craft_menu && !o.clear_in_reforge_menu);
        assert!(!o.close_new_crafting_ui_quiet && !o.reset_inventory_state_counters);
    }

    #[test]
    fn closed_inventory_resets_chest_menus_crafting_and_counters() {
        let o = interface_logic3(InterfaceLogic3In { dead: false, player_inventory: false });
        assert!(!o.player_inventory);
        assert!(o.set_chest_none && o.clear_in_guide_craft_menu && o.clear_in_reforge_menu);
        assert!(o.close_new_crafting_ui_quiet && o.reset_inventory_state_counters && o.clear_hover_item_name);
    }

    #[test]
    fn death_closes_the_inventory_first() {
        let o = interface_logic3(InterfaceLogic3In { dead: true, player_inventory: true });
        assert!(!o.player_inventory && o.set_chest_none && o.close_new_crafting_ui_quiet);
    }

    #[test]
    fn logic4_is_the_inverse_of_mouse_right() {
        assert!(!interface_logic4(true));
        assert!(interface_logic4(false));
    }
}
