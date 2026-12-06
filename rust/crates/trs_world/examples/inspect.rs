//! Reads a world file and prints its size and tile statistics (read-only).
//! `cargo run --release -p trs_world --example inspect -- path/to/World.wld`
fn main() {
    let path = std::env::args().nth(1).expect("world file");
    let t = std::time::Instant::now();
    let w = trs_world::wld::load(std::path::Path::new(&path)).unwrap_or_else(|e| panic!("{e}"));
    let took = t.elapsed();
    let mut active = 0;
    let mut walls = 0;
    let mut liquid = 0;
    let mut framed = 0;
    let mut types = std::collections::BTreeMap::<u16, usize>::new();
    for tile in &w.tiles {
        if tile.active() {
            active += 1;
            *types.entry(tile.tile_type).or_default() += 1;
            if tile.frame_x >= 0 {
                framed += 1;
            }
        }
        if tile.wall != 0 {
            walls += 1;
        }
        if tile.liquid > 0 {
            liquid += 1;
        }
    }
    println!("{} (version {}): {}x{}, read in {took:?}; spawn {:?}, surface {}, rock layer {}", w.name, w.version, w.width, w.height, w.spawn, w.world_surface, w.rock_layer);
    println!("active {active} ({framed} with stored frames), walls {walls}, liquid {liquid}, {} tile types", types.len());
    let mut top: Vec<_> = types.into_iter().collect();
    top.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    println!("most common: {:?}", &top[..top.len().min(8)]);
}
