//! Opens a real window and asks for each size of the screen's list: what was asked, and what the desktop gave (in pixels).
use std::time::{Duration, Instant};
use trs_platform::{Platform, WindowMode};

fn main() {
    // A Wayland window shows itself, and gets its scale, only once something is drawn into it: SDL's own drawing does that here.
    let mut p = Platform::new_without_vulkan("window sizes", 1280, 720, WindowMode::Windowed).expect("a window");
    let wait = |p: &mut Platform, what: String| {
        let end = Instant::now() + Duration::from_millis(700);
        while Instant::now() < end {
            p.poll_events(&mut Vec::new());
            p.paint_plain();
            std::thread::sleep(Duration::from_millis(10));
        }
        println!("{what}: {:?}", p.drawable_size());
    };
    wait(&mut p, "start 1280x720".into());
    for (w, h) in p.display_sizes() {
        p.request_size(w, h).expect("a size");
        wait(&mut p, format!("{w}x{h}"));
    }
    p.set_mode(WindowMode::Fullscreen).expect("full screen");
    wait(&mut p, "full screen".into());
    println!("list {:?}", p.display_sizes());
}
