//! The NPC chat layer drivers (plan 70, 8e3l): layer 19 (`DrawInterface_19_SignTileBubble`, Main.cs 46734-46757), layer 21
//! (`DrawInterface_21_HairWindow`, 46721-46727), layer 22 (`DrawInterface_22_DresserWindow`, 46713-46719) and layer 23
//! (`DrawInterface_23_NPCSignsDialog`, 46708-46711, which is `GUIChatDraw`, 47718-47735).
//!
//! The layer table (`layers.rs`, Main.cs 45737-45754) runs them in this order: 19 (sign bubble, the Game scale), 21 (hair),
//! 22 (dresser), 23 (NPC and sign dialog), all on the UI scale except 19. Each driver draws into the batch the caller opened
//! (the layer's Begin and End belong to the caller, as in `chat_layer.rs`) and returns its out events; the caller applies them
//! in order. Each driver takes the window's gate flags as input, so the gate of vanilla is evaluated where its inputs are.
//!
//! Composition as vanilla, per layer:
//! - 21: `if (hairWindow)`, then `DrawHairWindow`: the gate (cancel and stop), `UpdateUnlocks` and the list (a caller input,
//!   refreshed before the call), the layout, the scroll and arrows (`draw_scroll`), the price and buy and cancel
//!   (`draw_buy_and_cancel`; true stops the frame), the picker (`draw_picker`), the grid (`draw_grid`).
//! - 22: `if (clothesWindow)`, then `DrawClothesWindow`: the head (gate, range, frame, Change and Cancel; `None` stops), then
//!   the body (`draw_clothes_body`).
//! - 23: `GUIChatDraw`: the gate (`npcChatText != "" || sign != -1`, not `editChest`), then `NPCChatPanel.Draw`: the close when
//!   no conversation can be held, the panel frame and text, the portrait, the corner item, the mouse flag, the buttons.
//! - 19: `DrawInterface_19_SignTileBubble`, the sign bubble over the sign tile (`inworld::sign_bubble`).
//!
//! Client-kept state is passed in (`HairState`, `DresserState`, `NpcChatState`); the sign text, `npcChatText`, the windows'
//! open flags and the NPC values are caller inputs (plan 70, 8e3 decisions 1, 5, 6, 8).

use trs_render::ui::{UiBatch, UiError};

use crate::chat::Rgba;
use crate::draw::Assets;
use crate::picker_state::PickerState;
use crate::dresser_window::{draw_clothes_head, DresserDummy, DresserIn, DresserOut, DresserState};
use crate::dresser_window_b::draw_clothes_body;
use crate::hair_window::{
    cancel_hair_window, gate_open, hair_layout, HairError, HairGate, HairOut, HairState, WindowCloseIn, HAIR_BACK,
};
use crate::hair_window_buy::{draw_buy_and_cancel, BuyIn};
use crate::hair_window_grid::{draw_grid, CellBody, GridIn};
use crate::hair_window_picker::{draw_picker, PickerIn};
use crate::hair_window::{draw_scroll, ScrollIn};
use crate::inworld::{sign_bubble, PlayerView, Screen};
use crate::npc_chat_buttons::{draw_choice_buttons, ButtonsIn, ButtonsOut, ButtonsState, Choice};
use crate::npc_chat_panel::{can_hold_conversation, draw_npc_chat_panel, PanelIn};
use crate::npc_chat_portrait::{draw_corner, draw_npc_portrait, CornerIn, CornerOut, DummyDraw, PortraitIn, PortraitOut, PortraitState};
use crate::npc_chat_sign::gui_chat_draw_gate;
use crate::slot::SlotDrawError;
use crate::textdraw::TextFonts;

/// The vanilla layer names, in table order (`layers.rs`).
pub const LAYER_SIGN_BUBBLE: &str = "Vanilla: Sign Tile Bubble";
pub const LAYER_HAIR: &str = "Vanilla: Hair Window";
pub const LAYER_DRESSER: &str = "Vanilla: Dresser Window";
pub const LAYER_NPC_SIGNS: &str = "Vanilla: NPC / Sign Dialog";
/// The order of the four layers in the table: 19, 21, 22, 23.
pub const LAYER_ORDER: [&str; 4] = [LAYER_SIGN_BUBBLE, LAYER_HAIR, LAYER_DRESSER, LAYER_NPC_SIGNS];

// ---------- layer 19 ----------

/// Layer 19 (Main.cs 46734-46757): the sign bubble over the sign tile. The sign index is the caller's (`sign`, the snapshot's
/// `sign` input of 8e3, decision 6 for the text), and the text colour is `mouseTextColor`.
pub fn draw_sign_bubble_layer(batch: &mut UiBatch, assets: &Assets, s: &Screen, p: &PlayerView, sign: Option<[i32; 2]>, text_color: u8) -> Result<(), UiError> {
    sign_bubble(batch, assets, s, p, sign, text_color)
}

// ---------- layer 21 ----------

/// The caller's inputs of layer 21. `buy`, `picker`, `grid` and `scroll` are built by the caller from the same frame; the
/// caller refreshes `grid.available` (the unlock list) before the call, as vanilla's `UpdateUnlocks` does after the gate.
pub struct HairLayerIn<'a> {
    /// `hairWindow`.
    pub hair_window_open: bool,
    pub gate: HairGate,
    pub close: WindowCloseIn,
    pub screen_w: i32,
    pub screen_h: i32,
    pub scroll: ScrollIn,
    pub buy: BuyIn<'a>,
    pub picker: PickerIn,
    pub grid: GridIn<'a>,
}

/// Layer 21. Returns `false` when the window is closed (nothing drawn, no event), `true` otherwise (drawn, or cancelled by its
/// gate, or closed by the buy and cancel of this frame).
pub fn draw_hair_layer(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    input: &HairLayerIn,
    state: &mut HairState,
    picker: &mut PickerState,
    body: &mut dyn FnMut(&mut UiBatch, &Assets, &CellBody) -> Result<(), HairError>,
    out: &mut HairOut,
) -> Result<bool, HairError> {
    if !input.hair_window_open {
        return Ok(false);
    }
    if !gate_open(&input.gate) {
        cancel_hair_window(state, input.close, false, out);
        return Ok(true);
    }
    let back = assets.get(HAIR_BACK);
    let layout = hair_layout(input.screen_w, input.screen_h, back.size[0] as i32, back.size[1] as i32);
    draw_scroll(batch, assets, &layout, state, &input.scroll, out)?;
    if draw_buy_and_cancel(batch, assets, fonts, &layout, state, picker, &input.buy, out)? {
        return Ok(true);
    }
    draw_picker(batch, assets, &layout, state, picker, &input.picker, out)?;
    draw_grid(batch, assets, &layout, state, picker, &input.grid, body, out)?;
    Ok(true)
}

// ---------- layer 22 ----------

/// Layer 22. `input.window_open` is `clothesWindow`. Returns `false` when the window is closed; `true` otherwise. The head's
/// gate, range and click (`None`) stop the frame before the body; the body is the caller's preview callback (`body`).
pub fn draw_dresser_layer(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    input: &DresserIn,
    state: &mut DresserState,
    picker: &mut PickerState,
    voice_color: Rgba,
    body: &mut dyn FnMut(&mut UiBatch, &Assets, &DresserDummy, [f32; 2]) -> Result<(), HairError>,
    out: &mut DresserOut,
) -> Result<bool, HairError> {
    if !input.window_open {
        return Ok(false);
    }
    match draw_clothes_head(batch, assets, fonts, state, picker, input, out)? {
        None => Ok(true),
        Some(frame) => {
            draw_clothes_body(batch, assets, state, picker, input, &frame, voice_color, body, out)?;
            Ok(true)
        }
    }
}

// ---------- layer 23 ----------

/// The NPC chat layers' client-kept state: the buttons' hover state, the portrait's frame counter, and the HSL picker that the
/// hair window (layer 21) and the dresser window (layer 22) share (`PickerState`, decision 109: one set, as vanilla).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NpcChatState {
    pub buttons: ButtonsState,
    pub portrait: PortraitState,
    pub picker: PickerState,
}

/// The caller's inputs of layer 23. `portrait.top_left` and `corner.bottom_right` and the corner's and buttons' mouse fields are
/// set by the driver from the panel rectangle and `panel.mouse`; whatever the caller puts there is overwritten.
pub struct NpcChatIn<'a> {
    /// `npcChatText == ""` (the gate), `player.sign != -1`, and `editChest`.
    pub npc_chat_text_empty: bool,
    pub sign_open: bool,
    pub edit_chest: bool,
    /// The panel (`NPCChatPanel.Draw`'s frame and text; its `mouse`, `mouse_text_color`, `ignore_mouse_interface` feed the
    /// buttons and the corner too).
    pub panel: PanelIn<'a>,
    /// The portrait's inputs (`top_left` is set from the panel).
    pub portrait: PortraitIn<'a>,
    /// The corner item's inputs (`bottom_right` and the mouse are set from the panel).
    pub corner: CornerIn<'a>,
    /// The choice labels of the caller's list (8e3c: `NPCInteractions` evaluated by the caller, decision 2).
    pub choices: &'a [Choice],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub using_gamepad: bool,
    pub time_hourly: f32,
    pub g_fade: u8,
    pub disco: [i32; 3],
}

/// What layer 23 drew and reported.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NpcChatOut {
    /// The gate passed and the panel drew (or closed).
    pub drawn: bool,
    /// `Close()`: no conversation can be held (the caller clears `npcChatText`).
    pub close: bool,
    /// The panel rectangle, `None` when closed.
    pub rect: Option<[i32; 4]>,
    /// `LocalPlayer.mouseInterface` (the panel's flag or the buttons').
    pub mouse_interface: bool,
    pub portrait: Option<PortraitOut>,
    pub corner: Option<CornerOut>,
    pub buttons: Option<ButtonsOut>,
}

/// Layer 23: `GUIChatDraw` and `NPCChatPanel.Draw` in vanilla's order. The portrait's body callback `portrait_body` is the
/// caller's (the portrait's player draw, 8e3d).
pub fn draw_npc_chat_layer(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    mut input: NpcChatIn,
    state: &mut NpcChatState,
    portrait_body: &mut dyn FnMut(&mut UiBatch, &DummyDraw) -> Result<(), SlotDrawError>,
) -> Result<NpcChatOut, SlotDrawError> {
    let mut out = NpcChatOut::default();
    if !gui_chat_draw_gate(input.npc_chat_text_empty, input.sign_open, input.edit_chest) {
        return Ok(out);
    }
    out.drawn = true;
    if !can_hold_conversation(input.panel.talk_npc, input.panel.sign_open) {
        out.close = true;
        return Ok(out);
    }
    let panel = draw_npc_chat_panel(batch, fonts, assets, &input.panel)?;
    if panel.close {
        out.close = true;
        return Ok(out);
    }
    let rect = panel.rect.unwrap_or([0, 0, 0, 0]);
    out.rect = Some(rect);
    let mut mouse_interface = panel.mouse_interface;

    // Portrait at the panel's top left, the corner item at its bottom right.
    input.portrait.top_left = [rect[0] as f32, rect[1] as f32];
    let portrait = draw_npc_portrait(batch, assets, fonts, &mut state.portrait, &input.portrait, portrait_body)?;
    out.portrait = Some(portrait);

    input.corner.bottom_right = [rect[0] + rect[2], rect[1] + rect[3]];
    input.corner.mouse = input.panel.mouse;
    input.corner.mouse_left = input.mouse_left;
    input.corner.mouse_left_release = input.mouse_left_release;
    let corner = draw_corner(batch, assets, &input.corner)?;
    out.corner = Some(corner);

    // The buttons (the panel's rectangle, the same mouse rule).
    let buttons_in = ButtonsIn {
        panel: rect,
        choices: input.choices,
        mouse: input.panel.mouse,
        mouse_text_color: input.panel.mouse_text_color,
        ignore_mouse_interface: input.panel.ignore_mouse_interface,
        mouse_left: input.mouse_left,
        mouse_left_release: input.mouse_left_release,
        using_gamepad: input.using_gamepad,
        time_hourly: input.time_hourly,
        g_fade: input.g_fade,
        disco: input.disco,
    };
    let buttons = draw_choice_buttons(batch, assets, fonts, &buttons_in, &mut state.buttons)?;
    mouse_interface |= buttons.mouse_interface;
    out.mouse_interface = mouse_interface;
    out.buttons = Some(buttons);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::WHITE;
    use crate::mouse_text::test_support::{assets as base_assets, fonts};
    use crate::npc_chat_buttons::QUICK_ICON;
    use crate::npc_chat_panel::CHAT_BACK;
    use crate::npc_chat_portrait::{PortraitNpc, PortraitOption, EQUIP_PAGE_HOVER, EQUIP_PAGE_ICON, PORTRAIT_WINDOW};
    use crate::textdraw::TextInput;
    use trs_render::{Blend, SpriteSampler};

    const PORTRAIT_TEX: &str = "Images/TownNPCs/Portraits/Portrait_Guide";

    fn scene_assets() -> Assets {
        let mut a = base_assets();
        a.add(CHAT_BACK, 500, 120);
        a.add(QUICK_ICON, 20, 20);
        a.add(PORTRAIT_WINDOW, 200, 120);
        a.add(PORTRAIT_TEX, 40, 40);
        a.add("Images/Item_Test", 40, 40);
        a.add(EQUIP_PAGE_ICON, 30, 30);
        a.add(EQUIP_PAGE_HOVER, 32, 32);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    const NAME: &[u16] = &[71, 117, 105, 100, 101];
    const TEXT: &[u16] = &[72, 105];

    /// The NPC chat scene: the panel with two choices, the portrait (`Detailed`), no corner item.
    fn scene<'a>(choices: &'a [Choice]) -> NpcChatIn<'a> {
        NpcChatIn {
            npc_chat_text_empty: false,
            sign_open: false,
            edit_chest: false,
            panel: PanelIn {
                screen_width: 1024,
                text: TEXT,
                talk_npc: 4,
                sign_open: false,
                button_count: choices.len(),
                mouse_text_color: 255,
                mouse: [0, 0],
                ignore_mouse_interface: false,
                text_input: TextInput::default(),
            },
            portrait: PortraitIn {
                preference: PortraitOption::Detailed,
                npc_type: 22,
                portrait_ctx: Default::default(),
                npc: PortraitNpc {
                    name: NAME,
                    frame_width: 40,
                    dummy_width: 20,
                    dummy_height: 42,
                    is_town_pet: false,
                    close_up_offset: [0.0, 0.0],
                    full_body_offset: [0.0, 0.0],
                },
                top_left: [0.0, 0.0],
                chat_back: WHITE,
                ui_scale: 1.0,
            },
            corner: CornerIn {
                corner_item: 0,
                item: None,
                bottom_right: [0, 0],
                mouse: [0, 0],
                mouse_left: false,
                mouse_left_release: false,
                drawing_player_chat: false,
            },
            choices,
            mouse_left: false,
            mouse_left_release: false,
            using_gamepad: false,
            time_hourly: 0.0,
            g_fade: 255,
            disco: [0, 0, 0],
        }
    }

    #[test]
    fn npc_chat_scene_draws_panel_buttons_and_portrait() {
        let mut a = scene_assets();
        let f = fonts(&mut a);
        let choices = vec![
            Choice { kind: 1, label: "Chat".encode_utf16().collect(), show_exclamation: false, coin_value: 0, chat_color: None },
            Choice { kind: 2, label: "Shop".encode_utf16().collect(), show_exclamation: false, coin_value: 0, chat_color: None },
        ];
        let mut b = begun();
        let before = b.sprites().len();
        let mut st = NpcChatState::default();
        let mut body = |_b: &mut UiBatch, _d: &DummyDraw| -> Result<(), SlotDrawError> { Ok(()) };
        let out = draw_npc_chat_layer(&mut b, &a, &f, scene(&choices), &mut st, &mut body).unwrap();
        assert!(out.drawn && !out.close, "the gate passes with chat text and talk NPC 4");
        assert!(out.rect.is_some(), "the panel draws");
        assert_eq!(out.buttons.as_ref().unwrap().rects.len(), 2, "one rectangle per choice");
        assert!(out.portrait.as_ref().unwrap().drawn, "the portrait draws");
        assert!(b.sprites().len() > before, "the scene adds sprites to the batch");
    }

    #[test]
    fn the_npc_gate_and_the_close_rule() {
        let mut a = scene_assets();
        let f = fonts(&mut a);
        let choices: Vec<Choice> = Vec::new();
        let mut st = NpcChatState::default();
        let mut body = |_b: &mut UiBatch, _d: &DummyDraw| -> Result<(), SlotDrawError> { Ok(()) };
        // Empty text and no sign: nothing is drawn.
        let mut closed = scene(&choices);
        closed.npc_chat_text_empty = true;
        let out = draw_npc_chat_layer(&mut begun(), &a, &f, closed, &mut st, &mut body).unwrap();
        assert!(!out.drawn && out.rect.is_none());
        // No talk NPC and no sign: the panel closes (vanilla's Close), nothing else is drawn.
        let mut no_talk = scene(&choices);
        no_talk.panel.talk_npc = -1;
        let out2 = draw_npc_chat_layer(&mut begun(), &a, &f, no_talk, &mut st, &mut body).unwrap();
        assert!(out2.drawn && out2.close && out2.portrait.is_none());
    }

    fn hair_assets() -> Assets {
        use crate::coin::add_coin_textures;
        use crate::hair_window::{ARROW_HIT, HAIR_BACK, SCROLL_LEFT, SCROLL_RIGHT};
        use crate::hair_window_grid::{INVENTORY_BACK, INVENTORY_BACK14, INVENTORY_BACK8, PANEL_BORDER};
        use crate::hair_window_picker::{BAR, BLIP, HIGHLIGHT, HUE, SLIDER};
        let mut a = scene_assets();
        a.add(HAIR_BACK, 300, 100);
        a.add(ARROW_HIT, 20, 20);
        a.add(SCROLL_LEFT, 20, 20);
        a.add(SCROLL_RIGHT, 20, 20);
        a.add(HUE, 166, 14);
        a.add(SLIDER, 8, 12);
        a.add(BAR, 166, 14);
        a.add(BLIP, 1, 1);
        a.add(HIGHLIGHT, 170, 18);
        a.add(INVENTORY_BACK, 52, 52);
        a.add(INVENTORY_BACK8, 52, 52);
        a.add(INVENTORY_BACK14, 52, 52);
        a.add(PANEL_BORDER, 16, 16);
        for i in 1..=60 {
            a.add(&format!("Images/Player_Hair_{i}"), 40, 56);
        }
        add_coin_textures(&mut a);
        a
    }

    const NO_OFFSET: &dyn Fn(i32) -> [f32; 2] = &|_| [0.0, 0.0];

    /// The hair window's inputs at 1024 x 768: the caller's list `available` (the unlock list), a click-free frame.
    fn hair_input<'a>(available: &'a [i32], open: bool, gate: HairGate) -> HairLayerIn<'a> {
        use crate::hair_window::HairMouse;
        use crate::hair_window_picker::PickerIn;
        let close = WindowCloseIn { hair_window_open: true, talk_npc_is_tailor: false };
        HairLayerIn {
            hair_window_open: open,
            gate,
            close,
            screen_w: 1024,
            screen_h: 768,
            scroll: ScrollIn { mouse: HairMouse::default(), screen_point: [0, 0], wheel_delta: 0, count: available.len() as i32 },
            buy: BuyIn {
                mouse: HairMouse::default(),
                close,
                hair: 0,
                hair_color: [0, 0, 0, 255],
                discount_available: false,
                price_adjust: 1.0,
                mouse_text_color: 255,
                buy_with_value: "Buy ({0})",
                buy: "Buy",
                cancel: "Cancel",
                words: crate::npc_chat_portrait::NurseWords { inter15: "Platinum", inter16: "Gold", inter17: "Silver", inter18: "Copper" },
                buy_affordable: false,
                g_fade: 255,
                disco: [0, 0, 0],
            },
            picker: PickerIn { mouse: HairMouse::default(), hair_color: [0, 0, 0, 255], block_mouse: false },
            grid: GridIn { mouse: HairMouse::default(), hair: 1, available, skin: WHITE, eye: WHITE, hair_offset: NO_OFFSET },
        }
    }

    #[test]
    fn the_hair_layer_is_closed_or_cancelled_by_its_gate() {
        let mut a = hair_assets();
        let f = fonts(&mut a);
        let list: Vec<i32> = (1..=15).collect();
        let mut st = HairState::default();
        let mut pk = PickerState::default();
        let mut body = |_b: &mut UiBatch, _a: &Assets, _c: &CellBody| -> Result<(), HairError> { Ok(()) };
        let mut out = HairOut::default();
        let closed = hair_input(&list, false, HairGate::default());
        assert!(!draw_hair_layer(&mut begun(), &a, &f, &closed, &mut st, &mut pk, &mut body, &mut out).unwrap());
        assert!(out.events.is_empty(), "closed: nothing drawn, no event");
        let gated = hair_input(&list, true, HairGate { chest_open: true, npc_chat_text_empty: true, ..HairGate::default() });
        let mut out2 = HairOut::default();
        assert!(draw_hair_layer(&mut begun(), &a, &f, &gated, &mut st, &mut pk, &mut body, &mut out2).unwrap());
        assert!(out2.events.iter().any(|e| matches!(e, crate::hair_window::HairEvent::CloseWindow)), "an open chest cancels");
    }

    #[test]
    fn the_hair_window_draw_record_has_the_grid_of_fifteen() {
        let mut a = hair_assets();
        let f = fonts(&mut a);
        let list: Vec<i32> = (1..=15).collect();
        let mut st = HairState::default();
        let mut pk = PickerState::default();
        let mut cells = 0usize;
        let mut body = |_b: &mut UiBatch, _a: &Assets, _c: &CellBody| -> Result<(), HairError> {
            cells += 1;
            Ok(())
        };
        let mut out = HairOut::default();
        let mut b = begun();
        let before = b.sprites().len();
        let open_gate = HairGate { npc_chat_text_empty: true, ..HairGate::default() };
        let input = hair_input(&list, true, open_gate);
        assert!(draw_hair_layer(&mut b, &a, &f, &input, &mut st, &mut pk, &mut body, &mut out).unwrap());
        assert_eq!(cells, 15, "one figure per visible style");
        assert!(b.sprites().len() - before >= 30, "a back and a hair per cell at least: {}", b.sprites().len() - before);
        assert!(!out.events.iter().any(|e| matches!(e, crate::hair_window::HairEvent::CloseWindow)), "an open window stays open");
    }
}
