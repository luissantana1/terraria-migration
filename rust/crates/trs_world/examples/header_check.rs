//! Plan 69 (7f2): compares the world header rows that `trs_world::wld` parses with the rows vanilla's loader prints
//! (the `HEADER_DUMP` mode of `csharp/spike/headless/DrawRecordProbe.cs`: `[header] <file> <key>=<value>` lines).
//!
//! Usage: `header_check <dump.log> <world.wld>...`. Every row the dump holds for a listed world is compared with the
//! parsed value (the rows of `World::header_bg`, and the `setBG` bytes 0-12 that vanilla stores in one `WorldGen`
//! field per index). Exits 1 on any mismatch or any missing row.

use std::collections::BTreeMap;
use std::path::Path;

fn join<T: ToString>(values: &[T]) -> String {
    values.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: header_check <dump.log> <world.wld>...");
        std::process::exit(2);
    }
    let dump = std::fs::read_to_string(&args[0]).expect("read the dump");
    let mut rows: BTreeMap<(String, String), String> = BTreeMap::new();
    for line in dump.lines() {
        let Some(rest) = line.strip_prefix("[header] ") else { continue };
        let Some((file, kv)) = rest.split_once(' ') else { continue };
        let Some((key, value)) = kv.split_once('=') else { continue };
        rows.insert((file.to_string(), key.to_string()), value.to_string());
    }
    let (mut checked, mut bad) = (0usize, 0usize);
    for path in &args[1..] {
        let p = Path::new(path);
        let name = p.file_name().expect("a file name").to_string_lossy().to_string();
        let w = trs_world::wld::load(p).expect("load the world");
        let h = &w.header_bg;
        let set_bg = h.set_bg.expect("version 323 and later reads the setBG bytes");
        let mut want: Vec<(String, String)> = vec![
            ("worldID".into(), h.world_id.to_string()),
            ("moonType".into(), h.moon_type.to_string()),
            ("treeX".into(), join(&h.tree_x)),
            ("treeStyle".into(), join(&h.tree_style)),
            ("caveBackX".into(), join(&h.cave_back_x)),
            ("caveBackStyle".into(), join(&h.cave_back_style)),
            ("iceBackStyle".into(), h.ice_back_style.to_string()),
            ("jungleBackStyle".into(), h.jungle_back_style.to_string()),
            ("hellBackStyle".into(), h.hell_back_style.to_string()),
        ];
        for (i, b) in set_bg.iter().enumerate() {
            want.push((format!("setBG{i}"), b.to_string()));
        }
        println!("[check] {name}: {} rows from the port", want.len());
        for (key, port) in want {
            checked += 1;
            match rows.get(&(name.clone(), key.clone())) {
                Some(vanilla) if *vanilla == port => {}
                Some(vanilla) => {
                    bad += 1;
                    eprintln!("MISMATCH {name} {key}: port {port}, vanilla {vanilla}");
                }
                None => {
                    bad += 1;
                    eprintln!("MISSING {name} {key}: no vanilla row");
                }
            }
        }
    }
    println!("header check: rows {checked} mismatches {bad}");
    if bad > 0 {
        std::process::exit(1);
    }
}
