//! The UI command list (plan 70, 8i part 1; mod-readiness rule 6: "every UI action that changes the simulation is a named
//! command"). One table of the command kinds of `PlayerLocalCommand` (`terraria_rs::player::PLAYER_LOCAL_CMD_*`, 0..=23): the
//! name, the kind number, the UI out events that ask for it and whether a sender exists. A mod registers a named command with
//! its own handler (a kind from [`MOD_KIND_START`]).
//!
//! NO sender is built here (that is step 9). "Sender" means the code that turns the UI's out event into the command record:
//! for kinds 2 to 8 `trs_client::item_inputs` has the record builders (no live driver calls them yet); every other kind has
//! none. The tests compare the table with the constants in `terraria_rs/src/player.rs` and with the sources.

use terraria_rs::player::*;

/// What exists between the UI's out event and the command record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SenderStatus {
    /// A record builder exists in `trs_client` (`item_inputs.rs`); no live driver calls it yet.
    RecordBuilt,
    /// The click reaches the sim another way (the hotbar lock is `requests` bit 14, `REQ_HOTBAR_LOCK_TOGGLE`); the command
    /// kind itself has no sender.
    ViaInputBit,
    /// No sender: step 9.
    NotBuilt,
    /// A mod's command: the sender is the mod's.
    Mod,
}

/// A UI out event that requests a command, as a place in the source: a path under `rust/crates` and an identifier in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiEvent {
    pub file: &'static str,
    pub item: &'static str,
}

const fn ev(file: &'static str, item: &'static str) -> UiEvent {
    UiEvent { file, item }
}

/// A mod command's handler: gets the three ints of the record and returns whether it applied.
pub type CommandHandler = Box<dyn FnMut(&[i32; 3]) -> bool>;

/// One command of the list.
pub struct CommandEntry {
    pub name: String,
    pub kind: u16,
    /// The UI out events that request it (vanilla's); empty for a mod's, and for kinds with no UI event built.
    pub ui_events: Vec<UiEvent>,
    pub sender: SenderStatus,
    handler: Option<CommandHandler>,
}

impl CommandEntry {
    pub fn has_handler(&self) -> bool {
        self.handler.is_some()
    }
}

impl std::fmt::Debug for CommandEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandEntry").field("name", &self.name).field("kind", &self.kind).field("sender", &self.sender).finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandError {
    DuplicateName(String),
    Unknown(String),
}

/// The first kind of a mod's command (vanilla's are 0..=23; the sim ignores a kind it does not know).
pub const MOD_KIND_START: u16 = 256;

const INW: &str = "trs_ui/src/inworld.rs";
const ITEM_INPUTS: &str = "trs_client/src/item_inputs.rs";

/// Vanilla's list: (name, kind, UI out events, sender). The names are the constants' names without `PLAYER_LOCAL_CMD_`.
fn vanilla_rows() -> Vec<(&'static str, u16, Vec<UiEvent>, SenderStatus)> {
    use SenderStatus::*;
    vec![
        ("NONE", PLAYER_LOCAL_CMD_NONE, vec![], NotBuilt),
        ("TOGGLE_HB_LOCK", PLAYER_LOCAL_CMD_TOGGLE_HB_LOCK, vec![ev(INW, "LockOut")], ViaInputBit),
        ("SLOT_TOGGLE", PLAYER_LOCAL_CMD_SLOT_TOGGLE, vec![ev(ITEM_INPUTS, "slot_toggle_record")], RecordBuilt),
        ("SLOT_LEFT", PLAYER_LOCAL_CMD_SLOT_LEFT, vec![ev(ITEM_INPUTS, "slot_left_record")], RecordBuilt),
        ("SLOT_RIGHT", PLAYER_LOCAL_CMD_SLOT_RIGHT, vec![ev(ITEM_INPUTS, "slot_right_record")], RecordBuilt),
        ("SLOT_ALT", PLAYER_LOCAL_CMD_SLOT_ALT, vec![ev(ITEM_INPUTS, "slot_alt_record")], RecordBuilt),
        ("SLOT_EQUIP", PLAYER_LOCAL_CMD_SLOT_EQUIP, vec![ev(ITEM_INPUTS, "slot_equip_record")], RecordBuilt),
        ("SLOT_HIDE", PLAYER_LOCAL_CMD_SLOT_HIDE, vec![ev(ITEM_INPUTS, "slot_hide_record")], RecordBuilt),
        ("CHEST_BUTTON", PLAYER_LOCAL_CMD_CHEST_BUTTON, vec![ev(INW, "clicked_button"), ev(ITEM_INPUTS, "chest_button_record")], RecordBuilt),
        ("INV_SORT", PLAYER_LOCAL_CMD_INV_SORT, vec![ev(INW, "InventorySortOut")], RecordBuilt),
        ("SHOP_BUY", PLAYER_LOCAL_CMD_SHOP_BUY, vec![ev(INW, "ShopClick")], RecordBuilt),
        ("CRAFT", PLAYER_LOCAL_CMD_CRAFT, vec![ev("trs_ui/src/crafting.rs", "CraftingPanelOut")], RecordBuilt),
        ("REFORGE", PLAYER_LOCAL_CMD_REFORGE, vec![ev("trs_ui/src/reforge_panel.rs", "ReforgeOut")], RecordBuilt),
        ("RESPAWN_SKIP", PLAYER_LOCAL_CMD_RESPAWN_SKIP, vec![ev("trs_ui/src/you_died.rs", "skip_respawn_requested")], RecordBuilt),
        ("NPC_TALK", PLAYER_LOCAL_CMD_NPC_TALK, vec![ev("trs_ui/src/mouse_over.rs", "Talk(i32)")], RecordBuilt),
        ("ELDER_SLIME_FREE", PLAYER_LOCAL_CMD_ELDER_SLIME_FREE, vec![ev("trs_ui/src/mouse_over.rs", "ElderSlimeFree(i32)")], RecordBuilt),
        (
            "HAIR_CHANGE",
            PLAYER_LOCAL_CMD_HAIR_CHANGE,
            vec![ev("trs_ui/src/hair_window.rs", "SetHair(i32)"), ev("trs_ui/src/hair_window.rs", "SetHairColor(Rgba)"), ev("trs_ui/src/hair_window.rs", "RestoreHair")],
            RecordBuilt,
        ),
        ("HAIR_BUY", PLAYER_LOCAL_CMD_HAIR_BUY, vec![ev("trs_ui/src/hair_window.rs", "Purchase(i32)")], RecordBuilt),
        (
            "DRESSER_APPEARANCE",
            PLAYER_LOCAL_CMD_DRESSER_APPEARANCE,
            vec![ev("trs_ui/src/dresser_window.rs", "SetColors(ClothesColors)"), ev("trs_ui/src/dresser_window.rs", "PlayVoiceSample")],
            RecordBuilt,
        ),
        ("PYLON_TELEPORT", PLAYER_LOCAL_CMD_PYLON_TELEPORT, vec![ev("trs_ui/src/map_pylons.rs", "PylonClick")], RecordBuilt),
        ("EMOTE_PICK", PLAYER_LOCAL_CMD_EMOTE_PICK, vec![ev("trs_ui/src/emote_menu.rs", "PickEmote")], RecordBuilt),
        ("SET_POWER", PLAYER_LOCAL_CMD_SET_POWER, vec![ev("trs_ui/src/creative_powers_menu.rs", "SetPower {")], RecordBuilt),
        ("SACRIFICE", PLAYER_LOCAL_CMD_SACRIFICE, vec![ev("trs_ui/src/creative_sacrifice.rs", "Request(SacrificeRequest)")], RecordBuilt),
        // Plan 71 9e follow-up: no UI out event; the click router sends it on a hovered tick whose item has `newAndShiny` (`trs_client::click_router`).
        ("CLEAR_NEW_AND_SHINY", PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY, vec![ev("trs_client/src/click_router.rs", "pub fn route_slot")], RecordBuilt),
        // Plan 72 10a.6 (user approval 2026-12-18): the hotbar click's `changeItem` write (`Main.DrawHotbar` 44531-44538); the client router
        // sends it from `HotbarOut.change_item` (`trs_client::click_router::route_hotbar_click`).
        ("HOTBAR_SELECT", PLAYER_LOCAL_CMD_HOTBAR_SELECT, vec![ev("trs_ui/src/inworld.rs", "pub change_item: Option<i32>")], RecordBuilt),
        // Plan 72 10a.6 (B1, kind 25, entry 919): the banner claim window's request (`trs_ui::banner_claim::ListOut::claim`); the
        // client sends it through `trs_client::banner_frame::route_claim` (`click_router::route_banner_claim`).
        ("CLAIM_BANNER", PLAYER_LOCAL_CMD_CLAIM_BANNER, vec![ev("trs_ui/src/banner_claim.rs", "pub claim: Option<(i32, i32)>")], RecordBuilt),
        // Plan 72 10a.6 follow-up (user decision 2, entry 920): the quick stack button's click (`QuickStackAllChests`, Main.cs 42741); the
        // client sends it from `StackToChestsOut::quick_stack_all_chests` (`trs_client::click_router::route_quick_stack`).
        ("QUICK_STACK", PLAYER_LOCAL_CMD_QUICK_STACK, vec![ev("trs_ui/src/stack_to_chests.rs", "pub quick_stack_all_chests: bool")], RecordBuilt),
        // Plan 72 10a.7 item 4 (decision 8e3e, entry 921): an NPC chat choice's click; the registry index is the choice's kind.
        ("NPC_INTERACT", PLAYER_LOCAL_CMD_NPC_INTERACT, vec![ev("trs_ui/src/npc_chat_buttons.rs", "pub interact: Option<(usize, i32)>")], RecordBuilt),
        // Plan 72 10b-12c (user decision 2026-12-23): the housing clicks; the linked host runs them itself (no entry).
        ("HOUSE_EVICT", PLAYER_LOCAL_CMD_HOUSE_EVICT, vec![ev("trs_ui/src/house_banners.rs", "KickOut { npc_index: usize }")], RecordBuilt),
        ("HOUSE_ASSIGN", PLAYER_LOCAL_CMD_HOUSE_ASSIGN, vec![ev("trs_client/src/town_client.rs", "PLAYER_LOCAL_CMD_HOUSE_ASSIGN, [tile[0]")], RecordBuilt),
        // The crafting window that opens, or its grid that closes at a station (kinds 30 and 31 are the client's own: `slot_clicks::SLOT_KEYS`, `HOTBAR_KEY`).
        ("CRAFTING_WINDOW", PLAYER_LOCAL_CMD_CRAFTING_WINDOW, vec![ev("trs_client/src/inventory_layer.rs", "fn open_crafting")], RecordBuilt),
        ("SUMMON", PLAYER_LOCAL_CMD_SUMMON, vec![ev("trs_client/src/menu_client/mods.rs", "pub summoned: Vec<[i32; 2]>")], RecordBuilt),
        // The mode for the keyboard alone (plan 86).
        ("BAG_SIDE", PLAYER_LOCAL_CMD_BAG_SIDE, vec![ev("trs_client/src/keyboard_mode.rs", "pub fn moves(&mut self) -> Vec<i32>")], RecordBuilt),
        ("EXCHANGE", PLAYER_LOCAL_CMD_EXCHANGE, vec![ev("trs_client/src/keyboard_mode.rs", "pub fn swaps(&mut self) -> Vec<[i32; 3]>")], RecordBuilt),
        ("DEAL", PLAYER_LOCAL_CMD_DEAL, vec![ev("trs_client/src/keyboard_mode.rs", "pub fn deals(&mut self) -> Vec<[i32; 3]>")], RecordBuilt),
        ("USE_SLOT", PLAYER_LOCAL_CMD_USE_SLOT, vec![ev("trs_client/src/keyboard_mode.rs", "pub fn uses(&mut self) -> Vec<[i32; 2]>")], RecordBuilt),
        ("TURN_ROWS", PLAYER_LOCAL_CMD_TURN_ROWS, vec![ev("trs_client/src/keyboard_mode.rs", "pub fn turns(&mut self, on: bool) -> bool")], RecordBuilt),
        ("MAKE", PLAYER_LOCAL_CMD_MAKE, vec![ev("trs_client/src/keyboard_mode.rs", "pub fn makes(&mut self) -> Vec<(usize, i32)>")], RecordBuilt),
        ("LOCK_ON", PLAYER_LOCAL_CMD_LOCK_ON, vec![ev("trs_client/src/main.rs", "PLAYER_LOCAL_CMD_LOCK_ON, reserved: 0, ints: [on as i32")], RecordBuilt),
        ("BUFF_REMOVE", PLAYER_LOCAL_CMD_BUFF_REMOVE, vec![ev(INW, "remove_request")], RecordBuilt),
    ]
}

/// UI actions that change the simulation in vanilla but have NO command kind yet (the list rule 6 still owes): (name, the UI
/// out event that carries it, why there is no kind).
pub const UNMAPPED_ACTIONS: &[(&str, UiEvent, &str)] = &[
    ("chat_send", ev("trs_ui/src/chat_input.rs", "SendChat(Vec<u16>)"), "chat send deferred (8e2m); it goes through the net layer (step 13), not a player command"),
];

/// The command list.
pub struct CommandRegistry {
    entries: Vec<CommandEntry>,
    next_mod_kind: u16,
}

impl CommandRegistry {
    pub fn empty() -> Self {
        CommandRegistry { entries: Vec::new(), next_mod_kind: MOD_KIND_START }
    }

    pub fn vanilla() -> Self {
        let mut r = CommandRegistry::empty();
        for (name, kind, ui_events, sender) in vanilla_rows() {
            r.entries.push(CommandEntry { name: name.to_string(), kind, ui_events, sender, handler: None });
        }
        r
    }

    pub fn entries(&self) -> &[CommandEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn by_name(&self, name: &str) -> Option<&CommandEntry> {
        self.entries.iter().find(|e| e.name == name)
    }

    pub fn by_kind(&self, kind: u16) -> Option<&CommandEntry> {
        self.entries.iter().find(|e| e.kind == kind)
    }

    /// A mod's command: a new name gets the next free kind from [`MOD_KIND_START`]; `handler` runs for the record.
    pub fn register(&mut self, name: &str, handler: CommandHandler) -> Result<u16, CommandError> {
        if self.by_name(name).is_some() {
            return Err(CommandError::DuplicateName(name.to_string()));
        }
        let kind = self.next_mod_kind;
        self.next_mod_kind += 1;
        self.entries.push(CommandEntry { name: name.to_string(), kind, ui_events: Vec::new(), sender: SenderStatus::Mod, handler: Some(handler) });
        Ok(kind)
    }

    /// The command record for a named command (vanilla's or a mod's).
    pub fn record(&self, name: &str, ints: [i32; 3]) -> Result<PlayerLocalCommand, CommandError> {
        let e = self.by_name(name).ok_or_else(|| CommandError::Unknown(name.to_string()))?;
        Ok(PlayerLocalCommand { kind: e.kind, reserved: 0, ints })
    }

    /// Runs a mod command's handler. `None` when the kind is not a mod command (the sim runs vanilla kinds), `Some(applied)`
    /// otherwise.
    pub fn run_mod_handler(&mut self, kind: u16, ints: &[i32; 3]) -> Option<bool> {
        let e = self.entries.iter_mut().find(|e| e.kind == kind)?;
        e.handler.as_mut().map(|h| h(ints))
    }

    /// Removes a mod's command (a vanilla one cannot be removed).
    pub fn unregister(&mut self, name: &str) -> Result<(), CommandError> {
        match self.entries.iter().position(|e| e.name == name && e.sender == SenderStatus::Mod) {
            Some(i) => {
                self.entries.remove(i);
                Ok(())
            }
            None => Err(CommandError::Unknown(name.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    fn crates_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn read(rel: &str) -> String {
        std::fs::read_to_string(crates_dir().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    fn all_rs(dir: &str) -> String {
        let mut s = String::new();
        for e in std::fs::read_dir(crates_dir().join(dir)).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map_or(false, |x| x == "rs") {
                s.push_str(&std::fs::read_to_string(p).unwrap());
            }
        }
        s
    }

    #[test]
    fn kinds_0_to_29_and_32_to_41_each_once_and_equal_the_constants_in_the_sim() {
        let r = CommandRegistry::vanilla();
        assert_eq!(r.len(), 40);
        let mut kinds: Vec<u16> = r.entries().iter().map(|e| e.kind).collect();
        kinds.sort();
        assert_eq!(kinds, (0..=29).chain(32..=41).collect::<Vec<u16>>());
        // The names and numbers equal the `PLAYER_LOCAL_CMD_*` constants of `player.rs`, and there are no others.
        let src = read("terraria_rs/src/player.rs");
        let mut consts = Vec::new();
        for l in src.lines() {
            if let Some(rest) = l.strip_prefix("pub const PLAYER_LOCAL_CMD_") {
                if let Some((name, val)) = rest.split_once(": u16 = ") {
                    consts.push((name.to_string(), val.trim_end_matches(';').parse::<u16>().unwrap()));
                }
            }
        }
        consts.retain(|(n, _)| n != "COMMAND_SLOTS");
        assert_eq!(consts.len(), 40);
        for (n, k) in &consts {
            let e = r.by_name(n).unwrap_or_else(|| panic!("{n} is not in the list"));
            assert_eq!(e.kind, *k, "{n}");
        }
    }

    #[test]
    fn ui_events_exist_in_their_files() {
        let r = CommandRegistry::vanilla();
        for e in r.entries() {
            for u in &e.ui_events {
                assert!(read(u.file).contains(u.item), "{}: `{}` is not in {}", e.name, u.item, u.file);
            }
        }
        for (name, u, _) in UNMAPPED_ACTIONS {
            assert!(read(u.file).contains(u.item), "{name}: `{}` is not in {}", u.item, u.file);
        }
    }

    #[test]
    fn sender_status_equals_what_trs_client_contains() {
        let client = all_rs("trs_client/src");
        let r = CommandRegistry::vanilla();
        for e in r.entries() {
            let used = client.contains(&format!("PLAYER_LOCAL_CMD_{}", e.name));
            match e.sender {
                SenderStatus::RecordBuilt => assert!(used, "{} has no record builder in trs_client", e.name),
                SenderStatus::NotBuilt | SenderStatus::ViaInputBit => assert!(!used, "{} has a sender in trs_client: update the table", e.name),
                SenderStatus::Mod => unreachable!(),
            }
        }
        // Kind 1's click is the input bit.
        assert!(client.contains("REQ_HOTBAR_LOCK_TOGGLE"));
        let built: Vec<u16> = r.entries().iter().filter(|e| e.sender == SenderStatus::RecordBuilt).map(|e| e.kind).collect();
        assert_eq!(built, vec![2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41]);
        // Plan 71 9e2: kinds 11 and 12 have senders now; no kind of 9..=22 is unbuilt.
        assert_eq!(r.entries().iter().filter(|e| e.kind >= 9 && e.sender == SenderStatus::NotBuilt).count(), 0);
    }

    #[test]
    fn a_mod_registers_a_named_command_with_a_handler() {
        let mut r = CommandRegistry::vanilla();
        let seen = Rc::new(Cell::new([0i32; 3]));
        let s = seen.clone();
        let kind = r.register("mod_fire", Box::new(move |ints| {
            s.set(*ints);
            ints[0] > 0
        })).unwrap();
        assert_eq!(kind, MOD_KIND_START);
        assert_eq!(r.len(), 41);
        assert_eq!(r.by_kind(kind).unwrap().name, "mod_fire");
        assert_eq!(r.by_name("mod_fire").unwrap().sender, SenderStatus::Mod);
        assert!(r.by_name("mod_fire").unwrap().has_handler());
        let rec = r.record("mod_fire", [5, 6, 7]).unwrap();
        assert_eq!({ rec.kind }, kind);
        assert_eq!({ rec.ints }, [5, 6, 7]);
        assert_eq!(r.run_mod_handler(kind, &[5, 6, 7]), Some(true));
        assert_eq!(seen.get(), [5, 6, 7]);
        assert_eq!(r.run_mod_handler(kind, &[0, 0, 0]), Some(false));
        // A vanilla kind has no mod handler: the sim runs it.
        assert_eq!(r.run_mod_handler(PLAYER_LOCAL_CMD_CRAFT, &[0, 0, 0]), None);
        assert_eq!(r.run_mod_handler(999, &[0, 0, 0]), None);
        // The second command gets the next kind; names are unique, vanilla ones included.
        assert_eq!(r.register("mod_two", Box::new(|_| true)), Ok(MOD_KIND_START + 1));
        assert_eq!(r.register("CRAFT", Box::new(|_| true)), Err(CommandError::DuplicateName("CRAFT".into())));
        assert_eq!(r.register("mod_fire", Box::new(|_| true)), Err(CommandError::DuplicateName("mod_fire".into())));
        // Vanilla's record builds by name; a vanilla command cannot be unregistered.
        assert_eq!({ r.record("SACRIFICE", [1, 2, 3]).unwrap().kind }, 22);
        assert_eq!({ r.record("CLEAR_NEW_AND_SHINY", [0, 5, 0]).unwrap().kind }, 23);
        assert_eq!({ r.record("HOTBAR_SELECT", [3, 0, 0]).unwrap().kind }, 24);
        assert_eq!(r.record("nope", [0; 3]), Err(CommandError::Unknown("nope".into())));
        assert_eq!(r.unregister("CRAFT"), Err(CommandError::Unknown("CRAFT".into())));
        assert!(r.unregister("mod_fire").is_ok() && r.by_name("mod_fire").is_none());
        // Vanilla entries are untouched.
        assert_eq!(CommandRegistry::vanilla().len(), 40);
        assert!(r.by_kind(PLAYER_LOCAL_CMD_PYLON_TELEPORT).is_some());
    }
}
