//! Plan 72, 10a.0 / 10a.4: the scripted tick loop over the host link. Starts the managed host (`TRS_HOST_CMD`, a scratch copy),
//! reads N snapshots and answers each with a no-op input (zeros, no command records), then stops the host by its PID.
//! `TRS_HOST_CMD="<host command on a scratch copy>" cargo run --release -p trs_client --example host_loop -- [ticks] [port]`
//!
//! Plan 72, 10a.4 (tile requests, the latency run): `TRS_LOOP_TILES=visible` asks every tick for a 60 x 34 rectangle (a typical
//! view) and jumps it by 1000 tiles every 100 ticks (a large scroll, wrapped inside the world). `TRS_FEED_CHECK=<file.wld>`
//! loads that world with `trs_world::wld::load` and compares the first answer with its tiles (the live-feed equality check).
//! Plan 72, 10a.4 investigation: `TRS_LOOP_TILES=fixed` with `TRS_LOOP_RECT=x,y,w,h` asks every tick for the same rectangle, and
//! `TRS_FEED_EVERY=<n>` sets the feed check's interval (default 100; 1 = every tick). Every mismatching tile is printed with its
//! tick, coordinates, the file's record and the host's record. With a file, the side block's header is compared with the file's
//! header each check (`header vs file:` lines; the fields that differ are named).
//! The per-tick client timings (the whole step, and the tile request inside it) are printed as summary statistics.
//! Exit 0 when every tick arrived (and the feed check, when asked, matched); 1 on a transport or decode error; 2 when the host did
//! not start.

use std::time::Instant;

use terraria_rs::player::PlayerLocalInput;
use trs_client::frame::link_fps_from_env;
use trs_client::host_link::{HostLink, TileRect, ENV_HOST_PORT};
use trs_client::tile_feed::record_from_tile;
use trs_platform::FrameLimiter;

/// Summary statistics of a list of millisecond samples: mean, p99 and max.
fn stats(mut v: Vec<f64>) -> (f64, f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p99 = v[((v.len() - 1) as f64 * 0.99).round() as usize];
    (mean, p99, *v.last().unwrap())
}

fn run(ticks: u32, port: u16) -> Result<(), String> {
    let mut link = HostLink::spawn(port)?;
    let input = PlayerLocalInput::default();
    let loop_tiles = std::env::var("TRS_LOOP_TILES").ok();
    let feed_check = std::env::var("TRS_FEED_CHECK").ok();
    let feed_every: u32 = std::env::var("TRS_FEED_EVERY").ok().and_then(|s| s.parse().ok()).unwrap_or(100).max(1);
    let fixed_rect: Option<TileRect> = std::env::var("TRS_LOOP_RECT").ok().map(|s| {
        let v: Vec<i32> = s.split(',').map(|x| x.trim().parse().expect("TRS_LOOP_RECT is x,y,w,h")).collect();
        assert!(v.len() == 4, "TRS_LOOP_RECT is x,y,w,h");
        TileRect { x: v[0], y: v[1], w: v[2], h: v[3] }
    });
    let mut printed = 0usize;
    let mut header_checked = 0usize;
    let mut header_diffs = 0usize;
    let file_world = match &feed_check {
        Some(path) => Some(trs_world::wld::load(std::path::Path::new(path)).map_err(|e| format!("{path}: {e}"))?),
        None => None,
    };
    // The world size is learned from the first answer: tick 0 asks for a 1 x 1 rectangle (the host answers with its
    // maxTilesX and maxTilesY). The request must follow a snapshot read (the host answers in its up-phase), which step_with does.
    let (mut world_w, mut world_h) = (1i32, 1i32);
    let fps = link_fps_from_env();
    let mut limiter = FrameLimiter::new(fps);
    let t0 = Instant::now();
    let mut prev: Option<u64> = None;
    let mut exact = 0u32;
    let mut steps = 0u32;
    let mut starts: Vec<Instant> = Vec::with_capacity(ticks as usize);
    let mut step_ms: Vec<f64> = Vec::with_capacity(ticks as usize);
    let mut tile_ms: Vec<f64> = Vec::with_capacity(ticks as usize);
    let mut feed_checked = 0usize;
    let mut feed_mismatch = 0usize;
    let mut framed_in_host = 0usize;
    let mut tiles_total = 0u64;
    // Plan 72, 10a.6: the side (180 B since 10a.6 item 3) and banner (1799 B) blocks per tick, and the last banner block's totals.
    let (mut side_ticks, mut banner_ticks) = (0u32, 0u32);
    // Plan 72, 10a.6 A2: the nearby chests blocks (sent only when they change), and the last one's container and row counts.
    let mut nearby_ticks = 0u32;
    let mut last_nearby: Option<Vec<trs_client::host_link::NearbyChest>> = None;
    let mut last_banners: Option<trs_client::host_link::HostBanners> = None;
    let mut last_bank: Option<[i64; 4]> = None;
    for k in 0..ticks {
        // The request of this tick: the visible rectangle, jumped by a large scroll every 100 ticks (wrapped in the world).
        let rect = match loop_tiles.as_deref() {
            _ if k == 0 => Some(TileRect { x: 0, y: 0, w: 1, h: 1 }),
            Some("fixed") => fixed_rect,
            Some("visible") => {
                let jump = ((k / 100) % 4) as i32 * 1000;
                let x = (200 + jump).min(world_w - 60).max(0);
                let y = (300 + (k / 100 % 2) as i32 * 200).min(world_h - 34).max(0);
                Some(TileRect { x, y, w: 60, h: 34 })
            }
            _ => None,
        };
        limiter.wait();
        let before = link.tile_stats();
        let t = Instant::now();
        starts.push(t);
        let (frame, block) = link.step_with(&input, rect)?;
        if let Some(sd) = &frame.side { side_ticks += 1; last_bank = Some(sd.bank_coins); }
        if let Some(h) = &frame.banners { banner_ticks += 1; last_banners = Some(h.clone()); }
        if let Some(c) = &frame.nearby { nearby_ticks += 1; last_nearby = Some(c.clone()); }
        step_ms.push(t.elapsed().as_secs_f64() * 1000.0);
        let after = link.tile_stats();
        tile_ms.push(after.sum_ms - before.sum_ms);
        if let Some(block) = &block {
            if k == 0 {
                world_w = block.world_w;
                world_h = block.world_h;
                println!("host world {world_w}x{world_h} (from the tick-0 request)");
            }
            tiles_total += block.records.len() as u64;
            if let Some(file) = &file_world {
                // The live answer against the same tiles from the file (the first 60 x 34 answer, then every 100th).
                if k == 1 || (k > 0 && k % feed_every == 0) {
                    feed_checked += 1;
                    if let Some(side) = &frame.side {
                        header_checked += 1;
                        let d = header_fields_that_differ(side, &file.header_bg, file.tenth_anniversary_world, file.more_lightning_seed, file.no_lightning_seed);
                        if !d.is_empty() {
                            header_diffs += 1;
                            println!("header vs file at tick {k} (host tick {}): differs in {}", frame.tick, d.join(", "));
                        }
                    }
                    let r = block.rect;
                    let mut bad = 0usize;
                    for (n, rec) in block.records.iter().enumerate() {
                        let (x, y) = (r.x + (n / r.h as usize) as i32, r.y + (n % r.h as usize) as i32);
                        let want = record_from_tile(file.tile(x, y));
                        if want != *rec {
                            // The file holds frame -1 for a tile the framer has not computed (`Tile.frameX`/`frameY` are
                            // recomputed by vanilla's TileFrame at run time); the host's framed value is then the truth.
                            let file_unframed = file.tile(x, y).frame_x == -1 && file.tile(x, y).frame_y == -1;
                            let only_frames = want.tile_type == rec.tile_type && want.wall == rec.wall && want.liquid == rec.liquid
                                && want.s_header == rec.s_header && want.b_header == rec.b_header && want.b_header2 == rec.b_header2
                                && want.b_header3 == rec.b_header3 && want.present == rec.present;
                            if file_unframed && only_frames {
                                framed_in_host += 1;
                            } else {
                                if printed < 1_000_000 {
                                    println!("  tick {k} (host tick {}) tile {x},{y}: file {want:?} host {rec:?}", frame.tick);
                                    printed += 1;
                                }
                                bad += 1;
                            }
                        }
                    }
                    feed_mismatch += bad;
                    if bad > 0 {
                        println!("feed check at tick {k}: {bad} of {} tiles differ from the file", r.tiles());
                    }
                }
            }
        }
        // The host's own tick counter, read from the down-frame header: lock-step means +1 per step.
        let tick = frame.tick;
        if let Some(p) = prev {
            steps += 1;
            if tick == p.wrapping_add(1) {
                exact += 1;
            }
        }
        prev = Some(tick);
        if std::env::var("TRS_LOOP_QUIET").is_err() {
            println!("tick {k:>5}  host tick {tick:>6}  rows {:>5}  {:>8.3} ms  tiles {:>6.3} ms", frame.rows, step_ms.last().unwrap(), tile_ms.last().unwrap());
        }
    }
    let total = t0.elapsed().as_secs_f64();
    println!("ticks {ticks}  frames {}  total {:.3} s  {:.3} ms/tick", link.frames(), total, total * 1000.0 / ticks.max(1) as f64);
    println!("lock-step: host tick advanced by exactly 1 in {exact} of {steps} steps");
    let tiles = link.tile_stats();
    println!("block sizes: side (180 B) in {side_ticks} of {ticks} ticks; banners (1799 B) in {banner_ticks} of {ticks} ticks");
    if let Some([piggy, safe, forge, void]) = last_bank {
        println!("last side bank totals: piggy {piggy}, safe {safe}, forge {forge}, void {void}");
    }
    match &last_nearby {
        Some(c) => println!("nearby blocks: {nearby_ticks} sent (changes only); last: {} containers, {} rows", c.len(), c.iter().map(|x| x.rows.len()).sum::<usize>()),
        None => println!("nearby blocks: none sent in {ticks} ticks"),
    }
    if let Some(h) = &last_banners {
        let claim: u64 = h.claimable.iter().map(|&c| c as u64).sum();
        let new_on = h.new_banner.iter().filter(|&&n| n).count();
        let kills: i64 = h.kill_count.iter().map(|&k| k as i64).sum();
        println!("last banner block: claimable total {claim} (banners {}), newBanner set {new_on}, killCount total {kills}", h.claimable.iter().filter(|&&c| c > 0).count());
    }
    println!("tile requests {} ({} tiles, {} KB of records)", tiles.requests, tiles_total, tiles_total * 16 / 1024);
    let (sm, sp, sx) = stats(step_ms);
    println!("client step (whole tick, ms): mean {sm:.3} p99 {sp:.3} max {sx:.3}");
    let (tm, tp, tx) = stats(tile_ms);
    println!("client tile request (ms, send to decoded answer): mean {tm:.3} p99 {tp:.3} max {tx:.3} over {} requests", tiles.requests);
    if let Some(path) = &feed_check {
        println!("feed check vs {path}: {feed_checked} answers compared, {feed_mismatch} tile mismatches, {framed_in_host} frame-only differences (the file's -1 frame, framed by the host)");
        println!("header vs file: {header_checked} side blocks compared, {header_diffs} with differences");
    }
    // Frame period (time between request starts): median, p99, max; achieved rate over the run.
    let mut periods: Vec<f64> = starts.windows(2).map(|w| (w[1] - w[0]).as_secs_f64() * 1000.0).collect();
    periods.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pct = |p: f64| -> f64 { if periods.is_empty() { 0.0 } else { periods[((periods.len() - 1) as f64 * p).round() as usize] } };
    let span = starts.last().zip(starts.first()).map(|(l, f)| (*l - *f).as_secs_f64()).unwrap_or(0.0);
    let achieved = if span > 0.0 { (starts.len().saturating_sub(1)) as f64 / span } else { 0.0 };
    println!(
        "pace: fps cap {} (0 = uncapped) | achieved {:.2} ticks/s over {:.3} s | period ms median {:.3} p99 {:.3} max {:.3}",
        fps,
        achieved,
        span,
        pct(0.5),
        pct(0.99),
        periods.last().copied().unwrap_or(0.0)
    );
    let status = link.shutdown()?;
    println!("host stopped: {status}");
    if feed_mismatch > 0 {
        return Err(format!("feed check: {feed_mismatch} tile mismatches"));
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ticks: u32 = args.first().map(|s| s.parse().expect("ticks must be a number")).unwrap_or(30);
    let port: u16 = args
        .get(1)
        .map(|s| s.parse().expect("port must be a number"))
        .or_else(|| std::env::var(ENV_HOST_PORT).ok().and_then(|s| s.parse().ok()))
        .unwrap_or(27015);
    if let Err(e) = run(ticks, port) {
        eprintln!("host_loop: {e}");
        std::process::exit(if e.starts_with("starting") || e.starts_with("the host exited") || e.contains("TRS_HOST_CMD") { 2 } else { 1 });
    }
}

/// The side block's header against the file's header at the same check: the names of the fields that differ (empty when equal).
/// The flags the file does not hold (remix, infected, dual dungeons, skyblock) are not compared.
fn header_fields_that_differ(side: &trs_client::host_link::HostSide, file: &trs_world::HeaderBg, tenth: bool, more: bool, no: bool) -> Vec<&'static str> {
    let h = &side.header_bg;
    let mut d = Vec::new();
    if h.world_id != file.world_id { d.push("world_id"); }
    if h.moon_type != file.moon_type { d.push("moon_type"); }
    if h.tree_x != file.tree_x { d.push("tree_x"); }
    if h.tree_style != file.tree_style { d.push("tree_style"); }
    if h.cave_back_x != file.cave_back_x { d.push("cave_back_x"); }
    if h.cave_back_style != file.cave_back_style { d.push("cave_back_style"); }
    if h.ice_back_style != file.ice_back_style || h.jungle_back_style != file.jungle_back_style || h.hell_back_style != file.hell_back_style { d.push("ice/jungle/hell style"); }
    if h.set_bg != file.set_bg { d.push("set_bg"); }
    if h.tree_tops != file.tree_tops { d.push("tree_tops"); }
    if side.tenth_anniversary_world != tenth { d.push("tenth_anniversary_world"); }
    if side.more_lightning_seed != more { d.push("more_lightning_seed"); }
    if side.no_lightning_seed != no { d.push("no_lightning_seed"); }
    d
}
