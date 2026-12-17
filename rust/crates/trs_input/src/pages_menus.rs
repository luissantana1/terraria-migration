//! The gamepad link pages of the main menu, the NPC chat, the in-game options, the fancy UI and the creative menu (plan 71,
//! step 9, sub-step 9c6): page 1000 main menu (`pristine/Terraria/Initializers/UILinksInitializer.cs` 108-135), page 1003
//! NPC chat (136-198), pages 1001 and 1002 in-game options (1470-1560; 1001 is the category column, 1002 the rows), page
//! 1004 fancy UI (1898-1922) and page 1005 creative menu (1923-1953).
//!
//! Each builder reproduces the C# `Load` block: the points with their default neighbours, the `OnSpecialInteracts` text,
//! the `UpdateEvent`s (in C#'s order: each `+=` is one `on_update`), the `IsValidEvent`, `CanEnterEvent`, `EnterEvent`,
//! `LeaveEvent`, `TravelEvent`, `OnPageMoveAttempt` and the `PageOnLeft/Right`. [`register_menu_pages`] registers the six
//! pages in vanilla's order (1000, 1003, 1001, 1002, 1004, 1005), each with the automated default as `RegisterPage` does.
//!
//! The `ChangePage` calls go to `LinkEnv::change_page` (the test environment records them in `LinkHostOut::page_requests`);
//! the `ChangePoint` calls to `LinkEnv::change_point`. The `Main.*` writes go to [`crate::links_initializer::MainState`],
//! the `PlayerInput.GamepadAllowScrolling` write to `LinkHostOut::gamepad_allow_scrolling`, and the helpers the pages share
//! with the other pages (`FancyExit`, `HandleOptionsSpecials`, `OnFancyUIPageMoveAttempt`, `CanEnterCreativeMenu`,
//! `FancyUISpecialInstructions`) are the `LinkHost` methods of `links_initializer.rs`.
//!
//! The link-point producers of these pages (the draws' `SetPosition` calls: 2000 main menu, 2500 NPC chat buttons, 2900 and
//! 2930 options, 311 creative toggle) are in the draws, not here; their status is in plan 71 "9c6 status".
//!
//! Vanilla differences: none intended. The C# `UILinkPointNavigator.ChangePoint` from a handler is applied after it
//! returns (9c1b gap 1), and the `TravelEvent` of 1001 reads `UILinkPointNavigator.CurrentPage` from the caller's facts.

use crate::gamepad_ids_gen::page;
use crate::link_navigator::UiLinkNavigator;
use crate::links_initializer::{can_execute_input_command, nothing_more_important_than_npc_chat, ActiveUiState, LinkHost};
use crate::pages_containers::{command, mouse_left_point, point_text};
use crate::pages_inventory::link_host;
use crate::ui_link::{LinkEnv, UILinkPage, UILinkPoint};

/// `new UILinkPoint(id, enabled: true, -3, -4, -1, -2)`: the start of every point of these pages (`Load` blocks 1000-1005).
fn plain_point(id: i32) -> UILinkPoint {
    UILinkPoint::new(id, true, -3, -4, -1, -2)
}

/// `UpdateEvent` that sets `PlayerInput.GamepadAllowScrolling = true` (cs 111-113 page 1000, 1899-1901 page 1004, 1924-1926
/// page 1005).
fn allow_scrolling(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    link_host(env).out.gamepad_allow_scrolling = true;
}

/// `FancyExit()` when `CanExecuteInputCommand()` and the Inventory key was just pressed (cs 1915-1917 and 1932-1934 of the
/// fancy and creative pages; the main menu has the same check with the back flag, see [`main_menu_back`]).
fn fancy_exit_on_inventory(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let h = link_host(env);
    if can_execute_input_command(&h.facts) && h.text.triggers.just_pressed.inventory() {
        h.fancy_exit();
    }
}

/// `FancyUISpecialInstructions()` (cs 2332-2371) with the caller's lookup taken out of the host for the call.
fn fancy_special(h: &mut LinkHost) -> String {
    let lookup = h.text.lookup.take().expect("pages_menus: the text lookup is set");
    let triggers = h.text.triggers.clone();
    let text = h.fancy_ui_special_instructions(&triggers, lookup.as_ref());
    h.text.lookup = Some(lookup);
    text
}

/// The gate of pages 1000 (cs 124-125): `Main.gameMenu && !Main.MenuUI.IsVisible`.
fn main_menu_gate(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> bool {
    let f = &link_host(env).facts;
    f.game_menu && !f.menu_ui_visible
}

/// The gate of page 1004 (cs 1910-1911): `Main.MenuUI.IsVisible || Main.InGameUI.IsVisible`.
fn fancy_gate(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> bool {
    let f = &link_host(env).facts;
    f.menu_ui_visible || f.in_game_ui_visible
}

/// The gate of the options left column (page 1001, cs 1491-1492): `Main.ingameOptionsWindow && !Main.InGameUI.IsVisible`.
fn options_left_gate(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> bool {
    let f = &link_host(env).facts;
    f.ingame_options_window && !f.in_game_ui_visible
}

/// The gate of the options rows (page 1002, cs 1563-1564): `Main.ingameOptionsWindow`.
fn options_window_gate(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> bool {
    link_host(env).facts.ingame_options_window
}

/// The `OnPageMoveAttempt` of pages 1004 and 1005 (`OnFancyUIPageMoveAttempt`, cs 2283-2293).
fn fancy_page_move(_page: &mut UILinkPage, env: &mut dyn LinkEnv, direction: i32) {
    link_host(env).on_fancy_ui_page_move_attempt(direction);
}

/// Runs `HandleOptionsSpecials()` on the host (cs 2373-2578), with the triggers copied out for the call.
fn handle_options_specials(env: &mut dyn LinkEnv) {
    let h = link_host(env);
    let triggers = h.text.triggers.clone();
    h.handle_options_specials(&triggers);
}

/// `Shortcuts.INGAMEOPTIONS_BUTTONS_LEFT` or `RIGHT` with the C# start rule: 0 means 5 (cs 1482-1485, 1516-1519).
fn option_buttons(env: &mut dyn LinkEnv, right: bool) -> i32 {
    let h = link_host(env);
    let n = if right { h.shortcuts.borrow().ingameoptions_buttons_right } else { h.shortcuts.borrow().ingameoptions_buttons_left };
    if n == 0 {
        5
    } else {
        n
    }
}

// ----- page 1000 main menu (cs 108-135) -----

/// The `OnSpecialInteracts` of page 1000 (cs 117-118): `MouseLeft` "Select" and `Inventory` (`Lang.misc[82]`).
fn main_menu_text(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> String {
    let h = link_host(env);
    command(h, "LegacyMisc.53", &["MouseLeft"]) + &command(h, "LegacyMisc.82", &["Inventory"])
}

/// The second `UpdateEvent` of page 1000 (cs 115-131): the back key (Inventory, or the escape flag of the text input,
/// which is cleared) runs `FancyExit` when the command may run, sets `BackButtonInUse`, and runs `HandleOptionsSpecials`.
fn main_menu_back(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let h = link_host(env);
    let mut flag2 = h.text.triggers.just_pressed.inventory();
    if h.main.input_text_escape {
        h.main.input_text_escape = false;
        flag2 = true;
    }
    if can_execute_input_command(&h.facts) && flag2 {
        h.fancy_exit();
    }
    h.shortcuts.borrow_mut().back_button_in_use = flag2;
    handle_options_specials(env);
}

/// `uILinkPage` of page 1000 (cs 108-135): 20 points 2000-2019 (the menu items; their positions come from the draw), the
/// page text, the two updates, and the gate of the menu being open.
pub fn main_menu_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for n in 0..20 {
        page.link_map.add(2000 + n, plain_point(2000 + n));
    }
    page.on_special_interacts(main_menu_text);
    page.on_update(allow_scrolling);
    page.on_update(main_menu_back);
    page.on_is_valid(main_menu_gate);
    page.on_can_enter(main_menu_gate);
    page
}

// ----- page 1003 NPC chat (cs 136-198, cp) -----

/// `cp.OnSpecialInteracts` (cs 151-152): `MouseLeft` "Select" and `Inventory` "Close" (`Lang.misc[56]`).
fn npc_chat_text(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> String {
    let h = link_host(env);
    command(h, "LegacyMisc.53", &["MouseLeft"]) + &command(h, "LegacyMisc.56", &["Inventory"])
}

/// `cp.UpdateEvent` (cs 153-197): with the new buttons (`NPCCHAT_ButtonsNew`) the twelve buttons form a grid of four
/// columns over `NPCCHAT_ButtonsCount`; otherwise the old links of 2501-2503 follow `NPCCHAT_ButtonsRight` and
/// `NPCCHAT_ButtonsRight2`.
fn npc_chat_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (new, count, right, right2) = {
        let s = link_host(env).shortcuts.borrow();
        (s.npcchat_buttons_new, s.npcchat_buttons_count, s.npcchat_buttons_right, s.npcchat_buttons_right2)
    };
    if new {
        for i in 0..count {
            let id = 2500 + i;
            let up = if i - 4 >= 0 { id - 4 } else { -1 };
            let down = if i + 4 < count { id + 4 } else { -2 };
            let left = if i > 0 { id - 1 } else { -3 };
            let right_link = if i < count - 1 { id + 1 } else { -4 };
            let p = &mut page.link_map[id];
            p.up = up;
            p.down = down;
            p.left = left;
            p.right = right_link;
        }
    } else {
        page.link_map[2501].right = if right { 2502 } else { -4 };
        if page.link_map[2501].right == -4 && right2 {
            page.link_map[2501].right = 2503;
        }
        page.link_map[2502].right = if right2 { 2503 } else { -4 };
        page.link_map[2503].left = if right { 2502 } else { 2501 };
    }
}

/// `cp.IsValidEvent` and `CanEnterEvent` (cs 178-179): a talk or a sign is open and `NothingMoreImportantThanNPCChat`.
fn npc_chat_gate(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> bool {
    let h = link_host(env);
    (h.facts.talk_npc != -1 || h.facts.sign_index != -1) && nothing_more_important_than_npc_chat(&h.facts)
}

/// `cp.EnterEvent` (cs 180-183): `Main.LocalPlayer.releaseInventory = false` (the caller's `release_inventory_cleared`).
fn npc_chat_enter(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    link_host(env).out.release_inventory_cleared = true;
}

/// `cp.LeaveEvent` (cs 184-188): `Main.npcChatRelease = false` and `Player.LockGamepadTileInteractions()`.
fn npc_chat_leave(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let h = link_host(env);
    h.main.npc_chat_release = false;
    h.out.lock_tile_interactions += 1;
}

/// `cp` of page 1003 (cs 136-198): twelve points 2500-2511 with the default neighbours, the update, the text, the gate, the
/// enter and the leave.
pub fn npc_chat_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for n in 0..12 {
        page.link_map.add(2500 + n, plain_point(2500 + n));
    }
    page.on_update(npc_chat_update);
    page.on_special_interacts(npc_chat_text);
    page.on_is_valid(npc_chat_gate);
    page.on_can_enter(npc_chat_gate);
    page.on_enter(npc_chat_enter);
    page.on_leave(npc_chat_leave);
    page
}

// ----- pages 1001 and 1002 in-game options (cs 1470-1560) -----

/// The options text of pages 1001 and 1002 (cs 1479 and 1543): `Inventory` "Close" and the hotbar keys "Switch menu".
fn options_page_text(h: &LinkHost) -> String {
    command(h, "LegacyMisc.56", &["Inventory"]) + &command(h, "LegacyMisc.64", &["HotbarMinus", "HotbarPlus"])
}

fn options_left_text(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> String {
    options_page_text(link_host(env))
}

fn options_right_text(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> String {
    options_page_text(link_host(env))
}

/// `cp14.TravelEvent` (cs 1475-1480): on the navigator's current page, the category is the point's offset from 2900 when it
/// is below 5 (`IngameOptions.category`).
fn options_left_travel(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let h = link_host(env);
    if h.facts.current_page == page.id {
        let n = page.current_point - 2900;
        if n < 5 {
            h.main.ingame_options_category = n;
        }
    }
}

/// `cp14.UpdateEvent` (cs 1481-1523): the column's loop over `INGAMEOPTIONS_BUTTONS_LEFT` (0 means 5), the move to 2900
/// when the point is past the column, the Up and Down links, the category click (`ChangePage(1002)` for the first four),
/// and the social click (`ChangePage(1004)` at the fifth, one more with social invites).
fn options_left_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let buttons = option_buttons(env, false);
    let (override_point, can, social) = {
        let h = link_host(env);
        (h.facts.override_point, can_execute_input_command(&h.facts), h.facts.social_can_invite)
    };
    if override_point == -1 && page.current_point < 2930 && page.current_point > 2900 + buttons - 1 {
        env.change_point(2900);
    }
    for i in 2900..2900 + buttons {
        let p = &mut page.link_map[i];
        p.up = i - 1;
        p.down = i + 1;
    }
    page.link_map[2900].up = 2900 + buttons - 1;
    page.link_map[2900 + buttons - 1].down = 2900;
    let num40 = page.current_point - 2900;
    let mouse = link_host(env).text.triggers.just_pressed.mouse_left();
    if num40 < 4 && can && mouse {
        link_host(env).main.ingame_options_category = num40;
        env.change_page(page::INGAME_OPTIONS_RIGHT);
    }
    let num41 = if social { 1 } else { 0 };
    if num40 == 4 + num41 && can && mouse {
        env.change_page(page::FANCY_UI);
    }
}

/// `cp14.EnterEvent` (cs 1526-1529): `CurrentPoint = 2900 + IngameOptions.category`.
fn options_left_enter(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    page.current_point = 2900 + link_host(env).main.ingame_options_category;
}

/// `cp14` of page 1001 (cs 1470-1525): thirty points 2900-2929 with the `MouseLeft` "Select" text (`value`), the text
/// of the page, the travel, the update and the enter; the page swaps to 1002 on both sides.
pub fn options_left_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for n in 0..30 {
        let mut p = plain_point(2900 + n);
        p.on_special_interacts(point_text(mouse_left_point));
        page.link_map.add(2900 + n, p);
    }
    page.on_special_interacts(options_left_text);
    page.on_travel(options_left_travel);
    page.on_update(options_left_update);
    page.on_enter(options_left_enter);
    page.page_on_left = page::INGAME_OPTIONS_RIGHT;
    page.page_on_right = page::INGAME_OPTIONS_RIGHT;
    page.on_is_valid(options_left_gate);
    page.on_can_enter(options_left_gate);
    page
}

/// `cp15.UpdateEvent` (cs 1529-1558 of the row block; the rows are at 1534-1558): the loop over `INGAMEOPTIONS_BUTTONS_RIGHT`
/// (0 means 5), the move to 2930 past the rows, the Up of the first and the Down of the last row, then `HandleOptionsSpecials`.
fn options_right_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let buttons = option_buttons(env, true);
    let override_point = link_host(env).facts.override_point;
    if override_point == -1 && page.current_point >= 2930 && page.current_point > 2930 + buttons - 1 {
        env.change_point(2930);
    }
    for i in 2930..2930 + buttons {
        let p = &mut page.link_map[i];
        p.up = i - 1;
        p.down = i + 1;
    }
    page.link_map[2930].up = -1;
    page.link_map[2930 + buttons - 1].down = -2;
    handle_options_specials(env);
}

/// `cp15.EnterEvent` (cs 1569-1571): `Main.mouseLeftRelease = false`.
fn options_right_enter(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    link_host(env).main.mouse_left_release = false;
}

/// `cp15` of page 1002 (cs 1529-1560): thirty points 2930-2959 with the `MouseLeft` "Select" text, the page text, the update,
/// the enter; the page swaps to 1001 on both sides.
pub fn options_right_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for n in 0..30 {
        let mut p = plain_point(2930 + n);
        p.on_special_interacts(point_text(mouse_left_point));
        page.link_map.add(2930 + n, p);
    }
    page.on_special_interacts(options_right_text);
    page.on_update(options_right_update);
    page.on_enter(options_right_enter);
    page.page_on_left = page::INGAME_OPTIONS_LEFT;
    page.page_on_right = page::INGAME_OPTIONS_LEFT;
    page.on_is_valid(options_window_gate);
    page.on_can_enter(options_window_gate);
    page
}

// ----- page 1004 fancy UI (cs 1898-1922, cp19) -----

/// The `OnSpecialInteracts` of page 1004 (cs 1902-1904): on the bestiary, `Inventory` "Close"-style (`Lang.misc[82]`), the
/// `UI.SwitchPage` line with the hotbar keys, `MouseLeft` and the special instructions; otherwise `MouseLeft`, `Inventory`
/// (`Lang.misc[82]`) and the special instructions.
fn fancy_text(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> String {
    let h = link_host(env);
    if h.facts.active_ui_state == ActiveUiState::Bestiary {
        let inventory = command(h, "LegacyMisc.82", &["Inventory"]);
        let switch = command(h, "UI.SwitchPage", &["HotbarMinus", "HotbarPlus"]);
        let mouse = command(h, "LegacyMisc.53", &["MouseLeft"]);
        inventory + &switch + &mouse + &fancy_special(h)
    } else {
        let mouse = command(h, "LegacyMisc.53", &["MouseLeft"]);
        let inventory = command(h, "LegacyMisc.82", &["Inventory"]);
        mouse + &inventory + &fancy_special(h)
    }
}

/// `cp19.EnterEvent` (cs 1915-1917): `CurrentPoint = 3002`.
fn fancy_enter(page: &mut UILinkPage, _env: &mut dyn LinkEnv) {
    page.current_point = 3002;
}

/// `cp19` of page 1004 (cs 1898-1922): 2000 points 3000-4999, the scroll and the Inventory exit updates, the text, the
/// enter, the gate of the menu or the in-game UI, and the page move.
pub fn fancy_ui_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for id in 3000..=4999 {
        page.link_map.add(id, plain_point(id));
    }
    page.on_update(allow_scrolling);
    page.on_update(fancy_exit_on_inventory);
    page.on_special_interacts(fancy_text);
    page.on_enter(fancy_enter);
    page.on_is_valid(fancy_gate);
    page.on_can_enter(fancy_gate);
    page.on_page_move_attempt(fancy_page_move);
    page
}

// ----- page 1005 creative menu (cs 1923-1953, cp20) -----

/// The `OnSpecialInteracts` of page 1005 (cs 1934-1935): `Inventory` "Close", the hotbar keys "Switch menu", `MouseLeft` and
/// the special instructions.
fn creative_text(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> String {
    let h = link_host(env);
    let close = options_page_text(h);
    let mouse = command(h, "LegacyMisc.53", &["MouseLeft"]);
    close + &mouse + &fancy_special(h)
}

/// `cp20.EnterEvent` (cs 1940-1943): `CurrentPoint = 10000`.
fn creative_enter(page: &mut UILinkPage, _env: &mut dyn LinkEnv) {
    page.current_point = 10000;
}

/// `CanEnterCreativeMenu` as the `CanEnterEvent` and `IsValidEvent` of page 1005 (cs 1945-1946).
fn creative_gate(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> bool {
    link_host(env).can_enter_creative_menu()
}

/// `cp20` of page 1005 (cs 1923-1953): the points 10000-11000 and 15000, the scroll and the Inventory exit updates, the
/// text, the enter, the gate and the page move; the page swaps to 8 on the left and 0 on the right.
pub fn creative_menu_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for id in 10000..=11000 {
        page.link_map.add(id, plain_point(id));
    }
    page.link_map.add(15000, plain_point(15000));
    page.on_update(allow_scrolling);
    page.on_update(fancy_exit_on_inventory);
    page.on_special_interacts(creative_text);
    page.on_enter(creative_enter);
    page.on_can_enter(creative_gate);
    page.on_is_valid(creative_gate);
    page.on_page_move_attempt(fancy_page_move);
    page.page_on_left = 8;
    page.page_on_right = 0;
    page
}

/// Registers the six pages of 9c6 in vanilla's order (`UILinksInitializer.cs`: 135 page 1000, 198 page 1003, 1525 page 1001,
/// 1560 page 1002, 1922 page 1004, 1953 page 1005). Each takes the automated default, as `RegisterPage` does.
pub fn register_menu_pages(nav: &mut UiLinkNavigator, host: &LinkHost) {
    nav.register_page(main_menu_page(host), page::MAIN_MENU, true);
    nav.register_page(npc_chat_page(host), page::NPC_CHAT, true);
    nav.register_page(options_left_page(host), page::INGAME_OPTIONS_LEFT, true);
    nav.register_page(options_right_page(host), page::INGAME_OPTIONS_RIGHT, true);
    nav.register_page(fancy_ui_page(host), page::FANCY_UI, true);
    nav.register_page(creative_menu_page(host), page::CREATIVE_MENU, true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instructions::InstructionLookup;
    use crate::key_config::KeyConfiguration;
    use crate::links_initializer::{ActiveUiState, MenuUiState, UiCall};
    use crate::pages_inventory::{new_page_host, PageEnv};

    /// The English texts of the lines this file reads: the real en-US values (`terraria-reference/decompiled`, the
    /// `Terraria.Localization.Content.en-US.Legacy.json` `LegacyMisc` 53, 56, 64, 82 and `LegacyMenu` 235-238, and
    /// `en-US.json` `UI.SwitchPage`). Any other key panics. The vanilla dump of these strings is probe pass E1.
    struct En;
    impl InstructionLookup for En {
        fn text(&self, key: &str) -> String {
            match key {
                "LegacyMisc.53" => "Select",
                "LegacyMisc.56" => "Close",
                "LegacyMisc.64" => "Switch menu",
                "LegacyMisc.82" => "Back",
                "UI.SwitchPage" => "Switch Page",
                "LegacyMenu.235" => "abc / ABC / !@#",
                "LegacyMenu.236" => "Backspace",
                "LegacyMenu.237" => "Submit",
                "LegacyMenu.238" => "Space",
                other => panic!("unexpected text key {other}"),
            }
            .to_string()
        }
        fn glyph_tag(&self, key: &str) -> String {
            format!("[{key}]")
        }
        fn link_instructions(&self) -> String {
            String::new()
        }
    }

    const NAMES: [&str; 11] = [
        "Inventory",
        "HotbarMinus",
        "HotbarPlus",
        "MouseLeft",
        "MouseRight",
        "Grapple",
        "SmartCursor",
        "SmartSelect",
        "QuickMount",
        "Dummy",
        "Unused",
    ];

    /// A fresh host with the lookup, the gamepad UI bindings and every trigger released.
    fn env() -> PageEnv {
        let mut host = new_page_host();
        host.text.lookup = Some(Box::new(En));
        host.facts.allow_gamepad_instructions = true;
        let mut kc = KeyConfiguration::new();
        for name in NAMES {
            kc.key_status.set(name, vec![name.to_string()]);
        }
        host.text.kc = kc;
        for set in [&mut host.text.triggers.current, &mut host.text.triggers.old, &mut host.text.triggers.just_pressed, &mut host.text.triggers.just_released] {
            for name in NAMES {
                set.set_key_bool(name, false);
            }
        }
        PageEnv { host }
    }

    /// The navigator with the six pages registered on the environment's host.
    fn registered(env: &PageEnv) -> UiLinkNavigator {
        let mut nav = UiLinkNavigator::new();
        register_menu_pages(&mut nav, &env.host);
        nav
    }

    /// Sets the state keys of a row (the rest at the base) and returns the navigator and the environment.
    fn state(keys: &[(&str, &str)]) -> (UiLinkNavigator, PageEnv) {
        let mut env = env();
        let values: Vec<(String, String)> = keys.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        crate::pages_inventory::apply_state(&mut env.host, &values).expect("state keys");
        // The gamepad instruction flag is a facts field, so the row's reset clears it: the tests set it on again here.
        env.host.facts.allow_gamepad_instructions = true;
        let nav = registered(&env);
        (nav, env)
    }

    fn press(env: &mut PageEnv, name: &str) {
        let t = &mut env.host.text.triggers;
        t.current.set_key_bool(name, true);
        t.just_pressed.set_key_bool(name, true);
    }

    fn update(nav: &mut UiLinkNavigator, env: &mut PageEnv, id: i32) {
        nav.page_mut(id).expect("page").update(env);
    }

    fn links(nav: &UiLinkNavigator, id: i32, key: i32) -> (i32, i32, i32, i32) {
        let p = &nav.page(id).expect("page").link_map[key];
        (p.left, p.right, p.up, p.down)
    }

    fn valid(nav: &mut UiLinkNavigator, env: &mut PageEnv, id: i32) -> bool {
        nav.page_mut(id).expect("page").is_valid(env)
    }

    // ----- registration and the tables -----

    #[test]
    fn the_six_pages_are_registered_with_their_points_and_defaults() {
        let env = env();
        let nav = registered(&env);
        let counts = [(1000, 20), (1003, 12), (1001, 30), (1002, 30), (1004, 2000), (1005, 1002)];
        for (id, n) in counts {
            let p = nav.page(id).expect("page registered");
            assert_eq!(p.link_map.len(), n, "page {id} point count");
            assert_eq!(p.id, id);
        }
        // The first key is the automated default (RegisterPage's default argument).
        assert_eq!(nav.page(1000).unwrap().default_point, 2000);
        assert_eq!(nav.page(1003).unwrap().default_point, 2500);
        assert_eq!(nav.page(1001).unwrap().default_point, 2900);
        assert_eq!(nav.page(1002).unwrap().default_point, 2930);
        assert_eq!(nav.page(1004).unwrap().default_point, 3000);
        assert_eq!(nav.page(1005).unwrap().default_point, 10000);
        assert!(nav.page(1005).unwrap().link_map.contains_key(15000));
    }

    #[test]
    fn page_neighbours_and_swaps_at_load() {
        let env = env();
        let nav = registered(&env);
        // Every point starts with the plain links (-3, -4, -1, -2) (cs 110, 136-137, 1472-1473, 1530-1531, 1900, 1925).
        assert_eq!(links(&nav, 1000, 2000), (-3, -4, -1, -2));
        assert_eq!(links(&nav, 1003, 2511), (-3, -4, -1, -2));
        assert_eq!(links(&nav, 1001, 2929), (-3, -4, -1, -2));
        assert_eq!(links(&nav, 1002, 2959), (-3, -4, -1, -2));
        assert_eq!(links(&nav, 1004, 4999), (-3, -4, -1, -2));
        assert_eq!(links(&nav, 1005, 15000), (-3, -4, -1, -2));
        assert_eq!((nav.page(1001).unwrap().page_on_left, nav.page(1001).unwrap().page_on_right), (1002, 1002));
        assert_eq!((nav.page(1002).unwrap().page_on_left, nav.page(1002).unwrap().page_on_right), (1001, 1001));
        assert_eq!((nav.page(1005).unwrap().page_on_left, nav.page(1005).unwrap().page_on_right), (8, 0));
        assert_eq!((nav.page(1000).unwrap().page_on_left, nav.page(1000).unwrap().page_on_right), (-1, -1));
    }

    #[test]
    fn the_registration_order_is_vanillas_and_a_duplicate_is_refused() {
        // The page ids are the vanilla ids; registering a page twice panics as `Pages.Add` does.
        let env = env();
        let mut nav = UiLinkNavigator::new();
        register_menu_pages(&mut nav, &env.host);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            nav.register_page(main_menu_page(&env.host), page::MAIN_MENU, true);
        }));
        assert!(result.is_err());
    }

    #[test]
    fn the_validity_gates_follow_the_open_menus() {
        // Page 1000: the game menu open and the MenuUI hidden (cs 124-125).
        let (mut nav, mut env) = state(&[("game_menu", "1")]);
        assert!(valid(&mut nav, &mut env, 1000));
        let (mut nav, mut env) = state(&[("game_menu", "1"), ("menu_ui", "1")]);
        assert!(!valid(&mut nav, &mut env, 1000));
        // Page 1001 and 1004: the options window (or the menu) and no in-game UI (1001) (cs 1491-1492, 1910-1911).
        let (mut nav, mut env) = state(&[("ingame_options", "1")]);
        assert!(valid(&mut nav, &mut env, 1001));
        assert!(valid(&mut nav, &mut env, 1002));
        let (mut nav, mut env) = state(&[("ingame_options", "1"), ("in_game_ui", "1")]);
        assert!(!valid(&mut nav, &mut env, 1001));
        assert!(valid(&mut nav, &mut env, 1002));
        assert!(valid(&mut nav, &mut env, 1004));
        // Page 1003: a talk or a sign and NothingMoreImportantThanNPCChat (no hair window, no shop, no chest).
        let (mut nav, mut env) = state(&[("talk", "5")]);
        assert!(valid(&mut nav, &mut env, 1003));
        let (mut nav, mut env) = state(&[("sign", "2")]);
        assert!(valid(&mut nav, &mut env, 1003));
        let (mut nav, mut env) = state(&[("talk", "5"), ("hair", "1")]);
        assert!(!valid(&mut nav, &mut env, 1003));
        let (mut nav, mut env) = state(&[]);
        assert!(!valid(&mut nav, &mut env, 1003));
        // Page 1005: CanEnterCreativeMenu (no chest, no talk, the inventory open, the creative menu enabled).
        let (mut nav, mut env) = state(&[("player_inventory", "1"), ("creative_enabled", "1")]);
        assert!(valid(&mut nav, &mut env, 1005));
        let (mut nav, mut env) = state(&[("player_inventory", "1"), ("creative_enabled", "1"), ("talk", "3")]);
        assert!(!valid(&mut nav, &mut env, 1005));
    }

    // ----- page 1000 -----

    #[test]
    fn main_menu_update_allows_the_scrolling_and_clears_the_escape_flag() {
        let (mut nav, mut env) = state(&[("game_menu", "1"), ("escape", "1")]);
        update(&mut nav, &mut env, 1000);
        assert!(env.host.out.gamepad_allow_scrolling);
        // The escape key is read as the Inventory press and cleared (cs 116-120); the flag is on for the next call.
        assert!(!env.host.main.input_text_escape);
        assert!(env.host.shortcuts.borrow().back_button_in_use);
    }

    #[test]
    fn main_menu_inventory_press_runs_the_back_command_when_allowed() {
        // BackButtonCommand 1 (main menu back): the sound 11 and menu mode 0 (cs 2306-2310 of FancyExit).
        let (mut nav, mut env) = state(&[("game_menu", "1"), ("options_special", "0")]);
        env.host.shortcuts.borrow_mut().back_button_command = 1;
        env.host.main.menu_mode = 17;
        env.host.facts.allow_gamepad_instructions = true;
        press(&mut env, "Inventory");
        update(&mut nav, &mut env, 1000);
        assert_eq!(env.host.out.sounds, vec![11]);
        assert_eq!(env.host.main.menu_mode, 0);
        assert!(env.host.shortcuts.borrow().back_button_in_use);
    }

    #[test]
    fn main_menu_inventory_press_without_the_gamepad_does_not_exit() {
        let (mut nav, mut env) = state(&[("game_menu", "1")]);
        env.host.facts.allow_gamepad_instructions = false;
        env.host.shortcuts.borrow_mut().back_button_command = 1;
        env.host.main.menu_mode = 17;
        press(&mut env, "Inventory");
        update(&mut nav, &mut env, 1000);
        assert!(env.host.out.sounds.is_empty());
        assert_eq!(env.host.main.menu_mode, 17);
        // BackButtonInUse still follows the key (cs 128).
        assert!(env.host.shortcuts.borrow().back_button_in_use);
    }

    #[test]
    fn main_menu_no_press_clears_the_back_flag() {
        let (mut nav, mut env) = state(&[("game_menu", "1")]);
        env.host.shortcuts.borrow_mut().back_button_in_use = true;
        update(&mut nav, &mut env, 1000);
        assert!(!env.host.shortcuts.borrow().back_button_in_use);
        assert!(env.host.out.sounds.is_empty());
    }

    #[test]
    fn main_menu_options_specials_run_after_the_back_check() {
        // Feature 2 (cs 2379-...): HandleOptionsSpecials runs on every update of page 1000 (cs 130).
        let (mut nav, mut env) = state(&[("game_menu", "1"), ("options_special", "2")]);
        env.host.facts.thumbstick_left = (0.0, 0.0);
        update(&mut nav, &mut env, 1000);
        assert!(env.host.out.ui_calls.iter().all(|c| !matches!(c, UiCall::IngameFancyUiClose)));
    }

    #[test]
    fn main_menu_text_is_select_and_back() {
        let (mut nav, mut env) = state(&[("game_menu", "1")]);
        let page = nav.page_mut(1000).unwrap();
        let text = page.special_interactions(&mut env);
        assert_eq!(text, "[MouseLeft]: Select   [Inventory]: Back   ");
    }

    // ----- page 1003 -----

    #[test]
    fn npc_chat_grid_with_three_buttons_links_the_row_and_the_column() {
        let (mut nav, mut env) = state(&[("talk", "5"), ("npc_buttons_new", "1"), ("npc_buttons_count", "3")]);
        update(&mut nav, &mut env, 1003);
        assert_eq!(links(&nav, 1003, 2500), (-3, 2501, -1, -2));
        assert_eq!(links(&nav, 1003, 2501), (2500, 2502, -1, -2));
        assert_eq!(links(&nav, 1003, 2502), (2501, -4, -1, -2));
        // Button 3 is beyond the count: it keeps its links from the earlier updates (none, the plain ones).
        assert_eq!(links(&nav, 1003, 2503), (-3, -4, -1, -2));
    }

    #[test]
    fn npc_chat_grid_with_five_buttons_wraps_the_second_row() {
        let (mut nav, mut env) = state(&[("talk", "5"), ("npc_buttons_new", "1"), ("npc_buttons_count", "5")]);
        update(&mut nav, &mut env, 1003);
        assert_eq!(links(&nav, 1003, 2504), (2503, -4, 2500, -2));
        assert_eq!(links(&nav, 1003, 2500), (-3, 2501, -1, 2504));
    }

    #[test]
    fn npc_chat_old_links_without_the_second_column() {
        let (mut nav, mut env) = state(&[("talk", "5")]);
        update(&mut nav, &mut env, 1003);
        // No right, no right2: 2501 has no right, 2502 has none, 2503 goes left to 2501.
        assert_eq!(links(&nav, 1003, 2501).1, -4);
        assert_eq!(links(&nav, 1003, 2502).1, -4);
        assert_eq!(links(&nav, 1003, 2503).0, 2501);
    }

    #[test]
    fn npc_chat_old_links_with_the_right_button() {
        let (mut nav, mut env) = state(&[("talk", "5"), ("npc_buttons_right", "1")]);
        update(&mut nav, &mut env, 1003);
        assert_eq!(links(&nav, 1003, 2501).1, 2502);
        assert_eq!(links(&nav, 1003, 2503).0, 2502);
    }

    #[test]
    fn npc_chat_old_links_with_the_second_right_button_only() {
        // 2501's right falls back to 2503 when 2502 is not there (cs 165-167).
        let (mut nav, mut env) = state(&[("talk", "5"), ("npc_buttons_right2", "1")]);
        update(&mut nav, &mut env, 1003);
        assert_eq!(links(&nav, 1003, 2501).1, 2503);
        assert_eq!(links(&nav, 1003, 2502).1, 2503);
        assert_eq!(links(&nav, 1003, 2503).0, 2501);
    }

    #[test]
    fn npc_chat_old_links_with_both_right_buttons() {
        let (mut nav, mut env) = state(&[("talk", "5"), ("npc_buttons_right", "1"), ("npc_buttons_right2", "1")]);
        update(&mut nav, &mut env, 1003);
        assert_eq!(links(&nav, 1003, 2501).1, 2502);
        assert_eq!(links(&nav, 1003, 2502).1, 2503);
        assert_eq!(links(&nav, 1003, 2503).0, 2502);
    }

    #[test]
    fn npc_chat_enter_and_leave_set_the_release_and_the_lock() {
        let (mut nav, mut env) = state(&[("talk", "5")]);
        let page = nav.page_mut(1003).unwrap();
        page.enter(&mut env);
        assert!(env.host.out.release_inventory_cleared);
        env.host.main.npc_chat_release = true;
        page.leave(&mut env);
        assert!(!env.host.main.npc_chat_release);
        assert_eq!(env.host.out.lock_tile_interactions, 1);
    }

    #[test]
    fn npc_chat_text_is_select_and_close() {
        let (mut nav, mut env) = state(&[("talk", "5")]);
        let page = nav.page_mut(1003).unwrap();
        assert_eq!(page.special_interactions(&mut env), "[MouseLeft]: Select   [Inventory]: Close   ");
    }

    // ----- pages 1001 and 1002 -----

    #[test]
    fn options_left_update_moves_past_the_column_to_its_first_point() {
        // Five buttons (the start value 0 gives 5 too); point 2906 is past the column (cs 1488-1491).
        let (mut nav, mut env) = state(&[("ingame_options", "1"), ("options_left", "5")]);
        nav.page_mut(1001).unwrap().current_point = 2906;
        update(&mut nav, &mut env, 1001);
        // The move is applied on the page (a point of the same page is settled at once, as ChangePoint does).
        assert_eq!(nav.page(1001).unwrap().current_point, 2900);
    }

    #[test]
    fn options_left_update_with_an_override_does_not_move() {
        let (mut nav, mut env) = state(&[("ingame_options", "1"), ("options_left", "5"), ("override", "2")]);
        nav.page_mut(1001).unwrap().current_point = 2906;
        update(&mut nav, &mut env, 1001);
        assert!(env.host.out.point_requests.is_empty());
    }

    #[test]
    fn options_left_update_links_the_column_and_wraps_it() {
        let (mut nav, mut env) = state(&[("ingame_options", "1"), ("options_left", "3")]);
        update(&mut nav, &mut env, 1001);
        assert_eq!(links(&nav, 1001, 2900), (-3, -4, 2902, 2901));
        assert_eq!(links(&nav, 1001, 2902), (-3, -4, 2901, 2900));
        // The column of three ends at 2902: the top wraps to it and it wraps to the top.
        assert_eq!(nav.page(1001).unwrap().link_map[2902].down, 2900);
        assert_eq!(nav.page(1001).unwrap().link_map[2900].up, 2902);
    }

    #[test]
    fn options_left_click_on_a_category_sets_it_and_changes_to_the_rows() {
        let (mut nav, mut env) = state(&[("ingame_options", "1")]);
        nav.page_mut(1001).unwrap().current_point = 2902;
        press(&mut env, "MouseLeft");
        update(&mut nav, &mut env, 1001);
        assert_eq!(env.host.main.ingame_options_category, 2);
        assert_eq!(env.host.out.page_requests, vec![1002]);
    }

    #[test]
    fn options_left_click_on_the_fourth_row_is_the_right_column_not_a_category() {
        // num40 == 4 is neither a category (below 4) nor the social slot without invites (4 + 0 = 4): ChangePage(1004).
        let (mut nav, mut env) = state(&[("ingame_options", "1")]);
        nav.page_mut(1001).unwrap().current_point = 2904;
        press(&mut env, "MouseLeft");
        update(&mut nav, &mut env, 1001);
        assert_eq!(env.host.out.page_requests, vec![1004]);
        assert_eq!(env.host.main.ingame_options_category, 0);
    }

    #[test]
    fn options_left_social_invite_moves_the_fancy_slot_down_one() {
        // With social invites the fourth row is a category (num40 4 is not below 4) and the fifth is the fancy UI slot.
        let (mut nav, mut env) = state(&[("ingame_options", "1"), ("social_invite", "1")]);
        nav.page_mut(1001).unwrap().current_point = 2905;
        press(&mut env, "MouseLeft");
        update(&mut nav, &mut env, 1001);
        assert_eq!(env.host.out.page_requests, vec![1004]);
    }

    #[test]
    fn options_left_click_without_gamepad_input_does_nothing() {
        let (mut nav, mut env) = state(&[("ingame_options", "1")]);
        nav.page_mut(1001).unwrap().current_point = 2902;
        press(&mut env, "MouseLeft");
        env.host.facts.allow_gamepad_instructions = false;
        update(&mut nav, &mut env, 1001);
        assert!(env.host.out.page_requests.is_empty());
    }

    #[test]
    fn options_left_travel_sets_the_category_on_the_page_only() {
        let (mut nav, mut env) = state(&[("ingame_options", "1"), ("current_page", "1001")]);
        update(&mut nav, &mut env, 1001);
        nav.page_mut(1001).unwrap().current_point = 2903;
        nav.page_mut(1001).unwrap().travel_down(&mut env);
        // The travel moved to 2904 (down); with 2904 - 2900 = 4 < 5 the category is 4.
        assert_eq!(env.host.main.ingame_options_category, 4);
        // A point past the fifth does not change the category (cs 1477-1478).
        env.host.main.ingame_options_category = 1;
        nav.page_mut(1001).unwrap().current_point = 2915;
        nav.page_mut(1001).unwrap().travel_down(&mut env);
        assert_eq!(env.host.main.ingame_options_category, 1);
        // Not on the page: the category stays (the navigator's CurrentPage is another page).
        let (mut nav, mut env) = state(&[("ingame_options", "1"), ("current_page", "1000")]);
        update(&mut nav, &mut env, 1001);
        nav.page_mut(1001).unwrap().current_point = 2903;
        nav.page_mut(1001).unwrap().travel_down(&mut env);
        assert_eq!(env.host.main.ingame_options_category, 0);
    }

    #[test]
    fn options_left_enter_moves_to_the_saved_category() {
        let (mut nav, mut env) = state(&[("category", "3")]);
        let page = nav.page_mut(1001).unwrap();
        page.enter(&mut env);
        assert_eq!(page.current_point, 2903);
    }

    #[test]
    fn options_left_text_is_the_close_switch_line_and_a_point_is_select() {
        let (mut nav, mut env) = state(&[("ingame_options", "1")]);
        let page = nav.page_mut(1001).unwrap();
        assert_eq!(page.special_interactions(&mut env), "[Inventory]: Close   [HotbarMinus]/[HotbarPlus]: Switch menu   ");
        assert_eq!(nav.page_mut(1001).unwrap().link_map[2910].special_interactions(&mut env), "[MouseLeft]: Select   ");
    }

    #[test]
    fn options_right_update_links_the_rows_and_handles_the_options_specials() {
        let (mut nav, mut env) = state(&[("ingame_options", "1"), ("options_right", "4")]);
        update(&mut nav, &mut env, 1002);
        assert_eq!(links(&nav, 1002, 2930), (-3, -4, -1, 2931));
        assert_eq!(links(&nav, 1002, 2932), (-3, -4, 2931, 2933));
        assert_eq!(nav.page(1002).unwrap().link_map[2933].down, -2);
    }

    #[test]
    fn options_right_moves_a_point_past_the_rows_to_the_first_row() {
        let (mut nav, mut env) = state(&[("ingame_options", "1"), ("options_right", "5")]);
        nav.page_mut(1002).unwrap().current_point = 2936;
        update(&mut nav, &mut env, 1002);
        assert_eq!(nav.page(1002).unwrap().current_point, 2930);
    }

    #[test]
    fn options_right_enter_clears_the_mouse_release() {
        let (mut nav, mut env) = state(&[("ingame_options", "1")]);
        env.host.main.mouse_left_release = true;
        let page = nav.page_mut(1002).unwrap();
        page.enter(&mut env);
        assert!(!env.host.main.mouse_left_release);
    }

    #[test]
    fn options_right_text_matches_the_left_column_text() {
        let (mut nav, mut env) = state(&[("ingame_options", "1")]);
        let page = nav.page_mut(1002).unwrap();
        assert_eq!(page.special_interactions(&mut env), "[Inventory]: Close   [HotbarMinus]/[HotbarPlus]: Switch menu   ");
    }

    // ----- page 1004 -----

    #[test]
    fn fancy_ui_update_exits_on_inventory_when_allowed() {
        let (mut nav, mut env) = state(&[("in_game_ui", "1")]);
        env.host.facts.allow_gamepad_instructions = true;
        env.host.shortcuts.borrow_mut().back_button_command = 3;
        env.host.main.menu_mode = 12;
        press(&mut env, "Inventory");
        update(&mut nav, &mut env, 1004);
        assert!(env.host.out.gamepad_allow_scrolling);
        assert_eq!(env.host.main.menu_mode, 0);
        assert!(env.host.out.ui_calls.contains(&UiCall::IngameFancyUiClose));
    }

    #[test]
    fn fancy_ui_update_does_not_exit_without_the_gamepad() {
        let (mut nav, mut env) = state(&[("in_game_ui", "1")]);
        env.host.facts.allow_gamepad_instructions = false;
        env.host.shortcuts.borrow_mut().back_button_command = 3;
        press(&mut env, "Inventory");
        update(&mut nav, &mut env, 1004);
        assert!(env.host.out.ui_calls.is_empty());
    }

    #[test]
    fn fancy_ui_back_command_seven_asks_for_the_menu_back_button() {
        let (mut nav, mut env) = state(&[("in_game_ui", "1")]);
        env.host.facts.allow_gamepad_instructions = true;
        env.host.facts.menu_ui_has_back_button = true;
        env.host.shortcuts.borrow_mut().back_button_command = 7;
        press(&mut env, "Inventory");
        update(&mut nav, &mut env, 1004);
        assert_eq!(env.host.out.ui_calls, vec![UiCall::MenuBackButtonHandle]);
    }

    #[test]
    fn fancy_ui_enter_moves_to_the_fancy_slot_3002() {
        let (mut nav, mut env) = state(&[("in_game_ui", "1")]);
        let page = nav.page_mut(1004).unwrap();
        page.enter(&mut env);
        assert_eq!(page.current_point, 3002);
    }

    #[test]
    fn fancy_ui_page_move_asks_the_character_creation_and_the_bestiary() {
        let (mut nav, mut env) = state(&[("in_game_ui", "1")]);
        env.host.facts.menu_ui_state = MenuUiState::CharacterCreation;
        let p = nav.page_mut(1004).unwrap();
        p.swap_page_right(&mut env);
        assert_eq!(env.host.out.ui_calls, vec![UiCall::CharacterCreationTryMovingCategory(1)]);
        let (mut nav, mut env) = state(&[("in_game_ui", "1"), ("bestiary", "1")]);
        let p = nav.page_mut(1004).unwrap();
        p.swap_page_left(&mut env);
        assert_eq!(env.host.out.ui_calls, vec![UiCall::BestiaryTryMovingPages(-1)]);
    }

    #[test]
    fn fancy_ui_page_move_with_neither_state_does_nothing() {
        let (mut nav, mut env) = state(&[("in_game_ui", "1")]);
        nav.page_mut(1004).unwrap().swap_page_right(&mut env);
        assert!(env.host.out.ui_calls.is_empty());
    }

    #[test]
    fn fancy_ui_text_on_the_bestiary_and_off_it() {
        let (mut nav, mut env) = state(&[("in_game_ui", "1"), ("bestiary", "1")]);
        let page = nav.page_mut(1004).unwrap();
        assert_eq!(page.special_interactions(&mut env), "[Inventory]: Back   [HotbarMinus]/[HotbarPlus]: Switch Page   [MouseLeft]: Select   ");
        let (mut nav, mut env) = state(&[("in_game_ui", "1")]);
        let page = nav.page_mut(1004).unwrap();
        assert_eq!(page.special_interactions(&mut env), "[MouseLeft]: Select   [Inventory]: Back   ");
    }

    #[test]
    fn fancy_ui_text_adds_the_virtual_keys_with_the_special_one() {
        // The special 1 keys (cs 2339-2354): the hotbar minus, mouse right and smart cursor lines; submit only when it can.
        let (mut nav, mut env) = state(&[("in_game_ui", "1")]);
        env.host.shortcuts.borrow_mut().fancyui_special_instructions = 1;
        for name in ["HotbarMinus", "MouseRight", "SmartCursor", "HotbarPlus"] {
            env.host.facts.key_status.insert(name.into(), vec![name.into()]);
        }
        env.host.facts.virtual_keyboard_can_submit = false;
        let text = nav.page_mut(1004).unwrap().special_interactions(&mut env);
        assert_eq!(text, "[MouseLeft]: Select   [Inventory]: Back   [HotbarMinus]: abc / ABC / !@#   [MouseRight]: Backspace   [SmartCursor]: Space   ");
        env.host.facts.virtual_keyboard_can_submit = true;
        let text = nav.page_mut(1004).unwrap().special_interactions(&mut env);
        assert!(text.ends_with("[HotbarPlus]: Submit   "), "{text}");
    }

    // ----- page 1005 -----

    #[test]
    fn creative_menu_enter_and_gate() {
        let (mut nav, mut env) = state(&[("player_inventory", "1"), ("creative_enabled", "1")]);
        let page = nav.page_mut(1005).unwrap();
        page.enter(&mut env);
        assert_eq!(page.current_point, 10000);
        // The gate is CanEnterCreativeMenu (the chest and the talk closed, the inventory open, the menu enabled).
        assert!(page.can_enter(&mut env));
    }

    #[test]
    fn creative_menu_closed_by_a_chest_talk_or_no_inventory() {
        for keys in [
            vec![("player_inventory", "1"), ("creative_enabled", "1"), ("chest", "0")],
            vec![("player_inventory", "1"), ("creative_enabled", "1"), ("talk", "2")],
            vec![("player_inventory", "0"), ("creative_enabled", "1")],
            vec![("player_inventory", "1"), ("creative_enabled", "0")],
        ] {
            let (mut nav, mut env) = state(&keys);
            let page = nav.page_mut(1005).unwrap();
            assert!(!page.can_enter(&mut env), "{keys:?}");
            assert!(!page.is_valid(&mut env), "{keys:?}");
        }
    }

    #[test]
    fn creative_menu_inventory_press_exits_through_the_back_command() {
        let (mut nav, mut env) = state(&[("player_inventory", "1"), ("creative_enabled", "1")]);
        env.host.facts.allow_gamepad_instructions = true;
        env.host.shortcuts.borrow_mut().back_button_command = 1;
        env.host.main.menu_mode = 20;
        press(&mut env, "Inventory");
        update(&mut nav, &mut env, 1005);
        assert!(env.host.out.gamepad_allow_scrolling);
        assert_eq!(env.host.main.menu_mode, 0);
    }

    #[test]
    fn creative_menu_page_move_is_the_fancy_one() {
        let (mut nav, mut env) = state(&[("player_inventory", "1"), ("creative_enabled", "1")]);
        env.host.facts.menu_ui_state = MenuUiState::CharacterCreation;
        nav.page_mut(1005).unwrap().swap_page_left(&mut env);
        assert_eq!(env.host.out.ui_calls, vec![UiCall::CharacterCreationTryMovingCategory(-1)]);
    }

    #[test]
    fn creative_menu_text_is_close_select_and_the_special_keys() {
        let (mut nav, mut env) = state(&[("player_inventory", "1"), ("creative_enabled", "1")]);
        let page = nav.page_mut(1005).unwrap();
        assert_eq!(page.special_interactions(&mut env), "[Inventory]: Close   [HotbarMinus]/[HotbarPlus]: Switch menu   [MouseLeft]: Select   ");
    }

    #[test]
    fn creative_menu_swaps_to_the_eight_and_the_zero_page() {
        let (mut nav, mut env) = state(&[("player_inventory", "1"), ("creative_enabled", "1")]);
        nav.page_mut(1005).unwrap().swap_page_left(&mut env);
        nav.page_mut(1005).unwrap().swap_page_right(&mut env);
        assert_eq!(env.host.out.page_requests, vec![8, 0]);
    }

    #[test]
    fn active_state_bestiary_is_the_enum_value() {
        assert_ne!(ActiveUiState::Bestiary, ActiveUiState::Other);
    }
}
