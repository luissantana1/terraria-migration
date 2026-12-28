//! The page that turns mods of tModLoader into mods of the port. It lists the `.tmod` files that Steam and tModLoader keep, or those of a folder the
//! player names; the player marks one or more, and the mod translator (a project of its own, `mod-translator/translate.sh`) makes each a folder in
//! `Saves/Mods`. The game's Mods menu shows them then.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use trs_platform::simple::{SimpleWindow, LETTER};
use trs_platform::{Event, MouseButton};

use crate::prepare;
use crate::screen::{button, wrap, GOLD, H, LEFT, PANEL, RED, SKY, SOFT, W, WHITE};
use crate::tmods::{self, Tmod};

const ROWS: usize = 10;
const TOP: f32 = 132.0;
const ROW: f32 = 30.0;

#[derive(Clone, Copy, PartialEq)]
enum Do {
    Translate,
    Folder,
    Play,
    More,
}

/// What became of one mod.
#[derive(Clone, Debug, PartialEq)]
struct Made {
    title: String,
    well: bool,
    said: String,
}

enum Page {
    Choose,
    Working { at: usize, step: String },
    Done { scroll: usize },
}

enum News {
    Step(usize, String),
    One(Made),
    End,
}

struct Listed {
    all: Vec<(Tmod, bool)>,
    /// Name and version of the ones that are translated already.
    there: Vec<(String, String)>,
    from: String,
    cursor: usize,
    top: usize,
    problem: Option<String>,
}

impl Listed {
    fn new(folders: &[PathBuf], mods: &Path) -> Listed {
        let all: Vec<_> = tmods::find(folders).into_iter().map(|m| (m, false)).collect();
        let problem = all.is_empty().then(|| if folders.is_empty() { "No mods of tModLoader were found in Steam. Subscribe to some in its Workshop, or choose a folder with .tmod files." } else { "There are no .tmod files in this folder. Choose another." }.to_string());
        let from = folders.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join(", ");
        Listed { all, there: translated(mods), from, cursor: 0, top: 0, problem }
    }
    fn go(&mut self, to: isize) {
        self.cursor = to.clamp(0, self.all.len().max(1) as isize - 1) as usize;
        self.top = self.top.clamp((self.cursor + 1).saturating_sub(ROWS), self.cursor);
    }
    fn scroll(&mut self, by: isize) {
        self.top = (self.top as isize + by).clamp(0, self.all.len().saturating_sub(ROWS) as isize) as usize;
    }
    fn marked(&self) -> Vec<Tmod> {
        self.all.iter().filter(|m| m.1).map(|m| m.0.clone()).collect()
    }
    fn mark(&mut self, i: usize) {
        if let Some(m) = self.all.get_mut(i) {
            m.1 = !m.1;
            self.cursor = i;
        }
    }
    /// The next mod that begins with this letter.
    fn letter(&mut self, c: char) {
        let n = self.all.len();
        if let Some(i) = (1..=n).map(|k| (self.cursor + k) % n).find(|i| self.all[*i].0.title.to_lowercase().starts_with(c)) {
            self.go(i as isize);
        }
    }
}

/// The translator writes into each `mod.toml` what it was made from.
fn translated(mods: &Path) -> Vec<(String, String)> {
    let value = |text: &str, key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(" = \"")?.strip_suffix('"').map(String::from));
    let folders = std::fs::read_dir(mods).into_iter().flatten().flatten();
    folders
        .filter_map(|e| {
            let t = std::fs::read_to_string(e.path().join("mod.toml")).ok()?;
            let name = value(&t, "description")?.strip_prefix("Translated from tModLoader's ")?.strip_suffix(" by the mod translator.")?.to_string();
            Some((name, value(&t, "version").unwrap_or_default()))
        })
        .collect()
}

/// `TRS_TRANSLATOR`, or `mod-translator` beside the program or in a folder above it.
fn translator(program: &Path) -> Option<PathBuf> {
    let named = std::env::var_os("TRS_TRANSLATOR").filter(|p| !p.is_empty()).map(PathBuf::from);
    named.into_iter().chain(program.ancestors().map(|a| a.join("mod-translator"))).map(|p| p.join("translate.sh")).find(|p| p.is_file())
}

fn short(text: &str, n: usize) -> String {
    if text.chars().count() <= n { text.into() } else { text.chars().take(n - 3).collect::<String>() + "..." }
}

fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1e6;
    if mb < 10.0 { format!("{mb:.1} MB") } else { format!("{mb:.0} MB") }
}

/// What the translator said last, for the player.
fn result(code: Option<i32>, lines: &[String]) -> (bool, String) {
    let line = |start: &str| lines.iter().rev().find_map(|l| l.strip_prefix(start)).map(|l| l.trim().to_string());
    match code {
        Some(0) => {
            let left = line("not taken over:").and_then(|l| l.split(',').next().map(String::from)).unwrap_or_default();
            (true, format!("{}. Left out: {left} things, see report.md in its folder.", line("taken over:").unwrap_or_default()))
        }
        Some(3) => (false, "Nothing in this mod can be translated yet.".into()),
        _ => (false, format!("Failed: {}", lines.iter().rev().find(|l| !l.trim().is_empty()).map_or("the translator did not start", |l| l.trim()))),
    }
}

/// Translates one mod after the other. `child`: the program that runs, so that it can be stopped.
fn start(script: PathBuf, marked: Vec<Tmod>, mods: PathBuf, data: &Path, programs: &Path, child: Arc<AtomicU32>) -> Receiver<News> {
    let (tell, news) = channel();
    let (ids, host, loader) = (data.join("lang/en-US/idfields.tsv"), programs.join("trs_host"), tmods::loader());
    std::thread::spawn(move || {
        for (i, m) in marked.iter().enumerate() {
            let _ = tell.send(News::Step(i, "starting".into()));
            let mut c = Command::new("bash");
            c.arg("-c").arg("exec \"$0\" \"$@\" 2>&1").arg(&script).arg(&m.file).arg(&mods).env("TRS_HOST", &host).stdin(Stdio::null()).stdout(Stdio::piped());
            if ids.is_file() {
                c.env("TRS_IDS", &ids);
            }
            if let Some(l) = &loader {
                c.env("TRS_TML", l);
            }
            // Its own group, with all it starts.
            #[cfg(unix)]
            std::os::unix::process::CommandExt::process_group(&mut c, 0);
            let (mut lines, mut code) = (vec![], None);
            match c.spawn() {
                Ok(mut p) => {
                    child.store(p.id(), Relaxed);
                    for l in BufReader::new(p.stdout.take().expect("piped")).split(b'\n').map_while(Result::ok) {
                        let l = String::from_utf8_lossy(&l).into_owned();
                        match l.strip_prefix("step: ") {
                            Some(s) => drop(tell.send(News::Step(i, s.into()))),
                            None => lines.push(l),
                        }
                    }
                    code = p.wait().ok().and_then(|e| e.code());
                    child.store(0, Relaxed);
                }
                Err(e) => lines.push(e.to_string()),
            }
            let (well, said) = result(code, &lines);
            // Nobody listens any more: the window is closed.
            if tell.send(News::One(Made { title: m.title.clone(), well, said })).is_err() {
                return;
            }
        }
        let _ = tell.send(News::End);
    });
    news
}

fn buttons(page: &Page, marked: usize) -> Vec<(Do, String, [f32; 4])> {
    let b = |d, t: &str, x: f32, w: f32| (d, t.to_string(), [x, 460.0, w, 52.0]);
    match page {
        Page::Choose if marked > 0 => vec![b(Do::Translate, &format!("Translate {marked}"), LEFT, 232.0), b(Do::Folder, "Other folder", 296.0, 232.0), b(Do::Play, "To the game", 544.0, 208.0)],
        Page::Choose => vec![b(Do::Folder, "Other folder", 296.0, 232.0), b(Do::Play, "To the game", 544.0, 208.0)],
        Page::Working { .. } => vec![],
        Page::Done { .. } => vec![b(Do::Play, "To the game", LEFT, 232.0), b(Do::More, "More mods", 296.0, 232.0)],
    }
}

fn draw(w: &mut SimpleWindow, page: &Page, l: &Listed, made: &[Made], mods: &Path, chosen: Option<usize>) {
    let wide = |n: f32| ((W - 2.0 * LEFT) / (LETTER * n)) as usize;
    w.fill([0.0, 0.0, W, H], SKY);
    w.fill([24.0, 24.0, W - 48.0, H - 48.0], PANEL);
    w.text(LEFT, 48.0, 3.0, WHITE, "Translate tModLoader mods");
    match page {
        Page::Choose => {
            if let Some(p) = &l.problem {
                wrap(p, 43).iter().enumerate().for_each(|(i, t)| w.text(LEFT, 150.0 + i as f32 * 24.0, 2.0, RED, t));
            } else {
                w.text(LEFT, 84.0, 1.0, SOFT, &short(&l.from, wide(1.0)));
                w.text(LEFT, 104.0, 2.0, WHITE, &format!("{} mods. Mark the ones you want:", l.all.len()));
            }
            for (i, (m, on)) in l.all.iter().enumerate().skip(l.top).take(ROWS) {
                let y = TOP + (i - l.top) as f32 * ROW;
                if i == l.cursor {
                    w.fill([LEFT - 8.0, y, W - 2.0 * LEFT + 16.0, ROW - 2.0], SKY);
                }
                w.fill([LEFT, y + 5.0, 18.0, 18.0], SOFT);
                w.fill([LEFT + 2.0, y + 7.0, 14.0, 14.0], SKY);
                if *on {
                    w.fill([LEFT + 5.0, y + 10.0, 8.0, 8.0], GOLD);
                }
                w.text(LEFT + 30.0, y + 6.0, 2.0, if *on { GOLD } else { WHITE }, &short(&m.title, 28));
                let there = l.there.iter().find(|t| t.0 == m.name).map(|t| if t.1 == m.version { "translated" } else { "older one translated" });
                w.text(544.0, y + 6.0, 1.0, SOFT, &short(&format!("{}, {}", m.version, size(m.bytes)), 25));
                w.text(544.0, y + 17.0, 1.0, GOLD, there.unwrap_or(""));
            }
            if l.all.len() > ROWS {
                let (h, n) = (ROWS as f32 * ROW, l.all.len() as f32);
                w.fill([W - 40.0, TOP, 6.0, h], SKY);
                w.fill([W - 40.0, TOP + h * l.top as f32 / n, 6.0, h * ROWS as f32 / n], SOFT);
            }
            w.text(LEFT, 440.0, 1.0, SOFT, "Click or Space marks one; the wheel, the arrows or a letter go through the list.");
        }
        Page::Working { at, step } => {
            let all = l.marked();
            w.text(LEFT, 120.0, 2.0, WHITE, &format!("Mod {} of {}:", at + 1, all.len()));
            w.text(LEFT, 150.0, 2.0, GOLD, &short(&all.get(*at).map_or(String::new(), |m| m.title.clone()), wide(2.0)));
            w.text(LEFT, 190.0, 2.0, SOFT, &short(step, wide(2.0)));
            w.fill([LEFT, 240.0, W - 2.0 * LEFT, 28.0], SKY);
            w.fill([LEFT + 4.0, 244.0, (W - 2.0 * LEFT - 8.0) * *at as f32 / all.len().max(1) as f32, 20.0], GOLD);
            for (i, t) in wrap("A small mod takes some seconds, a big one minutes. Closing this window stops it; the mods that are done stay.", 43).iter().enumerate() {
                w.text(LEFT, 300.0 + i as f32 * 24.0, 2.0, SOFT, t);
            }
        }
        Page::Done { scroll } => {
            w.text(LEFT, 84.0, 1.0, SOFT, &short(&format!("They are in {}", mods.display()), wide(1.0)));
            w.text(LEFT, 104.0, 2.0, WHITE, "Done. In the game: Mods, Manage Mods.");
            let mut y = TOP + 8.0;
            for m in &made[(*scroll).min(made.len())..] {
                let said = wrap(&m.said, wide(1.0));
                if y + 34.0 + said.len() as f32 * 12.0 > 452.0 {
                    w.text(LEFT, 444.0, 1.0, SOFT, "The wheel shows more.");
                    break;
                }
                w.text(LEFT, y, 2.0, if m.well { GOLD } else { RED }, &short(&m.title, wide(2.0)));
                said.iter().enumerate().for_each(|(i, t)| w.text(LEFT, y + 22.0 + i as f32 * 12.0, 1.0, WHITE, t));
                y += 34.0 + said.len() as f32 * 12.0;
            }
        }
    }
    for (i, (_, t, r)) in buttons(page, l.marked().len()).into_iter().enumerate() {
        button(w, r, &t, chosen == Some(i));
    }
}

/// Stops the translator and all it started.
fn stop(child: &AtomicU32) {
    let id = child.swap(0, Relaxed);
    if id != 0 {
        let _ = Command::new("kill").arg("--").arg(format!("-{id}")).status();
    }
}

/// Shows the page until the player goes on to the game (true) or closes the window (false).
/// `TRS_TRANSLATE_SHOTS=folder` with `TRS_TRANSLATE_PICK=name,name` (a check without a player): marks those, translates them and writes a picture of each page.
pub fn run(data: &Path, programs: &Path, program: &Path) -> Result<bool, String> {
    let mods = prepare::saves(data).join("Mods");
    let Some(script) = translator(program) else {
        return Err("The mod translator is not on this computer.\n\nIt is a project of its own (mod-translator) and needs its folder beside the port's, with the .NET SDK and Rust. Another place: TRS_TRANSLATOR=folder.".into());
    };
    let mut w = SimpleWindow::new("Terraria port", W as u32, H as u32).map_err(|e| e.0)?;
    let mut folders = tmods::folders();
    let mut l = Listed::new(&folders, &mods);
    let (mut page, mut made, mut chosen, mut waiting) = (Page::Choose, Vec::<Made>::new(), None::<usize>, false);
    let (mut news, child) = (None::<Receiver<News>>, Arc::new(AtomicU32::new(0)));
    let shots = std::env::var_os("TRS_TRANSLATE_SHOTS").map(PathBuf::from);
    if let Ok(pick) = std::env::var("TRS_TRANSLATE_PICK") {
        l.all.iter_mut().for_each(|m| m.1 = pick.split(',').any(|p| p == m.0.name));
        l.go(l.all.iter().position(|m| m.1).unwrap_or(0) as isize);
    }
    let mut frame = 0u32;
    loop {
        let (mut todo, mut events) = (None, vec![]);
        w.poll_events(&mut events);
        let bs = buttons(&page, l.marked().len());
        let over = |x: f32, y: f32| bs.iter().position(|(_, _, r)| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]);
        for e in events {
            match (e, &mut page) {
                (Event::Quit, _) => {
                    stop(&child);
                    return Ok(false);
                }
                (Event::MouseMove { x, y, .. }, _) => chosen = over(x, y),
                (Event::MouseButton { button: MouseButton::Left, pressed: true, x, y }, page) => match over(x, y) {
                    Some(i) => todo = Some(bs[i].0),
                    None if matches!(page, Page::Choose) && (LEFT - 8.0..W - 44.0).contains(&x) && (TOP..TOP + ROWS as f32 * ROW).contains(&y) => l.mark(l.top + ((y - TOP) / ROW) as usize),
                    None => {}
                },
                (Event::MouseWheel { dy, .. }, Page::Choose) => l.scroll(-3 * dy.signum() as isize),
                (Event::MouseWheel { dy, .. }, Page::Done { scroll }) => *scroll = (*scroll as isize - dy.signum() as isize).clamp(0, made.len().max(1) as isize - 1) as usize,
                (Event::Key { scancode, pressed: true, .. }, Page::Choose) => match scancode {
                    // Down, up, page down and up, home, end; space, Enter (both); letters.
                    81 => l.go(l.cursor as isize + 1),
                    82 => l.go(l.cursor as isize - 1),
                    78 => l.go((l.cursor + ROWS) as isize),
                    75 => l.go(l.cursor as isize - ROWS as isize),
                    74 => l.go(0),
                    77 => l.go(l.all.len() as isize),
                    44 => l.mark(l.cursor),
                    40 | 88 if !l.marked().is_empty() => todo = Some(Do::Translate),
                    4..=29 => l.letter((b'a' + (scancode - 4) as u8) as char),
                    _ => {}
                },
                (Event::Key { scancode: 40 | 88, pressed: true, repeat: false, .. }, Page::Done { .. }) => todo = Some(Do::Play),
                _ => {}
            }
        }
        if shots.is_some() && frame % 30 == 29 {
            match page {
                Page::Choose if l.marked().is_empty() => return Err("nothing is marked: TRS_TRANSLATE_PICK".into()),
                Page::Choose => todo = Some(Do::Translate),
                Page::Working { .. } => {}
                Page::Done { .. } => return Ok(false),
            }
        }
        // While the folder dialog is open its answer is awaited.
        match todo.filter(|_| !waiting) {
            Some(Do::Translate) => match trs_saveguard::create_dir_all(&mods) {
                Ok(()) => {
                    made.clear();
                    news = Some(start(script.clone(), l.marked(), mods.clone(), data, programs, child.clone()));
                    page = Page::Working { at: 0, step: String::new() };
                }
                Err(e) => l.problem = Some(format!("{}: {e}", mods.display())),
            },
            Some(Do::Folder) => {
                w.pick_folder();
                waiting = true;
            }
            Some(Do::Play) => return Ok(true),
            Some(Do::More) => (page, l) = (Page::Choose, Listed::new(&folders, &mods)),
            None => {}
        }
        if let Some(p) = w.picked() {
            waiting = false;
            match p {
                Ok(Some(f)) => {
                    folders = vec![f];
                    l = Listed::new(&folders, &mods);
                }
                Ok(None) => {}
                Err(e) => l.problem = Some(format!("The folder dialog did not open: {e}")),
            }
        }
        for n in news.iter().flat_map(|n| n.try_iter()).collect::<Vec<_>>() {
            match n {
                News::Step(at, step) => page = Page::Working { at, step },
                News::One(m) => made.push(m),
                // The pictures of a check are counted from here.
                News::End => (page, news, frame) = (Page::Done { scroll: 0 }, None, 0),
            }
        }
        draw(&mut w, &page, &l, &made, &mods, chosen);
        if let Some(to) = shots.as_ref().filter(|_| frame % 30 == 15) {
            let name = match page {
                Page::Choose => "t1-choose",
                Page::Working { .. } => "t2-working",
                Page::Done { .. } => "t3-done",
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
    fn results_are_said_in_words() {
        let l = |t: &[&str]| t.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        assert_eq!(result(Some(0), &l(&["taken over: 3 items", "not taken over: 5, a little different: 2", "/x"])), (true, "3 items. Left out: 5 things, see report.md in its folder.".into()));
        assert!(!result(Some(3), &[]).0);
        assert_eq!(result(Some(1), &l(&["why", ""])), (false, "Failed: why".into()));
    }

    #[test]
    fn the_list_goes_with_its_cursor() {
        let m = |t: &str| (Tmod { file: "/x".into(), name: t.into(), title: t.into(), version: "1".into(), bytes: 0 }, false);
        let mut l = Listed { all: (0..30).map(|i| m(&format!("{}{i}", if i < 20 { "a" } else { "b" }))).collect(), there: vec![], from: String::new(), cursor: 0, top: 0, problem: None };
        l.go(12);
        assert_eq!((l.cursor, l.top), (12, 3));
        l.letter('b');
        assert_eq!((l.cursor, l.top), (20, 11));
        l.go(-4);
        assert_eq!((l.cursor, l.top), (0, 0));
        l.scroll(99);
        assert_eq!(l.top, 20);
        l.mark(21);
        assert_eq!(l.marked().len(), 1);
    }

    #[test]
    fn button_texts_fit() {
        for (p, n) in [(Page::Choose, 100), (Page::Choose, 0), (Page::Done { scroll: 0 }, 0)] {
            for (_, t, r) in buttons(&p, n) {
                assert!(t.len() as f32 * LETTER * 2.0 + 12.0 <= r[2] && r[0] + r[2] <= W - 24.0, "{t}");
            }
        }
    }
}
