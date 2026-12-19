//! Plan 72, 10a.12 close-out 2b: selects one character (by file name) on a linked host over a SCRATCH profile copy, runs `ticks` ticks,
//! then saves it (`profile_adopt <file name, e.g. b2> [ticks_before_save] [port]`; the save is queued on tick 4 + ticks, so 0 ticks
//! saves right after the adoption). `TRS_HOST_CMD="<host on a scratch copy>"`. Never names a path; the host writes its own scratch copy.
use terraria_rs::player::PlayerLocalInput;
use trs_client::host_link::HostLink;
use trs_client::profile_actions::ProfileAction as A;

fn main() {
    let name = std::env::args().nth(1).unwrap_or_else(|| "a2".into());
    let ticks: u32 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let port: u16 = std::env::args().nth(3).and_then(|s| s.parse().ok()).unwrap_or(27151);
    let mut link = match HostLink::spawn(port) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("profile_adopt: {e}");
            std::process::exit(2);
        }
    };
    let input = PlayerLocalInput::default();
    let mut lists: Option<trs_client::menu_lists::HostMenuLists> = None;
    let mut id = String::new();
    let end = 12 + ticks + 6;
    for k in 0..end {
        let (frame, _) = match link.step_with(&input, None) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("profile_adopt: {e}");
                std::process::exit(1);
            }
        };
        if let Some(l) = frame.menu_lists.clone() {
            lists = Some(l);
        }
        if k == 10 {
            id = lists.as_ref().and_then(|l| l.players.iter().find(|p| p.file_name == name).map(|p| p.id.clone())).unwrap_or_default();
            println!("select {name}: id {id:?}");
            link.queue_profile(A::SelectCharacter(id.clone()));
        }
        if k == 12 + ticks {
            link.queue_profile(A::SaveCharacter);
        }
    }
    let _ = link.shutdown();
}
