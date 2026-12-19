//! Plan 72, 10a.12 close-out 2c: the native `.wld` reader against the host's own loaded world. Starts the host on a SCRATCH world copy
//! (`TRS_HOST_CMD`), reads the same file natively, and compares every tile the host serves (type, wall, liquid, the three header bytes
//! and the short header; the frames are shown only as a count) plus the list facts the host sends (0x8C: name, size, mode, hard mode,
//! evil, moonlord, seed text, size name, last played).
//! `wld_host_compare <the scratch world file> [port]`; exit 0 when every compared field matched.
use terraria_rs::player::PlayerLocalInput;
use trs_client::host_link::{HostLink, TileRect};
use trs_world::wld::{load, load_info};

fn main() {
    let path = std::env::args().nth(1).expect("the world file the host serves");
    let port: u16 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(27153);
    let world = load(std::path::Path::new(&path)).unwrap_or_else(|e| panic!("{e}"));
    let info = load_info(std::path::Path::new(&path)).unwrap_or_else(|e| panic!("{e}"));
    let mut link = HostLink::spawn(port).unwrap_or_else(|e| {
        eprintln!("wld_host_compare: {e}");
        std::process::exit(2);
    });
    let input = PlayerLocalInput::default();
    let mut lists = None;
    for _ in 0..4 {
        let f = link.step(&input).unwrap_or_else(|e| panic!("{e}"));
        if f.menu_lists.is_some() {
            lists = f.menu_lists.clone();
        }
    }
    let mut bad = 0u64;
    // The list row of this world.
    let file_stem = std::path::Path::new(&path).file_stem().unwrap().to_string_lossy().to_string();
    match lists.as_ref().and_then(|l| l.worlds.iter().find(|w| w.file_name == file_stem)) {
        None => println!("list: no row for {file_stem} (the host lists its own Worlds folder)"),
        Some(w) => {
            let mut chk = |what: &str, ok: bool| {
                println!("list {what}: {}", if ok { "equal" } else { "DIFFERENT" });
                if !ok {
                    bad += 1;
                }
            };
            chk("name", w.name == info.name);
            chk("size name", w.size_name == info.size_name());
            chk("game mode", w.game_mode == info.game_mode);
            chk("hard mode", w.is_hard_mode == info.is_hard_mode);
            chk("evil (the host's HasCorruption is the file's not-crimson)", w.has_corruption == !info.has_crimson);
            chk("moonlord", w.defeated_moonlord == info.defeated_moonlord);
            chk("seed text", w.seed_text.contains(&info.seed));
            chk("last played", (w.last_played & 0x3FFF_FFFF_FFFF_FFFF) == (info.last_played_binary & 0x3FFF_FFFF_FFFF_FFFF));
            println!("list row: name {:?} size {:?} mode {} hard {} corruption {} seed {:?} created {:?}", w.name, w.size_name, w.game_mode, w.is_hard_mode, w.has_corruption, w.seed_text, w.created_text);
        }
    }
    // Every tile, in rectangles of 400 x 400.
    let (ww, wh) = (world.width as i32, world.height as i32);
    let (mut compared, mut frame_diffs) = (0u64, 0u64);
    let mut shown = 0;
    let mut y0 = 0;
    while y0 < wh {
        let mut x0 = 0;
        while x0 < ww {
            let rect = TileRect { x: x0, y: y0, w: 400.min(ww - x0), h: 400.min(wh - y0) };
            let (_, block) = link.step_with(&input, Some(rect)).unwrap_or_else(|e| panic!("{e}"));
            let block = block.expect("the host answered the tile request");
            // Records come column-major (x outer).
            let mut k = 0;
            for dx in 0..rect.w {
                for dy in 0..rect.h {
                    let r = &block.records[k];
                    k += 1;
                    let t = world.tile(x0 + dx, y0 + dy);
                    compared += 1;
                    let same = r.tile_type == t.tile_type && r.wall == t.wall && r.liquid == t.liquid && r.s_header == t.s_header && r.b_header == t.b_header && r.b_header2 == t.b_header2 && r.b_header3 == t.b_header3;
                    if !same {
                        bad += 1;
                        if shown < 10 {
                            shown += 1;
                            println!("tile {},{}: host {:?} native {:?}", x0 + dx, y0 + dy, r, t);
                        }
                    } else if r.frame_x != t.frame_x || r.frame_y != t.frame_y {
                        frame_diffs += 1;
                    }
                }
            }
            x0 += 400;
        }
        y0 += 400;
    }
    println!("{compared} tiles compared, {bad} difference(s) (tile fields, list fields), frame_x/frame_y differences {frame_diffs} (not gating: the host frames lazily)");
    let _ = link.shutdown();
    std::process::exit(if bad == 0 { 0 } else { 1 });
}
