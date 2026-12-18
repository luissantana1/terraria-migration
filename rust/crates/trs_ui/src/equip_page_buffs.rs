//! Plan 71, 9c4d part F: the EquipPage 2 buff block of `Main.DrawInventory` (pristine `Main.cs` 42064-42252), the buff icons
//! beside the misc equipment on page 19 (cs 42200-42235), their link points `9000 + k` (cs 42225) and the Shortcuts values
//! `BUFFS_DRAWN` and `BUFFS_PER_COLUMN` (cs 42233-42234), and the buff hover text (cs 42235-42252, `MouseTextHackZoom`, 8e1).
//!
//! The icon is vanilla's `DrawBuffIcon` (Main.cs 44222), the same code the resource-bar buff row uses (`inworld::draw_buff_icon`,
//! 8c2a): its texture, time text, alpha, hover, mouse interface flag and right-click request (`TryRemovingBuff`, as
//! `BuffsOut::remove_request`). This module adds only the page's layout, the link points, the Shortcuts values, the alpha floor
//! of cs 42227-42230 and the hover record. Nothing is performed here: the removal, the mouse text and the banner flag are out
//! values for the caller.
//!
//! Gate: vanilla's block runs under `DrawInventory`'s `EquipPage == 2` branch only; the `SetPosition` calls are not guarded by
//! `PlayerInput.UsingGamepad` (as 9c4c decided), so the link points are returned whenever the block runs.

use trs_render::ui::{UiBatch, UiError};

use crate::draw::Assets;
use crate::inworld::{draw_buff_icon, BarLabels, BarPlayer, BarsUi, BuffsOut};
use crate::link_points::{LinkPointOut, ShortcutsOut};
use crate::textdraw::TextFonts;

/// The first link point of the buff icons: `UILinkPointNavigator.SetPosition(9000 + num28, ...)` (Main.cs 42225).
pub const BUFF_FIRST_POINT: i32 = 9000;
/// `Player.maxBuffs` (Player.cs 1491): the buff slots the loop reads.
pub const MAX_BUFFS: usize = 44;

/// The layout inputs of the block: the `DrawInventory` locals and the Main fields it reads (the icon grid's positions).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EquipBuffsLayout {
    /// `screenWidth` (Main field): the grid's x starts at `screenWidth - 92`, then `+ 8` (cs 42064 and 42199).
    pub screen_width: i32,
    /// `screenHeight` (Main field): the rows per column grow at 630, 680 and 730 (cs 42202-42214).
    pub screen_height: i32,
    /// `mapStyle` (Main field): style 1 moves the three thresholds down by 260 (cs 42203-42213, `(mapStyle == 1).ToInt()`).
    pub map_style: i32,
    /// `num20` (the `DrawInventory` local, the page's top y): the grid's y starts at `num20 + 247` (cs 42065 and 42198).
    pub inventory_y: i32,
}

/// The hover record: vanilla's `MouseTextHackZoom(buffName, [-10, 0,] buffTooltip)` (cs 42235-42252). The name and the tooltip are
/// the caller's (`Lang.GetBuffName`, `GetBuffTooltip`); the caller chooses the melee form when `melee` is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuffHover {
    /// The slot under the mouse (`num27`, the last slot the icon draw reported as hovered).
    pub slot: usize,
    /// `player.buffType[slot]` (`num34`), always above 0 here.
    pub buff_type: i32,
    /// `bannerMouseOver = true` (cs 42242) when the buff is the banner's (type 147).
    pub banner_mouse_over: bool,
    /// `meleeBuff[num34]` (cs 42246): the melee form of the mouse text.
    pub melee: bool,
}

/// The outputs of the block for one call, in the order vanilla makes them.
#[derive(Clone, Debug, PartialEq)]
pub struct EquipBuffsOut {
    /// The icon draws' flags: `mouse_interface` (`player.mouseInterface`) and `remove_request` (`TryRemovingBuff`, not performed).
    /// `hover_slot` is `num27` as the draws return it.
    pub buffs: BuffsOut,
    /// `UILinkPointNavigator.SetPosition(9000 + k, (x + 30, y + 30))` for each drawn buff, in slot order (cs 42225). The position
    /// is the C# argument, unscaled (see [`LinkPointOut::stored`]).
    pub link_points: Vec<LinkPointOut>,
    /// `Shortcuts.BUFFS_DRAWN` then `Shortcuts.BUFFS_PER_COLUMN` (cs 42233-42234): written every time the block runs, even with no buff.
    pub shortcuts: Vec<ShortcutsOut>,
    /// The hover record (cs 42235-42252), when a hovered slot has a buff.
    pub hover: Option<BuffHover>,
}

/// `Main.DrawInventory`'s EquipPage 2 buff block (Main.cs 42200-42252), the part after the misc equipment grid.
///
/// `alpha` is `Main.buffAlpha` (client-kept, 44 entries): the icons read it and the block raises each drawn slot to at least
/// 0.65 (cs 42227-42230). `handler_text(type)` is the buff's `BuffTextHandlers` text (an input, as in `inworld::buffs`).
/// `is_melee(type)` is `meleeBuff[type]` (an input: the table is not in trs_ui).
#[allow(clippy::too_many_arguments)]
pub fn draw_equip_page_buffs(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    layout: &EquipBuffsLayout,
    player: &BarPlayer,
    ui: &BarsUi,
    alpha: &mut [f32; MAX_BUFFS],
    handler_text: &dyn Fn(i32) -> Option<String>,
    labels: &BarLabels,
    is_melee: &dyn Fn(i32) -> bool,
) -> Result<EquipBuffsOut, UiError> {
    // cs 42064, 42065, 42198, 42199: the grid's origin for the page.
    let mut num23 = layout.screen_width - 92;
    let mut num24 = layout.inventory_y;
    num24 += 247;
    num23 += 8;
    let mut num27: i32 = -1;
    let mut num28: i32 = 0;
    // cs 42202-42214: three rows, one more per threshold the screen height passes.
    let mut num29: i32 = 3;
    let num30 = 260;
    let style_shift = if layout.map_style == 1 { num30 } else { 0 };
    if layout.screen_height > 630 + style_shift {
        num29 += 1;
    }
    if layout.screen_height > 680 + style_shift {
        num29 += 1;
    }
    if layout.screen_height > 730 + style_shift {
        num29 += 1;
    }
    let num31 = 46;
    let mut buffs = BuffsOut { hover_slot: -1, mouse_interface: false, remove_request: None };
    let mut out_links = Vec::new();
    for n in 0..MAX_BUFFS {
        if player.buff_type[n] != 0 {
            // cs 42221-42223: column-major grid, columns going left.
            let num32 = num28 / num29;
            let num33 = num28 % num29;
            let x = num23 + num32 * -num31;
            let y = num24 + num33 * num31;
            num27 = draw_buff_icon(batch, assets, fonts, player, ui, alpha, handler_text, labels, num27, n, x, y, &mut buffs)?;
            // cs 42225: the link point at the icon's centre-ish point (+30, +30).
            out_links.push(LinkPointOut { id: BUFF_FIRST_POINT + num28, position: [(x + 30) as f32, (y + 30) as f32] });
            num28 += 1;
            // cs 42227-42230: the drawn slot's alpha is at least 0.65.
            if alpha[n] < 0.65 {
                alpha[n] = 0.65;
            }
        }
    }
    // cs 42233-42234: the Shortcuts values.
    let shortcuts = vec![ShortcutsOut::BuffsDrawn(num28), ShortcutsOut::BuffsPerColumn(num29)];
    buffs.hover_slot = num27;
    // cs 42235-42252: the hover text of the last hovered slot.
    let mut hover = None;
    if num27 >= 0 {
        let num34 = player.buff_type[num27 as usize];
        if num34 > 0 {
            hover = Some(BuffHover {
                slot: num27 as usize,
                buff_type: num34,
                banner_mouse_over: num34 == 147,
                melee: is_melee(num34),
            });
        }
    }
    Ok(EquipBuffsOut { buffs, link_points: out_links, shortcuts, hover })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link_points::LinkPointOut;
    use std::collections::HashMap;
    use trs_render::ui::UiCall;
    use trs_render::{Blend, SpriteSampler};

    /// Screen 1152 x 864, map style 0, the page's top y (`num20`) at 100: the grid's origin is x 1068 (1152 - 92 + 8) and
    /// y 347 (100 + 247). Six rows (864 is above 630, 680 and 730). The buff icons are 32 x 32 in the fixture.
    const SCREEN_W: i32 = 1152;
    const SCREEN_H: i32 = 864;
    const TOP: i32 = 100;

    fn layout() -> EquipBuffsLayout {
        EquipBuffsLayout { screen_width: SCREEN_W, screen_height: SCREEN_H, map_style: 0, inventory_y: TOP }
    }

    fn assets() -> Assets {
        let mut a = Assets::new();
        for t in [1, 2, 3, 4, 5, 6, 7, 8, 147] {
            a.add(&format!("Images/Buff_{t}"), 32, 32);
        }
        a
    }

    /// Five empty fonts (no glyphs): the tests draw no text (no buff time above 2 ticks, no handler text).
    fn fonts(a: &mut Assets) -> std::rc::Rc<TextFonts> {
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                crate::textdraw::FontEntry {
                    font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' },
                    pages: Vec::new(),
                }
            })
            .collect();
        TextFonts::new(entries, glyph, false)
    }

    /// A player whose buffs are `types` in the given slots (the time is 0, so no time text).
    fn player(slots: &[(usize, i32)]) -> BarPlayer {
        let mut buff_type = [0i32; MAX_BUFFS];
        for &(slot, t) in slots {
            buff_type[slot] = t;
        }
        BarPlayer {
            life: 100,
            life_max: 100,
            life_max2: 100,
            mana: 20,
            mana_max2: 20,
            ghost: false,
            dead: false,
            breath: 200,
            breath_max: 200,
            lava_time: 0,
            lava_max: 0,
            lava_wet: false,
            honey_wet: false,
            wet: false,
            top: [0.0, 0.0],
            gfx_off_y: 0.0,
            height: 42,
            buff_type,
            buff_time: [0; MAX_BUFFS],
        }
    }

    fn ui<'a>(flags: &'a dyn Fn(i32) -> u8, mouse: [i32; 2]) -> BarsUi<'a> {
        BarsUi {
            screen_width: SCREEN_W,
            screen_height: SCREEN_H,
            screen_position: [0.0, 0.0],
            zoom: 1.0,
            ui_scale: 1.0,
            mouse_text_color: 255,
            cursor_scale: 1.0,
            mouse,
            player_inventory: true,
            ingame_options: false,
            in_fancy_ui: false,
            capture_active: false,
            in_game_ui_visible: true,
            using_gamepad: false,
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
            mouse_right: false,
            mouse_right_release: false,
            expert_mode: false,
            vampire_seed: false,
            buff_flags: flags,
        }
    }

    fn labels() -> BarLabels<'static> {
        BarLabels { life: "Life:", mana: "Mana", days: "d", hours: "h", minutes: "m", seconds: "s" }
    }

    fn no_text(_: i32) -> Option<String> {
        None
    }

    fn not_melee(_: i32) -> bool {
        false
    }

    fn no_flags(_: i32) -> u8 {
        0
    }

    /// Runs the block with the fixture and returns the output, the batch and the alpha array.
    fn run(
        layout: &EquipBuffsLayout,
        p: &BarPlayer,
        mouse: [i32; 2],
        edit: impl FnOnce(&mut BarsUi),
        alpha: &mut [f32; MAX_BUFFS],
        melee: &dyn Fn(i32) -> bool,
    ) -> (EquipBuffsOut, UiBatch) {
        let mut a = assets();
        let f = fonts(&mut a);
        let flags: &dyn Fn(i32) -> u8 = &no_flags;
        let mut u = ui(flags, mouse);
        edit(&mut u);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let out = draw_equip_page_buffs(&mut batch, &a, &f, layout, p, &u, alpha, &no_text, &labels(), melee).unwrap();
        (out, batch)
    }

    /// Eight buffs in slots 0 to 7 (types 1 to 8). Six rows: the first column is slots 0 to 5 at x 1068, y 347 + 46 k; the
    /// second column is slots 6 and 7 at x 1022, y 347 and 393. The link points are at +30: 9000 (1098, 377), 9005 (1098, 607),
    /// 9006 (1052, 377), 9007 (1052, 423). At 1.5 and 2.0 the stored values are the positions times the UI scale.
    #[test]
    fn grid_and_link_points_are_vanilla_at_three_ui_scales() {
        let slots: Vec<(usize, i32)> = (0..8).map(|k| (k, k as i32 + 1)).collect();
        let p = player(&slots);
        let mut alpha = [0.4f32; MAX_BUFFS];
        let (out, batch) = run(&layout(), &p, [0, 0], |_| {}, &mut alpha, &not_melee);
        let ids: Vec<i32> = out.link_points.iter().map(|l| l.id).collect();
        assert_eq!(ids, (9000..9008).collect::<Vec<i32>>());
        assert_eq!(out.link_points[0].position, [1098.0, 377.0]);
        assert_eq!(out.link_points[5].position, [1098.0, 607.0]);
        assert_eq!(out.link_points[6].position, [1052.0, 377.0]);
        assert_eq!(out.link_points[7].position, [1052.0, 423.0]);
        let s: Vec<[f32; 2]> = out.link_points.iter().map(|l| LinkPointOut::stored(l, 1.5)).collect();
        assert_eq!(s[0], [1647.0, 565.5]);
        assert_eq!(s[7], [1578.0, 634.5]);
        let t: Vec<[f32; 2]> = out.link_points.iter().map(|l| LinkPointOut::stored(l, 2.0)).collect();
        assert_eq!(t[0], [2196.0, 754.0]);
        assert_eq!(t[7], [2104.0, 846.0]);
        // One icon texture per buff, no text, no hover.
        assert_eq!(batch.calls().len(), 8);
        match &batch.calls()[6] {
            UiCall::Texture { dst: trs_render::ui::Dst::Pos(p), .. } => assert_eq!(*p, [1022.0, 347.0]),
            other => panic!("expected a texture call, got {other:?}"),
        }
        assert_eq!(out.hover, None);
    }

    /// The Shortcuts values: BUFFS_DRAWN is the count and BUFFS_PER_COLUMN the rows. Rows: 3, plus one at 630 (screen 700 gives
    /// 5), plus one at 680 (screen 864 gives 6); map style 1 moves the thresholds down by 260 (864 gives 3, 600 gives 3).
    #[test]
    fn shortcuts_follow_the_count_and_the_row_thresholds() {
        let p = player(&[(0, 1), (1, 2)]);
        let cases = [
            (864, 0, 6),
            (864, 1, 3),
            (700, 0, 5),
            (600, 0, 3),
            (1000, 1, 6),
            (1000, 0, 6),
        ];
        for (h, style, rows) in cases {
            let mut alpha = [0.4f32; MAX_BUFFS];
            let mut lay = layout();
            lay.screen_height = h;
            lay.map_style = style;
            let (out, _) = run(&lay, &p, [0, 0], |_| {}, &mut alpha, &not_melee);
            assert_eq!(out.shortcuts, vec![ShortcutsOut::BuffsDrawn(2), ShortcutsOut::BuffsPerColumn(rows)], "height {h}, style {style}");
        }
    }

    /// With no buff, vanilla still writes both Shortcuts values (BUFFS_DRAWN 0, the rows of the screen) and no link point.
    #[test]
    fn no_buffs_writes_the_shortcuts_and_no_link_point() {
        let p = player(&[]);
        let mut alpha = [0.4f32; MAX_BUFFS];
        let (out, batch) = run(&layout(), &p, [0, 0], |_| {}, &mut alpha, &not_melee);
        assert!(out.link_points.is_empty());
        assert_eq!(out.shortcuts, vec![ShortcutsOut::BuffsDrawn(0), ShortcutsOut::BuffsPerColumn(6)]);
        assert!(batch.calls().is_empty());
        assert_eq!(out.hover, None);
    }

    /// Each drawn slot's alpha is raised from 0.4 to 0.65 (the icon's own clamp gives 0.4 with no hover, then cs 42227 raises it);
    /// the slot with no buff keeps its value.
    #[test]
    fn drawn_slots_are_raised_to_065_and_empty_slots_are_kept() {
        let p = player(&[(0, 1), (3, 4)]);
        let mut alpha = [0.4f32; MAX_BUFFS];
        alpha[9] = 0.9;
        let (_out, _) = run(&layout(), &p, [0, 0], |_| {}, &mut alpha, &not_melee);
        assert_eq!(alpha[0], 0.65);
        assert_eq!(alpha[3], 0.65);
        assert_eq!(alpha[9], 0.9);
    }

    /// The mouse on the first icon (1068 to 1100, 347 to 379): the hover record is slot 0 of type 1, the mouse interface is on,
    /// and the alpha goes up by 0.1 in the icon draw (0.4 to 0.5) before the 0.65 floor. A right click asks for the removal.
    #[test]
    fn hover_sets_the_record_and_a_right_click_asks_for_the_removal() {
        let p = player(&[(0, 1)]);
        let mut alpha = [0.4f32; MAX_BUFFS];
        let (out, _) = run(&layout(), &p, [1080, 360], |_| {}, &mut alpha, &not_melee);
        assert!(out.buffs.mouse_interface);
        assert_eq!(out.buffs.hover_slot, 0);
        assert_eq!(out.buffs.remove_request, None);
        assert_eq!(out.hover, Some(BuffHover { slot: 0, buff_type: 1, banner_mouse_over: false, melee: false }));
        assert_eq!(alpha[0], 0.65);
        let mut alpha2 = [0.4f32; MAX_BUFFS];
        let (out2, _) = run(&layout(), &p, [1080, 360], |u| {
            u.mouse_right = true;
            u.mouse_right_release = true;
        }, &mut alpha2, &not_melee);
        assert_eq!(out2.buffs.remove_request, Some(0));
    }

    /// The banner buff (type 147) sets the banner flag of the record, and the melee choice comes from the caller's table. It is the
    /// only buff, so it is drawn first at (1068, 347): the mouse at (1080, 380) is below it (no hover), at (1080, 357) it is on it.
    #[test]
    fn banner_and_melee_come_from_the_record_inputs() {
        let p = player(&[(2, 147)]);
        let melee = |t: i32| t == 147;
        let mut alpha = [0.4f32; MAX_BUFFS];
        let (out, _) = run(&layout(), &p, [1080, 380], |_| {}, &mut alpha, &melee);
        assert_eq!(out.hover, None, "the mouse is below the first icon");
        let mut alpha2 = [0.4f32; MAX_BUFFS];
        let (out2, _) = run(&layout(), &p, [1080, 357], |_| {}, &mut alpha2, &melee);
        assert_eq!(out2.hover, Some(BuffHover { slot: 2, buff_type: 147, banner_mouse_over: true, melee: true }));
    }

    /// `IgnoreMouseInterface` blocks the hover, so no record and no mouse interface, and the link points are still written.
    #[test]
    fn ignored_mouse_gives_no_hover_but_keeps_the_points() {
        let p = player(&[(0, 1)]);
        let mut alpha = [0.4f32; MAX_BUFFS];
        let (out, _) = run(&layout(), &p, [1080, 360], |u| u.ignore_mouse_interface = true, &mut alpha, &not_melee);
        assert!(!out.buffs.mouse_interface);
        assert_eq!(out.hover, None);
        assert_eq!(out.link_points.len(), 1);
    }
}
