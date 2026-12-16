//! The client part of the chat command layer (8e2l): `ChatMessage` (Chat/ChatMessage.cs 1-76, the outgoing side),
//! `ChatCommandProcessor.CreateOutgoingMessage` and the prefix parse (Chat/ChatCommandProcessor.cs 143-173),
//! `ChatCommandId` (the names of the commands, Chat/ChatCommandId.cs 8-25), and `Utils.ParseCommandPrefix` (Utils.cs
//! 2991-3008) with `LocalizedText.ParseCommandPrefix` (Localization/LocalizedText.cs 186-193: the localized value,
//! then the English one).
//!
//! Caller inputs: the command table (the localized values of `ChatCommand.<Name>` and `ChatCommand.<Name>_<n>` in
//! registration order, with their English values, and the aliases with their evaluated results): the strings come
//! from `trs_lang` (8b5). Output: the command id, the remainder text, and `pending_hook`, which names a command whose
//! `ProcessOutgoingMessage` is not ported (Emoji and RPS: their bodies play emote bubbles, draw `Main.rand` and send
//! emote 120, see the 8e2l status). Every other command's outgoing hook is empty (checked in the pristine source).
//!
//! Not ported here: `ProcessIncomingMessage` and the command bodies (the server side, 8e2m, decision 2), the wire
//! format (`Serialize`, `Deserialize`, `GetMaxSerializedSize`: the netcode's, step 13), and `SendChatMessageFromClient`
//! (decision 1).

/// `ChatCommandId`: the attribute name of a command (`ChatCommandAttribute.Name`); the empty name is the id of a type
/// with no attribute (`FromType` returns a null name, serialized as "").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChatCommandId(pub &'static str);

pub const PARTY: ChatCommandId = ChatCommandId("Party");
pub const ROLL: ChatCommandId = ChatCommandId("Roll");
pub const EMOTE: ChatCommandId = ChatCommandId("Emote");
pub const LIST_PLAYERS: ChatCommandId = ChatCommandId("Playing");
pub const ROCK_PAPER_SCISSORS: ChatCommandId = ChatCommandId("RPS");
pub const EMOJI: ChatCommandId = ChatCommandId("Emoji");
pub const HELP: ChatCommandId = ChatCommandId("Help");
pub const DEATH: ChatCommandId = ChatCommandId("Death");
pub const PVP_DEATH: ChatCommandId = ChatCommandId("PVPDeath");
pub const ALL_DEATH: ChatCommandId = ChatCommandId("AllDeath");
pub const ALL_PVP_DEATH: ChatCommandId = ChatCommandId("AllPVPDeath");
pub const BOSS_DAMAGE: ChatCommandId = ChatCommandId("BossDamage");
/// `SayChatCommand`, the default command (`AddDefaultCommand<SayChatCommand>`, ChatInitializer.cs 29).
pub const SAY: ChatCommandId = ChatCommandId("Say");

/// The commands in `ChatInitializer.Load` registration order (the order their localized keys are added).
pub const REGISTRATION_ORDER: [ChatCommandId; 12] = [
    PARTY,
    ROLL,
    EMOTE,
    LIST_PLAYERS,
    ROCK_PAPER_SCISSORS,
    EMOJI,
    HELP,
    DEATH,
    PVP_DEATH,
    ALL_DEATH,
    ALL_PVP_DEATH,
    BOSS_DAMAGE,
];

/// Whether the command's `ProcessOutgoingMessage` has a body (Emoji and RPS only; the others are empty).
pub fn has_outgoing_hook(id: ChatCommandId) -> bool {
    id == EMOJI || id == ROCK_PAPER_SCISSORS
}

/// One key of `_localizedCommands`: a localized value, its English value, and the command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalizedCommand {
    pub value: Vec<u16>,
    pub english: Vec<u16>,
    pub id: ChatCommandId,
}

/// One entry of `_aliases`: a localized alias, its English value, and the evaluated `Func<string>` result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalizedAlias {
    pub value: Vec<u16>,
    pub english: Vec<u16>,
    pub result: Vec<u16>,
}

/// The processor's client tables, in insertion order (the order the dictionaries enumerate).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandTable {
    pub commands: Vec<LocalizedCommand>,
    pub aliases: Vec<LocalizedAlias>,
}

/// `ChatMessage` on the sending side: the command, the text, and whether it was consumed (not sent).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutgoingMessage {
    pub command: ChatCommandId,
    pub text: Vec<u16>,
    /// `IsConsumed`: always false here (the outgoing hooks that consume are pending, see `pending_hook`).
    pub consumed: bool,
    /// The command whose `ProcessOutgoingMessage` must run before the message is sent (not ported: Emoji, RPS).
    pub pending_hook: Option<ChatCommandId>,
}

/// The alias chain bound: vanilla recurses without a limit; a real alias never leads to another alias.
pub const MAX_ALIAS_DEPTH: usize = 8;

fn fold(c: u16) -> u16 {
    if (b'A' as u16..=b'Z' as u16).contains(&c) {
        return c + 32;
    }
    if c < 128 {
        return c;
    }
    match char::from_u32(c as u32) {
        Some(ch) => {
            let mut lower = ch.to_lowercase();
            match (lower.next(), lower.next()) {
                (Some(l), None) if (l as u32) <= 0xFFFF => l as u16,
                _ => c,
            }
        }
        None => c,
    }
}

/// `Utils.ParseCommandPrefix(text, prefix, out remainder)` (Utils.cs 2991-3008): a case-insensitive prefix that is the
/// whole text, or is followed by one space; the remainder is what follows that space.
pub fn parse_prefix(text: &[u16], prefix: &[u16]) -> Option<Vec<u16>> {
    if text.len() < prefix.len() || !text.iter().zip(prefix).all(|(&a, &b)| fold(a) == fold(b)) {
        return None;
    }
    if text.len() == prefix.len() {
        return Some(Vec::new());
    }
    if text[prefix.len()] != b' ' as u16 {
        return None;
    }
    Some(text[prefix.len() + 1..].to_vec())
}

/// `LocalizedText.ParseCommandPrefix(text, out remainder)` (LocalizedText.cs 186-193): the localized value first, then
/// the English value.
pub fn parse_localized_prefix(text: &[u16], value: &[u16], english: &[u16]) -> Option<Vec<u16>> {
    parse_prefix(text, value).or_else(|| parse_prefix(text, english))
}

/// `ParseCommandPrefix<T>` (ChatCommandProcessor.cs 143-156): the first key that matches, in table order.
fn parse_table_prefix<'a, T>(text: &[u16], entries: &'a [T], key: impl Fn(&T) -> (&[u16], &[u16])) -> Option<(Vec<u16>, &'a T)> {
    for e in entries {
        let (value, english) = key(e);
        if let Some(rem) = parse_localized_prefix(text, value, english) {
            return Some((rem, e));
        }
    }
    None
}

fn create(table: &CommandTable, text: &[u16], depth: usize) -> OutgoingMessage {
    let plain = OutgoingMessage { command: SAY, text: text.to_vec(), consumed: false, pending_hook: None };
    if let Some((rem, entry)) = parse_table_prefix(text, &table.commands, |c| (&c.value, &c.english)) {
        let hook = has_outgoing_hook(entry.id).then_some(entry.id);
        return OutgoingMessage { command: entry.id, text: rem, consumed: false, pending_hook: hook };
    }
    if let Some((_, alias)) = parse_table_prefix(text, &table.aliases, |a| (&a.value, &a.english)) {
        if depth < MAX_ALIAS_DEPTH {
            return create(table, &alias.result, depth + 1);
        }
    }
    plain
}

/// `ChatCommandProcessor.CreateOutgoingMessage(text)` (158-173): the command prefix, then the aliases (whose result is
/// parsed again), else the text as a `SayChatCommand`.
pub fn create_outgoing_message(table: &CommandTable, text: &[u16]) -> OutgoingMessage {
    create(table, text, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// The English values of `Terraria.Localization.Content.en-US.Game.json` (`ChatCommand`); the localized values
    /// are the same here (fixture). `Emoji` has two keys, `Emoji_0` and `Emoji_1`; `Playing` is not used.
    fn table() -> CommandTable {
        let key = |v: &str, id: ChatCommandId| LocalizedCommand { value: u(v), english: u(v), id };
        CommandTable {
            commands: vec![
                key("/p", PARTY),
                key("/me", EMOTE),
                key("/emoji", EMOJI),
                key("/e", EMOJI),
                key("/help", HELP),
                key("/rps", ROCK_PAPER_SCISSORS),
                key("/death", DEATH),
                key("/bossdamage", BOSS_DAMAGE),
            ],
            aliases: vec![LocalizedAlias { value: u("/zz"), english: u("/zz"), result: u("/help") }],
        }
    }

    #[test]
    fn plain_text_is_a_say_message() {
        let m = create_outgoing_message(&table(), &u("hello there"));
        assert_eq!(m, OutgoingMessage { command: SAY, text: u("hello there"), consumed: false, pending_hook: None });
    }

    #[test]
    fn a_command_prefix_strips_the_prefix_and_one_space() {
        let m = create_outgoing_message(&table(), &u("/p hi there"));
        assert_eq!((m.command, m.text), (PARTY, u("hi there")));
        assert_eq!(m.pending_hook, None);
    }

    #[test]
    fn the_prefix_is_case_insensitive_and_must_end_at_a_space() {
        let m = create_outgoing_message(&table(), &u("/P hi"));
        assert_eq!((m.command, m.text), (PARTY, u("hi")));
        // "/pa" is not "/p" followed by a space: the text is a say message.
        let m = create_outgoing_message(&table(), &u("/pa hi"));
        assert_eq!((m.command, m.text), (SAY, u("/pa hi")));
    }

    #[test]
    fn a_bare_command_has_an_empty_remainder() {
        let m = create_outgoing_message(&table(), &u("/me"));
        assert_eq!((m.command, m.text), (EMOTE, Vec::new()));
    }

    #[test]
    fn the_first_matching_key_wins_and_the_longer_one_is_not_a_prefix_match() {
        // "/emoji 3" does not match "/e" (the next character is not a space), so it is the Emoji command with "3".
        let m = create_outgoing_message(&table(), &u("/emoji 3"));
        assert_eq!((m.command, m.text.clone()), (EMOJI, u("3")));
        let m = create_outgoing_message(&table(), &u("/e 3"));
        assert_eq!((m.command, m.text), (EMOJI, u("3")));
    }

    #[test]
    fn the_emoji_and_rps_hooks_are_pending_and_the_others_are_not() {
        assert_eq!(create_outgoing_message(&table(), &u("/rps")).pending_hook, Some(ROCK_PAPER_SCISSORS));
        assert_eq!(create_outgoing_message(&table(), &u("/e 2")).pending_hook, Some(EMOJI));
        assert_eq!(create_outgoing_message(&table(), &u("/help")).pending_hook, None);
        assert_eq!(create_outgoing_message(&table(), &u("/bossdamage")).pending_hook, None);
    }

    #[test]
    fn an_alias_is_parsed_again_from_its_result() {
        // "/zz" is an alias for "/help": the result is parsed, and the command is Help with an empty text.
        let m = create_outgoing_message(&table(), &u("/zz anything"));
        assert_eq!((m.command, m.text), (HELP, Vec::new()));
    }

    #[test]
    fn a_self_referential_alias_stops_at_the_depth_bound() {
        let mut t = table();
        t.aliases = vec![LocalizedAlias { value: u("/loop"), english: u("/loop"), result: u("/loop") }];
        let m = create_outgoing_message(&t, &u("/loop"));
        assert_eq!((m.command, m.text), (SAY, u("/loop")));
    }

    #[test]
    fn the_localized_value_is_tried_before_the_english_one() {
        // The localized value "/partie" (fixture) matches first; the English "/p" is the fallback for the same key.
        let t = CommandTable {
            commands: vec![LocalizedCommand { value: u("/partie"), english: u("/p"), id: PARTY }],
            aliases: vec![],
        };
        assert_eq!(create_outgoing_message(&t, &u("/partie a")).text, u("a"));
        assert_eq!(create_outgoing_message(&t, &u("/p a")).text, u("a"));
    }

    #[test]
    fn the_registration_order_has_twelve_commands_and_only_two_hooks() {
        assert_eq!(REGISTRATION_ORDER.len(), 12);
        let hooks: Vec<ChatCommandId> = REGISTRATION_ORDER.iter().copied().filter(|&c| has_outgoing_hook(c)).collect();
        assert_eq!(hooks, vec![ROCK_PAPER_SCISSORS, EMOJI]);
        assert_eq!(SAY.0, "Say");
    }
}
