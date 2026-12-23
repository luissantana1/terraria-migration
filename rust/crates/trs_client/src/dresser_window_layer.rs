//! Plan 72, 10a.7 item C (dresser window, layer 22, 2800-2813): drives `npc_chat_layers::draw_dresser_layer` from the host's dresser
//! feed (kind 0x8A, `host_link::HostDresserFeed`) and the snapshot's local player, and turns the window's commit into the dresser
//! record (kind 18, `senders::dresser_from_out`). The window opens on the host (the tile-209 use, Player.cs), so the client
//! follows the host's `clothesWindow` flag.
//!
//! The voice colour is `PlayerVoiceID.Sets.Colors[voiceVariant]` (`trs_ui::creation_voice::voice_color`, the feed's voice variant;
//! plan 72, "10a.7 follow-up" item 3d). The pitch only moves the slider (the body reads it). The gate's inputs come from the feed
//! (the gate is the host's flags, so they are current). The body preview is drawn by the caller's body closure (item 3c).

use trs_render::ui::UiBatch;
use trs_ui::draw::Assets;
use terraria_rs::player::dresser_cmd::DresserWord;
use trs_ui::dresser_window::{open_clothes_window, DresserAppearance, DresserCommit, DresserEvent, DresserGate, DresserIn, DresserOut, DresserState};
use trs_ui::hair_window::{HairError, HairMouse};
use trs_ui::npc_chat_layers::draw_dresser_layer;
use trs_ui::picker_state::PickerState;
use trs_ui::textdraw::TextFonts;

use crate::hair_window_layer::{HairLabels, HairScreen};
use crate::host_link::HostDresserFeed;
use terraria_rs::player::PlayerLocalCommand;

/// The window's client state: the dresser state, the picker, and whether the window was open last frame.
#[derive(Default)]
pub struct DresserClient {
    pub state: DresserState,
    pub picker: PickerState,
    pub was_open: bool,
    /// The colours and the voice pitch as edited here (plan 72 10b-13): the host has them one or two frames later.
    edited: Option<(trs_ui::dresser_window::ClothesColors, f32)>,
    /// This frame's client action frame for the host (`town_client::clothes_action`).
    pub action: Option<Vec<u8>>,
}

/// The snapshot's local player facts the dresser reads (the colours and the skin variant; the snapshot carries them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DresserPlayer {
    pub shirt: [u8; 4],
    pub under_shirt: [u8; 4],
    pub pants: [u8; 4],
    pub shoe: [u8; 4],
    pub eye: [u8; 4],
    pub skin: [u8; 4],
    pub skin_variant: i32,
    pub hair: i32,
    pub hair_color: [u8; 4],
}

/// Draws the dresser for one frame and returns its commit record (kind 18) if the window committed this frame.
pub fn draw_frame(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    client: &mut DresserClient,
    feed: Option<&HostDresserFeed>,
    player: DresserPlayer,
    screen: HairScreen,
    labels: &HairLabels,
    preview: &mut dyn FnMut(&trs_ui::dresser_window::DresserDummy) -> Vec<crate::players::PreviewQuad>,
) -> Result<Option<PlayerLocalCommand>, HairError> {
    let Some(feed) = feed else {
        client.was_open = false;
        return Ok(None);
    };
    let opening = feed.window_open && !client.was_open;
    client.was_open = feed.window_open;
    if !feed.window_open {
        return Ok(None);
    }
    let (cols, pitch) = *match (&mut client.edited, opening) {
        (Some(e), false) => e,
        (e, _) => e.insert(([player.shirt, player.under_shirt, player.pants, player.shoe, player.eye, player.skin], feed.voice_pitch)),
    };
    let mouse = HairMouse { x: screen.mouse[0], y: screen.mouse[1], left: screen.mouse_left, left_release: screen.mouse_left_release };
    let input = DresserIn {
        mouse,
        gate: DresserGate {
            npc_chat_text_set: feed.npc_chat_text_set,
            player_inventory: feed.player_inventory,
            chest_open: feed.chest_open,
            npc_shop_open: feed.npc_shop_open,
            talk_npc_set: feed.talk_npc_set,
            in_guide_craft_menu: feed.in_guide_craft_menu,
        },
        in_range: feed.in_range,
        dresser_active: feed.dresser_active,
        window_open: true,
        ignore_mouse_interface: false,
        screen_w: screen.width,
        screen_h: screen.height,
        player: DresserAppearance {
            shirt: cols[0],
            under_shirt: cols[1],
            pants: cols[2],
            shoe: cols[3],
            eye: cols[4],
            skin: cols[5],
            skin_variant: player.skin_variant,
            voice_variant: feed.voice_variant,
            voice_pitch: pitch,
            male: feed.male,
            hair: player.hair,
            hair_color: player.hair_color,
        },
        mouse_text_color: screen.mouse_text_color,
        change: &labels.change,
        cancel: &labels.cancel,
        block_mouse: false,
    };
    if opening {
        // The host opened the window: the client keeps the old values the Change button compares with (the host saved its own).
        open_clothes_window(&mut client.state, &mut client.picker, false, &input.player, &mut DresserOut::default());
    }
    // The dummy's body (vanilla `PlayerRenderer.DrawPlayer(dresserInterfaceDummy)` at the box): the player body's quads, replayed here.
    let mut body = |b: &mut UiBatch, _: &Assets, d: &trs_ui::dresser_window::DresserDummy, pos: [f32; 2]| -> Result<(), HairError> {
        let quads = preview(d);
        crate::players::draw_quads(b, &quads, pos)?;
        Ok(())
    };
    let mut out = DresserOut::default();
    let voice = trs_ui::creation_voice::voice_color(feed.voice_variant);
    draw_dresser_layer(batch, assets, fonts, &input, &mut client.state, &mut client.picker, voice, &mut body, &mut out)?;
    client.action = crate::town_client::clothes_action(&out, &cols, pitch);
    let edited = client.edited.as_mut().expect("set above");
    let mut voice_variant = feed.voice_variant;
    for e in &out.events {
        match e {
            DresserEvent::SetClothesColor { index, color } => edited.0[usize::from(*index)] = *color,
            DresserEvent::SetVoicePitch(p) => edited.1 = *p,
            // `Main.CycleVoiceStyle(player, 1)`: the host cycles before it plays the sample, which names the new voice.
            DresserEvent::CycleVoiceStyle { step } => {
                let order = trs_ui::creation_voice::VOICE_VARIANT_ORDER;
                let at = order.iter().position(|v| *v == voice_variant).unwrap_or(0) as i32;
                voice_variant = order[(at + step).rem_euclid(order.len() as i32) as usize];
            }
            _ => {}
        }
    }
    let word = commit_word(&out);
    Ok(trs_client_dresser_record(&out, voice_variant, word))
}

/// The facts word of this frame's commit: the entry declines a Change or a voice sample without its click bit.
fn commit_word(out: &DresserOut) -> DresserWord {
    let did = |c: DresserCommit| out.events.iter().any(|e| matches!(e, DresserEvent::Commit(d) if *d == c));
    DresserWord { window_open: true, gate_clear: true, click_save: did(DresserCommit::Save), sample_click: did(DresserCommit::Sample), ..DresserWord::default() }
}

fn trs_client_dresser_record(out: &DresserOut, voice_variant: i32, word: DresserWord) -> Option<PlayerLocalCommand> {
    crate::senders::dresser_from_out(out, voice_variant, word)
}

#[cfg(test)]
mod voice_colour_tests {
    /// `PlayerVoiceID.Sets.Colors` (pristine `ID/PlayerVoiceID.cs` 11): white, then CornflowerBlue, HotPink and LimeGreen for 1-3.
    #[test]
    fn the_voice_colour_follows_the_voice_variant() {
        use trs_ui::creation_voice::voice_color;
        assert_eq!(voice_color(0), [255, 255, 255, 255]);
        assert_eq!(voice_color(1), [100, 149, 237, 255]);
        assert_eq!(voice_color(2), [255, 105, 180, 255]);
        assert_eq!(voice_color(3), [50, 205, 50, 255]);
    }
}

#[cfg(test)]
mod commit_tests {
    use super::*;
    use terraria_rs::player::dresser_cmd::{dresser_verdict, DresserFacts, DresserVerdict};

    /// What the client sends is what the entry accepts, for each commit.
    #[test]
    fn the_entry_accepts_each_commit() {
        for (c, want) in [(DresserCommit::Save, DresserVerdict::Save), (DresserCommit::Cancel, DresserVerdict::Cancel), (DresserCommit::Sample, DresserVerdict::Sample)] {
            let out = DresserOut { events: vec![DresserEvent::Commit(c)], ..Default::default() };
            let rec = trs_client_dresser_record(&out, 2, commit_word(&out)).unwrap();
            let f = DresserFacts { selector: rec.ints[0], voice: rec.ints[1], word: DresserWord::decode(rec.ints[2]), net_mode: 0 };
            assert_eq!(dresser_verdict(&f), want);
        }
    }
}
