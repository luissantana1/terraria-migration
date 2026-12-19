//! Plan 72, 10a.11 follow-up 0: what the first frames of a linked run hold, without a window: the hotbar's item rows, the local
//! player's map row (the minimap head), the NPC rows the layer would draw as stand-in boxes (type and count), and the first ticks'
//! wall times (the first-tick stall). `TRS_HOST_CMD="<host on a scratch copy>" cargo run --release -p trs_client --example linked_probe -- [ticks] [port]`
use std::collections::BTreeMap;
use std::time::Instant;

use terraria_rs::player::PlayerLocalInput;
use terraria_rs::sim::snapshot::SNAP_NPC;
use trs_client::host_link::{HostLink, TileRect, ENV_HOST_PORT};
use trs_client::npcs::{ported, Row};
use trs_client::tile_feed::TileFeed;
use trs_world::draw::Area;
use trs_world::World;

fn main() {
    let ticks: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let port: u16 = std::env::args().nth(2).and_then(|s| s.parse().ok()).or_else(|| std::env::var(ENV_HOST_PORT).ok().and_then(|s| s.parse().ok())).unwrap_or(27016);
    let t0 = Instant::now();
    let mut link = match HostLink::spawn(port) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("linked_probe: {e}");
            std::process::exit(2);
        }
    };
    println!("spawn + connect: {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
    let input = PlayerLocalInput::default();
    // Plan 72, 10a.11 item 2: `TRS_PROBE_CMDS=1` sends the slot commands (kinds 2 and 5 to 12) at ticks 40, 42, ... one per tick, so
    // the host's `[LINKED] slot command kind N -> ran|declined` lines (LINKED_APPLY_LOG=1) and the favourite flag show the call-throughs.
    let cmds = std::env::var("TRS_PROBE_CMDS").is_ok_and(|v| v == "1");
    let mut stand_in: BTreeMap<i32, u32> = BTreeMap::new();
    // Plan 72, 10a.11 follow-up 7d: `TRS_PROBE_DELTA=0|1` asks every tick for the tiles of a 1080p view (about 120 x 68 tiles, chunk aligned
    // and grown by the margin) centred on the player: full requests (0) or delta requests (1, the default); the totals are printed.
    let delta = std::env::var("TRS_PROBE_DELTA").map_or(true, |v| v != "0");
    let (view_w, view_h) = std::env::var("TRS_PROBE_VIEW").ok().and_then(|v| v.split_once('x').map(|(a, b)| (a.parse().unwrap_or(120), b.parse().unwrap_or(68)))).unwrap_or((120, 68));
    let mut feed: Option<(TileFeed, World)> = None;
    let mut centre = (2095i32, 235i32);
    let mut times = Vec::new();
    for k in 0..ticks {
        let t = Instant::now();
        let rect = match &mut feed {
            Some((f, _)) => {
                f.begin_frame();
                f.request_rect(Area { x0: centre.0 - view_w / 2, x1: centre.0 + view_w / 2, y0: centre.1 - view_h / 2, y1: centre.1 + view_h / 2 })
            }
            None => TileRect { x: 0, y: 0, w: 1, h: 1 },
        };
        let mut input = input;
        if cmds && k >= 40 && k % 2 == 0 && k < 40 + 2 * 11 {
            let kinds = [2u16, 2, 5, 6, 7, 8, 9, 10, 11, 12, 9];
            let kind = kinds[((k - 40) / 2) as usize];
            let ints = match kind {
                2 => [0, 0, 1 | 2 | 8],
                5 => [0, 1, 6 | ((1 | 2) << 8)],
                6 => [0, 1, 1 | 2 | 32],
                7 => [0, 0, 1 | 2 | 4 | 8],
                8 => [4, 0, 0],
                10 => [0, 0, 0],
                11 => [0, 0, 0],
                12 => [100, 0, 0b11],
                _ => [0, 0, 0],
            };
            input.commands[0] = terraria_rs::player::PlayerLocalCommand { kind, reserved: 0, ints };
            input.command_count = 1;
            println!("tick {k}: sent kind {kind} {ints:?}");
        }
        let (frame, block) = match link.step_with(&input, Some(rect)) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("linked_probe: {e}");
                std::process::exit(1);
            }
        };
        times.push(t.elapsed().as_secs_f64() * 1e3);
        let snap = &frame.snapshot;
        if let Some(e) = snap.entities.iter().find(|e| e.kind == terraria_rs::sim::snapshot::SNAP_PLAYER && e.index == 0) {
            centre = ((e.x / 16.0) as i32, (e.y / 16.0) as i32);
        }
        match (&mut feed, block) {
            (None, Some(b)) => {
                let mut f = TileFeed::new(b.world_w, b.world_h);
                f.begin_frame();
                let mut w = World::new(b.world_w as usize, b.world_h as usize);
                f.apply(&mut w, &b).unwrap();
                feed = Some((f, w));
                link.set_tile_delta(delta);
            }
            (Some((f, w)), Some(b)) => {
                f.apply(w, &b).unwrap();
            }
            _ => {}
        }
        if cmds && k >= 39 && k <= 64 {
            let fav: Vec<u8> = snap.items.iter().take(4).map(|r| r.rec.favorited).collect();
            let ty: Vec<i32> = snap.items.iter().take(4).map(|r| i32::from(r.rec.type_)).collect();
            println!("tick {k}: slots 0-3 types {ty:?} favorited {fav:?}");
        }
        if k == 30 {
            match frame.hover.as_ref() {
                Some(h) => println!("hover facts: mana sick {} heat {} npcs {} sets {:?}", h.mana_sick_reduction, h.mana_heat, h.npcs.len(), h.sets.as_ref().map(|m| m.len())),
                None => println!("hover facts: none"),
            }
            let owner = snap.item_owner;
            let hot: Vec<i32> = snap.items.iter().take(10).map(|r| i32::from(r.rec.type_)).collect();
            println!("item owner {owner}, hotbar item types {hot:?}");
            println!("map_players[0].active {}", snap.ui.map_players.first().map_or(false, |m| m.active));
            let icons = trs_client::map_heads::player_icons(snap);
            println!("player icon 0: active {} dead {} centre {:?}", icons[0].active, icons[0].dead, icons[0].map_centre);
        }
        for r in snap.entities.iter().filter(|r| r.kind == SNAP_NPC) {
            if !ported(&Row::of(r)) {
                *stand_in.entry(r.type_).or_default() += 1;
            }
        }
    }
    let st = link.tile_stats();
    println!("tile requests {} ({}), tiles {}, bytes {}, mean {:.3} ms max {:.3} ms; mean step {:.3} ms", st.requests, if delta { "delta" } else { "full" }, st.tiles, st.bytes, st.mean_ms(), st.max_ms, times[10..].iter().sum::<f64>() / (times.len() - 10).max(1) as f64);
    println!("first tick steps (ms): {:?}", &times[..times.len().min(6)]);
    println!("stand-in NPC rows by type over {ticks} ticks: {stand_in:?}");
    let _ = link.shutdown();
}
