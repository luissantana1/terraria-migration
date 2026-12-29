//! The main menu's modes, part 3 (plan 70, 8g1c): the connect waits (10, 100), the main buttons (0), the character select (1)
//! and the character options (2). `Main.cs` 49991-50234, in vanilla's else-if order (10 with the client loop, 100, 0, 1, 2).
//!
//! Every mode change, sound, network write, world or session reset and screen change is a [`MenuEvent`]. The appearance the
//! screens edit (`PendingPlayer`) and the colour `selColor` are client-kept UI state ([`crate::menu::PendingAppearance`],
//! [`crate::menu::MenuState`]); the random draws of the randomize button come from the caller's [`MenuRandom`].
//!
//! Vanilla differences (listed in the plan 70 status):
//! - In the place of the Workshop button (`SocialAPI.Workshop != null`) and the resource packs button (its `else` branch), row 3, stands
//!   the port's own Mods (user, 2026-12-27; plan 82, 14e-1). The other rows are vanilla's.
//! - The Workshop hub (`UIWorkshopHub`) is not built (decision 130).

use crate::menu::{mode, FrameCtx, MenuDraw, MenuEvent, MenuHook, MenuRandom, PendingAppearance, Rgba};
use crate::menu_flow::hit;

/// `PlayerVariantID.Sets.VariantOrderMale` and `VariantOrderFemale` (`ID/PlayerVariantID.cs` 13 and 15).
pub(crate) const VARIANT_ORDER_MALE: [i32; 6] = [0, 1, 2, 3, 8, 10];
pub(crate) const VARIANT_ORDER_FEMALE: [i32; 6] = [4, 5, 6, 7, 9, 11];
/// `PlayerVariantID.Count` (`ID/PlayerVariantID.cs` 42).
pub(crate) const PLAYER_VARIANT_COUNT: i32 = 12;

/// Runs the branch of the current `menuMode` for this part. Returns `false` when the mode is not one of these.
pub(crate) fn run(ctx: &mut FrameCtx) -> bool {
    let m = ctx.state.menu_mode;
    if m == mode::CONNECT || (m == mode::MAIN && ctx.input.client_loop_running) {
        connect_wait(ctx, true);
    } else if m == mode::CONNECT_WAIT {
        connect_wait(ctx, false);
    } else if m == mode::MAIN {
        main_buttons(ctx);
    } else if m == mode::MODS {
        mods_page(ctx);
    } else if m == mode::CHARACTER_SELECT {
        character_select(ctx);
    } else if m == mode::CHARACTER_OPTIONS {
        character_options(ctx);
    } else {
        return false;
    }
    true
}

/// `Main.cs` 49991-50006: mode 10 (with tips, `gameTips.Update()` and `Draw()`) and mode 100 (no tips): the status line,
/// one row, no button.
fn connect_wait(ctx: &mut FrameCtx, tips: bool) {
    ctx.items.count = 1;
    let status = ctx.state.status_text.clone();
    ctx.item(0).text = Some(status);
    ctx.item(0).active = true;
    ctx.items.y_start = 300;
    if tips {
        ctx.events.push(MenuEvent::GameTipsUpdate);
        ctx.draws.push(MenuDraw::Hook(MenuHook::GameTipsDraw));
    }
}

/// One main button: its text row and its click. The click compares `selectedMenu` with the row (no back button, as vanilla).
fn main_row(ctx: &mut FrameCtx, row: usize, text: String) -> bool {
    ctx.item(row).text = Some(text);
    ctx.state.selected_menu == row as i32
}

/// `Main.cs` 50007-50090: mode 0, the main buttons. The session resets (50027-50035) come first. Row 3 is
/// the port's own.
fn main_buttons(ctx: &mut FrameCtx) {
    ctx.events.push(MenuEvent::ResetMainMenuSession);
    ctx.set_net_mode(0);
    ctx.items.y_start = 220;
    ctx.items.spacing = 52;
    ctx.items.count = 7;

    // Single Player.
    let text = ctx.menu(12);
    if main_row(ctx, 0, text) {
        ctx.sound(10);
        ctx.events.push(MenuEvent::ClearPendingPlayerSelectCallbacks);
        ctx.set_mode(mode::CHARACTER_SELECT);
    }
    // Multiplayer hub.
    let text = ctx.menu(13);
    if main_row(ctx, 1, text) {
        ctx.sound(10);
        ctx.set_mode(mode::MULTIPLAYER_HUB);
    }
    // Achievements: a `MenuUI` screen (8g8g).
    let text = ctx.menu(131);
    if main_row(ctx, 2, text) {
        ctx.sound(10);
        ctx.set_mode(mode::MENU_UI_STATE);
        ctx.events.push(MenuEvent::OpenMenuUiScreen("achievements"));
    }
    if main_row(ctx, 3, "Mods".into()) {
        ctx.sound(10);
        ctx.set_mode(mode::MODS);
    }
    // Settings (the language list's back target is 11, the options screen is 8g1f).
    let text = ctx.menu(14);
    if main_row(ctx, 4, text) {
        ctx.sound(10);
        ctx.set_mode(mode::LANGUAGE_BACK);
    }
    // Credits.
    let text = ctx.lang("UI.Credits");
    if main_row(ctx, 5, text) {
        ctx.sound(10);
        ctx.set_mode(mode::CREDITS);
        ctx.events.push(MenuEvent::ActivateCreditsRoll);
    }
    // Exit.
    let text = ctx.menu(15);
    if main_row(ctx, 6, text) {
        ctx.events.push(MenuEvent::QuitGame);
    }
}

/// The Mods menu: alone or with others, with the characters and worlds of games with mods; Manage Mods; Mod Settings; the controls of such games; Back.
fn mods_page(ctx: &mut FrameCtx) {
    ctx.events.push(MenuEvent::ResetMainMenuSession);
    ctx.set_net_mode(0);
    ctx.items.y_start = 220;
    ctx.items.spacing = 52;
    ctx.items.count = 6;
    let (alone, others) = (format!("Modded {}", ctx.menu(12)), format!("Modded {}", ctx.menu(13)));
    let rows = [(alone, "mods_play"), (others, "mods_multiplayer"), ("Manage Mods".into(), "mods_manage"), ("Mod Settings".into(), "mods_settings"), ("Controls".into(), "mods_controls")];
    for (row, (text, screen)) in rows.into_iter().enumerate() {
        if main_row(ctx, row, text) {
            ctx.sound(10);
            ctx.set_mode(mode::MENU_UI_STATE);
            ctx.events.push(MenuEvent::OpenMenuUiScreen(screen));
        }
    }
    let back = ctx.menu(5);
    ctx.item(5).text = Some(back);
    if hit(ctx, 5) {
        ctx.sound(11);
        ctx.set_mode(mode::MAIN);
    }
}

/// `Main.cs` 50091-50093: mode 1, `OpenCharacterSelectUI()`: the mode becomes 888 and the character select screen opens.
pub(crate) fn character_select(ctx: &mut FrameCtx) {
    ctx.set_mode(mode::MENU_UI_STATE);
    ctx.events.push(MenuEvent::OpenMenuUiScreen("character_select"));
}

/// `Main.cs` 50094-50234: mode 2, the character options (the rows of the appearance pickers, the sex, the difficulty, the name,
/// the random button and Back).
fn character_options(ctx: &mut FrameCtx) {
    ctx.layout.show_character_preview = true;
    let sel = ctx.state.selected_menu;

    // The picker rows open the pickers with the matching colour in `selColor` (their order is vanilla's four ifs).
    if sel == 0 {
        ctx.set_mode(mode::HAIR_STYLE);
        ctx.sound(10);
        ctx.state.sel_color = ctx.state.pending.hair_color;
    }
    if sel == 1 {
        ctx.set_mode(mode::EYE_COLOR);
        ctx.sound(10);
        ctx.state.sel_color = ctx.state.pending.eye_color;
    }
    if sel == 2 {
        ctx.set_mode(mode::SKIN_COLOR);
        ctx.sound(10);
        ctx.state.sel_color = ctx.state.pending.skin_color;
    }
    if sel == 3 {
        ctx.set_mode(mode::CLOTHING);
        ctx.sound(10);
    }

    let texts = [18, 19, 20, 21];
    for (row, index) in texts.iter().enumerate() {
        let t = ctx.menu(*index);
        ctx.item(row).text = Some(t);
    }
    ctx.items.y_start = 220;
    for n in 0..9 {
        ctx.item(n).scale = if n < 6 { 0.75 } else { 0.9 };
    }
    ctx.items.spacing = 38;
    ctx.item(6).y_offset = 6;
    ctx.item(7).y_offset = 12;
    ctx.item(8).y_offset = 18;
    ctx.layout.aux_x = ctx.input.screen_width / 2 - 16;
    ctx.layout.aux_y = 176;

    // Sex: the text is read before the click toggles it (vanilla order).
    let male_text = if ctx.state.pending.male { ctx.menu(22) } else { ctx.menu(23) };
    ctx.item(4).text = Some(male_text);
    if sel == 4 {
        if ctx.state.pending.male {
            ctx.sound(20);
            ctx.state.pending.male = false;
        } else {
            ctx.sound(1);
            ctx.state.pending.male = true;
        }
    }

    // Difficulty: the text and the style (the icon) for 1 and 2.
    match ctx.state.pending.difficulty {
        2 => {
            let t = ctx.menu(24);
            ctx.item(5).text = Some(t);
            ctx.item(5).style = 2;
        }
        1 => {
            let t = ctx.menu(25);
            ctx.item(5).text = Some(t);
            ctx.item(5).style = 1;
        }
        _ => {
            let t = ctx.menu(26);
            ctx.item(5).text = Some(t);
        }
    }
    if sel == 5 {
        ctx.sound(10);
        ctx.set_mode(mode::DIFFICULTY);
    }
    if sel == 7 {
        randomize_appearance(ctx);
    }

    let t = ctx.menu(27);
    ctx.item(7).text = Some(t);
    let t = ctx.menu(28);
    ctx.item(6).text = Some(t);
    let t = ctx.menu(5);
    ctx.item(8).text = Some(t);
    ctx.items.count = 9;

    if hit(ctx, 8) {
        ctx.sound(11);
        ctx.set_mode(mode::CHARACTER_SELECT);
    } else if sel == 6 {
        ctx.sound(10);
        ctx.state.pending.name = String::new();
        ctx.set_mode(mode::CHARACTER_NAME);
        ctx.events.push(MenuEvent::ClearTextInput);
    }
}

/// `randColor()` (`Main.cs` 48976-48986): one colour of the random button. The loop keeps drawing while
/// the three channels sum to 150 or less, as vanilla's `while (num + num3 + num2 <= 150)`.
pub(crate) fn rand_color(rng: &mut dyn MenuRandom) -> Rgba {
    let (mut r, mut g, mut b) = (0i32, 0i32, 0i32);
    while r + b + g <= 150 {
        r = rng.next_max(256);
        g = rng.next_max(256);
        b = rng.next_max(256);
    }
    [r as u8, g as u8, b as u8, 255]
}

/// The random button (`Main.cs` 50184-50205): the hair, the colours and the skin, the sex from the hair, and the skin variant.
/// The draws are in vanilla's order. The sound is 12.
fn randomize_appearance(ctx: &mut FrameCtx) {
    ctx.sound(12);
    let rng: &mut dyn MenuRandom = &mut *ctx.rng;
    let p = &mut ctx.state.pending;

    p.hair = rng.next_max(51);
    p.eye_color = rand_color(rng);
    while p.eye_color[0] as u32 + p.eye_color[1] as u32 + p.eye_color[2] as u32 > 300 {
        p.eye_color = rand_color(rng);
    }
    p.hair_color = rand_color(rng);
    p.pants_color = rand_color(rng);
    p.shirt_color = rand_color(rng);
    p.shoe_color = rand_color(rng);
    p.skin_color = rand_color(rng);

    // The skin tone: a scale of 0.6 to 1.0 (`num13`), applied to the three channels of a fixed range.
    let mut tone = rng.next_range(60, 120) as f32 * 0.01f32;
    if tone > 1.0f32 {
        tone = 1.0f32;
    }
    p.skin_color[0] = (rng.next_range(240, 255) as f32 * tone) as u8;
    p.skin_color[1] = (rng.next_range(110, 140) as f32 * tone) as u8;
    p.skin_color[2] = (rng.next_range(75, 110) as f32 * tone) as u8;

    p.under_shirt_color = rand_color(rng);
    let num14 = p.hair + 1;
    p.male = !matches!(num14, 5 | 6 | 7 | 10 | 12 | 19 | 22 | 23 | 26 | 27 | 30 | 33);
    p.skin_variant = rng.next_max(PLAYER_VARIANT_COUNT);
}

/// Cycles the skin variant through the sex's order (`CycleClothingStyle`, `Main.cs` 53500-53550), skipping the invalid
/// variants 10 and 11. Used by the clothing screen (mode 20, `menu_modes_d`).
pub(crate) fn cycle_clothing_style(p: &mut PendingAppearance) {
    cycle_inner(p);
    while !is_valid_player_style(p) {
        cycle_inner(p);
    }
}

fn is_valid_player_style(p: &PendingAppearance) -> bool {
    // `(uint)(skinVariant - 10) <= 1u`: 10 and 11 are not valid.
    !(p.skin_variant == 10 || p.skin_variant == 11)
}

fn cycle_inner(p: &mut PendingAppearance) {
    let order: &[i32; 6] = if p.male { &VARIANT_ORDER_MALE } else { &VARIANT_ORDER_FEMALE };
    let mut num = 0usize;
    for (i, v) in order.iter().enumerate() {
        if *v == p.skin_variant {
            num = i;
            break;
        }
    }
    p.skin_variant = if num == order.len() - 1 { order[0] } else { order[num + 1] };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::tests::{input, TestRng};
    use crate::menu::{menu_frame, MenuEvent, MenuFrame, MenuInput, MenuState};

    fn run_at(state: &mut MenuState, i: &MenuInput, mode_value: i32, selected: i32, back: bool) -> MenuFrame {
        state.menu_mode = mode_value;
        state.selected_menu = selected;
        let mut i = i.clone();
        i.back_button_in_use = back;
        menu_frame(state, &i, &mut TestRng::default())
    }

    #[test]
    fn connect_wait_mode_10_has_tips_and_mode_100_has_none() {
        let mut s = MenuState { status_text: "Connecting".into(), ..MenuState::default() };
        let f = run_at(&mut s, &input(), mode::CONNECT, -1, false);
        assert_eq!(f.items.count, 1);
        assert_eq!(f.items.y_start, 300);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Connecting"));
        assert!(f.events.contains(&MenuEvent::GameTipsUpdate));
        assert!(f.draws.contains(&MenuDraw::Hook(MenuHook::GameTipsDraw)));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::CONNECT_WAIT, -1, false);
        assert!(!f.events.contains(&MenuEvent::GameTipsUpdate));
        assert_eq!(f.unhandled_mode, None);
    }

    #[test]
    fn main_mode_with_a_running_client_loop_shows_the_connect_wait() {
        let mut s = MenuState::default();
        let mut i = input();
        i.client_loop_running = true;
        let f = run_at(&mut s, &i, mode::MAIN, -1, false);
        assert_eq!(f.items.count, 1, "the connect wait, not the main buttons");
        assert!(f.events.contains(&MenuEvent::GameTipsUpdate));
    }

    #[test]
    fn main_buttons_have_mods_in_the_place_of_the_workshop() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::MAIN, -1, false);
        assert_eq!(f.items.count, 7, "vanilla's num5");
        let texts: Vec<Option<&str>> = f.items.items[..7].iter().map(|r| r.text.as_deref()).collect();
        assert_eq!(texts, [Some("Single Player"), Some("Multiplayer"), Some("Achievements"), Some("Mods"), Some("Settings"), Some("Credits"), Some("Exit")]);
        let offsets: Vec<i32> = f.items.items[..7].iter().map(|r| r.y_offset).collect();
        assert_eq!(offsets, [0; 7]);
        let mut s2 = MenuState::default();
        let f2 = run_at(&mut s2, &input(), mode::MAIN, 3, false);
        assert!(f2.events.contains(&MenuEvent::SetMenuMode(mode::MODS)));
        // And its page.
        let mut page = |row, back| run_at(&mut MenuState::default(), &input(), mode::MODS, row, back).events;
        assert!(page(0, false).contains(&MenuEvent::OpenMenuUiScreen("mods_play")) && page(2, false).contains(&MenuEvent::OpenMenuUiScreen("mods_manage")));
        assert!(page(1, false).contains(&MenuEvent::OpenMenuUiScreen("mods_multiplayer")) && page(3, false).contains(&MenuEvent::OpenMenuUiScreen("mods_settings")));
        assert!(page(4, false).contains(&MenuEvent::OpenMenuUiScreen("mods_controls")));
        assert!(page(5, false).contains(&MenuEvent::SetMenuMode(mode::MAIN)) && page(-1, true).contains(&MenuEvent::SetMenuMode(mode::MAIN)));
        assert!(f.events.contains(&MenuEvent::ResetMainMenuSession));
        assert!(f.events.contains(&MenuEvent::SetNetMode(0)));
        assert_eq!(f.items.y_start, 220);
        assert_eq!(f.items.spacing, 52);
    }

    #[test]
    fn main_button_clicks_route_to_their_modes() {
        // Row 0 (Single Player): sound 10, the callbacks reset, mode 1.
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::MAIN, 0, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(1)));
        assert!(f.events.contains(&MenuEvent::PlaySound(10)));
        assert!(f.events.contains(&MenuEvent::ClearPendingPlayerSelectCallbacks));

        // Row 1 (Multiplayer hub): mode 12.
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::MAIN, 1, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(12)));

        // Row 2 (Achievements): mode 888 and the screen.
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::MAIN, 2, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(888)));
        assert!(f.events.contains(&MenuEvent::OpenMenuUiScreen("achievements")));

        // Row 4 (Settings; row 3 is Mods): mode 11.
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::MAIN, 4, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(11)));

        // Row 5 (Credits): mode 3000 and the roll.
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::MAIN, 5, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(3000)));
        assert!(f.events.contains(&MenuEvent::ActivateCreditsRoll));

        // Row 6 (Exit): the quit request, no mode change.
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::MAIN, 6, false);
        assert!(f.events.contains(&MenuEvent::QuitGame));
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::SetMenuMode(_))));
    }

    #[test]
    fn character_select_opens_the_menu_ui_screen_in_mode_888() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::CHARACTER_SELECT, -1, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(888)));
        assert!(f.events.contains(&MenuEvent::OpenMenuUiScreen("character_select")));
        assert!(f.draws.contains(&MenuDraw::Hook(MenuHook::MenuUiDraw)));
    }

    #[test]
    fn character_options_picker_rows_open_the_pickers_with_the_colour() {
        let mut s = MenuState::default();
        s.pending.hair_color = [10, 20, 30, 255];
        let f = run_at(&mut s, &input(), mode::CHARACTER_OPTIONS, 0, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(17)));
        assert_eq!(s.sel_color, [10, 20, 30, 255]);
        assert!(f.layout.show_character_preview);
        assert_eq!(f.layout.aux_x, 960 - 16);
        assert_eq!(f.layout.aux_y, 176);
    }

    #[test]
    fn character_options_sex_toggles_and_reads_the_old_text() {
        let mut s = MenuState::default();
        s.pending.male = true;
        let f = run_at(&mut s, &input(), mode::CHARACTER_OPTIONS, 4, false);
        assert!(!s.pending.male);
        assert!(f.events.contains(&MenuEvent::PlaySound(20)));
        assert_eq!(f.items.items[4].text.as_deref(), Some("Male"), "the text is the value before the click");
        let f = run_at(&mut s, &input(), mode::CHARACTER_OPTIONS, 4, false);
        assert!(s.pending.male);
        assert!(f.events.contains(&MenuEvent::PlaySound(1)));
    }

    #[test]
    fn character_options_back_and_name_rows() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::CHARACTER_OPTIONS, 8, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(1)));
        assert!(f.events.contains(&MenuEvent::PlaySound(11)));

        let mut s = MenuState::default();
        s.pending.name = "Old".into();
        let f = run_at(&mut s, &input(), mode::CHARACTER_OPTIONS, 6, false);
        assert_eq!(s.pending.name, "");
        assert!(f.events.contains(&MenuEvent::SetMenuMode(3)));
        assert!(f.events.contains(&MenuEvent::ClearTextInput));
    }

    #[test]
    fn character_options_back_button_consumes_as_row_eight() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::CHARACTER_OPTIONS, -1, true);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(1)));
    }

    #[test]
    fn character_options_difficulty_text_and_style() {
        let mut s = MenuState::default();
        s.pending.difficulty = 2;
        let f = run_at(&mut s, &input(), mode::CHARACTER_OPTIONS, -1, false);
        assert_eq!(f.items.items[5].text.as_deref(), Some("Master"));
        assert_eq!(f.items.items[5].style, 2);
        s.pending.difficulty = 0;
        let f = run_at(&mut s, &input(), mode::CHARACTER_OPTIONS, -1, false);
        assert_eq!(f.items.items[5].text.as_deref(), Some("Classic"));
        assert_eq!(f.items.items[5].style, 0);
    }

    #[test]
    fn character_options_difficulty_row_opens_the_list() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::CHARACTER_OPTIONS, 5, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(222)));
    }

    #[test]
    fn rand_color_keeps_drawing_while_the_sum_is_low() {
        // The first draw triple (0, 0, 0) sums to 0, so vanilla draws again; the counting rng gives 1, 2, 3 (sum 6, low), then
        // 4, 5, 6 (sum 15, low) ... the loop ends only when a triple sums above 150. The counting rng grows, so it ends.
        let mut rng = TestRng::default();
        let c = rand_color(&mut rng);
        assert_eq!(c[3], 255);
        let sum = c[0] as i32 + c[1] as i32 + c[2] as i32;
        assert!(sum > 150, "the last triple is above the threshold, got {sum}");
    }

    #[test]
    fn randomize_draws_in_vanilla_order_and_sets_sex_from_hair() {
        // With the counting rng, hair = 1 % 51 = 1 (first draw is next_max(51) with k = 1).
        let mut s = MenuState::default();
        let f = run_at(&mut s, &input(), mode::CHARACTER_OPTIONS, 7, false);
        assert!(f.events.contains(&MenuEvent::PlaySound(12)));
        assert_eq!(s.pending.hair, 1);
        assert!(s.pending.skin_variant < PLAYER_VARIANT_COUNT);
        // hair + 1 = 2: not in the female list, so male.
        assert!(s.pending.male);
    }

    #[test]
    fn cycle_clothing_style_skips_invalid_variants() {
        let mut p = PendingAppearance { male: true, skin_variant: 8, ..PendingAppearance::default() };
        cycle_clothing_style(&mut p);
        assert_eq!(p.skin_variant, 0, "8 -> 10 is invalid, so the cycle goes on to 0");

        let mut p = PendingAppearance { male: false, skin_variant: 4, ..PendingAppearance::default() };
        cycle_clothing_style(&mut p);
        assert_eq!(p.skin_variant, 5);
        let mut p = PendingAppearance { male: false, skin_variant: 9, ..PendingAppearance::default() };
        cycle_clothing_style(&mut p);
        assert_eq!(p.skin_variant, 4, "9 -> 11 is invalid, so the cycle wraps to 4");
    }
}
