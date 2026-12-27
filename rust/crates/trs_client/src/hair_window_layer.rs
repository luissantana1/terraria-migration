//! Plan 72, 10a.7 item B (hair window, layer 21, 2600-2605): drives `npc_chat_layers::draw_hair_layer` from the host's hair
//! feed (kind 0x89, `host_link::HostHairFeed`) and the snapshot's player, and turns the window's events into the hair records
//! (kinds 16 and 17, `senders::HairSender`). The window opens when the host's `Main.hairWindow` is set (the NPC choice of the
//! tailor runs on the host, kind 27); the client draws it and sends its clicks.
//!
//! The gate and the purse are the facts of [`HairFacts`] (plan 72, "10a.7 follow-up", item 3a and 3b): the chat text, the chest,
//! the shop and the talk NPC come from the snapshot (`UiSection`, `ContainerSection`), the tailor check is the talk NPC's type
//! (353, `NPCID.Stylist`), the purse is `Player.BuyItem`'s `CoinsCombineStacks` over the inventory's coins and the side block's
//! four bank totals. The guide craft menu is the host's flag (the dresser feed). The client's `playerInventory` is not a client
//! state yet (the inventory toggle is not wired), so it is false. The hair offset of the grid cells is zero (owed), and the body
//! preview is drawn by the caller's body closure (see `main.rs`).

use trs_render::ui::{UiBatch, UiError};
use trs_ui::draw::Assets;
use trs_ui::hair_window::{open_hair_window, HairEvent, HairGate, HairMouse, HairOut, HairState, ScrollIn, WindowCloseIn};
use trs_ui::hair_window_buy::BuyIn;
use trs_ui::hair_window::HairError;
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

/// The gate, the tailor check and the purse of the window (vanilla `DrawHairWindow`'s gate, `CancelHairWindow`'s tailor check and
/// `Player.BuyItem`'s coin check). Built from the snapshot by [`hair_facts`] each frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HairFacts {
    /// `Main.npcChatText != ""`.
    pub npc_chat_text_set: bool,
    /// `Main.playerInventory` (client state; false until the client's inventory toggle is wired).
    pub player_inventory: bool,
    /// `player.chest != -1`.
    pub chest_open: bool,
    /// `Main.npcShop != 0`.
    pub npc_shop_open: bool,
    /// `player.talkNPC != -1`.
    pub talk_npc_set: bool,
    /// `Main.InGuideCraftMenu` (the host's flag, from the dresser feed).
    pub in_guide_craft_menu: bool,
    /// `talkNPC > -1 && npc[talkNPC].type == 353` (`NPCID.Stylist`).
    pub talk_npc_is_tailor: bool,
    /// The purse: `Utils.CoinsCombineStacks` of `Utils.CoinsCount(inventory, 58, 57, 56, 55, 54)` and the four banks' counts.
    pub purse: i64,
}

/// `NPCID.Stylist` (pristine `NPCID.cs` 11777).
pub const NPC_STYLIST: i32 = 353;

/// `Utils.CoinsCombineStacks` (pristine `Utils.cs` 1097): the sum, capped at 9999999999 (the cap is returned as is).
pub fn coins_combine(counts: &[i64]) -> i64 {
    let mut num = 0i64;
    for &c in counts {
        num += c;
        if num >= 9_999_999_999 {
            return 9_999_999_999;
        }
    }
    num
}

/// The purse (`BuyItem`'s sum): the inventory's coins over rows 0..=53 (the coin slots 54..=58 are not counted, the mouse
/// item is row 58 and is in the ignore list), then the four banks' totals (the side block's `bank_coins`, `CoinsCount` of each).
pub fn purse_total(inventory: &[terraria_rs::item_record::ItemRecord], bank_coins: [i64; 4]) -> i64 {
    let inv = terraria_rs::item_sorting::coins_count(inventory, &[54, 55, 56, 57, 58]);
    let mut counts = vec![inv];
    counts.extend(bank_coins);
    coins_combine(&counts)
}

/// The window's facts from the snapshot (and the side block's bank totals, the host's dresser flag for the guide craft menu).
/// Without a local player (talk NPC -1, chest -1) the gate reads the closed values, as the snapshot does.
pub fn hair_facts(snap: &terraria_rs::sim::snapshot::Snapshot, bank_coins: [i64; 4], in_guide_craft_menu: bool) -> HairFacts {
    let inventory: Vec<terraria_rs::item_record::ItemRecord> = match crate::item_inputs::item_table(&snap.items, snap.item_owner) {
        Ok(t) => t.inventory.iter().map(|s| s.item).collect(),
        Err(_) => Vec::new(),
    };
    let talk_npc_set = snap.ui.talk_npc != -1;
    HairFacts {
        npc_chat_text_set: !snap.ui.npc_chat_text.bytes.is_empty(),
        player_inventory: false,
        chest_open: snap.ui.chest != -1,
        npc_shop_open: snap.container.npc_shop != 0,
        talk_npc_set,
        in_guide_craft_menu,
        talk_npc_is_tailor: talk_npc_set && crate::chat_frame::talk_npc_type(snap, snap.ui.talk_npc) == NPC_STYLIST,
        purse: purse_total(&inventory, bank_coins),
    }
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
    /// `Main.DiscoR/G/B` and `Main.gFade` (plan 72, 10a.7 follow-up item 3f: the host's visual state).
    pub disco: [i32; 3],
    pub g_fade: u8,
}

/// Draws the window for one frame and returns the hair records of its events (kinds 16 and 17), in event order.
/// Nothing is drawn while the host's window is closed (`feed` None or its flag clear).
/// The three head sheets of skin variant 0 (`Players[0, 0..2]`, `player_sheet_name`): the figure of each hair cell (vanilla
/// Main.cs 45046-45050). `None` for a sheet not loaded yet (the cell's head is then skipped).
pub type HeadSheets = [Option<(trs_render::TextureId, (i32, i32))>; 3];

/// One hair cell's head: `Players[0, 0]` tinted with the skin, `Players[0, 1]` white, `Players[0, 2]` tinted with the eyes; each
/// the hair's width by 56 pixels at the cell's position (`spriteBatch.Draw` with the default origin, scale 1).
fn draw_cell_head(batch: &mut UiBatch, cell: &trs_ui::hair_window_grid::CellBody, heads: &HeadSheets) -> Result<(), HairError> {
    let tints = [cell.skin, [255, 255, 255, 255], cell.eye];
    for (k, head) in heads.iter().enumerate() {
        let Some((tex, (w, h))) = *head else { continue };
        batch.draw_at(trs_ui::draw::from_renderer(tex), [w as u32, h as u32], Some([0, 0, cell.hair_width, 56]), cell.pos, tints[k], 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    }
    Ok(())
}

pub fn draw_frame(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    client: &mut HairClient,
    feed: Option<&HostHairFeed>,
    player: HairPlayer,
    screen: HairScreen,
    labels: &HairLabels,
    facts: &HairFacts,
    heads: &HeadSheets,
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
    let gate = HairGate {
        npc_chat_text_empty: !facts.npc_chat_text_set,
        player_inventory: facts.player_inventory,
        chest_open: facts.chest_open,
        npc_shop_open: facts.npc_shop_open,
        talk_npc_none: !facts.talk_npc_set,
        in_guide_craft_menu: facts.in_guide_craft_menu,
    };
    let close = WindowCloseIn { hair_window_open: open, talk_npc_is_tailor: facts.talk_npc_is_tailor };
    let no_offset = |_: i32| [0.0f32, 0.0f32];
    let words = NurseWords { inter15: &labels.inter[0], inter16: &labels.inter[1], inter17: &labels.inter[2], inter18: &labels.inter[3] };
    let input = HairLayerIn {
        hair_window_open: open,
        gate,
        close,
        screen_w: screen.width,
        screen_h: screen.height,
        scroll: ScrollIn { mouse, screen_point: screen.mouse, wheel_delta: crate::wheel::delta(), count: feed.unlocks.len() as i32 },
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
            purse: facts.purse,
            g_fade: screen.g_fade,
            disco: screen.disco,
        },
        picker: PickerIn { mouse, hair_color: player.hair_color, block_mouse: false },
        grid: GridIn { mouse, hair: player.hair, available: &feed.unlocks, skin: player.skin, eye: player.eye, hair_offset: &no_offset },
    };
    let mut body = |b: &mut UiBatch, _: &Assets, cell: &trs_ui::hair_window_grid::CellBody| draw_cell_head(b, cell, heads);
    let mut sender = client.sender.take().unwrap_or_else(|| HairSender::new(player.hair, player.hair_color));
    let drawn = draw_hair_layer(batch, assets, fonts, &input, &mut client.state, &mut client.picker, &mut body, &mut out);
    let _ = drawn;
    // The facts word the host re-checks (`hair_cmd::hair_verdict`): the window, the tailor, the gate (no chat text, no inventory,
    // no guide craft menu; the chest and the shop the host reads itself) and the style list.
    let word = HairWord {
        window_open: open,
        stylist: facts.talk_npc_is_tailor,
        style_available: feed.unlocks.contains(&player.hair),
        gate_clear: !facts.npc_chat_text_set && !facts.player_inventory && !facts.in_guide_craft_menu,
        buy_click: false,
    };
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

#[cfg(test)]
mod facts_tests {
    use super::*;
    use terraria_rs::item_record::ItemRecord;

    fn coin(ty: i32, stack: i32) -> ItemRecord {
        ItemRecord { type_: ty, stack, ..ItemRecord::default() }
    }

    /// `Utils.CoinsCount` ignores the slots 54..=58 and sums copper, silver, gold and platinum; the banks come in as totals.
    #[test]
    fn the_purse_is_the_inventory_coins_outside_54_to_58_plus_the_four_banks() {
        let mut inv = vec![ItemRecord::default(); 59];
        inv[0] = coin(74, 2); // 2 platinum
        inv[10] = coin(72, 5); // 5 silver (500)
        inv[54] = coin(73, 9); // a coin in the coin slot: not counted
        inv[58] = coin(71, 99); // the mouse slot: not counted
        assert_eq!(purse_total(&inv, [10_000, 0, 0, 0]), 2_000_000 + 500 + 10_000);
    }

    /// `CoinsCombineStacks` caps at 9999999999 and returns the cap as it is.
    #[test]
    fn the_purse_caps_at_the_combine_limit() {
        let mut inv = vec![ItemRecord::default(); 59];
        inv[0] = coin(74, 10_000); // 10^10 copper-equivalent
        assert_eq!(purse_total(&inv, [0; 4]), 9_999_999_999);
        assert_eq!(coins_combine(&[1, 2, 3]), 6);
    }

    /// `NPCID.Stylist` is 353 (pristine NPCID.cs 11777).
    #[test]
    fn the_tailor_is_npc_type_353() {
        assert_eq!(NPC_STYLIST, 353);
    }
}
