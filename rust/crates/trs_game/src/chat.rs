//! What the player types: vanilla's chat commands (Terraria/Chat/ChatCommandProcessor.cs, Commands/), and the lines of the chat.

use crate::given::{format, text};
use crate::state::{emote_bubble, net_message, world_ui_anchor};
use crate::{entity::Entity, game::Game, sync};
use trs_worldgen::rt::{Arr, Str};
use trs_worldgen::vals::Color;

/// The commands by their name in the texts, in the order of `ChatInitializer.Load`.
const COMMANDS: [&str; 12] = ["Party", "Roll", "Emote", "Playing", "RPS", "Emoji", "Help", "Death", "PVPDeath", "AllDeath", "AllPVPDeath", "BossDamage"];

fn word(g: &Game, key: &str) -> String {
    text(g, &Str::new(key), &[]).0.as_deref().unwrap_or("").to_string()
}
fn known(g: &Game, key: &str) -> bool {
    g.language.borrow().as_ref().is_some_and(|l| l.manager.exists(key))
}

/// `Utils.ParseCommandPrefix`: what follows the command, if the line begins with it.
fn after<'a>(line: &'a str, command: &str) -> Option<&'a str> {
    let head = line.get(..command.len()).filter(|h| !command.is_empty() && h.to_lowercase() == command.to_lowercase())?;
    let rest = &line[head.len()..];
    if rest.is_empty() { Some(rest) } else { rest.strip_prefix(' ') }
}

fn find(g: &Game, line: &str) -> Option<(&'static str, String)> {
    for name in COMMANDS {
        let key = format!("ChatCommand.{name}");
        let keys = if known(g, &key) { vec![key] } else { (0..4).map(|n| format!("{key}_{n}")).filter(|k| known(g, k)).collect() };
        if let Some(rest) = keys.iter().find_map(|k| after(line, &word(g, k))) {
            return Some((name, rest.to_string()));
        }
    }
    None
}

/// The emotes that have a name: number and key.
fn emotes(g: &Game) -> Vec<(i32, String)> {
    let language = g.language.borrow();
    let Some(l) = language.as_ref() else { return vec![] };
    (0..1000).map(|i| (i, l.lang.emoji_name(&l.manager, i).key().to_string())).filter(|e| e.1.starts_with("EmojiName.")).collect()
}

/// A shorter word for a command (`/love` for `/e love`).
fn alias(g: &Game, line: &str) -> Option<i32> {
    emotes(g).into_iter().find(|(_, key)| after(line, &word(g, &key.replacen("EmojiName", "EmojiCommand", 1))).is_some()).map(|e| e.0)
}

fn emote(g: &Game, id: i32) {
    let me = g.main.my_player.get();
    let p = g.main.player.get().at(me as usize).get();
    if g.main.net_mode.get() != 0 {
        return net_message::send_data(g, 120, -1, -1, Str::default(), me, id as f32, 0.0, 0.0, 0, 0, 0);
    }
    emote_bubble::new_bubble(g, id, world_ui_anchor::new_entity(g, Entity::Player(p.clone())), 360);
    emote_bubble::check_for_np_cs_to_react_to_emote_bubble(g, id, p);
}

/// A line of the player (`Main.DoUpdate_HandleChat`, `ChatCommandProcessor.CreateOutgoingMessage`): emotes are his own computer's, the rest is the server's.
pub fn say(g: &Game, line: &str) {
    if line.is_empty() {
        return;
    }
    let me = g.main.my_player.get();
    if crate::mods::settings::is_command(g, line) {
        return if g.main.net_mode.get() == 1 { crate::net::send_line_from_client(g, "Mod", line) } else { crate::mods::settings::command(g, me, line) };
    }
    let dead = g.main.player.get().at(me as usize).get().dead.get();
    let (command, rest) = match find(g, line) {
        Some(c) => c,
        None => match alias(g, line) {
            Some(_) if dead => return,
            Some(id) => return emote(g, id),
            None => ("Say", line.to_string()),
        },
    };
    match command {
        "RPS" | "Emoji" if dead => {}
        "RPS" => emote(g, g.rand().next_from_list(&Arr::from_vec(vec![37, 38, 36]))),
        "Emoji" => {
            let all = emotes(g);
            let id = match rest.trim().parse::<i32>() {
                Ok(n) => Some(n).filter(|n| (0..g.emote_id.count.get()).contains(n)),
                Err(_) => all.iter().find(|(_, key)| word(g, key).to_lowercase() == rest.to_lowercase()).map(|e| e.0),
            };
            id.into_iter().for_each(|id| emote(g, id));
        }
        _ if g.main.net_mode.get() == 1 => crate::net::send_line_from_client(g, command, &rest),
        _ => incoming(g, me, command, &rest),
    }
}

/// `ChatCommandProcessor.ProcessIncomingMessage`: a line of a player at the server, or of the only player.
pub fn incoming(g: &Game, who: i32, command: &str, rest: &str) {
    let players = g.main.player.get();
    let p = players.at(who as usize).get();
    let all = || (0..255).map(|i| (i as i32, players.at(i).get())).filter(|(_, p)| p.active.get());
    let tell = |text: Str, c: Color| sync::broadcast_chat_message(g, text, c, -1);
    let answer = |text: Str, c: Color| sync::send_chat_message_to_client(g, text, c, who);
    let (server, death) = (g.chat_colors.server_message.get(), g.chat_colors.death.get());
    let (orange, name) = (Color::new_i32_i32_i32(200, 100, 0), p.name.get());
    let deaths = |many: &str, one: &str, name: Str, n: i32| tell(text(g, &Str::new(if n == 1 { one } else { many }), &[("", name), ("", Str::new(&n.to_string()))]), death);
    match command {
        "Party" => {
            let team = p.team.get();
            if team == 0 || g.main.net_mode.get() == 0 {
                answer(text(g, &Str::new("LegacyMultiplayer.10"), &[]), server);
            } else if !rest.is_empty() {
                let c = g.main.team_color.get().at(team as usize).get();
                (0..255).filter(|i| players.at(*i as usize).get().team.get() == team).for_each(|i| sync::send_chat_message_to_client_as(g, who as u8, Str::new(rest), c, i));
            }
        }
        "Roll" => {
            let n = g.rand().next_i32_i32(1, 101);
            tell(format(g, &Str::new("*{0} {1} {2}"), &[("", name), ("", text(g, &Str::new("LegacyMultiplayer.9"), &[])), ("", Str::new(&n.to_string()))]), server);
        }
        "Emote" => {
            if !rest.is_empty() {
                tell(Str::new(&format!("*{} {rest}", name.0.as_deref().unwrap_or(""))), orange);
            }
        }
        "Playing" => answer(Str::new(&all().map(|(_, p)| p.name.get().0.as_deref().unwrap_or("").to_string()).collect::<Vec<_>>().join(", ")), server),
        "RPS" | "Emoji" => {}
        "Mod" => crate::mods::settings::command(g, who, rest),
        "Help" => {
            let keys: Vec<Str> = COMMANDS.iter().map(|c| format!("ChatCommandDescription.{c}")).filter(|k| known(g, k)).map(|k| text(g, &Str::new(&k), &[])).collect();
            let pattern: String = (0..keys.len()).map(|i| format!("{{{i}}}\n")).collect();
            answer(format(g, &Str::new(&pattern), &keys.into_iter().map(|k| ("", k)).collect::<Vec<_>>()), server);
            crate::mods::settings::commands(g).iter().for_each(|c| answer(Str::new(&format!("/{c}")), server));
        }
        "Death" => deaths("LegacyMultiplayer.23", "LegacyMultiplayer.25", name, p.number_of_deaths_pve.get()),
        "PVPDeath" => deaths("LegacyMultiplayer.24", "LegacyMultiplayer.26", name, p.number_of_deaths_pvp.get()),
        "AllDeath" | "AllPVPDeath" => {
            let pvp = command == "AllPVPDeath";
            let mut list: Vec<(Str, i32)> = all().map(|(_, p)| (p.name.get(), if pvp { p.number_of_deaths_pvp.get() } else { p.number_of_deaths_pve.get() })).collect();
            list.sort_by_key(|l| -l.1);
            let (many, one) = if pvp { ("LegacyMultiplayer.24", "LegacyMultiplayer.26") } else { ("LegacyMultiplayer.23", "LegacyMultiplayer.25") };
            list.into_iter().for_each(|(name, n)| deaths(many, one, name, n));
        }
        // The report of the last boss fights is not in the port yet; nothing is answered, as before.
        "BossDamage" => {}
        _ => {
            // `Player.ChatColor`.
            let color = match p.difficulty.get() {
                1 => g.main.mc_color.get(),
                2 => g.main.hc_color.get(),
                _ => Color::white(),
            };
            sync::broadcast_chat_message_as(g, who as u8, Str::new(rest), color, -1);
        }
    }
}

/// One line of the chat (`RemadeChatMonitor`).
pub struct Line {
    pub text: String,
    pub color: Color,
    pub time: i32,
}

/// `Main.chatMonitor`: the newest line first. The client breaks them for itself.
#[derive(Default)]
pub struct Monitor(pub Vec<Line>);

impl Monitor {
    /// The lines of a tick (`ChatHelper.DisplayMessage`): what somebody said also stands over his head.
    pub fn take(&mut self, g: &Game, events: Vec<sync::SyncEvent>) {
        self.0.iter_mut().for_each(|l| l.time = (l.time - 1).max(0));
        let me = g.main.my_player.get();
        for e in events.into_iter().filter(|e| e.message == sync::MODULE && e.number == 1 && [-1, me].contains(&e.to) && e.except != me) {
            let [r, green, b] = e.numbers.map(|v| v as i32);
            let color = Color::new_i32_i32_i32(r, green, b);
            let mut text = e.text.unwrap_or_default();
            if (0..255).contains(&e.more[0]) {
                let p = g.main.player.get().at(e.more[0] as usize).get();
                let mut over = p.chat_overhead.get();
                over.chat_text = Str::new(&text);
                over.time_left = 400;
                over.color = color;
                p.chat_overhead.set(over);
                let name = p.name.get().0.as_deref().unwrap_or("").replace('[', "\\[").replace(']', "\\]");
                text = format!("[n:{name}] {text}");
            }
            self.0.insert(0, Line { text, color, time: 600 });
        }
        self.0.truncate(500);
    }
}
