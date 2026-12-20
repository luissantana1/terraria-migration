//! Visual follow-up item 14: finds an open cave pocket (8 x 6 air tiles, solid floor, no liquid, no wall-less sky) below the rock layer of a
//! world file (read only), nearest to a given column. `cargo run --release -p trs_client --example find_cave -- <file.wld> [column]`
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: find_cave <file.wld> [column]");
    let near: i32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2095);
    let w = trs_world::wld::load(std::path::Path::new(path)).expect("world");
    let (surface, rock) = (w.world_surface as i32, w.rock_layer as i32);
    println!("world {}x{} surface {} rock {}", w.width, w.height, surface, rock);
    let mut best: Option<(i32, i32, i32)> = None;
    for y in (rock + 40)..(rock + 260).min(w.height as i32 - 220) {
        for x in 100..(w.width as i32 - 100) {
            let mut ok = true;
            'r: for dy in 0..6 {
                for dx in 0..8 {
                    let t = w.tile(x + dx, y + dy);
                    if t.active() || t.liquid != 0 || t.wall == 0 {
                        ok = false;
                        break 'r;
                    }
                }
            }
            if !ok {
                continue;
            }
            if (0..8).all(|dx| w.tile(x + dx, y + 6).active()) {
                let d = (x - near).abs();
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, x + 4, y + 5));
                }
            }
        }
    }
    match best {
        Some((d, x, y)) => println!("cave floor tile {x},{y} ({d} columns from {near})"),
        None => println!("none"),
    }
}
