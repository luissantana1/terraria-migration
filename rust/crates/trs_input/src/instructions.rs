//! The instruction text and glyph tags of the gamepad hints (plan 71, 9a6; PlayerInput.cs 1785-2014):
//! `ShouldShowInstructionsForGamepad`, `ComposeInstructionsForGamepad`, `GrappleInstructionOccupied`, `BuildCommand`,
//! `GenerateInputTag_ForCurrentGamemode`, `LocalizeKey`, `GenerateGlyphList` and `GenerateRawInputList`.
//!
//! The text is built from the bindings of the current profile (`PlayerInputProfile`), the input state (`InputState`) and
//! the game facts the vanilla code reads from `Main`, `Main.LocalPlayer`, `WiresUI`, `ItemID.Sets` and `TileID.Sets`.
//! Those facts come in as the caller struct [`InstructionEnv`] (each field names its C# read). Localized text comes
//! through [`InstructionLookup`] (`Language.GetTextValue`), glyph tags through the same trait (`GlyphTagHandler.GenerateTag`,
//! whose table lives in `trs_ui::chat_glyph`; `trs_input` takes no dependency on `trs_ui`), and the navigator's text
//! through it too (`UILinkPointNavigator.GetInstructions()`, 9c1b).
//!
//! Vanilla quirks kept: `BuildCommand` puts a leading "/" when the first binding list is empty and a later one is not;
//! `ComposeInstructionsForGamepad` pads the map text with ten spaces; the spectate and building texts are the C# order.
//!
//! Gaps (decided or to be wired by the caller):
//! - The Steam Deck is absent (decision D3): `SteamDeckIsUsed` is false, so `should_show_instructions_for_gamepad` is
//!   `UsingGamepad`.
//! - `Main.LocalPlayer.CanTogglePanControlModeWithInteract()` and `QuickGrapple_GetItemToUse() != null` are caller values
//!   (`InstructionEnv`), evaluated by the caller only when vanilla evaluates them (the `||` and `&&` chains are short-circuit).

use crate::enums::InputMode;
use crate::input_state::InputState;
use crate::key_config::KeyConfiguration;
use crate::profile::PlayerInputProfile;

/// The localized text and the glyph tags, and the navigator's text: the caller's implementation of the vanilla lookups.
pub trait InstructionLookup {
    /// `Language.GetTextValue(key)`. `Lang.misc[n].Value` is `text("LegacyMisc.n")` and `Lang.inter[n]` is `"LegacyInterface.n"`,
    /// `Lang.menu[n]` is `"LegacyMenu.n"` (Lang.cs 505-520).
    fn text(&self, key: &str) -> String;
    /// `Language.GetTextValue(key, arg)` (one argument, `{0}`; added by 9c5 for the housing texts, `UILinksInitializer.cs`
    /// 915-938). The default substitutes `{0}` in [`InstructionLookup::text`]; a lookup with its own formatter may override it.
    fn text_with_arg(&self, key: &str, arg: &str) -> String {
        self.text(key).replace("{0}", arg)
    }
    /// `GlyphTagHandler.GenerateTag(string keyname)`: the glyph tag of a known key, else the key name itself.
    fn glyph_tag(&self, key: &str) -> String;
    /// `UILinkPointNavigator.GetInstructions()`. Called only in the gamepad UI branch (caller value until 9c1b).
    fn link_instructions(&self) -> String;
}

/// The fields of one `Item` the instruction rules read: `type`, `damage`, `ammo`, `createTile`, `createWall`, and
/// `ItemID.Sets.HasRightFire[type]`. The default is vanilla's `Item()` (`createTile` and `createWall` are -1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstructionItem {
    pub item_type: i32,
    pub damage: i32,
    pub ammo: i32,
    pub create_tile: i32,
    pub create_wall: i32,
    pub has_right_fire: bool,
}

impl Default for InstructionItem {
    fn default() -> Self {
        InstructionItem { item_type: 0, damage: 0, ammo: 0, create_tile: -1, create_wall: -1, has_right_fire: false }
    }
}

/// The game facts that `ComposeInstructionsForGamepad` and `GrappleInstructionOccupied` read (caller values). Each field
/// names the vanilla read; a `bool` that vanilla reads through a method is the method's result, taken once by the caller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstructionEnv {
    /// `Main.gameMenu`.
    pub game_menu: bool,
    /// `UILinkPointNavigator.Available`.
    pub ui_link_available: bool,
    /// `Main.mapFullscreen`.
    pub map_fullscreen: bool,
    /// `Main.netMode == 1` (a client).
    pub net_mode_client: bool,
    /// `Main.player[Main.myPlayer].HasItem(2997)` (the ally teleport item).
    pub player_has_item_2997: bool,
    /// `Main.LocalPlayer.dead`.
    pub dead: bool,
    /// `Main.LocalPlayer.CanDeathSpectate`.
    pub can_death_spectate: bool,
    /// `Main.LocalPlayer.AnyoneToSpectate()`.
    pub anyone_to_spectate: bool,
    /// `Main.LocalPlayer.spectating` (-1 when not spectating).
    pub spectating: i32,
    /// `Main.LocalPlayer.CanWormholeToSpectating()`.
    pub can_wormhole_to_spectating: bool,
    /// `WiresUI.Open`.
    pub wires_ui_open: bool,
    /// `WiresUI.Settings.DrawToolModeUI`.
    pub wires_draw_tool_mode_ui: bool,
    /// `Main.player[Main.myPlayer].inventory[selectedItem]`.
    pub selected_item: InstructionItem,
    /// `Main.SmartInteractShowingGenuine`.
    pub smart_interact_showing_genuine: bool,
    /// `Main.SmartInteractShowingFake`.
    pub smart_interact_showing_fake: bool,
    /// `Main.HasSmartInteractTarget` (read only by `GrappleInstructionOccupied`).
    pub has_smart_interact_target: bool,
    /// `Main.SmartInteractProj != -1`, as a value.
    pub smart_interact_proj: i32,
    /// `Main.HasInteractableObjectThatIsNotATile`.
    pub has_interactable_object_not_tile: bool,
    /// `Main.SmartInteractNPC` (-1 for none).
    pub smart_interact_npc: i32,
    /// `Main.SmartInteractX` and `Main.SmartInteractY` (-1 for none).
    pub smart_interact_x: i32,
    pub smart_interact_y: i32,
    /// `TileID.Sets.TileInteractRead[Main.tile[SmartInteractX, SmartInteractY].type]`. The caller reads it only when both
    /// coordinates are not -1.
    pub smart_interact_tile_read: bool,
    /// `Main.LocalPlayer.CanTogglePanControlModeWithInteract()`.
    pub can_toggle_pan_control_with_interact: bool,
    /// `Main.LocalPlayer.QuickGrapple_GetItemToUse() != null`.
    pub quick_grapple_item: bool,
}

impl Default for InstructionEnv {
    /// Vanilla's initial values: `Main.LocalPlayer.spectating` is -1, the smart interact ids are -1, the air item.
    fn default() -> Self {
        InstructionEnv {
            game_menu: false,
            ui_link_available: false,
            map_fullscreen: false,
            net_mode_client: false,
            player_has_item_2997: false,
            dead: false,
            can_death_spectate: false,
            anyone_to_spectate: false,
            spectating: -1,
            can_wormhole_to_spectating: false,
            wires_ui_open: false,
            wires_draw_tool_mode_ui: false,
            selected_item: InstructionItem::default(),
            smart_interact_showing_genuine: false,
            smart_interact_showing_fake: false,
            has_smart_interact_target: false,
            smart_interact_proj: -1,
            has_interactable_object_not_tile: false,
            smart_interact_npc: -1,
            smart_interact_x: -1,
            smart_interact_y: -1,
            smart_interact_tile_read: false,
            can_toggle_pan_control_with_interact: false,
            quick_grapple_item: false,
        }
    }
}

/// The binding list of one trigger (`KeyStatus[name]`); a missing name panics, as the C# indexer throws.
fn keys<'a>(kc: &'a KeyConfiguration, name: &str) -> &'a [String] {
    &kc.key_status[name]
}

/// `ShouldShowInstructionsForGamepad` (PlayerInput.cs 1785-1791): `if (!UsingGamepad) return SteamDeckIsUsed; return true;`.
/// The Steam Deck is absent (D3), so this is `UsingGamepad`.
pub fn should_show_instructions_for_gamepad(state: &InputState) -> bool {
    if !state.using_gamepad() {
        return false;
    }
    true
}

/// `ComposeInstructionsForGamepad` (PlayerInput.cs 1793-1877 and the branches it calls). Builds the hint line for the
/// gamepad: the map keys, the navigator text, the spectate keys, or the item and interaction keys of the local player.
pub fn compose_instructions_for_gamepad(state: &InputState, profile: &PlayerInputProfile, env: &InstructionEnv, lookup: &dyn InstructionLookup) -> String {
    let mut empty = String::new();
    let mut input_mode = InputMode::XBoxGamepad;
    if env.game_menu || env.ui_link_available {
        input_mode = InputMode::XBoxGamepadUI;
    }
    if state.in_building_mode() && !env.game_menu {
        input_mode = InputMode::XBoxGamepad;
    }
    let key_configuration = profile.mode(input_mode);
    let profile_gamepad_ui = profile.mode(InputMode::XBoxGamepadUI);
    if env.map_fullscreen && !env.game_menu {
        empty.push_str("          ");
        empty += &build_command(&lookup.text("LegacyMisc.56"), &[keys(profile_gamepad_ui, "Inventory")], lookup);
        empty += &build_command(&lookup.text("LegacyInterface.118"), &[keys(profile_gamepad_ui, "HotbarPlus")], lookup);
        empty += &build_command(&lookup.text("LegacyInterface.119"), &[keys(profile_gamepad_ui, "HotbarMinus")], lookup);
        if env.net_mode_client && env.player_has_item_2997 {
            empty += &build_command(&lookup.text("LegacyInterface.120"), &[keys(profile_gamepad_ui, "MouseRight")], lookup);
        }
    } else if input_mode == InputMode::XBoxGamepadUI && !state.in_building_mode() {
        empty = lookup.link_instructions();
    } else if (env.dead && env.can_death_spectate && env.anyone_to_spectate) || env.spectating >= 0 {
        let key = if env.spectating >= 0 { "Game.GamepadSpectateChangeTarget" } else { "Game.GamepadSpectate" };
        empty += &build_command(&lookup.text(key), &[keys(key_configuration, "Left"), keys(key_configuration, "Right")], lookup);
        if env.spectating >= 0 {
            empty += &build_command(&lookup.text("Game.GamepadSpectateCancel"), &[keys(key_configuration, "Jump")], lookup);
        }
        if env.can_wormhole_to_spectating {
            empty += &build_command(&lookup.text("Game.GamepadSpectateWormhole"), &[keys(key_configuration, "QuickBuff")], lookup);
        }
    } else {
        if env.dead {
            return empty;
        }
        empty += &build_command(&lookup.text("LegacyMisc.58"), &[keys(key_configuration, "Jump")], lookup);
        empty += &build_command(&lookup.text("LegacyMisc.59"), &[keys(key_configuration, "HotbarMinus"), keys(key_configuration, "HotbarPlus")], lookup);
        if state.in_building_mode() {
            empty += &build_command(&lookup.text("LegacyMenu.6"), &[keys(key_configuration, "Inventory"), keys(key_configuration, "MouseRight")], lookup);
        }
        if env.wires_ui_open {
            empty += &build_command(&lookup.text("LegacyMisc.53"), &[keys(key_configuration, "MouseLeft")], lookup);
            empty += &build_command(&lookup.text("LegacyMisc.56"), &[keys(key_configuration, "MouseRight")], lookup);
        } else {
            let item = env.selected_item;
            if item.damage > 0 && item.ammo == 0 {
                empty += &build_command(&lookup.text("LegacyMisc.60"), &[keys(key_configuration, "MouseLeft")], lookup);
            } else if item.create_tile < 0 && item.create_wall <= 0 {
                empty += &build_command(&lookup.text("LegacyMisc.63"), &[keys(key_configuration, "MouseLeft")], lookup);
            } else {
                empty += &build_command(&lookup.text("LegacyMisc.61"), &[keys(key_configuration, "MouseLeft")], lookup);
            }
            let mut show_grapple = true;
            let flag = env.smart_interact_proj != -1 || env.has_interactable_object_not_tile;
            let flag2 = !env.smart_interact_showing_genuine && env.smart_interact_showing_fake;
            if (env.smart_interact_showing_genuine || env.smart_interact_showing_fake) | flag {
                if env.smart_interact_npc != -1 {
                    if flag2 {
                        show_grapple = false;
                    }
                    empty += &build_command(&lookup.text("LegacyMisc.80"), &[keys(key_configuration, "MouseRight")], lookup);
                } else if flag {
                    if flag2 {
                        show_grapple = false;
                    }
                    empty += &build_command(&lookup.text("LegacyMisc.79"), &[keys(key_configuration, "MouseRight")], lookup);
                } else if env.smart_interact_x != -1 && env.smart_interact_y != -1 {
                    if flag2 {
                        show_grapple = false;
                    }
                    let text_key = if env.smart_interact_tile_read { "LegacyMisc.81" } else { "LegacyMisc.79" };
                    empty += &build_command(&lookup.text(text_key), &[keys(key_configuration, "MouseRight")], lookup);
                }
            } else if env.wires_draw_tool_mode_ui {
                empty += &build_command(&lookup.text("LegacyMisc.89"), &[keys(key_configuration, "MouseRight")], lookup);
            } else if item.has_right_fire {
                empty += &build_command(&lookup.text("UI.ActionAltAction"), &[keys(key_configuration, "MouseRight")], lookup);
            }
            if !state.grapple_and_interact_are_shared || !grapple_instruction_occupied(env, &item, show_grapple) {
                if state.grapple_and_interact_are_shared {
                    if env.can_toggle_pan_control_with_interact {
                        empty += &build_command(&lookup.text("UI.LookAheadGamepadInstruction"), &[keys(key_configuration, "MouseRight")], lookup);
                    } else if env.quick_grapple_item {
                        empty += &build_command(&lookup.text("LegacyMisc.57"), &[keys(key_configuration, "Grapple")], lookup);
                    }
                } else {
                    if env.can_toggle_pan_control_with_interact {
                        empty += &build_command(&lookup.text("UI.LookAheadGamepadInstruction"), &[keys(key_configuration, "MouseRight")], lookup);
                    }
                    if env.quick_grapple_item {
                        empty += &build_command(&lookup.text("LegacyMisc.57"), &[keys(key_configuration, "Grapple")], lookup);
                    }
                }
            }
        }
    }
    empty
}

/// `GrappleInstructionOccupied(Item item, bool showGrapple)` (PlayerInput.cs 1879-1886): when the tool mode, a smart
/// interact target or the fake-interact rule takes the key, the grapple line is occupied; otherwise it is the item's
/// right-fire flag.
pub fn grapple_instruction_occupied(env: &InstructionEnv, item: &InstructionItem, show_grapple: bool) -> bool {
    if !env.wires_draw_tool_mode_ui && (!env.smart_interact_showing_genuine || !env.has_smart_interact_target) && (!env.smart_interact_showing_fake || show_grapple) {
        return item.has_right_fire;
    }
    true
}

/// `BuildCommand(string CommandText, params List<string>[] Bindings)` (PlayerInput.cs 1888-1905). The first binding list
/// gives the start of the glyphs; each later non-empty list is appended with "/". When the text is not empty it ends with
/// `": " + CommandText + "   "`. Quirk kept: an empty first list and a non-empty later list give a leading "/".
pub fn build_command(command_text: &str, bindings: &[&[String]], lookup: &dyn InstructionLookup) -> String {
    let mut text = String::new();
    if bindings.is_empty() {
        return text;
    }
    text += &generate_glyph_list(bindings[0], lookup);
    for binding in &bindings[1..] {
        let text2 = generate_glyph_list(binding, lookup);
        if !text2.is_empty() {
            text = text + "/" + &text2;
        }
    }
    if !text.is_empty() {
        text = text + ": " + command_text + "   ";
    }
    text
}

/// `GenerateInputTag_ForCurrentGamemode(bool tagForGameplay, string triggerName)` (PlayerInput.cs 1907-1913): with the
/// gamepad in use, the glyph list of the gameplay (`XBoxGamepad`) or UI (`XBoxGamepadUI`) binding; otherwise the raw
/// names of the keyboard binding.
pub fn generate_input_tag_for_current_gamemode(state: &InputState, profile: &PlayerInputProfile, tag_for_gameplay: bool, trigger_name: &str, lookup: &dyn InstructionLookup) -> String {
    if state.using_gamepad() {
        let mode = if tag_for_gameplay { InputMode::XBoxGamepad } else { InputMode::XBoxGamepadUI };
        return generate_glyph_list(keys(profile.mode(mode), trigger_name), lookup);
    }
    generate_raw_input_list(keys(profile.mode(InputMode::Keyboard), trigger_name), lookup)
}

/// `LocalizeKey(string keyName)` (PlayerInput.cs 1915-1925): "Mouse1" is `Controls.LeftClick`, "Mouse2" is
/// `Controls.RightClick`, any other name is itself.
pub fn localize_key(key_name: &str, lookup: &dyn InstructionLookup) -> String {
    if key_name == "Mouse1" {
        return lookup.text("Controls.LeftClick");
    }
    if key_name == "Mouse2" {
        return lookup.text("Controls.RightClick");
    }
    key_name.to_string()
}

/// `GenerateGlyphList(List<string> list)` (PlayerInput.cs 1927-1939): the glyph tag of each key, joined with "/".
pub fn generate_glyph_list(list: &[String], lookup: &dyn InstructionLookup) -> String {
    if list.is_empty() {
        return String::new();
    }
    let mut text = lookup.glyph_tag(&list[0]);
    for key in &list[1..] {
        text = text + "/" + &lookup.glyph_tag(key);
    }
    text
}

/// `GenerateRawInputList(List<string> list)` (PlayerInput.cs 1941-1953): the localized name of each key, joined with "/".
pub fn generate_raw_input_list(list: &[String], lookup: &dyn InstructionLookup) -> String {
    if list.is_empty() {
        return String::new();
    }
    let mut text = localize_key(&list[0], lookup);
    for key in &list[1..] {
        text = text + "/" + &localize_key(key, lookup);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::PresetProfiles;
    use crate::player_input_profiles::PRESET_PROFILES;

    /// The English texts the instruction strings use. Source: `Terraria.Localization.Content.en-US.Legacy.json`
    /// (`LegacyMisc`, `LegacyInterface`, `LegacyMenu`) and `Terraria.Localization.Content.en-US.json` (`Game.Gamepad*`,
    /// `UI.ActionAltAction`, `UI.LookAheadGamepadInstruction`, `Controls.*Click`), in the reference copy of the game.
    const ENGLISH: [(&str, &str); 24] = [
        ("LegacyMisc.53", "Select"),
        ("LegacyMisc.56", "Close"),
        ("LegacyMisc.57", "Grapple"),
        ("LegacyMisc.58", "Jump"),
        ("LegacyMisc.59", "Cycle hotbar"),
        ("LegacyMisc.60", "Attack"),
        ("LegacyMisc.61", "Build"),
        ("LegacyMisc.63", "Action"),
        ("LegacyMisc.79", "Use"),
        ("LegacyMisc.80", "Talk"),
        ("LegacyMisc.81", "Read"),
        ("LegacyMisc.89", "Wiring Options"),
        ("LegacyInterface.118", "Zoom In"),
        ("LegacyInterface.119", "Zoom Out"),
        ("LegacyInterface.120", "Teleport to ally"),
        ("LegacyMenu.6", "Cancel"),
        ("Game.GamepadSpectate", "Spectate"),
        ("Game.GamepadSpectateChangeTarget", "Change target"),
        ("Game.GamepadSpectateCancel", "Return"),
        ("Game.GamepadSpectateWormhole", "Use wormhole potion"),
        ("UI.ActionAltAction", "Alt. Action"),
        ("UI.LookAheadGamepadInstruction", "Zoom"),
        ("Controls.LeftClick", "Left Click"),
        ("Controls.RightClick", "Right Click"),
    ];

    /// `GlyphTagHandler.GlyphIndexes` (GlyphTagHandler.cs 160-215), the same 26 entries and indexes as `trs_ui::chat_glyph`.
    const GLYPHS: [(&str, i32); 26] = [
        ("A", 0), ("B", 1), ("X", 2), ("Y", 3), ("Back", 4), ("Start", 5), ("LeftShoulder", 6), ("RightShoulder", 7),
        ("LeftTrigger", 8), ("RightTrigger", 9), ("LeftStick", 10), ("RightStick", 11), ("RightStickAxis", 12),
        ("DPadRight", 13), ("DPadLeft", 14), ("DPadDown", 15), ("DPadUp", 16), ("LeftThumbstickLeft", 17),
        ("LeftThumbstickRight", 18), ("LeftThumbstickUp", 19), ("LeftThumbstickDown", 20), ("RightThumbstickLeft", 21),
        ("RightThumbstickRight", 22), ("RightThumbstickUp", 23), ("RightThumbstickDown", 24), ("LR", 25),
    ];

    struct TestLookup;

    impl InstructionLookup for TestLookup {
        fn text(&self, key: &str) -> String {
            match ENGLISH.iter().find(|(k, _)| *k == key) {
                Some((_, v)) => v.to_string(),
                None => panic!("no English text for {key}"),
            }
        }
        fn glyph_tag(&self, key: &str) -> String {
            match GLYPHS.iter().find(|(k, _)| *k == key) {
                Some((_, i)) => format!("[g:{i}]"),
                None => key.to_string(),
            }
        }
        fn link_instructions(&self) -> String {
            "LINKS".to_string()
        }
    }

    fn profile_for(style: PresetProfiles) -> PlayerInputProfile {
        let mut p = PlayerInputProfile::new("test");
        p.initialize(style, &mut |kc, s, m| crate::presets_gen::reset(kc, s, m));
        p
    }

    fn redigit() -> PlayerInputProfile {
        profile_for(PresetProfiles::Redigit)
    }

    /// The gamepad in use, shared Grapple and MouseRight (Redigit binds both to B), not building.
    fn gamepad_state() -> InputState {
        let mut s = InputState::new();
        s.input_mode = InputMode::XBoxGamepad;
        s.grapple_and_interact_are_shared = true;
        s
    }

    /// A weapon in hand (damage 10, no ammo), nothing else.
    fn weapon_env() -> InstructionEnv {
        InstructionEnv {
            selected_item: InstructionItem { item_type: 1, damage: 10, ammo: 0, create_tile: -1, create_wall: -1, has_right_fire: false },
            ..InstructionEnv::default()
        }
    }

    fn compose(state: &InputState, profile: &PlayerInputProfile, env: &InstructionEnv) -> String {
        compose_instructions_for_gamepad(state, profile, env, &TestLookup)
    }

    fn s(v: &str) -> String {
        v.to_string()
    }

    // The common pieces of the Redigit gamepad profile (presets_gen.rs, XBoxGamepad rows 64-78; UI rows 85-96):
    const JUMP: &str = "[g:8]: Jump   "; // Jump = LeftTrigger
    const HOTBAR: &str = "[g:6]/[g:7]: Cycle hotbar   "; // HotbarMinus = LeftShoulder, HotbarPlus = RightShoulder
    const ATTACK: &str = "[g:9]: Attack   "; // MouseLeft = RightTrigger
    const GRAPPLE: &str = "[g:1]: Grapple   "; // Grapple = B
    const ZOOM: &str = "[g:1]: Zoom   "; // MouseRight = B, with the look-ahead text

    // The fifteen gamepad hint states of the plan check. Each expected string is derived by hand from the C# (the line
    // numbers are PlayerInput.cs unless named) and the Redigit gamepad bindings.

    #[test]
    fn state_01_weapon_shared_grapple_nothing_else() {
        let st = gamepad_state();
        assert_eq!(compose(&st, &redigit(), &weapon_env()), format!("{JUMP}{HOTBAR}{ATTACK}"));
    }

    #[test]
    fn state_02_weapon_unshared_with_quick_grapple() {
        let mut st = gamepad_state();
        st.grapple_and_interact_are_shared = false;
        let env = InstructionEnv { quick_grapple_item: true, ..weapon_env() };
        assert_eq!(compose(&st, &redigit(), &env), format!("{JUMP}{HOTBAR}{ATTACK}{GRAPPLE}"));
    }

    #[test]
    fn state_03_weapon_shared_with_quick_grapple() {
        let st = gamepad_state();
        let env = InstructionEnv { quick_grapple_item: true, ..weapon_env() };
        assert_eq!(compose(&st, &redigit(), &env), format!("{JUMP}{HOTBAR}{ATTACK}{GRAPPLE}"));
    }

    #[test]
    fn state_04_weapon_shared_with_look_ahead() {
        let st = gamepad_state();
        let env = InstructionEnv { can_toggle_pan_control_with_interact: true, quick_grapple_item: true, ..weapon_env() };
        // Shared: the look-ahead wins over the quick grapple (the `else if`).
        assert_eq!(compose(&st, &redigit(), &env), format!("{JUMP}{HOTBAR}{ATTACK}{ZOOM}"));
    }

    #[test]
    fn state_05_weapon_unshared_with_look_ahead_and_quick_grapple() {
        let mut st = gamepad_state();
        st.grapple_and_interact_are_shared = false;
        let env = InstructionEnv { can_toggle_pan_control_with_interact: true, quick_grapple_item: true, ..weapon_env() };
        assert_eq!(compose(&st, &redigit(), &env), format!("{JUMP}{HOTBAR}{ATTACK}{ZOOM}{GRAPPLE}"));
    }

    #[test]
    fn state_06_map_fullscreen_uses_the_ui_bindings() {
        let st = gamepad_state();
        let env = InstructionEnv { map_fullscreen: true, ..weapon_env() };
        // Ten spaces, then Inventory (UI: B and Y, lines 92-93), HotbarPlus (RightTrigger), HotbarMinus (LeftTrigger).
        assert_eq!(compose(&st, &redigit(), &env), "          [g:1]/[g:3]: Close   [g:9]: Zoom In   [g:8]: Zoom Out   ");
    }

    #[test]
    fn state_07_map_fullscreen_as_a_client_with_the_ally_teleport_item() {
        let st = gamepad_state();
        let env = InstructionEnv { map_fullscreen: true, net_mode_client: true, player_has_item_2997: true, ..weapon_env() };
        assert_eq!(
            compose(&st, &redigit(), &env),
            "          [g:1]/[g:3]: Close   [g:9]: Zoom In   [g:8]: Zoom Out   [g:6]: Teleport to ally   "
        );
    }

    #[test]
    fn state_08_game_menu_gives_the_navigator_text() {
        let st = gamepad_state();
        let env = InstructionEnv { game_menu: true, ..weapon_env() };
        assert_eq!(compose(&st, &redigit(), &env), "LINKS");
    }

    #[test]
    fn state_09_ui_link_navigator_available_gives_the_navigator_text() {
        let st = gamepad_state();
        let env = InstructionEnv { ui_link_available: true, ..weapon_env() };
        assert_eq!(compose(&st, &redigit(), &env), "LINKS");
    }

    #[test]
    fn state_10_dead_without_spectating_gives_nothing() {
        let st = gamepad_state();
        let env = InstructionEnv { dead: true, spectating: -1, ..weapon_env() };
        assert_eq!(compose(&st, &redigit(), &env), "");
    }

    #[test]
    fn state_11_dead_with_spectate_available() {
        let st = gamepad_state();
        let env = InstructionEnv { dead: true, can_death_spectate: true, anyone_to_spectate: true, spectating: -1, ..weapon_env() };
        assert_eq!(compose(&st, &redigit(), &env), "[g:17]/[g:18]: Spectate   ");
    }

    #[test]
    fn state_12_spectating_without_wormhole() {
        let st = gamepad_state();
        let env = InstructionEnv { spectating: 2, ..weapon_env() };
        assert_eq!(compose(&st, &redigit(), &env), "[g:17]/[g:18]: Change target   [g:8]: Return   ");
    }

    #[test]
    fn state_13_spectating_with_the_wormhole_potion() {
        let st = gamepad_state();
        let mut profile = redigit();
        // Redigit binds no QuickBuff on the gamepad; a player's own binding is the case this line shows.
        profile.mode_mut(InputMode::XBoxGamepad).key_status.set("QuickBuff", vec!["A".to_string()]);
        let env = InstructionEnv { spectating: 2, can_wormhole_to_spectating: true, ..weapon_env() };
        assert_eq!(
            compose(&st, &profile, &env),
            "[g:17]/[g:18]: Change target   [g:8]: Return   [g:0]: Use wormhole potion   "
        );
    }

    #[test]
    fn state_14_building_mode_shows_cancel_and_the_item_line() {
        let mut st = gamepad_state();
        st.in_building_mode = true;
        // Cancel: Inventory (Y) and MouseRight (B) of the gameplay mode (lines 71 and 65), then the item line.
        assert_eq!(compose(&st, &redigit(), &weapon_env()), format!("{JUMP}{HOTBAR}[g:3]/[g:1]: Cancel   {ATTACK}"));
    }

    #[test]
    fn state_15_wiring_ui_open_shows_select_and_close() {
        let st = gamepad_state();
        let env = InstructionEnv { wires_ui_open: true, ..weapon_env() };
        assert_eq!(compose(&st, &redigit(), &env), format!("{JUMP}{HOTBAR}[g:9]: Select   [g:1]: Close   "));
    }

    #[test]
    fn state_16_npc_talk_hides_the_grapple_line() {
        let st = gamepad_state();
        let env = InstructionEnv {
            quick_grapple_item: true,
            smart_interact_showing_genuine: true,
            has_smart_interact_target: true,
            smart_interact_npc: 5,
            ..weapon_env()
        };
        assert_eq!(compose(&st, &redigit(), &env), format!("{JUMP}{HOTBAR}{ATTACK}[g:1]: Talk   "));
    }

    #[test]
    fn state_17_readable_tile_reads_and_unreadable_uses() {
        let st = gamepad_state();
        let read = InstructionEnv {
            smart_interact_showing_genuine: true,
            has_smart_interact_target: true,
            smart_interact_x: 10,
            smart_interact_y: 10,
            smart_interact_tile_read: true,
            ..weapon_env()
        };
        assert_eq!(compose(&st, &redigit(), &read), format!("{JUMP}{HOTBAR}{ATTACK}[g:1]: Read   "));
        let use_it = InstructionEnv { smart_interact_tile_read: false, ..read };
        assert_eq!(compose(&st, &redigit(), &use_it), format!("{JUMP}{HOTBAR}{ATTACK}[g:1]: Use   "));
    }

    #[test]
    fn state_18_projectile_interaction_says_use() {
        let st = gamepad_state();
        let env = InstructionEnv { smart_interact_proj: 3, smart_interact_showing_fake: true, ..weapon_env() };
        // Fake only: flag2 is true, so the grapple line is off the shown set; the shared grapple is occupied.
        assert_eq!(compose(&st, &redigit(), &env), format!("{JUMP}{HOTBAR}{ATTACK}[g:1]: Use   "));
    }

    #[test]
    fn state_19_wires_tool_mode_says_wiring_options() {
        let st = gamepad_state();
        let env = InstructionEnv { wires_draw_tool_mode_ui: true, ..weapon_env() };
        assert_eq!(compose(&st, &redigit(), &env), format!("{JUMP}{HOTBAR}{ATTACK}[g:1]: Wiring Options   "));
    }

    #[test]
    fn state_20_right_fire_item_says_alt_action() {
        let st = gamepad_state();
        let mut env = weapon_env();
        env.selected_item.has_right_fire = true;
        assert_eq!(compose(&st, &redigit(), &env), format!("{JUMP}{HOTBAR}{ATTACK}[g:1]: Alt. Action   "));
    }

    #[test]
    fn state_21_ammo_and_building_items_fall_back_to_action_or_build() {
        let st = gamepad_state();
        // Damage with ammo is not an attack: a non-tile item says Action.
        let ammo = InstructionEnv { selected_item: InstructionItem { damage: 5, ammo: 1, ..InstructionItem::default() }, ..InstructionEnv::default() };
        assert_eq!(compose(&st, &redigit(), &ammo), format!("{JUMP}{HOTBAR}[g:9]: Action   "));
        // A tile item (createTile 5) says Build.
        let tile = InstructionEnv { selected_item: InstructionItem { create_tile: 5, ..InstructionItem::default() }, ..InstructionEnv::default() };
        assert_eq!(compose(&st, &redigit(), &tile), format!("{JUMP}{HOTBAR}[g:9]: Build   "));
    }

    #[test]
    fn grapple_occupied_rules() {
        let weapon = InstructionItem { damage: 10, ..InstructionItem::default() };
        let right_fire = InstructionItem { has_right_fire: true, ..InstructionItem::default() };
        // Nothing takes the key: the item's right-fire flag decides.
        let plain = InstructionEnv::default();
        assert!(!grapple_instruction_occupied(&plain, &weapon, true));
        assert!(grapple_instruction_occupied(&plain, &right_fire, true));
        // A genuine target with a target: occupied.
        let genuine = InstructionEnv { smart_interact_showing_genuine: true, has_smart_interact_target: true, ..plain };
        assert!(grapple_instruction_occupied(&genuine, &weapon, true));
        // A fake target only, with showGrapple false: not occupied by it.
        let fake = InstructionEnv { smart_interact_showing_fake: true, ..plain };
        assert!(!grapple_instruction_occupied(&fake, &weapon, true));
        assert!(grapple_instruction_occupied(&fake, &weapon, false));
        // The tool mode occupies it.
        let tool = InstructionEnv { wires_draw_tool_mode_ui: true, ..plain };
        assert!(grapple_instruction_occupied(&tool, &weapon, true));
    }

    #[test]
    fn should_show_follows_using_gamepad() {
        let mut st = InputState::new();
        st.input_mode = InputMode::Keyboard;
        assert!(!should_show_instructions_for_gamepad(&st));
        st.input_mode = InputMode::XBoxGamepadUI;
        assert!(should_show_instructions_for_gamepad(&st));
    }

    #[test]
    fn localize_key_maps_the_two_mouse_names_only() {
        let lookup = TestLookup;
        assert_eq!(localize_key("Mouse1", &lookup), "Left Click");
        assert_eq!(localize_key("Mouse2", &lookup), "Right Click");
        assert_eq!(localize_key("Mouse3", &lookup), "Mouse3");
        assert_eq!(localize_key("W", &lookup), "W");
    }

    #[test]
    fn build_command_quirks() {
        let lookup = TestLookup;
        let a = vec![s("A")];
        let b = vec![s("B")];
        let none: Vec<String> = Vec::new();
        assert_eq!(build_command("X", &[], &lookup), "");
        assert_eq!(build_command("Jump", &[&a], &lookup), "[g:0]: Jump   ");
        assert_eq!(build_command("Jump", &[&a, &b], &lookup), "[g:0]/[g:1]: Jump   ");
        // An empty later list is skipped; an empty first list with a later one gives the leading "/".
        assert_eq!(build_command("Jump", &[&a, &none], &lookup), "[g:0]: Jump   ");
        assert_eq!(build_command("Jump", &[&none, &b], &lookup), "/[g:1]: Jump   ");
        // Everything empty: no command at all.
        assert_eq!(build_command("Jump", &[&none, &none], &lookup), "");
    }

    #[test]
    fn glyph_and_raw_lists() {
        let lookup = TestLookup;
        let list = vec![s("Mouse1"), s("W")];
        assert_eq!(generate_raw_input_list(&list, &lookup), "Left Click/W");
        assert_eq!(generate_glyph_list(&[s("RightTrigger"), s("Y")], &lookup), "[g:9]/[g:3]");
        // A key with no glyph is its own name.
        assert_eq!(generate_glyph_list(&[s("Mouse1")], &lookup), "Mouse1");
        assert_eq!(generate_glyph_list(&[], &lookup), "");
        assert_eq!(generate_raw_input_list(&[], &lookup), "");
    }

    #[test]
    fn input_tag_follows_the_current_mode() {
        let lookup = TestLookup;
        let profile = redigit();
        let mut pad = gamepad_state();
        // The gameplay binding of MouseLeft is RightTrigger; the UI binding is A (presets_gen lines 64 and 85).
        assert_eq!(generate_input_tag_for_current_gamemode(&pad, &profile, true, "MouseLeft", &lookup), "[g:9]");
        assert_eq!(generate_input_tag_for_current_gamemode(&pad, &profile, false, "MouseLeft", &lookup), "[g:0]");
        // Keyboard: the raw names of the keyboard binding (Mouse1 is Left Click).
        pad.input_mode = InputMode::Keyboard;
        assert_eq!(generate_input_tag_for_current_gamemode(&pad, &profile, true, "MouseLeft", &lookup), "Left Click");
        assert_eq!(generate_input_tag_for_current_gamemode(&pad, &profile, true, "Up", &lookup), "W");
    }

    #[test]
    fn build_command_over_the_four_presets() {
        // Jump (gameplay) and Inventory (UI) of each preset, derived from presets_gen.rs:
        // Redigit Jump LeftTrigger (70), Inventory UI B and Y (92-93); Yoraiz0r Jump LeftTrigger (168), Inventory UI Y (190);
        // ConsolePS Jump A (265), Inventory UI B and Y (286-287); ConsoleXBox Jump A (362), Inventory UI B and Y (383-384).
        let cases: [(PresetProfiles, &str, &str); 4] = [
            (PresetProfiles::Redigit, "[g:8]: Jump   ", "[g:1]/[g:3]: Close   "),
            (PresetProfiles::Yoraiz0r, "[g:8]: Jump   ", "[g:3]: Close   "),
            (PresetProfiles::ConsolePS, "[g:0]: Jump   ", "[g:1]/[g:3]: Close   "),
            (PresetProfiles::ConsoleXBox, "[g:0]: Jump   ", "[g:1]/[g:3]: Close   "),
        ];
        let lookup = TestLookup;
        for (style, jump, inventory) in cases {
            let p = profile_for(style);
            assert_eq!(build_command("Jump", &[keys(p.mode(InputMode::XBoxGamepad), "Jump")], &lookup), jump, "{style:?}");
            assert_eq!(build_command("Close", &[keys(p.mode(InputMode::XBoxGamepadUI), "Inventory")], &lookup), inventory, "{style:?}");
        }
        // Every preset name in the table resolves to a preset that the four cases cover.
        assert_eq!(PRESET_PROFILES.len(), 4);
    }

    #[test]
    fn the_map_line_for_each_preset_uses_its_own_ui_bindings() {
        // The map text (state 6 shape) with each preset: Close uses the UI Inventory, which differs per preset.
        let st = gamepad_state();
        let env = InstructionEnv { map_fullscreen: true, ..weapon_env() };
        let yoraiz0r = compose(&st, &profile_for(PresetProfiles::Yoraiz0r), &env);
        assert!(yoraiz0r.contains("[g:3]: Close   "), "{yoraiz0r}");
        let ps = compose(&st, &profile_for(PresetProfiles::ConsolePS), &env);
        assert!(ps.contains("[g:1]/[g:3]: Close   "), "{ps}");
    }

    /// The setup of compose state `n` (the same as state_01..state_15 above), for the dump.
    fn dump_case(n: i32) -> (InputState, PlayerInputProfile, InstructionEnv) {
        let mut st = gamepad_state();
        let mut env = weapon_env();
        let mut profile = redigit();
        match n {
            1 => {}
            2 => {
                st.grapple_and_interact_are_shared = false;
                env.quick_grapple_item = true;
            }
            3 => env.quick_grapple_item = true,
            4 => {
                env.can_toggle_pan_control_with_interact = true;
                env.quick_grapple_item = true;
            }
            5 => {
                st.grapple_and_interact_are_shared = false;
                env.can_toggle_pan_control_with_interact = true;
                env.quick_grapple_item = true;
            }
            6 => env.map_fullscreen = true,
            7 => {
                env.map_fullscreen = true;
                env.net_mode_client = true;
                env.player_has_item_2997 = true;
            }
            10 => {
                env.dead = true;
                env.spectating = -1;
            }
            11 => {
                env.dead = true;
                env.can_death_spectate = true;
                env.anyone_to_spectate = true;
                env.spectating = -1;
            }
            12 => env.spectating = 2,
            13 => {
                env.spectating = 2;
                env.can_wormhole_to_spectating = true;
                profile.mode_mut(InputMode::XBoxGamepad).key_status.set("QuickBuff", vec!["A".to_string()]);
            }
            14 => st.in_building_mode = true,
            15 => env.wires_ui_open = true,
            _ => panic!("no compose state {n}"),
        }
        (st, profile, env)
    }

    /// Probe pass E1: the compose lines of the fifteen gamepad states, in vanilla's dump format (`[ins-compose] state_NN`),
    /// written to `compose.rust.dump` in `TRS_TEXT_DUMP_DIR`. The English texts and the glyph tags are the real ones
    /// (text_dump.rs). States 08 and 09 are the navigator's text and are not written here (see the status).
    #[test]
    #[ignore]
    fn write_compose_text_dump() {
        let dir = std::env::var("TRS_TEXT_DUMP_DIR").expect("TRS_TEXT_DUMP_DIR");
        let lookup = crate::text_dump::TsvEnglish::load(&crate::text_dump::GLYPHS);
        let mut out = String::new();
        for n in 1..=15 {
            if n == 8 || n == 9 {
                // Probe pass E1b: the UI branch of the compose is the navigator's text (PlayerInput.cs 1818-1820).
                let kc = profile_for(PresetProfiles::Redigit).mode(InputMode::XBoxGamepadUI).clone();
                let text = crate::pages_inventory::navigator_instructions_text(Box::new(crate::text_dump::TsvEnglish::load(&crate::text_dump::GLYPHS)), kc);
                out.push_str(&format!("[ins-compose] state_{n:02} {text}\n"));
                continue;
            }
            let (st, profile, env) = dump_case(n);
            let text = compose_instructions_for_gamepad(&st, &profile, &env, &lookup);
            out.push_str(&format!("[ins-compose] state_{n:02} {text}\n"));
        }
        std::fs::write(format!("{dir}/compose.rust.dump"), out).expect("write compose.rust.dump");
    }
}
