//! The mod translator (`mod-translator/translate.sh`) at work: one mod after the other, beside the caller.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

use crate::Tmod;

/// What became of one mod.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub title: String,
    pub well: bool,
    /// It is in the game, but without something it needs to be of use (`lacks`; `said` begins with it).
    pub in_part: bool,
    pub said: String,
}

enum News {
    Step(usize, String),
    /// How much of the mod is done, and of the step.
    Part(f32, f32),
    /// What it is at within the step.
    Doing(String),
    One(Made),
    End,
}

/// Dropped, it stops; the mods that are done stay.
pub struct Job {
    news: Receiver<News>,
    child: Arc<AtomicU32>,
    stopped: Arc<AtomicBool>,
    pub titles: Vec<String>,
    /// Which one it is at, and what it does with it.
    pub at: usize,
    pub step: String,
    /// Within the step: the thing it is at, or for how long.
    pub doing: String,
    /// How much is done, from 0 to 1: of all the marked mods, and of the step.
    pub part: [f32; 2],
    pub made: Vec<Made>,
    pub done: bool,
}

/// "progress: 0.42 0.7", as the translator says it.
fn progress(line: &str) -> Option<(f32, f32)> {
    let (a, b) = line.strip_prefix("progress: ")?.trim().split_once(' ')?;
    let part = |t: &str| t.parse::<f32>().ok().filter(|n| n.is_finite()).map(|n| n.clamp(0.0, 1.0));
    Some((part(a)?, part(b)?))
}

const OF: &str = "Translated from tModLoader's ";

/// Why there is none, for the player.
pub const NO_TRANSLATOR: &str = "The mod translator is not on this computer. It is the folder mod-translator beside the game (in the zip with the translator, or in the port's repository), with the .NET SDK and Rust. Another place: TRS_TRANSLATOR=folder.";

/// `TRS_TRANSLATOR`, or `mod-translator` beside the program or in a folder above it.
pub fn translator(program: &Path) -> Option<PathBuf> {
    let named = std::env::var_os("TRS_TRANSLATOR").filter(|p| !p.is_empty()).map(PathBuf::from);
    named.into_iter().chain(program.ancestors().map(|a| a.join("mod-translator"))).map(|p| p.join("translate.sh")).find(|p| p.is_file())
}

/// A mod in the port's folder that was translated.
#[derive(Clone, Debug, PartialEq)]
pub struct Translated {
    pub folder: PathBuf,
    /// tModLoader's name of it.
    pub name: String,
    pub version: String,
    /// Which translator it was: they are counted (`made` in its folder) whenever mods should be translated again.
    pub made: u32,
}

/// The count of the translator that is there.
pub fn newest(translator: &Path) -> u32 {
    translator.parent().and_then(|p| std::fs::read_to_string(p.join("made")).ok()).and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

/// The translated ones in a folder of mods: the translator writes into each `mod.toml` what it was made from.
pub fn translated(mods: &Path) -> Vec<Translated> {
    let value = |text: &str, key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(" = \"")?.strip_suffix('"').map(String::from));
    let folders = std::fs::read_dir(mods).into_iter().flatten().flatten();
    folders
        .filter_map(|e| {
            let t = std::fs::read_to_string(e.path().join("mod.toml")).ok()?;
            // The first ones had it in the description.
            let said = t.lines().find_map(|l| l.strip_prefix("# ").map(String::from).filter(|l| l.contains(OF))).or_else(|| value(&t, "description"))?;
            let (name, made) = said.strip_prefix(OF)?.split_once(" by the mod translator")?;
            let made = made.trim_start_matches([',', ' ']).parse().unwrap_or(1);
            Some(Translated { folder: e.path(), name: name.into(), version: value(&t, "version").unwrap_or_default(), made })
        })
        .collect()
}

/// What a translated mod does not have in the game, for the player, out of the translator's report in its folder. Not everything it left out: what makes
/// a mod seem broken, its main part, its windows, its settings and keys, and a mod it is built on. None when nothing of that is left out.
pub fn lacks(folder: &Path) -> Option<String> {
    let t = std::fs::read_to_string(folder.join("report.md")).ok()?;
    // Its classes of windows, and the variables that hold them.
    let windows = ["a kind of Terraria.UI.", "a kind of Terraria.GameContent.UI.Elements.", "the type Terraria.UI.UserInterface"].iter().any(|w| t.contains(w));
    let count = |what: &str, one: &str| {
        let n: u32 = t.lines().find_map(|l| l.strip_prefix(&format!("- **the {one}s**: "))?.strip_suffix(&format!(" {what}")))?.parse().ok()?;
        Some(format!("{n} {one}{}", if n == 1 { "" } else { "s" }))
    };
    let unused: Vec<String> = ["setting", "key"].iter().filter_map(|one| count("belong to what is not taken over", one)).collect();
    let built_on: Vec<&str> = t.lines().filter_map(|l| l.strip_prefix("- **the mod**: it needs the mod ")?.split_once(", of which nothing is translated").map(|m| m.0)).collect();
    let mut says = vec![];
    if let Some(n) = t.lines().find_map(|l| l.strip_prefix("**The main part of this mod is missing**: ")?.split_once(" parts").map(|n| n.0)) {
        says.push(format!("Its main part is missing ({n} parts), so it will probably not do what it is for."));
    }
    if !built_on.is_empty() {
        says.push(format!("It is built on {}, of which nothing could be translated.", built_on.join(" and ")));
    }
    if windows {
        says.push("Its own windows do not work yet.".into());
    }
    if !unused.is_empty() {
        says.push(format!("Left out, as nothing here would use them: {}.", unused.join(" and ")));
    }
    (!says.is_empty()).then(|| says.join(" "))
}

/// What became of a mod, with what it lacks in the game.
fn made(mods: &Path, name: &str, title: String, code: Option<i32>, lines: &[String]) -> Made {
    let (well, said) = result(code, lines);
    match translated(mods).iter().find(|t| well && t.name == name).and_then(|t| lacks(&t.folder)) {
        Some(l) => Made { title, well, in_part: true, said: format!("{l} Translated: {said}") },
        None => Made { title, well, in_part: false, said },
    }
}

/// What the translator said last, for the player.
fn result(code: Option<i32>, lines: &[String]) -> (bool, String) {
    let line = |start: &str| lines.iter().rev().find_map(|l| l.strip_prefix(start)).map(|l| l.trim().to_string());
    match code {
        Some(0) => {
            let left = line("not taken over:").and_then(|l| l.split(',').next().map(String::from)).unwrap_or_default();
            (true, format!("{}. Left out: {left} things, see report.md in its folder.", line("taken over:").unwrap_or_default()))
        }
        Some(4) => {
            let missing = line("missing:").unwrap_or_default();
            (false, format!("It cannot be translated: it needs {}, not among your mods of tModLoader. Subscribe to what is missing in its Workshop, then translate it again.", missing.replace("; ", " and ")))
        }
        Some(3) => {
            let kinds = line("made of:").map(|k| format!(" It is made of code the translator does not know: {k}.")).unwrap_or_default();
            (false, format!("Nothing in this mod can be translated yet, so it is not in Manage Mods.{kinds}"))
        }
        _ => (false, format!("Failed: {}", lines.iter().rev().find(|l| !l.trim().is_empty()).map_or("the translator did not start", |l| l.trim()))),
    }
}

fn kill(child: &AtomicU32) {
    let id = child.swap(0, SeqCst);
    if id != 0 {
        // Its group, with all it started.
        let _ = Command::new("kill").arg("--").arg(format!("-{id}")).status();
    }
}

impl Job {
    /// `mods` gets a folder for each. `data`: the port's own folder; `programs`: the one with `trs_host`.
    pub fn start(script: PathBuf, marked: Vec<Tmod>, mods: PathBuf, data: &Path, programs: &Path) -> Job {
        let (tell, news) = channel();
        let (child, stopped) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let job = Job { news, child: child.clone(), stopped: stopped.clone(), titles: marked.iter().map(|m| m.title.clone()).collect(), at: 0, step: "starting".into(), doing: String::new(), part: [0.0; 2], made: vec![], done: false };
        let (ids, host, loader) = (data.join("lang/en-US/idfields.tsv"), programs.join("trs_host"), crate::loader());
        std::thread::spawn(move || {
            // Where the mods they need can be; the translator does those first.
            let folders = crate::folders().iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join("\n");
            let mut before = std::collections::HashSet::new();
            for (i, m) in marked.iter().enumerate().take_while(|_| !stopped.load(SeqCst)) {
                if before.contains(&m.name) {
                    continue;
                }
                let _ = tell.send(News::Step(i, "starting".into()));
                let mut c = Command::new("bash");
                c.arg("-c").arg("exec \"$0\" \"$@\" 2>&1").arg(&script).arg(&m.file).arg(&mods).env("TRS_HOST", &host).env("TRS_TMODS", &folders).stdin(Stdio::null()).stdout(Stdio::piped());
                if ids.is_file() {
                    c.env("TRS_IDS", &ids);
                }
                if let Some(l) = &loader {
                    c.env("TRS_TML", l);
                }
                // Its own group, with all it starts.
                #[cfg(unix)]
                std::os::unix::process::CommandExt::process_group(&mut c, 0);
                let (mut lines, mut code, mut needed) = (vec![], None, None::<(String, String, usize)>);
                match c.spawn() {
                    Ok(mut p) => {
                        child.store(p.id(), SeqCst);
                        // Stopped while it started.
                        if stopped.load(SeqCst) {
                            kill(&child);
                        }
                        for l in BufReader::new(p.stdout.take().expect("piped")).split(b'\n').map_while(Result::ok) {
                            let l = String::from_utf8_lossy(&l).into_owned();
                            if let Some((whole, step)) = progress(&l) {
                                let _ = tell.send(News::Part(whole, step));
                            } else if let Some(s) = l.strip_prefix("doing: ") {
                                let _ = tell.send(News::Doing(s.into()));
                            } else if let Some(s) = l.strip_prefix("step: ") {
                                let of = needed.as_ref().map_or(String::new(), |n| format!("{}, which it needs: ", n.1));
                                let _ = tell.send(News::Step(i, of + s));
                            } else if let Some(n) = l.strip_prefix("needed: ") {
                                let (name, title) = n.split_once(' ').unwrap_or((n, ""));
                                before.insert(name.to_string());
                                needed = Some((name.to_string(), if title.is_empty() { name } else { title }.to_string(), lines.len()));
                            } else if let Some((n, (name, title, from))) = l.strip_prefix("ended: ").zip(needed.take_if(|_| l.starts_with("ended: "))) {
                                let of = made(&mods, &name, title, n.parse().ok(), &lines.split_off(from));
                                let _ = tell.send(News::One(Made { said: format!("{} needs it. {}", m.title, of.said), ..of }));
                            } else {
                                lines.push(l);
                            }
                        }
                        // Not after `wait`: its number can be another program's then.
                        child.store(0, SeqCst);
                        code = p.wait().ok().and_then(|e| e.code());
                    }
                    Err(e) => lines.push(e.to_string()),
                }
                if stopped.load(SeqCst) {
                    break;
                }
                let _ = tell.send(News::One(made(&mods, &m.name, m.title.clone(), code, &lines)));
            }
            let _ = tell.send(News::End);
        });
        job
    }

    /// Whether something is new, other than `part` and `doing`.
    pub fn poll(&mut self) -> bool {
        let (mut new, of) = (false, self.titles.len().max(1) as f32);
        while let Ok(n) = self.news.try_recv() {
            new |= !matches!(n, News::Part(..) | News::Doing(_));
            match n {
                // The whole never goes back.
                News::Part(whole, step) => self.part = [self.part[0].max((self.at as f32 + whole) / of), step],
                News::Step(at, step) => {
                    self.part = [self.part[0].max(at as f32 / of), 0.0];
                    (self.at, self.step, self.doing) = (at, step, String::new());
                }
                News::Doing(d) => self.doing = d,
                News::One(m) => self.made.push(m),
                News::End => self.done = true,
            }
        }
        new
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stopped.store(true, SeqCst);
        kill(&self.child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_of_an_older_translator_is_known() {
        let d = std::env::temp_dir().join(format!("trs-tmods-made-{}", std::process::id()));
        for (n, t) in [
            ("a", "name = \"a\"\nversion = \"1\"\ndescription = \"Translated from tModLoader's Aa by the mod translator.\"\n"),
            ("b", "# Translated from tModLoader's Bb by the mod translator, 2\nname = \"b\"\nversion = \"3\"\ndescription = \"Digs.\"\n"),
            ("c", "name = \"c\"\ndescription = \"By hand\"\n"),
        ] {
            std::fs::create_dir_all(d.join(n)).unwrap();
            std::fs::write(d.join(n).join("mod.toml"), t).unwrap();
        }
        std::fs::write(d.join("made"), "2\n").unwrap();
        let mut all: Vec<_> = translated(&d).into_iter().map(|t| (t.name, t.version, t.made)).collect();
        all.sort();
        assert_eq!(all, [("Aa".to_string(), "1".to_string(), 1), ("Bb".to_string(), "3".to_string(), 2)]);
        assert_eq!((newest(&d.join("translate.sh")), newest(&d.join("a/translate.sh"))), (2, 0));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn what_a_mod_lacks_is_said() {
        let d = std::env::temp_dir().join(format!("trs-tmods-lacks-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let says = |t: &str| {
            std::fs::write(d.join("report.md"), t).unwrap();
            lacks(&d)
        };
        assert_eq!(says("Taken over: 2 keys.\n\n## Not taken over: 1\n\n- **A.Call**: the port has no place where this is called\n"), None);
        assert_eq!(
            says("- **A.B**: the class W: it is a kind of Terraria.UI.UIState\n- **the settings**: 5 belong to what is not taken over\n- **the keys**: 1 belong to what is not taken over\n").unwrap(),
            "Its own windows do not work yet. Left out, as nothing here would use them: 5 settings and 1 key."
        );
        assert_eq!(
            says("- **the mod**: it needs the mod Frame, of which nothing is translated; what it does with it is left out\n").unwrap(),
            "It is built on Frame, of which nothing could be translated."
        );
        assert_eq!(
            says("# M\n\n**The main part of this mod is missing**: 9 of its 10 parts are not taken over. It will probably not do what it is for.\n\nTaken over: 1 items.\n").unwrap(),
            "Its main part is missing (9 of its 10 parts), so it will probably not do what it is for."
        );
        // The result of the translation begins with it; one that failed has none.
        std::fs::create_dir_all(d.join("mods/m")).unwrap();
        std::fs::write(d.join("mods/m/mod.toml"), "# Translated from tModLoader's Mm by the mod translator, 2\nname = \"m\"\n").unwrap();
        std::fs::write(d.join("mods/m/report.md"), "- **the keys**: 2 belong to what is not taken over\n").unwrap();
        let of = |name: &str, code| made(&d.join("mods"), name, "M".into(), Some(code), &["taken over: 1 items".to_string(), "not taken over: 3".to_string()]);
        assert_eq!((of("Mm", 0).in_part, of("Mm", 1).in_part, of("Other", 0).in_part), (true, false, false));
        assert_eq!(of("Mm", 0).said, "Left out, as nothing here would use them: 2 keys. Translated: 1 items. Left out: 3 things, see report.md in its folder.");
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(lacks(&d), None);
    }

    #[test]
    fn results_are_said_in_words() {
        let l = |t: &[&str]| t.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        assert_eq!(result(Some(0), &l(&["taken over: 3 items", "not taken over: 5, a little different: 2", "/x"])), (true, "3 items. Left out: 5 things, see report.md in its folder.".into()));
        assert!(!result(Some(3), &[]).0);
        assert!(result(Some(3), &l(&["made of: GlobalTile, ModSystem", "nothing"])).1.ends_with("does not know: GlobalTile, ModSystem."));
        assert!(result(Some(4), &l(&["missing: A 1.2 or newer, 1.0 is there; B (for C)"])).1.contains("it needs A 1.2 or newer, 1.0 is there and B (for C), not"));
        assert_eq!(result(Some(1), &l(&["why", ""])), (false, "Failed: why".into()));
    }

    #[cfg(unix)]
    #[test]
    fn one_after_the_other_and_a_dropped_one_stops() {
        let d = std::env::temp_dir().join(format!("trs-job-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("t.sh"), "#!/bin/bash\necho \"step: at it\"\necho \"progress: 0.5 0.25\"\necho \"doing: Blade (1 of 2)\"\n[ \"$1\" = /slow ] && { sleep 2; touch \"$2/late\"; }\necho \"taken over: 1 items\"\n").unwrap();
        std::fs::set_permissions(d.join("t.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let m = |f: &str| Tmod { file: f.into(), name: f.into(), title: f.into(), version: "1".into(), bytes: 0, about: String::new(), needs: vec![] };
        let wait = |j: &mut Job, until: &dyn Fn(&Job) -> bool| (0..400).any(|_| { j.poll(); std::thread::sleep(std::time::Duration::from_millis(5)); until(j) });
        let mut j = Job::start(d.join("t.sh"), vec![m("/a"), m("/b")], d.clone(), &d, &d);
        assert!(wait(&mut j, &|j| j.done) && j.made.len() == 2 && j.made[1].well, "{:?}", j.made);
        // Half of the second of two.
        assert_eq!((j.part, j.doing.as_str()), ([0.75, 0.25], "Blade (1 of 2)"));
        assert_eq!((progress("progress: 2 0.5"), progress("progress: 0.5"), progress("progress: a b")), (Some((1.0, 0.5)), None, None));
        // What the first one needs is done with it, and not again when it is marked too.
        std::fs::write(d.join("t.sh"), "#!/bin/bash\n[ \"$1\" = /a ] && printf '%s\\n' 'needed: /b Bee' 'step: at it' 'nothing' 'ended: 3'\necho \"taken over: 1 items\"\nsleep 0.1\n[ \"$1\" = /slow ] || exit 0; echo \"step: at it\"; sleep 2; touch \"$2/late\"\n").unwrap();
        let mut j = Job::start(d.join("t.sh"), vec![m("/a"), m("/b")], d.clone(), &d, &d);
        assert!(wait(&mut j, &|j| j.step == "Bee, which it needs: at it"));
        assert!(wait(&mut j, &|j| j.done) && j.made.len() == 2 && j.made[0].title == "Bee" && !j.made[0].well && j.made[0].said.starts_with("/a needs it. ") && j.made[1].well, "{:?}", j.made);
        let mut j = Job::start(d.join("t.sh"), vec![m("/slow")], d.clone(), &d, &d);
        assert!(wait(&mut j, &|j| j.step == "at it"));
        drop(j);
        std::thread::sleep(std::time::Duration::from_millis(2300));
        assert!(!d.join("late").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
