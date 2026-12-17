//! The gamepad link pages 0 inventory, 1 coins, 2 ammo and 3 armor (pristine/Terraria/Initializers/UILinksInitializer.cs
//! 199-659; plan 71, step 9, sub-step 9c4a).
//!
//! Each page is a builder that reproduces the C# `Load` block (the points with their neighbours, `PageOnLeft/Right`,
//! `IsValidEvent`, `UpdateEvent`), and `register_inventory_pages` registers them in vanilla's order through
//! `UiLinkNavigator::register_page` (the same API a mod page uses). The builders read the caller's facts only at build
//! time (page 3's `IsSettingsButtonPushedToSide`, cs 536); the update handlers read them on every call through
//! `LinkEnv::host` (a `LinkHost`), so the caller sets `LinkHost::facts` before each navigator call.
//!
//! **Not in this sub-step:** the `OnSpecialInteracts` texts of these pages (the `Inventory`/`HotbarMinus` line of cs
//! 199, 398, 439, 479 and the slot instruction functions of cs 202-206, 401-404, 442-445, 482-...). They need the
//! `InstructionLookup` and the slot items at the call, which the caller owns; they are added by the caller's wiring
//! (see the 9c4a status, gap 1). The points that have one are listed in the tests.
//!
//! Positions: vanilla sets none in `Load`, so every point starts at (0, 0) (`UILinkPoint::new`); the draws write them
//! (9c4c). Vanilla differences: none intended.

use std::any::Any;

use crate::gamepad_ids_gen::page;
use crate::instructions::InstructionLookup;
use crate::item_slot_gamepad::SlotItem;

use crate::key_config::KeyConfiguration;
use crate::link_navigator::{new_shared_shortcuts, NavCx, NavigatorEnv, NavigatorOut, TileEntityKind, UiLinkNavigator};
use crate::links_initializer::{ActiveUiState, LinkFacts, LinkHost, SlotArray};
use crate::pages_inventory_text::{attach_armor_texts, attach_ammo_texts, attach_coins_texts, attach_inventory_texts};
use crate::ui_link::{LinkEnv, UILinkPage, UILinkPoint};

/// The environment the pages run in: the host the handlers downcast to. `change_point` records the request in
/// `host.out.point_requests` (9c4b); `settle` applies the requests for a point of the same page (the navigator's
/// `ChangePoint` on the running page sets `CurrentPoint`, cs 525-533 and 535-556) and leaves the others in the host for
/// the caller's navigator. `change_page` is not reached by pages 0-21 (the travel and swap handlers are the defaults), so
/// it is a no-op here; the caller's environment forwards it to the navigator.
pub struct PageEnv {
    pub host: LinkHost,
}

impl LinkEnv for PageEnv {
    fn change_point(&mut self, point_id: i32) {
        self.host.out.point_requests.push(point_id);
    }
    fn change_page(&mut self, page_id: i32) {
        // Added by 9c6: the menu pages' `ChangePage` calls (1001 to 1002 and 1004, 1002 to 1001, 1005 and 1004) are
        // recorded like the point requests; the caller's navigator applies them after the handler.
        self.host.out.page_requests.push(page_id);
    }
    fn host(&mut self) -> &mut dyn Any {
        &mut self.host
    }
    fn settle(&mut self, page: &mut UILinkPage) {
        let requests = std::mem::take(&mut self.host.out.point_requests);
        for id in requests {
            if page.link_map.contains_key(id) {
                page.current_point = id;
            } else {
                self.host.out.point_requests.push(id);
            }
        }
    }
}

pub(crate) fn link_host(env: &mut dyn LinkEnv) -> &mut LinkHost {
    env.host()
        .downcast_mut::<LinkHost>()
        .expect("pages_inventory: the link environment host is not a LinkHost")
}

fn point(id: i32, left: i32, right: i32, up: i32, down: i32) -> UILinkPoint {
    UILinkPoint::new(id, true, left, right, up, down)
}

// ----- page 0 inventory (cs 199-397) -----

/// `cp2` (page 0 inventory): points 0-49 (the grid), then 300, 309, 310, 301, 302 (the bottom row of the craft and
/// coin strip) and 311 (the journey and craft exit). `DefaultPoint` is 0 (the first key).
pub fn inventory_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    // cs 207-228: the grid. Up is -1 for the first row, Down -2 for the last, Right -4 and Left -3 at the edges.
    for n in 0..=49 {
        let mut p = point(n, n - 1, n + 1, n - 10, n + 10);
        if n < 10 {
            p.up = -1;
        }
        if n >= 40 {
            p.down = -2;
        }
        if n % 10 == 9 {
            p.right = -4;
        }
        if n % 10 == 0 {
            p.left = -3;
        }
        page.link_map.add(n, p);
    }
    // cs 230-238: the grid's edge links.
    {
        let lm = &mut page.link_map;
        lm[9].right = 0;
        lm[19].right = 50;
        lm[29].right = 51;
        lm[39].right = 52;
        lm[49].right = 53;
        lm[0].left = 9;
        lm[10].left = 54;
        lm[20].left = 55;
        lm[30].left = 56;
        lm[40].left = 57;
    }
    // cs 240-246: the strip below the grid and the exit.
    page.link_map.add(300, point(300, 309, 310, 49, -2));
    page.link_map.add(309, point(309, 310, 300, 302, 54));
    page.link_map.add(310, point(310, 300, 309, 301, 50));
    page.link_map.add(301, point(301, 300, 302, 53, 310));
    page.link_map.add(302, point(302, 301, 300, 57, 309));
    page.link_map.add(311, point(311, -3, -4, 40, -2));

    page.on_update(inventory_update);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| link_host(env).facts.player_inventory);
    page.page_on_left = 9;
    page.page_on_right = 2;
    attach_inventory_texts(&mut page);
    page
}

/// `cp2.UpdateEvent` (cs 251-391): the state-dependent neighbours of the grid's bottom row and the strip, and
/// `PageOnLeft`. A branch that does not match leaves the neighbour as it was (the C# writes only in the matched arm).
fn inventory_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let h = link_host(env);
    let f = &h.facts;
    let in_reforge = f.in_reforge_menu;
    let chest = f.chest;
    let npc_shop = f.npc_shop;
    let new_visible = f.new_crafting_ui_visible;
    let flag4 = f.tile_entity == TileEntityKind::HatRack;
    let flag5 = f.tile_entity == TileEntityKind::DisplayDoll;
    let journey = f.journey_mode;
    let creative_blocked = f.creative_menu_blocked_rule();
    let creative_enabled = f.creative_menu_enabled;
    let in_pip = f.in_pip_banner;
    let builder = h.shortcuts.borrow().builderacccount;

    // cs 254 `flag2 = chest != -1`, then `if (NewCraftingUI.Visible) flag2 = false` (cs 259-261).
    let flag2 = chest != -1 && !new_visible;
    let flag3 = npc_shop != 0;

    let lm = &mut page.link_map;
    // cs 263-282: the grid's bottom row Down.
    for i in 40..=49 {
        if in_reforge {
            lm[i].down = if i < 45 { 303 } else { 304 };
        } else if flag2 {
            lm[i].down = 400 + i - 40;
        } else if flag3 {
            lm[i].down = 2700 + i - 40;
        } else if i == 40 && journey && !creative_blocked {
            lm[i].down = 311;
        } else if !new_visible {
            lm[i].down = -2;
        }
    }
    // cs 286-291: the doll's rows (display doll); cs 294-299: the hat rack's.
    if flag5 {
        for j in 41..=48 {
            lm[j].down = 5100 + ((((j - 40) * 10) as f64) / 9.0).round_ties_even() as i32 - 1;
        }
        lm[40].down = 5118;
    }
    if flag4 {
        for k in 44..=45 {
            lm[k].down = 5000 + k - 44;
        }
    }
    // cs 300-341: the strip's neighbours by the open window.
    if new_visible && chest != -1 {
        lm[49].down = 300;
        lm[300].up = 49;
        lm[300].right = 310;
        lm[310].up = 53;
        lm[309].up = 57;
    } else if flag2 {
        lm[300].up = 439;
        lm[300].right = 310;
        lm[300].left = 309;
        let up = if chest < -1 { 505 } else { 504 };
        lm[310].up = up;
        lm[309].up = up;
    } else if flag3 {
        lm[300].up = 2739;
        lm[300].right = 310;
        lm[300].left = 309;
        lm[310].up = 53;
        lm[309].up = 57;
    } else {
        lm[49].down = 300;
        lm[300].up = 49;
        lm[300].right = 301;
        if !new_visible {
            lm[300].left = 302;
        }
        lm[309].up = 302;
        lm[310].up = 301;
    }
    // cs 338-342 (the exit and the strip's Down when the new crafting UI is closed).
    if !new_visible {
        lm[311].right = -1;
        lm[311].down = -1;
        lm[300].down = -1;
    }
    // cs 343-347: the grid's left column links (the pages 1, 2 and 3 entries), then the builder accessory slots (cs
    // 348-364: 6000 to 6008 by `BUILDERACCCOUNT`).
    lm[0].left = 9;
    lm[10].left = 54;
    lm[20].left = 55;
    lm[30].left = 56;
    lm[40].left = 57;
    if builder > 0 {
        lm[0].left = 6000;
    }
    if builder > 2 {
        lm[10].left = 6002;
    }
    if builder > 4 {
        lm[20].left = 6004;
    }
    if builder > 6 {
        lm[30].left = 6006;
    }
    if builder > 8 {
        lm[40].left = 6008;
    }

    // cs 368-392 (the `PageOnLeft` chain: each later test overrides the earlier one).
    page.page_on_left = 9;
    if in_pip {
        page.page_on_left = 22;
    }
    if creative_enabled {
        page.page_on_left = 1005;
    }
    if new_visible {
        page.page_on_left = 24;
    }
    if in_reforge {
        page.page_on_left = 5;
    }
    if flag5 {
        page.page_on_left = 20;
    }
    if flag4 {
        page.page_on_left = 21;
    }
}

// ----- page 1 coins (cs 398-438) -----

/// `cp3` (page 1 coins): points 50-53, `PageOnLeft` 0 and `PageOnRight` 2.
pub fn coins_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for n in 50..=53 {
        page.link_map.add(n, point(n, -3, -4, n - 1, n + 1));
    }
    {
        let lm = &mut page.link_map;
        lm[50].left = 19;
        lm[51].left = 29;
        lm[52].left = 39;
        lm[53].left = 49;
        lm[50].right = 54;
        lm[51].right = 55;
        lm[52].right = 56;
        lm[53].right = 57;
        lm[50].up = 310;
    }
    page.on_update(coins_update);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| link_host(env).facts.player_inventory);
    page.page_on_left = 0;
    page.page_on_right = 2;
    attach_coins_texts(&mut page);
    page
}

/// `cp3.UpdateEvent` (cs 420-434): the Down of point 53 by the open shop, chest and crafting UI.
fn coins_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let f = &link_host(env).facts;
    let npc_shop = f.npc_shop != 0;
    let chest = f.chest != -1;
    let new_visible = f.new_crafting_ui_visible;
    page.link_map[53].down = if npc_shop {
        310
    } else if chest {
        if new_visible {
            310
        } else {
            500
        }
    } else {
        301
    };
}

// ----- page 2 ammo (cs 439-478) -----

/// `cp4` (page 2 ammo): points 54-57, `PageOnLeft` 0 and `PageOnRight` 8. No `IsValidEvent` (always valid).
pub fn ammo_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for n in 54..=57 {
        page.link_map.add(n, point(n, -3, -4, n - 1, n + 1));
    }
    {
        let lm = &mut page.link_map;
        lm[54].left = 50;
        lm[55].left = 51;
        lm[56].left = 52;
        lm[57].left = 53;
        lm[54].right = 10;
        lm[55].right = 20;
        lm[56].right = 30;
        lm[57].right = 40;
        lm[54].up = 309;
    }
    page.on_update(ammo_update);
    page.page_on_left = 0;
    page.page_on_right = 8;
    attach_ammo_texts(&mut page);
    page
}

/// `cp4.UpdateEvent` (cs 461-475): the Down of point 57.
fn ammo_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let f = &link_host(env).facts;
    let npc_shop = f.npc_shop != 0;
    let chest = f.chest != -1;
    let new_visible = f.new_crafting_ui_visible;
    page.link_map[57].down = if npc_shop {
        309
    } else if chest {
        if new_visible {
            310
        } else {
            500
        }
    } else {
        302
    };
}

// ----- page 3 armor (cs 479-659) -----

/// `cp5` (page 3 armor): points 100-119 (armor and accessory slots, the dye column at 120 is 120-129), 120-129 (the
/// dyes and the settings column) and 312-314 (the bottom row). The settings button side is read here, at build time
/// (cs 536), and again on every update. `PageOnLeft` and `PageOnRight` are 8.
pub fn armor_page(host: &LinkHost) -> UILinkPage {
    let side = host.facts.settings_button_pushed_to_side;
    let mut page = UILinkPage::new();
    // cs 501-530: points 100-119.
    for n in 100..=119 {
        let mut p = point(n, n + 10, n - 10, n - 1, n + 1);
        let num7 = n - 100;
        if num7 == 0 {
            p.up = 305;
        }
        if num7 == 10 {
            p.up = 306;
        }
        if num7 == 9 || num7 == 19 {
            p.down = -2;
        }
        if num7 >= 10 {
            p.left = 120 + num7 % 10;
        } else if num7 >= 3 {
            p.right = -4;
        } else {
            p.right = 312 + num7;
        }
        page.link_map.add(n, p);
    }
    // cs 532-569: points 120-129 (the dye column and the settings column).
    for n in 120..=129 {
        let mut p = point(n, -3, n - 10, n - 1, n + 1);
        let num9 = n - 120;
        if num9 == 0 {
            p.up = 307;
        }
        if num9 == 9 {
            p.down = 308;
            p.left = if side { 308 } else { 1557 };
        }
        if num9 == 8 {
            p.left = if side { 1557 } else { 1570 };
        }
        if side && num9 == 7 {
            p.left = 1570;
        }
        page.link_map.add(n, p);
    }
    // cs 571-584: points 312-314.
    for n in 312..=314 {
        let num11 = n - 312;
        let mut p = point(n, 100 + num11, -4, n - 1, n + 1);
        if num11 == 0 {
            p.up = -1;
        }
        if num11 == 2 {
            p.down = -2;
        }
        page.link_map.add(n, p);
    }

    page.on_update(armor_update);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let f = &link_host(env).facts;
        f.player_inventory && f.equip_page == 0
    });
    page.page_on_left = 8;
    page.page_on_right = 8;
    attach_armor_texts(&mut page);
    page
}

/// `cp5.UpdateEvent` (cs 587-656): the accessory column's Down by the extra slots, the left links of the dye column
/// and the settings column by the open windows and the info accessory count. Note the vanilla order: the Left of
/// `base - 2` is written last in both branches, so it wins over the advisor write in the not-settings case when the
/// two are the same point (the 125 case, 9c4a status).
fn armor_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let h = link_host(env);
    let f = &h.facts;
    let side = f.settings_button_pushed_to_side;
    let amount = f.extra_slots_shown();
    let pvp = f.should_pvp_draw;
    let team = f.should_team_select_draw;
    let info = h.shortcuts.borrow().infoacccount;
    let advisor = f.has_space_for_advisor(info);

    let lm = &mut page.link_map;
    // cs 590-600: the Down of the accessory column (107, 117, 127 rows), by the number of extra slots.
    for i in 0..amount {
        lm[107 + i].down = 108 + i;
        lm[127 + i].down = 128 + i;
        lm[117 + i].down = 118 + i;
    }
    lm[107 + amount].down = 308;
    lm[117 + amount].down = 308;
    lm[127 + amount].down = 308;

    // cs 601: the settings column shifts by one when the settings button is at the side and two extra slots show.
    let num40 = if side && amount == 2 { 1 } else { 0 };
    // cs 606-645: the Left of 120-129.
    for j in 120..=129 {
        let num41 = j - 120;
        let mut left = -3;
        if num41 == num40 {
            left = if pvp { 1550 } else { -3 };
        }
        if num41 == 1 + num40 {
            left = if team { 1552 } else { -3 };
        }
        if num41 == 2 + num40 {
            left = if team { 1556 } else { -3 };
        }
        if num41 == 3 + num40 {
            left = if info < 1 {
                -3
            } else if info >= 2 {
                1559
            } else {
                1558
            };
        }
        if num41 == 4 + num40 {
            left = if info < 5 {
                -3
            } else if info >= 6 {
                1563
            } else {
                1562
            };
        }
        if num41 == 5 + num40 {
            left = if info < 9 {
                -3
            } else if info >= 10 {
                1567
            } else {
                1566
            };
        }
        lm[j].left = left;
    }
    // cs 646-655: the last three slots of the column (base = 127 + extra slots).
    let base = 127 + amount;
    if side {
        lm[base].left = 308;
        lm[base - 1].left = 1557;
        if advisor {
            lm[base - 2].left = 1570;
        }
    } else {
        lm[base].left = 1557;
        if advisor {
            lm[base - 1].left = 1570;
        }
        lm[base - 2].left = -3;
    }
}

// ----- registration -----

/// The four pages, registered in vanilla's order (`RegisterPage(cp2, 0)`, `(cp3, 1)`, `(cp4, 2)`, `(cp5, 3)`), each with
/// the automated default (the first key), as `RegisterPage`'s default argument does.
pub fn register_inventory_pages(nav: &mut UiLinkNavigator, host: &LinkHost) {
    nav.register_page(inventory_page(host), page::INVENTORY, true);
    nav.register_page(coins_page(host), page::COINS, true);
    nav.register_page(ammo_page(host), page::AMMO, true);
    nav.register_page(armor_page(host), page::ARMOR, true);
}

/// The pages of the T3 page script, in id order: the twelve of 9c4a-9c4b, the thirteen of 9c5 and the six of 9c6 (the
/// menu, NPC chat, in-game options, fancy UI and creative menu pages 1000-1005, added by 9c6).
pub const SCRIPT_PAGE_IDS: [i32; 31] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 1000, 1001, 1002, 1003,
    1004, 1005,
];

/// A host for the pages with C#'s start values: `chest` -1 (`Player.chest`), the inventory open, the rest 0 or false.
pub fn new_page_host() -> LinkHost {
    let mut host = LinkHost::new(new_shared_shortcuts());
    reset_base(&mut host);
    // Added by 9c6: the trigger keys the page handlers read (the menu pages' Inventory and MouseLeft) exist and are released
    // (`TriggersSet` panics on an unknown key, as `KeyStatus` does).
    for set in [&mut host.text.triggers.current, &mut host.text.triggers.old, &mut host.text.triggers.just_pressed, &mut host.text.triggers.just_released] {
        for name in ["Inventory", "MouseLeft", "HotbarMinus", "HotbarPlus", "MouseRight", "SmartCursor", "Grapple"] {
            set.set_key_bool(name, false);
        }
    }
    host
}

/// The base state of the probe's rows (`csharp/spike/headless/ui_link_pages_script.tsv`): every key at its start value.
pub fn reset_base(host: &mut LinkHost) {
    host.facts = LinkFacts {
        chest: -1,
        talk_npc: -1,
        sign_index: -1,
        player_inventory: true,
        old_page: 1000,
        override_point: -1,
        // Probe run C2 (9c5 page 9): `Main.InPipCrafting` is true at start (`PipsCurrentPage` defaults to `Recipes`,
        // Main.cs 1796 and 2929-2938, not in guide menu). Without it the base row of page 9 has the wrong 11001 sides.
        in_pip_crafting: true,
        ..LinkFacts::default()
    };
    // Added by 9c6: the menu state's start values (`Main.inputTextEscape`, `npcChatRelease`, `mouseLeftRelease` false;
    // `IngameOptions.category` 0; `UILinkPointNavigator.CurrentPage` 0; the menus closed).
    host.main.input_text_escape = false;
    host.main.npc_chat_release = false;
    host.main.mouse_left_release = false;
    host.main.ingame_options_category = 0;
    host.out.gamepad_allow_scrolling = false;
    host.out.page_requests.clear();
    host.out.point_requests.clear();
    let mut sc = host.shortcuts.borrow_mut();
    sc.builderacccount = 0;
    sc.infoacccount = 0;
    sc.buffs_drawn = 0;
    sc.buffs_per_column = 0;
    sc.npcs_icons_total = 0;
    sc.npcs_icons_per_column = 100;
    // Added by 9c5: the Shortcuts start values of the crafting and housing fields (UILinkPointNavigator.cs 22-28: the NPC
    // fields start at -2, the craft icon counts at 100, the ingredients count at 0).
    sc.npcs_hovered_banner = -2;
    sc.npcs_selected_npc = -2;
    sc.craft_icons_per_row = 100;
    sc.craft_icons_per_column = 100;
    sc.craft_current_ingredients_count = 0;
    // Added by 9c6: the menu fields of `Shortcuts` at their start values (the `Default` of `link_navigator.rs`).
    sc.npcchat_buttons_new = false;
    sc.npcchat_buttons_count = 1;
    sc.npcchat_buttons_right = false;
    sc.npcchat_buttons_right2 = false;
    sc.ingameoptions_buttons_left = 0;
    sc.ingameoptions_buttons_right = 0;
    sc.options_button_specialfeature = 0;
    drop(sc);
    host.main.num_available_recipes = 0;
    host.main.focus_recipe = 0;
    host.main.rec_start = 0;
    host.main.hair_start = 0;
    host.main.pips_use_grid = false;
    host.main.sel_clothes = 0;
    host.main.was_dragging_player_audio = false;
    host.main.voice_pitch_offset = 0.0;
}

/// The keys of a page-state row (`state <name> key=value ...`). Booleans are 0 or 1; `tile` is none, doll, rack or other.
pub const STATE_KEYS: &[&str] = &[
    "chest",
    "npc_shop",
    "reforge",
    "new_crafting",
    "journey",
    "creative_blocked",
    "creative_enabled",
    "in_pip",
    "tile",
    "settings_side",
    "pvp",
    "team",
    "extra",
    "advisor",
    "equip_page",
    "player_inventory",
    "builder",
    "info",
    "buffs_drawn",
    "buffs_per_column",
    "npcs_total",
    "npcs_per_column",
    // 9c5 (the pages 4-6, 9-15, 22-24). The facts and the Main/Shortcuts values the page handlers read; the probe sets
    // the ones with a setter and reads the rest through the game (see the note in `ui_link_pages_script.tsv`).
    "hair",
    "clothes",
    "in_guide",
    "craft_classic",
    "ingredients",
    "craft_row",
    "craft_column",
    "recipes",
    "focus",
    "rec_start",
    "hair_start",
    "pips_grid",
    "reforge_item",
    "mouse_stack",
    "npc_hovered",
    "npc_selected",
    "chest_ui",
    "in_pip_crafting",
    "banners",
    "hair_styles",
    "sel_clothes",
    // 9c6 (pages 1000-1005): the menu, NPC chat, options, fancy UI and creative menu gates and the Main values they write.
    "talk",
    "sign",
    "game_menu",
    "menu_ui",
    "in_game_ui",
    "ingame_options",
    "social_invite",
    "current_page",
    "category",
    "bestiary",
    "escape",
    "npc_chat_release",
    "mouse_left_release",
    "override",
    "npc_buttons_new",
    "npc_buttons_count",
    "npc_buttons_right",
    "npc_buttons_right2",
    "options_left",
    "options_right",
    "options_special",
];

/// Applies the base state, then the row's keys (a row is a full description: unlisted keys are at their base value).
pub fn apply_state(host: &mut LinkHost, values: &[(String, String)]) -> Result<(), String> {
    reset_base(host);
    for (key, value) in values {
        let int = || -> Result<i32, String> {
            value.parse::<i32>().map_err(|_| format!("state key {key} needs an integer, got {value}"))
        };
        let flag = || -> Result<bool, String> { Ok(int()? != 0) };
        let f = &mut host.facts;
        match key.as_str() {
            "chest" => f.chest = int()?,
            "npc_shop" => f.npc_shop = int()?,
            "reforge" => f.in_reforge_menu = flag()?,
            "new_crafting" => f.new_crafting_ui_visible = flag()?,
            "journey" => f.journey_mode = flag()?,
            // Read-back only in the probe (vanilla computes CreativeUI.Blocked): the fixture derives it (creative_menu_blocked_rule).
            "creative_blocked" => {
                let _ = flag()?;
            }
            "creative_enabled" => f.creative_menu_enabled = flag()?,
            // The pip page (PipsCurrentPage): the banner page, and InPipCrafting is then InGuideCraftMenu (false), Main.cs 2929-2950.
            "in_pip" => {
                let pip = flag()?;
                f.in_pip_banner = pip;
                f.in_pip_crafting = !pip;
            }
            "tile" => {
                f.tile_entity = match value.as_str() {
                    "none" => TileEntityKind::None,
                    "doll" => TileEntityKind::DisplayDoll,
                    "rack" => TileEntityKind::HatRack,
                    "other" => TileEntityKind::Other,
                    _ => return Err(format!("state tile needs none, doll, rack or other, got {value}")),
                }
            }
            "settings_side" => f.settings_button_pushed_to_side = flag()?,
            "pvp" => f.should_pvp_draw = flag()?,
            "team" => f.should_team_select_draw = flag()?,
            "extra" => f.extra_accessory_slots = int()?,
            "advisor" => f.has_space_for_controller_achievement_advisor = flag()?,
            "equip_page" => f.equip_page = int()?,
            "player_inventory" => f.player_inventory = flag()?,
            "builder" => host.shortcuts.borrow_mut().builderacccount = int()?,
            "info" => host.shortcuts.borrow_mut().infoacccount = int()?,
            "buffs_drawn" => host.shortcuts.borrow_mut().buffs_drawn = int()?,
            "buffs_per_column" => host.shortcuts.borrow_mut().buffs_per_column = int()?,
            "npcs_total" => host.shortcuts.borrow_mut().npcs_icons_total = int()?,
            "npcs_per_column" => host.shortcuts.borrow_mut().npcs_icons_per_column = int()?,
            "hair" => f.hair_window = flag()?,
            "clothes" => f.clothes_window = flag()?,
            "in_guide" => f.in_guide_craft_menu = flag()?,
            "craft_classic" => f.craft_grid_classic = flag()?,
            "ingredients" => host.shortcuts.borrow_mut().craft_current_ingredients_count = int()?,
            "craft_row" => host.shortcuts.borrow_mut().craft_icons_per_row = int()?,
            "craft_column" => host.shortcuts.borrow_mut().craft_icons_per_column = int()?,
            "recipes" => host.main.num_available_recipes = int()?,
            "focus" => host.main.focus_recipe = int()?,
            "rec_start" => {
                let v = int()?;
                host.main.rec_start = v;
                host.facts.rec_start = v;
            }
            "hair_start" => host.main.hair_start = int()?,
            "pips_grid" => host.main.pips_use_grid = flag()?,
            "reforge_item" => f.reforge_item_type = int()?,
            "mouse_stack" => f.mouse_item_stack = int()?,
            "npc_hovered" => host.shortcuts.borrow_mut().npcs_hovered_banner = int()?,
            "npc_selected" => host.shortcuts.borrow_mut().npcs_selected_npc = int()?,
            "chest_ui" => f.chest_or_shop_ui_visible = flag()?,
            "in_pip_crafting" => f.in_pip_crafting = flag()?,
            "banners" => f.any_available_banners = flag()?,
            "hair_styles" => f.hair_styles_available = int()?,
            "sel_clothes" => host.main.sel_clothes = int()?,
            "talk" => f.talk_npc = int()?,
            "sign" => f.sign_index = int()?,
            "game_menu" => f.game_menu = flag()?,
            "menu_ui" => f.menu_ui_visible = flag()?,
            "in_game_ui" => f.in_game_ui_visible = flag()?,
            "ingame_options" => f.ingame_options_window = flag()?,
            "social_invite" => f.social_can_invite = flag()?,
            "current_page" => f.current_page = int()?,
            "category" => host.main.ingame_options_category = int()?,
            "bestiary" => {
                f.active_ui_state = if flag()? { ActiveUiState::Bestiary } else { ActiveUiState::Other }
            }
            "escape" => host.main.input_text_escape = flag()?,
            "npc_chat_release" => host.main.npc_chat_release = flag()?,
            "mouse_left_release" => host.main.mouse_left_release = flag()?,
            "override" => f.override_point = int()?,
            "npc_buttons_new" => host.shortcuts.borrow_mut().npcchat_buttons_new = flag()?,
            "npc_buttons_count" => host.shortcuts.borrow_mut().npcchat_buttons_count = int()?,
            "npc_buttons_right" => host.shortcuts.borrow_mut().npcchat_buttons_right = flag()?,
            "npc_buttons_right2" => host.shortcuts.borrow_mut().npcchat_buttons_right2 = flag()?,
            "options_left" => host.shortcuts.borrow_mut().ingameoptions_buttons_left = int()?,
            "options_right" => host.shortcuts.borrow_mut().ingameoptions_buttons_right = int()?,
            "options_special" => host.shortcuts.borrow_mut().options_button_specialfeature = int()?,
            other => return Err(format!("unknown state key {other}")),
        }
    }
    Ok(())
}

/// One row of the page script: `init` (the page as `Load` leaves it) or `state <name> key=value ...`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageRow {
    pub name: String,
    pub init: bool,
    pub values: Vec<(String, String)>,
}

/// Parses `ui_link_pages_script.tsv`. Blank lines and lines starting with `#` are skipped.
pub fn parse_page_script(text: &str) -> Result<Vec<PageRow>, String> {
    let mut rows = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        let at = |msg: &str| format!("line {}: {msg}", n + 1);
        match fields[0] {
            // The fixture name is documentation only (the probe and the replay read the same rows).
            "header" => {}
            "init" if fields.len() == 1 => rows.push(PageRow { name: "init".into(), init: true, values: vec![] }),
            "state" if fields.len() >= 2 => {
                let mut values = Vec::new();
                for kv in &fields[2..] {
                    let (k, v) = kv.split_once('=').ok_or_else(|| at("expected key=value"))?;
                    if !STATE_KEYS.contains(&k) {
                        return Err(at(&format!("unknown state key {k}")));
                    }
                    values.push((k.to_string(), v.to_string()));
                }
                rows.push(PageRow { name: fields[1].to_string(), init: false, values });
            }
            _ => return Err(at("expected init or state <name> key=value ...")),
        }
    }
    if rows.first().map(|r| r.init) != Some(true) {
        return Err("the script must start with init".into());
    }
    Ok(rows)
}

/// The dump of one page, as the probe prints it (`csharp/spike/headless/UiLinkPagesProbe` lines, no prefix):
/// `page=<id> default=<d> current=<c> left=<l> right=<r> valid=<0|1>` then one line per point in insertion order:
/// `point=<key> enabled=<0|1> left=<l> right=<r> up=<u> down=<d> pos=<x>,<y>`.
pub fn dump_page(page: &mut UILinkPage, env: &mut dyn LinkEnv) -> Vec<String> {
    let valid = page.is_valid(env);
    let mut lines = vec![format!(
        "page={} default={} current={} left={} right={} valid={}",
        page.id,
        page.default_point,
        page.current_point,
        page.page_on_left,
        page.page_on_right,
        u8::from(valid)
    )];
    for (key, p) in page.link_map.iter() {
        lines.push(format!(
            "point={} enabled={} left={} right={} up={} down={} pos={},{}",
            key,
            u8::from(p.enabled),
            p.left,
            p.right,
            p.up,
            p.down,
            p.position.0,
            p.position.1
        ));
    }
    lines
}

/// Runs the page script on the twelve pages of [`SCRIPT_PAGE_IDS`]: the `init` dump, then for each state row the base
/// state plus the row's keys, one `update` of each page that is valid (in id order; the navigator updates only the
/// current page, which is valid, so an invalid page is not updated: 9c4b), and the dump of the twelve pages. Output
/// lines are headed by `init` or `state <name>`.
pub fn run_page_script(text: &str) -> Result<Vec<String>, String> {
    run_rows(text, |_host| {}, false)
}

/// Probe pass E1: the same rows as [`run_page_script`], with the English texts of the caller (`lookup`) and the bindings
/// `kc` (the Redigit gamepad UI mode of vanilla's ProfileGamepadUI, as the probe runs it). Output, per row, as vanilla's
/// text dump (csharp/spike/headless/TextProbe.cs): `[ins-page] init`, or per valid page
/// `[ins-page] state=<name> page=<id> early=<page text> point=<current point>:<point text> late=<page late text>`, and
/// `[ins-page] state=<name> page=<id> invalid` for an invalid page. The texts are read after the row's updates.
pub fn run_page_text_script(text: &str, lookup: Box<dyn InstructionLookup>, kc: KeyConfiguration) -> Result<Vec<String>, String> {
    run_rows(
        text,
        move |host| {
            host.text.lookup = Some(lookup);
            host.text.kc = kc;
            // The probe's base row (TextProbe.cs 203): 58 copper shortswords in the inventory, the mouse empty. The Rust view
            // takes the same items (a weapon: not quick-usable, one stack), so the inventory points read the same texts.
            for slot in 0..58 {
                let sword = SlotItem { item_type: 1, stack: 1, max_stack: 1, damage: 7, use_style: 1, use_time: 20, ..SlotItem::default() };
                host.text.items.items.insert((SlotArray::Inventory, slot), sword);
            }
            // Every known trigger exists in the four sets (vanilla's TriggersSet keys, Triggers.Initialize); the presses are off.
            for set in [&mut host.text.triggers.current, &mut host.text.triggers.old, &mut host.text.triggers.just_pressed, &mut host.text.triggers.just_released] {
                set.setup_keys();
            }
        },
        true,
    )
}

/// Probe pass E1b: `UILinkPointNavigator.GetInstructions()` for the compose states 08 and 09 (the navigator's text, the
/// vanilla `ComposeInstructionsForGamepad` UI branch, PlayerInput.cs 1818-1820). The navigator is on page 0 at its start
/// point (`ResetBase`), with no cursor movement and no suggestion, so the text is the page's early and late parts; the
/// caller's game menu and navigator flags do not change that text (the compose state's other parts are not read here).
#[cfg(test)]
pub(crate) fn navigator_instructions_text(lookup: Box<dyn InstructionLookup>, kc: KeyConfiguration) -> String {
    let mut host = new_page_host();
    host.text.lookup = Some(lookup);
    host.text.kc = kc;
    for set in [&mut host.text.triggers.current, &mut host.text.triggers.old, &mut host.text.triggers.just_pressed, &mut host.text.triggers.just_released] {
        set.setup_keys();
    }
    let mut nav = UiLinkNavigator::new();
    register_inventory_pages(&mut nav, &host);
    crate::pages_equipment::register_equipment_pages(&mut nav, &host);
    crate::pages_containers::register_container_pages(&mut nav, &host);
    crate::pages_menus::register_menu_pages(&mut nav, &host);
    // ResetBase (UiLinkProbe.cs): page 0 is the navigator's page; the menu pages are not current.
    nav.current_page = 0;
    let mut env = PageEnv { host };
    env.host.facts.current_page = 0;
    let navenv = NavigatorEnv::default();
    let mut navout = NavigatorOut::default();
    let triggers = env.host.text.triggers.current.clone();
    let mut cx = NavCx::new(&navenv, &mut env.host, &mut navout);
    nav.get_instructions(&mut cx, &triggers)
}

/// The row loop of both dumps. `setup` sets the host once (after `new_page_host`); `texts` selects the text lines.
fn run_rows(text: &str, setup: impl FnOnce(&mut LinkHost), texts: bool) -> Result<Vec<String>, String> {
    let rows = parse_page_script(text)?;
    let mut host = new_page_host();
    setup(&mut host);
    let mut nav = UiLinkNavigator::new();
    let mut env = PageEnv { host };
    register_inventory_pages(&mut nav, &env.host);
    crate::pages_equipment::register_equipment_pages(&mut nav, &env.host);
    crate::pages_containers::register_container_pages(&mut nav, &env.host);
    crate::pages_menus::register_menu_pages(&mut nav, &env.host);
    let ids = SCRIPT_PAGE_IDS;

    let mut out = Vec::new();
    for row in &rows {
        if row.init {
            out.push(if texts { "[ins-page] init".to_string() } else { "init".to_string() });
        } else {
            apply_state(&mut env.host, &row.values)?;
            if !texts {
                out.push(format!("state {}", row.name));
            }
            // Probe run C2: `NewCraftingUI.OnActivate` calls `UILinkPointNavigator.ChangePage(24)` when the window opens
            // (NewCraftingUI.cs 911-921), so page 24 is entered (its EnterEvent sets the point, NewCraftingUI.cs 273-282).
            if row.values.iter().any(|(k, v)| k == "new_crafting" && v == "1") {
                nav.page_mut(24).expect("registered page").enter(&mut env);
            }
            // Probe run C4: the navigator's statics are the base of the row (ResetBase, UiLinkProbe.cs: page 0, OldPage 1000,
            // no override) plus the row's keys. The loop calls each page through the navigator (see `probe_valid_and_update`),
            // so the statics are read back into the facts after each page (the page rules read them there).
            nav.current_page = env.host.facts.current_page;
            nav.old_page = env.host.facts.old_page;
            nav.override_point = env.host.facts.override_point;
            for id in ids {
                let navenv = NavigatorEnv::default();
                let mut navout = NavigatorOut::default();
                {
                    let mut cx = NavCx::new(&navenv, &mut env.host, &mut navout);
                    nav.probe_valid_and_update(&mut cx, id);
                }
                env.host.facts.current_page = nav.current_page;
                env.host.facts.old_page = nav.old_page;
                env.host.facts.override_point = nav.override_point;
            }
        }
        if texts {
            let name = if row.init { "init" } else { row.name.as_str() };
            if row.init {
                continue;
            }
            for id in ids {
                let page = nav.page_mut(id).expect("registered page");
                if !page.is_valid(&mut env) {
                    out.push(format!("[ins-page] state={name} page={id} invalid"));
                    continue;
                }
                let point = page.current_point;
                let early = page.special_interactions(&mut env);
                let point_text = match page.link_map.get_mut(point) {
                    Some(p) => p.special_interactions(&mut env),
                    None => "<no point>".to_string(),
                };
                let late = page.special_interactions_late(&mut env);
                out.push(format!("[ins-page] state={name} page={id} early={early} point={point}:{point_text} late={late}"));
            }
        } else {
            for id in ids {
                let page = nav.page_mut(id).expect("registered page");
                out.extend(dump_page(page, &mut env));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = include_str!("../../../../csharp/spike/headless/ui_link_pages_script.tsv");

    /// The four pages registered on a fresh navigator with the given host (the caller's facts at build time).
    fn registered(host: &LinkHost) -> UiLinkNavigator {
        let mut nav = UiLinkNavigator::new();
        register_inventory_pages(&mut nav, host);
        nav
    }

    /// Sets the facts of the environment's host to the row (base plus keys) and updates the four pages in order.
    fn state(nav: &mut UiLinkNavigator, env: &mut PageEnv, keys: &[(&str, &str)]) {
        let values: Vec<(String, String)> = keys.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        apply_state(&mut env.host, &values).expect("state keys");
        for id in [page::INVENTORY, page::COINS, page::AMMO, page::ARMOR] {
            nav.page_mut(id).expect("page").update(env);
        }
    }

    /// (left, right, up, down) of a point.
    fn nb(nav: &UiLinkNavigator, page_id: i32, key: i32) -> (i32, i32, i32, i32) {
        let p = nav.page(page_id).expect("page").link_map.get(key).expect("point");
        (p.left, p.right, p.up, p.down)
    }

    fn down(nav: &UiLinkNavigator, page_id: i32, key: i32) -> i32 {
        nb(nav, page_id, key).3
    }

    fn left(nav: &UiLinkNavigator, page_id: i32, key: i32) -> i32 {
        nb(nav, page_id, key).0
    }

    fn fresh() -> (UiLinkNavigator, PageEnv) {
        let host = new_page_host();
        let nav = registered(&host);
        (nav, PageEnv { host })
    }

    #[test]
    fn point_counts_and_default_points() {
        let (nav, _) = fresh();
        assert_eq!(nav.page(0).unwrap().link_map.len(), 56);
        assert_eq!(nav.page(1).unwrap().link_map.len(), 4);
        assert_eq!(nav.page(2).unwrap().link_map.len(), 4);
        assert_eq!(nav.page(3).unwrap().link_map.len(), 33);
        assert_eq!(nav.page(0).unwrap().default_point, 0);
        assert_eq!(nav.page(1).unwrap().default_point, 50);
        assert_eq!(nav.page(2).unwrap().default_point, 54);
        assert_eq!(nav.page(3).unwrap().default_point, 100);
        assert_eq!(nav.point_page(311), Some(0));
        assert_eq!(nav.point_page(129), Some(3));
    }

    #[test]
    fn page_links_and_validity_at_load() {
        let (nav, _) = fresh();
        let p0 = nav.page(0).unwrap();
        assert_eq!((p0.page_on_left, p0.page_on_right), (9, 2));
        let p1 = nav.page(1).unwrap();
        assert_eq!((p1.page_on_left, p1.page_on_right), (0, 2));
        let p2 = nav.page(2).unwrap();
        assert_eq!((p2.page_on_left, p2.page_on_right), (0, 8));
        let p3 = nav.page(3).unwrap();
        assert_eq!((p3.page_on_left, p3.page_on_right), (8, 8));
    }

    /// The initial neighbours, derived by hand from the C# lines (cs = UILinksInitializer.cs). Each row is
    /// (page, point, left, right, up, down).
    #[test]
    fn initial_neighbours_equal_the_hand_derivation() {
        let (nav, _) = fresh();
        let rows: &[(i32, i32, i32, i32, i32, i32)] = &[
            // page 0: grid (cs 205-229), edges (cs 230-238), strip (cs 240-246)
            (0, 0, 9, 1, -1, 10),
            (0, 9, 8, 0, -1, 19),
            (0, 10, 54, 11, 0, 20),
            (0, 19, 18, 50, 9, 29),
            (0, 40, 57, 41, 30, -2),
            (0, 49, 48, 53, 39, -2),
            (0, 300, 309, 310, 49, -2),
            (0, 309, 310, 300, 302, 54),
            (0, 310, 300, 309, 301, 50),
            (0, 301, 300, 302, 53, 310),
            (0, 302, 301, 300, 57, 309),
            (0, 311, -3, -4, 40, -2),
            // page 1 (cs 405-419)
            (1, 50, 19, 54, 310, 51),
            (1, 51, 29, 55, 50, 52),
            (1, 52, 39, 56, 51, 53),
            (1, 53, 49, 57, 52, 54),
            // page 2 (cs 446-460)
            (2, 54, 50, 10, 309, 55),
            (2, 55, 51, 20, 54, 56),
            (2, 56, 52, 30, 55, 57),
            (2, 57, 53, 40, 56, 58),
            // page 3: 100-119 (cs 501-530)
            (3, 100, 110, 312, 305, 101),
            (3, 101, 111, 313, 100, 102),
            (3, 102, 112, 314, 101, 103),
            (3, 103, 113, -4, 102, 104),
            (3, 109, 119, -4, 108, -2),
            (3, 110, 120, 100, 306, 111),
            (3, 119, 129, 109, 118, -2),
            // page 3: 120-129 (cs 532-569)
            (3, 120, -3, 110, 307, 121),
            (3, 127, -3, 117, 126, 128),
            (3, 128, 1570, 118, 127, 129),
            (3, 129, 1557, 119, 128, 308),
            // page 3: 312-314 (cs 571-584)
            (3, 312, 100, -4, -1, 313),
            (3, 314, 102, -4, 313, -2),
        ];
        for &(page_id, key, l, r, u, d) in rows {
            assert_eq!(nb(&nav, page_id, key), (l, r, u, d), "page {page_id} point {key}");
        }
    }

    #[test]
    fn grid_row_zero_and_the_edges_follow_the_order_of_the_insertion() {
        let (nav, _) = fresh();
        let keys: Vec<i32> = nav.page(0).unwrap().link_map.iter().map(|(k, _)| k).collect();
        let mut expected: Vec<i32> = (0..=49).collect();
        expected.extend([300, 309, 310, 301, 302, 311]);
        assert_eq!(keys, expected);
        let keys3: Vec<i32> = nav.page(3).unwrap().link_map.iter().map(|(k, _)| k).collect();
        let mut expected3: Vec<i32> = (100..=129).collect();
        expected3.extend([312, 313, 314]);
        assert_eq!(keys3, expected3);
    }

    #[test]
    fn page0_base_state_rewrites() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[]);
        for k in 40..=48 {
            assert_eq!(down(&nav, 0, k), -2, "down {k}");
        }
        assert_eq!(nb(&nav, 0, 49), (48, 53, 39, 300));
        // The else arm (cs 327-335): Left 302 (`!NewCraftingUI.Visible`), Right 301, Up 49.
        assert_eq!(nb(&nav, 0, 300), (302, 301, 49, -1));
        assert_eq!(down(&nav, 0, 311), -1);
        assert_eq!(nb(&nav, 0, 309).3, 54);
        assert_eq!(nav.page(0).unwrap().link_map[309].up, 302);
        assert_eq!(nav.page(0).unwrap().link_map[310].up, 301);
        assert_eq!(nav.page(0).unwrap().page_on_left, 9);
    }

    #[test]
    fn page0_chest_open_rewrites() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("chest", "3")]);
        for k in 40..=49 {
            assert_eq!(down(&nav, 0, k), 400 + k - 40, "down {k}");
        }
        assert_eq!(nb(&nav, 0, 300), (309, 310, 439, -1));
        assert_eq!(nav.page(0).unwrap().link_map[310].up, 504);
        assert_eq!(nav.page(0).unwrap().link_map[309].up, 504);
        assert_eq!(down(&nav, 0, 311), -1);
        assert_eq!(nav.page(0).unwrap().page_on_left, 9);
    }

    #[test]
    fn page0_chest_with_new_crafting_rewrites() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("chest", "3"), ("new_crafting", "1")]);
        // flag2 is false here: the grid's Down rows are left at their build values (-2).
        for k in 40..=48 {
            assert_eq!(down(&nav, 0, k), -2, "down {k}");
        }
        assert_eq!(down(&nav, 0, 49), 300);
        assert_eq!(nb(&nav, 0, 300), (309, 310, 49, -2));
        assert_eq!(nav.page(0).unwrap().link_map[310].up, 53);
        assert_eq!(nav.page(0).unwrap().link_map[309].up, 57);
        // 311 keeps its build values (no `!NewCraftingUI.Visible` branch).
        assert_eq!(nb(&nav, 0, 311), (-3, -4, 40, -2));
        assert_eq!(nav.page(0).unwrap().page_on_left, 24);
    }

    #[test]
    fn page0_shop_open_rewrites() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("npc_shop", "1")]);
        for k in 40..=49 {
            assert_eq!(down(&nav, 0, k), 2700 + k - 40, "down {k}");
        }
        assert_eq!(nb(&nav, 0, 300), (309, 310, 2739, -1));
        assert_eq!(nav.page(0).unwrap().link_map[310].up, 53);
        assert_eq!(nav.page(0).unwrap().link_map[309].up, 57);
    }

    #[test]
    fn page0_reforge_rewrites_and_page_on_left() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("reforge", "1"), ("in_pip", "1")]);
        for k in 40..=44 {
            assert_eq!(down(&nav, 0, k), 303, "down {k}");
        }
        for k in 45..=48 {
            assert_eq!(down(&nav, 0, k), 304, "down {k}");
        }
        // The else arm of the strip still runs: 49 Down 300, 300 Right 301 and Left 302.
        assert_eq!(nb(&nav, 0, 49).3, 300);
        assert_eq!(nb(&nav, 0, 300), (302, 301, 49, -1));
        // Reforge (5) overrides the pip banner (22).
        assert_eq!(nav.page(0).unwrap().page_on_left, 5);
    }

    #[test]
    fn page0_journey_exit_is_311_on_row_forty() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("journey", "1")]);
        assert_eq!(down(&nav, 0, 40), 311);
        for k in 41..=48 {
            assert_eq!(down(&nav, 0, k), -2, "down {k}");
        }
        // With the creative menu blocked (a talk NPC, CreativeUI.cs 47-52) the row 40 rule does not apply (run C3: the
        // blocked state is derived from the talk NPC, not set as a key).
        let (mut nav2, mut env2) = fresh();
        state(&mut nav2, &mut env2, &[("journey", "1"), ("talk", "5")]);
        assert_eq!(down(&nav2, 0, 40), -2);
    }

    #[test]
    fn page0_display_doll_and_hat_rack_rows() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("tile", "doll")]);
        let doll = [5100, 5101, 5102, 5103, 5105, 5106, 5107, 5108];
        for (i, want) in doll.iter().enumerate() {
            assert_eq!(down(&nav, 0, 41 + i as i32), *want, "doll down {}", 41 + i);
        }
        assert_eq!(down(&nav, 0, 40), 5118);
        assert_eq!(nav.page(0).unwrap().page_on_left, 20);

        let (mut nav2, mut env2) = fresh();
        state(&mut nav2, &mut env2, &[("tile", "rack")]);
        assert_eq!(down(&nav2, 0, 44), 5000);
        assert_eq!(down(&nav2, 0, 45), 5001);
        assert_eq!(nav2.page(0).unwrap().page_on_left, 21);
    }

    #[test]
    fn page0_creative_menu_and_builder_accessories() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("in_pip", "1"), ("creative_enabled", "1")]);
        assert_eq!(nav.page(0).unwrap().page_on_left, 1005);
        let (mut nav2, mut env2) = fresh();
        state(&mut nav2, &mut env2, &[("in_pip", "1")]);
        assert_eq!(nav2.page(0).unwrap().page_on_left, 22);

        let (mut nav3, mut env3) = fresh();
        state(&mut nav3, &mut env3, &[("builder", "3")]);
        assert_eq!(left(&nav3, 0, 0), 6000);
        assert_eq!(left(&nav3, 0, 10), 6002);
        assert_eq!(left(&nav3, 0, 20), 55);
        let (mut nav4, mut env4) = fresh();
        state(&mut nav4, &mut env4, &[("builder", "9")]);
        assert_eq!(left(&nav4, 0, 40), 6008);
    }

    #[test]
    fn page1_coins_rewrites_and_valid() {
        let cases: &[(&[(&str, &str)], i32)] = &[
            (&[], 301),
            (&[("chest", "3")], 500),
            (&[("chest", "3"), ("new_crafting", "1")], 310),
            (&[("npc_shop", "1")], 310),
            (&[("npc_shop", "1"), ("chest", "3")], 310),
            (&[("chest", "3"), ("npc_shop", "0"), ("new_crafting", "1")], 310),
        ];
        for (keys, want) in cases {
            let (mut nav, mut env) = fresh();
            state(&mut nav, &mut env, keys);
            assert_eq!(down(&nav, 1, 53), *want, "keys {keys:?}");
            assert_eq!(nav.page(1).unwrap().link_map[50].up, 310);
        }
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("player_inventory", "0")]);
        assert!(!nav.page_mut(1).unwrap().is_valid(&mut env));
    }

    #[test]
    fn page2_ammo_rewrites() {
        let cases: &[(&[(&str, &str)], i32)] = &[
            (&[], 302),
            (&[("chest", "3")], 500),
            (&[("chest", "3"), ("new_crafting", "1")], 310),
            (&[("npc_shop", "1")], 309),
            (&[("npc_shop", "2"), ("chest", "3")], 309),
            (&[("new_crafting", "1")], 302),
        ];
        for (keys, want) in cases {
            let (mut nav, mut env) = fresh();
            state(&mut nav, &mut env, keys);
            assert_eq!(down(&nav, 2, 57), *want, "keys {keys:?}");
            assert_eq!(nav.page(2).unwrap().link_map[54].up, 309);
        }
        // No IsValidEvent: the page is always valid.
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("player_inventory", "0")]);
        assert!(nav.page_mut(2).unwrap().is_valid(&mut env));
    }

    #[test]
    fn page3_base_rewrites() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[]);
        assert_eq!(down(&nav, 3, 107), 308);
        assert_eq!(down(&nav, 3, 117), 308);
        assert_eq!(down(&nav, 3, 127), 308);
        let mut lefts = vec![-3; 10];
        lefts[7] = 1557; // key 127
        for (i, want) in lefts.iter().enumerate() {
            assert_eq!(left(&nav, 3, 120 + i as i32), *want, "left {}", 120 + i);
        }
        assert!(nav.page_mut(3).unwrap().is_valid(&mut env));
    }

    /// Lefts of 120-129 as an array, for the fixture comparisons below.
    fn lefts_120_129(nav: &UiLinkNavigator) -> [i32; 10] {
        let mut out = [0; 10];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = left(nav, 3, 120 + i as i32);
        }
        out
    }

    #[test]
    fn page3_settings_side_rewrites() {
        // Settings at the side, no extra slots, no pvp, team or info: 127 Left 308, 126 Left 1557.
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("settings_side", "1")]);
        assert_eq!(lefts_120_129(&nav), [-3, -3, -3, -3, -3, -3, 1557, 308, -3, -3]);
        assert_eq!(down(&nav, 3, 107), 308);
    }

    #[test]
    fn page3_two_extra_slots_side_pvp_team_and_advisor() {
        let (mut nav, mut env) = fresh();
        state(
            &mut nav,
            &mut env,
            &[("settings_side", "1"), ("extra", "2"), ("pvp", "1"), ("team", "1"), ("info", "2"), ("advisor", "1")],
        );
        // num40 = 1: the lefts shift by one (cs 607-645), then the base 129 (cs 646-655).
        assert_eq!(lefts_120_129(&nav), [-3, 1550, 1552, 1556, 1559, -3, -3, 1570, 1557, 308]);
        assert_eq!(down(&nav, 3, 107), 108);
        assert_eq!(down(&nav, 3, 108), 109);
        assert_eq!(down(&nav, 3, 109), 308);
        assert_eq!(down(&nav, 3, 117), 118);
        assert_eq!(down(&nav, 3, 118), 119);
        assert_eq!(down(&nav, 3, 119), 308);
        assert_eq!(down(&nav, 3, 127), 128);
        assert_eq!(down(&nav, 3, 128), 129);
        assert_eq!(down(&nav, 3, 129), 308);
    }

    #[test]
    fn page3_one_extra_slot_info_six_and_advisor() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("extra", "1"), ("info", "6"), ("advisor", "1")]);
        assert_eq!(lefts_120_129(&nav), [-3, -3, -3, 1559, 1563, -3, -3, 1570, 1557, -3]);
        assert_eq!(down(&nav, 3, 107), 108);
        assert_eq!(down(&nav, 3, 108), 308);
        assert_eq!(down(&nav, 3, 127), 128);
        assert_eq!(down(&nav, 3, 128), 308);
        assert_eq!(down(&nav, 3, 117), 118);
        assert_eq!(down(&nav, 3, 118), 308);
    }

    #[test]
    fn page3_two_extra_slots_info_ten() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("extra", "2"), ("info", "10")]);
        assert_eq!(lefts_120_129(&nav), [-3, -3, -3, 1559, 1563, 1567, -3, -3, -3, 1557]);
        assert_eq!(down(&nav, 3, 109), 308);
        assert_eq!(down(&nav, 3, 129), 308);
    }

    #[test]
    fn page3_pvp_team_and_info_nine_ends_with_the_trailing_minus_one() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("pvp", "1"), ("team", "1"), ("info", "9")]);
        // 125 is first 1566 (info 9) and then -3 by the trailing write (cs 651-653 in the not-side branch).
        assert_eq!(lefts_120_129(&nav), [1550, 1552, 1556, 1559, 1563, -3, -3, 1557, -3, -3]);
    }

    #[test]
    fn page3_visibility_needs_the_inventory_and_no_equip_page() {
        let (mut nav, mut env) = fresh();
        state(&mut nav, &mut env, &[("equip_page", "1")]);
        assert!(!nav.page_mut(3).unwrap().is_valid(&mut env));
        let (mut nav2, mut env2) = fresh();
        state(&mut nav2, &mut env2, &[("player_inventory", "0")]);
        assert!(!nav2.page_mut(3).unwrap().is_valid(&mut env2));
    }

    #[test]
    fn page_script_parses_and_runs() {
        let rows = parse_page_script(SCRIPT).expect("the checked-in script parses");
        assert!(rows[0].init);
        assert!(rows.len() >= 10);
        let lines = run_page_script(SCRIPT).expect("the script runs");
        assert_eq!(lines[0], "init");
        assert!(lines.iter().any(|l| l == "state base"));
        assert!(lines.iter().any(|l| l.starts_with("page=3 default=100")));
    }

    /// Writes the Rust side of the page comparison (plan 71, 9c4a): `UI_LINK_PAGES_SCRIPT=<tsv>` and `UI_LINK_PAGES_DUMP=<file>`.
    /// Ignored by default; run with `-- --ignored write_pages_dump`.
    #[test]
    #[ignore]
    fn write_pages_dump() {
        let path = std::env::var("UI_LINK_PAGES_SCRIPT").expect("set UI_LINK_PAGES_SCRIPT");
        let out = std::env::var("UI_LINK_PAGES_DUMP").expect("set UI_LINK_PAGES_DUMP");
        let text = std::fs::read_to_string(path).expect("read the script");
        let lines = run_page_script(&text).expect("the script runs");
        std::fs::write(out, lines.join("\n") + "\n").expect("write the dump");
    }

    /// Probe run C4 (`UiLinkProbe.cs` RunPages calls each valid page's `Update()`): page 9's update moves its point 1500 to
    /// 1501 when `OverridePoint == -1` (UILinksInitializer.cs 1186-1212). That `ChangePoint` runs `ProcessChanges` (cs
    /// 535-556): the navigator switches from page 1000 to page 9, so page 9's `EnterEvent` runs (cs 1294-1296:
    /// `Main.PipsUseGrid = false`). The big banner page 23 then finds no grid (cs 2063) and is not valid, with `left` 0.
    #[test]
    fn banners_big_page_9_change_point_enters_page_9_and_clears_the_grid() {
        let out = run_page_script("init\nstate banners_big banners=1 pips_grid=1\n").expect("the script runs");
        let start = out.iter().position(|l| l == "state banners_big").expect("the row");
        let row = &out[start..];
        assert!(row.iter().any(|l| l.starts_with("page=9 ") && l.contains(" current=1501 ")), "cs 1206-1208 and 535-556");
        assert!(row.iter().any(|l| l.starts_with("page=23 ") && l.ends_with(" left=0 right=22 valid=0")), "cs 1296 and 2063");
    }

    /// Probe run C4: with no grid (no `pips_grid` key, `Main.PipsUseGrid` false) page 23 is invalid (cs 2063), and page 9
    /// still takes its step to 1501 (`OverridePoint` -1, cs 1206-1208).
    #[test]
    fn banners_small_row_keeps_page_9_and_page_23_stays_invalid_without_the_grid() {
        let out = run_page_script("init\nstate banners_small banners=1\n").expect("the script runs");
        let start = out.iter().position(|l| l == "state banners_small").expect("the row");
        let row = &out[start..];
        assert!(row.iter().any(|l| l.starts_with("page=9 ") && l.contains(" current=1501 ")), "cs 1206-1208 (OverridePoint -1)");
        assert!(row.iter().any(|l| l.starts_with("page=23 ") && l.ends_with(" valid=0")), "cs 2063: no grid");
    }

    #[test]
    fn page_script_rejects_bad_rows() {
        assert!(parse_page_script("state a chest=1\n").is_err(), "must start with init");
        assert!(parse_page_script("init\nstate a bogus=1\n").is_err());
        // A bad value parses (the key is known) and fails when the row is applied.
        assert!(parse_page_script("init\nstate a tile=sofa\n").is_ok());
        assert!(run_page_script("init\nstate a tile=sofa\n").is_err());
        assert!(run_page_script("init\nstate a chest=x\n").is_err());
    }

    /// Probe pass E1: the page texts of the script rows (`run_page_text_script`) with the real English and glyphs and the
    /// Redigit gamepad UI bindings, written to `pages.rust.dump` in `TRS_TEXT_DUMP_DIR` (compared by tools/text-dump-check.py).
    #[test]
    #[ignore]
    fn write_page_text_dump() {
        let dir = std::env::var("TRS_TEXT_DUMP_DIR").expect("TRS_TEXT_DUMP_DIR");
        let lookup = crate::text_dump::TsvEnglish::load(&crate::text_dump::GLYPHS);
        let mut profile = crate::profile::PlayerInputProfile::new("test");
        profile.initialize(crate::enums::PresetProfiles::Redigit, &mut |kc, s, m| crate::presets_gen::reset(kc, s, m));
        let kc: KeyConfiguration = profile.mode(crate::enums::InputMode::XBoxGamepadUI).clone();
        let lines = run_page_text_script(SCRIPT, Box::new(lookup), kc).expect("the script runs");
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(format!("{dir}/pages.rust.dump"), text).expect("write pages.rust.dump");
    }
}
