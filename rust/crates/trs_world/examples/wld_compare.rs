//! Plan 72, 10a.12 close-out 2c: reads `.wld` files natively and prints or compares what they hold. Read only.
//!   wld_compare info <a.wld>...      the list facts of each file (`WorldFile.GetAllMetadata`) and the section positions
//!   wld_compare <a.wld> <b.wld>      the info fields and every tile (type, wall, liquid, headers, frames) of the two files; exit 1 when any differ
//!   wld_compare htile <a.wld> [x,y,w,h]   the oracle trace's `htile` of the rectangle (default: 64x64 around the spawn tile)
use trs_world::wld::{load, load_info, oracle_tile_hash, WorldInfo};

fn print_info(path: &str, i: &WorldInfo) {
    println!("{path}");
    println!("  version {} revision {} favourite-bit {} sections {:?} importance {}", i.version, i.revision, i.favorite, i.sections, i.importance_count);
    println!("  name {:?} seed {:?} generator {} world id {} size {}x{} ({}) mode {}", i.name, i.seed, i.generator_version, i.world_id, i.width, i.height, i.size_name(), i.game_mode);
    println!("  flags: drunk {} worthy {} anniversary {} dont-starve {} bees {} remix {} no-traps {} zenith {} skyblock {}", i.drunk_world, i.for_the_worthy, i.anniversary, i.dont_starve, i.not_the_bees, i.remix_world, i.no_traps_world, i.zenith_world, i.skyblock_world);
    println!("  evil: {} hard mode {} moonlord {} created {:?} last played {:?}", if i.has_crimson { "crimson" } else { "corruption" }, i.is_hard_mode, i.defeated_moonlord, WorldInfo::unix_seconds(i.creation_time_binary), WorldInfo::unix_seconds(i.last_played_binary));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("info") if args.len() > 1 => {
            let mut bad = 0;
            for p in &args[1..] {
                match load_info(std::path::Path::new(p)) {
                    Ok(i) => print_info(p, &i),
                    Err(e) => {
                        println!("{p}: {e}");
                        bad += 1;
                    }
                }
            }
            std::process::exit(if bad == 0 { 0 } else { 1 });
        }
        Some("htile") if args.len() > 1 => {
            let w = load(std::path::Path::new(&args[1])).unwrap_or_else(|e| panic!("{e}"));
            let (x, y, rw, rh) = match args.get(2).map(|s| s.split(',').map(|v| v.parse::<i32>().unwrap()).collect::<Vec<_>>()) {
                Some(v) if v.len() == 4 => (v[0], v[1], v[2], v[3]),
                _ => (w.spawn.0 - 32, w.spawn.1 - 32, 64, 64),
            };
            println!("htile=0x{:016x} rect {x},{y},{rw},{rh} spawn {:?}", oracle_tile_hash(&w, x, y, rw, rh), w.spawn);
        }
        _ if args.len() == 2 => {
            let (ia, ib) = (load_info(std::path::Path::new(&args[0])).unwrap(), load_info(std::path::Path::new(&args[1])).unwrap());
            let mut diffs = 0;
            let (sa, sb) = (format!("{ia:#?}"), format!("{ib:#?}"));
            for (la, lb) in sa.lines().zip(sb.lines()) {
                if la != lb {
                    diffs += 1;
                    println!("info: {la}  |  {lb}");
                }
            }
            let (wa, wb) = (load(std::path::Path::new(&args[0])).unwrap(), load(std::path::Path::new(&args[1])).unwrap());
            if (wa.width, wa.height) != (wb.width, wb.height) {
                println!("size differs");
                std::process::exit(1);
            }
            let mut tile_diffs = 0usize;
            for (i, (a, b)) in wa.tiles.iter().zip(wb.tiles.iter()).enumerate() {
                if a != b {
                    if tile_diffs < 10 {
                        println!("tile {},{}: {a:?} | {b:?}", i / wa.height, i % wa.height);
                    }
                    tile_diffs += 1;
                }
            }
            println!("{} info difference(s), {tile_diffs} of {} tile(s) differ", diffs, wa.tiles.len());
            std::process::exit(if diffs + tile_diffs == 0 { 0 } else { 1 });
        }
        _ => {
            eprintln!("usage: wld_compare info <a.wld>... | <a.wld> <b.wld> | htile <a.wld> [x,y,w,h]");
            std::process::exit(2);
        }
    }
}
