//! The sky-colour check (plans/68-lighting.md, 6b/6c): `Main.SetBackColor` + `ApplyColorOfTheSkiesToTiles` against
//! vanilla's own over a sweep of times (`LIGHT_SKY_DUMP`, csharp/server/PortDiag/WorldLightDump.cs).
//! `cargo run --release -p trs_world --example sky_compare -- sky.txt`
use trs_world::light::sky::{set_back_color, SkyInputs};

fn main() {
    let path = std::env::args().nth(1).expect("sky dump");
    let text = std::fs::read_to_string(path).unwrap();
    let (mut rows, mut bad) = (0, 0);
    for line in text.lines() {
        let v: Vec<f64> = line.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let mut i = SkyInputs::default();
        i.day_time = v[0] == 1.0;
        i.time = v[1];
        i.moon_phase = v[2] as i32;
        if let Ok(a) = std::env::var("SKY_ATMO") {
            i.atmo = a.parse().unwrap();
        }
        let c = set_back_color(&i);
        let want: Vec<u8> = v[3..].iter().map(|&x| x as u8).collect();
        let got: Vec<u8> = c.sky.iter().chain(c.sun.iter()).chain(c.moon.iter()).chain(c.tile.iter()).copied().collect();
        rows += 1;
        if got != want {
            bad += 1;
            if bad <= 8 {
                println!("day {} time {} phase {}: vanilla {want:?}\n                          port    {got:?}", v[0], v[1], v[2]);
            }
        }
    }
    println!("{rows} times, {bad} differ");
    println!("RESULT: {}", if bad == 0 { "PASS" } else { "FAIL" });
}
