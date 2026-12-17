//! Stack to chests: the quick-stack button of `Main.DrawInventory` (Main.cs 42730-42766, layer after the chest panel). It sits at
//! (498, 244) in the inventory, drawn only when `player.chest == -1 && npcShop == 0`. The texture is `Images/UI/ChestStack_N`, where
//! N = (hovered ? 1 : 0) + 2 * the stack mode (`Player.Settings.StackToChestsPreferredMode`: 0 quick stack, 1 smart stack).
//!
//! Click (left, with `mouseLeftRelease`): vanilla calls `player.QuickStackAllChests()` and plays sound 12. Here the click is an out
//! value (`quick_stack_all_chests`): the host performs it, nothing is performed in this draw. Right click (with `mouseRightRelease`):
//! `Player.Settings.CycleQuickStackMode()` (the mode in [`StackToChestsState::mode`] changes in the same frame, as vanilla reads it
//! for the texture and the tooltip), sound 10, and `Main.SaveSettings()` (out values `cycled_mode` and `save_settings`).
//!
//! Hover: the hit test is inclusive on both edges, with the size of `ChestStack_0`, and it is off while `PlayerInput.IgnoreMouseInterface`
//! or a pending inventory action is set. The hover flag (`allChestStackHover`, client-kept) plays sound 12 when it turns on.
//!
//! Link point 301 (Main.cs 42733-42734): `(498 + w * 0.75, 244 + h * 0.75)` with `ChestStack_0`'s size, in the draw's gate, recorded
//! whether or not the button is hovered.
//!
//! Gaps: the English tooltip text has the `{InputTrigger_InteractWithTile}` placeholder; the caller fills it (out value is the key).
//! The tests use the real `ChestStack_N` size (32 x 30, read from the game's content; plan 71 probe pass E3d).

use trs_render::ui::{Dst, UiBatch, UiError};

use crate::draw::Assets;
use crate::link_points::LinkPointOut;

/// The button's corner (Main.cs 42735-42736: `num81 = 498`, `num82 = 244`).
pub const STACK_TO_CHESTS_POS: [i32; 2] = [498, 244];

/// `Player.Settings.StackToNearbyChestsMode` (Player.cs 335-339): the numeric values are the texture offsets (`num80 += mode * 2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StackMode {
    #[default]
    QuickStackToNearbyChests = 0,
    SmartStackToNearbyChests = 1,
}

/// The client-kept state: `allChestStackHover` (the tick flag) and the stack mode (a static setting that this draw cycles; the host
/// loads it from the settings and saves it after `cycled_mode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StackToChestsState {
    /// `allChestStackHover` (`DoStatefulTickSound`).
    pub mouse_over: bool,
    /// `Player.Settings.StackToChestsPreferredMode`.
    pub mode: StackMode,
}

/// The inputs of the button that are not the client's draw state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackToChestsInput {
    /// `Main.mouseX`, `Main.mouseY` (screen pixels).
    pub mouse: [i32; 2],
    /// `Main.mouseLeft`, `Main.mouseLeftRelease`.
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `Main.mouseRight`, `Main.mouseRightRelease`.
    pub mouse_right: bool,
    pub mouse_right_release: bool,
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `LocalPlayerHasPendingInventoryActions()`.
    pub pending_actions: bool,
    /// `mouseText` (a tooltip already set earlier in the layer): the tooltip is not shown then.
    pub mouse_text: bool,
    /// `player[myPlayer].chest` (the draw gate needs -1).
    pub chest: i32,
    /// `npcShop` (the draw gate needs 0).
    pub npc_shop: i32,
}

/// The out values of the button (the host performs them, in this order where vanilla has an order).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StackToChestsOut {
    /// The gate passed (the button was drawn and its link point recorded).
    pub drawn: bool,
    /// `player[myPlayer].mouseInterface = true` (the pointer is on the button).
    pub mouse_interface: bool,
    /// `player[myPlayer].QuickStackAllChests()`: the host performs it (not performed here).
    pub quick_stack_all_chests: bool,
    /// `mouseLeftRelease = false` (the click is used up).
    pub clear_mouse_left_release: bool,
    /// `mouseRightRelease = false` (the right click is used up).
    pub clear_mouse_right_release: bool,
    /// `Player.Settings.CycleQuickStackMode()` ran (the state's `mode` is already the new one).
    pub cycled_mode: bool,
    /// `Main.SaveSettings()` (after the cycle).
    pub save_settings: bool,
    /// The sounds to play, in vanilla's order: 12 for the click, 10 for the cycle, 12 for the hover tick.
    pub sounds: Vec<u32>,
    /// The tooltip's language key (`GameUI.QuickStackToNearby` or `GameUI.SmartStackToNearby`), set when the tooltip is shown.
    pub hover_key: Option<&'static str>,
    /// `UILinkPointNavigator.SetPosition(301, ...)` (the same gate as the draw).
    pub link_point: Option<LinkPointOut>,
}

/// The texture names by frame index (`TextureAssets.ChestStack`, AssetInitializer.cs 544-546).
pub const CHEST_STACK_TEXTURES: [&str; 4] = ["Images/UI/ChestStack_0", "Images/UI/ChestStack_1", "Images/UI/ChestStack_2", "Images/UI/ChestStack_3"];

/// `DrawInventory`'s quick-stack button: the gate, the link point, the clicks and the hover, then the draw (Main.cs 42730-42766).
pub fn stack_to_chests(
    batch: &mut UiBatch,
    assets: &Assets,
    state: &mut StackToChestsState,
    input: &StackToChestsInput,
) -> Result<StackToChestsOut, UiError> {
    let mut out = StackToChestsOut::default();
    if !(input.chest == -1 && input.npc_shop == 0) {
        return Ok(out);
    }
    out.drawn = true;
    let [x, y] = STACK_TO_CHESTS_POS;
    let size0 = assets.get(CHEST_STACK_TEXTURES[0]).size;
    let (w, h) = (size0[0] as i32, size0[1] as i32);
    // Main.cs 42734: `(498 + w * 0.75f, 244 + h * 0.75f)` in float.
    out.link_point = Some(LinkPointOut {
        id: 301,
        position: [x as f32 + w as f32 * 0.75, y as f32 + h as f32 * 0.75],
    });

    let [mx, my] = input.mouse;
    let hit = mx >= x && mx <= x + w && my >= y && my <= y + h && !input.ignore_mouse_interface && !input.pending_actions;
    let mut frame = 0usize;
    let mut hovered = false;
    if hit {
        frame = 1;
        if input.mouse_left && input.mouse_left_release {
            out.clear_mouse_left_release = true;
            out.quick_stack_all_chests = true;
            out.sounds.push(12);
        }
        if input.mouse_right && input.mouse_right_release {
            out.clear_mouse_right_release = true;
            state.mode = match state.mode {
                StackMode::QuickStackToNearbyChests => StackMode::SmartStackToNearbyChests,
                StackMode::SmartStackToNearbyChests => StackMode::QuickStackToNearbyChests,
            };
            out.cycled_mode = true;
            out.sounds.push(10);
            out.save_settings = true;
        }
        hovered = true;
        out.mouse_interface = true;
        if !input.mouse_text {
            out.hover_key = Some(match state.mode {
                StackMode::QuickStackToNearbyChests => "GameUI.QuickStackToNearby",
                StackMode::SmartStackToNearbyChests => "GameUI.SmartStackToNearby",
            });
        }
    }
    // `DoStatefulTickSound(ref allChestStackHover, state2)`: sound 12 when the flag turns on.
    if state.mouse_over != hovered {
        state.mouse_over = hovered;
        if hovered {
            out.sounds.push(12);
        }
    }
    // `num80 += (int)mode * 2`, after the cycle.
    frame += state.mode as usize * 2;
    let tex = assets.get(CHEST_STACK_TEXTURES[frame]);
    batch.draw(tex.id, tex.size, None, Dst::Pos([x as f32, y as f32]), [255, 255, 255, 255], 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::ui::UiCall;
    use trs_render::{Blend, SpriteSampler, TextureId};

    /// Fixture size of every `ChestStack_N` (the real size is not in this checkout).
    /// The real chest stack texture size (`Images/UI/ChestStack_0..3`, 32 x 30; Main.cs 42848-42849 read it for the link point).
    const FIXTURE_W: u32 = 32;
    const FIXTURE_H: u32 = 30;

    fn setup() -> (UiBatch, Assets) {
        let mut assets = Assets::new();
        for name in CHEST_STACK_TEXTURES {
            assets.add(name, FIXTURE_W, FIXTURE_H);
        }
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        (batch, assets)
    }

    fn open(mouse: [i32; 2]) -> StackToChestsInput {
        StackToChestsInput {
            mouse,
            mouse_left: false,
            mouse_left_release: false,
            mouse_right: false,
            mouse_right_release: false,
            ignore_mouse_interface: false,
            pending_actions: false,
            mouse_text: false,
            chest: -1,
            npc_shop: 0,
        }
    }

    fn texture_id(batch: &UiBatch, i: usize) -> TextureId {
        match &batch.calls()[i] {
            UiCall::Texture { texture, .. } => *texture,
            other => panic!("expected a texture call, got {other:?}"),
        }
    }

    #[test]
    fn the_link_point_is_the_hand_value_at_three_ui_scales() {
        // 498 + 32 * 0.75 = 522; 244 + 30 * 0.75 = 266.5 (the real 32 x 30 texture; E3d probe: the vanilla values).
        let (mut batch, assets) = setup();
        let mut st = StackToChestsState::default();
        let out = stack_to_chests(&mut batch, &assets, &mut st, &open([0, 0])).unwrap();
        let p = out.link_point.expect("301 is recorded in the gate");
        assert_eq!(p.id, 301);
        assert_eq!(p.position, [522.0, 266.5]);
        for (ui, want) in [(1.0_f32, [522.0, 266.5]), (1.5, [783.0, 399.75]), (2.0, [1044.0, 533.0])] {
            assert_eq!(p.stored(ui), want, "ui {ui}");
        }
    }

    #[test]
    fn the_hit_test_is_inclusive_on_both_edges() {
        let (mut batch, assets) = setup();
        let mut st = StackToChestsState::default();
        // The box is 498..=530 by 244..=274 (the real 32 x 30 texture; vanilla tests `<= num81 + num83`).
        let out = stack_to_chests(&mut batch, &assets, &mut st, &open([530, 274])).unwrap();
        assert!(out.mouse_interface);
        let mut st = StackToChestsState::default();
        let out = stack_to_chests(&mut batch, &assets, &mut st, &open([531, 274])).unwrap();
        assert!(!out.mouse_interface);
        let mut st = StackToChestsState::default();
        let out = stack_to_chests(&mut batch, &assets, &mut st, &open([498, 244])).unwrap();
        assert!(out.mouse_interface);
    }

    #[test]
    fn the_idle_draw_is_the_quick_stack_frame_with_no_sound() {
        let (mut batch, assets) = setup();
        let mut st = StackToChestsState::default();
        let out = stack_to_chests(&mut batch, &assets, &mut st, &open([0, 0])).unwrap();
        assert!(out.drawn && out.sounds.is_empty() && !out.mouse_interface && out.hover_key.is_none());
        assert_eq!(texture_id(&batch, 0), assets.get(CHEST_STACK_TEXTURES[0]).id);
    }

    #[test]
    fn a_click_quick_stacks_once_uses_the_click_and_plays_two_sounds() {
        let (mut batch, assets) = setup();
        let mut st = StackToChestsState::default();
        let mut inp = open([510, 260]);
        inp.mouse_left = true;
        inp.mouse_left_release = true;
        let out = stack_to_chests(&mut batch, &assets, &mut st, &inp).unwrap();
        assert!(out.quick_stack_all_chests && out.clear_mouse_left_release);
        // The click sound 12, then the hover tick 12 (the flag turns on in the same frame).
        assert_eq!(out.sounds, vec![12, 12]);
        assert!(!out.cycled_mode && !out.save_settings);
        assert_eq!(out.hover_key, Some("GameUI.QuickStackToNearby"));
        assert_eq!(texture_id(&batch, 0), assets.get(CHEST_STACK_TEXTURES[1]).id);
    }

    #[test]
    fn a_right_click_cycles_the_mode_saves_and_the_frame_and_tooltip_show_the_new_mode() {
        let (mut batch, assets) = setup();
        let mut st = StackToChestsState::default();
        let mut inp = open([510, 260]);
        inp.mouse_right = true;
        inp.mouse_right_release = true;
        let out = stack_to_chests(&mut batch, &assets, &mut st, &inp).unwrap();
        assert_eq!(st.mode, StackMode::SmartStackToNearbyChests);
        assert!(out.cycled_mode && out.save_settings && out.clear_mouse_right_release);
        assert!(!out.quick_stack_all_chests);
        assert_eq!(out.sounds, vec![10, 12]);
        assert_eq!(out.hover_key, Some("GameUI.SmartStackToNearby"));
        // Hovered (1) + smart (2) = frame 3.
        assert_eq!(texture_id(&batch, 0), assets.get(CHEST_STACK_TEXTURES[3]).id);
    }

    #[test]
    fn the_tick_sound_plays_once_when_the_hover_starts_and_the_tooltip_yields_to_an_earlier_one() {
        let (mut batch, assets) = setup();
        let mut st = StackToChestsState::default();
        let inside = open([500, 250]);
        let first = stack_to_chests(&mut batch, &assets, &mut st, &inside).unwrap();
        assert_eq!(first.sounds, vec![12]);
        let again = stack_to_chests(&mut batch, &assets, &mut st, &inside).unwrap();
        assert!(again.sounds.is_empty());
        let mut busy = open([500, 250]);
        busy.mouse_text = true;
        let mut st2 = StackToChestsState::default();
        let out = stack_to_chests(&mut batch, &assets, &mut st2, &busy).unwrap();
        assert!(out.mouse_interface && out.hover_key.is_none());
    }

    #[test]
    fn the_gates_turn_the_button_and_the_hit_test_off() {
        let (mut batch, assets) = setup();
        let mut st = StackToChestsState::default();
        let mut chest_open = open([510, 260]);
        chest_open.chest = 3;
        let out = stack_to_chests(&mut batch, &assets, &mut st, &chest_open).unwrap();
        assert!(!out.drawn && out.link_point.is_none() && batch.calls().is_empty());
        let shop = StackToChestsInput { npc_shop: 17, ..open([510, 260]) };
        assert!(!stack_to_chests(&mut batch, &assets, &mut st, &shop).unwrap().drawn);
        let mut ignored = open([510, 260]);
        ignored.ignore_mouse_interface = true;
        ignored.mouse_left = true;
        ignored.mouse_left_release = true;
        let out = stack_to_chests(&mut batch, &assets, &mut st, &ignored).unwrap();
        assert!(out.drawn && !out.mouse_interface && !out.quick_stack_all_chests);
        let mut pending = open([510, 260]);
        pending.pending_actions = true;
        let out = stack_to_chests(&mut batch, &assets, &mut st, &pending).unwrap();
        assert!(!out.mouse_interface && out.link_point.is_some(), "the link point is recorded either way");
    }
}
