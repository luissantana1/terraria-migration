//! The equipment pages' slots (plan 70, 8d1b2): EquipPage 0 (the armour, the accessories and the dyes, `DrawInventory`'s else branch,
//! Main.cs 42257-42411) and EquipPage 2 (the misc equips and dyes, Main.cs 42059-42177), with `ItemSlot.Draw` for contexts 8-12, 16-20
//! and 33, `ItemSlot.GetColorByLoadout` (ItemSlot.cs 2784), the loadout shares (`Player.GetEffectiveArmor` and `GetEffectiveDye`,
//! Player.cs 5678-5760, with the armour rules of `ItemSlot.CanEquipInArmorSlot` and `CanEquipBothAccessories`) and the hide icons.
//!
//! Inputs (data, one set per frame): the owner's item rows as [`InvItem`] (the caller maps `trs_client::item_inputs`), the slot frame
//! of [`SlotFrame`], the loadout index and the loadout-change clock (decision 30: `time_for_visual_effects` is the client's
//! visual-effects time, `loadout_change_time` the client's record of the last loadout change, `flashy` is `Main.FlashyEffectsInterface`),
//! the unlock rules' flags (`extraAccessory`, the expert and master mode of the snapshot), the hide bits (`hideVisibleAccessory`,
//! `hideMisc`, v46), and the layout: the screen width, the map push `mH` (vanilla's `DrawInterface_16`, 0 when the map is not drawn: the
//! map is plan 70 8f and not ported) and `inventoryScale` (0.85, set by `DrawInventory`).
//!
//! Named gaps (each checked by the probe fixture, `tests/equip_page.rs`):
//! - the carried item (`Main.mouseItem`) is taken as air (8d1c): no `GetDimSlotForMouseItem` fade, no highlight, no hide-icon hover;
//! - `Options.HighlightNewItems` (a client option): a new-and-shiny item outside the override is `SlotDrawError::NewAndShiny`;
//! - the super cart icon of EquipPage 2 (v47, decision 32): drawn from `unlockedSuperCart` / `enabledSuperCart`; its hover texture
//!   (the cursor over the icon, Main.cs 42170) is not taken until the cursor input (8d1c);
//! - not part of this part (other page parts, named in plan 70): `DrawLoadoutButtons`, `DrawDefenseCounter`, the achievement advisor,
//!   `DrawPageIcons`, the buff icons of EquipPage 2, the hover and click handling (8d2, 8e1), the gamepad path.

use terraria_rs::item::id_sets::{ACCESSORY_INCOMPATIBILITY_TYPE, DUAL_EQUIP_ARMOR};
use terraria_rs::item_record::ItemRecord;
use trs_render::ui::{Dst, UiBatch};

use crate::chat::multiply_rgba;
use crate::draw::{color_mul, Assets};
use crate::sliders::get_lerp_value;
use crate::slot::{draw_item_icon, stack_text, InvItem, SlotDraw, SlotDrawError, SlotFrame};
use crate::textdraw::{FontId, TextFonts, TextInput};

const WHITE: [u8; 4] = [255, 255, 255, 255];
/// `Main.inventoryScale` as `DrawInventory` sets it (Main.cs 41904).
pub const INVENTORY_SCALE: f32 = 0.85;
/// `ItemSlot.LoadoutSlotColors[loadout, 0..2]` (ItemSlot.cs 337-355): the armour (context 8, 10), the accessory (9, 11) and the dye (12).
const LOADOUT_SLOT_COLORS: [[[u8; 4]; 3]; 3] = [
    [[50, 106, 64, 255], [46, 106, 98, 255], [45, 85, 105, 255]],
    [[35, 106, 126, 255], [50, 89, 140, 255], [57, 70, 128, 255]],
    [[122, 63, 83, 255], [104, 46, 85, 255], [84, 37, 87, 255]],
];

/// One loadout's armour (20 rows) and dye (10 rows).
#[derive(Clone, Debug, PartialEq)]
pub struct LoadoutRows {
    pub armor: Vec<InvItem>,
    pub dye: Vec<InvItem>,
}

/// The owner's rows that the equipment pages read: the current armour (20: 0-9 armour, 10-19 vanity), dyes (10), misc equips (5), misc
/// dyes (5) and the three loadouts.
#[derive(Clone, Debug, PartialEq)]
pub struct EquipTables {
    pub armor: Vec<InvItem>,
    pub dye: Vec<InvItem>,
    pub misc: Vec<InvItem>,
    pub misc_dye: Vec<InvItem>,
    pub loadouts: [LoadoutRows; 3],
}

/// The per-frame inputs of the equipment pages (see the module comment).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EquipFrame {
    /// The slot frame (`inventory_back` is the page's `Main.inventoryBack`; the page sets it per slot).
    pub slot: SlotFrame,
    /// `CurrentLoadoutIndex`.
    pub loadout_index: i32,
    /// `extraAccessory` (v43), `Main.expertMode` and `Main.masterMode` (the snapshot's event flags).
    pub extra_accessory: bool,
    pub expert_mode: bool,
    pub master_mode: bool,
    /// `hideVisibleAccessory[0..9]` and `hideMisc[0..4]` (v46).
    pub hide_visible_accessory: [bool; 10],
    pub hide_misc: [bool; 5],
    /// `unlockedSuperCart` and `enabledSuperCart` (v47, decision 32): the super cart icon of EquipPage 2.
    pub unlocked_super_cart: bool,
    pub enabled_super_cart: bool,
    /// `Main.mouseItem` (decision F: a copy of its row), `None` when the carried item is air.
    pub carried: Option<InvItem>,
    /// The cursor in the UI scale (`mouseX`, `mouseY`, a live driver input: 8d1c part 2) and `PlayerInput.IgnoreMouseInterface`.
    pub cursor: [i32; 2],
    pub ignore_mouse_interface: bool,
    /// The client's visual-effects time and its record of the last loadout change (decision 30).
    pub time_for_visual_effects: f64,
    pub loadout_change_time: f64,
    /// `Main.FlashyEffectsInterface`.
    pub flashy: bool,
}

/// The layout of a page: the screen width, the map push (`mH`) and the item scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EquipLayout {
    pub screen_width: i32,
    pub map_push: i32,
    pub scale: f32,
}

impl EquipLayout {
    /// The layout of `DrawInventory`'s equipment page with the map not drawn (`mH` 0).
    pub fn new(screen_width: i32) -> Self {
        EquipLayout { screen_width, map_push: 0, scale: INVENTORY_SCALE }
    }
}

fn air(i: &ItemRecord) -> bool {
    i.type_ <= 0 || i.stack <= 0
}

/// `ItemSlot.Draw` contexts that can share a loadout item (`canLoadoutShareAt`, ItemSlot.cs 367-371).
fn can_share(context: i32) -> bool {
    (8..=12).contains(&context)
}

/// `Player.IsItemSlotUnlockedAndUsable` (Player.cs 12668-12698) for the slots the pages read, from the frame's flags.
pub fn unlocked(f: &EquipFrame, slot: usize) -> bool {
    match slot {
        8 | 18 => f.extra_accessory && f.expert_mode,
        9 | 19 => f.master_mode,
        _ => true,
    }
}

/// `Player.CanDemonHeartAccessoryBeShown` (Player.cs 4261).
pub fn demon_heart_shown(f: &EquipFrame, t: &EquipTables) -> bool {
    if !unlocked(f, 8) && t.armor[8].item.type_ <= 0 && t.armor[18].item.type_ <= 0 {
        return t.dye[8].item.type_ > 0;
    }
    true
}

/// `Player.CanMasterModeAccessoryBeShown` (Player.cs 4270).
pub fn master_mode_shown(f: &EquipFrame, t: &EquipTables) -> bool {
    if !unlocked(f, 9) && t.armor[9].item.type_ <= 0 && t.armor[19].item.type_ <= 0 {
        return t.dye[9].item.type_ > 0;
    }
    true
}

// ---- the armour rules (ItemSlot.cs 3509-3620, Player.cs 5678-5760) ----

/// `ItemSlot.HasSameItemInSlot` (ItemSlot.cs 3533).
fn has_same_item_in_slot(new: &ItemRecord, items: &[InvItem]) -> bool {
    if air(new) {
        return false;
    }
    let n = ACCESSORY_INCOMPATIBILITY_TYPE.get(new.type_);
    items.iter().any(|it| it.item.type_ == new.type_ || (n != -1 && n == ACCESSORY_INCOMPATIBILITY_TYPE.get(it.item.type_)))
}

/// `ItemSlot.CanEquipBothAccessories` (ItemSlot.cs 3442-3471 in the pristine source), `acc1` the one in the slot.
fn can_equip_both(acc1: &ItemRecord, acc2: &ItemRecord, vanity: bool) -> bool {
    if acc1.type_ == acc2.type_ {
        return false;
    }
    if acc1.wing_slot > 0 && acc2.wing_slot > 0 {
        return vanity && (acc1.type_ == 3580 || acc2.type_ == 3580);
    }
    let n1 = ACCESSORY_INCOMPATIBILITY_TYPE.get(acc1.type_);
    let n2 = ACCESSORY_INCOMPATIBILITY_TYPE.get(acc2.type_);
    !(n1 != -1 && n1 == n2)
}

/// `ItemSlot.CanEquipAccessoryInSlot` with `HasIncompatibleAccessory`: `accessories` starts at the absolute slot `offset`.
fn can_equip_accessory_in_slot(new: &ItemRecord, vanity: bool, accessories: &[InvItem], offset: usize, slot: usize) -> bool {
    match accessories.iter().position(|a| !can_equip_both(&a.item, new, vanity)) {
        Some(i) => slot == offset + i,
        None => true,
    }
}

/// `ItemSlot.CanEquipInArmorSlot(player, checkItem, slot)` (ItemSlot.cs 1408-1470 and the accessory branch) over the current armour.
pub fn can_equip_in_armor_slot(armor: &[InvItem], it: &ItemRecord, slot: usize) -> bool {
    let flag = slot % 10 < 3;
    let flag2 = slot < 10;
    if flag {
        match slot % 10 {
            0 if it.head_slot < 0 => return false,
            1 if it.body_slot < 0 => return false,
            2 if it.leg_slot < 0 => return false,
            _ => {}
        }
        let dual = DUAL_EQUIP_ARMOR.get(it.type_) != 0;
        let others = if flag2 { &armor[10..13] } else { &armor[0..3] };
        return dual || !has_same_item_in_slot(it, others);
    }
    if it.accessory == 0 {
        return false;
    }
    if flag2 {
        if can_equip_accessory_in_slot(it, false, &armor[3..10], 3, slot) {
            return !has_same_item_in_slot(it, &armor[13..20]);
        }
        return false;
    }
    if can_equip_accessory_in_slot(it, true, &armor[13..20], 13, slot) {
        return !has_same_item_in_slot(it, &armor[3..10]);
    }
    false
}

/// `Player.CanShareArmor` (Player.cs 5706-5737).
fn can_share_armor(t: &EquipTables, it: &ItemRecord, slot: usize) -> bool {
    if !can_equip_in_armor_slot(&t.armor, it, slot) {
        return false;
    }
    let vanity = slot >= 10;
    let mut slot = slot;
    while slot % 10 > 3 {
        slot -= 1;
        if !air(&t.armor[slot].item) {
            continue;
        }
        for l in 0..3 {
            let other = &t.loadouts[l].armor[slot];
            if !air(&other.item) && other.item.favorited != 0 {
                if can_equip_both(it, &other.item, vanity) {
                    break;
                }
                return false;
            }
        }
    }
    true
}

/// `Player.GetEffectiveArmor(slot, out sharedFromLoadout)` (Player.cs 5688-5706).
pub fn effective_armor(t: &EquipTables, slot: usize) -> (InvItem, Option<u8>) {
    if air(&t.armor[slot].item) {
        for i in 0..3 {
            let it = t.loadouts[i].armor[slot];
            if !air(&it.item) && it.item.favorited != 0 {
                if !can_share_armor(t, &it.item, slot) {
                    break;
                }
                return (it, Some(i as u8));
            }
        }
    }
    (t.armor[slot], None)
}

/// `Player.GetEffectiveDye(slot, out sharedFromLoadout)` (Player.cs 5739-5760).
pub fn effective_dye(t: &EquipTables, slot: usize) -> (InvItem, Option<u8>) {
    if air(&t.dye[slot].item) {
        for i in 0..3 {
            let it = t.loadouts[i].dye[slot];
            if !air(&it.item) && it.item.favorited != 0 {
                return (it, Some(i as u8));
            }
        }
    }
    (t.dye[slot], None)
}

/// `Utils.Remap` (clamped), as `slot.rs` has it.
fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = get_lerp_value(from_min, from_max, value, true);
    to_min + (to_max - to_min) * t
}

/// `ItemSlot.GetColorByLoadout(slot, context)` (ItemSlot.cs 2784-2798): the loadout colour times `Main.inventoryBack` (the Vector4
/// product, truncated to bytes), then `Color.Lerp` towards white by the flash term `Remap(now - lastChange, 0, 30, 0.5, 0)` cubed
/// (zero unless `flashy`). The clock values are the client's (decision 30).
/// `ItemSlot.TryGetSlotColor` (ItemSlot.cs 2805-2833): the loadout's slot colour as the table holds it (no background, no flash);
/// `[0, 0, 0, 0]` when the context or the loadout has none (vanilla returns false and leaves the default colour).
pub fn slot_color(context: i32, loadout_index: i32) -> [u8; 4] {
    let num = match context {
        8 | 10 => 0,
        9 | 11 => 1,
        12 => 2,
        _ => return [0, 0, 0, 0],
    };
    if (0..3).contains(&loadout_index) {
        LOADOUT_SLOT_COLORS[loadout_index as usize][num]
    } else {
        [0, 0, 0, 0]
    }
}

pub fn loadout_color(context: i32, loadout_index: i32, inventory_back: [u8; 4], now: f64, last_change: f64, flashy: bool) -> [u8; 4] {
    let mut color = WHITE;
    let num = match context {
        8 | 10 => Some(0),
        9 | 11 => Some(1),
        12 => Some(2),
        _ => None,
    };
    if let (Some(n), true) = (num, (0..3).contains(&loadout_index)) {
        color = LOADOUT_SLOT_COLORS[loadout_index as usize][n];
    }
    let mul_channel = |a: u8, b: u8| -> u8 {
        let x = (a as f32 / 255.0) * (b as f32 / 255.0);
        ((x * 255.0) as i32).clamp(0, 255) as u8
    };
    let value = [mul_channel(color[0], inventory_back[0]), mul_channel(color[1], inventory_back[1]), mul_channel(color[2], inventory_back[2]), mul_channel(color[3], inventory_back[3])];
    let mut f = remap((now - last_change) as f32, 0.0, 30.0, 0.5, 0.0);
    if !flashy {
        f = 0.0;
    }
    let amount = (f * f * f).clamp(0.0, 1.0);
    let ch = |i: usize| -> u8 { ((value[i] as f32) + (WHITE[i] as f32 - value[i] as f32) * amount) as i32 as u8 };
    [ch(0), ch(1), ch(2), ch(3)]
}

/// The item of a page slot: the rows of its context (8-11 armour, 12 dye, 16-20 misc equips, 33 misc dyes).
fn row_of(t: &EquipTables, context: i32, slot: usize) -> InvItem {
    match context {
        8..=11 => t.armor[slot],
        12 => t.dye[slot],
        16..=20 => t.misc[slot],
        _ => t.misc_dye[slot],
    }
}

/// `ItemSlot.Draw`'s `num15` (the empty-slot icon of the context, ItemSlot.cs 2387-2453).
fn empty_icon(context: i32, slot: usize) -> i32 {
    let s = slot as i32;
    match context {
        8 => match s { 0 => 0, 1 => 6, 2 => 12, _ => -1 },
        9 => match s { 10 => 3, 11 => 9, 12 => 15, _ => -1 },
        10 => 11,
        11 => 2,
        12 | 33 => 1,
        16 => 4,
        17 => 13,
        18 => 7,
        19 => 10,
        20 => 17,
        _ => -1,
    }
}

/// `ItemSlot.Draw` for the equipment contexts 8-12, 16-20 and 33 (ItemSlot.cs 2083-2783), drawn at `position` with `scale`. The
/// background first, then the icon of the item (or of a shared loadout item), the stack text, the expert overlay and the loadout icons.
/// Every named hook is checked before anything is drawn, so a slot is drawn in full or not at all.
#[allow(clippy::too_many_arguments)]
pub fn draw_equip_slot(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &EquipFrame, t: &EquipTables, context: i32, slot: usize, position: [f32; 2], scale: f32, input: &TextInput) -> Result<(), SlotDrawError> {
    let own = row_of(t, context, slot);
    // The plan: the item drawn (the shared loadout item when the slot is empty and a loadout shares one), the empty icon, the loadout
    // icons. Nothing is drawn here.
    let mut item = own;
    let mut num15 = empty_icon(context, slot);
    let mut num16: i32 = -1;
    let mut num18: i32 = -1;
    // The carried item's fade (dim) and highlight (ItemSlot.Draw 2334-2336, 2360); the shared item's 0.6 multiplies the dim (2465-2467).
    let (dim, highlight) = carried_effect(f, t, context, slot)?;
    let mut fade = dim;
    if can_share(context) {
        let (shared, from) = if context == 12 { effective_dye(t, slot) } else { effective_armor(t, slot) };
        if air(&own.item) && from.is_some() {
            item = shared;
            num15 = -1;
            num16 = from.unwrap_or(0) as i32;
            fade *= 0.6;
        } else if !air(&own.item) && own.item.favorited != 0 {
            num18 = f.loadout_index;
        }
    }
    let sd = SlotDraw { link_point_id: -1, item: item.item, color: item.color, context, slot: slot as i32, position, light: [0, 0, 0, 0], scale, count: -1, animated: item.animated, pulse: 0, glow: Default::default() };
    let sf = &f.slot;
    // The background (ItemSlot.cs 2091-2226 for these contexts): the new-and-shiny override, else the switch.
    let back = sf.inventory_back;
    // The mode for the keyboard alone: its slot is yellow, as in the bag, whatever is in the hand.
    let lit = sf.lit == Some((context, slot as i32));
    let (name, color2): (&str, [u8; 4]) = if lit {
        ("Images/Inventory_Back14", [255; 4])
    } else if !air(&item.item) && item.item.new_and_shiny != 0 && (sf.new_and_shiny_override || crate::slot::new_and_shiny_highlight(context, item.item.type_)) {
        let n = (sf.mouse_text_colour as f32 / 255.0) * 0.2 + 0.8;
        ("Images/Inventory_Back15", multiply_rgba(back, color_f(n, n, n, 1.0)))
    } else {
        match context {
            8..=12 => ("Images/Inventory_Back13", loadout_color(context, f.loadout_index, back, f.time_for_visual_effects, f.loadout_change_time, f.flashy)),
            16..=20 => ("Images/Inventory_Back3", back),
            33 => ("Images/Inventory_Back12", back),
            _ => unreachable!("not an equipment context: {context}"),
        }
    };
    let value = assets.get(name);
    let s = scale;
    let bg = color_mul(color2, if lit { 1.0 } else { dim });
    batch.draw(value.id, value.size, None, Dst::Pos(position), bg, 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
    // The highlight (ItemSlot.cs 2360-2380): the slot colour (`TryGetSlotColor` on Inventory_Back13, else the fixed colour of the
    // background), with the background's alpha, doubled, drawn as Inventory_Back22 at the slot.
    if highlight && !lit {
        let a = bg[3];
        let c4 = if name == "Images/Inventory_Back3" {
            [50, 106, 46, a]
        } else if name == "Images/Inventory_Back12" {
            [45, 85, 105, a]
        } else {
            let lc = slot_color(context, f.loadout_index);
            [lc[0], lc[1], lc[2], a]
        };
        let hl = assets.get("Images/Inventory_Back22");
        batch.draw(hl.id, hl.size, None, Dst::Pos(position), color_mul(c4, 2.0), 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
    }

    let vector = [value.size[0] as f32 * s, value.size[1] as f32 * s];
    // The empty-slot icon (ItemSlot.cs 2474-2482): Extra 54 is a 3 by 7 sheet of 34 by 34 frames, drawn 2 pixels smaller, at 0.35.
    if air(&item.item) && num15 != -1 {
        let sheet = assets.get("Images/Extra_54");
        let (fw, fh) = (sheet.size[0] as i32 / 3, sheet.size[1] as i32 / 7);
        let rect = [(num15 % 3) * fw, (num15 / 3) * fh, fw - 2, fh - 2];
        let centre = [position[0] + value.size[0] as f32 * s / 2.0, position[1] + value.size[1] as f32 * s / 2.0];
        let origin = [(fw - 2) as f32 / 2.0, (fh - 2) as f32 / 2.0];
        batch.draw(sheet.id, sheet.size, Some(rect), Dst::Pos(centre), color_mul(WHITE, 0.35 * fade), 0.0, origin, [s, s], 0, 0.0)?;
    }
    if !air(&item.item) {
        let center = [position[0] + vector[0] / 2.0, position[1] + vector[1] / 2.0];
        let scale_out = draw_item_icon(batch, assets, sf, &sd, center, s, WHITE, fade)?;
        // The stack text (ItemSlot.cs 2689-2704), `num22` is -1 here.
        if item.item.stack > 1 {
            let ls = fonts.font(FontId::ItemStack).line_spacing as f32;
            let v4 = [10.0f32, 26.0 + ls];
            let pos = [position[0] + v4[0] * s, position[1] + v4[1] * s];
            let stack = { item.item.stack };
            stack_text(batch, fonts, &stack.to_string(), pos, WHITE, [0.0, ls], [s, s], s, input)?;
        }
        // The expert overlay of the expert-only item in the accessory contexts (ItemSlot.cs 2735-2741).
        if (context == 10 || context == 18) && item.item.expert_only != 0 && !f.expert_mode {
            let cd = assets.get("Images/CoolDown");
            let p5 = [
                position[0] + value.size[0] as f32 * s / 2.0 - cd.size[0] as f32 * s / 2.0,
                position[1] + value.size[1] as f32 * s / 2.0 - cd.size[1] as f32 * s / 2.0,
            ];
            batch.draw(cd.id, cd.size, None, Dst::Pos(p5), color_mul(WHITE, fade), 0.0, [0.0, 0.0], [scale_out, scale_out], 0, 0.0)?;
        }
        // The loadout icons (ItemSlot.cs 2734-2751): the favourite's loadout number, and the shared item's loadout.
        if num18 != -1 {
            let idx = (310 + num18).clamp(310, 312);
            let tex = assets.get(&format!("Images/Extra_{idx}"));
            batch.draw(tex.id, tex.size, Some([0, 0, tex.size[0] as i32, tex.size[1] as i32]), Dst::Pos(position), color_mul(WHITE, 0.7), 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
        }
        if num16 != -1 {
            let idx = (313 + num16).clamp(313, 315);
            let tex = assets.get(&format!("Images/Extra_{idx}"));
            batch.draw(tex.id, tex.size, Some([0, 0, tex.size[0] as i32, tex.size[1] as i32]), Dst::Pos(position), color_mul(WHITE, 0.7 * dim), 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
        }
    }
    Ok(())
}

fn color_f(r: f32, g: f32, b: f32, a: f32) -> [u8; 4] {
    let m = |v: f32| ((v * 255.0) as i32).clamp(0, 255) as u8;
    [m(r), m(g), m(b), m(a)]
}

/// The hover of EquipPage 2's icons (the hide icons of contexts 19 and 20, the super cart of 18; Main.cs 42059-42177): the hover name
/// (`hoverItemName`, a Lang or a GameUI text) and `player.mouseInterface`, as the draw sets them when the cursor is over the icon
/// (its rectangle is the tick's, at (x + 34, y - 2)), with no carried item and no `IgnoreMouseInterface`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EquipHover {
    pub name: Option<HoverName>,
    pub mouse_interface: bool,
}

/// A hover name by its key: `Lang.inter[i]`, or a `Language.GetTextValue` key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoverName {
    Inter(usize),
    GameUi(&'static str),
}

/// The EquipPage 2 icons' hover (Main.cs 42105-42180): the hide icons of misc slots 0 and 1 (`num26` 1 when the toggle is shown,
/// 2 when hidden: `Lang.inter[58 + num26]`) and the super cart (`GameUI.SuperCartDisabled` for 1, `SuperCartEnabled` for 2). The
/// clicks that toggle the icons are 8d2: the name is computed from the state before a click. Slot hovers (MouseHover, `Handle`)
/// are not here (named gap, 8d1c part 2).
pub fn misc_icon_hover(f: &EquipFrame, assets: &Assets, lay: EquipLayout) -> EquipHover {
    let mut out = EquipHover::default();
    if f.carried.is_some() || f.ignore_mouse_interface {
        return out;
    }
    let num20 = 174 + lay.map_push;
    let num23 = lay.screen_width - 92;
    let tick = assets.get("Images/Inventory_Tick_On");
    let inside = |x: i32, y: i32| -> bool {
        let (cx, cy) = (f.cursor[0], f.cursor[1]);
        cx >= x && cx < x + tick.size[0] as i32 && cy >= y && cy < y + tick.size[1] as i32
    };
    for m in 0..5i32 {
        let (x, y) = (num23, num20 + m * 47);
        match m {
            0 | 1 => {
                let hide = f.hide_misc[m as usize];
                if inside(x + 34, y - 2) {
                    out.mouse_interface = true;
                    let num26 = if !hide { 1 } else { 2 };
                    out.name = Some(HoverName::Inter((58 + num26) as usize));
                }
            }
            2 if f.unlocked_super_cart => {
                if inside(x + 34, y - 2) {
                    out.mouse_interface = true;
                    let num26 = if !f.enabled_super_cart { 1 } else { 2 };
                    out.name = Some(HoverName::GameUi(if num26 == 1 { "GameUI.SuperCartDisabled" } else { "GameUI.SuperCartEnabled" }));
                }
            }
            _ => {}
        }
    }
    out
}

/// The hide icon of a slot (`spriteBatch.Draw(tick, point, White * 0.7f)`, Main.cs 42117-42119 and 42314-42319).
/// `ItemSlot.GetDimSlotForMouseItem` and `ShouldHighlightSlotForMouseItem` (ItemSlot.cs 1274-1398) for the equipment contexts 8-12 and
/// 33, with the carried item `f.carried`: returns the fade (1, or 0.5 when the slot would dim) and whether the slot is highlighted.
/// Contexts 16-20 (`ShouldHighlightSlotForMouseItem` 1274-1398 and `GetDimSlotForMouseItem`): the tests read `Main.projHook` (a
/// projectile with `aiStyle` 7), `Main.vanityPet`, `Main.lightPet` and `MountID.Sets.Cart`, which are static content tables (the
/// port's `native_lookups` and `content_sets`, no client value).
pub fn carried_effect(f: &EquipFrame, t: &EquipTables, context: i32, slot: usize) -> Result<(f32, bool), SlotDrawError> {
    let Some(c) = f.carried else {
        return Ok((1.0, false));
    };
    let it = &c.item;
    if air(it) {
        return Ok((1.0, false));
    }
    let (dim, highlight) = match context {
        8..=11 => {
            let fits = unlocked(f, slot) && can_equip_in_armor_slot(&t.armor, it, slot);
            let highlight = (it.vanity != 0) == (slot >= 10) && t.armor[slot].item.type_ != it.type_ && fits;
            (!fits, highlight)
        }
        12 => {
            let usable = unlocked(f, slot);
            (!usable || it.dye == 0, usable && it.dye > 0)
        }
        33 => (it.dye == 0, it.dye > 0),
        16..=20 => carried_mount_or_pet(it, context),
        _ => (false, false),
    };
    Ok((if dim { 0.5 } else { 1.0 }, highlight))
}

/// The highlight and the fade of a carried item in contexts 16-20 (ItemSlot.cs 1274-1398): the highlight test, and the fade is its
/// negation (each `GetDimSlotForMouseItem` case is the complement of its `ShouldHighlightSlotForMouseItem` case).
fn carried_mount_or_pet(it: &ItemRecord, context: i32) -> (bool, bool) {
    use terraria_rs::content_sets::mount::CART;
    use terraria_rs::item::native_lookups::{light_pet, proj_hook, vanity_pet};
    let cart = |m: i32| CART.get(m) != 0;
    let hl = match context {
        // 16: mountType == -1 && Main.projHook[shoot]
        16 => it.mount_type == -1 && proj_hook(it.shoot),
        // 17: mountType != -1 && !Cart
        17 => it.mount_type != -1 && !cart(it.mount_type),
        // 18: mountType != -1 && Cart
        18 => it.mount_type != -1 && cart(it.mount_type),
        // 19: buffType > 0 && vanityPet && !lightPet
        19 => it.buff_type > 0 && vanity_pet(it.buff_type) && !light_pet(it.buff_type),
        // 20: buffType > 0 && lightPet
        _ => it.buff_type > 0 && light_pet(it.buff_type),
    };
    (!hl, hl)
}

fn draw_tick(batch: &mut UiBatch, assets: &Assets, hidden: bool, at: [f32; 2]) -> Result<(), SlotDrawError> {
    let name = if hidden { "Images/Inventory_Tick_Off" } else { "Images/Inventory_Tick_On" };
    let tex = assets.get(name);
    batch.draw(tex.id, tex.size, None, Dst::Pos(at), color_mul(WHITE, 0.7), 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    Ok(())
}

/// The super cart icon (Main.cs 42170-42180): `Images/Extra_255` when enabled, `Images/Extra_256` when disabled, drawn at full alpha.
fn draw_super_cart(batch: &mut UiBatch, assets: &Assets, enabled: bool, at: [f32; 2]) -> Result<(), SlotDrawError> {
    let name = if enabled { "Images/Extra_255" } else { "Images/Extra_256" };
    let tex = assets.get(name);
    batch.draw(tex.id, tex.size, None, Dst::Pos(at), WHITE, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    Ok(())
}

/// One equipment slot as the pages place it: its context, its index and its top-left corner (`ItemSlot.Draw`'s position).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EquipSlotPos {
    pub context: i32,
    pub slot: usize,
    pub position: [i32; 2],
}

/// The slots of EquipPage 0 in draw order (Main.cs 42257-42411, the same loops as [`equip_page0`]): the armour (contexts 8 and 10), the
/// accessories and vanity (9 and 11) and the dyes (12), with their positions.
pub fn equip_page0_slots(f: &EquipFrame, t: &EquipTables, lay: EquipLayout) -> Vec<EquipSlotPos> {
    let s = lay.scale;
    let num20 = 174 + lay.map_push;
    let flag4 = demon_heart_shown(f, t);
    let flag5 = master_mode_shown(f, t);
    let num35 = 4;
    let mut out = Vec::new();
    let mut n: i32 = -1;
    for num40 in 0..10usize {
        if (num40 == 8 && !flag4) || (num40 == 9 && !flag5) {
            continue;
        }
        n += 1;
        let x = lay.screen_width - 64 - 28;
        let mut y = (num20 as f32 + (n * 56) as f32 * s) as i32;
        let mut context = 8;
        if num40 > 2 {
            y += num35;
            context = 10;
        }
        out.push(EquipSlotPos { context, slot: num40, position: [x, y] });
    }
    n = -1;
    for num46 in 10..20usize {
        if (num46 != 18 || flag4) && (num46 != 19 || flag5) {
            n += 1;
            let x = lay.screen_width - 64 - 28 - 47;
            let mut y = (num20 as f32 + (n * 56) as f32 * s) as i32;
            if num46 > 12 {
                y += num35;
            }
            out.push(EquipSlotPos { context: if num46 > 12 { 11 } else { 9 }, slot: num46, position: [x, y] });
        }
    }
    n = -1;
    for num49 in 0..10usize {
        if (num49 != 8 || flag4) && (num49 != 9 || flag5) {
            n += 1;
            let x = lay.screen_width - 64 - 28 - 47 - 47;
            let mut y = (num20 as f32 + (n * 56) as f32 * s) as i32;
            if num49 > 2 {
                y += num35;
            }
            out.push(EquipSlotPos { context: 12, slot: num49, position: [x, y] });
        }
    }
    out
}

/// The slots of EquipPage 2 in draw order (Main.cs 42059-42177, the loops of [`equip_page2`]): the misc equips (contexts 19, 20, 18, 17,
/// 16) and the misc dyes (33).
pub fn equip_page2_slots(lay: EquipLayout) -> Vec<EquipSlotPos> {
    let num20 = 174 + lay.map_push;
    let num23 = lay.screen_width - 92;
    let mut out = Vec::new();
    for l in 0..2i32 {
        let x = num23 + l * -47;
        for m in 0..5usize {
            let context = match (l, m) {
                (0, 0) => 19,
                (0, 1) => 20,
                (0, 2) => 18,
                (0, 3) => 17,
                (0, 4) => 16,
                _ => 33,
            };
            out.push(EquipSlotPos { context, slot: m, position: [x, num20 + m as i32 * 47] });
        }
    }
    out
}

/// The item in an equipment slot (the table row `ItemSlot.Draw` reads), by its context and index.
pub fn equip_slot_item(t: &EquipTables, context: i32, slot: usize) -> InvItem {
    row_of(t, context, slot)
}

/// EquipPage 0 (Main.cs 42257-42411): the armour loop (slots 0-9, contexts 8 and 10, with the accessory hide icons of slots 3-9),
/// the accessory and vanity loop (slots 10-19, contexts 9 and 11), the dye loop (slots 0-9, context 12). Each slot's background
/// colour is `Main.inventoryBack` when its slot is unlocked, else (80, 80, 80, 80). The loadout buttons, the defense counter and
/// the achievement advisor are not drawn here (named in the module comment).
pub fn equip_page0(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &EquipFrame, t: &EquipTables, lay: EquipLayout, input: &TextInput) -> Result<(), SlotDrawError> {
    let s = lay.scale;
    let num20 = 174 + lay.map_push;
    let back = f.slot.inventory_back;
    let locked = [80u8, 80, 80, 80];
    let flag4 = demon_heart_shown(f, t);
    let flag5 = master_mode_shown(f, t);
    let num35 = 4;
    let at = |f2: &EquipFrame, context: i32, slot: usize, x: i32, y: i32, batch: &mut UiBatch| -> Result<(), SlotDrawError> {
        draw_equip_slot(batch, assets, fonts, f2, t, context, slot, [x as f32, y as f32], s, input)
    };
    // The armour loop.
    let mut num39: i32 = -1;
    for num40 in 0..10usize {
        if (num40 == 8 && !flag4) || (num40 == 9 && !flag5) {
            continue;
        }
        num39 += 1;
        let flag6 = unlocked(f, num40);
        let num41 = lay.screen_width - 64 - 28;
        let mut num42 = (num20 as f32 + (num39 * 56) as f32 * s) as i32;
        let num43 = lay.screen_width - 58;
        let mut num44 = ((num20 - 2) as f32 + (num39 * 56) as f32 * s) as i32;
        let mut context2 = 8;
        if num40 > 2 {
            num42 += num35;
            num44 += num35;
            context2 = 10;
        }
        let mut f2 = *f;
        f2.slot.inventory_back = if flag6 { back } else { locked };
        at(&f2, context2, num40, num41, num42, batch)?;
        if num40 > 2 && f.carried.is_none() {
            draw_tick(batch, assets, f.hide_visible_accessory[num40], [num43 as f32, num44 as f32])?;
        }
    }
    // The accessory and vanity loop.
    num39 = -1;
    for num46 in 10..20usize {
        if (num46 != 18 || flag4) && (num46 != 19 || flag5) {
            num39 += 1;
            let flag7 = unlocked(f, num46);
            let num47 = lay.screen_width - 64 - 28 - 47;
            let mut num48 = (num20 as f32 + (num39 * 56) as f32 * s) as i32;
            if num46 > 12 {
                num48 += num35;
            }
            let context3 = if num46 > 12 { 11 } else { 9 };
            let mut f2 = *f;
            f2.slot.inventory_back = if flag7 { back } else { locked };
            at(&f2, context3, num46, num47, num48, batch)?;
        }
    }
    // The dye loop.
    num39 = -1;
    for num49 in 0..10usize {
        if (num49 != 8 || flag4) && (num49 != 9 || flag5) {
            num39 += 1;
            let flag8 = unlocked(f, num49);
            let num50 = lay.screen_width - 64 - 28 - 47 - 47;
            let mut num51 = (num20 as f32 + (num39 * 56) as f32 * s) as i32;
            if num49 > 2 {
                num51 += num35;
            }
            let mut f2 = *f;
            f2.slot.inventory_back = if flag8 { back } else { locked };
            at(&f2, 12, num49, num50, num51, batch)?;
        }
    }
    Ok(())
}

/// EquipPage 2 (Main.cs 42059-42177): the misc equips (contexts 19, 20, 18, 17, 16 for slots 0-4, with the hide icons of slots 0 and 1)
/// and the misc dyes (context 33, no hide icon), and the super cart icon (Main.cs 42118-42180, context 18, when the cart is unlocked:
/// `Extra` 255 when enabled, 256 when disabled, at full alpha, at the tick's position). The buff icons are not drawn here (named in
/// the module comment). The cart's hover texture (256 under the cursor) waits for the cursor input (8d1c).
pub fn equip_page2(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &EquipFrame, t: &EquipTables, lay: EquipLayout, input: &TextInput) -> Result<(), SlotDrawError> {
    let num20 = 174 + lay.map_push;
    let num23 = lay.screen_width - 92;
    for l in 0..2i32 {
        let x = num23 + l * -47;
        for m in 0..5usize {
            let (context, num25): (i32, i32) = match (l, m) {
                (0, 0) => (19, 0),
                (0, 1) => (20, 1),
                (0, 2) => (18, -1),
                (0, 3) => (17, -1),
                (0, 4) => (16, -1),
                _ => (33, -1),
            };
            let y = num20 + m as i32 * 47;
            draw_equip_slot(batch, assets, fonts, f, t, context, m, [x as f32, y as f32], lay.scale, input)?;
            if num25 != -1 && f.carried.is_none() {
                draw_tick(batch, assets, f.hide_misc[num25 as usize], [(x + 34) as f32, (y - 2) as f32])?;
            }
            if context == 18 && f.unlocked_super_cart && f.carried.is_none() {
                draw_super_cart(batch, assets, f.enabled_super_cart, [(x + 34) as f32, (y - 2) as f32])?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod slot_list_tests {
    use super::*;

    /// Page 2 (Main.cs 42059-42177): the first column sits at `screen_width - 92`, rows 47 apart from `174`; context order 19, 20, 18, 17, 16.
    #[test]
    fn page2_slots_follow_the_vanilla_columns() {
        let v = equip_page2_slots(EquipLayout::new(1920));
        assert_eq!(v.len(), 10);
        assert_eq!(v[0], EquipSlotPos { context: 19, slot: 0, position: [1828, 174] });
        assert_eq!(v[4], EquipSlotPos { context: 16, slot: 4, position: [1828, 174 + 4 * 47] });
        assert_eq!(v[5], EquipSlotPos { context: 33, slot: 0, position: [1781, 174] });
    }
}
