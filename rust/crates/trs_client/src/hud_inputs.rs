//! Plan 72, 10a.5 (part 2): the client's producers for the HUD layers, from the v59 snapshot and the client's own values.
//! The layers (`trs_ui`) take these as data. Nothing here is drawn; the draws are in [`crate::hud`].
//!
//! - [`bar_player`] and [`bars_ui`] give the resource bars their inputs (`BarPlayer`, `BarsUi`), from the local player's
//!   `PlayerSnap` (slot 0) and its `EntitySnap` row, and the world row.
//! - [`buff_flags`] gives `Main.vanityPet`, `lightPet` and `buffNoTimeDisplay` as bits (vanilla's three arrays).
//! - [`HudScreen`] is the frame's client values: the window, the camera, the zoom, the UI scale, the mouse and its buttons.

use terraria_rs::content_sets::buff::MOUNT_TYPE;
use terraria_rs::item::lookup_table::{LIGHT_PET, VANITY_PET};
use terraria_rs::sim::snapshot::{EntitySnap, PlayerSnap, WorldSnap, SNAP_EVENT_EXPERT, SNAP_PLAYER};
use trs_ui::inworld::{BarPlayer, BarsUi};

/// `Main.buffNoTimeDisplay` as vanilla sets it in `Main.SetupBuffs` (Main.cs 9220-9239 and 9352-9356): these literal buff types
/// (every write of `buffNoTimeDisplay[n] = true` in `pristine/Terraria/Main.cs`, checked by the test `no_time_list_is_vanillas`),
/// plus every buff type with a mount type (the loop over `BuffID.Sets.MountType`).
pub const NO_TIME_DISPLAY: [i32; 124] = [
    19, 27, 28, 29, 34, 37, 38, 40, 41, 42, 43, 45, 49, 60, 62, 64, 68, 81, 82, 83, 93, 95, 96, 97, 98,
    99, 100, 101, 102, 125, 126, 133, 134, 135, 136, 139, 140, 150, 159, 161, 163, 165, 170, 171, 172,
    182, 186, 187, 188, 199, 200, 201, 202, 213, 214, 216, 217, 219, 258, 259, 260, 261, 262, 263, 264,
    266, 267, 268, 271, 274, 284, 285, 286, 287, 288, 289, 290, 291, 292, 293, 294, 295, 296, 297, 298,
    299, 300, 301, 302, 303, 304, 312, 317, 322, 325, 327, 328, 329, 330, 331, 334, 335, 341, 345, 348,
    349, 351, 352, 353, 354, 355, 356, 365, 366, 371, 372, 373, 382, 385, 386, 389, 390, 393, 394
];

/// `Main.buffNoTimeDisplay[t]`.
pub fn no_time_display(t: i32) -> bool {
    NO_TIME_DISPLAY.binary_search(&t).is_ok() || MOUNT_TYPE.get(t) != -1
}

/// The bits `DrawInterface_Resources_Buffs` reads for a buff type: bit 0 `vanityPet`, bit 1 `lightPet`, bit 2 `buffNoTimeDisplay`.
pub fn buff_flags(t: i32) -> u8 {
    (VANITY_PET.get(t) != 0) as u8 | (((LIGHT_PET.get(t) != 0) as u8) << 1) | ((no_time_display(t) as u8) << 2)
}

/// The local player's row (slot 0): its `PlayerSnap` and its `EntitySnap` (the player's box), when the snapshot has them.
pub fn local_player(players: &[PlayerSnap], rows: &[EntitySnap]) -> Option<(PlayerSnap, EntitySnap)> {
    let p = players.iter().find(|p| p.index == 0)?;
    let row = rows.iter().find(|r| r.kind == SNAP_PLAYER && r.index == 0)?;
    Some((p.clone(), *row))
}

/// `BarPlayer` from the local player: life and mana (`statLifeMax` is the base, `statLifeMax2` is `stat_life_max`), the breath and
/// lava fields, the wet flags, the buffs, and `Entity.Top` (x: `position.X + width / 2`, y: `position.Y`).
pub fn bar_player(p: &PlayerSnap, row: &EntitySnap) -> BarPlayer {
    BarPlayer {
        life: p.stat_life,
        life_max: p.stat_life_max_base,
        life_max2: p.stat_life_max,
        mana: p.stat_mana,
        mana_max2: p.stat_mana_max2,
        ghost: p.ghost != 0,
        dead: p.dead != 0,
        breath: p.breath,
        breath_max: p.breath_max,
        lava_time: p.lava_time,
        lava_max: p.lava_max,
        lava_wet: p.lava_wet != 0,
        honey_wet: p.honey_wet != 0,
        wet: p.wet != 0,
        top: [row.x + (row.width / 2) as f32, row.y],
        gfx_off_y: p.gfx_off_y,
        height: row.height,
        buff_type: p.buff_type.0,
        buff_time: p.buff_time.0,
    }
}

/// The frame's client values for the HUD (the window, the view, the input, and the client-kept cursor and mouse-text colours).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudScreen {
    pub width: i32,
    pub height: i32,
    /// `Main.screenPosition`: the camera's top left, in world pixels.
    pub camera: [f32; 2],
    /// `GameViewMatrix.ZoomMatrix` as a uniform scale (1 with no world).
    pub zoom: f32,
    /// `Main.UIScale` (1.0 until the settings are read, 10a.12).
    pub ui_scale: f32,
    /// `Main.mouseX`, `Main.mouseY` (window pixels).
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub mouse_right: bool,
    pub mouse_right_release: bool,
    /// `Main.cursorScale`, the client-kept pulse (`CursorColor`).
    pub cursor_scale: f32,
}

/// `BarsUi` from the frame's values and the world row. The screen and mouse come from `screen`; the event flags and the vampire
/// seed and the mouse-text pulse are the world's; the inventory, options, fancy UI and gamepad states are the client's (none of
/// them exists in the client yet: they read as off, and the in-game UI as visible).
pub fn bars_ui<'a>(screen: &HudScreen, w: &WorldSnap, buff_flags: &'a dyn Fn(i32) -> u8) -> BarsUi<'a> {
    BarsUi {
        screen_width: screen.width,
        screen_height: screen.height,
        screen_position: screen.camera,
        zoom: screen.zoom,
        ui_scale: screen.ui_scale,
        mouse_text_color: w.mouse_text_color,
        cursor_scale: screen.cursor_scale,
        mouse: screen.mouse,
        player_inventory: false,
        ingame_options: false,
        in_fancy_ui: false,
        capture_active: false,
        in_game_ui_visible: true,
        using_gamepad: false,
        ignore_mouse_interface: false,
        mouse_left: screen.mouse_left,
        mouse_left_release: screen.mouse_left_release,
        mouse_right: screen.mouse_right,
        mouse_right_release: screen.mouse_right_release,
        expert_mode: w.event_flags & SNAP_EVENT_EXPERT != 0,
        vampire_seed: w.vampire_seed != 0,
        buff_flags,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The literal table is every `buffNoTimeDisplay[n] = true;` of the pristine Main.cs (skipped without the pristine tree).
    #[test]
    fn no_time_list_is_vanillas() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pristine/Terraria/Main.cs");
        let Ok(src) = std::fs::read_to_string(&path) else {
            eprintln!("no pristine Main.cs: skipped");
            return;
        };
        let mut ids = BTreeSet::new();
        let mut rest = src.as_str();
        while let Some(at) = rest.find("buffNoTimeDisplay[") {
            rest = &rest[at + "buffNoTimeDisplay[".len()..];
            let end = rest.find(']').unwrap();
            let num = &rest[..end];
            if rest[end..].starts_with("] = true;") {
                if let Ok(id) = num.parse::<i32>() {
                    ids.insert(id);
                }
            }
        }
        let table: BTreeSet<i32> = NO_TIME_DISPLAY.iter().copied().collect();
        assert_eq!(table, ids);
    }

    #[test]
    fn buff_flag_bits() {
        // 19 is a light pet and no-time-display; 40 is a vanity pet (and a no-time one).
        assert_eq!(buff_flags(19), 0b110);
        assert_eq!(buff_flags(40), 0b101);
        assert_eq!(buff_flags(1), 0, "a plain buff has no flags");
        assert!(no_time_display(90), "a mount buff (MountType set) has no time display");
    }

    #[test]
    fn bar_player_maps_the_life_and_mana_fields() {
        let mut p = PlayerSnap::default();
        p.stat_life = 317;
        p.stat_life_max = 440;
        p.stat_life_max_base = 420;
        p.stat_mana = 130;
        p.stat_mana_max2 = 200;
        p.breath = 150;
        p.breath_max = 200;
        p.lava_wet = 1;
        let row = EntitySnap { x: 6000.0, y: 4500.0, width: 20, height: 42, ..EntitySnap::default() };
        let b = bar_player(&p, &row);
        assert_eq!((b.life, b.life_max, b.life_max2), (317, 420, 440));
        assert_eq!((b.mana, b.mana_max2), (130, 200));
        assert_eq!((b.breath, b.breath_max), (150, 200));
        assert!(b.lava_wet && !b.honey_wet);
        assert_eq!(b.top, [6010.0, 4500.0], "x is the position plus half the width");
        assert_eq!(b.height, 42);
    }

    #[test]
    fn bars_ui_takes_the_world_flags_and_the_frame() {
        let screen = HudScreen {
            width: 1152,
            height: 864,
            camera: [5900.0, 4400.0],
            zoom: 1.0,
            ui_scale: 1.0,
            mouse: [300, 200],
            mouse_left: true,
            mouse_left_release: false,
            mouse_right: false,
            mouse_right_release: true,
            cursor_scale: 0.98,
        };
        let mut w = WorldSnap::default();
        w.mouse_text_color = 230;
        w.event_flags = SNAP_EVENT_EXPERT;
        w.vampire_seed = 1;
        let flags = |t: i32| buff_flags(t);
        let u = bars_ui(&screen, &w, &flags);
        assert_eq!((u.screen_width, u.screen_height), (1152, 864));
        assert_eq!(u.screen_position, [5900.0, 4400.0]);
        assert_eq!(u.mouse_text_color, 230);
        assert!(u.expert_mode && u.vampire_seed && u.mouse_left && u.mouse_right_release && !u.mouse_right);
        assert!(u.in_game_ui_visible && !u.player_inventory && !u.ingame_options);
        assert_eq!((u.buff_flags)(19), 0b110);
    }
}
