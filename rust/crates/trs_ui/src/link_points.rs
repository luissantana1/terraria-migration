//! Plan 71, 9c4c: the `UILinkPointNavigator.SetPosition` producers of the ported draws.
//!
//! Vanilla's draws call `UILinkPointNavigator.SetPosition(id, position)` (pristine `UI/Gamepad/UILinkPointNavigator.cs`
//! 477-480: `Points[ID].Position = Position * Main.UIScale`). The draws here do not touch the navigator (trs_ui must not depend
//! on trs_input): each call is an out value, [`LinkPointOut`], in the draw's output. The caller (trs_client) converts it to the
//! navigator's record with `UiLinkNavigator::set_position(out, id, position, ui_scale)` (trs_input `link_navigator.rs`), which is
//! the multiplication by `UIScale`; `apply_positions` then writes it when vanilla would.
//!
//! Gate: vanilla's producers at these sites are NOT guarded by `PlayerInput.UsingGamepad` or `UILinkPointNavigator.Available`
//! (checked in 9c4c: the `SetPosition` lines sit inside the draw's own gate only, and `ItemSlot.Draw` guards only on the point
//! id being not -1). So each draw records its positions whenever vanilla's draw runs; the caller decides what to apply.

/// One `UILinkPointNavigator.SetPosition(id, position)` call of a draw. `position` is the C# argument, before `* Main.UIScale`
/// (see [`LinkPointOut::stored`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkPointOut {
    pub id: i32,
    pub position: [f32; 2],
}

impl LinkPointOut {
    /// The value vanilla stores in `Points[id].Position` for this call (cs 479): `Position * Main.UIScale`, per component.
    pub fn stored(&self, ui_scale: f32) -> [f32; 2] {
        [self.position[0] * ui_scale, self.position[1] * ui_scale]
    }
}

/// One write to `UILinkPointNavigator.Shortcuts` made by a draw (plan 71, 9c6b). The caller applies it to its navigator
/// state (trs_input `Shortcuts`) in the order the draw returns them; the draw itself does not touch trs_input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutsOut {
    /// `Shortcuts.INGAMEOPTIONS_BUTTONS_LEFT = n` (IngameOptions.cs 197).
    IngameOptionsButtonsLeft(i32),
    /// `Shortcuts.INGAMEOPTIONS_BUTTONS_RIGHT = n` (IngameOptions.cs 370 and 1457).
    IngameOptionsButtonsRight(i32),
    /// `Shortcuts.OPTIONS_BUTTON_SPECIALFEATURE = n` (IngameOptions.cs 448-1375, Main.cs 50351).
    OptionsButtonSpecialFeature(i32),
    /// `Shortcuts.BUFFS_DRAWN = n` (Main.cs 42233, the EquipPage 2 buff block, plan 71 9c4d part F).
    BuffsDrawn(i32),
    /// `Shortcuts.BUFFS_PER_COLUMN = n` (Main.cs 42234, the EquipPage 2 buff block, plan 71 9c4d part F).
    BuffsPerColumn(i32),
}

/// `ItemSlot.Draw`'s producer (ItemSlot.cs 2778-2781): `if (gamepadPointForSlot != -1) SetPosition(gamepadPointForSlot,
/// position + vector * 0.75f)`, with `vector = value.Size() * inventoryScale` (cs 2483; `value` is the slot background texture
/// the draw picked, so the caller passes its size). `point` is `ItemSlot.GetGamepadPointForSlot(inv, context, slot)` (cs
/// 2989-3119, ported in trs_input `item_slot_gamepad.rs`): -1 for a slot with no point, and then nothing is recorded.
pub fn slot_link_point(point: i32, position: [f32; 2], background_size: [f32; 2], inventory_scale: f32) -> Option<LinkPointOut> {
    if point == -1 {
        return None;
    }
    let vector = [background_size[0] * inventory_scale, background_size[1] * inventory_scale];
    Some(LinkPointOut { id: point, position: [position[0] + vector[0] * 0.75, position[1] + vector[1] * 0.75] })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hand derivation for the slot producer (ItemSlot.cs 2483, 2780): background 52 x 52 (`Images/Inventory_Back`, the real
    /// size), `inventoryScale` 0.85, slot at (20, 20): vector = 52 * 0.85 = 44.2, times 0.75 = 33.15, so the point is (53.15,
    /// 53.15). `stored` multiplies by the UI scale: 1.0 gives 53.15; 1.5 gives 79.725; 2.0 gives 106.3. These are the vanilla
    /// values of plan 71 probe pass E3d (`[lp4] case=slot_inventory slot=0`, all contexts of that pass gave the same).
    #[test]
    fn slot_point_is_the_hand_value_at_three_ui_scales() {
        let p = slot_link_point(0, [20.0, 20.0], [52.0, 52.0], 0.85).unwrap();
        assert_eq!(p.id, 0);
        assert!((p.position[0] - 53.15).abs() < 1e-3 && (p.position[1] - 53.15).abs() < 1e-3, "{:?}", p.position);
        for (scale, want) in [(1.0f32, 53.15f32), (1.5, 79.725), (2.0, 106.3)] {
            let s = p.stored(scale);
            assert!((s[0] - want).abs() < 1e-2 && (s[1] - want).abs() < 1e-2, "scale {scale}: {s:?}");
        }
    }

    /// The hotbar-style context of `ItemSlot.Draw` with a different background (InventoryBack15, 40 x 40 at inventoryScale 1):
    /// vector 40, times 0.75 = 30; slot (100, 200) gives (130, 230). Point 100 (armour, page 3).
    #[test]
    fn slot_point_uses_the_given_background_and_position() {
        let p = slot_link_point(100, [100.0, 200.0], [40.0, 40.0], 1.0).unwrap();
        assert_eq!(p, LinkPointOut { id: 100, position: [130.0, 230.0] });
    }

    /// `if (gamepadPointForSlot != -1)` (ItemSlot.cs 2778): no point, no record.
    #[test]
    fn no_point_records_nothing() {
        assert_eq!(slot_link_point(-1, [20.0, 20.0], [56.0, 56.0], 0.85), None);
    }
}
