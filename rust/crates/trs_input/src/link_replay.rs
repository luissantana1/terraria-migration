//! The UI link replay (plan 71, T3, sub-step 9c1b): a scripted list of directions and hotbar keys is run through
//! `UiLinkNavigator` on a hand-built three-page set, and each tick is printed in the same line format as the vanilla
//! probe `csharp/spike/headless/UiLinkProbe.cs` (run it with `UI_LINK_SCRIPT=csharp/spike/headless/ui_link_script.tsv`).
//!
//! **Script format** (`csharp/spike/headless/ui_link_script.tsv`, tab or space separated, `#` starts a comment line):
//! - header: `header invisible=<0|1>`: `PlayerInput.InvisibleGamepadInMenus` for every tick (the probe checks it).
//! - rows: `<tick> <dir> <hotbar>`: the tick number (1, 2, ... in order), `dir` one of `none left right up down`, and
//!   `hotbar` one of `none minus plus` (`HotbarMinus` and `HotbarPlus`). Each tick the probe resets the key states,
//!   sets the named keys, then calls `UILinkPointNavigator.Update` once (the game menu is open, the keyboard mode).
//!
//! **Line format** (one per tick, after the update):
//! `tick=<n> cur=<CurrentPage> old=<OldPage> point=<Pages[CurrentPage].CurrentPoint> inuse=<0|1> override=<OverridePoint>
//! xcd=<XCooldown> ycd=<YCooldown> plcd=<PageLeftCD> prcd=<PageRightCD> mouse=<PlayerInput.MouseX>,<PlayerInput.MouseY>`.
//! The mouse is the value after the tick, carried into the next tick (the lerp reads it). The probe prints the same
//! line prefixed with `[ui-link] `.
//!
//! **Fixture** (`three_page_fixture`, also in the probe's `BuildThreePages`): page 1000 with points 1, 2, 3 at
//! (100,100), (200,100), (300,100) in a row (3's right is an end), `PageOnRight` 1001; page 1001 with points 10 and 11
//! at (400,300) and (500,300), `PageOnLeft` 1000; page 1002 with point 20 at (0,0), `PageOnLeft` 1001. Every point has
//! up and down ends (-1 and -2), `left` and `right` as given. `RegisterPage(page, id, true)` in the order 1000, 1001,
//! 1002: the default point is the first key.

use std::any::Any;

use crate::enums::InputMode;
use crate::link_navigator::{NavCx, NavigatorEnv, NavigatorOut, UiLinkNavigator};
use crate::triggers::TriggersSet;
use crate::ui_link::{UILinkPage, UILinkPoint};

/// The script the probe reads (the same file the Rust test reads).
pub const SCRIPT_TEXT: &str = include_str!("../../../../csharp/spike/headless/ui_link_script.tsv");

/// The hand-built three-page set of the fixture (see the module comment).
pub fn three_page_fixture() -> UiLinkNavigator {
    let mut nav = UiLinkNavigator::new();

    let mut p1000 = UILinkPage::with_id(1000);
    p1000.page_on_right = 1001;
    p1000.link_map.add(1, UILinkPoint::new(1, true, -3, 2, -1, -2));
    p1000.link_map.add(2, UILinkPoint::new(2, true, 1, 3, -1, -2));
    p1000.link_map.add(3, UILinkPoint::new(3, true, 2, -4, -1, -2));
    set_position(&mut p1000, 1, (100.0, 100.0));
    set_position(&mut p1000, 2, (200.0, 100.0));
    set_position(&mut p1000, 3, (300.0, 100.0));
    nav.register_page(p1000, 1000, true);

    let mut p1001 = UILinkPage::with_id(1001);
    p1001.page_on_left = 1000;
    p1001.link_map.add(10, UILinkPoint::new(10, true, -3, 11, -1, -2));
    p1001.link_map.add(11, UILinkPoint::new(11, true, 10, -4, -1, -2));
    set_position(&mut p1001, 10, (400.0, 300.0));
    set_position(&mut p1001, 11, (500.0, 300.0));
    nav.register_page(p1001, 1001, true);

    let mut p1002 = UILinkPage::with_id(1002);
    p1002.page_on_left = 1001;
    p1002.link_map.add(20, UILinkPoint::new(20, true, -3, -4, -1, -2));
    nav.register_page(p1002, 1002, true);

    nav
}

fn set_position(page: &mut UILinkPage, key: i32, pos: (f32, f32)) {
    page.link_map.get_mut(key).expect("fixture point").position = pos;
}

/// A direction of a script row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    None,
    Left,
    Right,
    Up,
    Down,
}

/// A hotbar key of a script row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hotbar {
    None,
    Minus,
    Plus,
}

/// One script row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub tick: i32,
    pub dir: Dir,
    pub hotbar: Hotbar,
}

/// A parsed script: the header's `InvisibleGamepadInMenus` and the rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script {
    pub invisible: bool,
    pub rows: Vec<Row>,
}

/// The state printed for one tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TickState {
    pub tick: i32,
    pub cur: i32,
    pub old: i32,
    pub point: i32,
    pub in_use: bool,
    pub override_point: i32,
    pub xcd: i32,
    pub ycd: i32,
    pub plcd: i32,
    pub prcd: i32,
    pub mouse: (i32, i32),
}

impl TickState {
    /// The line of the format in the module comment (without the probe's `[ui-link] ` prefix).
    pub fn line(&self) -> String {
        format!(
            "tick={} cur={} old={} point={} inuse={} override={} xcd={} ycd={} plcd={} prcd={} mouse={},{}",
            self.tick,
            self.cur,
            self.old,
            self.point,
            self.in_use as i32,
            self.override_point,
            self.xcd,
            self.ycd,
            self.plcd,
            self.prcd,
            self.mouse.0,
            self.mouse.1
        )
    }
}

/// Parses the script text. Errors name the line.
pub fn parse_script(text: &str) -> Result<Script, String> {
    let mut invisible: Option<bool> = None;
    let mut rows = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split_whitespace().collect();
        let at = |msg: &str| format!("line {}: {msg}: {raw:?}", n + 1);
        if f[0] == "header" {
            let kv = f.get(1).ok_or_else(|| at("header needs invisible=0|1"))?;
            invisible = Some(match *kv {
                "invisible=0" => false,
                "invisible=1" => true,
                _ => return Err(at("unknown header")),
            });
            continue;
        }
        if f.len() != 3 {
            return Err(at("a row has three fields"));
        }
        let tick: i32 = f[0].parse().map_err(|_| at("bad tick"))?;
        let dir = match f[1] {
            "none" => Dir::None,
            "left" => Dir::Left,
            "right" => Dir::Right,
            "up" => Dir::Up,
            "down" => Dir::Down,
            _ => return Err(at("bad dir")),
        };
        let hotbar = match f[2] {
            "none" => Hotbar::None,
            "minus" => Hotbar::Minus,
            "plus" => Hotbar::Plus,
            _ => return Err(at("bad hotbar")),
        };
        rows.push(Row { tick, dir, hotbar });
    }
    let invisible = invisible.ok_or("the script has no header line")?;
    for (i, r) in rows.iter().enumerate() {
        if r.tick != i as i32 + 1 {
            return Err(format!("tick {} is row {} (ticks count from 1 in order)", r.tick, i + 1));
        }
    }
    Ok(Script { invisible, rows })
}

/// Runs the script on the fixture, one `Update` per row, and returns the state of each tick.
pub fn run_script(script: &Script) -> Vec<TickState> {
    let mut nav = three_page_fixture();
    let mut triggers = TriggersSet::new();
    triggers.setup_keys();
    let mut mouse = (0, 0);
    let mut out_states = Vec::new();
    for row in &script.rows {
        triggers.reset();
        triggers.set_left(row.dir == Dir::Left);
        triggers.set_right(row.dir == Dir::Right);
        triggers.set_up(row.dir == Dir::Up);
        triggers.set_down(row.dir == Dir::Down);
        triggers.set_hotbar_minus(row.hotbar == Hotbar::Minus);
        triggers.set_hotbar_plus(row.hotbar == Hotbar::Plus);
        let env = NavigatorEnv {
            game_menu: true,
            current_input_mode: InputMode::Keyboard,
            invisible_gamepad_in_menus: script.invisible,
            ui_scale: 1.0,
            mouse_x: mouse.0,
            mouse_y: mouse.1,
            ..Default::default()
        };
        let mut out = NavigatorOut::default();
        let mut host: Box<dyn Any> = Box::new(());
        let mut cx = NavCx::new(&env, host.as_mut(), &mut out);
        nav.update(&mut cx, &mut triggers);
        if let Some(m) = out.mouse {
            mouse = m;
        }
        out_states.push(TickState {
            tick: row.tick,
            cur: nav.current_page,
            old: nav.old_page,
            point: nav.current_point(),
            in_use: nav.in_use,
            override_point: nav.override_point,
            xcd: nav.x_cooldown(),
            ycd: nav.y_cooldown(),
            plcd: nav.page_left_cooldown(),
            prcd: nav.page_right_cooldown(),
            mouse,
        });
    }
    out_states
}

/// Parses and runs the script text and returns the printed lines.
pub fn run_script_lines(text: &str) -> Result<Vec<String>, String> {
    let script = parse_script(text)?;
    Ok(run_script(&script).iter().map(TickState::line).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Derived by hand from pristine `UILinkPointNavigator.cs` (`Update` 222-423, `ChangePage` 515-523, `ProcessChanges`
    /// 535-556) and `UILinkPage.cs` (`Travel` 129-150, read in 9c1a). The columns checked: cur, old, point, override,
    /// xcd, ycd, plcd, prcd after each tick; the mouse is checked for ticks 1 and 2.
    ///
    /// - t1 (none): gameMenu is set, so the input-mode, rebinding, building and `Available` checks are skipped (222-251).
    ///   Page 1000 is valid (255), `InUse` was false, so the enter branch runs: `GoToDefaultPage` gives 1000 (gameMenu,
    ///   153-220). No direction, so the lerp (394-422) moves the mouse from (0,0) toward point 1 at (100,100) by 0.3:
    ///   (30,30). The snapping for gameMenu (|diff| <= 5) does not apply. override stays -1.
    /// - t2 (right): the X direction changed, so `XCooldown` = 0 (334-337); X == 1 and the cooldown is 0 (370-374):
    ///   `TravelRight` runs `Travel(2)` (UILinkPage.cs 129-150), i.e. `ChangePoint(2)` (525-533): override 2, then
    ///   `ProcessChanges` sets point 2. Both cooldowns become 10 (373, 385). Mouse: toward (200,100): (81,51).
    /// - t3..t11 (right held): both cooldowns count down by one each tick (342-349, 385), 9 at t3 down to 1 at t11.
    ///   The cooldown is not 0, so no travel happens.
    /// - t12 (right): the cooldown reaches 0 in the decrement, so `TravelRight` runs again: point 2 to 3; cooldowns 10.
    /// - t13 (none): the X direction changed, so X's cooldown is reset to 0 (336); Y did not change, so Y counts 10 to 9
    ///   (346-349); both become `Max` = 9 (385). No travel.
    /// - t14 (plus): `flag3` = HotbarPlus && !HotbarMinus (322-333) and `PageRightCD == 0`: `PageRightCD` = 16 (356-358);
    ///   `SwapPageRight` (the right swap, after the left one at 386-388) calls `ChangePage(PageOnRight = 1001)`
    ///   (515-523): `CanEnter` (true), the sound, `CurrentPage` 1001, and `ProcessChanges` (535-556): Leave 1000,
    ///   `CurrentPoint = DefaultPoint` = 10, Enter, Update, `OldPage` 1001. override is -1 (the start of the tick).
    /// - t15 (plus held): `PageRightCD` counts 16 down to 15 (317-320); `flag3` is false, so no swap.
    /// - t16 (minus): `num` = HotbarMinus && !HotbarPlus (322); `PageLeftCD` is 0, so `num2` is true (332) and
    ///   `SwapPageLeft` calls `ChangePage(PageOnLeft = 1000)`: point 1 (the default of 1000). `PageLeftCD` = 16 (352-354).
    ///   `PageRightCD` is reset to 0 since `flag3` is false (328-330).
    /// - t17 (none): `PageLeftCD` is reset to 0 (num is false); cooldowns count down from 6 to 5.
    #[test]
    fn three_page_script_matches_the_hand_derivation() {
        let text = "header invisible=0\n\
            1 none none\n2 right none\n3 right none\n4 right none\n5 right none\n6 right none\n\
            7 right none\n8 right none\n9 right none\n10 right none\n11 right none\n12 right none\n\
            13 none none\n14 none plus\n15 none plus\n16 none minus\n17 none none\n";
        let script = parse_script(text).expect("script parses");
        let states = run_script(&script);
        assert_eq!(states.len(), 17);
        // (cur, old, point, override, xcd, ycd, plcd, prcd) per tick.
        let expected: [(i32, i32, i32, i32, i32, i32, i32, i32); 17] = [
            (1000, 1000, 1, -1, 0, 0, 0, 0),
            (1000, 1000, 2, 2, 10, 10, 0, 0),
            (1000, 1000, 2, -1, 9, 9, 0, 0),
            (1000, 1000, 2, -1, 8, 8, 0, 0),
            (1000, 1000, 2, -1, 7, 7, 0, 0),
            (1000, 1000, 2, -1, 6, 6, 0, 0),
            (1000, 1000, 2, -1, 5, 5, 0, 0),
            (1000, 1000, 2, -1, 4, 4, 0, 0),
            (1000, 1000, 2, -1, 3, 3, 0, 0),
            (1000, 1000, 2, -1, 2, 2, 0, 0),
            (1000, 1000, 2, -1, 1, 1, 0, 0),
            (1000, 1000, 3, 3, 10, 10, 0, 0),
            (1000, 1000, 3, -1, 9, 9, 0, 0),
            (1001, 1001, 10, -1, 8, 8, 0, 16),
            (1001, 1001, 10, -1, 7, 7, 0, 15),
            (1000, 1000, 1, -1, 6, 6, 16, 0),
            (1000, 1000, 1, -1, 5, 5, 0, 0),
        ];
        for (s, e) in states.iter().zip(expected.iter()) {
            let got = (s.cur, s.old, s.point, s.override_point, s.xcd, s.ycd, s.plcd, s.prcd);
            assert_eq!(got, *e, "tick {}", s.tick);
            assert!(s.in_use, "tick {} keeps InUse", s.tick);
        }
        assert_eq!(states[0].mouse, (30, 30), "t1: 0 + (100 - 0) * 0.3");
        assert_eq!(states[1].mouse, (81, 51), "t2: 30 + (200 - 30) * 0.3 and 30 + (100 - 30) * 0.3");
    }

    #[test]
    fn line_format_is_the_documented_one() {
        let text = "header invisible=0\n1 none none\n2 right none\n";
        let lines = run_script_lines(text).expect("runs");
        assert_eq!(lines[0], "tick=1 cur=1000 old=1000 point=1 inuse=1 override=-1 xcd=0 ycd=0 plcd=0 prcd=0 mouse=30,30");
        assert_eq!(lines[1], "tick=2 cur=1000 old=1000 point=2 inuse=1 override=2 xcd=10 ycd=10 plcd=0 prcd=0 mouse=81,51");
    }

    #[test]
    fn the_checked_in_script_parses_with_ticks_in_order() {
        let script = parse_script(SCRIPT_TEXT).expect("the probe's script parses");
        assert!(script.invisible, "vanilla's live value in this run is 1 (the probe's WARN line otherwise)");
        assert_eq!(script.rows.len(), 17);
    }

    #[test]
    fn a_bad_tick_order_is_rejected() {
        let err = parse_script("header invisible=0\n1 none none\n3 none none\n").unwrap_err();
        assert!(err.contains("ticks count from 1"), "{err}");
    }

    #[test]
    fn a_missing_header_is_rejected() {
        assert!(parse_script("1 none none\n").is_err());
    }

    #[test]
    fn the_fixture_registers_three_pages_with_their_defaults() {
        let nav = three_page_fixture();
        assert_eq!(nav.page(1000).unwrap().default_point, 1);
        assert_eq!(nav.page(1001).unwrap().default_point, 10);
        assert_eq!(nav.page(1002).unwrap().default_point, 20);
        assert_eq!(nav.point_page(11), Some(1001));
        assert_eq!(nav.point(3).unwrap().position, (300.0, 100.0));
    }

    /// The checked-in T3 script gives the same 17 lines as vanilla (probe run B, 2026-12-17). The capture is the probe's
    /// `[ui-link]` lines from the game (`csharp/spike/headless/ui_link_vanilla.txt`, the WARN line removed).
    #[test]
    fn checked_in_script_equals_the_vanilla_capture() {
        let script = include_str!("../../../../csharp/spike/headless/ui_link_script.tsv");
        let vanilla = include_str!("../../../../csharp/spike/headless/ui_link_vanilla.txt");
        let lines = run_script_lines(script).expect("the checked-in script parses");
        let expected: Vec<&str> = vanilla.lines().collect();
        assert_eq!(lines.len(), expected.len(), "tick count");
        for (got, want) in lines.iter().zip(expected) {
            assert_eq!(got, want);
        }
    }

    /// Writes the Rust side of the T3 comparison (probe run B, 2026-12-17): `UI_LINK_SCRIPT=<tsv>` and `UI_LINK_DUMP=<file>`.
    /// Ignored by default; run with `-- --ignored write_link_dump`.
    #[test]
    #[ignore]
    fn write_link_dump() {
        let path = std::env::var("UI_LINK_SCRIPT").expect("set UI_LINK_SCRIPT");
        let out = std::env::var("UI_LINK_DUMP").expect("set UI_LINK_DUMP");
        let text = std::fs::read_to_string(path).expect("read the script");
        let lines = run_script_lines(&text).expect("the script parses");
        std::fs::write(out, lines.join("\n") + "\n").expect("write the dump");
    }
}
