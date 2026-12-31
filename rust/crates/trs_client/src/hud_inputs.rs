//! Plan 72, 10a.5 (part 2): the client's producers for the HUD layers, from the v59 snapshot and the client's own values.
//! The layers (`trs_ui`) take these as data. Nothing here is drawn; the draws are in [`crate::hud`].
//!
//! - [`bar_player`] and [`bars_ui`] give the resource bars their inputs (`BarPlayer`, `BarsUi`), from the local player's
//!   `PlayerSnap` (slot 0) and its `EntitySnap` row, and the world row.
//! - [`buff_flags`] gives `Main.vanityPet`, `lightPet` and `buffNoTimeDisplay` as bits (vanilla's three arrays).
//! - [`HudScreen`] is the frame's client values: the window, the camera, the zoom, the UI scale, the mouse and its buttons.

use terraria_rs::content_sets::buff::MOUNT_TYPE;
use terraria_rs::item::id_sets::IS_FOOD;
use terraria_rs::item::lookup_table::{LIGHT_PET, VANITY_PET};
use terraria_rs::item_record::ItemRecord;
use terraria_rs::sim::snapshot::{EntitySnap, PlayerSnap, Snapshot, WorldSnap, SNAP_EVENT_EXPERT, SNAP_PLAYER};
use trs_ui::inworld::{BarPlayer, BarsUi, HotbarInput, HotbarItem};
use trs_ui::slot::SlotFrame;

use crate::item_inputs::{self, item_table, SlotInput};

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

/// `Main.UIScale`: what the player wants, as far as 800 by 600 points still fit (`UIScaleMax`).
pub fn ui_scale(wanted: f32, window: (u32, u32)) -> f32 {
    wanted.min((window.0 as f32 / 800.0).min(window.1 as f32 / 600.0).max(1.0)).max(0.5)
}

/// `Main.TryPickingDefaultUIScale`.
pub fn default_ui_scale(height: u32) -> f32 {
    ((height as f32 / 1080.0 * 1.1 * 100.0).round() / 100.0).clamp(1.0, 2.0)
}

impl HudScreen {
    /// The same frame in the interface's points (`PlayerInput.SetZoom_UI`).
    pub fn in_ui(self) -> HudScreen {
        let to = |v: i32| (v as f32 / self.ui_scale) as i32;
        HudScreen { width: to(self.width), height: to(self.height), mouse: self.mouse.map(to), ..self }
    }
}

/// `BarsUi` from the frame's values and the world row. The screen and mouse come from `screen`; the event flags and the vampire
/// seed and the mouse-text pulse are the world's; the inventory, options, fancy UI and gamepad states are the client's (none of
/// them exists in the client yet: they read as off, and `InGameUI.IsVisible` as false: no in-game UI state is open; it moves the breath bubbles to the screen bottom).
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
        in_game_ui_visible: false,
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

/// The item ids that `Main.InitializeItemAnimations` registers by literal `RegisterItemAnimation` calls (Main.cs 3738-3772; the
/// loop over `ItemID.Sets.IsFood` is the other source, see [`item_animated`]).
pub const ITEM_ANIMATION_IDS: [i32; 16] = [3581, 3580, 75, 575, 547, 520, 548, 521, 549, 3453, 3454, 3455, 4068, 4069, 4070, 5644];

/// `Main.itemAnimations[t] != null`, the hotbar's `Animated` (ItemSlot.cs `DrawItem`): the literal registrations and the food loop.
pub fn item_animated(t: i32) -> bool {
    if terraria_rs::item::modded::item_frames(t).is_some() {
        return true;
    }
    let t = terraria_rs::item::modded::look(t);
    ITEM_ANIMATION_IDS.contains(&t) || IS_FOOD.get(t) != 0
}

/// `Main.inventoryBack` (plan 72, 10a.6 item 2): `(byte)invAlpha` on all four channels, from the stepped `InvAlphaState` (pristine
/// Main.cs 46703). The hotbar and the inventory slots draw with it; the closed 220 stand-in is gone.
pub fn inventory_back_of(alpha: &trs_ui::glow::InvAlphaState) -> [u8; 4] {
    [alpha.back_byte(); 4]
}

/// The client values of the hotbar that the snapshot does not hold (the caller's, see the status of plan 72, 10a.5 phase 3).
pub struct HotbarFacts<'a> {
    /// `Lang.inter[37]` (`LegacyInterface.37`): the name text of an empty selection.
    pub fallback: &'a str,
    /// `Item.AffixName()` of a record (the caller holds the `Localization`).
    pub affix: &'a dyn Fn(&ItemRecord) -> String,
    /// `Main.mouseTextColor` (the pulse) and `Main.inventoryBack` (the draw-time colour the inventory draw sets).
    pub mouse_text: u8,
    pub inventory_back: [u8; 4],
    /// `Main.playerInventory`, `PlayerInput.IgnoreMouseInterface`, `Main.blockMouse`, `LocalPlayer.controlTorch`: client states, off
    /// until their owners exist (the inventory and the input layer).
    pub player_inventory: bool,
    pub ignore_mouse_interface: bool,
    pub block_mouse: bool,
    pub control_torch: bool,
    /// `Main.GlobalTimeWrappedHourly` (the glyph animation of the text draw).
    pub glyph_time: f32,
}

/// One frame of the hotbar's inputs, owned (the layer takes it through [`HotbarFrame::input`]).
pub struct HotbarFrame {
    pub slots: [HotbarItem; 10],
    pub selected: Option<HotbarItem>,
    pub fallback: String,
    pub frame: SlotFrame,
    pub player_inventory: bool,
    pub ghost: bool,
    pub spectating: i32,
    pub hb_locked: bool,
    pub ignore_mouse_interface: bool,
    pub control_torch: bool,
    pub channel: bool,
    pub block_mouse: bool,
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    pub glyph_time: f32,
}

impl HotbarFrame {
    /// The layer's input of this frame (`trs_ui::inworld::HotbarInput`).
    pub fn input(&self) -> HotbarInput<'_> {
        HotbarInput {
            player_inventory: self.player_inventory,
            ghost: self.ghost,
            spectating: self.spectating,
            slots: self.slots.clone(),
            selected: self.selected.clone(),
            fallback_name: &self.fallback,
            mouse: self.mouse,
            mouse_left: self.mouse_left,
            hb_locked: self.hb_locked,
            ignore_mouse_interface: self.ignore_mouse_interface,
            control_torch: self.control_torch,
            channel: self.channel,
            block_mouse: self.block_mouse,
        }
    }
}

/// The hotbar's frame from the snapshot (the local player's row, the owner's item table) and the client's values. `None` when
/// there is no local player or no item table (the layer then draws nothing).
pub fn hotbar_frame(snap: &Snapshot, screen: &HudScreen, facts: &HotbarFacts) -> Option<HotbarFrame> {
    let (p, _row) = local_player(&snap.players, &snap.entities)?;
    let t = item_table(&snap.items, snap.item_owner).ok()?;
    let hb = item_inputs::hotbar(&p, &t);
    let sc = item_inputs::scalars(&p);
    let gate = item_inputs::hover_gate(&p, facts.control_torch, facts.block_mouse, facts.ignore_mouse_interface);
    let item_of = |slot: &SlotInput, count: i32| HotbarItem {
        item: slot.item,
        color: slot.color,
        count,
        animated: item_animated(slot.item.type_),
        affix_name: if slot.is_air() { String::new() } else { (facts.affix)(&slot.item) },
    };
    let slots: [HotbarItem; 10] = std::array::from_fn(|k| {
        let s = &hb.slots[k];
        item_of(&s.item, s.count.unwrap_or(-1))
    });
    // `LocalPlayer.HeldItem` = `inventory[selectedItem]`; outside the inventory there is none.
    let selected = usize::try_from(hb.selected).ok().and_then(|i| t.inventory.get(i)).map(|s| item_of(s, -1));
    Some(HotbarFrame {
        slots,
        selected,
        fallback: facts.fallback.to_string(),
        frame: SlotFrame {
            selected_item: hb.selected,
            hotbar: hb.hotbar,
            has_override: hb.overridden,
            inventory_back: facts.inventory_back,
            mouse_text_colour: facts.mouse_text,
            ess_scale: p.held_ess_scale,
            g_fade: p.held_g_fade,
            disco: p.held_disco,
            new_and_shiny_override: false,
            lit: None,
            do_glowing_mouse_item_draw: false,
            owned_notification_projectiles: sc.owned_1098 > 0 || sc.owned_1123 > 0,
            potion_delay: sc.potion_delay,
            potion_delay_time: sc.potion_delay_time,
            mana_potion_delay: sc.mana_potion_delay,
            item_ticks: snap.world.tick,
        },
        player_inventory: facts.player_inventory,
        ghost: p.ghost != 0,
        spectating: p.spectating,
        hb_locked: hb.locked,
        ignore_mouse_interface: gate.ignore_mouse_interface,
        control_torch: gate.control_torch,
        channel: gate.channel,
        block_mouse: gate.block_mouse,
        mouse: [screen.mouse[0] as i32, screen.mouse[1] as i32],
        mouse_left: screen.mouse_left,
        glyph_time: facts.glyph_time,
    })
}

/// Whether the smart cursor is on (`Main.SmartCursorWanted_Mouse`): the game keeps its own; this one gives the pointer its shape.
#[derive(Clone, Copy, Debug, Default)]
pub struct SmartCursor {
    pub on: bool,
    held: bool,
}

impl SmartCursor {
    /// `Player.TryToToggleSmartCursor` with this frame's controls. `SmartCursorHoldCanReleaseMidUse` has no row and stays off.
    pub fn tick(&mut self, controls: u32, toggle: bool) {
        use terraria_rs::sim::input::{IN_SMART, IN_USE_ITEM};
        let held = controls & IN_SMART != 0;
        if toggle {
            self.on ^= held && !self.held;
        } else {
            self.on = held || (self.on && controls & IN_USE_ITEM != 0);
        }
        self.held = held;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn inventory_back_is_the_inv_alpha_byte_after_the_first_step() {
        // invAlpha starts at 1.0 and steps +0.2 (invDir 1): 1.2 is below 180, so the first step gives 180 (Main.cs 46679-46691).
        let mut a = trs_ui::glow::InvAlphaState::new();
        a.update();
        assert_eq!(inventory_back_of(&a), [180; 4]);
        for _ in 0..1000 {
            a.update();
            let b = a.back_byte();
            assert!((180..=240).contains(&b), "the fade stays in 180 to 240, got {b}");
        }
    }

    use super::*;

    #[test]
    fn the_smart_cursor_toggles_or_lasts_while_held() {
        use terraria_rs::sim::input::{IN_SMART, IN_USE_ITEM};
        let run = |toggle: bool, words: &[u32]| {
            let mut s = SmartCursor::default();
            words.iter().map(|w| { s.tick(*w, toggle); s.on }).collect::<Vec<_>>()
        };
        assert_eq!(run(true, &[IN_SMART, IN_SMART, 0, IN_SMART]), [true, true, true, false]);
        assert_eq!(run(false, &[IN_SMART, 0]), [true, false]);
        assert_eq!(run(false, &[IN_SMART | IN_USE_ITEM, IN_USE_ITEM, 0]), [true, true, false], "a use under way keeps it");
    }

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
        assert!(!u.in_game_ui_visible && !u.player_inventory && !u.ingame_options);
        assert_eq!((u.buff_flags)(19), 0b110);
    }

    /// `Main.itemAnimations[t] != null`: the literal registrations (Main.cs 3738-3772) and the food loop.
    #[test]
    fn item_animated_is_the_registered_set() {
        let ids: BTreeSet<i32> = ITEM_ANIMATION_IDS.iter().copied().collect();
        assert_eq!(ids.len(), ITEM_ANIMATION_IDS.len(), "the literal ids are distinct");
        assert!(item_animated(3581) && item_animated(5644) && item_animated(75));
        assert!(item_animated(353), "a food item (ItemID.Sets.IsFood) is animated");
        assert!(!item_animated(1) && !item_animated(0) && !item_animated(-1));
    }
}
