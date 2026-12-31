//! What the player clicks in the windows: the command records of the link (kind and three numbers, layouts in terraria_rs/src/player.rs,
//! `PLAYER_LOCAL_CMD_*`, and terraria_rs/src/player/*_cmd.rs). The client draws the windows and finds out what was clicked; here vanilla's own
//! method runs, between two ticks, where vanilla's draw runs it (csharp/common/PortDiag/PlayerSlotCalls.cs does the same for the linked host).
//!
//! The words with facts the client looked up (window open, clicked, in reach) are not needed: the state itself is asked again.

use crate::effects;
use crate::game::Game;
use crate::given;
use crate::state::*;

type Items = Arr<Ref<item::Object>>;

/// The slots a context of `ItemSlot` stands for.
fn slots(g: &Game, p: &Ref<player::Object>, context: i32) -> Option<Items> {
    let m = &g.main;
    let at = |a: Arr<Ref<chest::Object>>, i: i32| (i >= 0 && i < a.len()).then(|| a.at(i as usize).get()).filter(|c| !c.is_null()).map(|c| c.item.get());
    Some(match context {
        0..=2 => p.inventory.get(),
        3 => return at(m.chest.get(), p.chest.get()),
        4 | 32 => match (context, p.chest.get()) {
            (4, -2) => p.bank.get(),
            (4, -3) => p.bank2.get(),
            (4, -4) => p.bank3.get(),
            (32, -5) => p.bank4.get(),
            _ => return None,
        }
        .item
        .get(),
        5 if m.in_reforge_menu.get() => Arr::from_vec(vec![m.reforge_item.get()]),
        6 => Arr::from_vec(vec![p.trash_item.get()]),
        7 if m.in_guide_craft_menu.get() => Arr::from_vec(vec![m.guide_item.get()]),
        8..=11 => p.armor.get(),
        12 => p.dye.get(),
        30 if main::get_is_journey_mode(g) => m.creative_menu.get().item_slots_for_ui.get(),
        15 if m.npc_shop.get() > 0 => return at(g.shop.get(), m.npc_shop.get()),
        16..=20 => p.misc_equips.get(),
        33 => p.misc_dyes.get(),
        _ => return None,
    })
}

/// The places of one item (`ItemSlot.Handle(ref Item)`): what the click left there goes back.
fn keep(g: &Game, p: &Ref<player::Object>, context: i32, inv: &Items) {
    match context {
        5 => g.main.reforge_item.set(inv.at(0).get()),
        6 => p.trash_item.set(inv.at(0).get()),
        7 => g.main.guide_item.set(inv.at(0).get()),
        _ => {}
    }
}

/// `flag || mouseItem.IsAir` (Main.cs 42334, 42375, 42403): a closed accessory slot only gives.
fn usable(g: &Game, p: &Ref<player::Object>, context: i32, slot: i32) -> bool {
    !(8..=12).contains(&context) || player::is_item_slot_unlocked_and_usable(g, p, slot) || item::get_is_air(g, &g.main.mouse_item.get())
}

/// Journey knows the item: it can be had without end once it is researched.
fn known(g: &Game, item: i32) -> bool {
    let (mut have, mut needed) = (0, 0);
    let tracker = main::get_local_player_creative_tracker(g).item_sacrifices.get();
    item > 0 && items_sacrificed_unlocks_tracker::try_get_sacrifice_numbers(g, &tracker, item, &mut have, &mut needed) && needed > 0
}

/// `ItemsSacrificedUnlocksTracker.IsFullyResearched`.
fn researched(g: &Game, item: i32) -> bool {
    let (mut have, mut needed) = (0, 0);
    let tracker = main::get_local_player_creative_tracker(g).item_sacrifices.get();
    item > 0 && items_sacrificed_unlocks_tracker::try_get_sacrifice_numbers(g, &tracker, item, &mut have, &mut needed) && needed > 0 && have >= needed
}

/// The cursor `ItemSlot.OverrideHover` and `GetAlternateClickAction` (ItemSlot.cs 571-700) choose, -1 for none.
fn alternate(g: &Game, p: &Ref<player::Object>, inv: &Items, context: i32, slot: i32, favourite: bool) -> i32 {
    let m = &g.main;
    let item = inv.at(slot as usize).get();
    if item::get_is_air(g, &item) {
        return -1;
    }
    if favourite && matches!(context, 0..=2 | 32 | 8..=12) {
        return 3;
    }
    if item.favorited.get() {
        return -1;
    }
    let o = &g.item_slot_options;
    let sell_or_trash = || match m.npc_shop.get() > 0 {
        false => 6,
        true if (71..=74).contains(&item.type_.get()) => -1,
        true => 10,
    };
    let fits = || player_item_space_status::get_can_take_item_to_personal_inventory(g, &mut player::item_space_item(g, p, item.clone()));
    if g.control_key.get() && !o.disable_quick_trash.get() && o.disable_left_shift_trash_can.get() {
        return if matches!(context, 0..=4 | 7 | 32) { sell_or_trash() } else { -1 };
    }
    if !g.shift_key.get() {
        return -1;
    }
    match context {
        0..=2 if g.research_menu.get() => if context == 0 { 9 } else { -1 },
        0..=2 if m.in_reforge_menu.get() => if context == 0 && item::can_have_prefixes(g, &item) { 9 } else { -1 },
        0..=2 if m.in_guide_craft_menu.get() => if context == 0 && item.material.get() { 9 } else { -1 },
        0..=2 if p.chest.get() != -1 => if chest_ui::try_placing_in_chest(g, inv.clone(), slot, true, context) { 9 } else { -1 },
        0..=2 if !o.disable_quick_trash.get() && !o.disable_left_shift_trash_can.get() => sell_or_trash(),
        3 | 4 | 32 if fits() => 8,
        5..=12 | 16..=20 | 33 | 29 if fits() => 7,
        _ => -1,
    }
}

/// A command from the client. It offers what it saw a moment ago; the game decides whether the recipe can still be made.
pub fn click(g: &Game, p: &Ref<player::Object>, kind: i32, [a, b, c]: [i32; 3]) -> bool {
    let recipes = g.main.recipe.get();
    if kind == 11 && (a < 0 || a >= recipes.len() || !host_write::can_craft(g, p.clone(), recipes.at(a as usize).get(), c >> 27 & 1 != 0, c >> 16 & 1 != 0)) {
        return false;
    }
    // `HoverOverCraftingItemButton` (Main.cs 43163): not while an item is in use or items fly to the chests. The gamepad's quick craft does not ask.
    if kind == 11 && c >> 27 & 1 == 0 && (player::get_using_or_reusing_item(g, p) || player::is_stacking_items(g, p)) {
        return false;
    }
    run(g, p, kind, [a, b, c])
}

/// One command. `false`: it does not fit the state (a window that closed meanwhile), nothing happened.
pub fn run(g: &Game, p: &Ref<player::Object>, kind: i32, [a, b, c]: [i32; 3]) -> bool {
    let m = &g.main;
    match kind {
        1 => p.hb_locked.set(!p.hb_locked.get()),
        // The slots: a left click, a right click; with the pointer that marks a favourite (3) or throws away (6).
        // An item of the shop goes into the chat line: the client's.
        10 if c >> 16 & 1 != 0 => return false,
        2..=6 | 10 => {
            let (context, slot, right) = if kind == 10 { (15, a, b == 1) } else { (a, b, kind == 4 || kind == 6) };
            let Some(inv) = slots(g, p, context) else { return false };
            if slot < 0 || slot >= inv.len() || !usable(g, p, context, slot) {
                return false;
            }
            // Nothing is no favourite (`alternate`).
            if kind == 2 && item::get_is_air(g, &inv.at(slot as usize).get()) {
                return false;
            }
            // Nor does nothing go into the trash, where it would take the place of what lies there, or a favourite.
            if kind == 5 && { let i = inv.at(slot as usize).get(); item::get_is_air(g, &i) || i.favorited.get() } {
                return false;
            }
            let mouse = [&m.mouse_left, &m.mouse_left_release, &m.mouse_right, &m.mouse_right_release];
            let was = mouse.map(|v| v.get());
            let on = if kind == 10 { true } else { c & 1 != 0 };
            let fresh = if kind == 10 { c & 0xff <= 1 } else { c & 2 != 0 };
            mouse[if right { 2 } else { 0 }].set(on);
            mouse[if right { 3 } else { 1 }].set(fresh);
            match kind {
                4 => {
                    m.super_fast_stack.set(c >> 8 & 0xff);
                    m.stack_delay.set(c >> 16 & 0xff);
                    m.stack_split.set(c >> 24 & 0xff);
                }
                10 => {
                    m.stack_split.set(c & 0xff);
                    m.super_fast_stack.set(c >> 8 & 0xff);
                }
                _ => m.stack_split.set(0),
            }
            m.cursor_override.set(match kind {
                2 => 3,
                5 => 6,
                _ => -1,
            });
            if right {
                item_slot::right_click(g, inv.clone(), context, slot);
            } else {
                item_slot::left_click(g, inv.clone(), context, slot);
            }
            m.cursor_override.set(-1);
            mouse.iter().zip(was).for_each(|(v, w)| v.set(w));
            keep(g, p, context, &inv);
        }
        // A press with Shift, Ctrl or the favourite key held, and every click on the Journey grid of unlimited items (context 29,
        // the slot is the item). The third number: bit 0 Shift, 1 Ctrl, 2 favourite key, 3 the research page is shown, 4 a left
        // press, 5 the right button, 6 its first tick, then the split clocks of kind 4 from bit 8.
        30 => {
            let bit = |i: i32| c >> i & 1 != 0;
            let inv = if a == 29 {
                if !main::get_is_journey_mode(g) || !(researched(g, b) || crate::quality::all_items(g) && known(g, b)) {
                    return false;
                }
                let item = item::new(g);
                given::item_set_defaults(g, &item, b, Default::default());
                Arr::from_vec(vec![item])
            } else {
                match slots(g, p, a) {
                    Some(inv) => inv,
                    None => return false,
                }
            };
            let slot = if a == 29 { 0 } else { b };
            if slot < 0 || slot >= inv.len() || !usable(g, p, a, slot) {
                return false;
            }
            let keys = (g.shift_key.get(), g.control_key.get());
            g.shift_key.set(bit(0));
            g.control_key.set(bit(1));
            g.research_menu.set(bit(3));
            let mouse = [&m.mouse_left, &m.mouse_left_release, &m.mouse_right, &m.mouse_right_release];
            let was = mouse.map(|v| v.get());
            for (v, on) in mouse.iter().zip([bit(4), bit(4), bit(5), bit(6)]) {
                v.set(on);
            }
            if bit(5) {
                m.super_fast_stack.set(c >> 8 & 0xff);
                m.stack_split.set(c >> 16 & 0xff);
                item_slot::right_click(g, inv.clone(), a, slot);
            } else {
                m.stack_split.set(0);
                m.cursor_override.set(alternate(g, p, &inv, a, slot, bit(2)));
                item_slot::left_click(g, inv.clone(), a, slot);
                m.cursor_override.set(-1);
            }
            mouse.iter().zip(was).for_each(|(v, w)| v.set(w));
            g.research_menu.set(false);
            g.shift_key.set(keys.0);
            g.control_key.set(keys.1);
            keep(g, p, a, &inv);
        }
        // The key of a hotbar slot (the third number) while the player points at an item: `quality::hotbar_swap`, or vanilla's choice of the slot.
        31 => {
            if !(0..10).contains(&c) {
                return false;
            }
            let inv = if m.player_inventory.get() && matches!(a, 0..=4 | 32) { slots(g, p, a) } else { None };
            match inv {
                Some(inv) if (0..inv.len()).contains(&b) && crate::quality::hotbar_swap(g, p, &inv, a, b as usize, c as usize) => {}
                _ => return run(g, p, 24, [c, 0, 0]),
            }
        }
        // The eyes beside the equipment.
        7 => match a {
            0 if (0..p.hide_visible_accessory.get().len()).contains(&b) => {
                let v = p.hide_visible_accessory.get();
                v.at(b as usize).set(!v.at(b as usize).get());
            }
            1 if b == 0 => player::toggle_pet(g, p),
            1 if b == 1 => player::toggle_light(g, p),
            2 => p.enabled_super_cart.set(!p.enabled_super_cart.get()),
            _ => return false,
        },
        8 if p.chest.get() == -1 => return false,
        8 => match a {
            0 => chest_ui::loot_all(g),
            1 => chest_ui::deposit_all(g),
            2 => chest_ui::quick_stack(g, false),
            3 => chest_ui::restock(g),
            4 => item_sorting::sort_chest(g),
            _ => return false,
        },
        9 => item_sorting::sort_inventory(g),
        11 => {
            let recipes = m.recipe.get();
            if a < 0 || a >= recipes.len() || c < 0 {
                return false;
            }
            m.stack_split.set(c & 0xff);
            m.super_fast_stack.set(c >> 8 & 0xff);
            m.stack_delay.set(c >> 17 & 0xff);
            let quick = c >> 27 & 1 != 0;
            let n = if quick { 1 } else { (m.super_fast_stack.get() + 1) * if c >> 26 & 1 != 0 { 10 } else { 1 } };
            crafting_requests::craft_item(g, recipes.at(a as usize).get(), n, quick);
        }
        12 => {
            let price = (b as i64) << 32 | a as u32 as i64;
            if price < 0 || !m.in_reforge_menu.get() || m.reforge_item.get().type_.get() <= 0 || !player::buy_item(g, p, price, -1) {
                return false;
            }
            main::reforge_item_in_reforge_slot(g);
        }
        13 => {
            if !p.dead.get() || !player::allows_respawn_timer_skip(g, p) {
                return false;
            }
            p.release_jump.set(false);
            player::skip_respawn_time(g, p);
        }
        14 | 15 => {
            let npcs = m.npc.get();
            if a < 0 || a >= npcs.len() || p.dead.get() || p.talk_npc.get() == a || p.tile_interaction_happened.get() {
                return false;
            }
            let n = npcs.at(a as usize).get();
            if !n.active.get() || npc::currently_shimmer_transparent(g, &n) || (n.type_.get() == 685) != (kind == 15) {
                return false;
            }
            m.npc_chat_release.set(false);
            if kind == 15 {
                if !main::try_freeing_elder_slime(g, a) {
                    return false;
                }
                npc::transform_elder_slime(g, a);
                sound(g, 22);
            } else {
                ingame_ui_windows::close_all(g, true);
                player::drop_item_check(g, p);
                player::set_talk_npc(g, p, a);
                m.npc_chat_text.set(npc::get_chat(g, &n));
                sound(g, 24);
            }
        }
        16 | 17 => {
            let talk = p.talk_npc.get();
            if !m.hair_window.get() || talk < 0 || m.npc.get().at(talk as usize).get().type_.get() != 353 || a < 0 {
                return false;
            }
            if kind == 17 && (c <= 0 || !player::buy_item(g, p, c as i64, -1)) {
                return false;
            }
            p.hair.set(a);
            p.hair_color.set(Color::new_i32_i32_i32(b >> 16 & 0xff, b >> 8 & 0xff, b & 0xff));
            if kind == 17 {
                main::buy_hair_window(g);
            }
        }
        18 if !m.clothes_window.get() => return false,
        18 => match a {
            1 => main::save_clothes_window(g),
            2 => main::cancel_clothes_window(g, c & 8 != 0),
            // The voice sample is a sound only.
            3 => crate::given::note(g, "voice sample", &[b as f64]),
            _ => return false,
        },
        19 => {
            let system = m.pylon_system.get();
            let list = system.pylons.get();
            if a < 0 || a >= list.count() {
                return false;
            }
            m.mouse_left_release.set(false);
            m.map_fullscreen.set(false);
            let pylon = list.get(a);
            if m.net_mode.get() == 1 {
                // `NetTeleportPylonModule.SerializeUseRequest`.
                let w = crate::net::packet(8);
                w.write_u8(2);
                w.write_i16(pylon.position_in_tiles.x);
                w.write_i16(pylon.position_in_tiles.y);
                w.write_u8(pylon.type_of_pylon as u8);
                crate::net::send_to_server(g, w);
            } else if !crate::mods::pylons::travel(g, pylon, p.who_am_i.get()) {
                teleport_pylons_system::handle_teleport_request(g, &system, pylon, p.who_am_i.get());
            }
            sound(g, 11);
        }
        20 => emote_bubble::make_local_player_emote(g, a),
        21 => return power(g, a, b),
        22 => {
            let menu = m.creative_menu.get();
            let mut n = 0;
            if !main::get_is_journey_mode(g) || menu.item_slots_for_ui.get().at(0).get().type_.get() != a {
                return false;
            }
            creative_ui::sacrifice_item_ref_i32(g, &menu, &mut n);
            return n > 0;
        }
        23 => {
            let Some(inv) = slots(g, p, a) else { return false };
            if b < 0 || b >= inv.len() || main::local_player_has_pending_inventory_actions(g) {
                return false;
            }
            inv.at(b as usize).get().new_and_shiny.set(false);
        }
        24 if (0..10).contains(&a) && !p.hb_locked.get() => p.change_item.set(a),
        25 => {
            if a < 0 || a >= g.banner_system.claimable_banners.get().len() || b < 0 || b > 65535 || b == 0 && c & 1 == 0 {
                return false;
            }
            if b > 0 && m.net_mode.get() == 1 {
                // `NetBannersModule.WriteClaimRequest`.
                let w = crate::net::packet(11);
                w.write_u8(3);
                w.write_i16(a as i16);
                w.write_u16(b as u16);
                crate::net::send_to_server(g, w);
            } else if b > 0 {
                banner_system::handle_banner_claim_request(g, a, b as u16, p.who_am_i.get());
            }
            if c & 1 != 0 {
                banner_system::clear_new_banner(g, a);
            }
        }
        26 => player::quick_stack_all_chests(g, p),
        // The summon buttons of Journey worlds: a net id, and 1 for an enemy (`quality::summon`).
        33 => return crate::quality::summon(g, p, a, b == 1),
        // The mode for the keyboard alone: between the hotbar and the rest of the bag.
        34 => return crate::quality::other_side(g, p, a),
        38 => return crate::quality::turn_rows(g, p),
        // The same mode: a recipe is made into the bag.
        39 => return crate::quality::make(g, p, a, b, c == 1) > 0,
        // The same mode: it locks on to an enemy, or no longer.
        40 => g.lock_on.set(a == 1),
        // The icon of an effect was clicked.
        41 => return crate::quality::remove_buff(g, p, a),
        // The same mode: an item is used from where it lies.
        37 => {
            let Some(inv) = slots(g, p, a).filter(|inv| matches!(a, 0..=4 | 32) && (0..inv.len()).contains(&b)) else { return false };
            let item = inv.at(b as usize).get();
            return match crate::quality::use_from(g, p, &item, a, b) {
                // A fresh right click puts it on, opens it or takes one of it.
                crate::quality::Use::Click => run(g, p, 4, [a, b, 3]),
                crate::quality::Use::Started => true,
                crate::quality::Use::No => false,
            };
        }
        // The same mode, with a shop open: a slot of the shop is bought into the bag, one of the bag is sold.
        36 => {
            if !m.player_inventory.get() || m.npc_shop.get() <= 0 || !matches!(a, 0..=2 | 15) {
                return false;
            }
            let Some(inv) = slots(g, p, a).filter(|inv| (0..inv.len()).contains(&b)) else { return false };
            let item = inv.at(b as usize).get();
            if item::get_is_air(g, &item) {
                return false;
            }
            // As a click on a slot: not while something is in use or in the hand.
            let busy = main::local_player_has_pending_inventory_actions(g) || !item::get_is_air(g, &m.mouse_item.get()) || p.item_animation.get() != 0 || p.item_time.get() != 0;
            // Shift is a key of the client's here; the game would buy ten times as many with it.
            let shift = g.shift_key.replace(false);
            if a == 15 {
                if !busy && player_item_space_status::get_can_take_item_to_personal_inventory(g, &mut player::item_space_item(g, p, item)) {
                    run(g, p, 10, [b, 0, (c.clamp(1, 10) - 1) << 8 | 1]);
                    let bought = m.mouse_item.get();
                    if !item::get_is_air(g, &bought) {
                        // What finds no place stays in the hand.
                        m.mouse_item.set(player::get_item(g, p, bought, g.get_item_settings.quick_transfer_from_slot.get()));
                    }
                }
            } else if !busy && !item.favorited.get() && !(71..=74).contains(&item.type_.get()) {
                m.cursor_override.set(10);
                item_slot::override_left_click(g, inv.clone(), a, b);
                m.cursor_override.set(-1);
            }
            g.shift_key.set(shift);
        }
        // The same mode: two slots of the bag or of what is open change places.
        35 => {
            let at = |context: i32, slot: i32| {
                let inv = slots(g, p, context).filter(|inv| matches!(context, 0..=4 | 32) && (0..inv.len()).contains(&slot))?;
                Some((inv, context, slot as usize))
            };
            let (Some(here), Some(there)) = (at(a, b), at(c >> 16, c & 0xffff)) else { return false };
            return m.player_inventory.get() && crate::quality::exchange(g, p, here, there);
        }
        32 if !m.player_inventory.get() => return false,
        32 if a == 1 => ingame_ui_windows::close_all(g, true),
        32 => room_for_crafting(g, p),
        27 => {
            let all = g.npc_interactions.all.get();
            if p.talk_npc.get() == -1 || a < 0 || a >= all.count() {
                return false;
            }
            let i = all.get(a);
            if i.kind.get() == npc_interaction::KIND_NPC_INTERACTIONS_ACTIONS_OPEN_SIGN || !npc_interaction::v_condition(g, &i) {
                return false;
            }
            npc_interaction::v_interact(g, &i);
        }
        28 | 29 => {
            let n = if kind == 28 { a } else { c };
            let query = kind == 29 && n == -1;
            if !query && (n < 0 || n >= m.npc.get().len() || { let n = m.npc.get().at(n as usize).get(); !n.active.get() || !n.town_npc.get() }) {
                return false;
            }
            if kind == 28 {
                world_gen::kick_out(g, n);
            } else if !world_gen::in_world_i32_i32_i32(g, a, b, 10) {
                return false;
            } else if world_gen::move_town_npc(g, a, b, n, None) {
                if query {
                    crate::sync::new_text(g, crate::given::text(g, &Str::new("LegacyInterface.39"), &[]), 255, 240, 20);
                } else {
                    world_gen::move_room(g, a, b, n);
                }
            } else {
                return query;
            }
        }
        _ => return false,
    }
    true
}

/// `NewCraftingUI.Open`: the other windows close, a shop among them, and the inventory opens. Not over a chest or the Guide's window, which stay.
pub fn room_for_crafting(g: &Game, p: &Ref<player::Object>) {
    if !g.main.player_inventory.get() || p.chest.get() == -1 && !g.main.in_guide_craft_menu.get() {
        ingame_ui_windows::close_all(g, true);
    }
    g.main.player_inventory.set(true);
}

/// What only a game with others knows: hostile or not (`Main.DrawPVPIcons`).
pub fn toggle_hostile(g: &Game, p: &Ref<player::Object>) {
    if g.main.net_mode.get() == 1 {
        p.hostile.set(!p.hostile.get());
        net_message::send_data(g, 30, -1, -1, Str::default(), p.who_am_i.get(), 0.0, 0.0, 0.0, 0, 0, 0);
    }
}
/// The same for the team.
pub fn change_team(g: &Game, p: &Ref<player::Object>, team: i32) {
    if g.main.net_mode.get() == 1 && (0..6).contains(&team) && p.team.get() != team {
        p.team.set(team);
        net_message::send_data(g, 157, -1, -1, Str::default(), p.who_am_i.get(), 0.0, 0.0, 0.0, 0, 0, 0);
    }
}
/// `Main.TriggerPing`: the others see it too; the own map has it already.
pub fn ping(g: &Game, at: Vector2) {
    if at.x.is_finite() && at.y.is_finite() {
        crate::net::send_to_server(g, net_ping_module::serialize(g, at));
    }
}

/// A power of the Journey menu: vanilla's own packet comes back to the only player there is; with others it goes to the server.
fn power(g: &Game, id: i32, value: i32) -> bool {
    use i_creative_power as k;
    let powers = g.creative_power_manager.instance.get().powers_by_id.get();
    if id < 0 || id > 65535 || !powers.contains_key(&(id as u16)) {
        return false;
    }
    let p = powers.get(&(id as u16));
    let me = g.main.my_player.get();
    if !creative_powers_helper::is_available_for_player(g, p.clone(), me) {
        return false;
    }
    let slider = f32::from_bits(value as u32);
    let fits = value >= 0 && (0.0..=1.0).contains(&slider);
    let online = g.main.net_mode.get() == 1;
    let ask = |write: &dyn Fn(&trs_worldgen::io::Stream)| {
        let w = net_creative_powers_module::prepare_packet(g, id as u16, 0);
        write(&w);
        crate::net::send_to_server(g, w);
    };
    match p.kind.get() {
        k::KIND_CREATIVE_POWERS_FREEZE_TIME
        | k::KIND_CREATIVE_POWERS_FREEZE_RAIN_POWER
        | k::KIND_CREATIVE_POWERS_FREEZE_WIND_DIRECTION_AND_STRENGTH
        | k::KIND_CREATIVE_POWERS_STOP_BIOME_SPREAD_POWER
            if value == 0 || value == 1 =>
        {
            if online {
                ask(&|w| w.write_bool(value == 1))
            } else {
                creative_powers_a_shared_toggle_power::set_power_info(g, &p, value == 1)
            }
        }
        k::KIND_CREATIVE_POWERS_GODMODE_POWER | k::KIND_CREATIVE_POWERS_FAR_PLACEMENT_RANGE_POWER if value == 0 || value == 1 => {
            if online {
                ask(&|w| {
                    w.write_u8(1);
                    w.write_u8(me as u8);
                    w.write_bool(value == 1);
                })
            } else {
                creative_powers_a_per_player_toggle_power::set_enabled_state(g, &p, me, value == 1)
            }
        }
        k::KIND_CREATIVE_POWERS_START_DAY_IMMEDIATELY
        | k::KIND_CREATIVE_POWERS_START_NOON_IMMEDIATELY
        | k::KIND_CREATIVE_POWERS_START_NIGHT_IMMEDIATELY
        | k::KIND_CREATIVE_POWERS_START_MIDNIGHT_IMMEDIATELY
            if value == 1 =>
        {
            if online {
                ask(&|_| {})
            } else {
                creative_powers_a_shared_button_power::v_use_power(g, &p)
            }
        }
        k::KIND_CREATIVE_POWERS_MODIFY_TIME_RATE
        | k::KIND_CREATIVE_POWERS_MODIFY_WIND_DIRECTION_AND_STRENGTH
        | k::KIND_CREATIVE_POWERS_MODIFY_RAIN_POWER
        | k::KIND_CREATIVE_POWERS_DIFFICULTY_SLIDER_POWER
            if fits =>
        {
            p.creative_powers_a_shared_slider_power_needs_to_commit_change.set(false);
            p.creative_powers_a_shared_slider_power_current_target_value.set(slider);
            p.creative_powers_a_shared_slider_power_slider_current_value_cache.set(slider);
            if online {
                ask(&|w| w.write_f32(slider))
            } else {
                creative_powers_a_shared_slider_power::v_update_info_from_slider_value_cache(g, &p)
            }
        }
        k::KIND_CREATIVE_POWERS_SPAWN_RATE_SLIDER_PER_PLAYER_POWER if fits => {
            p.creative_powers_a_per_player_slider_power_slider_current_value_cache.set(slider);
            p.creative_powers_a_per_player_slider_power_current_target_value.set(slider);
            p.creative_powers_a_per_player_slider_power_needs_to_commit_change.set(false);
            p.creative_powers_a_per_player_slider_power_cache_per_player.get().at(me as usize).set(slider);
            if online {
                ask(&|w| {
                    w.write_u8(me as u8);
                    w.write_f32(slider);
                })
            }
        }
        _ => return false,
    }
    true
}

fn sound(g: &Game, id: i32) {
    effects::sound_of_near(g, id, -1, -1, 1, 1.0, 0.0);
}

/// What only the scene of reference/recorder/StateClicks.cs does (kinds from 98).
pub fn scene(g: &Game, p: &Ref<player::Object>, kind: i32, a: i32, b: i32) {
    let m = &g.main;
    match kind {
        98 => {
            player::set_talk_npc(g, p, -1);
            main::cancel_hair_window(g, false);
        }
        99 => {
            g.player_settings.crafting_grid_control.set(1);
            g.player_settings.show_loadout_share_hint.set(false);
        }
        100 => player::kill_me(g, p, player_death_reason::by_other(g, 0), 9999.0, 0, false),
        101 => main::open_clothes_window(g),
        102 => g.banner_system.claimable_banners.get().at(a as usize).set(b as u16),
        103 => {
            main::set_game_mode(g, a);
            p.difficulty.set(b as u8);
        }
        104 => {
            let i = m.creative_menu.get().item_slots_for_ui.get().at(0).get();
            crate::given::item_set_defaults(g, &i, a, Default::default());
            i.stack.set(b);
        }
        105 if a >= 0 => {
            let c = m.chest.get().at(a as usize).get();
            player::open_chest(g, p, c.x.get(), c.y.get(), a);
        }
        105 => {
            let at = player::entity_get_center(g, p);
            m.player_inventory.set(true);
            p.chest.set(a);
            p.chest_x.set((at.x / 16.0) as i32);
            p.chest_y.set((at.y / 16.0) as i32);
        }
        106 => m.player_inventory.set(a != 0),
        107 => crate::given::item_set_defaults(g, &m.reforge_item.get(), a, Default::default()),
        _ => panic!("no command {kind}"),
    }
}

/// `Main.SubmitSignText` with what was written.
pub fn write_sign(g: &Game, p: &Ref<player::Object>, text: Str) {
    if p.sign.get() >= 0 {
        g.main.npc_chat_text.set(text);
        main::submit_sign_text(g);
    }
}

/// `ChestUI.RenameChestSubmit`. A client's name goes out when the chest is closed (`editedChestName`).
pub fn name_chest(g: &Game, p: &Ref<player::Object>, text: Str) {
    let n = p.chest.get();
    let chest = if n < 0 { Default::default() } else { g.main.chest.get().at(n as usize).get() };
    if !chest.is_null() && chest.name.get() != text {
        chest.name.set(text);
        if g.main.net_mode.get() == 1 {
            p.edited_chest_name.set(true);
        }
    }
}

/// A click on a builder toggle: three states for the wires and the actuators, two for the others.
pub fn set_builder(p: &Ref<player::Object>, slot: u8, value: u8) {
    let states = if matches!(slot, 4..=7 | 9) { 3 } else { 2 };
    if slot < 12 && value < states {
        p.builder_acc_status.get().at(slot as usize).set(value as i32);
    }
}

/// A click on an info accessory's icon.
pub fn hide_info(p: &Ref<player::Object>, line: u8) {
    if line < 13 {
        let all = p.hide_info.get();
        let one = all.at(line as usize);
        one.set(!one.get());
    }
}
