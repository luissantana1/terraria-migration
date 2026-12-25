//! What the player types: vanilla's chat commands (Terraria/Chat/ChatCommandProcessor.cs, Commands/), in single player, and the lines of the chat.

use crate::given::text;
use crate::state::{emote_bubble, world_ui_anchor};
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
    let p = g.main.player.get().at(g.main.my_player.get() as usize).get();
    if p.dead.get() {
        return;
    }
    emote_bubble::new_bubble(g, id, world_ui_anchor::new_entity(g, Entity::Player(p.clone())), 360);
    emote_bubble::check_for_np_cs_to_react_to_emote_bubble(g, id, p);
}

/// A line of the player (`Main.DoUpdate_HandleChat`).
pub fn say(g: &Game, line: &str) {
    if line.is_empty() {
        return;
    }
    let me = g.main.my_player.get();
    let p = g.main.player.get().at(me as usize).get();
    let tell = |text: Str, c: Color| sync::broadcast_chat_message(g, text, c, -1);
    let (server, death) = (g.chat_colors.server_message.get(), g.chat_colors.death.get());
    let (orange, name) = (Color::new_i32_i32_i32(200, 100, 0), p.name.get());
    let deaths = |many: &str, one: &str, n: i32| text(g, &Str::new(if n == 1 { one } else { many }), &[("0", name.clone()), ("1", Str::new(&n.to_string()))]);
    let Some((command, rest)) = find(g, line) else {
        if let Some(id) = alias(g, line) {
            return emote(g, id);
        }
        // `Player.ChatColor`.
        let color = match p.difficulty.get() {
            1 => g.main.mc_color.get(),
            2 => g.main.hc_color.get(),
            _ => Color::white(),
        };
        return sync::display_message(g, Str::new(line), color, me as u8);
    };
    match command {
        "Party" => tell(text(g, &Str::new("LegacyMultiplayer.10"), &[]), server),
        "Roll" => {
            let n = g.rand().next_i32_i32(1, 101);
            tell(Str::new(&format!("*{} {} {n}", name.0.as_deref().unwrap_or(""), word(g, "LegacyMultiplayer.9"))), g.chat_colors.server_message.get());
        }
        "Emote" if !rest.is_empty() => tell(Str::new(&format!("*{} {rest}", name.0.as_deref().unwrap_or(""))), orange),
        "Playing" => tell(name.clone(), server),
        "RPS" if !p.dead.get() => emote(g, g.rand().next_from_list(&Arr::from_vec(vec![37, 38, 36]))),
        "Emoji" => {
            let all = emotes(g);
            let id = match rest.trim().parse::<i32>() {
                Ok(n) => Some(n).filter(|n| (0..g.emote_id.count.get()).contains(n)),
                Err(_) => all.iter().find(|(_, key)| word(g, key).to_lowercase() == rest.to_lowercase()).map(|e| e.0),
            };
            id.into_iter().for_each(|id| emote(g, id));
        }
        "Help" => {
            let lines: Vec<String> = COMMANDS.iter().map(|c| format!("ChatCommandDescription.{c}")).filter(|k| known(g, k)).map(|k| word(g, &k)).collect();
            tell(Str::new(&(lines.join("\n") + "\n")), server);
        }
        "Death" | "AllDeath" => tell(deaths("LegacyMultiplayer.23", "LegacyMultiplayer.25", p.number_of_deaths_pve.get()), death),
        "PVPDeath" | "AllPVPDeath" => tell(deaths("LegacyMultiplayer.24", "LegacyMultiplayer.26", p.number_of_deaths_pvp.get()), death),
        _ => {}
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
