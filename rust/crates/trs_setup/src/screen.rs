//! The first-start window. The player says where their Terraria is; nothing is searched or copied before that (user, 2026-12-19).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use trs_platform::simple::{SimpleWindow, LETTER};
use trs_platform::{Event, MouseButton};

use crate::prepare::{self, Install};

const W: f32 = 800.0;
const H: f32 = 480.0;
const LEFT: f32 = 48.0;
const SKY: [u8; 3] = [38, 52, 98];
const PANEL: [u8; 3] = [52, 70, 130];
const WHITE: [u8; 3] = [255, 255, 255];
const SOFT: [u8; 3] = [190, 202, 236];
const GOLD: [u8; 3] = [255, 214, 84];
const RED: [u8; 3] = [255, 150, 140];

enum Page {
    Choose { problem: Option<String> },
    Found(Install),
    Working { what: String, part: f32 },
}

#[derive(Clone, Copy, PartialEq)]
enum Do {
    Steam,
    Folder,
    Back,
    Start,
    Quit,
}

enum News {
    At(String, f32),
    End(Result<(), String>),
}

impl Page {
    fn buttons(&self) -> Vec<(Do, &'static str, [f32; 4])> {
        let b = |d, t, x: f32, w: f32| (d, t, [x, 372.0, w, 52.0]);
        match self {
            Page::Choose { .. } => vec![b(Do::Steam, "My Steam copy", LEFT, 256.0), b(Do::Folder, "Another folder", 320.0, 264.0), b(Do::Quit, "Quit", 600.0, 152.0)],
            Page::Found(_) => vec![b(Do::Start, "Copy and start", LEFT, 296.0), b(Do::Back, "Back", 360.0, 152.0)],
            Page::Working { .. } => vec![],
        }
    }
}

/// Lines of at most `n` letters; a longer word (a path) is cut.
fn wrap(text: &str, n: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let mut word: Vec<char> = word.chars().collect();
        let used = lines.last().unwrap().chars().count();
        if used > 0 && used + 1 + word.len() > n {
            lines.push(String::new());
        } else if used > 0 {
            lines.last_mut().unwrap().push(' ');
        }
        while word.len() > n {
            lines.last_mut().unwrap().extend(word.drain(..n));
            lines.push(String::new());
        }
        lines.last_mut().unwrap().extend(word);
    }
    lines
}

fn draw(w: &mut SimpleWindow, page: &Page, chosen: usize) {
    w.fill([0.0, 0.0, W, H], SKY);
    w.fill([24.0, 24.0, W - 48.0, H - 48.0], PANEL);
    w.text(LEFT, 52.0, 3.0, WHITE, "Terraria port - beta");
    let mut y = 104.0;
    let mut say = |w: &mut SimpleWindow, color, text: &str| {
        for l in wrap(text, 43) {
            w.text(LEFT, y, 2.0, color, &l);
            y += 24.0;
        }
        y += 12.0;
    };
    match page {
        Page::Choose { problem } => {
            say(w, WHITE, "This game needs your own copy of Terraria for its images, sounds and texts.");
            say(w, SOFT, "They are copied once, about 740 MB. Your copy is not changed, and Steam is not needed afterwards.");
            match problem {
                Some(p) => say(w, RED, p),
                None => say(w, WHITE, "Where is your Terraria?"),
            }
        }
        Page::Found(i) => {
            say(w, WHITE, &format!("Found Terraria {}, {} MB:", i.version, i.bytes / 1_000_000));
            say(w, SOFT, &i.folder.display().to_string());
            if !i.tried() {
                say(w, GOLD, "This version has not been tried with this game. Something may look wrong or be missing.");
            }
        }
        Page::Working { what, part } => {
            say(w, WHITE, "Preparing the game. This is done only once.");
            say(w, SOFT, what);
            w.fill([LEFT, 260.0, W - 2.0 * LEFT, 28.0], SKY);
            w.fill([LEFT + 4.0, 264.0, (W - 2.0 * LEFT - 8.0) * part.clamp(0.0, 1.0), 20.0], GOLD);
        }
    }
    for (i, (_, text, r)) in page.buttons().into_iter().enumerate() {
        w.fill(r, if i == chosen { GOLD } else { SOFT });
        w.fill([r[0] + 3.0, r[1] + 3.0, r[2] - 6.0, r[3] - 6.0], SKY);
        let x = r[0] + (r[2] - text.len() as f32 * LETTER * 2.0) / 2.0;
        w.text(x, r[1] + 18.0, 2.0, if i == chosen { GOLD } else { WHITE }, text);
    }
}

fn start(from: Install, data: PathBuf, ids: PathBuf) -> Receiver<News> {
    let (tell, news) = channel();
    std::thread::spawn(move || {
        let end = std::panic::catch_unwind(|| prepare::prepare(&from, &data, &ids, &mut |what, part| drop(tell.send(News::At(what.into(), part)))));
        let _ = tell.send(News::End(end.unwrap_or_else(|_| Err("Something broke while preparing the game.".into()))));
    });
    news
}

/// Shows the window until the data folder is ready: true; false: the player closed it.
/// `TRS_SETUP_SHOTS=folder` (a check without a player): takes the Steam copy, or `TRS_SETUP_FROM`, and writes a picture of each page.
pub fn run(data: &Path, ids: &Path) -> Result<bool, String> {
    let mut w = SimpleWindow::new("Terraria port", W as u32, H as u32).map_err(|e| e.0)?;
    let mut page = Page::Choose { problem: None };
    let (mut chosen, mut waiting, mut news) = (0usize, false, None::<Receiver<News>>);
    let shots = std::env::var_os("TRS_SETUP_SHOTS").map(PathBuf::from);
    let mut frame = 0u32;
    loop {
        let mut todo = None;
        let mut events = vec![];
        w.poll_events(&mut events);
        let buttons = page.buttons();
        let over = |x: f32, y: f32| buttons.iter().position(|(_, _, r)| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]);
        for e in events {
            match e {
                Event::Quit => return Ok(false),
                Event::MouseMove { x, y, .. } => chosen = over(x, y).unwrap_or(chosen),
                Event::MouseButton { button: MouseButton::Left, pressed: true, x, y } => todo = over(x, y).map(|i| buttons[i].0).or(todo),
                Event::Key { scancode, pressed: true, repeat: false, .. } if !buttons.is_empty() => match scancode {
                    // Tab and right, left, Enter (both), Escape.
                    43 | 79 => chosen = (chosen + 1) % buttons.len(),
                    80 => chosen = (chosen + buttons.len() - 1) % buttons.len(),
                    40 | 88 => todo = Some(buttons[chosen.min(buttons.len() - 1)].0),
                    41 => todo = Some(if matches!(page, Page::Found(_)) { Do::Back } else { Do::Quit }),
                    _ => {}
                },
                _ => {}
            }
        }
        if shots.is_some() && frame % 30 == 29 {
            todo = match page {
                Page::Choose { problem: None } => Some(Do::Steam),
                Page::Choose { problem: Some(ref p) } => return Err(p.clone()),
                Page::Found(_) => Some(Do::Start),
                Page::Working { .. } => None,
            };
        }
        let looked = |r: Result<Install, String>| r.map_or_else(|e| Page::Choose { problem: Some(e) }, Page::Found);
        // While the folder dialog is open its answer is awaited.
        match todo.filter(|t| !waiting || *t == Do::Quit) {
            Some(Do::Steam) => {
                page = looked(std::env::var_os("TRS_SETUP_FROM").map_or_else(prepare::steam, |p| prepare::look(Path::new(&p))));
                chosen = 0;
            }
            Some(Do::Folder) => {
                w.pick_folder();
                waiting = true;
            }
            Some(Do::Back) => (page, chosen) = (Page::Choose { problem: None }, 0),
            Some(Do::Start) => {
                if let Page::Found(i) = &page {
                    news = Some(start(i.clone(), data.into(), ids.into()));
                    page = Page::Working { what: String::new(), part: 0.0 };
                }
            }
            Some(Do::Quit) => return Ok(false),
            None => {}
        }
        if let Some(p) = w.picked() {
            waiting = false;
            match p {
                Ok(Some(folder)) => (page, chosen) = (looked(prepare::look(&folder)), 0),
                Ok(None) => {}
                Err(e) => page = Page::Choose { problem: Some(format!("The folder dialog did not open: {e}. Start the game with --from FOLDER instead.")) },
            }
        }
        for n in news.iter().flat_map(|n| n.try_iter()).collect::<Vec<_>>() {
            match n {
                News::At(what, part) => page = Page::Working { what, part },
                News::End(Ok(())) => return Ok(true),
                News::End(Err(e)) => (page, news) = (Page::Choose { problem: Some(e) }, None),
            }
        }
        draw(&mut w, &page, chosen);
        if let Some(to) = shots.as_ref().filter(|_| frame % 30 == 15) {
            let name = match page {
                Page::Choose { .. } => "1-choose",
                Page::Found(_) => "2-found",
                Page::Working { .. } => "3-working",
            };
            w.save_picture(&to.join(format!("{name}.bmp"))).map_err(|e| e.0)?;
        }
        w.present();
        frame = frame.wrapping_add(1);
        std::thread::sleep(Duration::from_millis(16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_break_at_words_and_long_paths_are_cut() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("a /very/long/path b", 6), ["a", "/very/", "long/p", "ath b"]);
        assert_eq!(wrap("", 5), [""]);
    }

    #[test]
    fn button_texts_fit() {
        let found = Page::Found(Install { folder: "/x".into(), version: "1.4.5.8".into(), bytes: 1 });
        for p in [Page::Choose { problem: None }, found] {
            for (_, t, r) in p.buttons() {
                assert!(t.len() as f32 * LETTER * 2.0 + 12.0 <= r[2] && r[0] + r[2] <= W - 24.0, "{t}");
            }
        }
    }
}
