//! A real window that starts in full screen like the game, goes windowed, gets a size, and goes back: says what the desktop made of each.
//! `cargo run -p trs_platform --example window_modes`

use trs_platform::{Platform, WindowMode};

fn main() {
    let mut p = Platform::new("window modes", 1280, 720, WindowMode::Fullscreen).expect("window");
    say(&mut p, "start");
    p.set_mode(WindowMode::Windowed).expect("windowed");
    say(&mut p, "Go Windowed");
    p.request_size(1600, 900).expect("size");
    say(&mut p, "Apply 1600x900");
    p.set_mode(WindowMode::Fullscreen).expect("full screen");
    say(&mut p, "Go Fullscreen");
    p.set_mode(WindowMode::Windowed).expect("windowed");
    say(&mut p, "Go Windowed");
}

fn say(p: &mut Platform, what: &str) {
    let until = std::time::Instant::now() + std::time::Duration::from_millis(1500);
    let mut events = vec![];
    while std::time::Instant::now() < until {
        p.poll_events(&mut events);
        p.paint_plain();
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    println!("{what}: {}", p.window_state());
}
