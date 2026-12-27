//! Plan 72, 10a.7: the client glue of the chat, NPC chat, sign, death-screen layers (senders 13 and 14 to 18 are in `senders`).
//!
//! Each layer is called from the layer closure in `main.rs` when its data is there; the draws themselves are in `trs_ui`
//! (`chat_layer`, `npc_chat_layers`, `npc_chat_panel`, `you_died`). What is in the snapshot and what is a client value is
//! written in each function. The layers with no data source yet are wired as no-ops and listed in plan 72 `## 10a.7 status`.

use terraria_rs::sim::snapshot::{PlayerSnap, Snapshot, SNAP_NPC, UI_LOCAL_SKIP_ALLOWED};
use trs_lang::data::Localization;
use trs_lang::format::Arg;
use trs_render::ui::{UiBatch, UiError};
use trs_ui::chat_box::ChatBoxState;
use trs_ui::chat_layer::{draw_player_chat_layer, PlayerChatLayerIn, PlayerChatLayerOut};
use trs_ui::chat::ChatError;
use trs_ui::chat_message::WrapEnv;
use trs_ui::chat_monitor::{chat_line_width_limit, ChatMonitor, HostLine};
use crate::host_link::HostUiFeed;
use trs_ui::draw::Assets;
use trs_ui::npc_chat_layers::{draw_npc_chat_layer, NpcChatIn, NpcChatOut, NpcChatState};
use trs_ui::npc_chat_panel::PanelIn;
use trs_ui::npc_chat_portrait::{PortraitIn, PortraitNpc, PortraitOption};
use trs_ui::npc_chat_portrait_table::PortraitCtx;
use trs_ui::npc_chat_portrait::DummyDraw;
use trs_ui::npc_chat_sign::gui_chat_draw_gate;
use trs_ui::npc_chat_portrait::CornerIn;
use trs_ui::textdraw::{FontId, TextFonts, TextInput};
use trs_ui::you_died::{draw_you_died, respawn_seconds, GamepadHints, SkipBlockers, YouDiedIn, YouDiedOut, YouDiedState};

/// The default key label of the jump trigger (`{InputTrigger_Jump}` in `Game.RespawnSkip`). The real binding is read by the
/// input layer (10a.11); until then the vanilla default is used (stated in plan 72, 10a.7 status).
pub const JUMP_LABEL_DEFAULT: &str = "Space";

/// The client-kept values of this sub-step (the chat box, the monitor, the death screen's skip fade, the NPC chat's state).
/// The hair and dresser windows are closed (no open path until the NPC choices, 8e3e); their states are built with the window.
#[derive(Default)]
pub struct ChatFrame {
    pub box_state: ChatBoxState,
    pub monitor: ChatMonitor,
    pub death: YouDiedState,
    pub npc: NpcChatState,
    /// `Main.drawingPlayerChat`: the chat box is open and takes text (client-kept). Plan 72, 10a.9 item 6. Nothing opens it
    /// yet (the Enter path is chat send, 8e2m); Escape closes it first (`escape_rule`, Main.cs 18503-18505).
    pub drawing_player_chat: bool,
    /// The typing state (`chat_input::step`, plan 72 10b-13); `drawing_player_chat` above is the box's flag and is copied in and out.
    pub typing: trs_ui::chat_input::ChatInputState,
    /// The keys held, from the window's events.
    pub keys: trs_ui::chat_input::ChatKeys,
    ctrl: bool,
}

impl ChatFrame {
    pub fn new() -> Self {
        Self { monitor: ChatMonitor::new(), ..Self::default() }
    }

    /// One frame of `DoUpdate_HandleChat` and `DoUpdate_Enter_ToggleChat` on the window's events. `clipboard` is read for Ctrl+V. Returns the
    /// machine's events (the caller sends the text and plays the sounds; the monitor's scroll is applied here).
    pub fn type_frame(&mut self, events: &[trs_platform::Event], gates: trs_ui::chat_input::ChatGates, limit: i32, fonts: &TextFonts, clipboard: &dyn Fn() -> String) -> Vec<trs_ui::chat_input::ChatInputEvent> {
        use trs_platform::Event;
        use trs_ui::chat_input::{ChatInputEvent, TextEdit};
        let edits: Vec<Event> = events.to_vec();
        let mut enter = false;
        for e in events {
            if let Event::Key { scancode, pressed, repeat, .. } = e {
                match scancode {
                    40 | 88 => {
                        self.keys.enter = *pressed;
                        enter |= *pressed && !*repeat;
                    }
                    41 => self.keys.escape = *pressed,
                    82 => self.keys.up = *pressed,
                    81 => self.keys.down = *pressed,
                    226 => self.keys.left_alt = *pressed,
                    230 => self.keys.right_alt = *pressed,
                    224 | 228 => self.ctrl = *pressed,
                    _ => {}
                }
            }
        }
        let ctrl = self.ctrl;
        // `Main.GetInputText`: the committed text, Backspace (with the keyboard's repeat), Ctrl+V and Ctrl+Z. The control characters are dropped.
        let edit = |old: &[u16]| {
            let mut t = old.to_vec();
            for e in &edits {
                match e {
                    Event::Text { utf8 } => t.extend(utf8.chars().filter(|c| !c.is_control()).collect::<String>().encode_utf16()),
                    Event::Key { scancode: 42, pressed: true, .. } => {
                        if t.pop().is_some_and(|u| (0xDC00..0xE000).contains(&u)) && t.last().is_some_and(|u| (0xD800..0xDC00).contains(u)) {
                            t.pop();
                        }
                    }
                    Event::Key { scancode: 25, pressed: true, .. } if ctrl => t.extend(clipboard().chars().filter(|c| !c.is_control()).collect::<String>().encode_utf16()),
                    Event::Key { scancode: 29, pressed: true, repeat: false, .. } if ctrl => t.clear(),
                    _ => {}
                }
            }
            Some(TextEdit { text: t, enter, escape: false, composing: false })
        };
        self.typing.drawing_player_chat = self.drawing_player_chat;
        let input = trs_ui::chat_input::InputEvents {
            gates,
            keys: self.keys,
            chat_line_width_limit: limit,
            text_width: &|s| trs_ui::textdraw::measure(fonts, trs_ui::textdraw::FontId::MouseText, s)[0],
            get_input_text: &edit,
        };
        let out = trs_ui::chat_input::step(&mut self.typing, &input).events;
        self.drawing_player_chat = self.typing.drawing_player_chat;
        for e in &out {
            match e {
                ChatInputEvent::ScrollMonitor(n) if *n != 0 => self.monitor.offset(*n),
                ChatInputEvent::ResetMonitorScroll => self.monitor.reset_offset(),
                _ => {}
            }
        }
        out
    }

    /// `Main.OpenPlayerChat` (Main.cs 18481-18488): opens the box when no text taker overrides it.
    pub fn open_player_chat(&mut self) {
        self.drawing_player_chat = true;
    }

    /// `Main.ClosePlayerChat` (Main.cs 18497-18503): the flag only; the caller clears `PlayerInput.WritingText` (not in the client).
    pub fn close_player_chat(&mut self) {
        self.drawing_player_chat = false;
    }
}

/// `Main.ValueToCoins` (Main.cs 56374-56412): platinum, gold, silver and copper, each lowercased, joined with one space.
/// `words` are the four currency names (`Currency.Platinum`, `Gold`, `Silver`, `Copper`) in that order, as the caller got them.
pub fn value_to_coins(value: i64, words: [&str; 4]) -> String {
    let mut num = value;
    let mut plat = 0i64;
    let mut gold = 0i64;
    let mut silver = 0i64;
    while num >= 1_000_000 {
        num -= 1_000_000;
        plat += 1;
    }
    while num >= 10_000 {
        num -= 10_000;
        gold += 1;
    }
    while num >= 100 {
        num -= 100;
        silver += 1;
    }
    let copper = num;
    let mut text = String::new();
    for (n, w) in [(plat, words[0]), (gold, words[1]), (silver, words[2]), (copper, words[3])] {
        if n > 0 {
            text.push_str(&format!("{} {} ", n, w.to_lowercase()));
        }
    }
    if !text.is_empty() {
        text.pop();
    }
    text
}

/// `Game.RespawnSkip` with the jump tag substituted (`PlayerInput.GenerateInputTag`, not ported: the caller gives the label).
pub fn skip_text(raw: &str, jump_label: &str) -> String {
    raw.replace("{InputTrigger_Jump}", jump_label)
}

/// The death screen's localized strings for one frame (`Lang.inter[38]`, `Game.DroppedCoins`, `Game.RespawnInSuffix`,
/// `Game.RespawnSkip`). Built only while the player is dead.
pub struct DeathTexts {
    pub death: String,
    pub dropped: String,
    pub respawn_in: String,
    pub respawn_skip: String,
}

/// Builds [`DeathTexts`] from the loaded tables. `inter38` is `Lang.inter[38]` (the legacy table, the caller reads it).
pub fn death_texts(loc: &Localization, inter38: &str, lost_coins: i64, respawn_timer: i32) -> Result<DeathTexts, String> {
    let key = |k: &str| loc.manager.get_text_value(k).map_err(|e| format!("{k}: {e:?}"));
    let words = [key("Currency.Platinum")?, key("Currency.Gold")?, key("Currency.Silver")?, key("Currency.Copper")?];
    let coins = value_to_coins(lost_coins, [&words[0], &words[1], &words[2], &words[3]]);
    let dropped = loc.manager.get_text_value_args("Game.DroppedCoins", &[Arg::Str(coins)]).map_err(|e| format!("Game.DroppedCoins: {e:?}"))?;
    let secs = respawn_seconds(respawn_timer);
    let respawn_in = loc.manager.get_text_value_args("Game.RespawnInSuffix", &[Arg::Str(secs.to_string())]).map_err(|e| format!("Game.RespawnInSuffix: {e:?}"))?;
    let raw_skip = key("Game.RespawnSkip")?;
    Ok(DeathTexts { death: inter38.to_string(), dropped, respawn_in, respawn_skip: skip_text(&raw_skip, JUMP_LABEL_DEFAULT) })
}

/// The skip blockers of `AllowsRespawnTimerSkip` from the snapshot's `UI_LOCAL_SKIP_ALLOWED` bit. The snapshot carries the result,
/// not the parts, so the allowed case clears every blocker and the other case sets one (the result is what the layer reads).
pub fn skip_blockers(local_flags: u8) -> SkipBlockers {
    let allowed = local_flags & UI_LOCAL_SKIP_ALLOWED != 0;
    SkipBlockers { ghost: false, pvp_death: false, dead_time_lockout_passed: allowed, near_block_npc: !allowed, boss_hinders: false, moon_or_event: false }
}

/// The death screen (layer 35, `DrawInterface_35_YouDied`) for one frame. With no local player, or not dead, nothing is drawn.
pub fn draw_death(batch: &mut UiBatch, fonts: &TextFonts, state: &mut YouDiedState, snap: &Snapshot, p: Option<&PlayerSnap>, texts: Option<&DeathTexts>, screen: [i32; 2], input: &TextInput, jump: bool) -> Result<YouDiedOut, UiError> {
    let (Some(p), Some(t)) = (p, texts) else { return Ok(YouDiedOut::default()) };
    let skip = skip_blockers(snap.ui.local_flags);
    let i = YouDiedIn {
        screen,
        dead: p.dead != 0,
        spectating: p.spectating,
        immune_alpha: p.immune_alpha,
        lost_coins: snap.ui.lost_coins.clamp(0, i32::MAX as i64) as i32,
        dropped_coins_text: &t.dropped,
        death_text: &t.death,
        respawn_timer: snap.ui.respawn_timer,
        respawn_in_text: &t.respawn_in,
        respawn_skip_text: &t.respawn_skip,
        skip,
        // `PlayerInput.Triggers.Current.Jump` (plan 72, 10a.11: the input harness's `IN_JUMP` word of this frame; false without it).
        jump,
        // The gamepad hints are the input layer's too (step 9 / 10a.11): not shown.
        gamepad: GamepadHints { show: false, drawing_player_chat: false, disable_display: true, text: "", game_menu: false, menu_mode_zero: true },
    };
    draw_you_died(batch, fonts, state, &i, input)
}

/// The player chat (layer 34, `DrawInterface_34_PlayerChat`). The box draws while `drawing_player_chat` is set (the open path
/// is chat send, 8e2m; Escape closes it), and the monitor has no lines (the snapshot carries no chat lines). Draws nothing today.
pub fn draw_player_chat(batch: &mut UiBatch, fonts: &TextFonts, assets: &Assets, frame: &mut ChatFrame, screen: [i32; 2], text: TextInput, mouse_left: bool, mouse_left_release: bool) -> Result<PlayerChatLayerOut, trs_ui::chat_box::ChatBoxError> {
    let chat_text = frame.typing.chat_text.clone();
    let input = PlayerChatLayerIn {
        drawing_player_chat: frame.drawing_player_chat,
        screen_width: screen[0],
        screen_height: screen[1],
        chat_text: &chat_text,
        composition: &[],
        text,
        ignore_mouse_interface: false,
        mouse_left,
        mouse_left_release,
    };
    draw_player_chat_layer(batch, fonts, assets, &mut frame.box_state, &frame.monitor, &input, &mut |_, _, _| Ok(()))
}

/// The per-frame values of the NPC chat panel (layer 23). `talk_npc` and `sign_index` are `-1` when none.
pub struct NpcChatFacts<'a> {
    pub text: &'a [u16],
    pub talk_npc: i32,
    pub sign_index: i32,
    pub npc_type: i32,
    pub screen_width: i32,
    pub mouse: [i32; 2],
    pub mouse_text_color: u8,
    pub text_input: TextInput,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub time_hourly: f32,
    /// `Main.gFade` and the disco colour (plan 72, 10a.7 follow-up item 3f: the host's visual state, 0x8B).
    pub g_fade: u8,
    pub disco: [i32; 3],
    /// Plan 72 10a.7 item 4: the choice buttons (the host's registry list, built by the caller; empty when none).
    pub choices: &'a [trs_ui::npc_chat_buttons::Choice],
    pub portrait: PortraitFacts<'a>,
}

/// The picture of the one spoken to, beside the text (`Main.DrawNPCPortrait`).
#[derive(Clone, Copy)]
pub struct PortraitFacts<'a> {
    pub preference: PortraitOption,
    /// `GivenOrTypeName`.
    pub name: &'a [u16],
    /// `townNpcVariationIndex` (1 is also the shimmered look).
    pub variant: Option<i32>,
    pub lycantrope: bool,
    pub ui_scale: f32,
    /// The figure for the close-up and the full body, in a box of 96 by 96.
    pub figure: &'a [trs_render::Sprite],
}

/// `NPCID.Sets.NPCPortraitsCloseUpOffsets`.
const CLOSE_UP: &[(i32, [f32; 2])] = &[(17, [6.0, 0.0]), (18, [-6.0, 0.0]), (38, [0.0, -6.0]), (54, [6.0, 0.0]), (108, [6.0, 4.0]), (124, [-6.0, 4.0]), (142, [3.0, 6.0]), (160, [-6.0, 18.0]), (178, [-6.0, 12.0]), (208, [-12.0, 0.0]), (209, [0.0, 6.0]), (227, [-3.0, 0.0]), (228, [9.0, 6.0]), (353, [-6.0, 6.0]), (368, [0.0, 6.0]), (369, [-6.0, -6.0]), (441, [-9.0, 0.0]), (453, [-12.0, 0.0]), (550, [15.0, 12.0]), (588, [3.0, 0.0]), (633, [-3.0, 0.0]), (663, [0.0, -6.0]), (637, [-15.0, 8.0]), (638, [-24.0, 12.0]), (684, [-3.0, 2.0]), (670, [0.0, 2.0]), (678, [-3.0, 2.0]), (679, [0.0, 2.0]), (680, [-6.0, 2.0]), (681, [0.0, 2.0]), (683, [-6.0, 2.0]), (682, [-3.0, 2.0])];
/// `NPCID.Sets.NPCPortraitsFullBodyRetroOffsets`.
const FULL_BODY: &[(i32, [f32; 2])] = &[(18, [-3.0, 0.0]), (20, [-4.0, 0.0]), (124, [-6.0, 2.0]), (178, [-4.0, 0.0]), (208, [-4.0, 0.0]), (227, [6.0, 0.0]), (353, [-4.0, 0.0]), (369, [-4.0, 0.0]), (441, [-10.0, 0.0]), (588, [-2.0, 0.0]), (633, [-6.0, 0.0]), (637, [-8.0, 0.0]), (638, [-8.0, 0.0]), (684, [-12.0, 0.0]), (670, [-6.0, 0.0]), (678, [-8.0, 0.0]), (679, [-6.0, 0.0]), (680, [-10.0, 0.0]), (681, [-6.0, 0.0]), (683, [-6.0, 0.0]), (682, [-6.0, 0.0])];

/// The figure at the place and size vanilla's stand-in NPC has: its feet end 4 below the stand-in's box.
fn draw_figure(batch: &mut UiBatch, figure: &[trs_render::Sprite], d: &DummyDraw, height: f32, half_width: f32) -> Result<(), UiError> {
    let feet = figure.iter().map(|s| s.dst[1] + s.dst[3]).fold(f32::MIN, f32::max);
    let at = [d.position[0] + half_width, d.position[1] + height + 4.0];
    if let Some([x, y, w, h]) = d.scissor {
        batch.push_clip(x, y, w, h)?;
    }
    for s in figure {
        let dst = [at[0] + (s.dst[0] - 48.0) * d.scale, at[1] + (s.dst[1] - feet) * d.scale, s.dst[2] * d.scale, s.dst[3] * d.scale];
        batch.push(trs_render::Sprite { dst, ..*s })?;
    }
    if d.scissor.is_some() {
        batch.pop_clip()?;
    }
    Ok(())
}

/// Plan 72 10a.7 item 4: the host's choice list as the panel's `Choice`s, in registry order. The choice's `kind` is the registry
/// index (the click names it, `route_npc_interact`). `None` (no list this tick) gives no buttons.
pub fn choices_from_host(list: Option<&[crate::host_link::HostNpcChoice]>) -> Vec<trs_ui::npc_chat_buttons::Choice> {
    list.unwrap_or(&[])
        .iter()
        .map(|c| trs_ui::npc_chat_buttons::Choice {
            kind: c.index as i32,
            label: c.label.clone(),
            show_exclamation: c.show_exclamation,
            coin_value: c.coin_value,
            chat_color: c.chat_color,
        })
        .collect()
}

/// The NPC and sign dialog (layer 23, `GUIChatDraw` and `NPCChatPanel.Draw`). The panel's text and frame are drawn from the
/// snapshot's `npcChatText`. Not yet: the choice buttons (8e3e, the NPC choices, decision 2: `choices` is empty), the portrait
/// (its NPC dimensions come from `NPC.SetDefaults`, not in the snapshot: the preference is off) and the corner item
/// (`npcChatCornerItem`, not in the snapshot: 0).
pub fn draw_npc_chat(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, state: &mut NpcChatState, f: &NpcChatFacts) -> Result<NpcChatOut, trs_ui::slot::SlotDrawError> {
    let panel = PanelIn {
        screen_width: f.screen_width,
        text: f.text,
        talk_npc: f.talk_npc,
        sign_open: f.sign_index != -1,
        button_count: f.choices.len(),
        mouse_text_color: f.mouse_text_color,
        mouse: f.mouse,
        ignore_mouse_interface: false,
        text_input: f.text_input.clone(),
    };
    let ctx = PortraitCtx { shimmer: f.portrait.variant == Some(1), variant: f.portrait.variant, lycantrope: f.portrait.lycantrope };
    // Asked for here: the portrait is drawn once its sheet is in.
    if let Some(name) = trs_ui::npc_chat_portrait_table::portrait_texture(f.npc_type, &ctx) {
        let _ = assets.get(name);
    }
    let portrait = PortraitIn {
        preference: f.portrait.preference,
        npc_type: f.npc_type,
        portrait_ctx: ctx,
        npc: PortraitNpc { name: f.portrait.name, frame_width: 0, dummy_width: 18, dummy_height: 40, is_town_pet: false, close_up_offset: CLOSE_UP.iter().find(|o| o.0 == f.npc_type).map_or([0.0; 2], |o| o.1), full_body_offset: FULL_BODY.iter().find(|o| o.0 == f.npc_type).map_or([0.0; 2], |o| o.1) },
        top_left: [0.0, 0.0],
        chat_back: [200, 200, 200, 200],
        ui_scale: f.portrait.ui_scale,
    };
    let corner = CornerIn { corner_item: 0, item: None, bottom_right: [0, 0], mouse: f.mouse, mouse_left: f.mouse_left, mouse_left_release: f.mouse_left_release, drawing_player_chat: false };
    let input = NpcChatIn {
        npc_chat_text_empty: f.text.is_empty(),
        sign_open: f.sign_index != -1,
        edit_chest: false,
        panel,
        portrait,
        corner,
        choices: f.choices,
        mouse_left: f.mouse_left,
        mouse_left_release: f.mouse_left_release,
        using_gamepad: false,
        time_hourly: f.time_hourly,
        g_fade: f.g_fade,
        disco: f.disco,
    };
    draw_npc_chat_layer(batch, assets, fonts, input, state, &mut |b, d: &DummyDraw| Ok(draw_figure(b, f.portrait.figure, d, 40.0, 9.0)?))
}

/// Whether layer 23's gate passes (`GUIChatDraw`): the text is not empty or a sign is open, and not `editChest`.
pub fn npc_gate(text_empty: bool, sign_open: bool) -> bool {
    gui_chat_draw_gate(text_empty, sign_open, false)
}

/// Plan 72, 10a.7 item 1 (decision 1): the chat monitor takes the host's lines every tick (`Main.chatMonitor`'s
/// `RemadeChatMonitor._messages`, newest first), wrapped at the chat width of this screen. Returns whether the lines were rebuilt.
pub fn sync_chat_monitor(monitor: &mut ChatMonitor, fonts: &TextFonts, screen_width: i32, ui_scale: f32, feed: &HostUiFeed) -> Result<bool, ChatError> {
    let env = WrapEnv { font: fonts.font(FontId::MouseText), break_most: false, chat_line_width_limit: chat_line_width_limit(screen_width, ui_scale) };
    let lines: Vec<HostLine> = feed.chat.iter().map(|l| HostLine { text: l.text.clone(), color: l.color, width_limit_px: l.width_limit_px, time_left: l.time_left }).collect();
    monitor.sync_host(&env, &lines)
}

/// Plan 72, 10a.7 item 1 (decision 1): the sign bubble's pixel position (`Main.signX`, `Main.signY`) while `Main.signBubble` is
/// set; `None` otherwise (layer 19 draws nothing).
pub fn sign_bubble_at(feed: Option<&HostUiFeed>) -> Option<[i32; 2]> {
    feed.filter(|f| f.sign_bubble).map(|f| [f.sign_x, f.sign_y])
}

/// The NPC type of the talked-to NPC (for the portrait key), from the snapshot's NPC rows; 0 with none.
pub fn talk_npc_type(snap: &Snapshot, talk_npc: i32) -> i32 {
    if talk_npc < 0 {
        return 0;
    }
    snap.entities.iter().find(|e| e.kind == SNAP_NPC && e.index == talk_npc).map(|e| e.type_).unwrap_or(0)
}

/// The NPC chat text as UTF-16 (`Main.npcChatText`, the snapshot's UTF-8 bytes).
pub fn npc_chat_u16(bytes: &[u8]) -> Vec<u16> {
    String::from_utf8_lossy(bytes).encode_utf16().collect()
}

#[cfg(test)]
mod chat_flag_tests {
    use super::*;

    /// Plan 72, 10a.9 item 6: `OpenPlayerChat` and `ClosePlayerChat` (Main.cs 18481-18503) set the flag; a new frame starts closed.
    #[test]
    fn the_chat_flag_opens_and_closes_as_vanilla() {
        let mut f = ChatFrame::new();
        assert!(!f.drawing_player_chat, "the box starts closed (drawingPlayerChat false)");
        f.open_player_chat();
        assert!(f.drawing_player_chat);
        f.close_player_chat();
        assert!(!f.drawing_player_chat);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_ui::you_died::allows_respawn_timer_skip;

    #[test]
    fn value_to_coins_splits_platinum_gold_silver_and_copper_as_vanilla() {
        let w = ["Platinum", "Gold", "Silver", "Copper"];
        // 1 platinum, 2 gold, 3 silver, 4 copper.
        assert_eq!(value_to_coins(1_000_000 + 2 * 10_000 + 3 * 100 + 4, w), "1 platinum 2 gold 3 silver 4 copper");
        // Only copper: the lowercased word and no trailing space.
        assert_eq!(value_to_coins(5, w), "5 copper");
        // A silver and a copper, no gold: the gold part is absent.
        assert_eq!(value_to_coins(107, w), "1 silver 7 copper");
        // Zero is the empty string (vanilla: `text.Length > 0` guards the cut).
        assert_eq!(value_to_coins(0, w), "");
        // 2 platinum exactly.
        assert_eq!(value_to_coins(2_000_000, w), "2 platinum");
    }

    #[test]
    fn value_to_coins_lowercases_the_words() {
        assert_eq!(value_to_coins(100, ["PLAT", "GOLD", "SILVER", "COPPER"]), "1 silver");
    }

    #[test]
    fn skip_text_substitutes_the_jump_tag_only() {
        assert_eq!(skip_text("{InputTrigger_Jump} to skip", "Space"), "Space to skip");
        assert_eq!(skip_text("no tag", "Space"), "no tag");
    }

    #[test]
    fn the_skip_blockers_follow_the_snapshot_bit() {
        let allowed = skip_blockers(UI_LOCAL_SKIP_ALLOWED);
        assert!(allows_respawn_timer_skip(&allowed), "the bit set: the skip is allowed");
        let blocked = skip_blockers(0);
        assert!(!allows_respawn_timer_skip(&blocked), "the bit clear: the skip is blocked");
    }

    #[test]
    fn the_npc_text_is_the_utf8_bytes_as_utf16() {
        assert_eq!(npc_chat_u16("Hi \u{e9}".as_bytes()), "Hi \u{e9}".encode_utf16().collect::<Vec<u16>>());
        assert!(npc_chat_u16(&[]).is_empty());
    }

    #[test]
    fn the_npc_gate_is_text_or_sign_and_not_edit_chest() {
        assert!(!npc_gate(true, false), "no text and no sign: closed");
        assert!(npc_gate(false, false), "text: open");
        assert!(npc_gate(true, true), "a sign: open");
    }

    #[test]
    fn the_sign_bubble_is_the_host_position_only_while_the_bubble_flag_is_set() {
        let on = HostUiFeed { sign_bubble: true, sign_x: 320, sign_y: 160, chat: vec![] };
        assert_eq!(sign_bubble_at(Some(&on)), Some([320, 160]), "vanilla's signX and signY in pixels");
        let off = HostUiFeed { sign_bubble: false, sign_x: 320, sign_y: 160, chat: vec![] };
        assert_eq!(sign_bubble_at(Some(&off)), None, "signBubble false: layer 19 draws nothing");
        assert_eq!(sign_bubble_at(None), None, "no feed this tick");
    }

    #[test]
    fn the_respawn_seconds_round_up_as_vanilla() {
        // (int)(1 + timer / 60): timer 0 -> 1, timer 60 -> 2, timer 61 -> 2.
        assert_eq!(respawn_seconds(0), 1);
        assert_eq!(respawn_seconds(60), 2);
        assert_eq!(respawn_seconds(61), 2);
    }
}
