//! Prints a few places in a world with lots of each liquid (for looking at the liquid pass). Read-only.
//! `cargo run --release -p trs_world --example find_liquid -- World.wld`
fn main() {
    let path = std::env::args().nth(1).expect("world file");
    let w = trs_world::wld::load(std::path::Path::new(&path)).unwrap();
    for kind in 0..4u8 {
        let mut best: Vec<(usize, i32, i32)> = Vec::new();
        for bx in (40..w.width as i32 - 100).step_by(60) {
            for by in (40..w.height as i32 - 60).step_by(34) {
                let mut n = 0;
                for x in bx..bx + 60 {
                    for y in by..by + 34 {
                        let t = w.tile(x, y);
                        if t.liquid > 0 && t.liquid_type() == kind {
                            n += 1;
                        }
                    }
                }
                if n > 150 {
                    best.push((n, bx + 30, by + 17));
                }
            }
        }
        best.sort_by_key(|b| std::cmp::Reverse(b.0));
        println!("liquid type {kind}: {:?}", &best[..best.len().min(4)]);
    }
}
