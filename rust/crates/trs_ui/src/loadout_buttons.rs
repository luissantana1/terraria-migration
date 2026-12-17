//! Plan 71, 9c4d (part A): `Main.DrawLoadoutButtons` (pristine `Main.cs` 42829-42886), the three loadout buttons on the right edge of
//! the inventory, with their link points 312 + i (Main.cs 42882) and the tick sound of `DoStatefulTickSound` (Main.cs 3345).
//!
//! Vanilla's draw has no gate of its own: `DrawInventory` calls it under its own conditions, and this module keeps that. The
//! output is a plain value ([`LoadoutButtonsOut`]): the mouse interface flag, the hover text, the click (`TrySwitchingLoadout`,
//! not performed here), the tick sound (sound 12, played by the caller) and the three link point records. The hover flag
//! `loadoutMouseOver` (an int, -1 for none) is client-kept state ([`LoadoutButtonsState`]).
//!
//! Vanilla's `ItemSlot.GetLoadoutColor` and the `Color.Lerp` of the hovered button (Main.cs 42847-42849) are computed and never
//! drawn (the frames are drawn with `Color.White`, and the hover frame with `OurFavoriteColor`): they are not ported, so no
//! hue function is needed here.
//!
//! Textures: `TextureAssets.Extra[259]` as `Images/Extra_259`, a 3 x 3 sheet (`Texture2D.Frame(3, 3, frameX, frameY)`, Utils.cs
//! 1389). The real sheet is 114 x 102 (read from `Content/Images/Extra_259.xnb` by the probe pass E3, 2026-12-17), so a frame
//! is 38 x 34; the tests use that size. (The earlier 96 x 96 fixture was a guess.)

use trs_render::ui::UiBatch;
use trs_render::ui::UiError;

use crate::draw::{Assets, Tex};
use crate::link_points::LinkPointOut;

/// `TextureAssets.Extra[259]` (Main.cs 42838).
pub const LOADOUT_TEXTURE: &str = "Images/Extra_259";
/// `Player.Loadouts.Length` (Player.cs 3184).
pub const LOADOUT_COUNT: usize = 3;
/// The first link point of the buttons: `UILinkPointNavigator.SetPosition(312 + i, ...)` (Main.cs 42882).
pub const LOADOUT_FIRST_POINT: i32 = 312;
/// `Main.OurFavoriteColor` (Main.cs 886): the hover frame's tint.
const OUR_FAVORITE_COLOR: [u8; 4] = [255, 231, 69, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

/// The button rectangle's width (Main.cs 42853 `rectangle2`: `32`) and height (`num5`, 32), and the gap between buttons (`num6`, 4).
const BUTTON_W: i32 = 32;
const BUTTON_H: i32 = 32;
const BUTTON_GAP: i32 = 4;

/// The per-frame inputs of `DrawLoadoutButtons` (the parameters, and the `Main` and `Player` fields it reads).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadoutButtonsInput {
    /// `inventoryTop` (the parameter; `DrawInventory` passes its own top, Main.cs 42885-42886 callers).
    pub inventory_top: i32,
    /// `demonHeartSlotAvailable` (the parameter): one row fewer when false (only the unused height changes).
    pub demon_heart_slot_available: bool,
    /// `masterModeSlotAvailable` (the parameter): one row fewer when false (only the unused height changes).
    pub master_mode_slot_available: bool,
    /// `screenWidth` (Main.cs field).
    pub screen_width: i32,
    /// `inventoryScale` (Main.cs field, 0.85 as `DrawInventory` sets it).
    pub inventory_scale: f32,
    /// `player.CurrentLoadoutIndex` (Player field, 0-2).
    pub current_loadout: i32,
    /// `MouseScreen.ToPoint()` (Main.cs 2830: `(mouseX, mouseY)`).
    pub mouse: [i32; 2],
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `mouseText` (Main.cs field, set by an earlier draw this frame).
    pub mouse_text: bool,
    /// `mouseLeft` (Main.cs field, the button is down).
    pub mouse_left: bool,
    /// `mouseLeftRelease` (Main.cs field, the button was released this frame).
    pub mouse_left_release: bool,
}

/// The client-kept state of the buttons: `loadoutMouseOver` (Main.cs, an int: the hovered loadout, -1 for none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadoutButtonsState {
    pub mouse_over: i32,
}

impl Default for LoadoutButtonsState {
    fn default() -> Self {
        Self { mouse_over: -1 }
    }
}

/// The outputs of the buttons for one call, in the order vanilla makes them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadoutButtonsOut {
    /// `player.mouseInterface = true` while the mouse is on a button (Main.cs 42857).
    pub mouse_interface: bool,
    /// `DoStatefulTickSound(ref loadoutMouseOver, state)` played sound 12: the hover moved onto a button (Main.cs 42885, 3345-3354).
    pub play_tick_sound: bool,
    /// `instance.MouseText(Language.GetTextValue("UI.Loadout" + (i + 1)))`: the English text "Loadout 1" to "Loadout 3" (en-US
    /// Game json, keys `Loadout1`-`Loadout3`), when no earlier mouse text was shown this frame.
    pub hover_text: Option<String>,
    /// `player.TrySwitchingLoadout(i)` on a click (Main.cs 42866-42869): the loadout to switch to. Not performed here.
    pub switch_loadout: Option<i32>,
    /// `UILinkPointNavigator.SetPosition(312 + i, rectangle2.Center)` for each button, in order (Main.cs 42882). The position is
    /// the C# argument (the button centre, integer).
    pub link_points: Vec<LinkPointOut>,
}

/// The texture sizes the buttons need (the fixture of the tests; the real sheet is not in this checkout).
pub const LOADOUT_TEXTURES: [(&str, u32, u32); 1] = [(LOADOUT_TEXTURE, 114, 102)];

/// Adds the loadout sheet to a UI `Assets` table (the sizes of [`LOADOUT_TEXTURES`]).
pub fn add_loadout_textures(assets: &mut Assets) {
    for (name, w, h) in LOADOUT_TEXTURES {
        assets.add(name, w, h);
    }
}

/// `Rectangle` of XNA (x, y, width, height), with `Contains` as XNA defines it: the right and bottom edges are outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Rect {
    fn contains(&self, p: [i32; 2]) -> bool {
        p[0] >= self.x && p[0] < self.x + self.w && p[1] >= self.y && p[1] < self.y + self.h
    }
    /// `Rectangle.Center` (integer halves, `X + Width / 2`).
    fn center(&self) -> [i32; 2] {
        [self.x + self.w / 2, self.y + self.h / 2]
    }
}

/// The geometry of the column (Main.cs 42830-42848): `rectangle` is the column's bar; `rectangle2(i)` is button i.
fn geometry(input: &LoadoutButtonsInput) -> (Rect, impl Fn(usize) -> Rect) {
    // Main.cs 42832-42838: `num` is 10 rows minus the unavailable slots.
    let mut num = 10;
    if !input.demon_heart_slot_available {
        num -= 1;
    }
    if !input.master_mode_slot_available {
        num -= 1;
    }
    let x = input.screen_width - 58 + 14;
    // Main.cs 42840-42841: `num2 = (int)((float)(inventoryTop - 2) + 0f * inventoryScale)`, `num3 = (int)((float)(inventoryTop - 2)
    // + (float)(num * 56) * inventoryScale)`.
    let num2 = (((input.inventory_top - 2) as f32) + 0.0f32 * input.inventory_scale) as i32;
    let num3 = (((input.inventory_top - 2) as f32) + ((num * 56) as f32) * input.inventory_scale) as i32;
    let bar = Rect { x, y: num2 + 2, w: 4, h: num3 - num2 };
    let bar_y = bar.y;
    let bar_right = bar.x + bar.w;
    let button = move |i: usize| Rect { x: bar_right, y: bar_y + (BUTTON_H + BUTTON_GAP) * i as i32, w: BUTTON_W, h: BUTTON_H };
    (bar, button)
}

/// The frame rectangle of `Texture2D.Frame(3, 3, frame_x, frame_y)` (Utils.cs 1389-1394) for a texture of `tex` size.
fn frame(tex: Tex, frame_x: i32, frame_y: i32) -> [i32; 4] {
    let fw = tex.size[0] as i32 / 3;
    let fh = tex.size[1] as i32 / 3;
    [fw * frame_x, fh * frame_y, fw, fh]
}

/// `Main.DrawLoadoutButtons` (Main.cs 42829-42886). `state` is the client's `loadoutMouseOver`, updated in place.
pub fn draw_loadout_buttons(
    batch: &mut UiBatch,
    assets: &Assets,
    state: &mut LoadoutButtonsState,
    input: &LoadoutButtonsInput,
) -> Result<LoadoutButtonsOut, UiError> {
    let mut out = LoadoutButtonsOut::default();
    let tex = assets.get(LOADOUT_TEXTURE);
    let (_bar, button) = geometry(input);
    let mut hovered: i32 = -1;
    let mut text_shown = input.mouse_text;
    for i in 0..LOADOUT_COUNT {
        let rect = button(i);
        let frame_x = if i as i32 == input.current_loadout { 1 } else { 0 };
        let mut flag = false;
        if rect.contains(input.mouse) && !input.ignore_mouse_interface {
            flag = true;
            out.mouse_interface = true;
            if !text_shown {
                out.hover_text = Some(format!("Loadout {}", i + 1));
                text_shown = true;
            }
            if input.mouse_left && input.mouse_left_release {
                out.switch_loadout = Some(i as i32);
            }
            hovered = i as i32;
        }
        // Main.cs 42861-42864 (rectangle3 = Frame(3, 3, frameX, i), drawn at the centre with origin Size / 2, scale 1).
        let centre = rect.center();
        let src = frame(tex, frame_x, i as i32);
        let origin = [src[2] as f32 / 2.0, src[3] as f32 / 2.0];
        let pos = [centre[0] as f32, centre[1] as f32];
        draw_frame(batch, tex, src, pos, WHITE, origin)?;
        if flag {
            // Main.cs 42871-42874: the highlight frame (frameX 2) in OurFavoriteColor.
            let src2 = frame(tex, 2, i as i32);
            draw_frame(batch, tex, src2, pos, OUR_FAVORITE_COLOR, origin)?;
        }
        // Main.cs 42882: the link point is the button centre.
        out.link_points.push(LinkPointOut { id: LOADOUT_FIRST_POINT + i as i32, position: pos });
    }
    // Main.cs 42885: DoStatefulTickSound(ref loadoutMouseOver, state): sound 12 when the flag changes to a loadout (not -1).
    if state.mouse_over != hovered {
        state.mouse_over = hovered;
        out.play_tick_sound = hovered != -1;
    }
    Ok(out)
}

fn draw_frame(batch: &mut UiBatch, tex: Tex, src: [i32; 4], pos: [f32; 2], color: [u8; 4], origin: [f32; 2]) -> Result<(), UiError> {
    batch.draw(tex.id, tex.size, Some(src), trs_render::ui::Dst::Pos(pos), color, 0.0, origin, [1.0, 1.0], 0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::ui::{Dst, UiCall};
    use trs_render::{Blend, SpriteSampler};

    fn setup() -> (UiBatch, Assets) {
        let mut assets = Assets::new();
        add_loadout_textures(&mut assets);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        (batch, assets)
    }

    /// The fixture column: screen 1152 wide, inventory top 100, both optional rows present, loadout 0 current, no mouse.
    fn input(mouse: [i32; 2]) -> LoadoutButtonsInput {
        LoadoutButtonsInput {
            inventory_top: 100,
            demon_heart_slot_available: true,
            master_mode_slot_available: true,
            screen_width: 1152,
            inventory_scale: 0.85,
            current_loadout: 0,
            mouse,
            ignore_mouse_interface: false,
            mouse_text: false,
            mouse_left: false,
            mouse_left_release: false,
        }
    }

    /// (src, dst, colour, origin) of the texture call `i`.
    fn texture_call(batch: &UiBatch, i: usize) -> (Option<[i32; 4]>, [f32; 2], [u8; 4], [f32; 2]) {
        match &batch.calls()[i] {
            UiCall::Texture { src, dst: Dst::Pos(p), color, origin, .. } => (*src, *p, *color, *origin),
            other => panic!("expected a texture call at {i}, got {other:?}"),
        }
    }

    /// Hand derivation (Main.cs 42830-42882, screen 1152, inventory top 100, 0.85): x = 1152 - 58 + 14 = 1108; the bar's Y is
    /// 98 + 2 = 100; button i is (1112, 100 + 36 i, 32, 32), so its centre is (1128, 116 + 36 i). Points 312, 313, 314.
    #[test]
    fn centres_and_point_ids_are_vanilla() {
        let (mut batch, assets) = setup();
        let mut st = LoadoutButtonsState::default();
        let out = draw_loadout_buttons(&mut batch, &assets, &mut st, &input([0, 0])).unwrap();
        let ids: Vec<i32> = out.link_points.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![312, 313, 314]);
        let pos: Vec<[f32; 2]> = out.link_points.iter().map(|p| p.position).collect();
        assert_eq!(pos, vec![[1128.0, 116.0], [1128.0, 152.0], [1128.0, 188.0]]);
    }

    /// The stored navigator value (cs 479, `Position * UIScale`) at the three UI scales.
    #[test]
    fn link_points_are_the_hand_values_at_three_ui_scales() {
        let (mut batch, assets) = setup();
        let mut st = LoadoutButtonsState::default();
        let out = draw_loadout_buttons(&mut batch, &assets, &mut st, &input([0, 0])).unwrap();
        let p = out.link_points[1];
        assert_eq!(p.stored(1.0), [1128.0, 152.0]);
        assert_eq!(p.stored(1.5), [1692.0, 228.0]);
        assert_eq!(p.stored(2.0), [2256.0, 304.0]);
    }

    /// The height of the column depends on the two optional rows (Main.cs 42832-42841), not on the centres: the point positions
    /// stay the same with either row missing (the unused height is kept, no output depends on it).
    #[test]
    fn missing_optional_rows_do_not_move_the_buttons() {
        let (mut batch, assets) = setup();
        let mut st = LoadoutButtonsState::default();
        let mut i = input([0, 0]);
        i.demon_heart_slot_available = false;
        i.master_mode_slot_available = false;
        let out = draw_loadout_buttons(&mut batch, &assets, &mut st, &i).unwrap();
        assert_eq!(out.link_points[2].position, [1128.0, 188.0]);
    }

    /// Draw records of the idle column (114 x 102 sheet: frames of 38 x 34, Utils.cs 1389): the current loadout 0 uses frame (1, 0),
    /// the others frame (0, i); origin is half the frame (19, 17); colour white; position the centre.
    #[test]
    fn idle_column_draws_three_frames() {
        let (mut batch, assets) = setup();
        let mut st = LoadoutButtonsState::default();
        draw_loadout_buttons(&mut batch, &assets, &mut st, &input([0, 0])).unwrap();
        assert_eq!(batch.calls().len(), 3);
        assert_eq!(texture_call(&batch, 0), (Some([38, 0, 38, 34]), [1128.0, 116.0], WHITE, [19.0, 17.0]));
        assert_eq!(texture_call(&batch, 1), (Some([0, 34, 38, 34]), [1128.0, 152.0], WHITE, [19.0, 17.0]));
        assert_eq!(texture_call(&batch, 2), (Some([0, 68, 38, 34]), [1128.0, 188.0], WHITE, [19.0, 17.0]));
    }

    /// Hover on button 1 (centre-ish point (1130, 150)): the mouse interface is on, the text is "Loadout 2", the tick sound plays
    /// (the flag goes from -1 to 1), the highlight frame (2, 1) is drawn in OurFavoriteColor on top of the frame.
    #[test]
    fn hover_sets_text_sound_and_highlight() {
        let (mut batch, assets) = setup();
        let mut st = LoadoutButtonsState::default();
        let out = draw_loadout_buttons(&mut batch, &assets, &mut st, &input([1130, 150])).unwrap();
        assert!(out.mouse_interface);
        assert_eq!(out.hover_text.as_deref(), Some("Loadout 2"));
        assert!(out.play_tick_sound);
        assert_eq!(st.mouse_over, 1);
        assert_eq!(out.switch_loadout, None);
        assert_eq!(batch.calls().len(), 4);
        assert_eq!(texture_call(&batch, 1), (Some([0, 34, 38, 34]), [1128.0, 152.0], WHITE, [19.0, 17.0]));
        assert_eq!(texture_call(&batch, 2), (Some([76, 34, 38, 34]), [1128.0, 152.0], [255, 231, 69, 255], [19.0, 17.0]));
    }

    /// The right edge of a button is outside (XNA `Contains`): x = 1144 (1112 + 32) misses; x = 1143 hits.
    #[test]
    fn right_and_bottom_edges_are_outside() {
        let (mut batch, assets) = setup();
        let mut st = LoadoutButtonsState::default();
        let miss = draw_loadout_buttons(&mut batch, &assets, &mut st, &input([1144, 116])).unwrap();
        assert!(!miss.mouse_interface);
        let hit = draw_loadout_buttons(&mut batch, &assets, &mut st, &input([1143, 116])).unwrap();
        assert!(hit.mouse_interface);
        let bottom = draw_loadout_buttons(&mut batch, &assets, &mut st, &input([1128, 132])).unwrap();
        assert!(!bottom.mouse_interface);
    }

    /// A click on a button (mouse down and released this frame) asks for the switch to that loadout; the caller performs it.
    #[test]
    fn click_asks_for_the_switch_and_no_sound_when_leaving() {
        let (mut batch, assets) = setup();
        let mut st = LoadoutButtonsState { mouse_over: 1 };
        let mut i = input([1130, 188]);
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = draw_loadout_buttons(&mut batch, &assets, &mut st, &i).unwrap();
        assert_eq!(out.switch_loadout, Some(2));
        assert_eq!(out.hover_text.as_deref(), Some("Loadout 3"));
        assert!(out.play_tick_sound);
        // Leaving every button turns the flag back to -1 without a sound.
        let out = draw_loadout_buttons(&mut batch, &assets, &mut st, &input([0, 0])).unwrap();
        assert_eq!(st.mouse_over, -1);
        assert!(!out.play_tick_sound);
        assert!(!out.mouse_interface);
    }

    /// `IgnoreMouseInterface` turns the hover, the text, the click and the highlight off; the frames and points stay.
    #[test]
    fn ignored_mouse_does_nothing_but_draw() {
        let (mut batch, assets) = setup();
        let mut st = LoadoutButtonsState::default();
        let mut i = input([1130, 152]);
        i.ignore_mouse_interface = true;
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = draw_loadout_buttons(&mut batch, &assets, &mut st, &i).unwrap();
        assert!(!out.mouse_interface);
        assert_eq!(out.hover_text, None);
        assert_eq!(out.switch_loadout, None);
        assert_eq!(batch.calls().len(), 3);
        assert_eq!(out.link_points.len(), 3);
    }

    /// An earlier mouse text this frame (`mouseText` true) suppresses the hover text, the hover itself still counts.
    #[test]
    fn earlier_mouse_text_suppresses_the_text_only() {
        let (mut batch, assets) = setup();
        let mut st = LoadoutButtonsState::default();
        let mut i = input([1130, 116]);
        i.mouse_text = true;
        let out = draw_loadout_buttons(&mut batch, &assets, &mut st, &i).unwrap();
        assert!(out.mouse_interface);
        assert_eq!(out.hover_text, None);
    }

    /// The current loadout is frame (1, i) for that button only, wherever the mouse is (Main.cs 42847).
    #[test]
    fn current_loadout_uses_the_second_frame_column() {
        let (mut batch, assets) = setup();
        let mut st = LoadoutButtonsState::default();
        let mut i = input([0, 0]);
        i.current_loadout = 2;
        draw_loadout_buttons(&mut batch, &assets, &mut st, &i).unwrap();
        assert_eq!(texture_call(&batch, 0).0, Some([0, 0, 38, 34]));
        assert_eq!(texture_call(&batch, 2).0, Some([38, 68, 38, 34]));
    }

    /// Probe pass E3 (2026-12-17): writes the stored link points at UI scales 1.0, 1.5 and 2.0 in the format of
    /// `csharp/spike/headless/LinkPointScaleProbe.cs` ("[lp] scale=<s> id=<id> pos=<x>,<y>") to `TRS_LINKPOINT_DUMP`.
    /// Ignored; run with `TRS_LINKPOINT_DUMP=<file> cargo test --release --lib -p trs_ui -- --ignored write_linkpoint_dump`.
    #[test]
    #[ignore]
    fn write_linkpoint_dump() {
        let Ok(path) = std::env::var("TRS_LINKPOINT_DUMP") else { return };
        let (mut batch, assets) = setup();
        let mut st = LoadoutButtonsState::default();
        let out = draw_loadout_buttons(&mut batch, &assets, &mut st, &input([0, 0])).unwrap();
        let mut text = String::new();
        for s in [1.0f32, 1.5, 2.0] {
            for p in &out.link_points {
                let q = p.stored(s);
                text.push_str(&format!("[lp] scale={} id={} pos={},{}\n", s, p.id, q[0], q[1]));
            }
        }
        std::fs::write(path, text).unwrap();
    }
}
