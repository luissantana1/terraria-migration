//! The main menu's modes, part 5 (plan 70, 8g1e): the character discard warning (40), the multiplayer world screen (6), the
//! world difficulty and evil choices (-7, -71), the world name and seed boxes (7, 5000), the world list (8), the delete
//! confirmation of a world (9) and the credits (3000). `Main.cs` 50550-50815, in vanilla's else-if order, inside the
//! `menuMode != 4` guard (`menu_modes_d` returns for mode 4 first, so these modes are never reached for it).
//!
//! The world list reads the host's list (`MenuInput::world_list`, decision 128); the paging state (`menuSkip`) and the picked
//! world (`selectedWorld`) are client-kept ([`MenuState`]). The world files, the world generator and the evil choice are the
//! host's: a click is an event ([`MenuEvent::SetGameMode`], [`MenuEvent::SetWorldEvil`], [`MenuEvent::EraseWorld`]). The seed
//! and name boxes are plain text boxes (decision 127). Every mode change, sound and host write is a [`MenuEvent`].
//!
//! Vanilla quirk kept on purpose: the world list's paging clamps `menuSkip` against `PlayerList.Count` (`Main.cs` 50744-50747,
//! see the 8g1e status); the caller gives the player list's count.

use crate::menu::{mode, FrameCtx, MenuEvent};
use crate::menu_flow::hit;
use crate::menu_modes_c::character_select;

/// The run of this part's branches. Returns `false` when the mode is not one of them.
pub(crate) fn run(ctx: &mut FrameCtx) -> bool {
    let m = ctx.state.menu_mode;
    if m == mode::CHARACTER_DISCARD {
        discard_warning(ctx);
    } else if m == mode::MULTIPLAYER {
        world_screen(ctx);
    } else if m == mode::WORLD_DIFFICULTY {
        world_difficulty(ctx);
    } else if m == mode::WORLD_EVIL {
        world_evil(ctx);
    } else if m == mode::WORLD_NAME {
        world_name(ctx);
    } else if m == mode::WORLD_SEED {
        world_seed(ctx);
    } else if m == mode::WORLD_LIST {
        world_list(ctx);
    } else if m == mode::WORLD_DELETE {
        world_delete(ctx);
    } else if m == mode::CREDITS {
        credits(ctx);
    } else {
        return false;
    }
    true
}

/// `16`: the back target of the world difficulty choice (the screen is 8g2).
const WORLD_CHOICE_BACK: i32 = 16;

/// `Lang` text with the `{0}` argument of a formatted `Language.GetTextValue(key, arg)` call.
fn lang_fmt(ctx: &mut FrameCtx, key: &str, arg: &str) -> String {
    ctx.lang(key).replace("{0}", arg)
}

/// The row test that does NOT consume the back button (`(selectedMenu == row) | flag5` with no `flag5 = false`, as vanilla's
/// mode 9 has it).
fn hit_keep(ctx: &FrameCtx, row: i32) -> bool {
    ctx.state.selected_menu == row || ctx.back
}

/// `Main.cs` 50550-50581: mode 40, the discard warning of the character creation. Row 1 (yes) opens the character select;
/// row 2 (no, or the back button) opens the backup confirmation (`UICharacterCreation.BackupConfirmationState`).
fn discard_warning(ctx: &mut FrameCtx) {
    let name = ctx.state.pending.name.clone();
    let t = if name.is_empty() {
        ctx.lang("UI.PlayerCreateDiscardWarningNoName")
    } else {
        lang_fmt(ctx, "UI.PlayerCreateDiscardWarningWithName", &name)
    };
    ctx.item(0).text = Some(t);
    ctx.item(0).active = true;
    let t = ctx.lang("UI.PlayerCreateDiscardWarningYes");
    ctx.item(1).text = Some(t);
    let t = ctx.lang("UI.PlayerCreateDiscardWarningNo");
    ctx.item(2).text = Some(t);
    ctx.items.count = 3;

    if ctx.state.selected_menu == 1 {
        ctx.events.push(MenuEvent::ClearBackupConfirmation);
        ctx.sound(10);
        character_select(ctx);
    } else if hit(ctx, 2) {
        ctx.sound(11);
        ctx.set_mode(mode::MENU_UI_STATE);
        ctx.events.push(MenuEvent::OpenMenuUiScreen("character_backup_confirmation"));
    }
}

/// `Main.cs` 50583-50587: mode 6, the world screen. Opens the world select screen (`_worldSelectMenu`) in `Main.MenuUI`; its
/// body is 8g2.
fn world_screen(ctx: &mut FrameCtx) {
    ctx.set_mode(mode::MENU_UI_STATE);
    ctx.events.push(MenuEvent::OpenMenuUiScreen("world_select"));
}

/// `Main.cs` 50588-50633: mode -7, the world difficulty. Rows 2 to 4 set the game mode and open the evil choice when it is
/// unlocked (one write, to -71, as the final value of vanilla's two writes); row 5 (back) returns to 16.
fn world_difficulty(ctx: &mut FrameCtx) {
    ctx.items.y_start = 200;
    ctx.items.spacing = 60;
    ctx.item(2).y_offset = 30;
    ctx.item(3).y_offset = 30;
    ctx.item(4).y_offset = 30;
    ctx.item(3).style = 1;
    ctx.item(4).style = 2;
    ctx.item(5).y_offset = 70;

    let focus = ctx.state.focus_menu;
    let description = match focus {
        2 => Some("UI.WorldDescriptionNormal"),
        3 => Some("UI.WorldDescriptionExpert"),
        4 => Some("UI.WorldDescriptionMaster"),
        _ => None,
    };
    if let Some(key) = description {
        let t = ctx.lang(key);
        ctx.item(1).text = Some(t);
    }
    let t = ctx.menu(32);
    ctx.item(0).text = Some(t);
    ctx.item(0).active = true;
    ctx.item(1).active = true;
    let t = ctx.lang("UI.Normal");
    ctx.item(2).text = Some(t);
    let t = ctx.lang("UI.Expert");
    ctx.item(3).text = Some(t);
    let t = ctx.lang("UI.Master");
    ctx.item(4).text = Some(t);
    let t = ctx.lang("UI.Back");
    ctx.item(5).text = Some(t);
    ctx.items.count = 6;

    let sel = ctx.state.selected_menu;
    let next = if ctx.input.settings_unlock_world_evil { mode::WORLD_EVIL } else { mode::WORLD_NAME };
    if sel == 2 || sel == 3 || sel == 4 {
        ctx.events.push(MenuEvent::SetGameMode(sel - 2));
        ctx.sound(10);
        ctx.set_mode(next);
    } else if hit(ctx, 5) {
        ctx.sound(11);
        ctx.set_mode(WORLD_CHOICE_BACK);
    }
    ctx.events.push(MenuEvent::ClearTextInput);
}

/// `Main.cs` 50634-50672: mode -71, the world evil choice (misc texts 100 to 103). Rows 1 to 3 set the evil value and go to
/// the name box (7); row 4 (back) returns to -7. The texts are `Lang.misc[100..103]`, keyed `Lang.misc[n]` in the text keys.
fn world_evil(ctx: &mut FrameCtx) {
    ctx.items.y_start = 200;
    ctx.items.spacing = 60;
    ctx.item(1).y_offset = 30;
    ctx.item(2).y_offset = 30;
    ctx.item(3).y_offset = 30;
    ctx.item(4).y_offset = 70;
    ctx.items.count = 5;

    let t = ctx.lang("Lang.misc[100]");
    ctx.item(0).text = Some(t);
    ctx.item(0).active = true;
    let t = ctx.lang("Lang.misc[101]");
    ctx.item(1).text = Some(t);
    let t = ctx.lang("Lang.misc[102]");
    ctx.item(2).text = Some(t);
    let t = ctx.lang("Lang.misc[103]");
    ctx.item(3).text = Some(t);
    let t = ctx.lang("UI.Back");
    ctx.item(4).text = Some(t);

    let sel = ctx.state.selected_menu;
    if sel == 1 {
        ctx.events.push(MenuEvent::SetWorldEvil(0));
        ctx.sound(10);
        ctx.set_mode(mode::WORLD_NAME);
    } else if sel == 2 {
        ctx.events.push(MenuEvent::SetWorldEvil(1));
        ctx.sound(10);
        ctx.set_mode(mode::WORLD_NAME);
    } else if sel == 3 {
        ctx.events.push(MenuEvent::SetWorldEvil(-1));
        ctx.sound(10);
        ctx.set_mode(mode::WORLD_NAME);
    } else if hit(ctx, 4) {
        ctx.sound(11);
        ctx.set_mode(mode::WORLD_DIFFICULTY);
    }
    ctx.events.push(MenuEvent::ClearTextInput);
}

/// `Main.cs` 50673-50678: mode 7, the world name box (`UIVirtualKeyboard`, title `Lang.menu[48]`, cancel to -7). The result is
/// the naming part's (the host creates the world).
fn world_name(ctx: &mut FrameCtx) {
    let title = ctx.menu(48);
    ctx.set_mode(mode::MENU_UI_STATE);
    ctx.events.push(MenuEvent::OpenTextEntry { purpose: "world_name", title, cancel_mode: mode::WORLD_DIFFICULTY, allow_empty: false });
}

/// `Main.cs` 50679-50683: mode 5000, the seed box (`UI.EnterSeed`, cancel to 7, empty allowed).
fn world_seed(ctx: &mut FrameCtx) {
    let title = ctx.lang("UI.EnterSeed");
    ctx.set_mode(mode::MENU_UI_STATE);
    ctx.events.push(MenuEvent::OpenTextEntry { purpose: "seed", title, cancel_mode: mode::WORLD_NAME, allow_empty: true });
}

/// `Main.cs` 50684-50770: mode 8, the world list. Seven rows per page (`menuSkip`), the paging arrows (row 0 up, row 6 down,
/// both wide) and Back (row 7). A row with a world selects it (`selectedWorld`) and opens the delete confirmation (9).
///
/// Vanilla reads `WorldList[i + menuSkip]` without a check; where the index is past the list's end, vanilla throws. The port
/// leaves that row empty (a gap, see the 8g1e status). The paging's upper clamp reads `PlayerList.Count` (vanilla's code).
fn world_list(ctx: &mut FrameCtx) {
    ctx.items.y_start = 180;
    ctx.items.spacing = 40;
    ctx.items.count = 8;
    ctx.item(7).y_offset += 30;
    for i in 0..8 {
        ctx.item(i).scale = 0.8;
    }
    let t = ctx.menu(5);
    ctx.item(7).text = Some(t);

    let input = ctx.input;
    let mut skip = ctx.state.menu_skip;
    let count = input.world_list.len() as i32;
    for row in 0..7usize {
        if (row as i32) < count {
            if let Some(world) = input.world_list.get((row as i32 + skip).max(0) as usize) {
                ctx.item(row).text = Some(world.name.clone());
                if world.game_mode == 1 {
                    ctx.item(row).style = 1;
                } else if world.game_mode == 2 {
                    ctx.item(row).style = 2;
                }
            }
        }
    }
    if count > 7 + skip {
        ctx.item(6).text = Some("▼".to_string());
        ctx.item(6).scale = 0.6;
        ctx.item(6).y_offset += 8;
        ctx.item(6).wide = true;
    }
    if skip > 0 {
        ctx.item(0).text = Some("▲".to_string());
        ctx.item(0).scale = 0.6;
        ctx.item(0).y_offset += 8;
        ctx.item(0).wide = true;
    }

    let sel = ctx.state.selected_menu;
    if sel == 0 && skip > 0 {
        ctx.sound(12);
        skip -= 5;
        if skip < 0 {
            skip = 0;
        }
    } else if sel == 6 && skip < count - 7 {
        ctx.sound(12);
        skip += 5;
        if skip >= input.player_list_count as i32 - 7 {
            skip = count - 7;
        }
    } else if hit(ctx, 7) {
        ctx.sound(11);
        ctx.set_mode(mode::MULTIPLAYER);
    } else if sel >= 0 && (sel + skip) >= 0 && ((sel + skip) as usize) < input.world_list.len() {
        // A click on an empty row (the index is past the list) does nothing: vanilla would have thrown at the draw.
        ctx.state.selected_world = sel + skip;
        ctx.sound(10);
        ctx.set_mode(mode::WORLD_DELETE);
    }
    ctx.state.menu_skip = skip;
}

/// `Main.cs` 50771-50796: mode 9, the delete confirmation of the picked world. Row 1 erases it and returns to 6; row 2 (no, or
/// the back button) returns to 6 without consuming the back button (vanilla's mode 9 does not clear `flag5`).
fn world_delete(ctx: &mut FrameCtx) {
    let name = ctx.input.world_list.get(ctx.state.selected_world.max(0) as usize).map(|w| w.name.clone()).unwrap_or_default();
    let t = ctx.menu(46);
    ctx.item(0).text = Some(format!("{t} {name}?"));
    ctx.item(0).active = true;
    let t = ctx.menu(104);
    ctx.item(1).text = Some(t);
    let t = ctx.menu(105);
    ctx.item(2).text = Some(t);
    ctx.items.count = 3;

    if ctx.state.selected_menu == 1 {
        let index = ctx.state.selected_world.max(0) as usize;
        // An index past the list erases nothing (the host would have no file to name).
        if index < ctx.input.world_list.len() {
            ctx.events.push(MenuEvent::EraseWorld(index));
        }
        ctx.sound(10);
        ctx.set_mode(mode::MULTIPLAYER);
    } else if hit_keep(ctx, 2) {
        ctx.sound(11);
        ctx.set_mode(mode::MULTIPLAYER);
    }
}

/// `Main.cs` 50797-50815: mode 3000, the credits screen (one row, Back). The credits roll is `ActivateCreditsRoll` in mode 0.
fn credits(ctx: &mut FrameCtx) {
    ctx.items.count = 1;
    ctx.items.y_start = 500;
    ctx.item(0).scale = 0.9;
    let t = ctx.menu(5);
    ctx.item(0).text = Some(t);
    if hit(ctx, 0) {
        ctx.sound(11);
        ctx.set_mode(mode::MAIN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::tests::{input, TestRng};
    use crate::menu::{menu_frame, MenuDraw, MenuFrame, MenuHook, MenuInput, MenuState, WorldListEntry};

    fn run_at(state: &mut MenuState, i: &MenuInput, mode_value: i32, selected: i32, back: bool) -> MenuFrame {
        state.menu_mode = mode_value;
        state.selected_menu = selected;
        let mut i = i.clone();
        i.back_button_in_use = back;
        menu_frame(state, &i, &mut TestRng::default())
    }

    fn keyed() -> MenuInput {
        let mut i = input();
        for (k, v) in [
            ("UI.PlayerCreateDiscardWarningWithName", "Discard {0}?"),
            ("UI.PlayerCreateDiscardWarningNoName", "Discard?"),
            ("UI.PlayerCreateDiscardWarningYes", "Yes"),
            ("UI.PlayerCreateDiscardWarningNo", "No"),
            ("UI.WorldDescriptionExpert", "Expert world"),
            ("UI.Normal", "Normal"),
            ("UI.Expert", "Expert"),
            ("UI.Master", "Master"),
            ("UI.Back", "Back"),
            ("UI.EnterSeed", "Enter seed"),
            ("Lang.misc[100]", "Crimson"),
            ("Lang.misc[101]", "Crimson only"),
            ("Lang.misc[102]", "Corruption"),
            ("Lang.misc[103]", "Random"),
        ] {
            i.text.keys.insert(k.into(), v.into());
        }
        i.text.menu.insert(32, "Master world".into());
        i.text.menu.insert(48, "World name".into());
        i
    }

    fn worlds(n: usize) -> Vec<WorldListEntry> {
        (0..n).map(|k| WorldListEntry { name: format!("World {k}"), game_mode: (k % 3) as i32 }).collect()
    }

    #[test]
    fn discard_names_the_character_and_yes_opens_the_select() {
        let mut s = MenuState::default();
        s.pending.name = "Ann".into();
        let f = run_at(&mut s, &keyed(), mode::CHARACTER_DISCARD, 1, false);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Discard Ann?"));
        assert!(f.events.contains(&MenuEvent::ClearBackupConfirmation));
        assert!(f.events.contains(&MenuEvent::PlaySound(10)));
        assert!(f.events.contains(&MenuEvent::SetMenuMode(888)));
        assert!(f.events.contains(&MenuEvent::OpenMenuUiScreen("character_select")));
        assert_eq!(f.unhandled_mode, None);
    }

    #[test]
    fn discard_without_a_name_uses_the_no_name_text_and_no_opens_the_backup() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::CHARACTER_DISCARD, 2, false);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Discard?"));
        assert!(f.events.contains(&MenuEvent::PlaySound(11)));
        assert!(f.events.contains(&MenuEvent::OpenMenuUiScreen("character_backup_confirmation")));
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::ClearBackupConfirmation)));
    }

    #[test]
    fn multiplayer_screen_opens_the_world_screen() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::MULTIPLAYER, -1, false);
        assert!(f.events.contains(&MenuEvent::OpenMenuUiScreen("world_select")));
        assert!(f.draws.contains(&MenuDraw::Hook(MenuHook::MenuUiDraw)));
    }

    #[test]
    fn world_difficulty_sets_the_mode_and_goes_to_the_name_or_the_evil_choice() {
        let mut s = MenuState { focus_menu: 3, ..MenuState::default() };
        let f = run_at(&mut s, &keyed(), mode::WORLD_DIFFICULTY, 3, false);
        assert!(f.events.contains(&MenuEvent::SetGameMode(1)));
        assert!(f.events.contains(&MenuEvent::SetMenuMode(7)));
        assert!(f.events.contains(&MenuEvent::ClearTextInput));
        assert_eq!(f.items.items[1].text.as_deref(), Some("Expert world"));
        assert_eq!(f.chain_count, 6);
        assert_eq!(f.items.items[4].style, 2);

        let mut unlocked = keyed();
        unlocked.settings_unlock_world_evil = true;
        let mut s = MenuState::default();
        let f = run_at(&mut s, &unlocked, mode::WORLD_DIFFICULTY, 2, false);
        assert!(f.events.contains(&MenuEvent::SetGameMode(0)));
        assert!(f.events.contains(&MenuEvent::SetMenuMode(-71)));
    }

    #[test]
    fn world_difficulty_back_returns_to_sixteen_with_sound_eleven() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::WORLD_DIFFICULTY, -1, true);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(16)));
        assert!(f.events.contains(&MenuEvent::PlaySound(11)));
    }

    #[test]
    fn world_evil_rows_set_the_value_and_go_to_the_name_box() {
        let cases = [(1, 0), (2, 1), (3, -1)];
        for (row, value) in cases {
            let mut s = MenuState::default();
            let f = run_at(&mut s, &keyed(), mode::WORLD_EVIL, row, false);
            assert!(f.events.contains(&MenuEvent::SetWorldEvil(value)), "row {row}");
            assert!(f.events.contains(&MenuEvent::SetMenuMode(7)));
        }
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::WORLD_EVIL, 4, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(-7)));
        assert_eq!(f.items.items[0].text.as_deref(), Some("Crimson"));
        assert_eq!(f.items.items[1].y_offset, 30);
        assert_eq!(f.items.items[4].y_offset, 70);
    }

    #[test]
    fn name_and_seed_boxes_are_plain_text_boxes_with_their_cancel_modes() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::WORLD_NAME, -1, false);
        assert!(f.events.contains(&MenuEvent::OpenTextEntry { purpose: "world_name", title: "World name".into(), cancel_mode: -7, allow_empty: false }));
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::WORLD_SEED, -1, false);
        assert!(f.events.contains(&MenuEvent::OpenTextEntry { purpose: "seed", title: "Enter seed".into(), cancel_mode: 7, allow_empty: true }));
    }

    #[test]
    fn world_list_pages_seven_rows_and_marks_the_arrows() {
        let mut i = keyed();
        i.world_list = worlds(10);
        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::WORLD_LIST, -1, false);
        assert_eq!(f.items.items[0].text.as_deref(), Some("World 0"));
        assert_eq!(f.items.items[6].text.as_deref(), Some("▼"));
        assert!(!f.items.items[6].wide); // the tail resets menuWide (Main.cs 52884); nothing reads it
        assert_eq!(f.items.items[0].style, 0);
        assert_eq!(f.items.items[1].style, 1);
        assert_eq!(f.items.items[2].style, 2);
        assert_eq!(f.items.items[7].text.as_deref(), Some("Back"));
        assert_eq!(f.items.items[7].y_offset, 30);
        assert_eq!(f.items.count, 8);
        assert_eq!(f.items.items[0].text.as_deref(), Some("World 0"), "no up arrow on the first page");
    }

    #[test]
    fn world_list_paging_moves_by_five_and_the_up_arrow_returns() {
        let mut i = keyed();
        i.world_list = worlds(10);
        i.player_list_count = 1;
        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::WORLD_LIST, 6, false);
        assert_eq!(s.menu_skip, 3, "clamped to WorldList.Count - 7 by the quirk when PlayerList.Count is small");
        assert!(f.events.contains(&MenuEvent::PlaySound(12)));

        let mut s = MenuState { menu_skip: 3, ..MenuState::default() };
        let _ = run_at(&mut s, &i, mode::WORLD_LIST, 0, false);
        assert_eq!(s.menu_skip, 0);

        let mut i20 = i.clone();
        i20.player_list_count = 20;
        let mut s = MenuState::default();
        let _ = run_at(&mut s, &i20, mode::WORLD_LIST, 6, false);
        assert_eq!(s.menu_skip, 5, "PlayerList.Count 20 keeps the page at 5");
    }

    #[test]
    fn world_list_row_picks_the_world_and_back_returns_to_the_multiplayer_screen() {
        let mut i = keyed();
        i.world_list = worlds(10);
        let mut s = MenuState { menu_skip: 5, ..MenuState::default() };
        let f = run_at(&mut s, &i, mode::WORLD_LIST, 2, false);
        assert_eq!(s.selected_world, 7);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(9)));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::WORLD_LIST, 7, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(6)));
        assert!(f.events.contains(&MenuEvent::PlaySound(11)));
    }

    /// Vanilla throws when `WorldList[row + menuSkip]` is past the list: the port shows an empty row and a click on it does nothing.
    #[test]
    fn mode_8_rows_past_the_list_are_empty_and_a_click_on_one_does_nothing() {
        let mut i = keyed();
        i.world_list = worlds(3);
        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::WORLD_LIST, -1, false);
        assert_eq!(f.items.items[2].text.as_deref(), Some("World 2"));
        for row in 3..7 {
            assert!(f.items.items[row].text.is_none(), "row {row} is empty");
        }
        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::WORLD_LIST, 5, false);
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::SetMenuMode(_))));
        assert_eq!(s.selected_world, 0);
        // A stale delete page with a picked index past the list erases nothing.
        let mut s = MenuState { selected_world: 9, ..MenuState::default() };
        let f = run_at(&mut s, &i, mode::WORLD_DELETE, 1, false);
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::EraseWorld(_))));
    }

    #[test]
    fn world_delete_erases_the_picked_world_and_no_keeps_the_back_flag() {
        let mut i = keyed();
        i.world_list = worlds(4);
        let mut s = MenuState { selected_world: 2, ..MenuState::default() };
        let f = run_at(&mut s, &i, mode::WORLD_DELETE, 1, false);
        assert!(f.events.contains(&MenuEvent::EraseWorld(2)));
        assert_eq!(f.items.items[0].text.as_deref(), Some("Delete World 2?"));
        assert!(f.events.contains(&MenuEvent::SetMenuMode(6)));

        let mut s = MenuState { selected_world: 2, ..MenuState::default() };
        let f = run_at(&mut s, &i, mode::WORLD_DELETE, 2, false);
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::EraseWorld(_))));
        assert!(f.events.contains(&MenuEvent::SetMenuMode(6)));
    }

    #[test]
    fn credits_back_returns_to_the_main_menu() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::CREDITS, -1, true);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(0)));
        assert_eq!(f.items.items[0].scale, 0.9);
        assert_eq!(f.chain_count, 1);
    }
}
