//! The instruction texts of the link pages 7 equipment, 8 tabs, 16 PVP, 17 info accessories, 18 builder accessories, 19
//! buffs, 20 display doll and 21 hat rack (pristine/Terraria/Initializers/UILinksInitializer.cs: the page-level
//! `OnSpecialInteracts` of cs 747, 795, 991, 1079, 1562, 1681, 1735, 1966, and the point texts: 180-184 (`value15`, `value14`,
//! `value16`, `value17`, `value18`, cs 992-1016), 185-189 (`value19`, cs 1017-1021, context 33 on `MiscDyes`), 305-308, 1550-1556,
//! 1558-1569 (`value`, the `MouseLeft` text, cs 107), 9000-9050 (`value21`, misc 94, cs 1968-1972), 5100-5118 (`value9`, the
//! display doll, cs 755-759), 5000-5003 (`value10`, the hat rack, cs 803-807); plan 71, step 9, sub-step 9c4b).
//!
//! The pattern is the one of `pages_inventory_text` (9c4a2): the page builder attaches its texts with
//! [`attach_equipment_texts`] and the others; each point handler is a function of `&mut LinkHost`. The slot texts of the
//! misc equips and dyes read the caller's `SlotView` (the player's `miscEquips`, `miscDyes`); the tile entity texts read
//! the tile entity's arrays (`SlotArray::DisplayDoll*`, `SlotArray::HatRack*`), which the caller fills in the view. The
//! display doll and hat rack texts are "" unless the tile entity anchor holds that tile entity (`GetTileEntity() is ...`,
//! cs 758 and 806), read from `LinkFacts::tile_entity`.
//!
//! Vanilla differences: none intended.

use crate::link_navigator::TileEntityKind;
use crate::links_initializer::{LinkHost, SlotArray};
use crate::pages_inventory::link_host;
use crate::pages_inventory_text::{command, inventory_line, mouse_left_text, slot_text};
use crate::ui_link::{LinkEnv, UILinkPage, UILinkPoint};

fn point_text(f: fn(&mut LinkHost, i32) -> String) -> impl FnMut(&mut UILinkPoint, &mut dyn LinkEnv) -> String + 'static {
    move |p: &mut UILinkPoint, env: &mut dyn LinkEnv| f(link_host(env), p.id)
}

/// `value21` (cs 1967): `BuildCommand(Lang.misc[94], KeyStatus["MouseLeft"])` ("Try Removing", the buff removal).
pub fn buff_text(h: &LinkHost) -> String {
    command(h, "LegacyMisc.94", &["MouseLeft"])
}

/// The `MouseLeft` text of the points 305-308, 1550-1556 and 1558-1569 (`value`, cs 107): `mouse_left_text`.
pub fn mouse_point_text(h: &mut LinkHost, _id: i32) -> String {
    mouse_left_text(h)
}

/// `value14`..`value18` (cs 992-1016; the misc equip points 180-184): `GetGamepadInstructions(miscEquips, context,
/// CurrentPoint - 180)` with context 19 (180), 20 (181), 18 (182), 17 (183) and 16 (184).
pub fn equip_point_text(h: &mut LinkHost, id: i32) -> String {
    let context = match id {
        180 => 19,
        181 => 20,
        182 => 18,
        183 => 17,
        _ => 16,
    };
    slot_text(h, SlotArray::MiscEquips, context, id - 180)
}

/// `value19` (cs 1017-1021): the misc dye points 185-189, `GetGamepadInstructions(miscDyes, 33, CurrentPoint - 185)`.
pub fn dye_point_text(h: &mut LinkHost, id: i32) -> String {
    slot_text(h, SlotArray::MiscDyes, 33, id - 185)
}

/// `value9` (cs 755-759): the display doll's slot points 5100-5118. The text is "" unless the tile entity is a display doll.
/// Slots 0-17 are the doll's `_equip` (contexts 23 and 24, 39 for slot 8), slots 9-17 map to `_dyes` (context 25);
/// slot 18 (point 5118) is the `_misc` array (context 38) at index 0 (cs 542-567 of `TEDisplayDoll.cs`).
pub fn doll_point_text(h: &mut LinkHost, id: i32) -> String {
    if h.facts.tile_entity != TileEntityKind::DisplayDoll {
        return String::new();
    }
    let slot = id - 5100;
    if slot >= 18 {
        return slot_text(h, SlotArray::DisplayDollMisc, 38, 0);
    }
    if slot < 9 {
        let context = if slot == 8 {
            39
        } else if slot < 3 {
            23
        } else {
            24
        };
        return slot_text(h, SlotArray::DisplayDollEquip, context, slot);
    }
    slot_text(h, SlotArray::DisplayDollDyes, 25, slot - 9)
}

/// `value10` (cs 803-807): the hat rack's points 5000-5003. "" unless the tile entity is a hat rack; slots 0-1 are `_items`
/// (context 26), slots 2-3 are `_dyes` at 0-1 (context 27; `TEHatRack.GetItemGamepadInstructions`, cs 205-216).
pub fn hat_rack_point_text(h: &mut LinkHost, id: i32) -> String {
    if h.facts.tile_entity != TileEntityKind::HatRack {
        return String::new();
    }
    let slot = id - 5000;
    if slot >= 2 {
        slot_text(h, SlotArray::HatRackDyes, 27, slot - 2)
    } else {
        slot_text(h, SlotArray::HatRackItems, 26, slot)
    }
}

/// The page-level line of every page of this file: the `Inventory` and `HotbarMinus/Plus` line (cs 747, 795, 991, 1079,
/// 1562, 1681, 1735, 1966).
fn page_line(page: &mut UILinkPage) {
    page.on_special_interacts(|_p: &mut UILinkPage, env: &mut dyn LinkEnv| inventory_line(link_host(env)));
}

/// Page 7 equipment: the page line and the points 180-189.
pub fn attach_equipment_texts(page: &mut UILinkPage) {
    page_line(page);
    for id in 180..=184 {
        page.link_map[id].on_special_interacts(point_text(equip_point_text));
    }
    for id in 185..=189 {
        page.link_map[id].on_special_interacts(point_text(dye_point_text));
    }
}

/// Page 8 tabs: the page line and the four tab points (`MouseLeft`, cs 1084-1087).
pub fn attach_tabs_texts(page: &mut UILinkPage) {
    page_line(page);
    for id in 305..=308 {
        page.link_map[id].on_special_interacts(point_text(mouse_point_text));
    }
}

/// Page 16 PVP: the page line and the points 1550-1556 (`MouseLeft`); 1557 and 1570 have no text.
pub fn attach_pvp_texts(page: &mut UILinkPage) {
    page_line(page);
    for id in 1550..=1556 {
        page.link_map[id].on_special_interacts(point_text(mouse_point_text));
    }
}

/// Page 17 info accessories: the page line and the points 1558-1569 (`MouseLeft`).
pub fn attach_info_texts(page: &mut UILinkPage) {
    page_line(page);
    for id in 1558..=1569 {
        page.link_map[id].on_special_interacts(point_text(mouse_point_text));
    }
}

/// Page 18 builder accessories: the page line only (cs 1735; its points have no `OnSpecialInteracts`).
pub fn attach_builder_texts(page: &mut UILinkPage) {
    page_line(page);
}

/// Page 19 buffs: the page line and the buff points 9000-9050 (misc 94).
pub fn attach_buffs_texts(page: &mut UILinkPage) {
    page_line(page);
    for id in 9000..=9050 {
        page.link_map[id].on_special_interacts(point_text(buff_point_text));
    }
}

fn buff_point_text(h: &mut LinkHost, _id: i32) -> String {
    buff_text(h)
}

/// Page 20 display doll: the page line and the slots 5100-5118.
pub fn attach_display_doll_texts(page: &mut UILinkPage) {
    page_line(page);
    for id in 5100..=5118 {
        page.link_map[id].on_special_interacts(point_text(doll_point_text));
    }
}

/// Page 21 hat rack: the page line and the slots 5000-5003.
pub fn attach_hat_rack_texts(page: &mut UILinkPage) {
    page_line(page);
    for id in 5000..=5003 {
        page.link_map[id].on_special_interacts(point_text(hat_rack_point_text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instructions::InstructionLookup;
    use crate::key_config::KeyConfiguration;
    use crate::pages_equipment::{
        builder_accessories_page, buffs_page, display_doll_page, equipment_page, hat_rack_page, info_accessories_page,
        pvp_page, tabs_page,
    };
    use crate::pages_inventory::{new_page_host, PageEnv};
    use crate::triggers::TriggersPack;

    /// The English texts the lines use, read from `terraria-reference/decompiled/Terraria.Localization.Content.en-US.Legacy.json`
    /// (`LegacyMisc` 53 "Select", 56 "Close", 64 "Switch menu", 77 "Show visuals", 78 "Hide visuals" and 94 "Try Removing"
    /// (the buff removal, line 941 of the file); lines 841-948 are `LegacyMisc`) and `UI.EnableSuperCart` (line 305 of
    /// `Terraria.Localization.Content.en-US.json`). Any other key panics, so a wrong key fails. The glyph of a binding is `[name]`.
    struct En;
    impl InstructionLookup for En {
        fn text(&self, key: &str) -> String {
            match key {
                "LegacyMisc.53" => "Select",
                "LegacyMisc.56" => "Close",
                "LegacyMisc.64" => "Switch menu",
                "LegacyMisc.77" => "Show visuals",
                "LegacyMisc.78" => "Hide visuals",
                "LegacyMisc.94" => "Try Removing",
                "UI.EnableSuperCart" => "Enable Minecart Boost",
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

    /// The gamepad UI bindings: each name is bound to itself, so its glyph is `[name]`.
    fn kc() -> KeyConfiguration {
        let mut k = KeyConfiguration::new();
        for name in ["Inventory", "HotbarMinus", "HotbarPlus", "MouseLeft", "Grapple"] {
            k.key_status.set(name, vec![name.to_string()]);
        }
        k
    }

    /// A host with the lookup, the bindings, no presses and the view at vanilla's start values.
    fn env() -> PageEnv {
        let mut host = new_page_host();
        host.text.lookup = Some(Box::new(En));
        host.text.kc = kc();
        // Every trigger name the rules read is set (no presses): the set reads its keys by name.
        let mut t = TriggersPack::new();
        for set in [&mut t.current, &mut t.old, &mut t.just_pressed, &mut t.just_released] {
            for name in ["Inventory", "HotbarMinus", "HotbarPlus", "MouseLeft", "Grapple"] {
                set.set_key_bool(name, false);
            }
        }
        host.text.triggers = t;
        PageEnv { host }
    }

    fn point(page: &mut UILinkPage, env: &mut PageEnv, id: i32) -> String {
        page.link_map[id].special_interactions(env)
    }

    const PAGE_LINE: &str = "[Inventory]: Close   [HotbarMinus]/[HotbarPlus]: Switch menu   ";
    const SELECT: &str = "[MouseLeft]: Select   ";

    /// State 1: the page line of pages 7, 8, 16, 17, 18, 19, 20 and 21 is the Close and Switch menu line (cs 747, 795, 991,
    /// 1079, 1562, 1681, 1735, 1966).
    #[test]
    fn page_lines_of_the_eight_pages_are_the_close_and_switch_menu_line() {
        let pages: Vec<UILinkPage> = vec![
            equipment_page(&new_page_host()),
            tabs_page(&new_page_host()),
            pvp_page(&new_page_host()),
            info_accessories_page(&new_page_host()),
            builder_accessories_page(&new_page_host()),
            buffs_page(&new_page_host()),
            display_doll_page(&new_page_host()),
            hat_rack_page(&new_page_host()),
        ];
        for mut page in pages {
            let mut e = env();
            assert_eq!(page.special_interactions(&mut e), PAGE_LINE, "page {}", page.id);
        }
    }

    /// State 2: page 8, the four tabs: `MouseLeft` Select (cs 1084-1087).
    #[test]
    fn tab_points_show_select() {
        let mut page = tabs_page(&new_page_host());
        let mut e = env();
        for id in [305, 306, 307, 308] {
            assert_eq!(point(&mut page, &mut e, id), SELECT, "point {id}");
        }
    }

    /// State 3: page 16, the PVP points 1550-1556 show Select; 1557 and 1570 have no text.
    #[test]
    fn pvp_points_show_select_except_the_last_two() {
        let mut page = pvp_page(&new_page_host());
        let mut e = env();
        for id in 1550..=1556 {
            assert_eq!(point(&mut page, &mut e, id), SELECT, "point {id}");
        }
        assert_eq!(point(&mut page, &mut e, 1557), "");
        assert_eq!(point(&mut page, &mut e, 1570), "");
    }

    /// State 4: page 17, the info accessory points 1558-1569 show Select (cs 1682-1703 loop).
    #[test]
    fn info_points_show_select() {
        let mut page = info_accessories_page(&new_page_host());
        let mut e = env();
        for id in 1558..=1569 {
            assert_eq!(point(&mut page, &mut e, id), SELECT, "point {id}");
        }
    }

    /// State 5: page 19, the buff points show "Try Removing" (misc 94, `value21`, cs 1968-1972), the first, middle and last.
    #[test]
    fn buff_points_show_try_removing() {
        let mut page = buffs_page(&new_page_host());
        let mut e = env();
        for id in [9000, 9025, 9050] {
            assert_eq!(point(&mut page, &mut e, id), "[MouseLeft]: Try Removing   ", "point {id}");
        }
    }

    /// State 6: page 7, the misc equips with an empty slot and an empty mouse. Contexts 16-20 with `slot < 2` show the
    /// visibility line whatever the item is (ItemSlot.cs 4158-4160 and 4214-4216: `Grapple` with misc 78 "Hide visuals",
    /// or 77 "Show visuals" when `hideMisc`), so 180 (context 19, slot 0) and 181 (context 20, slot 1) show "Hide visuals".
    /// Context 18 (point 182, slot 2) shows the super cart line instead (ItemSlot.cs 4331: "Enable Minecart Boost" when
    /// `enabledSuperCart` is false, JSON `UI.EnableSuperCart`).
    #[test]
    fn equipment_points_show_hide_visuals_in_the_first_two_slots_and_the_cart_on_182() {
        let mut page = equipment_page(&new_page_host());
        let mut e = env();
        assert_eq!(point(&mut page, &mut e, 180), "[Grapple]: Hide visuals   ");
        assert_eq!(point(&mut page, &mut e, 181), "[Grapple]: Hide visuals   ");
        assert_eq!(point(&mut page, &mut e, 182), "[Grapple]: Enable Minecart Boost   ");
    }

    /// State 7: page 20, the display doll: with no tile entity the text is "" (cs 758), and so is an empty slot with the
    /// doll (slot 0, slot 8, the vanity slot 5118).
    #[test]
    fn display_doll_text_needs_the_doll_and_is_empty_for_empty_slots() {
        let mut page = display_doll_page(&new_page_host());
        let mut e = env();
        assert_eq!(point(&mut page, &mut e, 5100), "");
        assert_eq!(point(&mut page, &mut e, 5118), "");
        e.host.facts.tile_entity = TileEntityKind::DisplayDoll;
        assert_eq!(point(&mut page, &mut e, 5100), "", "slot 0, empty");
        assert_eq!(point(&mut page, &mut e, 5108), "", "slot 8, empty");
        assert_eq!(point(&mut page, &mut e, 5118), "", "the vanity slot, empty");
    }

    /// State 8: page 21, the hat rack: "" with no hat rack, and "" for an empty hat and dye (cs 806; `TEHatRack`
    /// cs 205-216).
    #[test]
    fn hat_rack_text_needs_the_rack_and_is_empty_for_empty_slots() {
        let mut page = hat_rack_page(&new_page_host());
        let mut e = env();
        assert_eq!(point(&mut page, &mut e, 5000), "");
        e.host.facts.tile_entity = TileEntityKind::HatRack;
        assert_eq!(point(&mut page, &mut e, 5000), "", "hat, empty");
        assert_eq!(point(&mut page, &mut e, 5002), "", "dye, empty");
    }

    /// State 9: page 18 has no point text (cs 1736-1760 set no `OnSpecialInteracts`); its page line is the same.
    #[test]
    fn builder_points_have_no_text() {
        let mut page = builder_accessories_page(&new_page_host());
        let mut e = env();
        for id in [6000, 6005, 6011] {
            assert_eq!(point(&mut page, &mut e, id), "", "point {id}");
        }
    }
}
