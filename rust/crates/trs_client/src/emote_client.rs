//! Plan 72, 10a.9c: the emote menu on the native client (`GameContent/UI/States/UIEmotesMenu.cs`, `UI/IngameFancyUI.cs`).
//!
//! What this module does: the menu is built on each open (vanilla's `new UIEmotesMenu()` in `Main.DrawEmoteBubblesButton`,
//! `Main.cs` 43296-43307: `SetTalkNPC(-1)`, sound 12, `IngameFancyUI.OpenUIState`), its lists follow the world's flags
//! ([`unlocks_from_flags`]), its hovers and clicks run the trs_ui model (`trs_ui::emote_menu`), a pick is an out event
//! (`EmoteMenuOut::PickEmote`, which the caller turns into command kind 20 through `senders::emote_pick_from_out`), and both
//! the pick and the back button close the menu with sound 11 (`IngameFancyUI.Close()`, not quiet).
//!
//! What it does NOT do (named; see plan 72 "10a.9c status"): the group titles and the hover text are drawn with the title
//! font and size of this module's choice (vanilla's exact text layout is owed); the panel and the back button's borders are
//! approximated with one-pixel rectangles (the art of `UIPanel` is owed); the hover text is returned as `mouse_text` and not
//! drawn (the mouse text layer is not in the fancy path); the gamepad link points are not set (step 9); the close does not run
//! `LocalPlayer.releaseInventory = false`; the `Main.menuMode = 0` of the back button is not applied (the client has no menu mode
//! in game); the two downed flags `downedSlimeKing` and `downedFishron` are not in the snapshot, so they read false.
//!
//! The menu's fancy state is shared with the bestiary (layer 12 draws one state at a time); the caller checks both.

use trs_render::ui::{UiBatch, UiError};
use trs_ui::draw::{draw_tree, Assets, DrawInput};
use trs_ui::emote_menu::{self, EmoteMenuNodes, EmoteMenuOut, EmoteMenuState, EmoteUnlocks, BACK_TEXT_SCALE};
use trs_ui::ingame::{IngameFancyUI, IngameHost};
use trs_ui::list;
use trs_ui::style::Rect;
use trs_ui::textdraw::{self, FontId, TextFonts, TextInput};
use trs_ui::tree::{ElementTree, NodeId};
use trs_ui::user_interface::FrameInput;
use trs_ui::widgets;

use terraria_rs::sim::snapshot::{SNAP_EVENT_DD2_DOWNED_ANY, SNAP_EVENT_HARD_MODE};

use crate::audio_adapt::ui_sound;
use crate::bestiary_client::IngameState;
use crate::sound_effects::FxSound;

/// `SoundEngine.PlaySound(12)`: the emote button's click (`Main.cs` 43299) and the hovers (`EmoteButton.MouseOver`).
pub const SOUND_BUTTON: i32 = 12;
/// `SoundEngine.PlaySound(11)`: `IngameFancyUI.Close()` (not quiet): the pick (`EmoteButton.LeftClick`) and the back button.
pub const SOUND_CANCEL: i32 = 11;
/// The emote sheet (`TextureAssets.Extra[48]`, `EmoteBubble`'s sheet; the same name as `effects.rs`).
pub const EMOTE_SHEET: &str = "Images/Extra_48";

/// The world flags of the emote lists, from the snapshot's event flags (`WorldSnap::event_flags`). The bit numbers are the
/// snapshot's (`terraria_rs::sim::snapshot`, the `NPC.downedX` list from bit 11, and `SNAP_EVENT_HARD_MODE` 3,
/// `SNAP_EVENT_DD2_DOWNED_ANY` 10). `downedSlimeKing` and `downedFishron` have no bit (named gap): false.
pub fn unlocks_from_flags(flags: u64) -> EmoteUnlocks {
    let bit = |n: u32| flags & (1u64 << n) != 0;
    EmoteUnlocks {
        downed_boss1: bit(11),
        downed_boss2: bit(12),
        downed_boss3: bit(13),
        downed_queen_bee: bit(14),
        downed_mech1: bit(16),
        downed_mech2: bit(17),
        downed_mech3: bit(18),
        downed_plant: bit(19),
        downed_golem: bit(20),
        downed_ancient_cultist: bit(21),
        downed_moonlord: bit(22),
        downed_goblins: bit(23),
        downed_frost: bit(24),
        downed_pirates: bit(25),
        downed_martians: bit(26),
        downed_halloween_king: bit(27),
        downed_halloween_tree: bit(28),
        downed_christmas_ice_queen: bit(29),
        downed_christmas_santank: bit(30),
        downed_christmas_tree: bit(31),
        downed_empress: bit(32),
        downed_queen_slime: bit(33),
        downed_deerclops: bit(34),
        hard_mode: bit(SNAP_EVENT_HARD_MODE.trailing_zeros()),
        dd2_invasion_any_difficulty: flags & SNAP_EVENT_DD2_DOWNED_ANY != 0,
        downed_slime_king: false,
        downed_fishron: false,
    }
}

/// The open menu: its element tree (the scrollbar and the list come from `trs_ui`), its nodes and its hover state.
struct OpenMenu {
    tree: ElementTree,
    root: NodeId,
    nodes: EmoteMenuNodes,
    state: EmoteMenuState,
    sheet: [i32; 2],
}

/// The client's emote menu: the menu (while open), the shared fancy state and the host values it reads, the queued sounds.
#[derive(Default)]
pub struct EmoteClient {
    menu: Option<OpenMenu>,
    fancy: IngameFancyUI,
    host: IngameState,
    fx: Vec<FxSound>,
    /// The hovered emote's text (`"/" + EmojiName`), this frame, for the mouse text (not drawn yet, see the module doc).
    pub mouse_text: Option<String>,
}

fn contains(r: Rect, p: [f32; 2]) -> bool {
    p[0] >= r.x as f32 && p[0] < (r.x + r.width) as f32 && p[1] >= r.y as f32 && p[1] < (r.y + r.height) as f32
}

fn white() -> [u8; 4] {
    [255, 255, 255, 255]
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

impl EmoteClient {
    /// Whether the emote menu is the open fancy UI state.
    pub fn is_open(&self) -> bool {
        self.menu.is_some()
    }

    /// The effect sounds queued since the last call, taken (the window queues them on the audio driver).
    pub fn take_fx(&mut self) -> Vec<FxSound> {
        std::mem::take(&mut self.fx)
    }

    /// The emote button's click (`DrawEmoteBubblesButton`): `SetTalkNPC(-1)`, the chat text cleared, sound 12, then the open
    /// with the menu built from `unlocks`. `sheet` is the emote sheet's size (`Images/Extra_48`).
    pub fn open_from_button(&mut self, screen: [f32; 2], ui_scale: f32, assets: &Assets, unlocks: &EmoteUnlocks, sheet: [i32; 2]) {
        self.host.end_npc_talk();
        self.host.sounds.push(SOUND_BUTTON);
        self.drain_sounds();
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("EmotesRoot");
        let groups = emote_menu::emote_groups(unlocks);
        // `build` runs `OnActivate` (the top offset for the in-game menu, 120); `Recalculate` then appends the scrollbar when
        // the list overflows (`sync_scrollbar`), and the second recalculate lays it out.
        let (mut nodes, state) = emote_menu::build(&mut tree, assets, root, &groups, sheet, false);
        tree.recalculate(root);
        emote_menu::sync_scrollbar(&mut tree, &mut nodes);
        tree.recalculate(root);
        self.fancy.open_ui_state(&mut self.host, true);
        self.menu = Some(OpenMenu { tree, root, nodes, state, sheet });
        self.drain_sounds();
    }

    /// Plan 72, 10a.9 decision 4: the Escape press's close (`ToggleInv` on the fancy UI, the same close as the back button).
    pub fn escape_close(&mut self) {
        if self.is_open() {
            self.close();
        }
    }

    /// `IngameFancyUI.Close()` for the emote menu: the fancy flag clear, sound 11, the menu dropped. The close never sets
    /// `Main.playerInventory` (`Close` skips it for the emote menu, `IngameFancyUI.cs` 169-181).
    fn close(&mut self) {
        self.host.fancy_ui = false;
        self.host.sounds.push(SOUND_CANCEL);
        self.drain_sounds();
        self.menu = None;
        self.mouse_text = None;
    }

    /// Moves the queued sounds into the effect queue (the defaults of `ui_sound`).
    fn drain_sounds(&mut self) {
        self.fx.extend(self.host.sounds.drain(..).map(|id| FxSound::Legacy(ui_sound(id))));
    }

    /// The button centres of the open menu (emote id, centre) and the back button's centre: for the tests and the layout check.
    pub fn centres(&self) -> (Vec<(i32, [f32; 2])>, [f32; 2]) {
        let Some(m) = self.menu.as_ref() else { return (Vec::new(), [0.0; 2]) };
        let buttons = m
            .nodes
            .emotes
            .iter()
            .map(|&(node, id, _)| {
                let d = m.tree.dimensions(node);
                (id, [d.x + d.width / 2.0, d.y + d.height / 2.0])
            })
            .collect();
        let b = m.tree.dimensions(m.nodes.back);
        (buttons, [b.x + b.width / 2.0, b.y + b.height / 2.0])
    }

    /// The Fancy UI's update for this frame (`IngameFancyUI.Update` for the emote state): the list's scrollbar, the button
    /// hovers and clicks, the back button. Returns the out events; a pick is `EmoteMenuOut::PickEmote` (the caller sends it
    /// with `senders::emote_pick_from_out`, `window_open` true, as the menu is open when `MakeLocalPlayerEmote` runs).
    /// The menu is closed by a pick or the back button, before this returns.
    pub fn update(&mut self, mouse: [f32; 2], left: bool, left_release: bool, lookup: &dyn Fn(&str) -> String) -> Vec<EmoteMenuOut> {
        self.mouse_text = None;
        let Some(m) = self.menu.as_mut() else { return Vec::new() };
        let frame = FrameInput { mouse, left, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: false, ignore_mouse_interface: false };
        widgets::update_tree(&mut m.tree, m.nodes.scrollbar, &frame);
        list::update_scrollbar(&mut m.tree, m.nodes.list);
        m.tree.recalculate(m.root);

        let list_rect = m.tree.dimensions(m.nodes.list).to_rectangle();
        let inside_list = contains(list_rect, mouse);
        let mut outs = Vec::new();
        let mut hovered_id = None;
        for (i, &(node, id, _)) in m.nodes.emotes.iter().enumerate() {
            let over = inside_list && contains(m.tree.dimensions(node).to_rectangle(), mouse);
            let b = &mut m.state.buttons[i];
            emote_menu::update_button(b);
            if over && !b.hovered {
                outs.extend(emote_menu::button_mouse_over(b));
            } else if !over && b.hovered {
                emote_menu::button_mouse_out(b);
            }
            if over {
                hovered_id = Some(id);
                if left_release {
                    outs.extend(emote_menu::button_left_click(id));
                    break;
                }
            }
        }
        if let Some(id) = hovered_id {
            self.mouse_text = Some(emote_menu::hover_text(id, lookup));
        }

        let picked_or_closed = outs.iter().any(|o| matches!(o, EmoteMenuOut::PickEmote { .. } | EmoteMenuOut::CloseFancyUi));
        if !picked_or_closed {
            let back = m.tree.dimensions(m.nodes.back).to_rectangle();
            let over_back = contains(back, mouse);
            if over_back && !m.state.back_hovered {
                outs.extend(emote_menu::back_mouse_over(&mut m.state));
            } else if !over_back && m.state.back_hovered {
                emote_menu::back_mouse_out(&mut m.state);
            }
            if over_back && left_release {
                outs.extend(emote_menu::back_left_click());
            }
        }

        // The sounds are played in order; the close ends the menu (the pick's `IngameFancyUI.Close`, the back's `Close`).
        let mut closes = false;
        for o in &outs {
            match o {
                EmoteMenuOut::Sound(id) => self.fx.push(FxSound::Legacy(ui_sound(*id as i32))),
                EmoteMenuOut::CloseFancyUi => closes = true,
                EmoteMenuOut::PickEmote { .. } | EmoteMenuOut::SetMenuMode(_) => {}
            }
        }
        if closes {
            self.close();
        }
        outs.into_iter().filter(|o| !matches!(o, EmoteMenuOut::Sound(_))).collect()
    }

    /// The emote menu's draw (`UIEmotesMenu.Draw` and the buttons' `DrawSelf`), into the fancy layer's batch. The tree draws
    /// the scrollbar; the panel, the group titles, the emote sprites, the hover borders and the back button are drawn here.
    pub fn draw(&mut self, mouse: [f32; 2], left: bool, pulse: u8, fonts: &TextFonts, assets: &Assets, lookup: &dyn Fn(&str) -> String, batch: &mut UiBatch) -> Result<(), UiError> {
        let Some(m) = self.menu.as_mut() else { return Ok(()) };
        let d = emote_menu::draw(&m.tree, &m.nodes, &m.state, m.sheet);
        let px = assets.get("Images/UI/OnePixel");
        fill(batch, px, d.panel, d.panel_bg)?;
        let input = DrawInput {
            mouse,
            left,
            trigger_left: left,
            ignore_mouse_interface: false,
            using_gamepad: false,
            text: TextInput { pulse, mouse, glyph_time: 0.0 },
        };
        draw_tree(&mut m.tree, m.root, input, batch)?;
        let list_rect = m.tree.dimensions(m.nodes.list).to_rectangle();

        for g in &d.groups {
            if !contains(list_rect, [g.container.x as f32, g.container.y as f32]) {
                continue;
            }
            let text = utf16(&lookup(g.title_key));
            let size = textdraw::measure(fonts, FontId::MouseText, &text);
            let c = g.container;
            let pos = [c.x as f32 + c.width as f32 / 2.0, c.y as f32 + c.height as f32 / 2.0];
            textdraw::draw_string(batch, fonts, FontId::MouseText, &text, pos, white(), [size[0] / 2.0, size[1] / 2.0], [1.0, 1.0])?;
        }

        let sheet = assets.get(EMOTE_SHEET);
        for e in &d.emotes {
            if !contains(list_rect, e.pos) {
                continue;
            }
            if sheet.size != [0, 0] {
                batch.draw_at(sheet.id, sheet.size, Some(rect4(e.background)), e.pos, white(), 0.0, e.origin, [1.0, 1.0], 0, 0.0)?;
                batch.draw_at(sheet.id, sheet.size, Some(rect4(e.frame)), e.pos, white(), 0.0, e.origin, [1.0, 1.0], 0, 0.0)?;
            }
            // `EmoteButton.DrawSelf`'s border, approximated as a 2-pixel outline of the frame at `pos - 2` (art owed).
            let x = (e.pos[0] - e.origin[0] - 2.0) as i32;
            let y = (e.pos[1] - e.origin[1] - 2.0) as i32;
            let (w, h) = (e.frame.width, e.frame.height);
            outline(batch, px, [x, y, w, h], e.border_color)?;
        }

        fill(batch, px, d.back.rect, d.back.bg)?;
        outline(batch, px, [d.back.rect.x, d.back.rect.y, d.back.rect.width, d.back.rect.height], d.back.border)?;
        let label = utf16(&lookup(d.back.text_key));
        let size = textdraw::measure(fonts, FontId::MouseText, &label);
        let r = d.back.rect;
        let pos = [r.x as f32 + r.width as f32 / 2.0, r.y as f32 + r.height as f32 / 2.0];
        let s = BACK_TEXT_SCALE;
        textdraw::draw_string(batch, fonts, FontId::MouseText, &label, pos, white(), [size[0] / 2.0, size[1] / 2.0], [s, s])?;
        Ok(())
    }
}

fn rect4(r: Rect) -> [i32; 4] {
    [r.x, r.y, r.width, r.height]
}

/// A solid rectangle from the one-pixel texture.
fn fill(batch: &mut UiBatch, px: trs_ui::draw::Tex, r: Rect, color: [u8; 4]) -> Result<(), UiError> {
    batch.draw_rect(px.id, px.size, None, rect4(r), color)
}

/// A 2-pixel outline of `dst` (`[x, y, w, h]`).
fn outline(batch: &mut UiBatch, px: trs_ui::draw::Tex, dst: [i32; 4], color: [u8; 4]) -> Result<(), UiError> {
    let [x, y, w, h] = dst;
    batch.draw_rect(px.id, px.size, None, [x, y, w, 2], color)?;
    batch.draw_rect(px.id, px.size, None, [x, y + h - 2, w, 2], color)?;
    batch.draw_rect(px.id, px.size, None, [x, y, 2, h], color)?;
    batch.draw_rect(px.id, px.size, None, [x + w - 2, y, 2, h], color)
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::player::emote_cmd::EmoteWord;

    use terraria_rs::player::PLAYER_LOCAL_CMD_EMOTE_PICK;

    use crate::senders::emote_pick_from_out;

    /// A fixture sheet on the 36-pixel grid: 8 columns of 36 and `EMOTE_SHEET_VERTICAL_FRAMES` (39) rows of 36. The real
    /// `Images/Extra_48` size is not in the repo's tables (named in the status), so the tests size the sheet to the grid.
    const SHEET: [i32; 2] = [288, 1404];

    fn assets() -> Assets {
        let mut a = Assets::new();
        a.add("Images/UI/Scrollbar", 20, 16);
        a.add("Images/UI/ScrollbarInner", 20, 16);
        a.add("Images/UI/OnePixel", 1, 1);
        a
    }

    fn lookup(key: &str) -> String {
        format!("<{key}>")
    }

    fn sound(id: i32) -> FxSound {
        FxSound::Legacy(ui_sound(id))
    }

    /// Opens the menu with the default unlocks (the general, RPS, items, biomes, town NPC and critter lists are not all empty).
    fn open() -> EmoteClient {
        let mut c = EmoteClient::default();
        c.open_from_button([1280.0, 720.0], 1.0, &assets(), &EmoteUnlocks::default(), SHEET);
        c
    }

    #[test]
    fn the_button_opens_the_menu_with_sound_12_and_clears_the_talk_npc() {
        let mut c = open();
        assert!(c.is_open());
        assert!(c.host.fancy_ui, "OpenUIState sets inFancyUI");
        assert_eq!(c.host.talk_npc, -1, "SetTalkNPC(-1), Main.cs 43301");
        assert_eq!(c.take_fx(), vec![sound(SOUND_BUTTON)]);
    }

    #[test]
    fn the_first_group_is_general_with_its_28_ids_in_vanilla_order() {
        let c = open();
        let m = c.menu.as_ref().unwrap();
        assert_eq!(m.nodes.group_keys[0], "UI.EmoteCategoryGeneral");
        let general: Vec<i32> = m.nodes.emotes.iter().filter(|e| e.2 == 0).map(|e| e.1).collect();
        assert_eq!(general.len(), 29, "UIEmotesMenu.GetEmotesGeneral, C# list order (emote_menu::general)");
        assert_eq!(general[0], 0);
    }

    #[test]
    fn a_click_on_an_emote_picks_it_and_closes_with_sound_11_and_the_pick_is_kind_20() {
        let mut c = open();
        c.take_fx();
        let (buttons, _) = c.centres();
        let (id, at) = buttons[0];
        // Hover, then release on the button: the hover sound 12, the pick, then `IngameFancyUI.Close()` (sound 11).
        let outs = c.update(at, true, true, &lookup);
        assert_eq!(outs.len(), 2, "the pick, then the close (the close is not a command)");
        assert_eq!(outs[0], EmoteMenuOut::PickEmote { id });
        assert!(!c.is_open(), "the pick closes the menu");
        assert!(!c.host.fancy_ui);
        assert_eq!(c.take_fx(), vec![sound(SOUND_BUTTON), sound(SOUND_CANCEL)]);
        assert!(!c.host.player_inventory, "Close skips playerInventory for the emote menu (IngameFancyUI.cs 169-181)");
        let rec = emote_pick_from_out(&outs[0], true, &EmoteUnlocks::default()).expect("a pick is kind 20");
        // The record is packed: its fields are copied before they are compared.
        let (kind, ints) = (rec.kind, rec.ints);
        assert_eq!(kind, PLAYER_LOCAL_CMD_EMOTE_PICK);
        assert_eq!(ints[0], id);
        assert_eq!(EmoteWord::decode(ints[1]).map(|w| (w.window_open, w.click)), Some((true, true)));
    }

    #[test]
    fn the_back_button_closes_with_sound_11_and_sends_nothing() {
        let mut c = open();
        c.take_fx();
        let (_, back) = c.centres();
        let outs = c.update(back, true, true, &lookup);
        assert!(!outs.iter().any(|o| matches!(o, EmoteMenuOut::PickEmote { .. })), "the back click sends no command");
        assert!(!c.is_open());
        // The hover sound 12 of the back button (`FadedMouseOver`), then the close's sound 11.
        assert_eq!(c.take_fx(), vec![sound(SOUND_BUTTON), sound(SOUND_CANCEL)]);
    }

    #[test]
    fn a_hover_shows_the_emote_hover_text_and_a_closed_menu_takes_no_input() {
        let mut c = open();
        let (buttons, _) = c.centres();
        let (id, at) = buttons[0];
        c.update(at, false, false, &lookup);
        assert_eq!(c.mouse_text.as_deref(), Some(format!("/<EmojiName.{}>", trs_ui::emote_id::name_of(id).unwrap()).as_str()));
        c.update(at, true, true, &lookup);
        assert!(c.update(at, true, true, &lookup).is_empty(), "closed: no outs");
    }

    #[test]
    fn the_unlock_flags_map_to_the_emote_lists_by_snapshot_bit() {
        let u = unlocks_from_flags(1 << 23);
        assert!(u.downed_goblins && !u.downed_frost);
        assert!(unlocks_from_flags(SNAP_EVENT_HARD_MODE).hard_mode);
        assert!(unlocks_from_flags(SNAP_EVENT_DD2_DOWNED_ANY).dd2_invasion_any_difficulty);
        let none = unlocks_from_flags(0);
        assert_eq!(none, EmoteUnlocks::default());
        assert!(!unlocks_from_flags(u64::MAX).downed_slime_king, "no bit for downedSlimeKing (named gap)");
    }
}
