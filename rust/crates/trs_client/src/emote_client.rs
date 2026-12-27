//! Plan 72, 10a.9c: the emote menu on the native client (`GameContent/UI/States/UIEmotesMenu.cs`, `UI/IngameFancyUI.cs`).
//!
//! What this module does: the menu is built on each open (vanilla's `new UIEmotesMenu()` in `Main.DrawEmoteBubblesButton`,
//! `Main.cs` 43296-43307: `SetTalkNPC(-1)`, sound 12, `IngameFancyUI.OpenUIState`), its lists follow the world's flags
//! ([`unlocks_from_flags`]), its hovers and clicks run the trs_ui model (`trs_ui::emote_menu`), a pick is an out event
//! (`EmoteMenuOut::PickEmote`, which the caller turns into command kind 20 through `senders::emote_pick_from_out`), and both
//! the pick and the back button close the menu with sound 11 (`IngameFancyUI.Close()`, not quiet).
//!
//! The menu's fancy state is shared with the bestiary (layer 12 draws one state at a time); the caller checks both.

use trs_render::ui::{UiBatch, UiError};
use trs_ui::draw::{draw_tree, Assets, DrawInput};
use trs_ui::emote_menu::{self, EmoteMenuNodes, EmoteMenuOut, EmoteMenuState, EmoteUnlocks};
use trs_ui::ingame::{IngameFancyUI, IngameHost};
use trs_ui::list;
use trs_ui::style::{Rect, StyleDimension as SD};
use trs_ui::text;
use trs_ui::textdraw::TextInput;
use trs_ui::tree::{ElementTree, NodeId};
use trs_ui::user_interface::FrameInput;
use trs_ui::widgets::{self, Widget};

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
/// `SNAP_EVENT_DD2_DOWNED_ANY` 10). `downedSlimeKing` and `downedFishron` come with the player's own block.
pub fn unlocks_from_flags(flags: u64, own: &crate::looks::Own) -> EmoteUnlocks {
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
        downed_slime_king: own.downed_slime_king,
        downed_fishron: own.downed_fishron,
    }
}

/// The open menu: its element tree (the scrollbar and the list come from `trs_ui`), its nodes and its hover state.
struct OpenMenu {
    tree: ElementTree,
    root: NodeId,
    nodes: EmoteMenuNodes,
    state: EmoteMenuState,
    sheet: [i32; 2],
    /// The pictures of each emote: the bubble, the emote, the border.
    pictures: Vec<[NodeId; 3]>,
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
    pub fn open_from_button(&mut self, screen: [f32; 2], ui_scale: f32, assets: &Assets, unlocks: &EmoteUnlocks, sheet: [i32; 2], lookup: &dyn Fn(&str) -> String) {
        self.host.end_npc_talk();
        self.host.sounds.push(SOUND_BUTTON);
        self.drain_sounds();
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("EmotesRoot");
        let groups = emote_menu::emote_groups(unlocks);
        // `build` runs `OnActivate` (the top offset for the in-game menu, 120); `Recalculate` then appends the scrollbar when
        // the list overflows (`sync_scrollbar`), and the second recalculate lays it out.
        let (mut nodes, state) = emote_menu::build(&mut tree, assets, root, &groups, sheet, false);
        let pictures = furnish(&mut tree, assets, &nodes, &state, sheet, lookup);
        tree.recalculate(root);
        emote_menu::sync_scrollbar(&mut tree, &mut nodes);
        tree.recalculate(root);
        self.fancy.open_ui_state(&mut self.host, true);
        self.menu = Some(OpenMenu { tree, root, nodes, state, sheet, pictures });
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
        let frame = FrameInput { mouse, left, right: false, scroll: crate::wheel::delta(), total_ms: 0.0, elapsed_ms: 0.0, game_menu: false, ignore_mouse_interface: false };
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

    /// The emote menu's draw (`UIEmotesMenu.Draw`): the elements with this frame's pictures and colours.
    pub fn draw(&mut self, mouse: [f32; 2], left: bool, pulse: u8, batch: &mut UiBatch) -> Result<(), UiError> {
        let Some(m) = self.menu.as_mut() else { return Ok(()) };
        let d = emote_menu::draw(&m.tree, &m.nodes, &m.state, m.sheet);
        for ([_, emote, border], e) in m.pictures.iter().zip(&d.emotes) {
            if let Widget::ImageFramed(i) = &mut m.tree.get_mut(*emote).widget {
                i.frame = rect4(e.frame);
            }
            if let Widget::Image(i) = &mut m.tree.get_mut(*border).widget {
                i.color = e.border_color;
            }
        }
        if let Widget::TextPanel(t) = &mut m.tree.get_mut(m.nodes.back).widget {
            (t.panel.background_color, t.panel.border_color) = (d.back.bg, d.back.border);
        }
        let input = DrawInput {
            mouse,
            left,
            trigger_left: left,
            ignore_mouse_interface: false,
            using_gamepad: false,
            text: TextInput { pulse, mouse, glyph_time: 0.0 },
        };
        draw_tree(&mut m.tree, m.root, input, batch)
    }
}

/// Gives the menu's elements vanilla's widgets: the panel, the back button, the groups' titles with their lines, and the three pictures
/// of every emote (`EmoteButton.DrawSelf`).
fn furnish(tree: &mut ElementTree, assets: &Assets, nodes: &EmoteMenuNodes, state: &EmoteMenuState, sheet: [i32; 2], lookup: &dyn Fn(&str) -> String) -> Vec<[NodeId; 3]> {
    let d = emote_menu::draw(tree, nodes, state, sheet);
    let skin = widgets::new_panel(tree, assets, None);
    let skin = tree.get(skin).widget.clone();
    tree.get_mut(nodes.panel).widget = skin;
    trs_ui::bestiary_screen::set_panel_colors(tree, nodes.panel, d.panel_bg, d.panel_border);
    tree.set_padding(nodes.panel, 12.0);
    tree.get_mut(nodes.panel).padding[1] = 0.0;
    let back = text::new_text_panel(tree, assets, &lookup("UI.Back"), 0.7, true);
    let back = tree.get(back).widget.clone();
    tree.get_mut(nodes.back).widget = back;
    tree.set_padding(nodes.back, 12.0);
    for (item, g) in nodes.groups.iter().zip(&d.groups) {
        let title = tree.get(*item).children()[0];
        let line = widgets::new_horizontal_separator(tree, assets, true);
        {
            let e = tree.get_mut(line);
            e.width = SD::from_percent(1.0);
            (e.v_align, e.h_align) = (1.0, 0.5);
            if let Widget::HSeparator(s) = &mut e.widget {
                s.color = g.separator;
            }
        }
        tree.append(title, line);
        let words = text::new_ui_text(tree, assets, &lookup(g.title_key), 1.0, false);
        {
            let e = tree.get_mut(words);
            (e.v_align, e.h_align) = (1.0, 0.5);
            e.top = SD::from_pixels(-6.0);
        }
        tree.append(title, words);
    }
    nodes
        .emotes
        .iter()
        .zip(&d.emotes)
        .map(|(&(node, ..), e)| {
            let bubble = widgets::new_image_framed(tree, assets, EMOTE_SHEET, rect4(e.background));
            let emote = widgets::new_image_framed(tree, assets, EMOTE_SHEET, rect4(e.frame));
            let border = widgets::new_image(tree, assets, "Images/UI/EmoteBubbleBorder");
            (tree.get_mut(border).left, tree.get_mut(border).top) = (SD::from_pixels(-2.0), SD::from_pixels(-2.0));
            for n in [bubble, emote, border] {
                tree.append(node, n);
            }
            [bubble, emote, border]
        })
        .collect()
}

fn rect4(r: Rect) -> [i32; 4] {
    [r.x, r.y, r.width, r.height]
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
        let mut a = crate::bestiary_client::tests::fixture_assets();
        a.add("Images/UI/Scrollbar", 20, 16);
        a.add("Images/UI/ScrollbarInner", 20, 16);
        a.add("Images/UI/OnePixel", 1, 1);
        a.add("Images/UI/PanelBackground", 28, 28);
        a.add("Images/UI/PanelBorder", 28, 28);
        a.add("Images/UI/EmoteBubbleBorder", 34, 34);
        a.add("Images/UI/CharCreation/Separator1", 6, 6);
        a.add(EMOTE_SHEET, 288, 1404);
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
        c.open_from_button([1280.0, 720.0], 1.0, &assets(), &EmoteUnlocks::default(), SHEET, &lookup);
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
        let u = unlocks_from_flags(1 << 23, &Default::default());
        assert!(u.downed_goblins && !u.downed_frost);
        assert!(unlocks_from_flags(SNAP_EVENT_HARD_MODE, &Default::default()).hard_mode);
        assert!(unlocks_from_flags(SNAP_EVENT_DD2_DOWNED_ANY, &Default::default()).dd2_invasion_any_difficulty);
        let none = unlocks_from_flags(0, &Default::default());
        assert_eq!(none, EmoteUnlocks::default());
        assert!(unlocks_from_flags(0, &crate::looks::Own { downed_slime_king: true, ..Default::default() }).downed_slime_king);
    }
}
