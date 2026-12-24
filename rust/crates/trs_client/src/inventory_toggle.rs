//! Plan 72, 10a.9 follow-up item 1 (2026-12-19): the client-kept `Main.playerInventory` that the inventory layer, the hotbar,
//! the bestiary button and the other gates read.
//!
//! Why it exists: the host's flag is set only by the host's own `Player.ToggleInv` (the Escape key's `IN_INV` trigger, Main.cs
//! 17542-17561) and by the chest, shop and NPC opens. The up-frame input channel is not applied by the host until 10a.11, so
//! an Escape press never reached the host and the inventory (and with it the bestiary button) stayed closed live.
//!
//! What this module does (the native toggle, vanilla's `ToggleInv` last step, Player.cs 5045-5076):
//! - an Escape press that no window takes (and no host talk or NPC chat is open) opens the inventory (sound 10) or closes it
//!   (sound 11); `OpenInventory`/the close branch;
//! - the host's flag is copied on each change of the host value (chest, shop and NPC opens are host-side, so the edge is the
//!   host's own decision);
//! - the bestiary and achievements closes set the flag (`IngameFancyUI.Close` sets `playerInventory`, bestiary_client.rs).
//!
//! What it does NOT do (owed to 10a.11): the host's `ToggleInv` steps 6-9 (NPC talk, sign, clothes, crafting window) and the
//! host's own `playerInventory`, which stays at the host's value until the input channel is applied there.

/// The sound ids vanilla plays for the inventory's open and close (`OpenInventory` 10, the close branch 11).
pub const SOUND_OPEN: u16 = 10;
pub const SOUND_CLOSE: u16 = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct InventoryToggle {
    open: bool,
    host_prev: bool,
}

impl InventoryToggle {
    /// `Main.playerInventory` as the client keeps it.
    pub fn open(&self) -> bool {
        self.open
    }

    /// Copies the host's flag on a change of the host value (the edge), and keeps the client's value otherwise.
    pub fn sync_host(&mut self, host: bool) {
        if host != self.host_prev {
            self.open = host;
            self.host_prev = host;
        }
    }

    /// `ToggleInv`'s inventory step: closed opens (sound 10), open closes (sound 11). Returns the sound id.
    pub fn escape_toggle(&mut self) -> u16 {
        self.open = !self.open;
        if self.open { SOUND_OPEN } else { SOUND_CLOSE }
    }

    /// `IngameFancyUI.Close` (bestiary, achievements): `playerInventory` is set.
    pub fn fancy_closed(&mut self) {
        self.open = true;
    }

    /// `IngameFancyUI.OpenUIState`: a page closes the inventory while it is open.
    pub fn fancy_opened(&mut self) {
        self.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_escape_press_opens_then_closes_with_vanilla_sounds() {
        let mut t = InventoryToggle::default();
        assert!(!t.open());
        assert_eq!(t.escape_toggle(), SOUND_OPEN, "OpenInventory plays sound 10");
        assert!(t.open());
        assert_eq!(t.escape_toggle(), SOUND_CLOSE, "the close branch plays sound 11");
        assert!(!t.open());
    }

    #[test]
    fn a_host_edge_copies_the_host_value_and_a_steady_host_keeps_the_client_value() {
        let mut t = InventoryToggle::default();
        t.sync_host(false);
        assert!(!t.open());
        t.escape_toggle();
        t.sync_host(false);
        assert!(t.open(), "the host did not change, so the Escape open stays");
        t.sync_host(true);
        assert!(t.open(), "a chest open on the host");
        t.sync_host(false);
        assert!(!t.open(), "the host closed its chest: the edge closes the inventory");
    }

    #[test]
    fn a_closed_fancy_ui_opens_the_inventory() {
        let mut t = InventoryToggle::default();
        t.fancy_closed();
        assert!(t.open(), "IngameFancyUI.Close sets playerInventory (IngameFancyUI.cs 169-181)");
    }

    #[test]
    fn the_bestiary_key_path_opens_the_button_gate() {
        // Escape opens the inventory; the bestiary button draws while it is open (Main.cs 43349 sits in the inventory draw).
        let mut t = InventoryToggle::default();
        t.sync_host(false);
        t.escape_toggle();
        assert!(t.open(), "the gate the bestiary button reads is open after one Escape press");
    }
}
