//! Plan 72, 10a.12: drives the profile actions against a linked host on a SCRATCH profile copy and prints what the host's lists and the
//! files say after each. `TRS_HOST_CMD="<host on a scratch copy>" profile_probe [ticks] [port]`. The host's save directory must be a
//! scratch copy (scratch-repro/profile-run.sh makes one); this program never names a path itself, it only echoes the host's own list.
use std::time::Instant;

use terraria_rs::player::PlayerLocalInput;
use trs_client::host_link::{HostLink, ENV_HOST_PORT};
use trs_client::profile_actions::ProfileAction as A;

fn main() {
    let port: u16 = std::env::args().nth(2).and_then(|s| s.parse().ok()).or_else(|| std::env::var(ENV_HOST_PORT).ok().and_then(|s| s.parse().ok())).unwrap_or(27016);
    let mut link = match HostLink::spawn(port) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("profile_probe: {e}");
            std::process::exit(2);
        }
    };
    let input = PlayerLocalInput::default();
    let mut lists: Option<trs_client::menu_lists::HostMenuLists> = None;
    let t0 = Instant::now();
    let mut first_player = String::new();
    let mut second_player = String::new();
    let mut world_fav = String::new();
    let mut world_del = String::new();
    for k in 0..90u32 {
        let (frame, _) = match link.step_with(&input, None) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("profile_probe: {e}");
                std::process::exit(1);
            }
        };
        if let Some(l) = frame.menu_lists.clone() {
            lists = Some(l);
        }
        let l = lists.as_ref();
        let show = |tag: &str| {
            if let Some(l) = l {
                let p: Vec<String> = l.players.iter().map(|p| format!("{}{}@{}", p.name, if p.is_favorite { "*" } else { "" }, p.file_name)).collect();
                let w: Vec<String> = l.worlds.iter().map(|w| format!("{}{}", w.file_name, if w.is_favorite { "*" } else { "" })).collect();
                println!("tick {k} {tag}: players {p:?} worlds {w:?}");
            }
        };
        match k {
            10 => {
                if let Some(l) = l {
                    first_player = l.players.iter().find(|p| p.file_name == "a2").map(|p| p.id.clone()).unwrap_or_default();
                    second_player = l.players.iter().find(|p| p.file_name == "b2").map(|p| p.id.clone()).unwrap_or_default();
                    world_fav = l.worlds.iter().find(|w| w.file_name == "The_Dope_Base").map(|w| w.id.clone()).unwrap_or_default();
                    world_del = l.worlds.iter().find(|w| w.file_name == "probe_expert").map(|w| w.id.clone()).unwrap_or_default();
                }
                show("initial");
                link.queue_profile(A::SelectCharacter(first_player.clone()));
            }
            20 => {
                show("after select");
                link.queue_profile(A::FavoriteCharacter(first_player.clone()));
                link.queue_profile(A::FavoriteWorld(world_fav.clone()));
            }
            30 => {
                show("after favourites");
                link.queue_profile(A::RenameCharacter(second_player.clone(), "Renamed Guy".into()));
            }
            40 => {
                show("after rename");
                link.queue_profile(A::DeleteWorld(world_del.clone()));
                link.queue_profile(A::DeleteCharacter(first_player.clone()));
            }
            50 => {
                show("after deletes (the active character is refused)");
                link.queue_profile(A::SaveCharacter);
            }
            60 => show("after save"),
            _ => {}
        }
        if k == 25 || k == 55 {
            if let Some(p) = frame.snapshot.items.iter().take(3).map(|r| i32::from(r.rec.type_)).collect::<Vec<_>>().into() {
                let p: Vec<i32> = p;
                println!("tick {k}: slots 0-2 {p:?}");
            }
        }
    }
    println!("elapsed {:.1} s", t0.elapsed().as_secs_f64());
    let _ = link.shutdown();
}
