//! Plan 72, 10a.2 (real-host check of 10a.1's `feed_snapshot()` paths): the scripted tick loop of `host_loop`, with each
//! snapshot fed into the NPC and projectile layers (`Npcs::feed_snapshot`, `Projs::feed_snapshot`). Per tick it checks:
//! the NPC rows equal the snapshot's NPC rows, the projectile rows equal the snapshot's projectile rows, the player rows
//! equal the snapshot's player rows (projectile layer owners), and the NPC visual clock equals the sim's
//! `timeForVisualEffects` at the feed (the layer's own step count restarts at 0 there). Lock-step is checked as in `host_loop`.
//! `TRS_HOST_CMD="<host command on a scratch copy>" cargo run --release -p trs_client --example host_feed -- [ticks] [port]`
//! Exit 0 when every check held on every tick; 1 on a transport or decode error or a failed check; 2 when the host did not start.

use terraria_rs::player::PlayerLocalInput;
use terraria_rs::sim::snapshot::{SNAP_NPC, SNAP_PLAYER, SNAP_PROJECTILE};
use trs_client::host_link::{HostLink, ENV_HOST_PORT};
use trs_client::npcs::Npcs;
use trs_client::projectiles::Projs;

fn run(ticks: u32, port: u16) -> Result<u32, String> {
    let mut link = HostLink::spawn(port)?;
    let input = PlayerLocalInput::default();
    let mut npcs = Npcs::new(Vec::new());
    let mut projs = Projs::new(Vec::new(), 0.0);
    let mut prev: Option<u32> = None;
    let mut exact = 0u32;
    let mut steps = 0u32;
    let mut failures: Vec<String> = Vec::new();
    let (mut max_npc, mut max_proj, mut max_players) = (0usize, 0usize, 0usize);
    let (mut max_entities, mut max_side_players) = (0usize, 0usize);
    let (mut sum_npc, mut sum_proj) = (0u64, 0u64);
    // Plan 72, 10a.7 (item 2 popups): every non-snapshot down-frame block must come every tick (the nearby block only on change).
    // Plan 72, 10a.7 follow-up item 3f: the visual state (0x8B) comes every tick too.
    // Plan 72, 10a.8b/c: the menu lists (0x8C) come every tick too; the counts of the last tick are printed.
    const BLOCK_NAMES: [&str; 13] = ["side 0x82", "banners 0x83", "ui 0x85", "boss 0x87", "choices 0x88", "popups 0x86", "hair 0x89", "dresser 0x8a", "visual 0x8b", "menu lists 0x8c", "progress 0x8d", "creative 0x8e", "extras 0x8f"];
    let mut block_ticks = [0u32; 13];
    // Plan 72, 10a.9 part 3 items 1-2: the last creative frame: powers on, the research rows sent (None when not sent).
    let mut last_creative = (0usize, None::<usize>);
    let mut last_lists = (0usize, 0usize);
    // Plan 72, 10a.9 decision 2: the last progress frame: bubbles, achievements (bits), the list sent, the bestiary rows.
    let mut last_progress = (0usize, 0usize, false, 0usize);
    for k in 0..ticks {
        let frame = link.step(&input)?;
        let snap = &frame.snapshot;
        let tick = snap.world.tick;
        if let Some(p) = prev {
            steps += 1;
            if tick == p.wrapping_add(1) {
                exact += 1;
            }
        }
        prev = Some(tick);
        let want_npc = snap.entities.iter().filter(|r| r.kind == SNAP_NPC).count();
        let want_proj = snap.entities.iter().filter(|r| r.kind == SNAP_PROJECTILE).count();
        let want_players = snap.entities.iter().filter(|r| r.kind == SNAP_PLAYER).count();
        let present = [frame.side.is_some(), frame.banners.is_some(), frame.ui_feed.is_some(), frame.boss.is_some(), frame.npc_choices.is_some(), frame.popups.is_some(), frame.hair.is_some(), frame.dresser.is_some(), frame.visual.is_some(), frame.menu_lists.is_some(), frame.progress.is_some(), frame.creative.is_some(), frame.extras.is_some()];
        if let Some(c) = &frame.creative {
            last_creative = (c.powers.iter().filter(|p| p.on).count(), c.research.as_ref().map(|r| r.len()));
        }
        if let Some(p) = &frame.progress {
            last_progress = (p.bubbles.len(), p.achievement_done.len(), p.achievement_list.is_some(), p.bestiary.as_ref().map_or(0, |b| b.len()));
        }
        if let Some(l) = &frame.menu_lists {
            last_lists = (l.players.len(), l.worlds.len());
        }
        for (i, here) in present.iter().enumerate() {
            if *here {
                block_ticks[i] += 1;
            } else {
                failures.push(format!("tick {k}: {} block missing", BLOCK_NAMES[i]));
            }
        }
        npcs.feed_snapshot(snap);
        projs.feed_snapshot(snap);
        let (got_npc, got_proj) = (npcs.row_count(), projs.row_count());
        if got_npc != want_npc {
            failures.push(format!("tick {k}: NPC rows {got_npc} != snapshot {want_npc}"));
        }
        if got_proj != want_proj {
            failures.push(format!("tick {k}: projectile rows {got_proj} != snapshot {want_proj}"));
        }
        if projs.player_row_count() != want_players {
            failures.push(format!("tick {k}: player rows {} != snapshot {want_players}", projs.player_row_count()));
        }
        // The clock at the feed: the sim's timeForVisualEffects wrapped at 216000 (only when the dump carries the clocks).
        if snap.has_clocks {
            let (tfve, gt) = npcs.visual_clocks();
            let want = snap.world.time_for_visual_effects % 216_000.0;
            if !tfve.is_finite() || (tfve - want).abs() > 1e-6 {
                failures.push(format!("tick {k}: NPC clock {tfve} != sim {want}"));
            }
            if !gt.is_finite() || !(0.0..3600.0).contains(&gt) {
                failures.push(format!("tick {k}: NPC GlobalTimeWrappedHourly {gt} out of range"));
            }
        }
        max_npc = max_npc.max(want_npc);
        max_entities = max_entities.max(snap.entities.len());
        max_side_players = max_side_players.max(snap.players.len());
        max_proj = max_proj.max(want_proj);
        max_players = max_players.max(want_players);
        sum_npc += want_npc as u64;
        sum_proj += want_proj as u64;
    }
    println!(
        "host feed: ticks {ticks}  lock-step {exact} of {steps}  NPC rows max {max_npc} mean {:.2}  projectile rows max {max_proj} mean {:.2}  player rows max {max_players}",
        sum_npc as f64 / ticks.max(1) as f64,
        sum_proj as f64 / ticks.max(1) as f64
    );
    println!("snapshot entities max {max_entities}, player side table max {max_side_players}");
    println!("down-frame blocks per tick (of {ticks}): {}", BLOCK_NAMES.iter().zip(block_ticks.iter()).map(|(n, c)| format!("{n} {c}")).collect::<Vec<_>>().join(", "));
    println!("menu lists (last tick): players {} worlds {}", last_lists.0, last_lists.1);
    println!("progress (last tick): bubbles {} achievements {} list sent {} bestiary rows {}", last_progress.0, last_progress.1, last_progress.2, last_progress.3);
    println!("creative (last tick): powers on {} research rows {:?}", last_creative.0, last_creative.1);
    println!("checks failed: {}", failures.len());
    for f in failures.iter().take(20) {
        println!("  {f}");
    }
    let status = link.shutdown()?;
    println!("host stopped: {status}");
    if failures.is_empty() && exact == steps {
        Ok(0)
    } else {
        Err(format!("{} check(s) failed, lock-step {exact} of {steps}", failures.len()))
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ticks: u32 = args.first().map(|s| s.parse().expect("ticks must be a number")).unwrap_or(600);
    let port: u16 = args
        .get(1)
        .map(|s| s.parse().expect("port must be a number"))
        .or_else(|| std::env::var(ENV_HOST_PORT).ok().and_then(|s| s.parse().ok()))
        .unwrap_or(27015);
    if let Err(e) = run(ticks, port) {
        eprintln!("host_feed: {e}");
        std::process::exit(if e.starts_with("starting") || e.starts_with("the host exited") || e.contains("TRS_HOST_CMD") { 2 } else { 1 });
    }
}
