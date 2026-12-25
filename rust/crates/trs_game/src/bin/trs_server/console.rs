//! The lines at the console of a running server (`Main.startDedInputCallBack`).

use crate::{clear, equals, parse_prefix, save, text};
use trs_game::net::server::Server;
use trs_game::state::{liquid, net_message};
use trs_game::{given, sync};
use trs_net::tcp::Door;
use trs_worldgen::rt::Str;
use trs_worldgen::vals::Color;

/// In the order of the help.
const COMMANDS: [&str; 23] = [
    "Help", "Playing", "Clear", "Exit", "ExitNoSave", "Save", "Kick", "Ban", "Password", "SetPassword", "Version", "Time", "Port", "MaxPlayers", "Say", "MOTD",
    "SetMOTD", "Dawn", "Noon", "Dusk", "Midnight", "Settle", "Seed",
];

pub enum After {
    Go,
    Exit,
    ExitNoSave,
}

fn help(s: &Server) {
    println!("{}\n", text(&s.g, "CLI.AvailableCommands", &[]));
    let word = |c: &str| {
        let example = format!("CLI.{c}_Example");
        let has = s.g.language.borrow().as_ref().is_some_and(|l| l.manager.exists(&example));
        text(&s.g, &if has { example } else { format!("CLI.{c}_Command") }, &[])
    };
    let wide = COMMANDS.iter().map(|c| word(c).chars().count()).max().unwrap_or(0) + 2;
    COMMANDS.iter().for_each(|c| println!("{:wide$}{}", word(c), text(&s.g, &format!("CLI.{c}_Description"), &[])));
}

/// `Main.time` as a clock shows it.
fn clock(day: bool, time: f64) -> String {
    let mut h = (time + if day { 0.0 } else { 54000.0 }) / 86400.0 * 24.0 - 7.5 - 12.0;
    if h < 0.0 {
        h += 24.0;
    }
    let minutes = ((h - h.floor()) * 60.0) as i32;
    let half = if h >= 12.0 { "GameUI.TimePastMorning" } else { "GameUI.TimeAtMorning" };
    let hour = match h as i32 % 12 {
        0 => 12,
        n => n,
    };
    format!("{hour}:{minutes:02} {half}")
}

fn set_time(s: &Server, day: bool, time: f64) {
    s.g.main.day_time.set(day);
    s.g.main.time.set(time);
    net_message::send_data(&s.g, 7, -1, -1, Default::default(), 0, 0.0, 0.0, 0.0, 0, 0, 0);
}

/// Sends away whoever has the name; `ban`: for good.
fn send_away(s: &Server, name: &str, ban: bool) {
    let mut found = false;
    for (i, _) in s.names().into_iter().filter(|(_, n)| n.to_lowercase() == name.to_lowercase()) {
        found = true;
        if ban {
            if let Err(e) = trs_game::net::add_ban(&s.g, i) {
                println!("the ban list was not written: {e}");
            }
        }
        s.kick(i, given::text(&s.g, &Str::new(if ban { "CLI.BanMessage" } else { "CLI.KickMessage" }), &[]));
    }
    // Vanilla says nothing.
    if !found {
        println!("nobody is called {name}");
    }
}

pub fn line(s: &mut Server, door: &Door, password: &mut String, l: &str) -> After {
    let g = &s.g;
    let is = |c: &str| equals(g, l, &format!("CLI.{c}_Command"));
    let with = |c: &str| parse_prefix(l, &text(g, &format!("CLI.{c}_Command"), &[]));
    let show = |key: &str, words: &[&str]| println!("{}", text(g, key, words));
    if l.is_empty() {
    } else if is("Help") {
        help(s);
    } else if is("Settle") {
        if g.liquid.panic_mode.get() {
            show("CLI.WaterIsAlreadySettling", &[]);
        } else {
            liquid::start_panic(g);
        }
    } else if is("Dawn") {
        set_time(s, true, 0.0);
    } else if is("Dusk") {
        set_time(s, false, 0.0);
    } else if is("Noon") {
        set_time(s, true, 27000.0);
    } else if is("Midnight") {
        set_time(s, false, 16200.0);
    } else if is("ExitNoSave") {
        return After::ExitNoSave;
    } else if is("Exit") {
        return After::Exit;
    } else if is("Save") {
        save(s);
    } else if is("Time") {
        let t = clock(g.main.day_time.get(), g.main.time.get());
        let (t, half) = t.rsplit_once(' ').unwrap_or((&t, ""));
        show("CLI.Time", &[&format!("{t} {}", text(g, half, &[]))]);
    } else if is("MaxPlayers") {
        show("CLI.PlayerLimit", &[&g.main.max_net_players.get().to_string()]);
    } else if is("Port") {
        show("CLI.Port", &[&door.address.port().to_string()]);
    } else if is("Version") {
        show("CLI.Server", &[g.main.version_number.get().0.as_deref().unwrap_or("")]);
    } else if is("Clear") {
        clear();
    } else if is("Playing") {
        let all = s.names();
        all.iter().for_each(|(i, n)| println!("{n} ({})", g.net.address(*i).map_or(String::new(), |a| a.to_string())));
        match all.len() {
            0 => show("CLI.NoPlayers", &[]),
            1 => show("CLI.OnePlayerConnected", &[]),
            n => show("CLI.PlayersConnected", &[&n.to_string()]),
        }
    } else if is("MOTD") {
        let motd = g.main.motd.get();
        match motd.0.as_deref().unwrap_or("") {
            "" => show("CLI.NoMOTD", &[g.main.world_name.get().0.as_deref().unwrap_or("")]),
            m => show("CLI.MOTD", &[m]),
        }
    } else if let Some(m) = with("MOTD") {
        g.main.motd.set(Str::new(m));
    } else if is("Password") {
        if password.is_empty() { show("CLI.NoPassword", &[]) } else { show("CLI.Password", &[password]) }
    } else if let Some(p) = with("SetPassword") {
        *password = if p.trim().is_empty() { String::new() } else { p.to_string() };
        door.set_password(password);
        if password.is_empty() { show("CLI.PasswordDisabled", &[]) } else { show("CLI.PasswordSet", &[password]) }
    } else if let Some(t) = with("Say") {
        if t.trim().is_empty() {
            show("CLI.Say_Usage", &[]);
        } else {
            let t = given::text(g, &Str::new("CLI.ServerMessage"), &[("", Str::new(t))]);
            println!("{}", t.0.as_deref().unwrap_or(""));
            sync::broadcast_chat_message(g, t, Color::new_i32_i32_i32(255, 240, 20), -1);
        }
    } else if let Some(n) = with("Kick") {
        if n.trim().is_empty() { show("CLI.Kick_Usage", &[]) } else { send_away(s, n, false) }
    } else if let Some(n) = with("Ban") {
        if n.trim().is_empty() { show("CLI.Ban_Usage", &[]) } else { send_away(s, n, true) }
    } else if is("Seed") {
        let file = g.main.active_world_file_data.get().path.get();
        let info = std::fs::read(file.0.as_deref().unwrap_or("")).ok().and_then(|b| trs_world::wld::read_info(&b).ok());
        match info.filter(|i| i.generator_version != 0) {
            Some(i) => show("CLI.DisplaySeed", &[&i.full_seed_text()]),
            None => show("CLI.NoValidSeed", &[]),
        }
    } else {
        show("CLI.InvalidCommand", &[]);
    }
    After::Go
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_clock_reads_as_in_the_game() {
        let c = |day, t| super::clock(day, t).replace("GameUI.TimeAtMorning", "AM").replace("GameUI.TimePastMorning", "PM");
        assert_eq!([c(true, 0.0), c(true, 27000.0), c(false, 0.0), c(false, 16200.0)], ["4:30 AM", "12:00 PM", "7:30 PM", "12:00 AM"]);
    }
}
