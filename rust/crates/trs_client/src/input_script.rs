//! `TRS_INPUT_SCRIPT=path`: a scripted run of the real input path (plan 72, "10a vanilla-capture compare"). The script is turned into
//! the window events a keyboard and mouse would give (`trs_platform::Event`), which the client feeds to the same collectors as the
//! real events (`RawInputCollector` for the HUD and the input harness), so a hotbar key travels `trs_input` -> input words and the
//! hotbar record -> input frame -> host exactly as the user's key does. Nothing here talks to the host.
//!
//! One line per entry, `#` comments; the first number is the script tick (frames since the first held host snapshot):
//! - `T key NAME down|up`  NAME: `a`..`z`, `0`..`9`, `space`, `enter`, `escape`, `ctrl`
//! - `T mouse left|right down|up`
//! - `T move X Y`          the pointer at window pixel X, Y
//! - `T aim DX DY`         the pointer over the world at DX, DY world pixels from the local player's centre (a mouse move event)
//! - `T wheel N`           N notches of the wheel, up positive
//! - `T text WORDS...`     committed text, as the keyboard's text input gives it
//! - `T grab NAME`         a frame grab, written to `<TRS_GRAB_DIR>/NAME.png`
//! - `T end`               exit after this tick's grabs
use trs_platform::{Event, MouseButton};

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Key { sc: u32, kc: u32, down: bool },
    Mouse(MouseButton, bool),
    Move(f32, f32),
    Aim(f32, f32),
    Text(String),
    Wheel(f32),
    Focus(bool),
}

#[derive(Clone, Debug, Default)]
pub struct InputScript {
    acts: Vec<(u64, Act)>,
    next: usize,
    pub grabs: Vec<(u64, String)>,
    pub end: Option<u64>,
    mouse: (f32, f32),
}

/// SDL (scancode, keycode) of a key name.
pub fn key_codes(name: &str) -> Option<(u32, u32)> {
    let b = name.as_bytes();
    if name == "space" {
        return Some((44, 0x20));
    }
    if name == "ctrl" {
        return Some((224, 0x4000_00E0));
    }
    if name == "rctrl" {
        return Some((228, 0x4000_00E4));
    }
    if name == "shift" {
        return Some((225, 0x4000_00E1));
    }
    if name == "alt" {
        return Some((226, 0x4000_00E2));
    }
    if name == "enter" {
        return Some((40, 0x0D));
    }
    if name == "backspace" {
        return Some((42, 0x08));
    }
    if name == "escape" {
        return Some((41, 0x1B)); // the inventory key
    }
    let sdl = |code: u32| Some((code, 0x4000_0000 | code));
    match name {
        "tab" => return Some((43, 0x09)),
        "right" => return sdl(79),
        "left" => return sdl(80),
        "down" => return sdl(81),
        "up" => return sdl(82),
        "minus" => return Some((45, 0x2D)),
        "grave" => return Some((53, 0x60)),
        "equals" => return Some((46, 0x3D)),
        _ => {}
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=12).contains(n)) {
        return sdl(57 + n);
    }
    if b.len() != 1 {
        return None;
    }
    match b[0] {
        c @ b'a'..=b'z' => Some((u32::from(c - b'a') + 4, u32::from(c))),
        c @ b'1'..=b'9' => Some((u32::from(c - b'1') + 30, u32::from(c))),
        b'0' => Some((39, u32::from(b'0'))),
        _ => None,
    }
}

impl InputScript {
    pub fn parse(text: &str) -> Self {
        let mut s = InputScript::default();
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let w: Vec<&str> = line.split_whitespace().collect();
            let Some(tick) = w.first().and_then(|t| t.parse::<u64>().ok()) else { continue };
            let f = |i: usize| w.get(i).and_then(|v| v.parse::<f32>().ok());
            match w.get(1).copied() {
                Some("key") => {
                    if let (Some((sc, kc)), Some(d)) = (w.get(2).and_then(|n| key_codes(n)), w.get(3)) {
                        s.acts.push((tick, Act::Key { sc, kc, down: *d == "down" }));
                    }
                }
                Some("mouse") => {
                    let b = match w.get(2).copied() {
                        Some("left") => MouseButton::Left,
                        Some("right") => MouseButton::Right,
                        Some("middle") => MouseButton::Middle,
                        _ => continue,
                    };
                    s.acts.push((tick, Act::Mouse(b, w.get(3) == Some(&"down"))));
                }
                Some("move") => {
                    if let (Some(x), Some(y)) = (f(2), f(3)) {
                        s.acts.push((tick, Act::Move(x, y)));
                    }
                }
                Some("aim") => {
                    if let (Some(x), Some(y)) = (f(2), f(3)) {
                        s.acts.push((tick, Act::Aim(x, y)));
                    }
                }
                Some("wheel") => s.acts.push((tick, Act::Wheel(f(2).unwrap_or(0.0)))),
                Some("focus") => s.acts.push((tick, Act::Focus(w.get(2) == Some(&"on")))),
                Some("text") => s.acts.push((tick, Act::Text(w[2..].join(" ")))),
                Some("grab") => {
                    if let Some(n) = w.get(2) {
                        s.grabs.push((tick, (*n).to_string()));
                    }
                }
                Some("end") => s.end = Some(tick),
                _ => {}
            }
        }
        s.acts.sort_by_key(|a| a.0);
        s
    }

    pub fn from_env() -> Option<Self> {
        let p = std::env::var("TRS_INPUT_SCRIPT").ok().filter(|p| !p.is_empty())?;
        match std::fs::read_to_string(&p) {
            Ok(t) => Some(Self::parse(&t)),
            Err(e) => {
                eprintln!("[client] TRS_INPUT_SCRIPT {p}: {e}");
                None
            }
        }
    }

    /// The events due at script tick `tick`. `aim_origin` maps a world offset from the player's centre to a window pixel
    /// (`None` before a snapshot: the aim is skipped).
    pub fn events(&mut self, tick: u64, aim_to_pixel: &dyn Fn(f32, f32) -> Option<(f32, f32)>) -> Vec<Event> {
        let mut out = Vec::new();
        while self.next < self.acts.len() && self.acts[self.next].0 <= tick {
            let act = self.acts[self.next].1.clone();
            self.next += 1;
            match act {
                Act::Key { sc, kc, down } => out.push(Event::Key { scancode: sc, keycode: kc, pressed: down, repeat: false }),
                Act::Mouse(b, down) => out.push(Event::MouseButton { button: b, pressed: down, x: self.mouse.0, y: self.mouse.1 }),
                Act::Move(x, y) => {
                    out.push(Event::MouseMove { x, y, dx: x - self.mouse.0, dy: y - self.mouse.1 });
                    self.mouse = (x, y);
                }
                Act::Focus(on) => out.push(if on { Event::FocusGained } else { Event::FocusLost }),
                Act::Wheel(dy) => out.push(Event::MouseWheel { dx: 0.0, dy }),
                Act::Text(utf8) => out.push(Event::Text { utf8 }),
                Act::Aim(dx, dy) => {
                    if let Some((x, y)) = aim_to_pixel(dx, dy) {
                        out.push(Event::MouseMove { x, y, dx: x - self.mouse.0, dy: y - self.mouse.1 });
                        self.mouse = (x, y);
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_become_key_and_mouse_events_at_their_tick() {
        let mut s = InputScript::parse("# c\n5 key 2 down\n5 key 2 up\n9 move 10 20\n9 mouse left down\n12 grab a\n30 end\n");
        assert_eq!(s.grabs, vec![(12, "a".to_string())]);
        assert_eq!(s.end, Some(30));
        assert!(s.events(4, &|_, _| None).is_empty());
        let e = s.events(5, &|_, _| None);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0], Event::Key { scancode: 31, keycode: 0x32, pressed: true, repeat: false });
        let e = s.events(9, &|_, _| None);
        assert_eq!(e[1], Event::MouseButton { button: MouseButton::Left, pressed: true, x: 10.0, y: 20.0 });
    }

    #[test]
    fn aim_goes_through_the_pixel_map() {
        let mut s = InputScript::parse("1 aim 30 -5");
        let e = s.events(1, &|dx, dy| Some((100.0 + dx, 50.0 + dy)));
        assert_eq!(e, vec![Event::MouseMove { x: 130.0, y: 45.0, dx: 130.0, dy: 45.0 }]);
    }
}
