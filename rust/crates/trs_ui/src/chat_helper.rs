//! `ChatHelper` intake and the delayed message cache (8e2k). Pristine: `Terraria/Chat/ChatHelper.cs` 1-129 (the client
//! branches only). `DisplayMessage` (81-98) is the intake: the author's overhead bubble and name tag, then either the
//! delayed cache (`ShouldCacheMessage`: a client in the game menu, `Main.gameMenu` with netMode 1) or
//! `Main.NewTextMultiline` (the monitor, then `SoundEngine.PlaySound(12)`, Main.cs 66120-66124).
//! `ShowCachedMessages` (105-114) replays the cache in order when the world is ready (`Main.UpdateWorldPreparationState`,
//! Main.cs 4037-4038), and `ClearDelayedMessagesCache` (116-119) empties it.
//!
//! Caller inputs: the NetworkText as resolved text (8e2 scope, decision 8: `trs_lang` `to_display`, the caller's),
//! the colour, the author id (255 = none), the author's name, `Main.netMode`, `Main.gameMenu`, `Main.myPlayer`.
//! Client-kept state: the cache `cached` (`_cachedMessages`). The overhead bubble is an OUT EVENT: its state
//! (`chatOverhead.timeLeft`, text, colour) is not in the snapshot and is not kept here (see the 8e2k status).
//! The server branches (`Main.dedServ`: `SerializeServerMessage`, `NetManager.SendToClient/Broadcast`) and
//! `SendChatMessageFromClient` (the send path, 8e2 scope decision 1) are not ported here.

use crate::chat::Rgba;

/// `byte.MaxValue`: the author id of a message with no author (no overhead bubble, no name tag).
pub const AUTHOR_NONE: u8 = 255;
/// `Main.PlayerOverheadChatMessageDisplayTime` (Main.cs 1744): the bubble's time.
pub const OVERHEAD_TIME: i32 = 400;
/// `SoundEngine.PlaySound(12)`, played by `Main.NewTextMultiline` for each line it adds.
pub const SOUND_TEXT: u16 = 12;

/// A message held by the delayed cache (`Tuple<string, Color>`): the text with its name tag, and the colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedMessage {
    pub text: Vec<u16>,
    pub color: Rgba,
}

/// The client-kept cache (`_cachedMessages`, in the order of `Add`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatHelperState {
    pub cached: Vec<CachedMessage>,
}

/// The caller's context for one intake (`Main.netMode`, `Main.gameMenu`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntakeCtx {
    pub net_mode: i32,
    pub game_menu: bool,
}

/// One effect of the intake, for the caller to apply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatHelperEvent {
    /// `Main.player[author].chatOverhead.NewMessage(text, 400)` and `.color = color`: the raw text, before the tag.
    ChatOverhead { player: u8, text: Vec<u16>, color: Rgba, time: i32 },
    /// `chatMonitor.NewTextMultiline(text, force: false, color)` (`force` has no effect in vanilla, 8e2f gap 4).
    MonitorNewTextMultiline { text: Vec<u16>, color: Rgba },
    /// `SoundEngine.PlaySound(id)`.
    PlaySound(u16),
}

/// The output of one intake call.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatHelperOut {
    pub events: Vec<ChatHelperEvent>,
}

/// `NameTagHandler.GenerateTag(name)` (NameTagHandler.cs 13-16): `[n:` + name with `[` and `]` escaped by a backslash + `]`.
pub fn name_tag(name: &[u16]) -> Vec<u16> {
    let mut out: Vec<u16> = "[n:".encode_utf16().collect();
    for &c in name {
        if c == '[' as u16 || c == ']' as u16 {
            out.push('\\' as u16);
        }
        out.push(c);
    }
    out.extend("]".encode_utf16());
    out
}

/// `ChatHelper.ShouldCacheMessage()` (121-128): a client (netMode 1) in the game menu caches the message.
pub fn should_cache_message(ctx: IntakeCtx) -> bool {
    ctx.net_mode == 1 && ctx.game_menu
}

/// `DisplayMessage(text, color, messageAuthor)` (81-98). `author_name` is read only when `author` is not `AUTHOR_NONE`.
pub fn display_message(
    state: &mut ChatHelperState,
    ctx: IntakeCtx,
    text: &[u16],
    color: Rgba,
    author: u8,
    author_name: &[u16],
) -> ChatHelperOut {
    let mut out = ChatHelperOut::default();
    let mut shown: Vec<u16> = text.to_vec();
    if author < AUTHOR_NONE {
        out.events.push(ChatHelperEvent::ChatOverhead { player: author, text: text.to_vec(), color, time: OVERHEAD_TIME });
        shown = name_tag(author_name);
        shown.push(' ' as u16);
        shown.extend_from_slice(text);
    }
    if should_cache_message(ctx) {
        state.cached.push(CachedMessage { text: shown, color });
    } else {
        out.events.push(ChatHelperEvent::MonitorNewTextMultiline { text: shown, color });
        out.events.push(ChatHelperEvent::PlaySound(SOUND_TEXT));
    }
    out
}

/// `DisplayMessageOnClient(text, color, playerId)` (15-26), client branch: `DisplayMessage` with no author.
/// The `Main.dedServ` branch (a packet to the client) is server-side and is not ported.
pub fn display_message_on_client(state: &mut ChatHelperState, ctx: IntakeCtx, text: &[u16], color: Rgba) -> ChatHelperOut {
    display_message(state, ctx, text, color, AUTHOR_NONE, &[])
}

/// `SendChatMessageToClientAs(author, text, color, playerId)` (33-44), client branch: shown only for `my_player`.
/// The `Main.dedServ` packet is not ported.
#[allow(clippy::too_many_arguments)]
pub fn send_chat_message_to_client_as(
    state: &mut ChatHelperState,
    ctx: IntakeCtx,
    author: u8,
    author_name: &[u16],
    text: &[u16],
    color: Rgba,
    player_id: i32,
    my_player: i32,
) -> ChatHelperOut {
    if player_id == my_player {
        display_message(state, ctx, text, color, author, author_name)
    } else {
        ChatHelperOut::default()
    }
}

/// `BroadcastChatMessageAs(author, text, color, excludedPlayer)` (51-65), client branch: nothing when `netMode` is 1
/// (a client gets its messages from the server); with `netMode` 0 the local player sees it unless excluded.
/// The `Main.dedServ` broadcast is not ported.
#[allow(clippy::too_many_arguments)]
pub fn broadcast_chat_message_as(
    state: &mut ChatHelperState,
    ctx: IntakeCtx,
    author: u8,
    author_name: &[u16],
    text: &[u16],
    color: Rgba,
    excluded_player: i32,
    my_player: i32,
) -> ChatHelperOut {
    if ctx.net_mode != 1 && excluded_player != my_player {
        display_message(state, ctx, text, color, author, author_name)
    } else {
        ChatHelperOut::default()
    }
}

/// `ShowCachedMessages()` (105-114): every cached line, oldest first, through `Main.NewTextMultiline` (a sound each).
/// The cache is kept; `clear_delayed_messages_cache` empties it (Main.cs 4038).
pub fn show_cached_messages(state: &ChatHelperState) -> ChatHelperOut {
    let mut out = ChatHelperOut::default();
    for m in &state.cached {
        out.events.push(ChatHelperEvent::MonitorNewTextMultiline { text: m.text.clone(), color: m.color });
        out.events.push(ChatHelperEvent::PlaySound(SOUND_TEXT));
    }
    out
}

/// `ClearDelayedMessagesCache()` (116-119).
pub fn clear_delayed_messages_cache(state: &mut ChatHelperState) {
    state.cached.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    const WHITE: Rgba = [255, 255, 255, 255];
    const RED: Rgba = [255, 0, 0, 255];
    const CLIENT_GAME: IntakeCtx = IntakeCtx { net_mode: 0, game_menu: false };
    const CLIENT_MENU: IntakeCtx = IntakeCtx { net_mode: 1, game_menu: true };
    const CLIENT_IN_WORLD: IntakeCtx = IntakeCtx { net_mode: 1, game_menu: false };

    #[test]
    fn name_tag_escapes_brackets() {
        assert_eq!(name_tag(&u("Bob")), u("[n:Bob]"));
        assert_eq!(name_tag(&u("a[b]")), u("[n:a\\[b\\]]"));
    }

    #[test]
    fn a_message_without_author_goes_to_the_monitor_with_the_sound() {
        let mut st = ChatHelperState::default();
        let out = display_message(&mut st, CLIENT_GAME, &u("hello"), WHITE, AUTHOR_NONE, &[]);
        assert_eq!(
            out.events,
            vec![
                ChatHelperEvent::MonitorNewTextMultiline { text: u("hello"), color: WHITE },
                ChatHelperEvent::PlaySound(SOUND_TEXT),
            ]
        );
        assert!(st.cached.is_empty());
    }

    #[test]
    fn an_author_gets_an_overhead_bubble_and_the_name_tag() {
        let mut st = ChatHelperState::default();
        let out = display_message(&mut st, CLIENT_GAME, &u("hi"), RED, 3, &u("Bob"));
        assert_eq!(out.events[0], ChatHelperEvent::ChatOverhead { player: 3, text: u("hi"), color: RED, time: 400 });
        assert_eq!(out.events[1], ChatHelperEvent::MonitorNewTextMultiline { text: u("[n:Bob] hi"), color: RED });
    }

    #[test]
    fn a_client_in_the_game_menu_caches_and_the_cache_replays_in_order_then_clears() {
        // Three messages before the world is ready: nothing reaches the monitor, nothing plays.
        let mut st = ChatHelperState::default();
        for line in ["one", "two", "three"] {
            let out = display_message(&mut st, CLIENT_MENU, &u(line), WHITE, AUTHOR_NONE, &[]);
            assert!(out.events.is_empty(), "{line} is cached");
        }
        assert_eq!(st.cached.len(), 3);
        // The world is ready: the cache replays oldest first, a sound each, and then it is cleared.
        let replay = show_cached_messages(&st);
        let texts: Vec<Vec<u16>> = replay
            .events
            .iter()
            .filter_map(|e| match e {
                ChatHelperEvent::MonitorNewTextMultiline { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, vec![u("one"), u("two"), u("three")]);
        assert_eq!(replay.events.iter().filter(|e| **e == ChatHelperEvent::PlaySound(SOUND_TEXT)).count(), 3);
        clear_delayed_messages_cache(&mut st);
        assert!(st.cached.is_empty());
        // After the world is ready the same intake goes straight to the monitor.
        let after = display_message(&mut st, CLIENT_IN_WORLD, &u("four"), WHITE, AUTHOR_NONE, &[]);
        assert_eq!(after.events[0], ChatHelperEvent::MonitorNewTextMultiline { text: u("four"), color: WHITE });
        assert!(st.cached.is_empty());
    }

    #[test]
    fn a_cached_author_message_keeps_its_name_tag_in_the_cache() {
        let mut st = ChatHelperState::default();
        let out = display_message(&mut st, CLIENT_MENU, &u("gg"), RED, 1, &u("Ann"));
        assert_eq!(out.events, vec![ChatHelperEvent::ChatOverhead { player: 1, text: u("gg"), color: RED, time: 400 }]);
        assert_eq!(st.cached, vec![CachedMessage { text: u("[n:Ann] gg"), color: RED }]);
    }

    #[test]
    fn the_send_to_client_shows_only_for_my_player() {
        let mut st = ChatHelperState::default();
        let other = send_chat_message_to_client_as(&mut st, CLIENT_GAME, AUTHOR_NONE, &[], &u("x"), WHITE, 2, 1);
        assert!(other.events.is_empty());
        let mine = send_chat_message_to_client_as(&mut st, CLIENT_GAME, AUTHOR_NONE, &[], &u("x"), WHITE, 1, 1);
        assert_eq!(mine.events[0], ChatHelperEvent::MonitorNewTextMultiline { text: u("x"), color: WHITE });
    }

    #[test]
    fn a_client_broadcast_does_nothing_and_a_single_player_broadcast_skips_the_excluded_player() {
        let mut st = ChatHelperState::default();
        let client = broadcast_chat_message_as(&mut st, CLIENT_IN_WORLD, AUTHOR_NONE, &[], &u("x"), WHITE, -1, 0);
        assert!(client.events.is_empty());
        let excluded = broadcast_chat_message_as(&mut st, CLIENT_GAME, AUTHOR_NONE, &[], &u("x"), WHITE, 0, 0);
        assert!(excluded.events.is_empty());
        let shown = broadcast_chat_message_as(&mut st, CLIENT_GAME, AUTHOR_NONE, &[], &u("x"), WHITE, -1, 0);
        assert_eq!(shown.events.len(), 2);
    }

    #[test]
    fn display_on_client_has_no_author() {
        let mut st = ChatHelperState::default();
        let out = display_message_on_client(&mut st, CLIENT_GAME, &u("sys"), WHITE);
        assert_eq!(out.events[0], ChatHelperEvent::MonitorNewTextMultiline { text: u("sys"), color: WHITE });
    }
}
