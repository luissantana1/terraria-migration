//! The main menu's flow modes, part 2 (plan 70, 8g1b): the branches of the `DrawMenu` chain for the modes -1 (in `menu.rs`),
//! 1212, 1213, 31, 14 (and the `netMode == 1` connecting case), 882, 30, 15, 200 and 201 (`Main.cs` 49559-49990).
//!
//! Each branch sets the item arrays of the shared tail (`MenuItems`, 8g1i draws them) and routes the mode. Every mode change,
//! sound, network action, world file action, settings save and password write is an out event ([`MenuEvent`]). The
//! click values are `selectedMenu` (the state) and the back button (`flag5`, [`FrameCtx::back`]), consumed as vanilla does.
//!
//! Vanilla differences (listed in the plan 70 status):
//! - The gamepad virtual keyboard (`ShowGamepadHints` in modes 31 and 30, `UIVirtualKeyboard`) is DROPPED (decision 127):
//!   the text box takes the OS keyboard, so the keyboard's branch (and its `menuMode = 888`) is not run.
//! - Mode 889 (the Steam lobby options, `SocialAPI.Network` only) is OUT (user decision 2026-12-16): 1.0 has no social network,
//!   so the menu never enters it (`ExitServerPasswordMenu` always sends 6) and there is no 889 draw or handler (a stray 889 is
//!   `unhandled_mode`, like any value no branch reads). The `SocialAPI.Network` checks (`CancelJoin` in 882, the 889 choice in
//!   30) are dropped with it.
//!
//! Not in this part: the modes of 8g1c-8g1h (10, 100, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 16, 17, 19 ... the rest of the
//! chain), which return `false` from [`run_flow_modes`] so the frame reports them as unhandled.

use crate::menu::{mode, FrameCtx, MenuEvent};

/// The language names of the language lists (`Language.GetTextValue("Language.English")` ... index 1 to 12, in vanilla's
/// order).
const LANGUAGE_KEYS: [&str; 12] = [
    "Language.English",
    "Language.German",
    "Language.Italian",
    "Language.French",
    "Language.Spanish",
    "Language.Russian",
    "Language.Chinese",
    "Language.Portuguese",
    "Language.Polish",
    "Language.Japanese",
    "Language.Korean",
    "Language.ChineseTraditional",
];

/// Runs the flow branch of the current `menuMode`. Returns `false` when the mode belongs to a later part (8g1c-8g1h) or is
/// not built (889), so the chain does nothing here.
pub(crate) fn run_flow_modes(ctx: &mut FrameCtx) -> bool {
    let m = ctx.state.menu_mode;
    if m == mode::LANGUAGE_FIRST_RUN {
        language_first_run(ctx);
    } else if m == mode::LANGUAGE_OPTIONS {
        language_options(ctx);
    } else if m == mode::PASSWORD_REQUEST {
        password_request(ctx);
    } else if (ctx.net_mode == 1 && m != mode::MENU_UI_STATE) || m == mode::CONNECTING {
        connecting(ctx);
    } else if m == mode::JOIN_WAIT {
        join_wait(ctx);
    } else if m == mode::PASSWORD_HOST {
        password_host(ctx);
    } else if m == mode::CONNECTION_LOST {
        connection_lost(ctx);
    } else if m == mode::WORLD_BACKUP_PROMPT {
        world_backup_prompt(ctx);
    } else if m == mode::WORLD_LOAD_FAILED {
        world_load_failed(ctx);
    } else if crate::menu_modes_c::run(ctx) {
    } else if crate::menu_modes_d::run(ctx) {
    } else if crate::menu_modes_e::run(ctx) {
    } else if crate::menu_modes_f::run(ctx) {
    } else if crate::menu_modes_g::run(ctx) {
    } else if crate::menu_modes_h::run(ctx) {
    } else {
        return false;
    }
    true
}

/// `Main.cs` 49568-49616: the first-run language list (1212). A click on a language (`selectedMenu >= 1`) sets it and returns
/// to the main menu.
fn language_first_run(ctx: &mut FrameCtx) {
    let title = ctx.menu(102);
    ctx.item(0).text = Some(title);
    ctx.items.y_start = 200;
    ctx.items.spacing = 30;
    ctx.item(0).y_offset = -20;
    ctx.item(0).active = true;
    for (i, key) in LANGUAGE_KEYS.iter().enumerate() {
        let name = ctx.lang(key);
        ctx.item(i + 1).text = Some(name);
    }
    ctx.items.count = 13;
    for j in 0..13 {
        ctx.item(j).scale = 0.65;
    }
    ctx.item(0).scale = 1.0;

    let sel = ctx.state.selected_menu;
    if sel >= 1 {
        ctx.state.change_the_title = true;
        ctx.events.push(MenuEvent::SetLanguage(sel));
        ctx.set_mode(mode::MAIN);
        ctx.sound(10);
        ctx.events.push(MenuEvent::SaveSettings);
    }
}

/// `Main.cs` 49617-49668: the language list from the options (1213). Its last row is Back (index 13), which goes to mode 11.
/// A language click changes the language and stays on the list.
fn language_options(ctx: &mut FrameCtx) {
    let title = ctx.menu(102);
    ctx.item(0).text = Some(title);
    ctx.item(0).active = true;
    for (i, key) in LANGUAGE_KEYS.iter().enumerate() {
        let name = ctx.lang(key);
        ctx.item(i + 1).text = Some(name);
    }
    let back_row = 13usize;
    let back = ctx.menu(5);
    ctx.item(back_row).text = Some(back);
    ctx.items.count = 14;

    let sel = ctx.state.selected_menu;
    if hit(ctx, back_row as i32) {
        ctx.set_mode(mode::LANGUAGE_BACK);
        ctx.sound(11);
    } else if sel >= 1 {
        ctx.state.change_the_title = true;
        ctx.events.push(MenuEvent::SetLanguage(sel));
        ctx.sound(12);
        ctx.events.push(MenuEvent::SaveSettings);
    }

    ctx.items.spacing = 26;
    ctx.items.y_start = 200;
    ctx.item(0).y_offset = -20;
    ctx.item(back_row).y_offset = 9;
    for k in 0..14 {
        ctx.item(k).scale = 0.65;
    }
    ctx.item(0).scale = 0.85;
    ctx.item(back_row).scale = 0.8;
}

/// The row test of a branch: `(selectedMenu == row) | flag5`. The branch consumes the back button (`flag5 = false`) whenever it
/// is taken, by the row or by the back button, so the hand-off after the chain sees it cleared.
pub(crate) fn hit(ctx: &mut FrameCtx, row: i32) -> bool {
    let by_row = ctx.state.selected_menu == row;
    if by_row || ctx.back {
        ctx.back = false;
        true
    } else {
        false
    }
}

/// The server password boxes (`Main.cs` 49669-49723 for mode 31 and 49900-49940 for mode 30): the text box with the caret
/// blink, the password (or its stars), and the two rows. `title` is the menu string of row 0.
fn password_block(ctx: &mut FrameCtx, title_index: usize) {
    ctx.events.push(MenuEvent::EnableTextEntry);
    let old = ctx.input.server_password.clone();
    let new = ctx.input.password_text.clone();
    if old != new {
        ctx.events.push(MenuEvent::SetServerPassword(new.clone()));
        ctx.sound(12);
    }

    let title = ctx.menu(title_index);
    ctx.item(0).text = Some(title);

    ctx.state.text_blinker_count += 1;
    if ctx.state.text_blinker_count >= 20 {
        ctx.state.text_blinker_state = if ctx.state.text_blinker_state == 0 { 1 } else { 0 };
        ctx.state.text_blinker_count = 0;
    }

    // array9[1] = Netplay.ServerPassword; with HidePassword the stars, one per UTF-16 unit (C# string Length).
    let mut field = if ctx.input.hide_password {
        "*".repeat(new.encode_utf16().count())
    } else {
        new.clone()
    };
    if ctx.state.text_blinker_state == 1 {
        field.push('|');
        ctx.item(1).x_offset = 1;
    } else {
        field.push(' ');
    }
    ctx.item(1).text = Some(field);

    ctx.item(0).active = true;
    ctx.item(1).active = true;
    ctx.item(1).y_offset = -20;
    ctx.item(2).y_offset = 20;
    let cancel = ctx.menu(4);
    ctx.item(2).text = Some(cancel);
    let back = ctx.menu(5);
    ctx.item(3).text = Some(back);
    ctx.items.count = 4;
}

/// `Main.cs` 49669-49738: the server password request for a join (31). Row 2 submits (the reply to the server), row 3 cancels.
fn password_request(ctx: &mut FrameCtx) {
    password_block(ctx, 3);
    let sel = ctx.state.selected_menu;
    if hit(ctx, 3) {
        canceled_giving_server_password(ctx);
    } else if sel == 2 || ctx.input.input_text_enter {
        submit_server_password_from_request(ctx);
    }
}

/// `Main.cs` 49745-49800 region for mode 30: the server password for hosting. Row 2 hosts, row 3 leaves. The auto pass (set
/// by a host that reached the box with `autoPass`) starts the host without a click.
fn password_host(ctx: &mut FrameCtx) {
    password_block(ctx, 7);
    let sel = ctx.state.selected_menu;
    if hit(ctx, 3) {
        exit_server_password_menu(ctx);
    } else if sel == 2 || ctx.input.input_text_enter || ctx.state.auto_pass {
        host_and_play(ctx);
    }
}

/// `OnSubmitServerPasswordFromRequest()` (`Main.cs` 53046): the password reply to the server and the connecting screen.
fn submit_server_password_from_request(ctx: &mut FrameCtx) {
    ctx.events.push(MenuEvent::SendPasswordToServer);
    ctx.set_mode(mode::CONNECTING);
}

/// `CanceledGivingServerPassword()` (`Main.cs` 53052): back to the main menu, disconnect, the password cleared.
fn canceled_giving_server_password(ctx: &mut FrameCtx) {
    ctx.sound(11);
    ctx.set_mode(mode::MAIN);
    ctx.events.push(MenuEvent::DisconnectNetplay);
    ctx.events.push(MenuEvent::SetServerPassword(String::new()));
}

/// `ExitServerPasswordMenu()` (`Main.cs` 53123): the multiplayer screen (6); the social lobby branch (889) is OUT (1.0 has no
/// `SocialAPI.Network`, user decision 2026-12-16). The password is cleared.
fn exit_server_password_menu(ctx: &mut FrameCtx) {
    ctx.set_mode(mode::MULTIPLAYER);
    ctx.events.push(MenuEvent::SetServerPassword(String::new()));
}

/// `HostAndPlay()` (`Main.cs` 53074-53122): the host starts the local server (the process, its arguments and the token are
/// the host's, the [`MenuEvent::HostAndPlay`] event), the status line, the auto pass, and mode 10.
fn host_and_play(ctx: &mut FrameCtx) {
    ctx.events.push(MenuEvent::HostAndPlay);
    ctx.state.status_text = ctx.menu(8);
    ctx.state.auto_pass = true;
    ctx.set_mode(mode::CONNECT);
}

/// The connecting screen (14), and the `netMode == 1` case that the chain sends here (`Main.cs` 49656-49707 region): the
/// status text (its line count moves the rows), the tips, Cancel (row 1). A local server that exited with an error sets the
/// status to the start-failure text.
fn connecting(ctx: &mut FrameCtx) {
    ctx.items.count = 2;
    let status = ctx.state.status_text.clone();
    ctx.item(0).text = Some(status.clone());
    ctx.item(0).active = true;
    ctx.items.y_start = 300;
    // statusText.Split('\n').Length - 1 is the number of line breaks.
    let lines = status.matches('\n').count() as i32;
    ctx.item(0).scale = 1.0 - lines as f32 * 0.04;
    ctx.item(0).y_offset = lines * -18;
    ctx.item(1).y_offset = lines * 28;
    let cancel = ctx.menu(6);
    ctx.item(1).text = Some(cancel);
    ctx.events.push(MenuEvent::GameTipsUpdate);
    ctx.draws.push(crate::menu::MenuDraw::Hook(crate::menu::MenuHook::GameTipsDraw));

    if hit(ctx, 1) {
        ctx.events.push(MenuEvent::AbortNetplayConnection);
        ctx.sound(11);
        ctx.set_mode(mode::MAIN);
        ctx.set_net_mode(0);
        if ctx.local_server_running {
            ctx.events.push(MenuEvent::StopLocalServer);
            ctx.local_server_running = false;
        }
    } else if ctx.input.is_host_and_play && ctx.local_server_running && ctx.input.local_server_exited {
        let failed = ctx.lang("Error.ServerStartFailed");
        ctx.state.status_text = failed;
    }
}

/// `Main.cs` 49720-49750 region for mode 882: the join wait. Row 1 cancels (and the social cancel when the network exists).
fn join_wait(ctx: &mut FrameCtx) {
    ctx.items.count = 2;
    ctx.item(0).active = true;
    ctx.items.y_start = 300;
    let status = ctx.state.status_text.clone();
    ctx.item(0).text = Some(status);
    let cancel = ctx.menu(6);
    ctx.item(1).text = Some(cancel);

    if hit(ctx, 1) {
        ctx.sound(11);
        ctx.set_mode(mode::MAIN);
        ctx.set_net_mode(0);
    }
}

/// `Main.cs` 49841-49870 region for mode 15: the connection lost screen. Row 1 returns to the main menu and disconnects.
fn connection_lost(ctx: &mut FrameCtx) {
    ctx.items.count = 2;
    let status = ctx.state.status_text.clone();
    ctx.item(0).text = Some(status);
    ctx.item(0).active = true;
    ctx.items.y_start = 80;
    ctx.items.spacing = 400;
    let back = ctx.menu(5);
    ctx.item(1).text = Some(back);

    if hit(ctx, 1) {
        ctx.events.push(MenuEvent::DisconnectNetplay);
        ctx.sound(11);
        ctx.set_mode(mode::MAIN);
        ctx.set_net_mode(0);
    }
}

/// `Main.cs` 49944-49990 region for mode 200: the world backup prompt. Row 1 restores the `.bak` world and plays it (mode 10),
/// row 2 cancels. Without a backup, row 1 cancels too.
fn world_backup_prompt(ctx: &mut FrameCtx) {
    ctx.items.count = 3;
    let title = ctx.menu(9);
    ctx.item(0).text = Some(title);
    ctx.item(0).active = true;
    ctx.items.y_start -= 30;
    ctx.item(1).y_offset = 70;
    ctx.item(2).y_offset = 50;
    let restore = ctx.menu(10);
    ctx.item(1).text = Some(restore);
    let cancel = ctx.menu(6);
    ctx.item(2).text = Some(cancel);

    if ctx.state.selected_menu == 1 {
        if ctx.input.world_backup_exists {
            ctx.events.push(MenuEvent::RestoreWorldBackup);
            ctx.sound(10);
            ctx.events.push(MenuEvent::PlayWorld);
            ctx.set_mode(mode::CONNECT);
        } else {
            ctx.sound(11);
            ctx.set_mode(mode::MAIN);
            ctx.set_net_mode(0);
        }
    }
    if hit(ctx, 2) {
        ctx.sound(11);
        ctx.set_mode(mode::MAIN);
        ctx.set_net_mode(0);
    }
}

/// `Main.cs` 49971-49990 region for mode 201: the world load failed prompt. Row 2 returns to the main menu.
fn world_load_failed(ctx: &mut FrameCtx) {
    ctx.items.count = 3;
    let title = ctx.menu(9);
    ctx.item(0).text = Some(title);
    ctx.item(0).active = true;
    ctx.item(1).active = true;
    ctx.items.y_start -= 30;
    ctx.item(1).y_offset = -30;
    ctx.item(2).y_offset = 50;
    let load = ctx.menu(11);
    ctx.item(1).text = Some(load);
    let back = ctx.menu(5);
    ctx.item(2).text = Some(back);

    if hit(ctx, 2) {
        ctx.sound(11);
        ctx.set_mode(mode::MAIN);
        ctx.set_net_mode(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::tests::{input, text};
    use crate::menu::{menu_frame, MenuEvent, MenuFrame, MenuInput, MenuState, MAX_MENU_ITEMS};

    fn run(state: &mut MenuState, mut i: MenuInput, mode_value: i32, selected: i32, back: bool) -> MenuFrame {
        state.menu_mode = mode_value;
        state.selected_menu = selected;
        i.back_button_in_use = back;
        menu_frame(state, &i, &mut crate::menu::tests::TestRng::default())
    }

    fn has(f: &MenuFrame, e: &MenuEvent) -> bool {
        f.events.contains(e)
    }

    #[test]
    fn language_first_run_lists_thirteen_rows_and_sets_the_language() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::LANGUAGE_FIRST_RUN, 3, false);
        assert_eq!(f.chain_count, 13);
        assert_eq!(f.items.y_start, 200);
        assert_eq!(f.items.spacing, 30);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Language"));
        assert_eq!(f.items.items[1].text.as_deref(), Some("English"));
        assert_eq!(f.items.items[12].text.as_deref(), Some("Chinese (Traditional)"));
        assert_eq!(f.items.items[0].y_offset, -20);
        assert!(f.items.items[0].active);
        assert_eq!(f.items.items[0].scale, 1.0);
        assert_eq!(f.items.items[5].scale, 0.65);
        assert!(has(&f, &MenuEvent::SetLanguage(3)));
        assert!(has(&f, &MenuEvent::PlaySound(10)));
        assert!(has(&f, &MenuEvent::SaveSettings));
        assert_eq!(s.menu_mode, mode::MAIN);
        assert!(s.change_the_title);
        assert!(f.missing_text.is_empty());
    }

    #[test]
    fn language_options_back_row_goes_to_mode_11_and_click_stays() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::LANGUAGE_OPTIONS, 13, false);
        assert_eq!(s.menu_mode, mode::LANGUAGE_BACK);
        assert!(has(&f, &MenuEvent::PlaySound(11)));
        assert_eq!(f.chain_count, 14);
        assert_eq!(f.items.items[13].text.as_deref(), Some("Back"));

        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::LANGUAGE_OPTIONS, 2, false);
        assert_eq!(s.menu_mode, mode::LANGUAGE_OPTIONS, "a language click keeps the list open");
        assert!(has(&f, &MenuEvent::SetLanguage(2)));
        assert!(has(&f, &MenuEvent::PlaySound(12)));
        assert_eq!(f.items.spacing, 26);
    }

    #[test]
    fn back_button_consumes_the_row_in_the_list() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::LANGUAGE_OPTIONS, -1, true);
        assert_eq!(s.menu_mode, mode::LANGUAGE_BACK, "flag5 acts as the Back row");
        assert!(has(&f, &MenuEvent::PlaySound(11)));
    }

    #[test]
    fn password_request_types_and_hides_and_submits() {
        let mut s = MenuState::default();
        let mut i = input();
        i.server_password = "abc".into();
        i.password_text = "abcd".into();
        i.hide_password = true;
        let f = run(&mut s, i, mode::PASSWORD_REQUEST, -1, false);
        assert!(has(&f, &MenuEvent::EnableTextEntry));
        assert!(has(&f, &MenuEvent::SetServerPassword("abcd".into())));
        assert!(has(&f, &MenuEvent::PlaySound(12)));
        // The field shows four stars and the caret (blinker count 1, state 0: a space).
        assert_eq!(f.items.items[1].text.as_deref(), Some("**** "));
        assert_eq!(f.items.count, 4);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Server Password:"));
    }

    #[test]
    fn password_request_row_two_sends_and_moves_to_connecting() {
        let mut s = MenuState::default();
        let mut i = input();
        i.password_text = String::new();
        let f = run(&mut s, i, mode::PASSWORD_REQUEST, 2, false);
        assert!(has(&f, &MenuEvent::SendPasswordToServer));
        assert_eq!(s.menu_mode, mode::CONNECTING);
    }

    #[test]
    fn password_request_cancel_disconnects_and_clears() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::PASSWORD_REQUEST, 3, false);
        assert_eq!(s.menu_mode, mode::MAIN);
        assert!(has(&f, &MenuEvent::DisconnectNetplay));
        assert!(has(&f, &MenuEvent::SetServerPassword(String::new())));
    }

    #[test]
    fn password_request_blinker_toggles_every_twenty_frames() {
        let mut s = MenuState::default();
        for _ in 0..20 {
            run(&mut s, input(), mode::PASSWORD_REQUEST, -1, false);
        }
        assert_eq!(s.text_blinker_state, 1);
        assert_eq!(s.text_blinker_count, 0);
    }

    #[test]
    fn host_password_row_two_hosts_and_row_three_leaves() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::PASSWORD_HOST, 2, false);
        assert!(has(&f, &MenuEvent::HostAndPlay));
        assert_eq!(s.menu_mode, mode::CONNECT);
        assert!(s.auto_pass);
        assert_eq!(s.status_text, "Starting server");

        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::PASSWORD_HOST, 3, false);
        assert_eq!(s.menu_mode, mode::MULTIPLAYER, "no social network: 6");
        assert!(has(&f, &MenuEvent::SetServerPassword(String::new())));
        assert_eq!(f.items.items[0].text.as_deref(), Some("Host Password"));
    }

    #[test]
    fn host_password_auto_pass_starts_without_a_click() {
        let mut s = MenuState { auto_pass: true, ..MenuState::default() };
        let f = run(&mut s, input(), mode::PASSWORD_HOST, -1, false);
        assert!(has(&f, &MenuEvent::HostAndPlay));
    }

    #[test]
    fn connecting_counts_line_breaks_for_the_rows() {
        let mut s = MenuState { status_text: "Line one\nLine two\nLine three".into(), ..MenuState::default() };
        let f = run(&mut s, input(), mode::CONNECTING, -1, false);
        assert_eq!(f.items.count, 2);
        assert_eq!(f.items.items[0].y_offset, -36);
        assert_eq!(f.items.items[1].y_offset, 56);
        assert!((f.items.items[0].scale - (1.0 - 2.0 * 0.04)).abs() < 1e-6);
        assert_eq!(f.items.y_start, 300);
        assert!(has(&f, &MenuEvent::GameTipsUpdate));
    }

    #[test]
    fn connecting_cancel_aborts_and_stops_the_local_server() {
        let mut s = MenuState::default();
        let mut i = input();
        i.local_server_running = true;
        let f = run(&mut s, i, mode::CONNECTING, 1, false);
        assert!(has(&f, &MenuEvent::AbortNetplayConnection));
        assert!(has(&f, &MenuEvent::StopLocalServer));
        assert!(has(&f, &MenuEvent::SetNetMode(0)));
        assert_eq!(s.menu_mode, mode::MAIN);
    }

    #[test]
    fn connecting_with_a_failed_local_server_sets_the_error_text() {
        let mut s = MenuState { status_text: "Starting".into(), ..MenuState::default() };
        let mut i = input();
        i.is_host_and_play = true;
        i.local_server_running = true;
        i.local_server_exited = true;
        let _ = run(&mut s, i, mode::CONNECTING, -1, false);
        assert_eq!(s.status_text, "The server failed to start.");
    }

    #[test]
    fn netmode_client_routes_to_connecting_except_in_888() {
        let mut s = MenuState::default();
        let mut i = input();
        i.net_mode = 1;
        let f = run(&mut s, i.clone(), 10, -1, false);
        assert_eq!(f.unhandled_mode, None, "netMode 1 on mode 10 is the connecting screen");
        assert!(has(&f, &MenuEvent::GameTipsUpdate));
    }

    #[test]
    fn join_wait_cancel_goes_to_main() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::JOIN_WAIT, 1, false);
        assert_eq!(s.menu_mode, mode::MAIN);
        assert!(has(&f, &MenuEvent::PlaySound(11)));
        assert!(has(&f, &MenuEvent::SetNetMode(0)));
    }

    #[test]
    fn connection_lost_row_one_disconnects() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::CONNECTION_LOST, 1, false);
        assert_eq!(f.items.y_start, 80);
        assert_eq!(f.items.spacing, 400);
        assert!(has(&f, &MenuEvent::DisconnectNetplay));
        assert_eq!(s.menu_mode, mode::MAIN);
    }

    #[test]
    fn world_backup_restore_plays_the_world() {
        let mut s = MenuState::default();
        let mut i = input();
        i.world_backup_exists = true;
        let f = run(&mut s, i, mode::WORLD_BACKUP_PROMPT, 1, false);
        assert!(has(&f, &MenuEvent::RestoreWorldBackup));
        assert!(has(&f, &MenuEvent::PlayWorld));
        assert_eq!(s.menu_mode, mode::CONNECT);
        assert_eq!(f.items.y_start, 220, "num2 -= 30 from the default 250");
        assert_eq!(f.items.items[1].y_offset, 70);
    }

    #[test]
    fn world_backup_without_a_backup_cancels() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::WORLD_BACKUP_PROMPT, 1, false);
        assert!(!has(&f, &MenuEvent::PlayWorld));
        assert_eq!(s.menu_mode, mode::MAIN);
    }

    #[test]
    fn world_load_failed_row_two_returns() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::WORLD_LOAD_FAILED, 2, false);
        assert_eq!(s.menu_mode, mode::MAIN);
        assert_eq!(f.items.items[1].y_offset, -30);
        assert_eq!(f.items.items[2].text.as_deref(), Some("Back"));
    }

    #[test]
    fn modes_889_27_and_272727_are_out_and_later_modes_are_reported_unhandled() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), 889, -1, false);
        assert_eq!(f.unhandled_mode, Some(889));
        for m in [27, 272727] {
            let mut s = MenuState::default();
            let f = run(&mut s, input(), m, -1, false);
            assert_eq!(f.unhandled_mode, Some(m), "modes 27 and 272727 are out: no draw, no handler");
            assert_eq!(f.items.count, 0);
        }
        let mut s = MenuState::default();
        // 2008 is built since 8g1g1; a value no branch reads is still reported.
        let f = run(&mut s, input(), 4242, -1, false);
        assert_eq!(f.unhandled_mode, Some(4242));
    }

    #[test]
    fn missing_strings_are_listed() {
        let mut s = MenuState::default();
        let mut i = input();
        i.text = text();
        i.text.menu.remove(&102);
        let f = run(&mut s, i, mode::LANGUAGE_FIRST_RUN, -1, false);
        assert_eq!(f.missing_text, vec!["Lang.menu[102]".to_string()]);
    }

    #[test]
    fn menu_ui_hand_off_draws_only_in_888() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::MENU_UI_STATE, -1, false);
        assert!(f.draws.contains(&crate::menu::MenuDraw::Hook(crate::menu::MenuHook::MenuUiDraw)));
        assert!(!has(&f, &MenuEvent::MenuUiSetStateNone));

        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::LANGUAGE_OPTIONS, -1, false);
        assert!(has(&f, &MenuEvent::MenuUiSetStateNone));
    }

    #[test]
    fn selection_is_cleared_after_the_frame() {
        let mut s = MenuState::default();
        let _ = run(&mut s, input(), mode::LANGUAGE_OPTIONS, 2, false);
        assert_eq!(s.selected_menu, -1);
    }

    #[test]
    fn rows_stay_within_the_menu_item_count() {
        let mut s = MenuState::default();
        let f = run(&mut s, input(), mode::LANGUAGE_FIRST_RUN, -1, false);
        assert_eq!(f.items.items.len(), MAX_MENU_ITEMS);
    }
}
