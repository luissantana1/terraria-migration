//! The main menu's modes, part 9 (plan 70, 8g1h): the multiplayer hub (12), the join by IP page (13), the join by port page (131),
//! the world size page (16), the connecting status page (1000000) and the rejection page (1000001). `Main.cs` 51792-52152, in
//! vanilla's else-if order, after `menu_modes_g`.
//!
//! The IP and port boxes are plain caller text (decision 127): the caller gives the typed text each frame ([`HInput::ip_typed`],
//! [`HInput::port_typed`]), and the box's writes are out events. The gamepad branch of 13 and 131 (`ShowGamepadHints`, the
//! virtual keyboard) is NOT ported (decision 127). The social branch of the hub (row 1 when `SocialAPI.Network` exists, which
//! never happens in 1.0, decision 130) is HIDDEN.

use crate::menu::{mode, FrameCtx, MenuEvent};
use crate::menu_flow::hit;

/// One recent server of the join pages (`recentWorld[i]`, `recentIP[i]`, `recentPort[i]`, `i` < 7). An empty `name` is an
/// empty row (vanilla's `null` or `""`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentServer {
    pub name: String,
    pub ip: String,
    pub port: i32,
}

/// The rejection the connection got (`RejectionMenuInfo`): the text to show and whether an exit action runs (the host runs it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rejection {
    pub text: String,
    pub has_exit_action: bool,
}

/// The caller inputs of this part's pages (decision 128).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HInput {
    /// `getIP` as the host holds it, and the IP box's text after this frame's typing (`GetInputText(getIP)`).
    pub ip: String,
    pub ip_typed: String,
    /// `getPort` as the host holds it, and the port box's text after this frame's typing.
    pub port: String,
    pub port_typed: String,
    /// The recent servers (`recentWorld`, `recentIP` and `recentPort`, the first 7 entries are read).
    pub recent: Vec<RecentServer>,
    /// `RejectionMenuInfo`, when a connection was rejected.
    pub rejection: Option<Rejection>,
}

/// The chain's modes of this part. Returns `false` when the mode is not one of them.
pub(crate) fn run(ctx: &mut FrameCtx) -> bool {
    let m = ctx.state.menu_mode;
    if m == mode::MULTIPLAYER_HUB {
        multiplayer_hub(ctx);
    } else if m == mode::JOIN_IP {
        join_ip(ctx);
    } else if m == mode::JOIN_PORT {
        join_port(ctx);
    } else if m == mode::WORLD_SIZE {
        world_size(ctx);
    } else if m == mode::CONNECT_STATUS {
        connect_status(ctx);
    } else if m == mode::CONNECT_REJECTED {
        connect_rejected(ctx);
    } else {
        return false;
    }
    true
}

/// `menuServer = v`: the event only when the flag changes (the host sees the write).
fn set_menu_server(ctx: &mut FrameCtx, v: bool) {
    if ctx.state.menu_server != v {
        ctx.state.menu_server = v;
        ctx.events.push(MenuEvent::SetMenuServer(v));
    }
}

/// `menuMultiplayer = v`: the event only when the flag changes.
fn set_menu_multiplayer(ctx: &mut FrameCtx, v: bool) {
    if ctx.state.menu_multiplayer != v {
        ctx.state.menu_multiplayer = v;
        ctx.events.push(MenuEvent::SetMenuMultiplayer(v));
    }
}

/// `Language.GetTextValue(key, arg)`: the key's text with its `{0}` replaced.
fn lang_fmt(ctx: &mut FrameCtx, key: &str, arg: &str) -> String {
    ctx.lang(key).replace("{0}", arg)
}

/// The caret blinker of the text boxes (`textBlinkerCount` and `textBlinkerState`, 20 frames per state).
fn blink_step(ctx: &mut FrameCtx) {
    ctx.state.text_blinker_count += 1;
    if ctx.state.text_blinker_count >= 20 {
        ctx.state.text_blinker_state = if ctx.state.text_blinker_state == 0 { 1 } else { 0 };
        ctx.state.text_blinker_count = 0;
    }
}

/// C# `Convert.ToInt32(string)` and `ushort.Parse(string)` for the port text: whitespace around, an optional sign, digits.
/// `None` where C# throws (empty, not a number, out of the 32-bit range).
fn parse_int(text: &str) -> Option<i64> {
    let t = text.trim_matches(|c: char| c.is_whitespace());
    let (neg, body) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let v: i64 = body.parse().ok()?;
    let v = if neg { -v } else { v };
    if v < i32::MIN as i64 || v > i32::MAX as i64 {
        return None;
    }
    Some(v)
}

/// `Main.cs` 51792-51843: mode 12, the multiplayer hub. Row 0 opens the character select for a local game (sound 10, `LoadPlayers`),
/// row 1 the server (`menuServer`, `menuMultiplayer`), row 2 is back to the main menu (sound 11). The social join row (`OpenJoinInterface`)
/// is HIDDEN (decision 130).
fn multiplayer_hub(ctx: &mut FrameCtx) {
    set_menu_server(ctx, false);
    ctx.items.count = 3;
    let t = ctx.menu(87);
    ctx.item(0).text = Some(t);
    let t = ctx.menu(88);
    ctx.item(1).text = Some(t);
    let t = ctx.menu(5);
    ctx.item(2).text = Some(t);

    let sel = ctx.state.selected_menu;
    if sel == 0 {
        ctx.events.push(MenuEvent::LoadPlayers);
        set_menu_multiplayer(ctx, true);
        ctx.sound(10);
        ctx.events.push(MenuEvent::ClearPendingPlayerSelectCallbacks);
        ctx.set_mode(mode::CHARACTER_SELECT);
    } else if sel == 1 {
        ctx.events.push(MenuEvent::LoadPlayers);
        ctx.sound(10);
        ctx.events.push(MenuEvent::ClearPendingPlayerSelectCallbacks);
        ctx.set_mode(mode::CHARACTER_SELECT);
        set_menu_multiplayer(ctx, true);
        set_menu_server(ctx, true);
    } else if hit(ctx, 2) {
        ctx.sound(11);
        ctx.set_mode(mode::MAIN);
    }
}

/// Sets the IP text the host holds (`getIP`), as one event when it changes from `current`.
fn write_ip(ctx: &mut FrameCtx, current: &mut String, value: String) {
    if *current != value {
        *current = value.clone();
        ctx.events.push(MenuEvent::SetJoinIp(value));
    }
}

/// `Main.cs` 51844-51975: mode 13, the join by IP page (the keyboard branch; the gamepad branch is not ported, decision 127).
/// Row 0 is the title, row 1 the box (with the caret), rows 2 to 8 the recent servers (a click connects), row 9 the Connect button
/// (sound 12 on `OnSubmitServerIP`, to mode 131), row 10 back (to 1, sound 11). Enter submits as row 9 does.
fn join_ip(ctx: &mut FrameCtx) {
    let input = ctx.input;
    let h = &input.h;
    ctx.events.push(MenuEvent::EnableTextEntry);
    // The status line of the click that follows: a text asked for the first time is there a frame later.
    ctx.lang("Net.ConnectingTo");

    // getIP = GetInputText(getIP): the typed text, with the sound when it changed.
    let mut ip = h.ip.clone();
    if h.ip_typed != ip {
        ctx.sound(12);
        write_ip(ctx, &mut ip, h.ip_typed.clone());
    }

    ctx.items.count = 11;
    ctx.items.y_start = 180;
    ctx.items.spacing = 30;
    let t = ctx.menu(89);
    ctx.item(0).text = Some(t);
    ctx.item(0).active = true;

    let mut label = ip.clone();
    if ctx.state.text_blinker_state == 1 {
        label.push('|');
        ctx.item(1).x_offset = 1;
    } else {
        label.push(' ');
    }
    ctx.item(1).text = Some(label);
    ctx.item(1).active = true;
    ctx.item(1).y_offset = 19;

    ctx.item(9).y_offset = 44;
    let t = ctx.menu(4);
    ctx.item(9).text = Some(t);
    ctx.item(10).y_offset = 64;
    let t = ctx.menu(5);
    ctx.item(10).text = Some(t);

    for n in 0..7 {
        let row = n + 2;
        match h.recent.get(n) {
            Some(r) if !r.name.is_empty() => {
                ctx.item(row).text = Some(format!("{} ({}:{})", r.name, r.ip, r.port));
            }
            _ => {
                ctx.item(row).text = Some(String::new());
                ctx.item(row).active = true;
            }
        }
        ctx.item(row).scale = 0.6;
        ctx.item(row).y_offset = 40;
    }

    // A leading space clears the IP (vanilla's `getIP = ""`); the Connect button is secondary while the IP is empty.
    if ip.starts_with(' ') {
        write_ip(ctx, &mut ip, String::new());
    }
    ctx.item(9).secondary = ip.is_empty();

    let sel = ctx.state.selected_menu;
    if (2..9).contains(&sel) {
        ctx.state.auto_pass = false;
        if let Some(r) = h.recent.get((sel - 2) as usize) {
            if !r.name.is_empty() {
                write_ip(ctx, &mut ip, r.ip.clone());
                ctx.events.push(MenuEvent::StartRemoteConnection { ip: r.ip.clone(), listen_port: r.port });
                ctx.set_mode(mode::CONNECTING);
                let status = lang_fmt(ctx, "Net.ConnectingTo", &r.ip);
                ctx.state.status_text = status;
            }
        }
    }

    if hit(ctx, 10) {
        ctx.sound(11);
        ctx.set_mode(mode::CHARACTER_SELECT);
    }

    // OnSubmitServerIP(getIP) on row 9 or on enter (the secondary flag of row 2 is never set in this page, so enter always submits).
    if sel == 9 || input.input_text_enter {
        ctx.sound(12);
        ctx.set_mode(mode::JOIN_PORT);
        ctx.events.push(MenuEvent::ClearTextInput);
    }

    blink_step(ctx);
}

/// `Main.cs` 52000-52058: mode 131, the join by port page (the keyboard branch). Row 0 is the title, row 1 the box, row 2 Connect
/// (secondary while the port is not a number from 1 to 65535), row 3 back (to 1, sound 11). Enter submits when the port is valid.
fn join_port(ctx: &mut FrameCtx) {
    let input = ctx.input;
    let h = &input.h;
    ctx.events.push(MenuEvent::EnableTextEntry);

    let mut port = h.port.clone();
    if h.port_typed != port {
        ctx.sound(12);
        port = h.port_typed.clone();
        ctx.events.push(MenuEvent::SetJoinPort(port.clone()));
    }

    let t = ctx.menu(90);
    ctx.item(0).text = Some(t);
    ctx.item(2).secondary = true;
    let valid = !port.is_empty() && matches!(parse_int(&port), Some(n) if (1..=65535).contains(&n));
    if valid {
        ctx.item(2).secondary = false;
    }

    blink_step(ctx);
    let mut label = port.clone();
    if ctx.state.text_blinker_state == 1 {
        label.push('|');
        ctx.item(1).x_offset = 1;
    } else {
        label.push(' ');
    }
    ctx.item(1).text = Some(label);
    ctx.item(0).active = true;
    ctx.item(1).active = true;
    ctx.item(1).y_offset = -20;
    ctx.item(2).y_offset = 20;
    let t = ctx.menu(4);
    ctx.item(2).text = Some(t);
    let t = ctx.menu(5);
    ctx.item(3).text = Some(t);
    ctx.items.count = 4;

    let sel = ctx.state.selected_menu;
    if hit(ctx, 3) {
        ctx.sound(11);
        ctx.set_mode(mode::CHARACTER_SELECT);
    }

    // OnSubmitServerPort(getPort) on row 2, or on enter while the button is not secondary. `ushort.Parse` throws in vanilla for a
    // port that is not a number from 0 to 65535; here nothing connects (listed as a difference).
    if sel == 2 || (!ctx.item(2).secondary && input.input_text_enter) {
        if let Some(p) = parse_int(&port).filter(|n| (0..=65535).contains(n)) {
            ctx.state.auto_pass = false;
            ctx.events.push(MenuEvent::StartRemoteConnection { ip: h.ip.clone(), listen_port: p as i32 });
            ctx.set_mode(mode::CONNECTING);
            let status = lang_fmt(ctx, "Net.ConnectingTo", &h.ip);
            ctx.state.status_text = status;
        }
    }
}

/// `Main.cs` 52059-52102: mode 16, the world size page. Row 0 is the title, rows 1 to 3 the small, medium and large sizes (sound 10,
/// then the world name or seed step by way of the difficulty page -7), row 4 back to the world screen 6 (sound 11).
fn world_size(ctx: &mut FrameCtx) {
    ctx.items.y_start = 200;
    ctx.items.spacing = 60;
    ctx.items.count = 5;
    ctx.item(1).y_offset = 30;
    ctx.item(2).y_offset = 30;
    ctx.item(3).y_offset = 30;
    ctx.item(4).y_offset = 70;
    let t = ctx.menu(91);
    ctx.item(0).text = Some(t);
    ctx.item(0).active = true;
    let t = ctx.menu(92);
    ctx.item(1).text = Some(t);
    let t = ctx.menu(93);
    ctx.item(2).text = Some(t);
    let t = ctx.menu(94);
    ctx.item(3).text = Some(t);
    let t = ctx.menu(5);
    ctx.item(4).text = Some(t);

    let sel = ctx.state.selected_menu;
    if hit(ctx, 4) {
        ctx.set_mode(mode::MULTIPLAYER);
        ctx.sound(11);
    } else if sel > 0 {
        let (width, height) = match sel {
            1 => (4200, 1200),
            2 => (6400, 1800),
            _ => (8400, 2400),
        };
        ctx.events.push(MenuEvent::ClearTextInput);
        ctx.set_mode(mode::WORLD_DIFFICULTY);
        ctx.sound(10);
        // maxTilesX and maxTilesY, then WorldGen.setWorldSize() (the host runs it after the size is set).
        ctx.events.push(MenuEvent::SetWorldSize { width, height });
    }
}

/// `Main.cs` 52103-52130: mode 1000000, the connecting status page: the status line (`statusText`) and a back row to the
/// multiplayer screen (6) with `netMode = 0` (sound 11).
fn connect_status(ctx: &mut FrameCtx) {
    ctx.items.count = 2;
    ctx.items.y_start = 220;
    ctx.items.spacing = 250;
    let status = ctx.state.status_text.clone();
    ctx.item(0).text = Some(status);
    ctx.item(0).active = true;
    let t = ctx.menu(5);
    ctx.item(1).text = Some(t);
    if hit(ctx, 1) {
        ctx.sound(11);
        ctx.set_mode(mode::MULTIPLAYER);
        ctx.set_net_mode(0);
    }
}

/// `Main.cs` 52131-52152: mode 1000001, the rejection page. Its text is the rejection's (else the status line). Back runs the
/// exit action when there is one (the host runs it, no sound here), else goes to the main menu with `netMode = 0` (sound 11).
fn connect_rejected(ctx: &mut FrameCtx) {
    ctx.items.count = 2;
    ctx.items.y_start = 220;
    ctx.items.spacing = 250;
    let rejection = ctx.input.h.rejection.clone();
    let text = match &rejection {
        Some(r) => r.text.clone(),
        None => ctx.state.status_text.clone(),
    };
    ctx.item(0).text = Some(text);
    ctx.item(0).active = true;
    let t = ctx.menu(5);
    ctx.item(1).text = Some(t);
    if hit(ctx, 1) {
        match rejection {
            Some(r) if r.has_exit_action => ctx.events.push(MenuEvent::RunRejectionExitAction),
            _ => {
                ctx.sound(11);
                ctx.set_mode(mode::MAIN);
                ctx.set_net_mode(0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::menu::tests::input;
    use crate::menu::{mode, menu_frame, MenuEvent, MenuFrame, MenuInput, MenuState};
    use crate::menu_modes_h::{parse_int, HInput, RecentServer, Rejection};

    struct Rng;
    impl crate::menu::MenuRandom for Rng {
        fn next_max(&mut self, _max: i32) -> i32 {
            0
        }
        fn next_range(&mut self, min: i32, _max: i32) -> i32 {
            min
        }
    }

    fn run_at(state: &mut MenuState, i: &MenuInput, mode_value: i32, selected: i32, back: bool) -> MenuFrame {
        state.menu_mode = mode_value;
        state.selected_menu = selected;
        let mut i = i.clone();
        i.back_button_in_use = back;
        menu_frame(state, &i, &mut Rng)
    }

    fn has(f: &MenuFrame, e: &MenuEvent) -> bool {
        f.events.contains(e)
    }

    fn keyed() -> MenuInput {
        let mut i = input();
        for (k, v) in [
            ("Net.ConnectingTo", "Connecting to {0}"),
            ("UI.Back", "Back"),
        ] {
            i.text.keys.insert(k.into(), v.into());
        }
        for (k, v) in [(87, "Host"), (88, "Join"), (89, "Server IP:"), (90, "Server port:"), (91, "Small"), (92, "Medium"), (93, "Large"), (94, "Huge"), (4, "Connect")] {
            i.text.menu.insert(k, v.into());
        }
        i
    }

    #[test]
    fn port_text_parses_like_convert_to_int32() {
        assert_eq!(parse_int("7777"), Some(7777));
        assert_eq!(parse_int(" 42 "), Some(42));
        assert_eq!(parse_int("+8"), Some(8));
        assert_eq!(parse_int("-3"), Some(-3));
        assert_eq!(parse_int(""), None);
        assert_eq!(parse_int("12a"), None);
        assert_eq!(parse_int("99999999999"), None);
    }

    #[test]
    fn hub_row_zero_opens_the_character_select_and_loads_the_list() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::MULTIPLAYER_HUB, 0, false);
        assert!(has(&f, &MenuEvent::LoadPlayers));
        assert!(has(&f, &MenuEvent::SetMenuMultiplayer(true)));
        assert!(!has(&f, &MenuEvent::SetMenuServer(true)));
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::CHARACTER_SELECT)));
        assert!(s.menu_multiplayer);
    }

    #[test]
    fn hub_row_one_sets_the_server_flags_and_row_two_goes_back() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::MULTIPLAYER_HUB, 1, false);
        assert!(has(&f, &MenuEvent::SetMenuServer(true)));
        assert!(s.menu_server);
        assert_eq!(f.chain_count, 3);
        let f = run_at(&mut s, &keyed(), mode::MULTIPLAYER_HUB, 2, false);
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::MAIN)));
        // The hub clears the server flag each frame (a write only when it changes).
        assert!(has(&f, &MenuEvent::SetMenuServer(false)));
    }

    #[test]
    fn join_ip_writes_the_typed_text_and_submits_to_the_port_page() {
        let mut s = MenuState::default();
        let mut i = keyed();
        i.h = HInput { ip: "1.2".into(), ip_typed: "1.23".into(), ..HInput::default() };
        i.input_text_enter = true;
        let f = run_at(&mut s, &i, mode::JOIN_IP, -1, false);
        assert!(has(&f, &MenuEvent::SetJoinIp("1.23".into())));
        assert!(f.events.contains(&MenuEvent::PlaySound(12)));
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::JOIN_PORT)));
        assert!(has(&f, &MenuEvent::ClearTextInput));
    }

    #[test]
    fn join_ip_recent_row_connects_and_an_empty_row_does_nothing() {
        let mut s = MenuState::default();
        let mut i = keyed();
        i.h.recent = vec![RecentServer { name: "Home".into(), ip: "10.0.0.5".into(), port: 7777 }];
        let f = run_at(&mut s, &i, mode::JOIN_IP, 2, false);
        assert_eq!(f.items.items[2].text.as_deref(), Some("Home (10.0.0.5:7777)"));
        assert!(has(&f, &MenuEvent::StartRemoteConnection { ip: "10.0.0.5".into(), listen_port: 7777 }));
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::CONNECTING)));
        assert_eq!(s.status_text, "Connecting to 10.0.0.5");
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::JOIN_IP, 3, false);
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::StartRemoteConnection { .. })));
        assert!(f.items.items[3].active);
        assert_eq!(f.items.items[3].text.as_deref(), Some(""));
    }

    #[test]
    fn join_ip_leading_space_clears_the_ip_and_back_goes_to_character_select() {
        let mut s = MenuState::default();
        let mut i = keyed();
        i.h = HInput { ip: " x".into(), ip_typed: " x".into(), ..HInput::default() };
        let f = run_at(&mut s, &i, mode::JOIN_IP, 10, false);
        assert!(has(&f, &MenuEvent::SetJoinIp(String::new())));
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::CHARACTER_SELECT)));
    }

    #[test]
    fn join_port_is_secondary_until_the_port_is_valid_and_enter_submits_only_then() {
        let mut s = MenuState::default();
        let mut i = keyed();
        i.h = HInput { ip: "1.2.3.4".into(), port: "".into(), port_typed: "".into(), ..HInput::default() };
        i.input_text_enter = true;
        let f = run_at(&mut s, &i, mode::JOIN_PORT, -1, false);
        assert!(f.items.items[2].secondary);
        assert!(!has(&f, &MenuEvent::StartRemoteConnection { ip: "1.2.3.4".into(), listen_port: 0 }));
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::StartRemoteConnection { .. })));

        i.h.port = "7777".into();
        i.h.port_typed = "7777".into();
        let f = run_at(&mut s, &i, mode::JOIN_PORT, -1, false);
        assert!(!f.items.items[2].secondary);
        assert!(has(&f, &MenuEvent::StartRemoteConnection { ip: "1.2.3.4".into(), listen_port: 7777 }));
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::CONNECTING)));
    }

    /// `ushort.Parse` throws in vanilla for a port outside 0 to 65535 or not a number: the port page does nothing (no connect, no mode).
    #[test]
    fn join_port_row_with_an_invalid_port_is_a_no_op() {
        for bad in ["", "abc", "65536", "-1", "7 7"] {
            let mut s = MenuState::default();
            let mut i = keyed();
            i.h = HInput { ip: "1.2.3.4".into(), port: bad.into(), port_typed: bad.into(), ..HInput::default() };
            let f = run_at(&mut s, &i, mode::JOIN_PORT, 2, false);
            assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::StartRemoteConnection { .. })), "port {bad:?}");
            assert!(!has(&f, &MenuEvent::SetMenuMode(mode::CONNECTING)), "port {bad:?}");
        }
    }

    #[test]
    fn join_port_back_returns_to_character_select() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::JOIN_PORT, 3, false);
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::CHARACTER_SELECT)));
    }

    #[test]
    fn world_size_rows_set_the_size_and_go_to_the_difficulty_page() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::WORLD_SIZE, 2, false);
        assert!(has(&f, &MenuEvent::SetWorldSize { width: 6400, height: 1800 }));
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::WORLD_DIFFICULTY)));
        assert!(has(&f, &MenuEvent::ClearTextInput));
        let f = run_at(&mut s, &keyed(), mode::WORLD_SIZE, 4, false);
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::MULTIPLAYER)));
    }

    #[test]
    fn connect_status_back_goes_to_the_multiplayer_screen_with_net_mode_zero() {
        let mut s = MenuState::default();
        s.status_text = "Connecting".into();
        let f = run_at(&mut s, &keyed(), mode::CONNECT_STATUS, 1, false);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Connecting"));
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::MULTIPLAYER)));
        assert!(has(&f, &MenuEvent::SetNetMode(0)));
    }

    #[test]
    fn rejection_shows_its_text_and_runs_the_exit_action_when_there_is_one() {
        let mut s = MenuState::default();
        let mut i = keyed();
        i.h.rejection = Some(Rejection { text: "Full".into(), has_exit_action: true });
        let f = run_at(&mut s, &i, mode::CONNECT_REJECTED, 1, false);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Full"));
        assert!(has(&f, &MenuEvent::RunRejectionExitAction));
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::SetMenuMode(_))));

        i.h.rejection = None;
        let f = run_at(&mut s, &i, mode::CONNECT_REJECTED, 1, false);
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::MAIN)));
        assert!(has(&f, &MenuEvent::SetNetMode(0)));
    }
}
