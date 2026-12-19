//! Plan 72, 10a.7 item B (hair window, layer 21, 2600-2605): drives `npc_chat_layers::draw_hair_layer` from the host's hair
//! feed (kind 0x89, `host_link::HostHairFeed`) and the snapshot's player, and turns the window's events into the hair records
//! (kinds 16 and 17, `senders::HairSender`). The window opens when the host's `Main.hairWindow` is set (the NPC choice of the
//! tailor runs on the host, kind 27); the client draws it and sends its clicks.
//!
//! Inputs not wired yet (named here, owed): the gate's inventory, chest, shop and talk flags (the snapshot's UI section does not
//! carry them here: the gate is open), the tailor check (`talkNPC` is the tailor), the purse for `buy_affordable` (false: no
//! purchase is sent until the coin total is wired), the hair offset of the grid cells (zero), and the body preview (not drawn).

use trs_render::ui::{UiBatch, UiError};
use trs_ui::draw::Assets;
use trs_ui::hair_window::{open_hair_window, HairEvent, HairGate, HairMouse, HairOut, HairState, ScrollIn, WindowCloseIn};
use trs_ui::hair_window_buy::BuyIn;
use trs_ui::hair_window_grid::GridIn;
use trs_ui::hair_window_picker::PickerIn;
use trs_ui::npc_chat_layers::{draw_hair_layer, HairLayerIn};
use trs_ui::npc_chat_portrait::NurseWords;
use trs_ui::picker_state::PickerState;
use trs_ui::textdraw::TextFonts;

use crate::host_link::HostHairFeed;
use crate::senders::HairSender;
use terraria_rs::player::hair_cmd::HairWord;
use terraria_rs::player::PlayerLocalCommand;

/// The window's client state: the hair state, the picker, the sender of the hair records, and whether the window was open last frame.
#[derive(Default)]
pub struct HairClient {
    pub state: HairState,
    pub picker: PickerState,
    pub sender: Option<HairSender>,
    pub was_open: bool,
}

/// The labels of the window (`GameUI.BuyWithValue`, `GameUI.Buy`, `GameUI.Cancel`, and `Lang.inter[15..18]`, the coin words).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HairLabels {
    /// `GameUI.Change` (the dresser's save button).
    pub change: String,
    pub buy_with_value: String,
    pub buy: String,
    pub cancel: String,
    pub inter: [String; 4],
}

/// The snapshot facts the window reads at the frame start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HairPlayer {
    pub hair: i32,
    pub hair_color: [u8; 4],
    pub skin: [u8; 4],
    pub eye: [u8; 4],
}

/// The frame's screen and mouse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HairScreen {
    pub width: i32,
    pub height: i32,
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub mouse_text_color: u8,
}

/// Draws the window for one frame and returns the hair records of its events (kinds 16 and 17), in event order.
/// Nothing is drawn while the host's window is closed (`feed` None or its flag clear).
pub fn draw_frame(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    client: &mut HairClient,
    feed: Option<&HostHairFeed>,
    player: HairPlayer,
    screen: HairScreen,
    labels: &HairLabels,
) -> Result<Vec<PlayerLocalCommand>, UiError> {
    let open = feed.is_some_and(|f| f.hair_window);
    let Some(feed) = feed else {
        client.was_open = false;
        return Ok(Vec::new());
    };
    let mut out = HairOut::default();
    if open && !client.was_open {
        open_hair_window(&mut client.state, &mut client.picker, player.hair, player.hair_color, &mut out);
        client.sender = Some(HairSender::new(player.hair, player.hair_color));
    }
    client.was_open = open;
    if !open {
        return Ok(Vec::new());
    }
    let mouse = HairMouse { x: screen.mouse[0], y: screen.mouse[1], left: screen.mouse_left, left_release: screen.mouse_left_release };
    let gate = HairGate { npc_chat_text_empty: true, player_inventory: false, chest_open: false, npc_shop_open: false, talk_npc_none: false, in_guide_craft_menu: false };
    let close = WindowCloseIn { hair_window_open: open, talk_npc_is_tailor: false };
    let no_offset = |_: i32| [0.0f32, 0.0f32];
    let words = NurseWords { inter15: &labels.inter[0], inter16: &labels.inter[1], inter17: &labels.inter[2], inter18: &labels.inter[3] };
    let input = HairLayerIn {
        hair_window_open: open,
        gate,
        close,
        screen_w: screen.width,
        screen_h: screen.height,
        scroll: ScrollIn { mouse, screen_point: screen.mouse, wheel_delta: 0, count: feed.unlocks.len() as i32 },
        buy: BuyIn {
            mouse,
            close,
            hair: player.hair,
            hair_color: player.hair_color,
            discount_available: feed.discount_available,
            price_adjust: feed.price_adjust,
            mouse_text_color: screen.mouse_text_color,
            buy_with_value: &labels.buy_with_value,
            buy: &labels.buy,
            cancel: &labels.cancel,
            words,
            buy_affordable: false,
            g_fade: 255,
            disco: [0; 3],
        },
        picker: PickerIn { mouse, hair_color: player.hair_color, block_mouse: false },
        grid: GridIn { mouse, hair: player.hair, available: &feed.unlocks, skin: player.skin, eye: player.eye, hair_offset: &no_offset },
    };
    let mut body = |_: &mut UiBatch, _: &Assets, _: &trs_ui::hair_window_grid::CellBody| Ok(());
    let mut sender = client.sender.take().unwrap_or_else(|| HairSender::new(player.hair, player.hair_color));
    let drawn = draw_hair_layer(batch, assets, fonts, &input, &mut client.state, &mut client.picker, &mut body, &mut out);
    let _ = drawn;
    let word = HairWord { window_open: open, stylist: true, style_available: feed.unlocks.contains(&player.hair), gate_clear: true, buy_click: false };
    let mut records = Vec::new();
    for ev in &out.events {
        if let Some(rec) = sender.on_event(ev, word) {
            records.push(rec);
        }
        if matches!(ev, HairEvent::CloseWindow) {
            client.was_open = false;
        }
    }
    client.sender = Some(sender);
    Ok(records)
}
