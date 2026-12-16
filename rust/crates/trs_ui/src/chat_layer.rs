//! The layer 34 driver (8e2n): `DrawInterface_34_PlayerChat` (Main.cs 46330-46344) runs `DrawPlayerChat` (41809-41886)
//! and, as its last call, `chatMonitor.DrawChat(drawingPlayerChat)` (41884). The layer is `Vanilla: Player Chat`, scale
//! UI (`SetupDrawInterfaceLayers`, Main.cs 45812-45816, `layers::LayerTable::vanilla`), and it returns true.
//!
//! Order, as vanilla: the box (`chat_box::draw_player_chat`: the background, the text, the shadow, the hover out event),
//! then the monitor (`chat_monitor::ChatMonitor::draw`: every row, the item boxes through the caller's `item_box`).
//! The monitor draws even when the box is closed (its own visibility rule: a closed chat shows the lines with time left).
//!
//! The batch: the caller's layer runner owns the layer's Begin and End (vanilla `GameInterfaceLayer.Draw`,
//! GameInterfaceLayer.cs 39 and 48: `Begin(Deferred, null, null, null, null, null, UIScaleMatrix)`, then the body,
//! then `End`). Like the 8e1 drivers, this function draws into the open batch.
//!
//! Outs: `writing_text` (`PlayerInput.WritingText = true`, set only while the box is open), `ime_anchor` (the IME panel
//! anchor, `SetIMEPanelAnchor`), the hover events of the box and of the monitor (the caller runs `OnHover` and, on a
//! click, `OnClick` of the snippet, an item's through `chat_item::item_hover`), and `claim_mouse_interface`
//! (`Main.LocalPlayer.mouseInterface = true`, set by the monitor's hover only: the box does not set it in vanilla).
//! Errors: vanilla wraps the layer in try/catch and rethrows when `ignoreErrors` is off; this driver returns the error and
//! the caller decides.

use crate::chat::Positioned;
use crate::chat_box::{draw_player_chat, BoxHoverOut, ChatBoxError, ChatBoxIn, ChatBoxState};
use crate::chat_monitor::{ChatDrawIn, ChatHoverOut, ChatMonitor};
use crate::draw::Assets;
use crate::layers::ScaleType;
use crate::textdraw::{TextFonts, TextInput};
use trs_render::ui::UiBatch;

/// The vanilla layer name and scale (Main.cs 45812; `layers.rs` vanilla table).
pub const LAYER_NAME: &str = "Vanilla: Player Chat";
pub const LAYER_SCALE: ScaleType = ScaleType::Ui;

/// The caller's inputs for one frame of layer 34.
pub struct PlayerChatLayerIn<'a> {
    /// `drawingPlayerChat`.
    pub drawing_player_chat: bool,
    /// `Main.screenWidth`, `Main.screenHeight`.
    pub screen_width: i32,
    pub screen_height: i32,
    /// `chatText` (the client value).
    pub chat_text: &'a [u16],
    /// The IME composition string (empty until the platform text input is decided, 8e2 decision 7).
    pub composition: &'a [u16],
    /// The mouse, the mouse-text pulse and `GlobalTimeWrappedHourly`.
    pub text: TextInput,
    /// `PlayerInput.IgnoreMouseInterface`, `Main.mouseLeft`, `Main.mouseLeftRelease`.
    pub ignore_mouse_interface: bool,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
}

/// What layer 34 writes or reports besides its draws.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerChatLayerOut {
    /// `PlayerInput.WritingText = true` (set only while the box is open).
    pub writing_text: bool,
    /// The IME panel anchor, `SetIMEPanelAnchor` (only while the box is open).
    pub ime_anchor: Option<[f32; 2]>,
    /// The box's hovered snippet: `OnHover`, and `OnClick` on a click.
    pub box_hover: Option<BoxHoverOut>,
    /// The monitor's hovered snippet: `OnHover`, and `OnClick` on a click.
    pub monitor_hover: Option<ChatHoverOut>,
    /// `Main.LocalPlayer.mouseInterface = true` (the monitor's hover).
    pub claim_mouse_interface: bool,
    /// The number of monitor rows drawn.
    pub rows: i32,
}

/// `DrawInterface_34_PlayerChat` for one frame: `DrawPlayerChat` (the box), then `chatMonitor.DrawChat`. Draws into the
/// open batch and returns the layer's writes and hover events. The layer always returns true (Main.cs 45815).
#[allow(clippy::too_many_arguments)]
pub fn draw_player_chat_layer(
    batch: &mut UiBatch,
    fonts: &TextFonts,
    assets: &Assets,
    box_state: &mut ChatBoxState,
    monitor: &ChatMonitor,
    input: &PlayerChatLayerIn,
    item_box: &mut dyn FnMut(&mut UiBatch, &Positioned, [f32; 2]) -> Result<(), ChatBoxError>,
) -> Result<PlayerChatLayerOut, ChatBoxError> {
    let box_in = ChatBoxIn {
        drawing_player_chat: input.drawing_player_chat,
        screen_width: input.screen_width,
        screen_height: input.screen_height,
        chat_text: input.chat_text,
        composition: input.composition,
        text: input.text.clone(),
        ignore_mouse_interface: input.ignore_mouse_interface,
        mouse_left: input.mouse_left,
        mouse_left_release: input.mouse_left_release,
    };
    let boxed = draw_player_chat(batch, fonts, assets, box_state, &box_in)?;
    let mon_in = ChatDrawIn {
        drawing_player_chat: input.drawing_player_chat,
        screen_height: input.screen_height,
        text: input.text.clone(),
        ignore_mouse_interface: input.ignore_mouse_interface,
        mouse_left: input.mouse_left,
        mouse_left_release: input.mouse_left_release,
    };
    let mon = monitor.draw(batch, fonts, &mon_in, item_box)?;
    Ok(PlayerChatLayerOut {
        writing_text: boxed.writing_text,
        ime_anchor: boxed.ime_anchor,
        box_hover: boxed.hover,
        monitor_hover: mon.hover,
        claim_mouse_interface: mon.claim_mouse_interface,
        rows: mon.rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Positioned, WHITE};
    use crate::chat_message::{ChatMessageContainer, WrapEnv};
    use crate::chat_box::TEXT_BACK;
    use crate::layers::LayerTable;
    use crate::mouse_text::test_support::{assets, fonts};
    use crate::textdraw::FontId;
    use trs_render::ui::UiCall;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// Three lines, newest first: "one" (timer 600), "two" (300), "three" (0), in the 6 px fixture font.
    fn scene(f: &TextFonts) -> ChatMonitor {
        let env = WrapEnv { font: f.font(FontId::MouseText), break_most: false, chat_line_width_limit: 1000 };
        let mut m = ChatMonitor::new();
        for (text, ticks) in [("one", 600), ("two", 300), ("three", 0)] {
            let mut c = ChatMessageContainer::set_contents(&env, &u(text), WHITE, -1).unwrap();
            c.time_left = ticks;
            c.prepared = true;
            m.messages.push(c);
        }
        m
    }

    fn input<'a>(open: bool, chat_text: &'a [u16]) -> PlayerChatLayerIn<'a> {
        PlayerChatLayerIn {
            drawing_player_chat: open,
            screen_width: 800,
            screen_height: 600,
            chat_text,
            composition: &[],
            text: TextInput { pulse: 255, mouse: [0.0, 0.0], glyph_time: 0.0 },
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
        }
    }

    #[test]
    fn the_layer_is_the_vanilla_player_chat_layer_after_mouse_text_at_ui_scale() {
        let t = LayerTable::vanilla();
        let at = t.position(LAYER_NAME).expect("layer 34 is in the table");
        assert_eq!(t.layers()[at - 1].name, "Vanilla: Mouse Text");
        assert_eq!(t.layers()[at + 1].name, "Vanilla: Death Text");
        assert_eq!(t.layers()[at].scale, LAYER_SCALE);
    }

    #[test]
    fn an_open_chat_with_three_lines_draws_the_box_then_every_line() {
        let mut a = assets();
        a.add(TEXT_BACK, 500, 24);
        let f = fonts(&mut a);
        let m = scene(&f);
        let text = u("abc");
        let mut none = |_: &mut UiBatch, _: &Positioned, _: [f32; 2]| -> Result<(), ChatBoxError> { panic!("no item expected") };
        let mut layer = UiBatch::new();
        layer.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, None).unwrap();
        let mut state = ChatBoxState::default();
        let out = draw_player_chat_layer(&mut layer, &f, &a, &mut state, &m, &input(true, &text), &mut none).unwrap();
        assert!(out.writing_text);
        assert_eq!(out.ime_anchor, Some([88.0 + 18.0, 564.0]), "the anchor after the 18 px text, on the box's line");
        assert_eq!(out.rows, 3, "the open chat shows all three lines");
        assert_eq!(state.count, 1, "the blinker ticked once");

        // The record equals the box and then the monitor drawn one after the other (the layer's order).
        let mut direct = UiBatch::new();
        direct.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, None).unwrap();
        let mut st2 = ChatBoxState::default();
        let box_in = ChatBoxIn {
            drawing_player_chat: true,
            screen_width: 800,
            screen_height: 600,
            chat_text: &text,
            composition: &[],
            text: TextInput { pulse: 255, mouse: [0.0, 0.0], glyph_time: 0.0 },
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
        };
        draw_player_chat(&mut direct, &f, &a, &mut st2, &box_in).unwrap();
        let mon_in = ChatDrawIn {
            drawing_player_chat: true,
            screen_height: 600,
            text: TextInput { pulse: 255, mouse: [0.0, 0.0], glyph_time: 0.0 },
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
        };
        m.draw(&mut direct, &f, &mon_in, &mut none).unwrap();
        let layer_calls: Vec<UiCall> = layer.calls().to_vec();
        let direct_calls: Vec<UiCall> = direct.calls().to_vec();
        assert!(!layer_calls.is_empty());
        assert_eq!(layer_calls, direct_calls, "the layer's draw record is the box then the monitor");
        layer.end().unwrap();
        direct.end().unwrap();
    }

    #[test]
    fn a_closed_chat_draws_no_box_and_only_the_timed_lines() {
        let mut a = assets();
        a.add(TEXT_BACK, 500, 24);
        let f = fonts(&mut a);
        let m = scene(&f);
        let mut state = ChatBoxState { count: 5, state: 1 };
        let mut none = |_: &mut UiBatch, _: &Positioned, _: [f32; 2]| -> Result<(), ChatBoxError> { panic!("no item expected") };
        let mut batch = UiBatch::new();
        batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, None).unwrap();
        let out = draw_player_chat_layer(&mut batch, &f, &a, &mut state, &m, &input(false, &[]), &mut none).unwrap();
        assert!(!out.writing_text && out.ime_anchor.is_none(), "the box is closed");
        assert_eq!(state, ChatBoxState { count: 5, state: 1 }, "no blinker step while closed");
        assert_eq!(out.rows, 2, "the lines with time left (600 and 300) are shown, the 0 line is not");
        batch.end().unwrap();
    }

    #[test]
    fn a_hover_on_the_monitor_claims_the_mouse_and_the_box_does_not() {
        let mut a = assets();
        a.add(TEXT_BACK, 500, 24);
        let f = fonts(&mut a);
        let mut m = scene(&f);
        m.messages[0].parsed[0][0].check_for_hover = true;
        let mut state = ChatBoxState::default();
        let mut none = |_: &mut UiBatch, _: &Positioned, _: [f32; 2]| -> Result<(), ChatBoxError> { Ok(()) };
        let mut batch = UiBatch::new();
        batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, None).unwrap();
        // Row 0 is at y 542 (the newest line, the monitor's row 0 is the bottom one).
        let mut inp = input(true, &[]);
        inp.text.mouse = [90.0, 545.0];
        inp.mouse_left = true;
        inp.mouse_left_release = true;
        let out = draw_player_chat_layer(&mut batch, &f, &a, &mut state, &m, &inp, &mut none).unwrap();
        assert!(out.monitor_hover.is_some() && out.claim_mouse_interface);
        assert!(out.box_hover.is_none(), "the box text is empty at this point, so no box hover");
        batch.end().unwrap();
    }
}
