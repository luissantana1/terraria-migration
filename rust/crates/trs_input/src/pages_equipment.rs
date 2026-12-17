//! The gamepad link pages 7 equipment, 8 tabs, 16 PVP, 17 info accessories, 18 builder accessories, 19 buffs, 20 display
//! doll and 21 hat rack (pristine/Terraria/Initializers/UILinksInitializer.cs: 990-1077 (cp9, id 7), 1078-1157 (cp10, id 8),
//! 1561-1679 (cp16, id 16), 1680-1733 (cp17, id 17), 1734-1780 (cp18, id 18), 1965-2003 (cp21, id 19), 746-792 (uILinkPage2,
//! id 20), 794-834 (uILinkPage3, id 21); plan 71, step 9, sub-step 9c4b).
//!
//! Each page is a builder that reproduces the C# `Load` block, and `register_equipment_pages` registers them in vanilla's
//! order (`RegisterPage(uILinkPage2, 20, false)`, `(uILinkPage3, 21, false)`, then 7, 8, 16, 17, 18, 19; the pages 20 and 21
//! keep their explicit `DefaultPoint`, the others take the first key as the default). The update handlers read the caller's
//! facts through `LinkEnv::host` on every call, and copy them into locals before they write the page. A handler's
//! `UILinkPointNavigator.ChangePoint` is `env.change_point` (the request is applied by `PageEnv::settle` for a point of the
//! same page).
//!
//! The instruction texts of these pages are in `pages_equipment_text` (attached by each builder).
//!
//! Vanilla differences: none intended.

use crate::gamepad_ids_gen::page;
use crate::link_navigator::{TileEntityKind, UiLinkNavigator};
use crate::links_initializer::{corner_wrap_from_right_to_left, LinkHost};
use crate::pages_equipment_text::{
    attach_builder_texts, attach_buffs_texts, attach_display_doll_texts, attach_equipment_texts, attach_hat_rack_texts,
    attach_info_texts, attach_pvp_texts, attach_tabs_texts,
};
use crate::pages_inventory::link_host;
use crate::ui_link::{LinkEnv, UILinkPage, UILinkPoint};

fn point(id: i32, left: i32, right: i32, up: i32, down: i32) -> UILinkPoint {
    UILinkPoint::new(id, true, left, right, up, down)
}

// ----- page 7 equipment (cs 990-1077) -----

/// `cp9` (page 7 equipment): the misc equips 180-184 (`MiscEquips`) and the misc dyes 185-189 (`MiscDyes`), in two rows.
/// The default point is the first key, 180 (`RegisterPage` with the automated default).
pub fn equipment_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    // cs 1022-1034 (the first loop): k = id - 180; Up 305 on k 0 and Down 308 on k 4 (cs 1035-1053).
    for n in 180..=184 {
        let k = n - 180;
        let mut p = point(n, 185 + k, -4, n - 1, n + 1);
        if k == 0 {
            p.up = 305;
        }
        if k == 4 {
            p.down = 308;
        }
        page.link_map.add(n, p);
    }
    // cs 1054-1068 (the second loop): k = id - 185; Up 306 on k 0, Down 308 on k 4.
    for n in 185..=189 {
        let k = n - 185;
        let mut p = point(n, -3, n - 5, n - 1, n + 1);
        if k == 0 {
            p.up = 306;
        }
        if k == 4 {
            p.down = 308;
        }
        page.link_map.add(n, p);
    }
    page.on_update(equipment_update);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let f = &link_host(env).facts;
        f.player_inventory && f.equip_page == 2
    });
    page.page_on_left = 8;
    page.page_on_right = 8;
    attach_equipment_texts(&mut page);
    page
}

/// `cp9.UpdateEvent` (cs 1069-1073): the Down of 184 and 189 is 9000 (the buffs) when `BUFFS_DRAWN > 0`, else 308.
fn equipment_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let buffs = link_host(env).shortcuts.borrow().buffs_drawn;
    let down = if buffs > 0 { 9000 } else { 308 };
    page.link_map[184].down = down;
    page.link_map[189].down = down;
}

// ----- page 8 tabs (cs 1078-1157) -----

/// `cp10` (page 8 tabs): the four tab points 305-308. The `UpdateEvent` sets the rows for the equip page; the
/// `PageOnRight` is the corner wrap of the open windows.
pub fn tabs_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.link_map.add(305, point(305, 306, -4, 308, -2));
    page.link_map.add(306, point(306, 307, 305, 308, -2));
    page.link_map.add(307, point(307, -3, 306, 308, -2));
    page.link_map.add(308, point(308, -3, -4, -1, 305));
    page.on_update(tabs_update);
    page.on_enter(tabs_enter);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| link_host(env).facts.player_inventory);
    page.page_on_left = 0;
    page.page_on_right = 0;
    attach_tabs_texts(&mut page);
    page
}

/// `cp10.UpdateEvent` (cs 1088-1131): the rows of the tabs by `Main.EquipPage` (0 armour, 1 NPCs, 2 equipment), then
/// `PageOnRight` from the corner wrap (cs 1131).
fn tabs_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (equip_page, side, extra, total, per_column, buffs, right_page) = {
        let h = link_host(env);
        let f = &h.facts;
        let sc = h.shortcuts.borrow();
        (
            f.equip_page,
            f.settings_button_pushed_to_side,
            f.extra_accessory_slots,
            sc.npcs_icons_total,
            sc.npcs_icons_per_column,
            sc.buffs_drawn,
            corner_wrap_from_right_to_left(f),
        )
    };
    let lm = &mut page.link_map;
    match equip_page {
        0 => {
            // cs 1090-1106 (case 0).
            lm[305].down = 100;
            lm[306].down = 110;
            lm[307].down = 120;
            if side {
                lm[308].up = 1557;
                lm[308].right = 128 + extra - 1;
            } else {
                lm[308].right = -4;
                lm[308].up = 108 + extra - 1;
            }
        }
        1 => {
            // cs 1107-1123 (case 1): the NPC icons (600 + column).
            lm[305].down = 600;
            lm[306].down = if total > per_column { 600 + per_column } else { 600 };
            let down306 = lm[306].down;
            lm[307].down = if total > per_column * 2 { 600 + per_column * 2 } else { down306 };
            let mut num39 = per_column;
            if num39 == 0 {
                num39 = 100;
            }
            if num39 == 100 {
                num39 = total;
            }
            lm[308].up = 600 + num39 - 1;
        }
        2 => {
            // cs 1124-1130 (case 2): the buffs rows.
            lm[305].down = 180;
            lm[306].down = 185;
            lm[307].down = -2;
            lm[308].up = if buffs > 0 { 9000 } else { 184 };
        }
        _ => {}
    }
    page.page_on_right = right_page;
}

/// `cp10.EnterEvent` (cs 1133-1153): with an item in the mouse, the armour tab (`OldPage != 3`) or the equipment tab
/// (`OldPage != 7`) moves the point to the highlighted slot.
fn tabs_enter(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let target = {
        let h = link_host(env);
        if h.facts.mouse_item_type == 0 {
            None
        } else {
            match h.facts.equip_page {
                0 if h.facts.old_page != 3 => h.move_to_armor_if_highlighted(),
                2 if h.facts.old_page != 7 => h.move_to_equip_if_highlighted(),
                _ => None,
            }
        }
    };
    if let Some(id) = target {
        env.change_point(id);
    }
}

// ----- page 16 PVP (cs 1561-1679) -----

/// `cp16` (page 16 PVP): the team and PVP rows 1550-1557 and the advisor point 1570.
pub fn pvp_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    // cs 1563-1584: the loop over 1550-1557 (the odd and even neighbours of the pairs).
    for n in 1550..1558 {
        let mut p = point(n, -3, -4, -1, -2);
        match n {
            1551 | 1553 | 1555 => {
                p.up = n - 2;
                p.down = n + 2;
                p.right = n + 1;
            }
            1552 | 1554 | 1556 => {
                p.up = n - 2;
                p.down = n + 2;
                p.left = n - 1;
            }
            _ => {}
        }
        page.link_map.add(n, p);
    }
    // cs 1585-1599: the explicit neighbours; cs 1600-1603: the point 1570.
    {
        let lm = &mut page.link_map;
        lm[1550].down = 1551;
        lm[1550].right = 120;
        lm[1550].up = 307;
        lm[1552].right = 121;
        lm[1554].right = 121;
        lm[1555].down = 1570;
        lm[1556].down = 1570;
        lm[1556].right = 122;
        lm[1557].up = 1570;
        lm[1557].down = 308;
        lm[1557].right = 127;
    }
    page.link_map.add(1570, point(1570, -3, -4, -1, -2));
    {
        let lm = &mut page.link_map;
        lm[1570].up = 1555;
        lm[1570].down = 1557;
        lm[1570].right = 126;
    }
    page.on_update(pvp_update);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| link_host(env).facts.player_inventory);
    page.page_on_left = 8;
    page.page_on_right = 8;
    attach_pvp_texts(&mut page);
    page
}

/// `cp16.UpdateEvent` (cs 1604-1675): the PVP and team rows, the side and the accessory slots, the info and advisor
/// rows. The Right of 1557 and 1570 follows the extra accessory slots (the last block of the update).
fn pvp_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (pvp, team, side, extra, advisor, info) = {
        let h = link_host(env);
        let f = &h.facts;
        let info = h.shortcuts.borrow().infoacccount;
        (
            f.should_pvp_draw,
            f.should_team_select_draw,
            f.settings_button_pushed_to_side,
            f.extra_accessory_slots,
            f.has_space_for_controller_achievement_advisor,
            info,
        )
    };
    let lm = &mut page.link_map;
    let pvp_up = if pvp { 1550 } else { -1 };
    lm[1551].up = pvp_up;
    lm[1552].up = pvp_up;
    lm[1570].up = if team { 1555 } else { -1 };
    if side && extra == 2 {
        lm[1550].right = 121;
        lm[1552].right = 122;
        lm[1554].right = 122;
        lm[1556].right = 123;
    } else {
        lm[1550].right = 120;
        lm[1552].right = 121;
        lm[1554].right = 121;
        lm[1556].right = 122;
    }
    // the info rows (1558 + the pair index), in the update.
    if info > 0 {
        if advisor {
            lm[1570].up = 1558 + (info - 1) / 2 * 2;
            lm[1557].up = 1570;
        } else {
            lm[1557].up = 1558 + (info - 1) / 2 * 2;
        }
    } else {
        lm[1570].up = if team { 1556 } else { -1 };
        lm[1557].up = 1570;
    }
    // the team rows, in the update.
    if team {
        let down = if info >= 1 { 1558 } else { 1570 };
        lm[1555].down = down;
        lm[1556].down = down;
        if info >= 2 {
            lm[1556].down = 1559;
        } else {
            lm[1556].down = if advisor { 1570 } else { 1557 };
        }
    }
    // the Right rows: `num39 - 100 + 120` is 127; the settings side moves both one slot left.
    if side {
        lm[1557].right = 127 + extra - 1;
        lm[1570].right = 127 + extra - 2;
    } else {
        lm[1557].right = 127 + extra;
        lm[1570].right = 127 + extra - 1;
    }
}

// ----- page 17 info accessories (cs 1680-1733) -----

/// `cp17` (page 17 info accessories): the points 1558-1569, two per row (the accessory pairs).
pub fn info_accessories_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    // cs 1682-1703: the loop; odd ids are the left column (Right to the next), even ids the right column (Left).
    for n in 1558..1570 {
        let mut p = point(n, -3, -4, -1, -2);
        match n {
            1559 | 1561 | 1563 => {
                p.up = n - 2;
                p.down = n + 2;
                p.right = n + 1;
            }
            1560 | 1562 | 1564 => {
                p.up = n - 2;
                p.down = n + 2;
                p.left = n - 1;
            }
            _ => {}
        }
        page.link_map.add(n, p);
    }
    page.on_update(info_update);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let h = link_host(env);
        h.facts.player_inventory && h.shortcuts.borrow().infoacccount > 0
    });
    page.page_on_left = 8;
    page.page_on_right = 8;
    attach_info_texts(&mut page);
    page
}

/// `cp17.UpdateEvent` (cs 1705-1729): the rows of the `INFOACCCOUNT` accessories. When the cursor is past the last
/// accessory the point changes to the last one (cs 1708-1709, the navigator's `ChangePoint`).
fn info_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (num39, info, advisor, team, override_point) = {
        let h = link_host(env);
        let f = &h.facts;
        let mut num39 = 3;
        if f.settings_button_pushed_to_side && f.extra_accessory_slots == 2 {
            num39 = 4;
        }
        (
            num39,
            h.shortcuts.borrow().infoacccount,
            f.has_space_for_controller_achievement_advisor,
            f.should_team_select_draw,
            f.override_point,
        )
    };
    if override_point == -1 && page.current_point - 1558 >= info {
        env.change_point(1558 + info - 1);
    }
    let lm = &mut page.link_map;
    for i in 0..info {
        let flag2 = i % 2 == 0;
        let n = i + 1558;
        lm[n].down = if i < info - 2 {
            n + 2
        } else if advisor {
            1570
        } else {
            1557
        };
        lm[n].up = if i > 1 {
            n - 2
        } else if team {
            if flag2 {
                1555
            } else {
                1556
            }
        } else {
            -1
        };
        lm[n].right = if flag2 && i + 1 < info { n + 1 } else { 120 + num39 + i / 4 };
        lm[n].left = if flag2 { -3 } else { n - 1 };
    }
}

// ----- page 18 builder accessories (cs 1734-1780) -----

/// `cp18` (page 18 builder accessories): the twelve points 6000-6011 in one column; `Right` by the row of the pair.
pub fn builder_accessories_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for n in 6000..6012 {
        let right = match n {
            6000 => 0,
            6001 | 6002 => 10,
            6003 | 6004 => 20,
            6005 | 6006 => 30,
            _ => 40,
        };
        page.link_map.add(n, point(n, -3, right, -1, -2));
    }
    page.on_update(builder_update);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let h = link_host(env);
        h.facts.player_inventory && h.shortcuts.borrow().builderacccount > 0
    });
    page.page_on_left = 8;
    page.page_on_right = 8;
    attach_builder_texts(&mut page);
    page
}

/// `cp18.UpdateEvent` (cs 1762-1776): the column of `BUILDERACCCOUNT` points; the cursor past the last one changes to it.
fn builder_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (count, override_point) = {
        let h = link_host(env);
        (h.shortcuts.borrow().builderacccount, h.facts.override_point)
    };
    if override_point == -1 && page.current_point - 6000 >= count {
        env.change_point(6000 + count - 1);
    }
    let lm = &mut page.link_map;
    for i in 0..count {
        let n = i + 6000;
        lm[n].down = if i < count - 1 { n + 1 } else { -2 };
        lm[n].up = if i > 0 { n - 1 } else { -1 };
    }
}

// ----- page 19 buffs (cs 1965-2003) -----

/// `cp21` (page 19 buffs): the 51 buff points 9000-9050. Their rows and columns follow `BUFFS_PER_COLUMN` and
/// `BUFFS_DRAWN` in the update.
pub fn buffs_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for n in 9000..=9050 {
        page.link_map.add(n, point(n, n + 10, n - 10, n - 1, n + 1));
    }
    page.on_update(buffs_update);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let h = link_host(env);
        h.facts.player_inventory && h.facts.equip_page == 2 && h.shortcuts.borrow().buffs_drawn > 0
    });
    page.page_on_left = 8;
    page.page_on_right = 8;
    attach_buffs_texts(&mut page);
    page
}

/// `cp21.UpdateEvent` (cs 1974-1999): the first 50 buffs (9000-9049; 9050 keeps its Load neighbours) by the column count
/// (`BUFFS_PER_COLUMN`, 0 means 100); Up 189 or 184 at the top of a column, Down 308 at the column end or the last drawn.
fn buffs_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (per_column, drawn) = {
        let h = link_host(env);
        let sc = h.shortcuts.borrow();
        (sc.buffs_per_column, sc.buffs_drawn)
    };
    let mut num39 = per_column;
    if num39 == 0 {
        num39 = 100;
    }
    let lm = &mut page.link_map;
    for i in 0..50 {
        let n = 9000 + i;
        let mut up = if i % num39 == 0 { -1 } else { n - 1 };
        if up == -1 {
            up = if i >= num39 { 184 } else { 189 };
        }
        lm[n].up = up;
        lm[n].down = if (i + 1) % num39 == 0 || i == drawn - 1 { 308 } else { n + 1 };
        lm[n].left = if i < drawn - num39 { n + num39 } else { -3 };
        lm[n].right = if i < num39 { -4 } else { n - num39 };
    }
}

// ----- page 20 display doll (cs 746-792) -----

/// `uILinkPage2` (page 20 display doll): the eighteen slots 5100-5117 in two rows (nine each), and 5118 (the vanity
/// slot). `DefaultPoint` is 5100 (set, not automated).
pub fn display_doll_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    // cs 762-783: k = id - 5100; Up is 40 + round_ties_even((k + 1) * 0.9) on the top row (Math.Round, cs 762-764).
    for n in 5100..5118 {
        let k = n - 5100;
        let mut p = point(n, n - 1, n + 1, n - 9, n + 9);
        if k < 9 {
            p.up = 40 + (((k + 1) as f64) * 0.9).round_ties_even() as i32;
        }
        if k >= 9 {
            p.down = -2;
        }
        if k % 9 == 8 {
            p.right = -4;
        }
        if k % 9 == 0 {
            p.left = -3;
        }
        page.link_map.add(n, p);
    }
    // cs 785-788: the vanity slot 5118 (added after the loop with the loop's last id).
    page.link_map.add(5118, point(5118, -3, 5100, 40, -2));
    page.link_map[5100].left = 5118;
    page.on_enter(display_doll_enter);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let h = link_host(env);
        h.facts.player_inventory && h.facts.tile_entity == TileEntityKind::DisplayDoll
    });
    page.page_on_left = 0;
    page.page_on_right = 0;
    page.default_point = 5100;
    attach_display_doll_texts(&mut page);
    page
}

/// `uILinkPage2.EnterEvent` (cs 748-754): with an item in the mouse, the doll's highlighted slot.
fn display_doll_enter(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let target = {
        let h = link_host(env);
        if h.facts.mouse_item_type == 0 {
            None
        } else {
            h.move_to_display_doll_if_highlighted()
        }
    };
    if let Some(id) = target {
        env.change_point(id);
    }
}

// ----- page 21 hat rack (cs 794-834) -----

/// `uILinkPage3` (page 21 hat rack): the two hats 5000-5001 and the two dyes 5002-5003. `DefaultPoint` is 5000. The page
/// has no `IsValidEvent` (always valid, cs 794-834).
pub fn hat_rack_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    // cs 808-830: k = id - 5000; Up 44 + k on the top row, Down -2 on the bottom row, Right -4 on odd, Left -3 on even.
    for n in 5000..=5003 {
        let k = n - 5000;
        let mut p = point(n, n - 1, n + 1, n - 2, n + 2);
        if k < 2 {
            p.up = 44 + k;
        }
        if k >= 2 {
            p.down = -2;
        }
        if k % 2 == 1 {
            p.right = -4;
        }
        if k % 2 == 0 {
            p.left = -3;
        }
        page.link_map.add(n, p);
    }
    page.on_enter(hat_rack_enter);
    // uILinkPage3.IsValidEvent (cs 835): the inventory is open and the tile entity is a TEHatRack.
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let h = link_host(env);
        h.facts.player_inventory && h.facts.tile_entity == TileEntityKind::HatRack
    });
    page.page_on_left = 0;
    page.page_on_right = 0;
    page.default_point = 5000;
    attach_hat_rack_texts(&mut page);
    page
}

/// `uILinkPage3.EnterEvent` (cs 796-802): with an item in the mouse, the hat rack's highlighted slot.
fn hat_rack_enter(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let target = {
        let h = link_host(env);
        if h.facts.mouse_item_type == 0 {
            None
        } else {
            h.move_to_hat_rack_if_highlighted()
        }
    };
    if let Some(id) = target {
        env.change_point(id);
    }
}

// ----- registration -----

/// The eight pages, registered in vanilla's order: 20 and 21 with `automatedDefault: false` (their `DefaultPoint` is set
/// in the builder), then 7, 8, 16, 17, 18 and 19 with the automated default (the first key), as `RegisterPage`'s default
/// argument does.
pub fn register_equipment_pages(nav: &mut UiLinkNavigator, host: &LinkHost) {
    nav.register_page(display_doll_page(host), page::DISPLAY_DOLL, false);
    nav.register_page(hat_rack_page(host), page::HAT_RACK, false);
    nav.register_page(equipment_page(host), page::EQUIPMENT, true);
    nav.register_page(tabs_page(host), page::TABS, true);
    nav.register_page(pvp_page(host), page::PVP, true);
    nav.register_page(info_accessories_page(host), page::INFO_ACCS, true);
    nav.register_page(builder_accessories_page(host), page::BUILDER_ACCS, true);
    nav.register_page(buffs_page(host), page::BUFFS_ON_EQUIPMENT, true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links_initializer::SlotArray;
    use crate::pages_inventory::{apply_state, new_page_host, PageEnv};

    const SCRIPT: &str = include_str!("../../../../csharp/spike/headless/ui_link_pages_script.tsv");

    /// The eight pages registered on a fresh navigator with the given host.
    fn registered(host: &LinkHost) -> UiLinkNavigator {
        let mut nav = UiLinkNavigator::new();
        register_equipment_pages(&mut nav, host);
        nav
    }

    fn fresh() -> (UiLinkNavigator, PageEnv) {
        let host = new_page_host();
        let nav = registered(&host);
        (nav, PageEnv { host })
    }

    /// Applies the base state plus the keys (the facts and the shortcuts) and updates one page, as the T3 probe does for
    /// the page's own `UpdateEvent` (the validity gate is not applied: the fixtures test the rewrites as such).
    fn state(nav: &mut UiLinkNavigator, env: &mut PageEnv, page_id: i32, keys: &[(&str, &str)]) {
        let values: Vec<(String, String)> = keys.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        apply_state(&mut env.host, &values).expect("state keys");
        nav.page_mut(page_id).expect("page").update(env);
    }

    /// (left, right, up, down) of a point.
    fn nb(nav: &UiLinkNavigator, page_id: i32, key: i32) -> (i32, i32, i32, i32) {
        let p = nav.page(page_id).expect("page").link_map.get(key).expect("point");
        (p.left, p.right, p.up, p.down)
    }

    fn down(nav: &UiLinkNavigator, page_id: i32, key: i32) -> i32 {
        nb(nav, page_id, key).3
    }

    fn up(nav: &UiLinkNavigator, page_id: i32, key: i32) -> i32 {
        nb(nav, page_id, key).2
    }

    fn right(nav: &UiLinkNavigator, page_id: i32, key: i32) -> i32 {
        nb(nav, page_id, key).1
    }

    fn left(nav: &UiLinkNavigator, page_id: i32, key: i32) -> i32 {
        nb(nav, page_id, key).0
    }

    #[test]
    fn point_counts_defaults_and_page_links_at_load() {
        let (nav, _) = fresh();
        let counts = [(7, 10), (8, 4), (16, 9), (17, 12), (18, 12), (19, 51), (20, 19), (21, 4)];
        for (id, n) in counts {
            assert_eq!(nav.page(id).unwrap().link_map.len(), n, "points of page {id}");
        }
        let defaults = [(7, 180), (8, 305), (16, 1550), (17, 1558), (18, 6000), (19, 9000), (20, 5100), (21, 5000)];
        for (id, d) in defaults {
            assert_eq!(nav.page(id).unwrap().default_point, d, "default of page {id}");
            assert_eq!(nav.page(id).unwrap().current_point, d, "current of page {id} after registration");
        }
        // cs 1074-1076 (7), 1155-1156 (8), 1677-1678 (16), 1731-1732 (17), 1777-1779 (18), 2001-2002 (19), 789-790 (20), 831-832 (21).
        let sides = [(7, 8, 8), (8, 0, 0), (16, 8, 8), (17, 8, 8), (18, 8, 8), (19, 8, 8), (20, 0, 0), (21, 0, 0)];
        for (id, l, r) in sides {
            let p = nav.page(id).unwrap();
            assert_eq!((p.page_on_left, p.page_on_right), (l, r), "sides of page {id}");
        }
        assert_eq!(nav.point_page(1570), Some(16));
        assert_eq!(nav.point_page(5118), Some(20));
        assert_eq!(nav.point_page(9050), Some(19));
        assert_eq!(nav.point_page(5000), Some(21));
    }

    /// The initial neighbours, derived by hand from the C# `Load` blocks (cs = UILinksInitializer.cs). Each row is
    /// (page, point, left, right, up, down).
    #[test]
    fn initial_neighbours_equal_the_hand_derivation() {
        let (nav, _) = fresh();
        let rows: &[(i32, i32, i32, i32, i32, i32)] = &[
            // page 7 (cs 1022-1034 and 1054-1068): the first row 185+k left, -4 right, Up 305 at 180, Down 308 at 184.
            (7, 180, 185, -4, 305, 181),
            (7, 181, 186, -4, 180, 182),
            (7, 184, 189, -4, 183, 308),
            // the second row: Left -3, Right id-5, Up 306 at 185, Down 308 at 189.
            (7, 185, -3, 180, 306, 186),
            (7, 189, -3, 184, 188, 308),
            // page 8 (cs 1078-1087): the explicit tabs.
            (8, 305, 306, -4, 308, -2),
            (8, 306, 307, 305, 308, -2),
            (8, 307, -3, 306, 308, -2),
            (8, 308, -3, -4, -1, 305),
            // page 16 (cs 1563-1603): the pairs; 1552 and 1554 Right 121 (cs 1592-1595), 1550 Right 120 and Up 307.
            (16, 1550, -3, 120, 307, 1551),
            (16, 1551, -3, 1552, 1549, 1553),
            (16, 1552, 1551, 121, 1550, 1554),
            (16, 1554, 1553, 121, 1552, 1556),
            (16, 1555, -3, 1556, 1553, 1570),
            (16, 1556, 1555, 122, 1554, 1570),
            (16, 1557, -3, 127, 1570, 308),
            (16, 1570, -3, 126, 1555, 1557),
            // page 17 (cs 1682-1703): the pairs of the info accessories.
            (17, 1558, -3, -4, -1, -2),
            (17, 1559, -3, 1560, 1557, 1561),
            (17, 1560, 1559, -4, 1558, 1562),
            (17, 1569, -3, -4, -1, -2),
            // page 18 (cs 1736-1760): Right by the pair (0, 10, 20, 30, 40).
            (18, 6000, -3, 0, -1, -2),
            (18, 6001, -3, 10, -1, -2),
            (18, 6007, -3, 40, -1, -2),
            // page 19 (cs 1968-1972): Left id+10, Right id-10, Up id-1, Down id+1.
            (19, 9000, 9010, 8990, 8999, 9001),
            (19, 9050, 9060, 9040, 9049, 9051),
            // page 20 (cs 762-788): k = id - 5100; Up 40 + round_ties_even((k+1)*0.9) for k < 9 (44 at k = 4, ties to even),
            // Down -2 for k >= 9, Right -4 at k % 9 == 8, Left -3 at k % 9 == 0; 5100's Left is 5118 (cs 788).
            (20, 5100, 5118, 5101, 41, 5109),
            (20, 5101, 5100, 5102, 42, 5110),
            (20, 5104, 5103, 5105, 44, 5113),
            (20, 5105, 5104, 5106, 45, 5114),
            (20, 5108, 5107, -4, 48, 5117),
            (20, 5109, -3, 5110, 5100, -2),
            (20, 5117, 5116, -4, 5108, -2),
            (20, 5118, -3, 5100, 40, -2),
            // page 21 (cs 808-830): Up 44 + k on the top row, Down -2 on the bottom, Right -4 odd, Left -3 even.
            (21, 5000, -3, 5001, 44, 5002),
            (21, 5001, 5000, -4, 45, 5003),
            (21, 5002, -3, 5003, 5000, -2),
            (21, 5003, 5002, -4, 5001, -2),
        ];
        for &(page_id, key, l, r, u, d) in rows {
            assert_eq!(nb(&nav, page_id, key), (l, r, u, d), "page {page_id} point {key} (left, right, up, down)");
        }
    }

    /// The page 7 base: the Down of 184 and 189 is 308 (BUFFS_DRAWN 0).
    #[test]
    fn equipment_base_and_buffs_rewrites() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 7, &[]);
        assert_eq!(down(&nav, 7, 184), 308);
        assert_eq!(down(&nav, 7, 189), 308);
        // 2: buffs drawn 3: both Downs go to the buffs (9000); the other neighbours stay.
        state(&mut nav, &mut env, 7, &[("buffs_drawn", "3")]);
        assert_eq!(nb(&nav, 7, 184), (189, -4, 183, 9000));
        assert_eq!(nb(&nav, 7, 189), (-3, 184, 188, 9000));
        // 3: buffs drawn 1 has the same rewrite.
        state(&mut nav, &mut env, 7, &[("buffs_drawn", "1")]);
        assert_eq!(down(&nav, 7, 184), 9000);
        // 4: back to none (the base row) returns the Downs to 308.
        state(&mut nav, &mut env, 7, &[]);
        assert_eq!(down(&nav, 7, 184), 308);
        assert_eq!(down(&nav, 7, 189), 308);
        // 5: the other points are not touched by the rewrite.
        state(&mut nav, &mut env, 7, &[("buffs_drawn", "2"), ("equip_page", "2")]);
        assert_eq!(nb(&nav, 7, 180), (185, -4, 305, 181));
        assert_eq!(nb(&nav, 7, 185), (-3, 180, 306, 186));
    }

    #[test]
    fn equipment_validity_needs_the_inventory_and_equip_page_two() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 7, &[("equip_page", "2")]);
        assert!(nav.page_mut(7).unwrap().is_valid(&mut env));
        state(&mut nav, &mut env, 7, &[("equip_page", "1")]);
        assert!(!nav.page_mut(7).unwrap().is_valid(&mut env));
        state(&mut nav, &mut env, 7, &[("equip_page", "2"), ("player_inventory", "0")]);
        assert!(!nav.page_mut(7).unwrap().is_valid(&mut env));
    }

    /// The page 8 base (EquipPage 0, no settings side, no accessory slots): the armour rows; `PageOnRight` is the corner
    /// wrap of nothing open (9, the inventory page).
    #[test]
    fn tabs_base_and_the_armour_rows() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 8, &[]);
        assert_eq!(down(&nav, 8, 305), 100);
        assert_eq!(down(&nav, 8, 306), 110);
        assert_eq!(down(&nav, 8, 307), 120);
        assert_eq!(nb(&nav, 8, 308), (-3, -4, 107, 305), "up is 108 + 0 - 1 with no extra slot");
        assert_eq!(nav.page(8).unwrap().page_on_right, 9);
        assert_eq!(nav.page(8).unwrap().page_on_left, 0);
    }

    #[test]
    fn tabs_settings_side_moves_the_accessory_tab() {
        let (mut nav, mut env) = fresh();
        // side with two extra slots: Up 1557 and Right 128 + 2 - 1.
        state(&mut nav, &mut env, 8, &[("settings_side", "1"), ("extra", "2")]);
        assert_eq!(nb(&nav, 8, 308), (-3, 129, 1557, 305));
        assert_eq!(down(&nav, 8, 305), 100, "the armour Downs stay");
        // no side with one extra slot: Right -4 and Up 108 + 1 - 1.
        state(&mut nav, &mut env, 8, &[("extra", "1")]);
        assert_eq!(nb(&nav, 8, 308), (-3, -4, 108, 305));
    }

    #[test]
    fn tabs_npc_icons_rows_and_the_column_quirk() {
        let (mut nav, mut env) = fresh();
        // 25 icons, 10 per column: 306 and 307 go to the second and third column; 308 Up to the last icon of the column.
        state(&mut nav, &mut env, 8, &[("equip_page", "1"), ("npcs_total", "25"), ("npcs_per_column", "10")]);
        assert_eq!((down(&nav, 8, 305), down(&nav, 8, 306), down(&nav, 8, 307)), (600, 610, 620));
        assert_eq!(up(&nav, 8, 308), 609);
        // 8 icons: one column, so 306 and 307 both go to 600 (307 takes 306's Down, cs 1126-1128).
        state(&mut nav, &mut env, 8, &[("equip_page", "1"), ("npcs_total", "8"), ("npcs_per_column", "10")]);
        assert_eq!((down(&nav, 8, 306), down(&nav, 8, 307)), (600, 600));
        assert_eq!(up(&nav, 8, 308), 609);
        // 0 per column means 100, and 100 means the total (cs 1131-1135): 5 icons give Up 600 + 5 - 1.
        state(&mut nav, &mut env, 8, &[("equip_page", "1"), ("npcs_total", "5"), ("npcs_per_column", "0")]);
        assert_eq!(up(&nav, 8, 308), 604);
    }

    #[test]
    fn tabs_buffs_rows_on_equip_page_two() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 8, &[("equip_page", "2")]);
        assert_eq!((down(&nav, 8, 305), down(&nav, 8, 306), down(&nav, 8, 307)), (180, 185, -2));
        assert_eq!(up(&nav, 8, 308), 184);
        state(&mut nav, &mut env, 8, &[("equip_page", "2"), ("buffs_drawn", "4")]);
        assert_eq!(up(&nav, 8, 308), 9000);
    }

    #[test]
    fn tabs_page_right_is_the_corner_wrap_of_the_open_window() {
        let (mut nav, mut env) = fresh();
        let cases: &[(&[(&str, &str)], i32)] = &[
            (&[("creative_enabled", "1")], 1005),
            (&[("new_crafting", "1")], 24),
            (&[("in_pip", "1")], 23),
            (&[("tile", "doll")], 20),
            (&[("tile", "rack")], 21),
        ];
        for (keys, want) in cases {
            state(&mut nav, &mut env, 8, keys);
            assert_eq!(nav.page(8).unwrap().page_on_right, *want, "keys {keys:?}");
        }
    }

    #[test]
    fn tabs_enter_moves_to_the_highlighted_armour_slot() {
        let (mut nav, mut env) = fresh();
        // The mouse holds an item, the armour tab is entered from another page (OldPage 0 is not 3): the highlighted
        // armour slot (context 8, slot 0) gives the point 105 (a fact of the caller, GetGamepadPointForSlot).
        env.host.facts.mouse_item_type = 5;
        env.host.facts.equip_page = 0;
        env.host.facts.old_page = 0;
        env.host.facts.highlighted.insert((8, 0));
        env.host.facts.slot_points.insert((SlotArray::Armor, 8, 0), 105);
        nav.page_mut(8).unwrap().enter(&mut env);
        assert_eq!(env.host.out.point_requests, vec![105]);
    }

    #[test]
    fn tabs_enter_does_nothing_without_a_mouse_item_or_from_the_armour_tab() {
        let (mut nav, mut env) = fresh();
        env.host.facts.equip_page = 0;
        env.host.facts.old_page = 0;
        env.host.facts.highlighted.insert((8, 0));
        env.host.facts.slot_points.insert((SlotArray::Armor, 8, 0), 105);
        nav.page_mut(8).unwrap().enter(&mut env);
        assert!(env.host.out.point_requests.is_empty(), "no mouse item");
        env.host.facts.mouse_item_type = 5;
        env.host.facts.old_page = 3;
        nav.page_mut(8).unwrap().enter(&mut env);
        assert!(env.host.out.point_requests.is_empty(), "entered from the armour page (OldPage 3)");
    }

    /// The page 16 base (no PVP, no team, no info): 1557 and 1570 at their Load values, Up of 1551 and 1552 -1.
    #[test]
    fn pvp_base_rows() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 16, &[]);
        assert_eq!(up(&nav, 16, 1551), -1);
        assert_eq!(up(&nav, 16, 1552), -1);
        assert_eq!(up(&nav, 16, 1570), -1);
        assert_eq!((right(&nav, 16, 1550), right(&nav, 16, 1552), right(&nav, 16, 1554), right(&nav, 16, 1556)), (120, 121, 121, 122));
        assert_eq!(nb(&nav, 16, 1557), (-3, 127, 1570, 308));
        assert_eq!(nb(&nav, 16, 1570), (-3, 126, -1, 1557));
        assert_eq!((down(&nav, 16, 1555), down(&nav, 16, 1556)), (1570, 1570), "team off: unchanged");
    }

    #[test]
    fn pvp_team_without_info_or_advisor() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 16, &[("pvp", "1"), ("team", "1")]);
        assert_eq!((up(&nav, 16, 1551), up(&nav, 16, 1552)), (1550, 1550));
        assert_eq!(up(&nav, 16, 1570), 1556, "team with no info accessory");
        assert_eq!((down(&nav, 16, 1555), down(&nav, 16, 1556)), (1570, 1557));
        assert_eq!(up(&nav, 16, 1557), 1570);
    }

    #[test]
    fn pvp_team_with_two_info_accessories() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 16, &[("team", "1"), ("info", "2")]);
        assert_eq!(up(&nav, 16, 1557), 1558, "1558 + (2 - 1) / 2 * 2");
        assert_eq!(up(&nav, 16, 1570), 1555, "no advisor: 1570 keeps its team Up");
        assert_eq!((down(&nav, 16, 1555), down(&nav, 16, 1556)), (1558, 1559));
    }

    #[test]
    fn pvp_advisor_with_settings_side_and_two_extra_slots() {
        let (mut nav, mut env) = fresh();
        state(
            &mut nav,
            &mut env,
            16,
            &[("settings_side", "1"), ("extra", "2"), ("advisor", "1"), ("info", "3"), ("team", "1"), ("pvp", "0")],
        );
        assert_eq!((right(&nav, 16, 1550), right(&nav, 16, 1552), right(&nav, 16, 1554), right(&nav, 16, 1556)), (121, 122, 122, 123));
        assert_eq!(up(&nav, 16, 1570), 1560, "1558 + (3 - 1) / 2 * 2 with the advisor");
        assert_eq!(up(&nav, 16, 1557), 1570);
        assert_eq!((down(&nav, 16, 1555), down(&nav, 16, 1556)), (1558, 1559));
        assert_eq!((right(&nav, 16, 1557), right(&nav, 16, 1570)), (128, 127));
    }

    #[test]
    fn pvp_advisor_with_one_info_accessory_and_no_team() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 16, &[("advisor", "1"), ("info", "1"), ("pvp", "1")]);
        assert_eq!(up(&nav, 16, 1570), 1558);
        assert_eq!(up(&nav, 16, 1557), 1570);
        assert_eq!(down(&nav, 16, 1555), 1570, "no team: the team rows stay");
        assert_eq!(up(&nav, 16, 1551), 1550);
    }

    #[test]
    fn pvp_team_and_advisor_without_info() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 16, &[("team", "1"), ("advisor", "1")]);
        assert_eq!(up(&nav, 16, 1570), 1556);
        assert_eq!((down(&nav, 16, 1555), down(&nav, 16, 1556)), (1570, 1570), "advisor: 1556's Down is 1570");
    }

    /// The page 17 rows for one accessory: 1558 has Down 1557 (the advisor is off), no Up, Right 123 (cs 1718-1728).
    #[test]
    fn info_one_accessory_rows() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 17, &[("info", "1")]);
        assert_eq!(nb(&nav, 17, 1558), (-3, 123, -1, 1557));
    }

    #[test]
    fn info_three_accessories_with_team() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 17, &[("info", "3"), ("team", "1")]);
        assert_eq!(nb(&nav, 17, 1558), (-3, 1559, 1555, 1560));
        assert_eq!(nb(&nav, 17, 1559), (1558, 123, 1556, 1557));
        assert_eq!(nb(&nav, 17, 1560), (-3, 123, 1558, 1557));
    }

    #[test]
    fn info_two_accessories_with_advisor_team_and_side() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 17, &[("info", "2"), ("team", "1"), ("advisor", "1"), ("extra", "2"), ("settings_side", "1")]);
        // num39 is 4 here: the Right of the non-pair point is 120 + 4 + i / 4 (cs 1725-1727).
        assert_eq!(nb(&nav, 17, 1558), (-3, 1559, 1555, 1570));
        assert_eq!(nb(&nav, 17, 1559), (1558, 124, 1556, 1570));
    }

    #[test]
    fn info_zero_is_invalid_and_asks_for_the_last_point_of_the_previous_page() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 17, &[("info", "0")]);
        assert_eq!(nb(&nav, 17, 1558), (-3, -4, -1, -2), "no rewrite with no accessory");
        // The cursor is on 1558 (the default) and 1558 - 1558 >= 0: ChangePoint(1557), which is on page 16, so the
        // request is left for the caller's navigator (cs 1708-1709).
        assert_eq!(env.host.out.point_requests, vec![1557]);
        assert!(!nav.page_mut(17).unwrap().is_valid(&mut env));
    }

    #[test]
    fn info_cursor_past_the_last_accessory_moves_to_it() {
        let (mut nav, mut env) = fresh();
        nav.page_mut(17).unwrap().current_point = 1563;
        state(&mut nav, &mut env, 17, &[("info", "2")]);
        // 1563 - 1558 = 5 >= 2: ChangePoint(1558 + 2 - 1) = 1559, on this page, so the page's current point is 1559.
        assert_eq!(nav.page(17).unwrap().current_point, 1559);
        assert!(env.host.out.point_requests.is_empty());
    }

    /// The page 18 rows: one point per accessory, Down to the next and Up to the previous, the last Down -2.
    #[test]
    fn builder_rows_for_three_accessories() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 18, &[("builder", "3")]);
        assert_eq!(nb(&nav, 18, 6000), (-3, 0, -1, 6001));
        assert_eq!(nb(&nav, 18, 6001), (-3, 10, 6000, 6002));
        assert_eq!(nb(&nav, 18, 6002), (-3, 10, 6001, -2));
        assert_eq!(nb(&nav, 18, 6003), (-3, 20, -1, -2), "beyond the count: the Load values");
    }

    #[test]
    fn builder_twelve_accessories_and_the_last_point() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 18, &[("builder", "12")]);
        assert_eq!(nb(&nav, 18, 6011), (-3, 40, 6010, -2));
        assert_eq!(nb(&nav, 18, 6010), (-3, 40, 6009, 6011));
    }

    #[test]
    fn builder_cursor_past_the_last_accessory_moves_to_it() {
        let (mut nav, mut env) = fresh();
        nav.page_mut(18).unwrap().current_point = 6005;
        state(&mut nav, &mut env, 18, &[("builder", "3")]);
        // 6005 - 6000 = 5 >= 3: ChangePoint(6002), on this page.
        assert_eq!(nav.page(18).unwrap().current_point, 6002);
    }

    #[test]
    fn builder_validity() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 18, &[("builder", "2")]);
        assert!(nav.page_mut(18).unwrap().is_valid(&mut env));
        state(&mut nav, &mut env, 18, &[("builder", "2"), ("player_inventory", "0")]);
        assert!(!nav.page_mut(18).unwrap().is_valid(&mut env));
        state(&mut nav, &mut env, 18, &[("builder", "0")]);
        assert!(!nav.page_mut(18).unwrap().is_valid(&mut env));
    }

    /// The page 19 rows with no buffs drawn and 100 per column: the first point of a column has Up 189 (cs 1985-1990).
    #[test]
    fn buffs_no_buffs_and_no_column_count() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 19, &[]);
        assert_eq!(nb(&nav, 19, 9000), (-3, -4, 189, 9001));
        assert_eq!(nb(&nav, 19, 9049), (-3, -4, 9048, 9050));
        // 9050 is outside the loop (i < 50): its Load values stay.
        assert_eq!(nb(&nav, 19, 9050), (9060, 9040, 9049, 9051));
    }

    /// Two buffs drawn in columns of two: the rows and the Down of the last drawn (cs 1985-1997).
    #[test]
    fn buffs_three_drawn_in_columns_of_two() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 19, &[("buffs_drawn", "3"), ("buffs_per_column", "2")]);
        assert_eq!(nb(&nav, 19, 9000), (9002, -4, 189, 9001));
        assert_eq!(nb(&nav, 19, 9001), (-3, -4, 9000, 308));
        assert_eq!(nb(&nav, 19, 9002), (-3, 9000, 184, 308));
        assert_eq!(nb(&nav, 19, 9003), (-3, 9001, 9002, 308));
    }

    #[test]
    fn buffs_ten_per_column_top_of_the_second_column_is_184() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 19, &[("buffs_drawn", "2"), ("buffs_per_column", "10")]);
        assert_eq!(nb(&nav, 19, 9000), (-3, -4, 189, 9001));
        assert_eq!(nb(&nav, 19, 9010), (-3, 9000, 184, 9011), "a column start past the first 10: Up 184, Right to 9000");
        assert_eq!(nb(&nav, 19, 9009), (-3, -4, 9008, 308), "a column end: Down 308");
    }

    #[test]
    fn buffs_fifty_drawn_in_columns_of_ten() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 19, &[("buffs_drawn", "50"), ("buffs_per_column", "10")]);
        assert_eq!(nb(&nav, 19, 9005), (9015, -4, 9004, 9006));
        assert_eq!(nb(&nav, 19, 9045), (-3, 9035, 9044, 9046));
        assert_eq!(nb(&nav, 19, 9049), (-3, 9039, 9048, 308), "the last drawn: Down 308");
    }

    #[test]
    fn buffs_validity_needs_the_second_equip_page_and_buffs() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 19, &[("equip_page", "2"), ("buffs_drawn", "3")]);
        assert!(nav.page_mut(19).unwrap().is_valid(&mut env));
        state(&mut nav, &mut env, 19, &[("equip_page", "0"), ("buffs_drawn", "3")]);
        assert!(!nav.page_mut(19).unwrap().is_valid(&mut env));
        state(&mut nav, &mut env, 19, &[("equip_page", "2")]);
        assert!(!nav.page_mut(19).unwrap().is_valid(&mut env));
    }

    #[test]
    fn display_doll_is_valid_only_with_the_doll_and_the_inventory() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 20, &[]);
        assert!(!nav.page_mut(20).unwrap().is_valid(&mut env), "no tile entity");
        state(&mut nav, &mut env, 20, &[("tile", "doll")]);
        assert!(nav.page_mut(20).unwrap().is_valid(&mut env));
        state(&mut nav, &mut env, 20, &[("tile", "doll"), ("player_inventory", "0")]);
        assert!(!nav.page_mut(20).unwrap().is_valid(&mut env));
    }

    #[test]
    fn hat_rack_is_valid_only_with_the_rack_and_the_inventory() {
        // uILinkPage3.IsValidEvent (cs 835): playerInventory && tileEntityAnchor.GetTileEntity() is TEHatRack.
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, 21, &[]);
        assert!(!nav.page_mut(21).unwrap().is_valid(&mut env), "no tile entity");
        state(&mut nav, &mut env, 21, &[("tile", "rack")]);
        assert!(nav.page_mut(21).unwrap().is_valid(&mut env));
        state(&mut nav, &mut env, 21, &[("tile", "rack"), ("player_inventory", "0")]);
        assert!(!nav.page_mut(21).unwrap().is_valid(&mut env));
    }

    #[test]
    fn display_doll_enter_moves_to_the_highlighted_slot() {
        let (mut nav, mut env) = fresh();
        env.host.facts.mouse_item_type = 5;
        env.host.facts.highlighted.insert((38, 0));
        env.host.facts.slot_points.insert((SlotArray::Null, 38, 0), 5118);
        nav.page_mut(20).unwrap().enter(&mut env);
        // 5118 is on this page, so the navigator's ChangePoint sets the current point (PageEnv::settle).
        assert_eq!(nav.page(20).unwrap().current_point, 5118);
        assert!(env.host.out.point_requests.is_empty());
    }

    #[test]
    fn the_script_dumps_all_pages_in_id_order() {
        let lines = crate::pages_inventory::run_page_script(SCRIPT).expect("the script runs");
        let headers: Vec<&String> = lines.iter().filter(|l| l.starts_with("page=")).collect();
        // Each state row and the init dump list the 25 pages (the twelve of 9c4a-9c4b and the thirteen of 9c5).
        assert_eq!(headers.len() % 31, 0);
        assert!(lines.iter().any(|l| l.starts_with("page=4 default=400")), "the chest page (9c5) is dumped");
        assert!(lines.iter().any(|l| l.starts_with("page=7 default=180")));
        assert!(lines.iter().any(|l| l.starts_with("page=20 default=5100")));
        assert!(lines.iter().any(|l| l.starts_with("page=21 default=5000")));
        let first = lines.iter().position(|l| l.starts_with("page=21")).expect("page 21 dump");
        assert!(lines[first + 1].starts_with("point=5000 "), "points in insertion order after the header");
    }
}
