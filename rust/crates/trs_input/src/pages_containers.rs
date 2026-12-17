//! The gamepad link pages of the containers, the reforge, the NPC housing and the banner claiming (plan 71, step 9,
//! sub-step 9c5): page 4 chest (`UILinksInitializer.cs` 660-744, cp6), page 13 NPC shop (836-873, uILinkPage4), page 5
//! reforge (875-905, cp7), page 6 NPC housing and banners (906-989, cp8), page 22 claim banners small (2004-2033,
//! uILinkPage9) and page 23 claim banners big (2034-2066, cp22).
//!
//! The crafting pages 9, 10 and 24 are in [`crate::pages_crafting`]; the hair and clothes windows (11, 12, 14, 15) are in
//! [`crate::pages_world`]. [`register_container_pages`] registers all 13 pages of this sub-step in vanilla's order (4, 13,
//! 5, 6, 9, 10, 11, 12, 14, 15, 24, 22, 23).
//!
//! The helpers at the top are shared by the three modules: the point and page text wrappers, the slot texts with a
//! context (`ItemSlot.GetGamepadInstructions(context)` and the `ref` overload), the craft slot text, the thumbstick step
//! of the colour pages, and the `Command` builders with a formatted text (`Language.GetTextValue(key, arg)`).
//!
//! Vanilla differences: none intended. The `Main.*` writes of the pages go to [`crate::links_initializer::MainState`],
//! the `UILinkPointNavigator` calls to `LinkEnv::change_point`, the sounds, UI calls and locks to [`LinkHostOut`].

use crate::gamepad_ids_gen::page;
use crate::instructions::build_command;
use crate::item_slot_gamepad::get_craft_slot_gamepad_instructions;
use crate::item_slot_instructions::{gamepad_instructions_context, gamepad_instructions_ref};
use crate::link_navigator::UiLinkNavigator;
use crate::links_initializer::{
    can_execute_input_command, corner_wrap_from_left_to_right, LinkHost, SlotArray, UiCall, SOUND_SLIDER,
};
use crate::pages_crafting::{craft_big_page, craft_small_page, new_crafting_page};
use crate::pages_inventory::link_host;
use crate::pages_inventory_text::{inventory_line, mouse_left_text, slot_text};
use crate::pages_world::{clothes_colour_page, clothes_style_page, hair_colour_page, hair_style_page};
use crate::ui_link::{LinkEnv, UILinkPage, UILinkPoint};

/// The colour pages' thumbstick step (`UILinksInitializer.cs` 1440-1441 page 12, 1828-1829 page 15): the thumbstick X outside
/// the interface dead zone, moved by at most 1/120 per call with `MathHelper.Lerp(0, 1/120, t) * Math.Sign(x)`.
pub fn stick_step(x: f32, dead_zone: f32) -> f32 {
    if x < 0.0 - dead_zone || x > dead_zone {
        let t = (x.abs() - dead_zone) / (1.0 - dead_zone);
        let lerp = 0.0 + (1.0 / 120.0 - 0.0) * t;
        let sign = if x > 0.0 { 1.0 } else { -1.0 };
        lerp * sign
    } else {
        0.0
    }
}

/// The text of a point with the page's `LinkHost` (a `fn` of the host and the point id; the key is the id on these pages).
pub(crate) fn point_text(
    f: fn(&mut LinkHost, i32) -> String,
) -> impl FnMut(&mut UILinkPoint, &mut dyn LinkEnv) -> String + 'static {
    move |p: &mut UILinkPoint, env: &mut dyn LinkEnv| f(link_host(env), p.id)
}

/// The `MouseLeft` text (`value` of cs 107 and `Lang.misc[53]` with `BuildCommand`).
pub(crate) fn mouse_left_point(h: &mut LinkHost, _id: i32) -> String {
    mouse_left_text(h)
}

/// `Lang.misc[53].Value` on its own (no `BuildCommand`; the reforge's point 304, cs 881). Page-level `on_special_interacts`
/// of these pages prints the inventory line instead.
pub(crate) fn plain_text(h: &LinkHost, key: &str) -> String {
    h.text.lookup.as_deref().expect("the text lookup is set").text(key)
}

/// `PlayerInput.BuildCommand(text, KeyStatus[name] ...)` with the text key given.
pub(crate) fn command(h: &LinkHost, text_key: &str, names: &[&str]) -> String {
    crate::pages_inventory_text::command(h, text_key, names)
}

/// `PlayerInput.BuildCommand(Language.GetTextValue(key, arg), KeyStatus[name] ...)`: the text with `{0}` replaced.
pub(crate) fn command_arg(h: &LinkHost, text_key: &str, arg: &str, names: &[&str]) -> String {
    let t = &h.text;
    let lookup = t.lookup.as_deref().expect("the text lookup is set");
    let text = lookup.text_with_arg(text_key, arg);
    let lists: Vec<&[String]> = names.iter().map(|n| t.kc.key_status[*n].as_slice()).collect();
    build_command(&text, &lists, lookup)
}

/// `PlayerInput.BuildCommand(Language.GetTextValue(key), RightStickGlyphBinding)` (cs 947): the glyph binding of the
/// right stick is the literal list `RightStickAxis` (`UILinksInitializer.cs` 27), not a `KeyStatus` entry.
pub(crate) fn right_stick_command(h: &LinkHost, text_key: &str) -> String {
    let t = &h.text;
    let lookup = t.lookup.as_deref().expect("the text lookup is set");
    let text = lookup.text(text_key);
    let binding = vec!["RightStickAxis".to_string()];
    build_command(&text, &[binding.as_slice()], lookup)
}

/// Probe pass E1b: the slot helpers read the page facts at the call, as the C# reads the statics
/// (`Main.bannerUI.AnyAvailableBanners`, `Player.Settings.CraftingGridControl`, `Main.InGuideCraftMenu`). The text host's
/// copies are synced from the facts before each helper call; without the sync a stale guide flag from an earlier row
/// reached the craft slot text.
pub(crate) fn sync_text_facts(h: &mut LinkHost) {
    h.text.items.banners = h.facts.any_available_banners;
    h.text.slot_env.crafting_grid_classic = h.facts.craft_grid_classic;
    h.text.slot_env.in_guide_craft_menu = h.facts.in_guide_craft_menu;
}

/// `ItemSlot.GetGamepadInstructions(context)` (the short overload, cs 3965-3968): the host's single item is not used.
pub(crate) fn context_text(h: &mut LinkHost, context: i32) -> String {
    sync_text_facts(h);
    let t = &mut h.text;
    let lookup = t.lookup.as_deref().expect("the text lookup is set");
    let mut out = Vec::new();
    let text = gamepad_instructions_context(
        &mut t.items,
        &mut t.slot_env,
        &mut t.input_state,
        &mut t.input_env,
        context,
        &t.triggers,
        &t.kc,
        lookup,
        &mut out,
    );
    h.out.slot_effects.extend(out);
    text
}

/// The late text of the pages that show the crafting window's slot instructions: `GetGamepadInstructions(InPipBanner ?
/// 35 : 22)` (page 9 cs 1160, page 10 cs 1310).
pub(crate) fn pip_or_craft_late_text(page: &mut UILinkPage, env: &mut dyn LinkEnv) -> String {
    let _ = page;
    let in_pip = link_host(env).facts.in_pip_banner;
    context_text(link_host(env), if in_pip { 35 } else { 22 })
}

/// The late text of the banner pages: `GetGamepadInstructions(35)` (page 22 cs 2006, page 23 cs 2036).
pub(crate) fn banner_late_text(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> String {
    context_text(link_host(env), 35)
}

/// The two kinds of `ref` item of the pages: `Main.reforgeItem` (page 5) and `Main.guideItem` (page 9 point 1500).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RefItem {
    Reforge,
    Guide,
}

/// `ItemSlot.GetGamepadInstructions(ref Main.reforgeItem, 5)` (cs 879) and `(ref Main.guideItem, 7)` (cs 1169): the item is
/// copied into the static array, the array overload runs and the item is copied back (see `gamepad_instructions_ref`).
pub(crate) fn ref_item_text(h: &mut LinkHost, which: RefItem, context: i32) -> String {
    let t = &mut h.text;
    let lookup = t.lookup.as_deref().expect("the text lookup is set");
    let mut item = match which {
        RefItem::Reforge => std::mem::take(&mut t.items.reforge),
        RefItem::Guide => std::mem::take(&mut t.items.guide),
    };
    let mut out = Vec::new();
    let text = gamepad_instructions_ref(
        &mut item,
        &mut t.items,
        &mut t.slot_env,
        &mut t.input_state,
        &mut t.input_env,
        context,
        &t.triggers,
        &t.kc,
        lookup,
        &mut out,
    );
    match which {
        RefItem::Reforge => t.items.reforge = item,
        RefItem::Guide => t.items.guide = item,
    }
    h.out.slot_effects.extend(out);
    text
}

/// `ItemSlot.GetCraftSlotGamepadInstructions()` (page 9 point 1501, cs 1249; ItemSlot.cs 4632-4646).
pub(crate) fn craft_slot_text(h: &mut LinkHost) -> String {
    sync_text_facts(h);
    let t = &mut h.text;
    let lookup = t.lookup.as_deref().expect("the text lookup is set");
    let mut out = Vec::new();
    let text = get_craft_slot_gamepad_instructions(&mut t.slot_env, &mut t.items, &t.triggers, &t.kc, lookup, &mut out);
    h.out.slot_effects.extend(out);
    text
}

/// The `Inventory` and `HotbarMinus/Plus` line as a page text (cs 660-662, 836-838, 875-877, ...).
pub(crate) fn page_line(_page: &mut UILinkPage, env: &mut dyn LinkEnv) -> String {
    inventory_line(link_host(env))
}

/// Registers the 13 pages of 9c5 in vanilla's order (`UILinksInitializer.cs`: 744 page 4, 873 page 13, 905 page 5, 989
/// page 6, 1307 page 9, 1386 page 10, 1428 page 11, 1469 page 12, 1809 page 14, 1897 page 15, 1964 page 24, 2033 page 22,
/// 2066 page 23). Page 4 takes `automatedDefault: false` (cs 744); the others the default (true).
pub fn register_container_pages(nav: &mut UiLinkNavigator, host: &LinkHost) {
    nav.register_page(chest_page(host), page::CHEST, false);
    nav.register_page(npc_shop_page(host), page::NPC_SHOP, true);
    nav.register_page(reforge_page(host), page::REFORGE, true);
    nav.register_page(housing_page(host), page::NPC_HOUSING, true);
    nav.register_page(craft_small_page(host), page::CRAFT_SMALL, true);
    nav.register_page(craft_big_page(host), page::CRAFTS_BIG, true);
    nav.register_page(hair_style_page(host), page::HAIR_CUSTOMIZATION_STYLE, true);
    nav.register_page(hair_colour_page(host), page::HAIR_CUSTOMIZATION_COLOR, true);
    nav.register_page(clothes_style_page(host), page::CLOTH_CUSTOMIZATION_STYLE, true);
    nav.register_page(clothes_colour_page(host), page::CLOTH_CUSTOMIZATION_COLOR, true);
    nav.register_page(new_crafting_page(host), page::NEW_CRAFTING, true);
    nav.register_page(banner_small_page(host), page::CLAIM_BANNERS_SMALL, true);
    nav.register_page(banner_big_page(host), page::CLAIM_BANNERS_BIG, true);
}

// ----- page 4 chest (cs 660-744, cp6) -----

/// `value8` (cs 662-688): the chest's slot instructions. The chest state picks the array and the context: -1 none, -2 the
/// bank (context 4), -3 bank2 (4), -4 bank3 (4), -5 bank4 (32), otherwise the open chest (3).
fn chest_point_text(h: &mut LinkHost, id: i32) -> String {
    let slot = id - 400;
    let (array, context) = match h.facts.chest {
        -1 => return String::new(),
        -2 => (SlotArray::Bank, 4),
        -3 => (SlotArray::Bank2, 4),
        -4 => (SlotArray::Bank3, 4),
        -5 => (SlotArray::Bank4, 32),
        _ => (SlotArray::Chest, 3),
    };
    slot_text(h, array, context, slot)
}

/// `cp6` (page 4, cs 690-732). The 40 slots 400-439 (a 10 x 4 grid), then the six points 500-505 (the MouseLeft points
/// beside the grid's right column), with the bank's `Down` rule in the update.
pub fn chest_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.on_special_interacts(page_line);
    for n in 400..=439 {
        let k = n - 400;
        let mut p = UILinkPoint::new(n, true, n - 1, n + 1, n - 10, n + 10);
        if k < 10 {
            p.up = 40 + k;
        }
        if k >= 30 {
            p.down = -2;
        }
        if k % 10 == 9 {
            p.right = -4;
        }
        if k % 10 == 0 {
            p.left = -3;
        }
        p.on_special_interacts(point_text(chest_point_text));
        page.link_map.add(n, p);
    }
    // cs 713-718 (the Add order: 500, 501, 502, 503, 505, 504), the Right and Down links cs 725-731.
    let extra = [(500, 409, -4, 53, 501), (501, 419, -4, 500, 502), (502, 429, -4, 501, 503), (503, 439, -4, 502, 505), (505, 439, -4, 503, 504), (504, 439, -4, 505, 310)];
    for (id, left, right, up, down) in extra {
        let mut p = UILinkPoint::new(id, true, left, right, up, down);
        p.on_special_interacts(point_text(mouse_left_point));
        page.link_map.add(id, p);
    }
    page.link_map[409].right = 500;
    page.link_map[419].right = 501;
    page.link_map[429].right = 502;
    page.link_map[439].right = 503;
    page.link_map[439].down = 300;
    page.page_on_left = 0;
    page.page_on_right = 0;
    page.default_point = 400;
    page.on_update(chest_update);
    // cp6.IsValidEvent (cs 745): the inventory is open, a chest is open (chest != -1) and the new crafting UI is not visible.
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let f = &link_host(env).facts;
        f.player_inventory && f.chest != -1 && !f.new_crafting_ui_visible
    });
    page
}

/// `cp6.UpdateEvent` (cs 733-742): 505's Down is 310 while the chest is a bank (`chest < -1`), else 504.
fn chest_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let chest = link_host(env).facts.chest;
    page.link_map[505].down = if chest < -1 { 310 } else { 504 };
}

// ----- page 13 NPC shop (cs 836-873, uILinkPage4) -----

/// `value11` (cs 838-846): the shop's slot instructions with context 15 (empty with no shop open).
fn shop_point_text(h: &mut LinkHost, id: i32) -> String {
    if h.facts.npc_shop == 0 {
        return String::new();
    }
    slot_text(h, SlotArray::Shop, 15, id - 2700)
}

/// `uILinkPage4` (page 13, cs 847-874): the 40 shop slots 2700-2739 (a 10 x 4 grid), the 2739 Down to 300 (cs 870). Valid
/// with the player's inventory open and a shop (cs 874).
pub fn npc_shop_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.on_special_interacts(page_line);
    for n in 2700..=2739 {
        let k = n - 2700;
        let mut p = UILinkPoint::new(n, true, n - 1, n + 1, n - 10, n + 10);
        if k < 10 {
            p.up = 40 + k;
        }
        if k >= 30 {
            p.down = -2;
        }
        if k % 10 == 9 {
            p.right = -4;
        }
        if k % 10 == 0 {
            p.left = -3;
        }
        p.on_special_interacts(point_text(shop_point_text));
        page.link_map.add(n, p);
    }
    page.link_map[2739].down = 300;
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let f = &link_host(env).facts;
        f.player_inventory && f.npc_shop != 0
    });
    page.page_on_left = 0;
    page.page_on_right = 0;
    page
}

// ----- page 5 reforge (cs 875-905, cp7) -----

/// `cp7` (page 5): the reforge item (303, both sides to 304 while an item is in the slot) and the "Select" text (304).
pub fn reforge_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.link_map.add(303, UILinkPoint::new(303, true, 304, 304, 40, -2));
    page.link_map.add(304, UILinkPoint::new(304, true, 303, 303, 40, -2));
    page.on_special_interacts(page_line);
    page.link_map[303].on_special_interacts(point_text(reforge_item_point));
    page.link_map[304].on_special_interacts(point_text(reforge_select_point));
    page.on_update(reforge_update);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let f = &link_host(env).facts;
        f.player_inventory && f.in_reforge_menu
    });
    page.on_enter(reforge_enter);
    page.page_on_left = 0;
    page.page_on_right = 0;
    page
}

/// `value12` (cs 879): `GetGamepadInstructions(ref Main.reforgeItem, 5)`.
fn reforge_item_point(h: &mut LinkHost, _id: i32) -> String {
    ref_item_text(h, RefItem::Reforge, 5)
}

/// `Lang.misc[53].Value` (cs 881): "Select" with no binding glyph.
fn reforge_select_point(h: &mut LinkHost, _id: i32) -> String {
    plain_text(h, "LegacyMisc.53")
}

/// `cp7.UpdateEvent` (cs 882-903): with an item the 303 points both sides to 304; without one, 303 moves to 303 when the
/// current point is 304 (no override), and its sides are -3 and -4.
fn reforge_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (item_type, override_point) = {
        let f = &link_host(env).facts;
        (f.reforge_item_type, f.override_point)
    };
    if item_type > 0 {
        page.link_map[303].left = 304;
        page.link_map[303].right = 304;
    } else {
        if override_point == -1 && page.current_point == 304 {
            env.change_point(303);
        }
        page.link_map[303].left = -3;
        page.link_map[303].right = -4;
    }
}

/// `cp7.EnterEvent` (cs 901-903): `PlayerInput.LockGamepadButtons("MouseLeft")`.
fn reforge_enter(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    link_host(env).out.lock_gamepad_buttons.push("MouseLeft");
}

// ----- page 6 NPC housing and banners (cs 906-989, cp8) -----

/// The full name of an NPC index for the housing text (`Main.npc[i].FullName`; empty when the caller did not fill it).
fn npc_name(h: &LinkHost, npc: i32) -> String {
    h.facts.npc_full_names.get(&npc).cloned().unwrap_or_default()
}

/// `cp8.OnSpecialInteracts` (cs 907-955): the inventory line, then with the housing cursor the evict, check or assign
/// text (Grapple), the aim text (the right stick), and the Grapple press that moves, evicts or checks the NPC.
fn housing_page_text(page: &mut UILinkPage, env: &mut dyn LinkEnv) -> String {
    let h = link_host(env);
    let mut text = inventory_line(h);
    if h.facts.housing_cursor_active {
        let at_600 = page.current_point == 600;
        let hovered = h.shortcuts.borrow().npcs_hovered_banner;
        let selected = h.shortcuts.borrow().npcs_selected_npc;
        let hovered_banner = hovered >= 0;
        if hovered_banner {
            text += &command_arg(h, "UI.HousingEvict", &npc_name(h, hovered), &["Grapple"]);
        } else if at_600 {
            text += &command(h, "LegacyMisc.70", &["Grapple"]);
        } else if selected >= 0 {
            text += &command_arg(h, "UI.HousingAssign", &npc_name(h, selected), &["Grapple"]);
        }
        if can_execute_input_command(&h.facts) && h.text.triggers.just_pressed.grapple() {
            let (x, y) = h.facts.housing_tile;
            if hovered_banner {
                h.out.ui_calls.push(UiCall::WorldKickOut(hovered));
                h.out.sounds.push(SOUND_SLIDER);
            } else if at_600 {
                h.out.ui_calls.push(UiCall::PerformHousingCheck(x, y));
            } else if selected >= 0 {
                h.out.ui_calls.push(UiCall::TryMovingNpc(x, y, selected));
            }
            h.out.lock_gamepad_buttons.push("Grapple");
            h.out.revert_to_mouse_mode += 1;
        }
        text += &right_stick_command(h, "UI.HousingAim");
    }
    text
}

/// `cp8.UpdateEvent` (cs 956-985): the Up, Down, Left and Right of the 50 house icons (600-649) from the icons per column
/// and the total (`NPCS_IconsPerColumn` 0 means 100). The top row goes to the Equip tabs 305-307 (by the row).
fn housing_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (per_column, total) = {
        let sc = link_host(env).shortcuts.borrow();
        (sc.npcs_icons_per_column, sc.npcs_icons_total)
    };
    let per = if per_column == 0 { 100 } else { per_column };
    for i in 0..50 {
        let id = 600 + i;
        let up = if i % per == 0 {
            if i >= per * 2 {
                307
            } else if i >= per {
                306
            } else {
                305
            }
        } else {
            id - 1
        };
        let down = if (i + 1) % per == 0 || i == total - 1 { 308 } else { id + 1 };
        let left = if i < total - per { id + per } else { -3 };
        let right = if i < per { -4 } else { id - per };
        let p = &mut page.link_map[id];
        p.up = up;
        p.down = down;
        p.left = left;
        p.right = right;
    }
}

/// `cp8` (page 6, cs 951-954): 600-650 (51 points), with the housing text. Valid with the inventory open on the NPC housing tab
/// (`Main.EquipPage == 1`, cs 986). Its page sides are 8.
pub fn housing_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    for n in 600..=650 {
        page.link_map.add(n, UILinkPoint::new(n, true, n + 10, n - 10, n - 1, n + 1));
    }
    page.on_special_interacts(housing_page_text);
    page.on_update(housing_update);
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let f = &link_host(env).facts;
        f.player_inventory && f.equip_page == 1
    });
    page.page_on_left = 8;
    page.page_on_right = 8;
    page
}

// ----- page 22 claim banners small (cs 2004-2033, uILinkPage9) -----

/// `uILinkPage9`'s point 12000 text (cs 2010-2017): "Claim" with the left and right mouse, when the mouse can take the
/// banner (empty, or the banner's type with room in the stack).
fn banner_claim_point(h: &mut LinkHost, _id: i32) -> String {
    let f = &h.facts;
    let mut text = String::new();
    if f.mouse_item_stack <= 0 || (f.mouse_item_type == f.banner_focused_item_type && f.mouse_item_stack < f.mouse_item_max_stack) {
        text += &command(h, "UI.GamepadClaimBanner", &["MouseLeft", "MouseRight"]);
    }
    text
}

/// `uILinkPage9.ReachEndEvent` (cs 2018-2023): `NavigatePipsList(yOffset)`, +1 for -2, -1 for -1, 0 otherwise.
fn banner_small_reach_end(_page: &mut UILinkPage, env: &mut dyn LinkEnv, _current: i32, next: i32) {
    let y_offset = (next == -2) as i32 - (next == -1) as i32;
    link_host(env).out.ui_calls.push(UiCall::BannerNavigatePipsList(y_offset));
}

/// `uILinkPage9.EnterEvent` (cs 2024-2028): no pip grid, lock "MouseLeft".
fn banner_small_enter(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let h = link_host(env);
    h.main.pips_use_grid = false;
    h.out.lock_gamepad_buttons.push("MouseLeft");
}

/// `uILinkPage9` (page 22): the single point 12000 (the claim), the Left to the crafting station's 11001 side and the
/// Right to 0. Valid with the inventory open and an available banner (cs 2030-2031).
pub fn banner_small_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.on_special_interacts(page_line);
    page.on_special_interacts_late(banner_late_text);
    page.link_map.add(12000, UILinkPoint::new(12000, true, -3, 11001, -1, -2));
    page.link_map[12000].on_special_interacts(point_text(banner_claim_point));
    page.on_reach_end(banner_small_reach_end);
    page.on_enter(banner_small_enter);
    let can = |_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let f = &link_host(env).facts;
        f.player_inventory && f.any_available_banners
    };
    page.on_can_enter(can);
    page.on_is_valid(can);
    page.page_on_left = 23;
    page.page_on_right = 0;
    page
}

// ----- page 23 claim banners big (cs 2034-2066, cp22) -----

/// `cp22.ReachEndEvent` (cs 2045-2052): `NavigatePipsGrid(xOffset, yOffset)`; x is +1 for -4 and -1 for -3, y is +1 for
/// -2 and -1 for -1.
fn banner_big_reach_end(_page: &mut UILinkPage, env: &mut dyn LinkEnv, _current: i32, next: i32) {
    let x = (next == -4) as i32 - (next == -3) as i32;
    let y = (next == -2) as i32 - (next == -1) as i32;
    link_host(env).out.ui_calls.push(UiCall::BannerNavigatePipsGrid(x, y));
}

/// `cp22.UpdateEvent` (cs 2039-2044): the left side is the corner wrap (the two counts are read and ignored by vanilla).
fn banner_big_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let _ = env;
    page.page_on_left = corner_wrap_from_left_to_right();
}

/// `cp22.EnterEvent` (cs 2053-2057): the pip grid on and the grid selection reset.
fn banner_big_enter(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let h = link_host(env);
    h.main.pips_use_grid = true;
    h.out.ui_calls.push(UiCall::BannerResetGridSelection);
}

/// `cp22.LeaveEvent` (cs 2058-2060): the pip grid off.
fn banner_big_leave(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    link_host(env).main.pips_use_grid = false;
}

/// `cp22` (page 23): the single point 11100 (no text). Valid with the inventory open, the pip grid and an available
/// banner (cs 2063). Sides: left the corner wrap (update), right 22.
pub fn banner_big_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.on_special_interacts(page_line);
    page.on_special_interacts_late(banner_late_text);
    page.link_map.add(11100, UILinkPoint::new(11100, true, -3, -4, -1, -2));
    page.on_update(banner_big_update);
    page.on_reach_end(banner_big_reach_end);
    page.on_enter(banner_big_enter);
    page.on_leave(banner_big_leave);
    page.on_can_enter(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let f = &link_host(env).facts;
        f.player_inventory && f.any_available_banners
    });
    page.on_is_valid(|_page: &mut UILinkPage, env: &mut dyn LinkEnv| {
        let h = link_host(env);
        h.facts.player_inventory && h.main.pips_use_grid && h.facts.any_available_banners
    });
    page.page_on_left = 0;
    page.page_on_right = 22;
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instructions::InstructionLookup;
    use crate::item_slot_gamepad::SlotItem;
    use crate::key_config::KeyConfiguration;
    use crate::links_initializer::{hsl_to_rgb, RecipeFacts};
    use crate::pages_crafting::{craft_big_page, craft_small_page, new_crafting_page};
    use crate::link_navigator::UiLinkNavigator;
    use crate::pages_inventory::{new_page_host, PageEnv};
    use crate::pages_world::{clothes_colour_page, clothes_style_page, hair_colour_page, hair_style_page};

    /// The English texts of the lines (`terraria-reference/decompiled/Terraria.Localization.Content.en-US.Legacy.json`:
    /// LegacyMisc 53 "Select", 56 "Close", 64 "Switch menu", 70 "Check housing", 71 "Quick craft", 73 "Select";
    /// `Terraria.Localization.Content.en-US.json`: UI.ToggleClassicGrid "Crafting Window Style", UI.GamepadClaimBanner
    /// "Claim", UI.HousingEvict "Evict {0}", UI.HousingAim "Aim", UI.HousingAssign "Assign {0}"). Any other key panics.
    struct En;
    impl InstructionLookup for En {
        fn text(&self, key: &str) -> String {
            match key {
                "LegacyMisc.53" | "LegacyMisc.73" => "Select",
                "LegacyMisc.56" => "Close",
                "LegacyMisc.64" => "Switch menu",
                "LegacyMisc.70" => "Check housing",
                "LegacyMisc.71" => "Quick craft",
                "UI.ToggleClassicGrid" => "Crafting Window Style",
                "UI.GamepadClaimBanner" => "Claim",
                "UI.HousingEvict" => "Evict {0}",
                "UI.HousingAim" => "Aim",
                "UI.HousingAssign" => "Assign {0}",
                "LegacyMisc.54" => "Take",
                "LegacyMisc.55" => "Take One",
                "LegacyMisc.65" => "Place",
                "LegacyMisc.67" => "Equip",
                "LegacyMisc.74" => "Trash",
                "LegacyMisc.77" => "Show visuals",
                "LegacyMisc.78" => "Hide visuals",
                "LegacyMisc.83" => "Favorite",
                "LegacyInterface.121" => "Drop Item",
                "UI.LoadoutShare" => "Loadout Share",
                "GameUI.BannersWindow" => "Banners Window",
                "UI.CyclePipsToCrafting" => "Item Crafting",
                "UI.CyclePipsToBanners" => "Claim Banners",
                "GameUI.CraftingWindow" => "Crafting Window",
                "GameUI.CraftingWindowClassic" => "Classic Crafting Window",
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

    /// A fresh host with the lookup and the gamepad UI bindings (each name bound to itself).
    fn env() -> PageEnv {
        let mut host = new_page_host();
        host.text.lookup = Some(Box::new(En));
        let mut kc = KeyConfiguration::new();
        for name in NAMES {
            kc.key_status.set(name, vec![name.to_string()]);
        }
        host.text.kc = kc;
        // Every trigger name is set to released (the trigger pack reads all of them).
        for set in [&mut host.text.triggers.current, &mut host.text.triggers.old, &mut host.text.triggers.just_pressed, &mut host.text.triggers.just_released] {
            for name in NAMES {
                set.set_key_bool(name, false);
            }
        }
        PageEnv { host }
    }

    /// The `(left, right, up, down)` of a point.
    fn nb(page: &UILinkPage, id: i32) -> (i32, i32, i32, i32) {
        let p = &page.link_map[id];
        (p.left, p.right, p.up, p.down)
    }

    /// Presses a trigger for the next text or update call.
    fn press(env: &mut PageEnv, name: &str) {
        let t = &mut env.host.text.triggers;
        t.current.set_key_bool(name, true);
        t.just_pressed.set_key_bool(name, true);
    }

    /// The 40-recipe fixture of the craft pages: recipe indices 0..40, all stackable, with the personal inventory room.
    fn forty_recipes(env: &mut PageEnv) {
        env.host.facts.available_recipes = (0..40).collect();
        env.host.facts.recipes = vec![RecipeFacts { create_max_stack: 99, can_take_to_personal_inventory: true }; 40];
        env.host.main.num_available_recipes = 40;
    }

    fn page_line_text() -> &'static str {
        "[Inventory]: Close   [HotbarMinus]/[HotbarPlus]: Switch menu   "
    }

    // ----- helpers -----

    #[test]
    fn stick_step_is_zero_inside_the_dead_zone_and_signed_outside() {
        assert_eq!(stick_step(0.1, 0.2), 0.0);
        assert_eq!(stick_step(-0.2, 0.2), 0.0);
        // t = (|x| - dz) / (1 - dz) = (0.6 - 0.2) / 0.8 = 0.5, one step is Lerp(0, 1/120, 0.5) = 0.5 / 120.
        assert!((stick_step(0.6, 0.2) - 0.5 / 120.0).abs() < 1e-7);
        assert!((stick_step(-0.6, 0.2) + 0.5 / 120.0).abs() < 1e-7);
        assert!((stick_step(1.0, 0.2) - 1.0 / 120.0).abs() < 1e-7);
    }

    #[test]
    fn the_texts_are_built_from_the_key_names() {
        let mut e = env();
        let mut page = chest_page(&e.host);
        assert_eq!(page.special_interactions(&mut e), page_line_text());
        let _ = page.link_map[400].special_interactions(&mut e);
        assert_eq!(command(&e.host, "LegacyMisc.53", &["MouseLeft"]), "[MouseLeft]: Select   ");
        assert_eq!(command(&e.host, "UI.ToggleClassicGrid", &["MouseRight"]), "[MouseRight]: Crafting Window Style   ");
        assert_eq!(command_arg(&e.host, "UI.HousingEvict", "Guide", &["Grapple"]), "[Grapple]: Evict Guide   ");
        assert_eq!(command_arg(&e.host, "UI.HousingAssign", "Guide", &["Grapple"]), "[Grapple]: Assign Guide   ");
        assert_eq!(right_stick_command(&e.host, "UI.HousingAim"), "[RightStickAxis]: Aim   ");
        assert_eq!(command(&e.host, "UI.GamepadClaimBanner", &["MouseLeft", "MouseRight"]), "[MouseLeft]/[MouseRight]: Claim   ");
        assert_eq!(plain_text(&e.host, "LegacyMisc.53"), "Select");
    }

    // ----- page 4 chest (UILinksInitializer.cs 660-744) -----

    #[test]
    fn chest_initial_links_equal_the_cs_grid() {
        let e = env();
        let page = chest_page(&e.host);
        assert_eq!(page.default_point, 400, "cs 732");
        assert_eq!(nb(&page, 400), (-3, 401, 40, 410), "k 0: Left -3, Up 40, Down 410");
        assert_eq!(nb(&page, 409), (408, 500, 49, 419), "k 9: Right 500 (cs 725)");
        assert_eq!(nb(&page, 410), (-3, 411, 400, 420), "k 10: Left -3 (k % 10 == 0), no Up rule");
        assert_eq!(nb(&page, 419), (418, 501, 409, 429), "k 19: Right 501 (cs 726)");
        assert_eq!(nb(&page, 430), (-3, 431, 420, -2), "k 30: Down -2");
        assert_eq!(nb(&page, 439), (438, 503, 429, 300), "k 39: Right 503 and Down 300 (cs 727-731)");
    }

    #[test]
    fn chest_extra_points_equal_the_cs_adds() {
        let e = env();
        let page = chest_page(&e.host);
        assert_eq!(nb(&page, 500), (409, -4, 53, 501), "cs 713");
        assert_eq!(nb(&page, 503), (439, -4, 502, 505), "cs 716");
        assert_eq!(nb(&page, 505), (439, -4, 503, 504), "cs 717, the Down is set by the update");
        assert_eq!(nb(&page, 504), (439, -4, 505, 310), "cs 718");
        let keys: Vec<i32> = page.link_map.iter().map(|(k, _)| k).skip(40).collect();
        assert_eq!(keys, vec![500, 501, 502, 503, 505, 504], "the Add order of cs 713-718");
    }

    #[test]
    fn chest_update_moves_505_down_for_banks() {
        let mut e = env();
        let mut page = chest_page(&e.host);
        for (chest, down) in [(-1, 504), (3, 504), (-2, 310), (-5, 310)] {
            e.host.facts.chest = chest;
            page.update(&mut e);
            assert_eq!(page.link_map[505].down, down, "chest {chest} (cs 733-742)");
        }
    }

    #[test]
    fn chest_mouse_left_points_show_select() {
        let mut e = env();
        let mut page = chest_page(&e.host);
        let text = page.link_map[500].special_interactions(&mut e);
        assert_eq!(text, "[MouseLeft]: Select   ");
        assert_eq!(page.link_map[505].special_interactions(&mut e), "[MouseLeft]: Select   ");
    }

    #[test]
    fn chest_empty_slot_with_no_chest_open_has_no_text() {
        let mut e = env();
        let mut page = chest_page(&e.host);
        e.host.facts.chest = -1;
        assert_eq!(page.link_map[400].special_interactions(&mut e), "", "cs 663-664: chest -1 is empty");
    }

    // ----- page 13 NPC shop (UILinksInitializer.cs 836-873) -----

    #[test]
    fn shop_initial_links_equal_the_cs_grid() {
        let e = env();
        let page = npc_shop_page(&e.host);
        assert_eq!(nb(&page, 2700), (-3, 2701, 40, 2710), "k 0: Up 40 (cs 851)");
        assert_eq!(nb(&page, 2709), (2708, -4, 49, 2719), "k 9: Right -4");
        assert_eq!(nb(&page, 2730), (-3, 2731, 2720, -2), "k 30: Down -2");
        assert_eq!(nb(&page, 2739), (2738, -4, 2729, 300), "k 39: Down 300 (cs 870)");
    }

    #[test]
    fn shop_is_valid_only_with_inventory_and_a_shop() {
        let mut e = env();
        let mut page = npc_shop_page(&e.host);
        e.host.facts.player_inventory = true;
        assert!(!page.is_valid(&mut e), "no shop (cs 874)");
        e.host.facts.npc_shop = 3;
        assert!(page.is_valid(&mut e));
        e.host.facts.player_inventory = false;
        assert!(!page.is_valid(&mut e));
    }

    #[test]
    fn shop_slot_text_is_empty_without_a_shop() {
        let mut e = env();
        let mut page = npc_shop_page(&e.host);
        assert_eq!(page.link_map[2700].special_interactions(&mut e), "");
    }

    // ----- page 5 reforge (UILinksInitializer.cs 875-905) -----

    #[test]
    fn reforge_initial_links_equal_the_cs_adds() {
        let e = env();
        let page = reforge_page(&e.host);
        assert_eq!(nb(&page, 303), (304, 304, 40, -2), "cs 876");
        assert_eq!(nb(&page, 304), (303, 303, 40, -2), "cs 877");
    }

    #[test]
    fn reforge_item_keeps_both_sides_on_304() {
        let mut e = env();
        let mut page = reforge_page(&e.host);
        e.host.facts.reforge_item_type = 5;
        page.update(&mut e);
        assert_eq!(nb(&page, 303), (304, 304, 40, -2), "cs 884-886");
        assert!(e.host.out.point_requests.is_empty());
    }

    #[test]
    fn reforge_empty_moves_304_to_303_without_an_override() {
        let mut e = env();
        let mut page = reforge_page(&e.host);
        page.current_point = 304;
        page.update(&mut e);
        assert_eq!(page.current_point, 303, "cs 889-891: ChangePoint(303), applied by settle");
        assert_eq!(nb(&page, 303).0, -3, "cs 893");
        assert_eq!(nb(&page, 303).1, -4);
    }

    #[test]
    fn reforge_empty_with_an_override_keeps_the_point() {
        let mut e = env();
        let mut page = reforge_page(&e.host);
        page.current_point = 304;
        e.host.facts.override_point = 5;
        page.update(&mut e);
        assert!(e.host.out.point_requests.is_empty(), "cs 889: OverridePoint is not -1");
    }

    #[test]
    fn reforge_enter_locks_mouse_left_and_point_304_says_select() {
        let mut e = env();
        let mut page = reforge_page(&e.host);
        page.enter(&mut e);
        assert_eq!(e.host.out.lock_gamepad_buttons, vec!["MouseLeft"], "cs 901-903");
        assert_eq!(page.link_map[304].special_interactions(&mut e), "Select", "cs 881: no binding");
    }

    #[test]
    fn reforge_is_valid_only_in_the_reforge_menu() {
        let mut e = env();
        let mut page = reforge_page(&e.host);
        assert!(!page.is_valid(&mut e));
        e.host.facts.in_reforge_menu = true;
        assert!(page.is_valid(&mut e), "cs 898");
    }

    // ----- page 6 NPC housing (UILinksInitializer.cs 906-989) -----

    #[test]
    fn housing_initial_links_equal_the_cs_grid() {
        let e = env();
        let page = housing_page(&e.host);
        assert_eq!(nb(&page, 600), (610, 590, 599, 601), "cs 951-954, before the update");
        assert_eq!(nb(&page, 650), (660, 640, 649, 651));
    }

    #[test]
    fn housing_update_lays_out_three_columns_and_seven_icons() {
        let mut e = env();
        let mut page = housing_page(&e.host);
        e.host.shortcuts.borrow_mut().npcs_icons_per_column = 3;
        e.host.shortcuts.borrow_mut().npcs_icons_total = 7;
        page.update(&mut e);
        assert_eq!(nb(&page, 600), (603, -4, 305, 601), "row 0: Up 305 (cs 967-968)");
        assert_eq!(nb(&page, 603), (606, 600, 306, 604), "row 1: Up 306");
        assert_eq!(nb(&page, 606), (-3, 603, 307, 308), "the last icon: Down 308, Left -3, Up 307");
    }

    #[test]
    fn housing_zero_icons_per_column_means_one_hundred() {
        let mut e = env();
        let mut page = housing_page(&e.host);
        e.host.shortcuts.borrow_mut().npcs_icons_per_column = 0;
        e.host.shortcuts.borrow_mut().npcs_icons_total = 2;
        page.update(&mut e);
        assert_eq!(nb(&page, 600), (-3, -4, 305, 601), "cs 956-958: 0 becomes 100");
    }

    #[test]
    fn housing_valid_on_the_npc_housing_tab() {
        let mut e = env();
        let mut page = housing_page(&e.host);
        e.host.facts.player_inventory = true;
        e.host.facts.equip_page = 0;
        assert!(!page.is_valid(&mut e));
        e.host.facts.equip_page = 1;
        assert!(page.is_valid(&mut e), "cs 986");
    }

    #[test]
    fn housing_text_without_the_cursor_is_the_inventory_line() {
        let mut e = env();
        let mut page = housing_page(&e.host);
        assert_eq!(page.special_interactions(&mut e), page_line_text());
    }

    #[test]
    fn housing_grapple_on_the_check_point_checks_the_tile_and_locks() {
        let mut e = env();
        let mut page = housing_page(&e.host);
        e.host.facts.housing_cursor_active = true;
        e.host.facts.housing_tile = (120, 80);
        e.host.facts.allow_gamepad_instructions = true;
        page.current_point = 600;
        press(&mut e, "Grapple");
        let text = page.special_interactions(&mut e);
        assert_eq!(text, format!("{}[Grapple]: Check housing   [RightStickAxis]: Aim   ", page_line_text()));
        assert_eq!(e.host.out.ui_calls, vec![UiCall::PerformHousingCheck(120, 80)], "cs 934-935");
        assert_eq!(e.host.out.lock_gamepad_buttons, vec!["Grapple"]);
        assert_eq!(e.host.out.revert_to_mouse_mode, 1);
    }

    #[test]
    fn housing_grapple_on_a_hovered_banner_evicts_and_plays_the_sound() {
        let mut e = env();
        let mut page = housing_page(&e.host);
        e.host.facts.housing_cursor_active = true;
        e.host.facts.allow_gamepad_instructions = true;
        e.host.facts.npc_full_names.insert(2, "Guide".to_string());
        e.host.shortcuts.borrow_mut().npcs_hovered_banner = 2;
        page.current_point = 601;
        press(&mut e, "Grapple");
        let text = page.special_interactions(&mut e);
        assert!(text.contains("[Grapple]: Evict Guide   "), "cs 916-917: {text}");
        assert_eq!(e.host.out.ui_calls, vec![UiCall::WorldKickOut(2)], "cs 932-933");
        assert_eq!(e.host.out.sounds, vec![SOUND_SLIDER]);
    }

    #[test]
    fn housing_grapple_on_a_selected_npc_moves_it() {
        let mut e = env();
        let mut page = housing_page(&e.host);
        e.host.facts.housing_cursor_active = true;
        e.host.facts.allow_gamepad_instructions = true;
        e.host.facts.npc_full_names.insert(4, "Merchant".to_string());
        e.host.shortcuts.borrow_mut().npcs_selected_npc = 4;
        e.host.facts.housing_tile = (7, 9);
        page.current_point = 601;
        press(&mut e, "Grapple");
        let text = page.special_interactions(&mut e);
        assert!(text.contains("[Grapple]: Assign Merchant   "), "cs 924-926: {text}");
        assert_eq!(e.host.out.ui_calls, vec![UiCall::TryMovingNpc(7, 9, 4)], "cs 938-939");
    }

    #[test]
    fn housing_grapple_is_ignored_while_commands_are_blocked() {
        let mut e = env();
        let mut page = housing_page(&e.host);
        e.host.facts.housing_cursor_active = true;
        e.host.facts.allow_gamepad_instructions = false;
        page.current_point = 600;
        press(&mut e, "Grapple");
        let _ = page.special_interactions(&mut e);
        assert!(e.host.out.ui_calls.is_empty(), "cs 929: CanExecuteInputCommand is false");
        assert!(e.host.out.lock_gamepad_buttons.is_empty());
    }

    // ----- page 22 claim banners small (UILinksInitializer.cs 2004-2033) -----

    #[test]
    fn banner_small_initial_point_and_claim_text_states() {
        let mut e = env();
        let mut page = banner_small_page(&e.host);
        assert_eq!(nb(&page, 12000), (-3, 11001, -1, -2), "cs 2010 area: the point");
        // Empty mouse: the claim is offered (cs 2011-2012, stack <= 0).
        assert_eq!(page.link_map[12000].special_interactions(&mut e), "[MouseLeft]/[MouseRight]: Claim   ");
        // A stack of the focused type with room (stack 5 of 10).
        e.host.facts.mouse_item_type = 3;
        e.host.facts.mouse_item_stack = 5;
        e.host.facts.mouse_item_max_stack = 10;
        e.host.facts.banner_focused_item_type = 3;
        assert_eq!(page.link_map[12000].special_interactions(&mut e), "[MouseLeft]/[MouseRight]: Claim   ");
        // A full stack of the focused type: no claim.
        e.host.facts.mouse_item_stack = 10;
        assert_eq!(page.link_map[12000].special_interactions(&mut e), "");
        // Another type with a stack in the mouse: no claim.
        e.host.facts.mouse_item_type = 4;
        e.host.facts.mouse_item_stack = 1;
        assert_eq!(page.link_map[12000].special_interactions(&mut e), "");
    }

    /// Probe pass E1b: page 24 (`NewCraftingUI.GetGamepadInstructions`, NewCraftingUI.cs 778-858) at the point 20030 (the
    /// toggle, no recipes): the page line, the Select line, then the window text 43 (vanilla dump: "Close", "Switch menu",
    /// "Select", "Crafting Window").
    #[test]
    fn new_crafting_point_20030_text_is_the_window_text() {
        let mut e = env();
        e.host.facts.new_crafting_ui_visible = true;
        // The window text 43 is the short overload: it needs the static single slot set (a null slot gives "").
        e.host.text.items.single_set = true;
        let mut page = new_crafting_page(&e.host);
        page.current_point = 20030;
        assert_eq!(
            page.special_interactions(&mut e),
            "[Inventory]: Close   [HotbarMinus]/[HotbarPlus]: Switch menu   [MouseLeft]: Select   [SmartCursor]: Crafting Window   "
        );
        assert_eq!(page.link_map[20030].special_interactions(&mut e), "");
    }

    /// Probe pass E1b: page 9 late text (`cp11.OnSpecialInteractsLate`, UILinksInitializer.cs 1160): context 22 with the
    /// banners available and not in the banner pips ("Crafting Window", "Claim Banners"), the classic style's window text,
    /// and the guide menu (the window text only: no banner line, cs 4442).
    #[test]
    fn craft_small_late_text_follows_banners_and_grid_mode() {
        let mut e = env();
        let mut page = craft_small_page(&e.host);
        assert_eq!(page.special_interactions_late(&mut e), "", "the single slot is null before any single-item call (vanilla base row)");
        e.host.text.items.single = SlotItem::default();
        e.host.text.items.single_set = true;
        assert_eq!(page.special_interactions_late(&mut e), "[SmartCursor]: Crafting Window   ");
        e.host.facts.any_available_banners = true;
        assert_eq!(page.special_interactions_late(&mut e), "[SmartCursor]: Crafting Window   [SmartSelect]: Claim Banners   ");
        e.host.facts.craft_grid_classic = true;
        assert_eq!(page.special_interactions_late(&mut e), "[SmartCursor]: Classic Crafting Window   [SmartSelect]: Claim Banners   ");
        e.host.facts.craft_grid_classic = false;
        e.host.facts.in_guide_craft_menu = true;
        assert_eq!(page.special_interactions_late(&mut e), "[SmartCursor]: Crafting Window   ", "no banners in the guide menu");
    }

    #[test]
    fn banner_small_reach_end_navigates_the_list_by_one_row() {
        let mut e = env();
        let mut page = banner_small_page(&e.host);
        // The point 12000 has Down -2, Up -1 and Left -3; each travel is one end (ui_link.rs `travel`).
        page.current_point = 12000;
        page.travel_down(&mut e);
        page.current_point = 12000;
        page.travel_up(&mut e);
        page.current_point = 12000;
        page.travel_left(&mut e);
        assert_eq!(
            e.host.out.ui_calls,
            vec![UiCall::BannerNavigatePipsList(1), UiCall::BannerNavigatePipsList(-1), UiCall::BannerNavigatePipsList(0)],
            "cs 2019-2022"
        );
    }

    #[test]
    fn banner_small_enter_turns_the_grid_off_and_locks_mouse_left() {
        let mut e = env();
        e.host.main.pips_use_grid = true;
        let mut page = banner_small_page(&e.host);
        page.enter(&mut e);
        assert!(!e.host.main.pips_use_grid, "cs 2025");
        assert_eq!(e.host.out.lock_gamepad_buttons, vec!["MouseLeft"]);
    }

    #[test]
    fn banner_small_is_valid_with_an_available_banner() {
        let mut e = env();
        let mut page = banner_small_page(&e.host);
        e.host.facts.player_inventory = true;
        assert!(!page.is_valid(&mut e));
        e.host.facts.any_available_banners = true;
        assert!(page.is_valid(&mut e), "cs 2030-2031");
        assert_eq!(page.page_on_left, 23);
    }

    // ----- page 23 claim banners big (UILinksInitializer.cs 2034-2066) -----

    #[test]
    fn banner_big_grid_moves_by_axis() {
        let mut e = env();
        let mut page = banner_big_page(&e.host);
        assert_eq!(nb(&page, 11100), (-3, -4, -1, -2));
        // The point 11100 has Right -4, Left -3, Down -2 and Up -1.
        page.current_point = 11100;
        page.travel_right(&mut e);
        page.current_point = 11100;
        page.travel_left(&mut e);
        page.current_point = 11100;
        page.travel_down(&mut e);
        page.current_point = 11100;
        page.travel_up(&mut e);
        assert_eq!(
            e.host.out.ui_calls,
            vec![
                UiCall::BannerNavigatePipsGrid(1, 0),
                UiCall::BannerNavigatePipsGrid(-1, 0),
                UiCall::BannerNavigatePipsGrid(0, 1),
                UiCall::BannerNavigatePipsGrid(0, -1),
            ],
            "cs 2048-2051"
        );
    }

    #[test]
    fn banner_big_enter_and_leave_switch_the_grid() {
        let mut e = env();
        let mut page = banner_big_page(&e.host);
        page.enter(&mut e);
        assert!(e.host.main.pips_use_grid);
        assert_eq!(e.host.out.ui_calls, vec![UiCall::BannerResetGridSelection], "cs 2055-2056");
        page.leave(&mut e);
        assert!(!e.host.main.pips_use_grid, "cs 2059");
    }

    #[test]
    fn banner_big_update_sets_the_corner_wrap_and_is_valid_only_with_the_grid() {
        let mut e = env();
        let mut page = banner_big_page(&e.host);
        page.update(&mut e);
        assert_eq!(page.page_on_left, 8, "cs 2040-2041: the corner wrap from the left");
        e.host.facts.player_inventory = true;
        e.host.facts.any_available_banners = true;
        assert!(!page.is_valid(&mut e), "no grid (cs 2063)");
        e.host.main.pips_use_grid = true;
        assert!(page.is_valid(&mut e));
        assert_eq!(page.page_on_right, 22);
    }

    // ----- shared texts: the late texts of the banner pages and the craft slot ref items -----

    #[test]
    fn late_text_of_the_banner_pages_is_the_slot_context_35() {
        let mut e = env();
        let mut page = banner_small_page(&e.host);
        // Context 35 reads the empty view: the text is not checked byte for byte here (the slot texts are the 9c3b
        // fixtures); the call must not panic and must leave no lock behind.
        let _ = page.special_interactions_late(&mut e);
        assert!(e.host.out.lock_gamepad_buttons.is_empty());
        let _ = &mut page;
    }

    #[test]
    fn ref_items_are_copied_in_and_back() {
        let mut e = env();
        e.host.text.items.reforge = SlotItem { item_type: 1, stack: 1, max_stack: 1, ..Default::default() };
        let _ = ref_item_text(&mut e.host, RefItem::Reforge, 5);
        assert_eq!(e.host.text.items.reforge.item_type, 1, "the item is copied back (cs 879 and ItemSlot 3970-3977)");
    }

    // ----- page 9 craft small (UILinksInitializer.cs 1158-1307) -----

    #[test]
    fn craft_small_initial_links_equal_the_cs_adds() {
        let e = env();
        let page = craft_small_page(&e.host);
        assert_eq!(nb(&page, 1500), (1500, 1500, -1, -2), "cs 1160-1163: Left and Right are the id");
        assert_eq!(nb(&page, 11001), (1501, 11002, -1, 11003), "cs 1164");
        assert_eq!(nb(&page, 11002), (11001, -4, -1, 11003), "cs 1165");
        assert_eq!(nb(&page, 11003), (1501, -4, 11001, 1502), "cs 1166");
    }

    #[test]
    fn craft_small_update_with_forty_recipes_in_the_classic_grid() {
        let mut e = env();
        forty_recipes(&mut e);
        e.host.shortcuts.borrow_mut().craft_current_ingredients_count = 2;
        e.host.facts.craft_grid_classic = true;
        e.host.facts.any_available_banners = true;
        e.host.facts.chest_or_shop_ui_visible = false;
        // Not in the pip (`Main.InPipCrafting` false, the guide menu off): the base of the fixture is in pip (probe run C2).
        e.host.facts.in_pip_crafting = false;
        let mut page = craft_small_page(&e.host);
        page.current_point = 1500;
        page.update(&mut e);
        assert_eq!(page.page_on_left, 10, "cs 1173-1174: classic and a recipe");
        assert_eq!(page.current_point, 1501, "cs 1206-1208: 1500 moves to 1501 when not in the guide menu (settled)");
        assert_eq!(nb(&page, 1500), (1501, 1500, 11001, 1502), "cs 1224-1229");
        assert_eq!(nb(&page, 1501), (-3, 1502, -1, -2), "cs 1205 and 1232: the first row's Left is -3 (cs 1232), Right 1502");
        assert_eq!(nb(&page, 1502), (1501, -4, 11003, -1), "cs 1213-1222: the row end at i 2 (Right -4)");
        assert_eq!(nb(&page, 1503), (1502, -4, 11003, -1), "cs 1243: the last row's Right -4");
        assert_eq!(nb(&page, 11001), (12000, 11002, -1, -1), "cs 1232-1239: Left 12000 (not in pip), Right 11002, Down -1");
        assert_eq!(nb(&page, 11002), (11001, -4, -1, -1), "cs 1240-1241: Up -1 with the flag3, Down -1 (not in pip)");
        assert_eq!(nb(&page, 11003), (1501, -4, 11001, 1502), "cs 1242-1243: Down 1502 with the flag3");
    }

    #[test]
    fn craft_small_update_without_recipes_or_ingredients() {
        let mut e = env();
        let mut page = craft_small_page(&e.host);
        page.update(&mut e);
        assert_eq!(page.page_on_left, 8, "cs 1173: no recipe, not the guide menu");
        assert_eq!(nb(&page, 1501).0, -3, "cs 1224: the first slot's Left");
        assert_eq!(nb(&page, 1500).2, 11001, "cs 1226: Up 11001");
        assert_eq!(nb(&page, 1500).3, -2, "cs 1225: no second row, Down -2");
    }

    #[test]
    fn craft_small_guide_menu_points_the_rows_up_to_the_guide() {
        let mut e = env();
        forty_recipes(&mut e);
        e.host.facts.in_guide_craft_menu = true;
        e.host.shortcuts.borrow_mut().craft_current_ingredients_count = 2;
        let mut page = craft_small_page(&e.host);
        page.current_point = 11003;
        page.update(&mut e);
        assert_eq!(page.current_point, 1501, "cs 1182-1184: in the guide menu 11003 goes to 1501");
        assert_eq!(nb(&page, 1502).2, 1500, "cs 1213-1215: Up 1500 in the guide menu");
        assert_eq!(nb(&page, 1500).2, 11001);
        e.host.facts.in_pip_crafting = true;
        page.update(&mut e);
        assert_eq!(nb(&page, 11001).3, 1500, "cs 1229: Down 1500 in the guide menu with a pip");
    }

    #[test]
    fn craft_small_reach_end_moves_the_focus() {
        let mut e = env();
        forty_recipes(&mut e);
        e.host.main.focus_recipe = 3;
        let mut page = craft_small_page(&e.host);
        // On 1501 the focus moves with no point change (cs 1253-1264).
        page.current_point = 1501;
        page.travel_down(&mut e);
        assert_eq!(e.host.main.focus_recipe, 4, "cs 1258: focus +1 with Down -2");
        assert!(e.host.out.point_requests.is_empty());
        // On another point the point moves to 1501 first (cs 1275-1277).
        page.current_point = 1502;
        page.travel_up(&mut e);
        assert_eq!(e.host.main.focus_recipe, 3, "cs 1269-1271: focus -1 with Up -1");
        assert_eq!(page.current_point, 1501, "the ChangePoint(1501) of the default branch");
    }

    #[test]
    fn craft_small_enter_moves_an_empty_recipe_point_to_the_slot() {
        let mut e = env();
        e.host.main.pips_use_grid = true;
        let mut page = craft_small_page(&e.host);
        page.current_point = 1500;
        page.enter(&mut e);
        assert_eq!(page.current_point, 11001, "cs 1297-1298");
        assert!(!e.host.main.pips_use_grid, "cs 1296");
        assert_eq!(e.host.out.lock_gamepad_buttons, vec!["MouseLeft"], "cs 1295");
        let mut e = env();
        forty_recipes(&mut e);
        let mut page = craft_small_page(&e.host);
        page.current_point = 1500;
        page.enter(&mut e);
        assert_eq!(page.current_point, 1500, "with recipes the point stays");
    }

    #[test]
    fn craft_small_texts_and_validity() {
        let mut e = env();
        let mut page = craft_small_page(&e.host);
        assert_eq!(page.special_interactions(&mut e), page_line_text());
        assert_eq!(page.link_map[11001].special_interactions(&mut e), "[MouseRight]: Crafting Window Style   ", "cs 1170");
        assert!(page.is_valid(&mut e), "cs 1304: the player inventory is open (the base state)");
        e.host.facts.player_inventory = false;
        assert!(!page.is_valid(&mut e));
    }

    // ----- page 10 craft big (UILinksInitializer.cs 1308-1386) -----

    #[test]
    fn craft_big_initial_links_are_the_point_id_on_all_sides() {
        let e = env();
        let page = craft_big_page(&e.host);
        assert_eq!(page.link_map.len(), 8000, "cs 1313: 22000 to 29999");
        assert_eq!(nb(&page, 22000), (22000, 22000, 22000, 22000));
        assert_eq!(nb(&page, 29999), (29999, 29999, 29999, 29999));
    }

    #[test]
    fn craft_big_update_lays_out_five_by_eight_and_forty_recipes() {
        let mut e = env();
        forty_recipes(&mut e);
        e.host.shortcuts.borrow_mut().craft_icons_per_row = 5;
        e.host.shortcuts.borrow_mut().craft_icons_per_column = 8;
        let mut page = craft_big_page(&e.host);
        page.update(&mut e);
        assert_eq!(nb(&page, 22000), (-3, 22001, -1, 22005), "cs 1333-1342: the first slot");
        assert_eq!(nb(&page, 22004), (22003, -4, -1, 22009), "the row end (i + 1) % 5 == 0");
        assert_eq!(nb(&page, 22035), (-3, 22036, 22030, -2), "the last row (i >= count - per): Down -2");
        assert_eq!(nb(&page, 22039), (22038, -4, 22034, -2), "the last recipe: Right -4");
        assert_eq!(page.page_on_left, 8, "cs 1350: the corner wrap");
        assert_eq!(nb(&page, 22040), (22040, 22040, 22040, 22040), "points past the recipe count are not touched");
    }

    #[test]
    fn craft_big_update_stops_at_the_recipe_count() {
        let mut e = env();
        forty_recipes(&mut e);
        e.host.main.num_available_recipes = 7;
        e.host.shortcuts.borrow_mut().craft_icons_per_row = 5;
        e.host.shortcuts.borrow_mut().craft_icons_per_column = 8;
        let mut page = craft_big_page(&e.host);
        page.update(&mut e);
        assert_eq!(nb(&page, 22006), (22005, -4, 22001, -2), "the last recipe (i 6 of 7): Right -4, Down -2");
        assert_eq!(nb(&page, 22007), (22007, 22007, 22007, 22007), "i 7 is past the 7 recipes: untouched");
    }

    #[test]
    fn craft_big_reach_end_scrolls_by_a_row_within_the_list() {
        let mut e = env();
        forty_recipes(&mut e);
        e.host.shortcuts.borrow_mut().craft_icons_per_row = 5;
        e.host.shortcuts.borrow_mut().craft_icons_per_column = 8;
        let mut page = craft_big_page(&e.host);
        page.update(&mut e);
        set_rec(&mut e, 5);
        page.current_point = 22000;
        page.travel_up(&mut e);
        assert_eq!(e.host.main.rec_start, 0, "cs 1357-1361: -1 scrolls back, not below 0");
        assert_eq!(e.host.facts.rec_start, 0, "the facts copy moves with it");
        page.current_point = 22000;
        page.travel_up(&mut e);
        assert_eq!(e.host.main.rec_start, 0);
        set_rec(&mut e, 30);
        page.current_point = 22035;
        page.travel_down(&mut e);
        assert_eq!(e.host.main.rec_start, 35, "cs 1364-1368: capped at count - per");
        assert_eq!(e.host.out.sounds, vec![SOUND_SLIDER], "cs 1365: the sound with the -2 (not with -1)");
    }

    /// Sets `Main.recStart` and its facts copy (the test's stand-in for the caller).
    fn set_rec(e: &mut PageEnv, value: i32) {
        e.host.main.rec_start = value;
        e.host.facts.rec_start = value;
    }

    #[test]
    fn craft_big_point_text_is_select_and_never_shows_quick_craft() {
        let mut e = env();
        forty_recipes(&mut e);
        e.host.main.rec_start = 0;
        e.host.facts.rec_start = 0;
        e.host.facts.allow_gamepad_instructions = true;
        press(&mut e, "Grapple");
        let mut page = craft_big_page(&e.host);
        // Vanilla passes the absolute id as the offset (cs 1318), so the quick craft is never offered: no hint, no craft.
        assert_eq!(page.link_map[22000].special_interactions(&mut e), "[MouseLeft]: Select   ");
        assert_eq!(page.link_map[22005].special_interactions(&mut e), "[MouseLeft]: Select   ");
        assert!(e.host.out.commands.is_empty());
    }

    #[test]
    fn craft_big_enter_leave_and_validity() {
        let mut e = env();
        let mut page = craft_big_page(&e.host);
        page.enter(&mut e);
        assert!(e.host.main.pips_use_grid, "cs 1374-1376");
        page.leave(&mut e);
        assert!(!e.host.main.pips_use_grid, "cs 1378-1380");
        e.host.facts.player_inventory = true;
        e.host.main.num_available_recipes = 40;
        e.host.main.pips_use_grid = true;
        assert!(page.is_valid(&mut e), "cs 1383");
        e.host.main.num_available_recipes = 0;
        assert!(!page.is_valid(&mut e));
        assert_eq!(page.page_on_right, 9);
    }

    // ----- page 24 new crafting (UILinksInitializer.cs 1954-1964) -----

    #[test]
    fn new_crafting_points_and_validity() {
        let mut e = env();
        let mut page = new_crafting_page(&e.host);
        assert_eq!(page.link_map.len(), 1000, "cs 1956: 20000 to 20999");
        assert_eq!(nb(&page, 20000), (-3, -4, -1, -2));
        assert!(!page.is_valid(&mut e));
        e.host.facts.new_crafting_ui_visible = true;
        assert!(page.is_valid(&mut e), "cs 1960");
        assert_eq!((page.page_on_left, page.page_on_right), (8, 0), "cs 1962-1963");
    }

    #[test]
    fn new_crafting_enter_sets_the_point_by_the_recipe_count() {
        // NewCraftingUI.cs 273-282 (the constructor's EnterEvent): 20030 with no recipes, else 20020 in the guide menu, else 20000.
        let mut e = env();
        let mut page = new_crafting_page(&e.host);
        e.host.main.num_available_recipes = 0;
        page.enter(&mut e);
        assert_eq!(page.current_point, 20030, "no recipes");
        e.host.main.num_available_recipes = 3;
        page.enter(&mut e);
        assert_eq!(page.current_point, 20000, "recipes, not in the guide menu");
        e.host.facts.in_guide_craft_menu = true;
        page.enter(&mut e);
        assert_eq!(page.current_point, 20020, "recipes in the guide menu");
    }

    // ----- pages 11 and 12 hair (UILinksInitializer.cs 1387-1469) -----

    #[test]
    fn hair_style_update_lays_out_five_columns_and_the_list_end() {
        let mut e = env();
        e.host.facts.hair_styles_available = 7;
        let mut page = hair_style_page(&e.host);
        page.update(&mut e);
        assert_eq!(nb(&page, 2605), (-3, 2606, -1, 2610), "cs 1398-1401: the first style");
        assert_eq!(nb(&page, 2609), (2608, -4, -1, 2614), "(i + 1) % 5 == 0");
        assert_eq!(nb(&page, 2611), (2610, -4, 2606, 2616), "the last style: Right -4 (i == count - 1)");
        assert_eq!(nb(&page, 2615), (-3, 2616, 2610, -2), "the last row: Down -2, Left -3 (i % 5 == 0)");
    }

    #[test]
    fn hair_style_reach_end_moves_the_list_by_a_row() {
        let mut e = env();
        e.host.facts.hair_styles_available = 15;
        let mut page = hair_style_page(&e.host);
        page.update(&mut e);
        e.host.main.hair_start = 10;
        page.current_point = 2615;
        page.travel_down(&mut e);
        assert_eq!(e.host.main.hair_start, 15, "cs 1411-1413: +5 with Down -2");
        page.current_point = 2605;
        page.travel_up(&mut e);
        assert_eq!(e.host.main.hair_start, 10, "cs 1416-1418: -5 with Up -1");
        assert_eq!(e.host.out.sounds, vec![SOUND_SLIDER, SOUND_SLIDER]);
    }

    #[test]
    fn hair_style_valid_only_with_the_hair_window() {
        let mut e = env();
        let mut page = hair_style_page(&e.host);
        assert!(!page.is_valid(&mut e));
        e.host.facts.hair_window = true;
        assert!(page.is_valid(&mut e), "cs 1424-1425");
        assert_eq!(page.link_map[2605].special_interactions(&mut e), "[MouseLeft]: Select   ", "cs 1392-1393");
    }

    #[test]
    fn hair_colour_bars_move_with_the_stick_and_write_the_hair() {
        let mut e = env();
        e.host.facts.hair_window = true;
        e.host.facts.thumbstick_left = (1.0, 0.0);
        e.host.facts.interface_deadzone_x = 0.2;
        e.host.main.h_bar = 0.5;
        e.host.main.s_bar = 0.5;
        e.host.main.l_bar = 0.5;
        let mut page = hair_colour_page(&e.host);
        page.current_point = 2600;
        page.update(&mut e);
        let step = 1.0 / 120.0;
        assert!((e.host.main.h_bar - (0.5 + step)).abs() < 1e-6, "cs 1444-1446: stick step");
        assert_eq!(e.host.out.sounds, vec![SOUND_SLIDER], "cs 1460: the sound with a change");
        let expected = hsl_to_rgb(e.host.main.h_bar, e.host.main.s_bar, e.host.main.l_bar, 255);
        assert_eq!(e.host.main.player_colors.hair, expected, "cs 1454-1456: the hair colour");
        assert_eq!(e.host.main.sel_color, expected);
    }

    #[test]
    fn hair_colour_no_stick_no_change_and_luminance_floor() {
        let mut e = env();
        e.host.facts.hair_window = true;
        e.host.facts.interface_deadzone_x = 0.2;
        e.host.main.l_bar = 0.15;
        let mut page = hair_colour_page(&e.host);
        page.current_point = 2602;
        page.update(&mut e);
        assert_eq!(e.host.main.l_bar, 0.15, "no stick: nothing moves");
        assert!(e.host.out.sounds.is_empty(), "no sound without a change");
        e.host.facts.thumbstick_left = (-1.0, 0.0);
        page.update(&mut e);
        assert_eq!(e.host.main.l_bar, 0.15, "cs 1447-1449: the luminance floor is 0.15");
    }

    // ----- pages 14 and 15 clothes (UILinksInitializer.cs 1781-1897) -----

    #[test]
    fn clothes_style_initial_links_equal_the_cs_adds() {
        let e = env();
        let page = clothes_style_page(&e.host);
        assert_eq!(nb(&page, 2806), (2805, 2807, -1, 2808), "cs 1785");
        assert_eq!(nb(&page, 2810), (2807, -4, -1, 2811), "cs 1789");
        assert_eq!(nb(&page, 2813), (-3, 2808, 2805, -2), "cs 1792");
    }

    #[test]
    fn clothes_style_enter_releases_and_leave_locks_the_tile_interactions() {
        let mut e = env();
        let mut page = clothes_style_page(&e.host);
        page.enter(&mut e);
        assert!(e.host.out.release_inventory_cleared, "cs 1804-1808");
        page.leave(&mut e);
        assert_eq!(e.host.out.lock_tile_interactions, 1, "cs 1803-1806: LockGamepadTileInteractions");
    }

    #[test]
    fn clothes_style_text_and_validity() {
        let mut e = env();
        let mut page = clothes_style_page(&e.host);
        assert_eq!(page.link_map[2806].special_interactions(&mut e), "[MouseLeft]: Select   ");
        assert_eq!(page.link_map[2810].special_interactions(&mut e), "", "cs 1789: no text on 2810");
        assert!(!page.is_valid(&mut e));
        e.host.facts.clothes_window = true;
        assert!(page.is_valid(&mut e), "cs 1798");
    }

    #[test]
    fn clothes_colour_writes_the_cloth_that_selclothes_picks() {
        let mut e = env();
        e.host.facts.clothes_window = true;
        e.host.facts.thumbstick_left = (1.0, 0.0);
        e.host.facts.interface_deadzone_x = 0.2;
        e.host.main.h_bar = 0.5;
        e.host.main.s_bar = 0.5;
        e.host.main.l_bar = 0.5;
        let mut page = clothes_colour_page(&e.host);
        for (sel, field) in [(0, 0), (1, 1), (2, 2), (3, 3)] {
            e.host.main.sel_clothes = sel;
            page.current_point = 2801;
            page.update(&mut e);
            let c = e.host.main.sel_color;
            let got = match field {
                0 => e.host.main.player_colors.shirt,
                1 => e.host.main.player_colors.under_shirt,
                2 => e.host.main.player_colors.pants,
                _ => e.host.main.player_colors.shoe,
            };
            assert_eq!(got, c, "cs 1860-1870: selClothes {sel}");
        }
        assert_eq!(e.host.out.sounds.len(), 4, "cs 1874-1875: the sound on each change off the voice pitch");
    }

    #[test]
    fn clothes_colour_voice_pitch_and_the_hurt_sound_on_release() {
        let mut e = env();
        e.host.facts.clothes_window = true;
        e.host.facts.thumbstick_left = (1.0, 0.0);
        e.host.facts.interface_deadzone_x = 0.2;
        let mut page = clothes_colour_page(&e.host);
        page.current_point = 2812;
        page.update(&mut e);
        assert!((e.host.main.voice_pitch_offset - 1.0 / 120.0).abs() < 1e-6, "cs 1841-1843: the pitch moves");
        assert!(e.host.out.sounds.is_empty(), "cs 1873: no sound on the voice pitch");
        assert!(e.host.main.was_dragging_player_audio, "cs 1880: the drag flag");
        e.host.facts.thumbstick_left = (0.0, 0.0);
        page.update(&mut e);
        assert_eq!(e.host.out.hurt_sounds, 1, "cs 1877-1879: the hurt sound when the drag ends");
        assert!(!e.host.main.was_dragging_player_audio);
        page.update(&mut e);
        assert_eq!(e.host.out.hurt_sounds, 1, "no drag, no sound");
    }

    #[test]
    fn clothes_colour_enter_releases_and_clears_the_drag() {
        let mut e = env();
        e.host.main.was_dragging_player_audio = true;
        let mut page = clothes_colour_page(&e.host);
        page.enter(&mut e);
        assert!(e.host.out.release_inventory_cleared, "cs 1887");
        assert!(!e.host.main.was_dragging_player_audio, "cs 1888");
        page.leave(&mut e);
        assert_eq!(e.host.out.lock_tile_interactions, 1, "cs 1891-1893");
    }

    #[test]
    fn the_thirteen_pages_register_on_their_ids_with_the_vanilla_defaults() {
        let host = new_page_host();
        let mut nav = UiLinkNavigator::new();
        register_container_pages(&mut nav, &host);
        for id in [4, 5, 6, 9, 10, 11, 12, 13, 14, 15, 22, 23, 24] {
            assert!(nav.page(id).is_some(), "page {id} is registered (cs 744-2066)");
        }
        // Page 4 takes automatedDefault false with DefaultPoint 400 (cs 732, 744); page 5 is the first key by the default.
        assert_eq!(nav.page(4).unwrap().default_point, 400);
        assert_eq!(nav.page(5).unwrap().default_point, 303);
        assert_eq!(nav.page(13).unwrap().default_point, 2700);
    }
}
