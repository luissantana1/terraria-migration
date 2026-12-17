//! The main menu's modes, part 4 (plan 70, 8g1d): the difficulty list (222), the clothing screen (20), the hair and colour pickers
//! (17, 18, 19, 21, 22, 23, 24), the character name box (3), the no-branch mode (4) and the delete confirmation (5).
//! `Main.cs` 50235-50549, in vanilla's else-if order (222, 20, 17, 18, 19, 21, 22, 23, 24, 3, 4 and 5).
//!
//! Mode 4 has no branch: vanilla's `menuMode != 4` guard skips the rest of the chain for it, so this part reports it as handled
//! and draws nothing. The name box (3) is a plain text box (decision 127; the keyboard is dropped): the caller types the name,
//! and the result is the naming part (8g2h). Every mode change, sound and host write is a [`MenuEvent`].

use crate::menu::{mode, FrameCtx, MenuEvent, PendingAppearance, Rgba};
use crate::menu_flow::hit;
use crate::menu_modes_c::cycle_clothing_style;

/// The run of this part's branches. Returns `false` when the mode is not one of them.
pub(crate) fn run(ctx: &mut FrameCtx) -> bool {
    let m = ctx.state.menu_mode;
    if m == mode::DIFFICULTY {
        difficulty(ctx);
    } else if m == mode::CLOTHING {
        clothing(ctx);
    } else if m == mode::HAIR_STYLE {
        hair_style(ctx);
    } else if m == mode::EYE_COLOR {
        colour_picker(ctx, Field::Eye, 39, mode::CHARACTER_OPTIONS);
    } else if m == mode::SKIN_COLOR {
        colour_picker(ctx, Field::Skin, 40, mode::CHARACTER_OPTIONS);
    } else if m == mode::SHIRT_COLOR {
        colour_picker(ctx, Field::Shirt, 41, mode::CLOTHING);
    } else if m == mode::UNDERSHIRT_COLOR {
        colour_picker(ctx, Field::UnderShirt, 42, mode::CLOTHING);
    } else if m == mode::PANTS_COLOR {
        colour_picker(ctx, Field::Pants, 43, mode::CLOTHING);
    } else if m == mode::SHOE_COLOR {
        colour_picker(ctx, Field::Shoe, 44, mode::CLOTHING);
    } else if m == mode::CHARACTER_NAME {
        name_box(ctx);
    } else if m == mode::NO_BRANCH {
        // `else if (menuMode != 4)`: nothing is drawn and nothing is written.
    } else if m == mode::DELETE_CHARACTER {
        delete_character(ctx);
    } else {
        return false;
    }
    true
}

/// The appearance field a colour picker edits (`PendingPlayer.*Color = selColor`).
#[derive(Clone, Copy)]
enum Field {
    Eye,
    Skin,
    Shirt,
    UnderShirt,
    Pants,
    Shoe,
}

fn set_field(p: &mut PendingAppearance, field: Field, colour: Rgba) {
    match field {
        Field::Eye => p.eye_color = colour,
        Field::Skin => p.skin_color = colour,
        Field::Shirt => p.shirt_color = colour,
        Field::UnderShirt => p.under_shirt_color = colour,
        Field::Pants => p.pants_color = colour,
        Field::Shoe => p.shoe_color = colour,
    }
}

/// `Main.cs` 50235-50291: mode 222, the difficulty list. The title depends on the focused row (`focusMenu`, the tail's state).
/// Rows 1 to 3 are classic, expert and master; the difficulty is written and the mode returns to 2. No back row.
fn difficulty(ctx: &mut FrameCtx) {
    let title_index = match ctx.state.focus_menu {
        3 => 29,
        2 => 30,
        1 => 31,
        _ => 32,
    };
    let t = ctx.menu(title_index);
    ctx.item(0).text = Some(t);
    ctx.items.spacing = 50;
    ctx.item(1).y_offset = 25;
    ctx.item(2).y_offset = 25;
    ctx.item(3).y_offset = 25;
    ctx.item(0).active = true;
    let t = ctx.menu(26);
    ctx.item(1).text = Some(t);
    let t = ctx.menu(25);
    ctx.item(2).text = Some(t);
    ctx.item(2).style = 1;
    let t = ctx.menu(24);
    ctx.item(3).text = Some(t);
    ctx.item(3).style = 2;
    ctx.items.count = 4;

    let sel = ctx.state.selected_menu;
    if sel == 1 {
        ctx.state.pending.difficulty = 0;
        ctx.set_mode(mode::CHARACTER_OPTIONS);
    } else if sel == 2 {
        ctx.set_mode(mode::CHARACTER_OPTIONS);
        ctx.state.pending.difficulty = 1;
    } else if sel == 3 {
        ctx.state.pending.difficulty = 2;
        ctx.set_mode(mode::CHARACTER_OPTIONS);
    }
}

/// `Main.cs` 50296-50345: mode 20, the clothing colours and the clothing style. Rows 0 to 3 open the four colour pickers
/// (with `selColor` set from the pending colour); row 4 cycles the clothing style; row 5 is Back (`flag5` too). The back
/// check comes after the colour rows, as in vanilla, so a back press in the same frame wins.
fn clothing(ctx: &mut FrameCtx) {
    ctx.layout.show_character_preview = true;
    let sel = ctx.state.selected_menu;
    if sel == 0 {
        ctx.set_mode(mode::SHIRT_COLOR);
        ctx.sound(10);
        ctx.state.sel_color = ctx.state.pending.shirt_color;
    }
    if sel == 1 {
        ctx.set_mode(mode::UNDERSHIRT_COLOR);
        ctx.sound(10);
        ctx.state.sel_color = ctx.state.pending.under_shirt_color;
    }
    if sel == 2 {
        ctx.set_mode(mode::PANTS_COLOR);
        ctx.sound(10);
        ctx.state.sel_color = ctx.state.pending.pants_color;
    }
    if sel == 3 {
        ctx.state.sel_color = ctx.state.pending.shoe_color;
        ctx.set_mode(mode::SHOE_COLOR);
        ctx.sound(10);
    }
    if hit(ctx, 5) {
        ctx.sound(11);
        ctx.set_mode(mode::CHARACTER_OPTIONS);
    }
    if sel == 4 {
        ctx.sound(12);
        cycle_clothing_style(&mut ctx.state.pending);
    }

    ctx.layout.aux_x = ctx.input.screen_width / 2 - 16;
    ctx.layout.aux_y = 210;
    ctx.items.y_start = 260;
    ctx.items.spacing = 50;
    ctx.items.count = 6;
    let texts = [33, 34, 35, 36, 127, 5];
    for (row, index) in texts.iter().enumerate() {
        let t = ctx.menu(*index);
        ctx.item(row).text = Some(t);
    }
    ctx.item(5).y_offset = 20;
}

/// `Main.cs` 50346-50379: mode 17, the hair style. The hair text shows the number (`hair + 1`); row 0 (or the second click
/// `selectedMenu2 == 0`, the left arrow) steps the style with the wrap at 51; row 2 is Back (mode 2).
fn hair_style(ctx: &mut FrameCtx) {
    ctx.layout.show_character_preview = true;
    ctx.layout.aux_x = ctx.input.screen_width / 2 - 16;
    ctx.layout.aux_y = 210;
    ctx.layout.show_colour_picker = true;
    ctx.layout.aux_y2 = 390;
    ctx.items.y_start = 260;
    ctx.items.spacing = 60;
    ctx.state.pending.hair_color = ctx.state.sel_color;
    ctx.items.count = 3;

    // Main.cs 50350-50352: `if (focusMenu == 0) Shortcuts.OPTIONS_BUTTON_SPECIALFEATURE = 9`.
    if ctx.state.focus_menu == 0 {
        ctx.shortcuts.push(crate::link_points::ShortcutsOut::OptionsButtonSpecialFeature(9));
    }
    let hair = ctx.state.pending.hair;
    let t = format!("{} {}", ctx.menu(37), hair + 1);
    ctx.item(0).text = Some(t);
    let t = ctx.menu(38);
    ctx.item(1).text = Some(t);
    ctx.item(1).active = true;
    ctx.item(2).y_offset = 150;
    ctx.item(1).y_offset = 10;
    let t = ctx.menu(5);
    ctx.item(2).text = Some(t);

    const HAIR_COUNT: i32 = 51;
    if ctx.state.selected_menu == 0 {
        ctx.sound(12);
        ctx.state.pending.hair += 1;
        if ctx.state.pending.hair >= HAIR_COUNT {
            ctx.state.pending.hair = 0;
        }
    } else if ctx.state.selected_menu2 == 0 {
        ctx.sound(12);
        ctx.state.pending.hair -= 1;
        if ctx.state.pending.hair < 0 {
            ctx.state.pending.hair = HAIR_COUNT - 1;
        }
    }
    if hit(ctx, 2) {
        ctx.set_mode(mode::CHARACTER_OPTIONS);
        ctx.sound(11);
    }
}

/// `Main.cs` 50380-50507: the eye, skin, shirt, undershirt, pants and shoe pickers. Each sets its colour from `selColor` every
/// frame, shows the picker bar at y 370 and the title `title_index`, and goes back to `back_mode` on row 2 (or the back button).
fn colour_picker(ctx: &mut FrameCtx, field: Field, title_index: usize, back_mode: i32) {
    ctx.layout.show_character_preview = true;
    ctx.layout.aux_x = ctx.input.screen_width / 2 - 16;
    ctx.layout.aux_y = 210;
    ctx.layout.show_colour_picker = true;
    ctx.layout.aux_y2 = 370;
    ctx.items.y_start = 240;
    ctx.items.spacing = 60;
    let colour = ctx.state.sel_color;
    set_field(&mut ctx.state.pending, field, colour);
    ctx.items.count = 3;

    ctx.item(0).text = Some(String::new());
    let t = ctx.menu(title_index);
    ctx.item(1).text = Some(t);
    ctx.item(1).active = true;
    ctx.item(2).y_offset = 170;
    ctx.item(1).y_offset = 10;
    let t = ctx.menu(5);
    ctx.item(2).text = Some(t);

    if hit(ctx, 2) {
        ctx.set_mode(back_mode);
        ctx.sound(11);
    }
}

/// `Main.cs` 50535-50539: mode 3, the name box. Vanilla opens the virtual keyboard here; 1.0 opens a plain text box with the
/// same title and the cancel to mode 2 (decision 127). The name is the caller's text.
fn name_box(ctx: &mut FrameCtx) {
    let title = ctx.menu(45);
    ctx.set_mode(mode::MENU_UI_STATE);
    ctx.events.push(MenuEvent::OpenNameEntry { title, cancel_mode: mode::CHARACTER_OPTIONS });
}

/// `Main.cs` 50540-50549: mode 5, the delete confirmation. The title names the selected character (the host's list). Row 1 is
/// Yes (the host deletes the files, decision 128), row 2 is No or the back button.
fn delete_character(ctx: &mut FrameCtx) {
    let name = ctx.input.selected_player_name.clone();
    let t = ctx.menu(46);
    ctx.item(0).text = Some(format!("{t} {name}?"));
    ctx.item(0).active = true;
    let t = ctx.menu(104);
    ctx.item(1).text = Some(t);
    let t = ctx.menu(105);
    ctx.item(2).text = Some(t);
    ctx.items.count = 3;

    if ctx.state.selected_menu == 1 {
        let index = ctx.state.selected_player;
        ctx.events.push(MenuEvent::ErasePlayer(index));
        ctx.sound(10);
        ctx.set_mode(mode::CHARACTER_SELECT);
    } else if hit(ctx, 2) {
        ctx.sound(11);
        ctx.set_mode(mode::CHARACTER_SELECT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::tests::{input, TestRng};
    use crate::menu::{menu_frame, MenuDraw, MenuFrame, MenuHook, MenuInput, MenuState};

    fn run_at(state: &mut MenuState, i: &MenuInput, mode_value: i32, selected: i32, back: bool) -> MenuFrame {
        state.menu_mode = mode_value;
        state.selected_menu = selected;
        let mut i = i.clone();
        i.back_button_in_use = back;
        menu_frame(state, &i, &mut TestRng::default())
    }

    #[test]
    fn difficulty_rows_set_the_difficulty_and_return() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::DIFFICULTY, 1, false);
        assert_eq!(s.pending.difficulty, 0);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(2)));
        assert_eq!(f.items.spacing, 50);
        assert_eq!(f.chain_count, 4);

        let mut s = MenuState::default();
        let _ = run_at(&mut s, &input(), mode::DIFFICULTY, 2, false);
        assert_eq!(s.pending.difficulty, 1);
        let mut s = MenuState::default();
        let _ = run_at(&mut s, &input(), mode::DIFFICULTY, 3, false);
        assert_eq!(s.pending.difficulty, 2);
    }

    #[test]
    fn difficulty_title_follows_the_focused_row() {
        let mut s = MenuState { focus_menu: 2, ..MenuState::default() };
        let f = run_at(&mut s, &input(), mode::DIFFICULTY, -1, false);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Expert info"));
        let mut s = MenuState { focus_menu: 9, ..MenuState::default() };
        let f = run_at(&mut s, &input(), mode::DIFFICULTY, -1, false);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Master info"));
        assert_eq!(f.items.items[3].style, 2);
    }

    #[test]
    fn clothing_colour_rows_open_the_pickers_with_their_colour() {
        let mut s = MenuState::default();
        s.pending.shirt_color = [1, 2, 3, 255];
        let _ = run_at(&mut s, &input(), mode::CLOTHING, 0, false);
        assert_eq!(s.sel_color, [1, 2, 3, 255]);
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::CLOTHING, 3, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(24)));
    }

    #[test]
    fn clothing_back_row_and_back_button_return_to_the_options() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::CLOTHING, 5, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(2)));
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::CLOTHING, -1, true);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(2)));
    }

    #[test]
    fn clothing_back_wins_over_a_colour_row_in_the_same_frame() {
        // Vanilla order: the row 0 click sets mode 21, then the back check (flag5) sets mode 2.
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::CLOTHING, 0, true);
        assert_eq!(f.mode_after_chain, 2);
    }

    #[test]
    fn clothing_style_row_cycles_the_skin_variant() {
        let mut s = MenuState::default();
        s.pending.male = true;
        s.pending.skin_variant = 0;
        let f = run_at(&mut s, &input(), mode::CLOTHING, 4, false);
        assert_eq!(s.pending.skin_variant, 1);
        assert!(f.events.contains(&MenuEvent::PlaySound(12)));
    }

    #[test]
    fn hair_style_steps_with_wrap_and_shows_the_number() {
        let mut s = MenuState::default();
        s.pending.hair = 50;
        let f = run_at(&mut s, &input(), mode::HAIR_STYLE, 0, false);
        assert_eq!(s.pending.hair, 0, "wraps past 50");
        // The label is read before the click (vanilla order), so it shows the value the frame started with.
        assert_eq!(f.items.items[0].text.as_deref(), Some("Hair 51"));
        assert!(f.layout.show_colour_picker);
        assert_eq!(f.layout.aux_y2, 390);
        assert_eq!(f.items.spacing, 60);

        let mut s = MenuState::default();
        s.pending.hair = 0;
        s.selected_menu2 = 0;
        let _ = run_at(&mut s, &input(), mode::HAIR_STYLE, -1, false);
        assert_eq!(s.pending.hair, 50, "the left arrow wraps below 0");
    }

    #[test]
    fn colour_pickers_write_their_field_each_frame() {
        let mut s = MenuState { sel_color: [9, 8, 7, 255], ..MenuState::default() };
        let f = run_at(&mut s, &input(), mode::EYE_COLOR, -1, false);
        assert_eq!(s.pending.eye_color, [9, 8, 7, 255]);
        assert!(f.layout.show_colour_picker);
        assert_eq!(f.layout.aux_y2, 370);
        assert_eq!(f.items.y_start, 240);
        assert_eq!(f.items.items[1].text.as_deref(), Some("Eye colour"));
        assert_eq!(f.items.items[2].text.as_deref(), Some("Back"));

        let mut s = MenuState { sel_color: [1, 1, 1, 255], ..MenuState::default() };
        let f = run_at(&mut s, &input(), mode::SHOE_COLOR, 2, false);
        assert_eq!(s.pending.shoe_color, [1, 1, 1, 255]);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(20)));
    }

    #[test]
    fn skin_and_eye_pickers_go_back_to_the_options() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::SKIN_COLOR, 2, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(2)));
    }

    #[test]
    fn name_box_opens_a_plain_text_box_in_mode_888() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::CHARACTER_NAME, -1, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(888)));
        assert!(f.events.contains(&MenuEvent::OpenNameEntry { title: "Name your character".into(), cancel_mode: 2 }));
        assert!(f.draws.contains(&MenuDraw::Hook(MenuHook::MenuUiDraw)));
    }

    #[test]
    fn mode_four_draws_nothing_and_is_handled() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::NO_BRANCH, -1, false);
        assert_eq!(f.unhandled_mode, None);
        assert_eq!(f.items.count, 0);
        assert_eq!(f.mode_after_chain, 4);
    }

    #[test]
    fn delete_names_the_player_and_yes_erases_the_selected_index() {
        let mut s = MenuState { selected_player: 3, ..MenuState::default() };
        let i = MenuInput { selected_player_name: "Ann".into(), ..input() };
        let f = run_at(&mut s, &i, mode::DELETE_CHARACTER, -1, false);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Delete Ann?"));
        assert_eq!(f.items.count, 3);

        let f = run_at(&mut s, &i, mode::DELETE_CHARACTER, 1, false);
        assert!(f.events.contains(&MenuEvent::ErasePlayer(3)));
        assert!(f.events.contains(&MenuEvent::SetMenuMode(1)));
    }

    #[test]
    fn delete_no_and_back_return_without_erasing() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::DELETE_CHARACTER, 2, false);
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::ErasePlayer(_))));
        assert!(f.events.contains(&MenuEvent::PlaySound(11)));
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::DELETE_CHARACTER, -1, true);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(1)));
    }

}

#[cfg(test)]
mod shortcut_tests {
    use super::*;
    use crate::link_points::ShortcutsOut;
    use crate::menu::tests::{input, TestRng};
    use crate::menu::{menu_frame, MenuFrame, MenuInput, MenuState};

    fn run_at(state: &mut MenuState, i: &MenuInput, mode_value: i32, selected: i32) -> MenuFrame {
        state.menu_mode = mode_value;
        state.selected_menu = selected;
        menu_frame(state, i, &mut TestRng::default())
    }

    /// `if (focusMenu == 0) Shortcuts.OPTIONS_BUTTON_SPECIALFEATURE = 9` (Main.cs 50350-50352) in mode 17 only.
    #[test]
    fn hair_style_writes_special_feature_9_when_row_0_is_focused() {
        let mut s = MenuState { focus_menu: 0, ..MenuState::default() };
        let f = run_at(&mut s, &input(), mode::HAIR_STYLE, -1);
        assert_eq!(f.shortcuts, vec![ShortcutsOut::OptionsButtonSpecialFeature(9)]);

        let mut s = MenuState { focus_menu: 1, ..MenuState::default() };
        let f = run_at(&mut s, &input(), mode::HAIR_STYLE, -1);
        assert!(f.shortcuts.is_empty());
    }
}
