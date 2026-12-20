//! Capture compare helper: the first solid row of every 100th column of a world file and the number of graveyard tiles (tile 85)
//! within 100 columns, so a capture scene can be placed away from the graveyard sky. `cargo run --release -p trs_client --example find_surface -- <file.wld>`
fn main() {
    let path = std::env::args().nth(1).expect("usage: find_surface <file.wld>");
    let w = trs_world::wld::load(std::path::Path::new(&path)).expect("world");
    for x in (100..w.width as i32 - 100).step_by(100) {
        let top = (0..w.height as i32).find(|&y| w.tile(x, y).active());
        let mut graves = 0;
        for xx in (x - 100)..(x + 100) {
            for y in 0..w.height as i32 / 2 {
                let t = w.tile(xx, y);
                if t.active() && t.tile_type == 85 {
                    graves += 1;
                }
            }
        }
        println!("x {x} first solid row {top:?} tombstone tiles within 100 columns {graves}");
    }
}
