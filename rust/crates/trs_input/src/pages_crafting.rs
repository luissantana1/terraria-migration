//! The gamepad link pages of the crafting windows (plan 71, step 9, sub-step 9c5): page 9 craft small (`UILinksInitializer.cs`
//! 1158-1307, cp11), page 10 craft big (1308-1386, cp12) and page 24 new crafting (1954-1964, uILinkPage8).
//!
//! The pages read the recipe counts and the focus from [`LinkHost`] (`main_num_available_recipes`, `main_focus_recipe`), the
//! scroll (`Main.recStart`) from `MainState::rec_start` (the caller keeps `LinkFacts::rec_start` equal), and the quick craft
//! of page 10 from [`LinkHost::try_quick_crafting`]. The texts are attached by each builder (the 9c4a2 pattern).
//!
//! Vanilla quirk kept: page 10's point text calls `TryQuickCrafting(22000, id)` with the point's absolute id as the offset
//! (cs 1318), so `num = recStart + id` is at least 22000 and the quick craft hint never shows. The port does the same.
//!
//! Vanilla differences: none intended.

use crate::links_initializer::{corner_wrap_from_left_to_right, LinkHost, SOUND_SLIDER};
use crate::pages_containers::{
    command, context_text, craft_slot_text, page_line, pip_or_craft_late_text, point_text, ref_item_text, RefItem,
};
use crate::pages_inventory_text::{inventory_line, mouse_left_text};
use crate::pages_inventory::link_host;
use crate::ui_link::{LinkEnv, UILinkPage, UILinkPoint};

// ----- page 9 craft small (cs 1158-1307, cp11) -----

/// `cp11.LinkMap[1500].OnSpecialInteracts` (cs 1169): the guide item's instructions (context 7).
fn guide_point_text(h: &mut LinkHost, _id: i32) -> String {
    ref_item_text(h, RefItem::Guide, 7)
}

/// `cp11.LinkMap[11001].OnSpecialInteracts`: "Crafting Window Style" on MouseRight (`UI.ToggleClassicGrid`).
fn classic_grid_point_text(h: &mut LinkHost, _id: i32) -> String {
    command(h, "UI.ToggleClassicGrid", &["MouseRight"])
}

/// `cp11.LinkMap[1501].OnSpecialInteracts` (cs 1249): the craft slot's instructions.
fn craft_slot_point_text(h: &mut LinkHost, _id: i32) -> String {
    craft_slot_text(h)
}

/// `cp11.UpdateEvent` (cs 1171-1248): the classic grid's left side, the point moves when the current point is out of the
/// grid, and the rows of the 1500 grid (the ingredients count, at least 2 more with a recipe).
fn craft_small_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (classic, banners, guide, in_pip, chest_ui, override_pt, avail, ingredients) = {
        let h = link_host(env);
        let sc = h.shortcuts.borrow();
        (
            h.facts.craft_grid_classic,
            h.facts.any_available_banners,
            h.facts.in_guide_craft_menu,
            h.facts.in_pip_crafting,
            h.facts.chest_or_shop_ui_visible,
            h.facts.override_point,
            h.main_num_available_recipes(),
            sc.craft_current_ingredients_count,
        )
    };
    // cs 1173: the left side of the page (classic grid and a recipe, or the guide menu).
    let flag2 = avail > 0 || guide;
    page.page_on_left = if classic && flag2 { 10 } else { 8 };
    // cs 1174-1180: at least two more rows than the ingredients when a recipe exists.
    let mut num39 = ingredients;
    let mut num40 = num39;
    if avail > 0 {
        num40 += 2;
    }
    if num39 < num40 {
        num39 = num40;
    }
    // cs 1181-1200: the point moves out of the grid when the navigator has no override.
    if override_pt == -1 {
        let cur = page.current_point;
        if cur == 11003 {
            if guide {
                env.change_point(1501);
            }
        } else if cur != 11001 {
            if cur == 11002 {
                if !banners || guide {
                    env.change_point(11001);
                }
            } else if cur == 1500 {
                if !guide {
                    env.change_point(1501);
                }
            } else if cur > 1500 + num39 {
                env.change_point(1500);
            }
        }
    }
    let (num41, num42, num43) = if flag2 { (1501, 1502, 1503) } else { (-1, -1, -1) };
    let flag3 = !chest_ui;
    // cs 1205-1222: the rows 1501.. (the first is 1500's neighbour).
    for i in 1..num39 {
        let id = 1500 + i;
        page.link_map[id].left = id - 1;
        page.link_map[id].right = if i == num39 - 2 { -4 } else { id + 1 };
        if i >= 2 {
            page.link_map[id].up = if guide {
                1500
            } else if flag3 {
                11003
            } else {
                -1
            };
            page.link_map[id].down = if flag3 {
                -1
            } else if i >= 3 && banners {
                11002
            } else {
                11001
            };
        }
    }
    // cs 1223-1247: the first row's sides and the three side points.
    page.link_map[1501].left = -3;
    if num39 > 0 {
        page.link_map[1500 + num39 - 1].right = -4;
    }
    page.link_map[1500].down = if num39 >= 2 { num42 } else { -2 };
    page.link_map[1500].left = if num39 >= 1 { num41 } else { -3 };
    page.link_map[1500].up = 11001;
    page.link_map[11001].left = if in_pip { num41 } else { 12000 };
    page.link_map[11001].down = if !in_pip {
        -1
    } else if guide {
        1500
    } else {
        11003
    };
    page.link_map[11001].right = if !banners || guide { -1 } else { 11002 };
    page.link_map[11001].up = if flag3 { -1 } else { num42 };
    page.link_map[11002].down = if !in_pip { -1 } else { 11003 };
    page.link_map[11002].up = if flag3 {
        -1
    } else if num39 >= 5 {
        num43
    } else {
        num42
    };
    page.link_map[11003].down = if flag3 { num42 } else { -1 };
    page.link_map[11003].left = num41;
}

/// `cp11.ReachEndEvent` (cs 1250-1293): on 1501 the focus moves with no point change; on any other point the point moves to
/// 1501 first. 1500 does nothing (cs 1280-1281, the `case 1500: break`).
fn craft_small_reach_end(_page: &mut UILinkPage, env: &mut dyn LinkEnv, current: i32, next: i32) {
    let (avail, focus) = {
        let h = link_host(env);
        (h.main_num_available_recipes(), h.main_focus_recipe())
    };
    if current == 1500 {
        return;
    }
    if current == 1501 {
        match next {
            -1 => {
                if focus > 0 {
                    link_host(env).set_main_focus_recipe(focus - 1);
                }
            }
            -2 => {
                if focus < avail - 1 {
                    link_host(env).set_main_focus_recipe(focus + 1);
                }
            }
            _ => {}
        }
    } else {
        match next {
            -1 => {
                if focus > 0 {
                    env.change_point(1501);
                    link_host(env).set_main_focus_recipe(focus - 1);
                }
            }
            -2 => {
                if focus < avail - 1 {
                    env.change_point(1501);
                    link_host(env).set_main_focus_recipe(focus + 1);
                }
            }
            _ => {}
        }
    }
}

/// `cp11.EnterEvent` (cs 1294-1302): no pip grid, lock "MouseLeft", and the default point 11001 when there are no recipes
/// and no guide menu (the navigator's current point is set directly).
fn craft_small_enter(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (avail, guide) = {
        let h = link_host(env);
        h.main.pips_use_grid = false;
        h.out.lock_gamepad_buttons.push("MouseLeft");
        (h.main_num_available_recipes(), h.facts.in_guide_craft_menu)
    };
    if page.current_point == 1500 && avail <= 0 && !guide {
        page.current_point = 11001;
    }
}

/// `cp11` (page 9): 1500-1549 (the recipe slots, the first with the guide item), 11001 (the classic grid toggle), 11002 (the
/// banners), 11003 (the second row's right), and the 1501 craft slot. PageOnLeft 8 (the update sets it), PageOnRight 0.
pub fn craft_small_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.on_special_interacts(page_line);
    page.on_special_interacts_late(pip_or_craft_late_text);
    for n in 1500..1550 {
        page.link_map.add(n, UILinkPoint::new(n, true, n, n, -1, -2));
    }
    page.link_map.add(11001, UILinkPoint::new(11001, true, 1501, 11002, -1, 11003));
    page.link_map.add(11002, UILinkPoint::new(11002, true, 11001, -4, -1, 11003));
    page.link_map.add(11003, UILinkPoint::new(11003, true, 1501, -4, 11001, 1502));
    page.link_map[1500].on_special_interacts(point_text(guide_point_text));
    page.link_map[11001].on_special_interacts(point_text(classic_grid_point_text));
    page.link_map[1501].on_special_interacts(point_text(craft_slot_point_text));
    page.on_update(craft_small_update);
    page.on_reach_end(craft_small_reach_end);
    page.on_enter(craft_small_enter);
    let valid = |_page: &mut UILinkPage, env: &mut dyn LinkEnv| link_host(env).facts.player_inventory;
    page.on_can_enter(valid);
    page.on_is_valid(valid);
    page.page_on_left = 8;
    page.page_on_right = 0;
    page
}

// ----- page 10 craft big (cs 1308-1386, cp12) -----

/// The point text of the recipe grid 22000-29999 (cs 1316-1324): "Select"; with a quick craft recipe also "Quick craft"
/// (the `TryQuickCrafting(22000, id)` call, see the module doc for the quirk).
fn craft_big_point_text(h: &mut LinkHost, id: i32) -> String {
    let mut text = command(h, "LegacyMisc.73", &["MouseLeft"]);
    let triggers = h.text.triggers.clone();
    if h.try_quick_crafting(&triggers, 22000, id) {
        text += &command(h, "LegacyMisc.71", &["Grapple"]);
    }
    text
}

/// `cp12.UpdateEvent` (cs 1326-1351): the sides of the first `num40` grid points (the rows and the recipe count), then the
/// left side of the page is the corner wrap.
fn craft_big_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (per_row, per_column, avail) = {
        let h = link_host(env);
        let sc = h.shortcuts.borrow();
        (sc.craft_icons_per_row, sc.craft_icons_per_column, h.main_num_available_recipes())
    };
    let per = if per_row == 0 { 100 } else { per_row };
    let mut count = per * per_column;
    if count > 8000 {
        count = 8000;
    }
    if count > avail {
        count = avail;
    }
    for i in 0..count {
        let id = 22000 + i;
        let p = &mut page.link_map[id];
        p.left = if i % per == 0 { -3 } else { id - 1 };
        p.right = if (i + 1) % per == 0 || i == avail - 1 { -4 } else { id + 1 };
        p.down = if i < count - per { id + per } else { -2 };
        p.up = if i < per { -1 } else { id - per };
    }
    page.page_on_left = corner_wrap_from_left_to_right();
}

/// `cp12.ReachEndEvent` (cs 1352-1373): -1 scrolls the recipes back a row (not below 0), -2 forward a row with the sound
/// (not past the last full row). The recStart copy of the facts moves with it (see [`LinkHost::facts`]).
fn craft_big_reach_end(_page: &mut UILinkPage, env: &mut dyn LinkEnv, _current: i32, next: i32) {
    let (per_row, avail) = {
        let h = link_host(env);
        (h.shortcuts.borrow().craft_icons_per_row, h.main_num_available_recipes())
    };
    let h = link_host(env);
    match next {
        -1 => {
            let mut start = h.main.rec_start - per_row;
            if start < 0 {
                start = 0;
            }
            set_rec_start(h, start);
        }
        -2 => {
            let mut start = h.main.rec_start + per_row;
            h.out.sounds.push(SOUND_SLIDER);
            if start > avail - per_row {
                start = avail - per_row;
            }
            set_rec_start(h, start);
        }
        _ => {}
    }
}

/// Writes `Main.recStart` (the navigator-side copy and the facts copy that `TryQuickCrafting` reads).
fn set_rec_start(h: &mut LinkHost, value: i32) {
    h.main.rec_start = value;
    h.facts.rec_start = value;
}

/// `cp12.EnterEvent` (cs 1374-1377): the pip grid on. `cp12.LeaveEvent` (cs 1378-1381): off.
fn craft_big_enter(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    link_host(env).main.pips_use_grid = true;
}

fn craft_big_leave(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    link_host(env).main.pips_use_grid = false;
}

/// `cp12` (page 10): the recipe grid 22000-29999 (8000 points), with the late slot text (cs 1310) and PageOnRight 9.
pub fn craft_big_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.on_special_interacts(page_line);
    page.on_special_interacts_late(pip_or_craft_late_text);
    for n in 22000..30000 {
        let mut p = UILinkPoint::new(n, true, n, n, n, n);
        p.on_special_interacts(point_text(craft_big_point_text));
        page.link_map.add(n, p);
    }
    page.on_update(craft_big_update);
    page.on_reach_end(craft_big_reach_end);
    page.on_enter(craft_big_enter);
    page.on_leave(craft_big_leave);
    page.on_can_enter(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let h = link_host(env);
        h.facts.player_inventory && h.main_num_available_recipes() > 0
    });
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let h = link_host(env);
        h.facts.player_inventory && h.main.pips_use_grid && h.main_num_available_recipes() > 0
    });
    page.page_on_left = 0;
    page.page_on_right = 9;
    page
}

// ----- page 24 new crafting (cs 1954-1964, uILinkPage8) -----

/// `uILinkPage8` (page 24): the 1000 points 20000-20999 with no text, valid while the new crafting window is visible, and
/// the page-move attempt of the fancy UI (`OnFancyUIPageMoveAttempt`, the host's rule). PageOnLeft 8, PageOnRight 0.
/// `NewCraftingUI.GetGamepadInstructions()` (NewCraftingUI.cs 778-858), the page's `OnSpecialInteracts` (cs 267). The
/// point decides the context: 20000 gives 42, 20020 gives 7 (the guide item), points 20001-20015 give 43, and any other
/// point (20030 included) gives no context, so the text is the window's text 43 with the Select line.
///
/// Not modelled (probe pass E1b, a gap): `_hoveredEntry` (the recipe under the cursor, with its quick craft line) and
/// `SelectedEntry` (the recipe the grid selected, with the craft slot line); the probe rows do not set them.
fn new_crafting_page_text(page: &mut UILinkPage, env: &mut dyn LinkEnv) -> String {
    let point = page.current_point;
    let num = if point == 20000 {
        42
    } else if point == 20020 {
        7
    } else if (20001..20016).contains(&point) {
        43
    } else {
        -1
    };
    let h = link_host(env);
    let mut text = inventory_line(h);
    // cs 800-803: the Select line when there is no context (no hovered entry is modelled).
    if num == -1 {
        text += &mouse_left_text(h);
    }
    if num == 7 {
        return text + &ref_item_text(h, RefItem::Guide, 7);
    }
    if num == -1 {
        return text + &context_text(h, 43);
    }
    text + &context_text(h, num)
}

pub fn new_crafting_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for n in 20000..21000 {
        page.link_map.add(n, UILinkPoint::new(n, true, -3, -4, -1, -2));
    }
    page.on_special_interacts(new_crafting_page_text);
    let visible = |_page: &mut UILinkPage, env: &mut dyn LinkEnv| link_host(env).facts.new_crafting_ui_visible;
    page.on_can_enter(visible);
    page.on_is_valid(visible);
    // `NewCraftingUI()` constructor, EnterEvent (NewCraftingUI.cs 273-282): the point 20030 (the toggle) with no recipes,
    // else 20020 in the guide menu and 20000. `GetNumRecipes` is `Main.numAvailableRecipes`; its guide-item-air zero case
    // needs the guide item fact, which no fixture row sets (the rows with the guide menu are not on this page).
    page.on_enter(|page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let (avail, guide) = {
            let h = link_host(env);
            (h.main_num_available_recipes(), h.facts.in_guide_craft_menu)
        };
        page.current_point = if avail == 0 {
            20030
        } else if guide {
            20020
        } else {
            20000
        };
    });
    page.on_page_move_attempt(|_page: &mut UILinkPage, env: &mut dyn LinkEnv, direction: i32| {
        link_host(env).on_fancy_ui_page_move_attempt(direction);
    });
    page.page_on_left = 8;
    page.page_on_right = 0;
    page
}
