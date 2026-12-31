//! `Main.DrawInterface_32_GamepadRadialHotbars` (Main.cs 46465, layer "Vanilla: Radial Hotbars"): `ItemSlot.DrawRadialCircular`
//! and `ItemSlot.DrawRadialQuicks` (ItemSlot.cs 3828-3936), as draw records (plan 70, `## 8i follow-up status`). The radials open
//! only from the gamepad triggers (`PlayerInput.UsingGamepad` and `Triggers.Current.RadialHotbar` / `RadialQuickbar`): with no
//! gamepad the opacity decays to 0 and nothing is drawn. Gamepad input itself is step 9 (decision 127): the two trigger flags are
//! caller inputs.
//!
//! Caller inputs: [`RadialInput`] (screen, flags, `mouseTextColor`, both `Player.SelectionRadial`s, the inventory items the
//! circular radial shows, the quick heal and mana items). Client-kept state: [`RadialState`] (`CircularRadialOpacity` and
//! `QuicksRadialOpacity`). Out events: none.

use terraria_rs::item_record::ItemRecord;

use crate::draw::color_mul;
use crate::layer_draws::{LayerDraw, FX_NONE};
use crate::slot::SlotDraw;

/// `Player.SelectionRadial`: `RadialCount`, `Bindings` and `SelectedBinding`.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionRadial {
    pub radial_count: i32,
    pub bindings: Vec<i32>,
    pub selected_binding: i32,
}

/// One item with its `Item.color` (the dye tint the slot draw reads).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadialItem {
    pub item: ItemRecord,
    pub color: [u8; 4],
}

/// `ItemSlot.CircularRadialOpacity` and `ItemSlot.QuicksRadialOpacity` (static floats, kept between frames).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RadialState {
    pub circular_opacity: f32,
    pub quicks_opacity: f32,
}

pub struct RadialInput<'a> {
    /// `Main.screenWidth`, `Main.screenHeight`.
    pub screen: [i32; 2],
    /// `PlayerInput.UsingGamepad`.
    pub using_gamepad: bool,
    /// `PlayerInput.Triggers.Current.RadialHotbar` and `.RadialQuickbar`.
    pub radial_hotbar_trigger: bool,
    pub radial_quickbar_trigger: bool,
    /// `Main.mouseTextColor`.
    pub mouse_text_color: u8,
    /// `LocalPlayer.CircularRadial` and `LocalPlayer.inventory` (indexed by binding).
    pub circular: &'a SelectionRadial,
    pub inventory: &'a [RadialItem],
    /// `player.QuicksRadial`.
    pub quicks: &'a SelectionRadial,
    /// `QuickHeal_GetItemToUse()` and `QuickMana_GetItemToUse()`; `None` is vanilla's null (the fallback items 28 and 110).
    pub quick_heal: Option<RadialItem>,
    pub quick_mana: Option<RadialItem>,
}

const TWO_PI: f32 = std::f32::consts::PI * 2.0;
const NEG_HALF_PI: f32 = -std::f32::consts::PI / 2.0;

/// A fallback item of `new Item().SetDefaults(type)`: the fields the context-14 draw reads are `type`, `stack` (1), `alpha` (0)
/// and the tint (none). The rest of `SetDefaults` is not run (not read by this draw).
pub fn fallback_item(type_: i32) -> RadialItem {
    let mut item = ItemRecord::new_item();
    item.type_ = type_;
    item.stack = 1;
    item.glow_mask = -1;
    RadialItem { item, color: [0, 0, 0, 0] }
}

/// `Utils.RotatedBy(new Vector2(r, 0), radians)`.
fn rotated(r: f32, radians: f32) -> [f32; 2] {
    let c = (radians as f64).cos() as f32;
    let s = (radians as f64).sin() as f32;
    [r * c - 0.0 * s, r * s + 0.0 * c]
}

fn clamp01(v: f32) -> f32 {
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

fn opacity_step(op: f32, held: bool) -> f32 {
    clamp01(op + if held { 0.25 } else { -0.15 })
}

fn slot_draw(it: &RadialItem, slot: i32, position: [f32; 2], scale: f32) -> LayerDraw {
    LayerDraw::Slot {
        draw: SlotDraw {
            link_point_id: -1,
            item: it.item,
            color: it.color,
            context: 14,
            slot,
            position,
            light: [255, 255, 255, 255],
            scale,
            count: -1,
            animated: crate::slot::item_animated(it.item.type_),
            pulse: 0,
            glow: Default::default(),
        },
    }
}

fn half(size: [u32; 2]) -> [f32; 2] {
    [size[0] as f32 / 2.0, size[1] as f32 / 2.0]
}

/// `DrawInterface_32_GamepadRadialHotbars`: the circular radial, then the quick radial. `tex_size` gives a texture's size by
/// asset path (`HotbarRadial_1`, `HotbarRadial_2`).
pub fn radial_hotbars(state: &mut RadialState, i: &RadialInput, tex_size: &dyn Fn(&str) -> [u32; 2]) -> Vec<LayerDraw> {
    let position = [i.screen[0] as f32 / 2.0, i.screen[1] as f32 / 2.0];
    let mut out = Vec::new();
    draw_circular(state, i, position, tex_size, &mut out);
    draw_quicks(state, i, position, tex_size, &mut out);
    out
}

fn draw_circular(state: &mut RadialState, i: &RadialInput, position: [f32; 2], tex_size: &dyn Fn(&str) -> [u32; 2], out: &mut Vec<LayerDraw>) {
    state.circular_opacity = opacity_step(state.circular_opacity, i.using_gamepad && i.radial_hotbar_trigger);
    if state.circular_opacity == 0.0 {
        return;
    }
    let name = "Images/UI/HotbarRadial_1";
    let size = tex_size(name);
    let num = state.circular_opacity * 0.9;
    let num2 = state.circular_opacity * 1.0;
    let num3 = i.mouse_text_color as f32 / 255.0;
    let mut num4 = 1.0 - (1.0 - num3) * (1.0 - num3);
    num4 *= 0.785;
    let color = color_mul(color_mul([255, 255, 255, 255], num4), num);
    let r = i.circular;
    let num5 = TWO_PI / r.radial_count as f32;
    let num6 = NEG_HALF_PI;
    for k in 0..r.radial_count {
        let num7 = r.bindings[k as usize];
        let v = rotated(150.0, num6 + num5 * k as f32);
        let v = [v[0] * num2, v[1] * num2];
        let mut num8 = 0.85f32;
        if r.selected_binding == k {
            num8 = 1.7;
        }
        out.push(LayerDraw::Sprite {
            tex: name.to_string(),
            src: None,
            pos: [position[0] + v[0], position[1] + v[1]],
            color: color_mul(color, num8),
            rotation: 0.0,
            origin: half(size),
            scale: [num2 * num8, num2 * num8],
            effects: FX_NONE,
        });
        if num7 != -1 {
            let s = num2 * num8;
            let off = -26.0 * num2 * num8;
            let at = [position[0] + v[0] + off, position[1] + v[1] + off];
            out.push(slot_draw(&i.inventory[num7 as usize], num7, at, s));
        }
    }
}

fn draw_quicks(state: &mut RadialState, i: &RadialInput, position: [f32; 2], tex_size: &dyn Fn(&str) -> [u32; 2], out: &mut Vec<LayerDraw>) {
    state.quicks_opacity = opacity_step(state.quicks_opacity, i.using_gamepad && i.radial_quickbar_trigger);
    if state.quicks_opacity == 0.0 {
        return;
    }
    let ring = "Images/UI/HotbarRadial_2";
    let icon = "Images/UI/UI_quickicon1";
    let ring_size = tex_size(ring);
    let num = state.quicks_opacity * 0.9;
    let num2 = state.quicks_opacity * 1.0;
    let num3 = i.mouse_text_color as f32 / 255.0;
    let mut num4 = 1.0 - (1.0 - num3) * (1.0 - num3);
    num4 *= 0.785;
    let color = color_mul(color_mul([255, 255, 255, 255], num4), num);
    let r = i.quicks;
    let num5 = TWO_PI / r.radial_count as f32;
    let num6 = NEG_HALF_PI;
    let item_heal = i.quick_heal.unwrap_or_else(|| fallback_item(28));
    let item_mana = i.quick_mana.unwrap_or_else(|| fallback_item(110));
    let item3 = fallback_item(292);
    let item4 = fallback_item(2428);
    for k in 0..r.radial_count {
        let inv = match k {
            1 => item_heal,
            2 => item3,
            3 => item_mana,
            _ => item4,
        };
        let v = rotated(120.0, num6 + num5 * k as f32);
        let v = [v[0] * num2, v[1] * num2];
        let mut num7 = 0.85f32;
        if r.selected_binding == k {
            num7 = 1.7;
        }
        out.push(LayerDraw::Sprite {
            tex: ring.to_string(),
            src: None,
            pos: [position[0] + v[0], position[1] + v[1]],
            color: color_mul(color, num7),
            rotation: 0.0,
            origin: half(ring_size),
            scale: [num2 * num7 * 1.3, num2 * num7 * 1.3],
            effects: FX_NONE,
        });
        let off = -26.0 * num2 * num7;
        out.push(slot_draw(&inv, 0, [position[0] + v[0] + off, position[1] + v[1] + off], num2 * num7));
        // `new Vector2(34f, 20f) * 0.85f * num2 * num7`.
        let o = [34.0f32 * 0.85 * num2 * num7, 20.0f32 * 0.85 * num2 * num7];
        out.push(LayerDraw::Sprite {
            tex: icon.to_string(),
            src: None,
            pos: [position[0] + v[0] + o[0], position[1] + v[1] + o[1]],
            color: color_mul(color, num7),
            rotation: 0.0,
            // Vanilla passes `value.Size() / 2f`, the ring texture's, not the icon's.
            origin: half(ring_size),
            scale: [num2 * num7 * 1.3, num2 * num7 * 1.3],
            effects: FX_NONE,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes(n: &str) -> [u32; 2] {
        if n.ends_with("_2") { [100, 100] } else { [60, 60] }
    }

    fn radial(count: i32, sel: i32) -> SelectionRadial {
        SelectionRadial { radial_count: count, bindings: (0..count).map(|k| if k == 2 { -1 } else { k }).collect(), selected_binding: sel }
    }

    fn input<'a>(c: &'a SelectionRadial, q: &'a SelectionRadial, inv: &'a [RadialItem], pad: bool, hot: bool, quick: bool) -> RadialInput<'a> {
        RadialInput { screen: [800, 600], using_gamepad: pad, radial_hotbar_trigger: hot, radial_quickbar_trigger: quick, mouse_text_color: 255, circular: c, inventory: inv, quicks: q, quick_heal: None, quick_mana: None }
    }

    fn inv() -> Vec<RadialItem> {
        (0..10).map(|k| { let mut r = fallback_item(1 + k); r.item.stack = 5; r }).collect()
    }

    #[test]
    fn without_the_gamepad_nothing_is_drawn_and_opacity_stays_zero() {
        let (c, q, inv) = (radial(4, 0), radial(4, 0), inv());
        let mut s = RadialState::default();
        assert!(radial_hotbars(&mut s, &input(&c, &q, &inv, false, true, true), &sizes).is_empty());
        assert_eq!(s, RadialState::default());
    }

    #[test]
    fn the_first_held_frame_draws_at_quarter_opacity() {
        let (c, q, inv) = (radial(4, 1), radial(4, 0), inv());
        let mut s = RadialState::default();
        let d = radial_hotbars(&mut s, &input(&c, &q, &inv, true, true, false), &sizes);
        assert_eq!(s.circular_opacity, 0.25);
        // Four ring sprites and three slots (binding 2 is -1).
        assert_eq!(d.len(), 7);
        assert_eq!(d.iter().filter(|x| matches!(x, LayerDraw::Slot { .. })).count(), 3);
        // The first ring: angle -pi/2, radius 150 * 0.25 above the centre (400, 300).
        if let LayerDraw::Sprite { pos, scale, origin, .. } = &d[0] {
            assert!((pos[0] - 400.0).abs() < 1e-3 && (pos[1] - (300.0 - 37.5)).abs() < 1e-3, "{pos:?}");
            assert_eq!(*scale, [0.25 * 0.85, 0.25 * 0.85]);
            assert_eq!(*origin, [30.0, 30.0]);
        } else {
            panic!()
        }
        // The selected binding (1) is drawn at 1.7.
        let rings: Vec<_> = d.iter().filter_map(|x| if let LayerDraw::Sprite { scale, .. } = x { Some(scale[0]) } else { None }).collect();
        assert_eq!(rings[1], 0.25 * 1.7);
    }

    #[test]
    fn opacity_decays_by_0_15_and_clamps() {
        let (c, q, inv) = (radial(4, 0), radial(4, 0), inv());
        let mut s = RadialState { circular_opacity: 0.2, quicks_opacity: 0.0 };
        assert!(!radial_hotbars(&mut s, &input(&c, &q, &inv, true, false, false), &sizes).is_empty());
        assert!((s.circular_opacity - 0.05).abs() < 1e-6);
        assert!(radial_hotbars(&mut s, &input(&c, &q, &inv, true, false, false), &sizes).is_empty());
        assert_eq!(s.circular_opacity, 0.0);
    }

    #[test]
    fn quicks_draw_ring_slot_icon_per_entry_with_the_fallback_items() {
        let (c, q, inv) = (radial(4, 0), radial(4, 3), inv());
        let mut s = RadialState { circular_opacity: 0.0, quicks_opacity: 1.0 };
        let d = radial_hotbars(&mut s, &input(&c, &q, &inv, true, false, true), &sizes);
        assert_eq!(s.quicks_opacity, 1.0);
        assert_eq!(d.len(), 12);
        let types: Vec<i32> = d.iter().filter_map(|x| if let LayerDraw::Slot { draw } = x { Some(draw.item.type_) } else { None }).collect();
        assert_eq!(types, vec![2428, 28, 292, 110]);
        // The icon's origin is the ring texture's half size (100 / 2), as vanilla passes `value.Size() / 2f`.
        if let LayerDraw::Sprite { origin, tex, .. } = &d[2] {
            assert_eq!(tex, "Images/UI/UI_quickicon1");
            assert_eq!(*origin, [50.0, 50.0]);
        } else {
            panic!()
        }
    }

    #[test]
    fn rotated_by_quarter_turns_lands_on_the_axes() {
        let v = rotated(120.0, NEG_HALF_PI);
        assert!(v[0].abs() < 1e-3 && (v[1] + 120.0).abs() < 1e-3);
    }
}
