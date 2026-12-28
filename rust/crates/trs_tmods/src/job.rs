//! The mod translator (a project of its own, `mod-translator/translate.sh`) at work: one mod after the other, beside the caller.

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
    pub said: String,
}

enum News {
    Step(usize, String),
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
    pub made: Vec<Made>,
    pub done: bool,
}

/// Why there is none, for the player.
pub const NO_TRANSLATOR: &str = "The mod translator is not on this computer. It is a project of its own (mod-translator) and needs its folder beside the port's, with the .NET SDK and Rust. Another place: TRS_TRANSLATOR=folder.";

/// `TRS_TRANSLATOR`, or `mod-translator` beside the program or in a folder above it.
pub fn translator(program: &Path) -> Option<PathBuf> {
    let named = std::env::var_os("TRS_TRANSLATOR").filter(|p| !p.is_empty()).map(PathBuf::from);
    named.into_iter().chain(program.ancestors().map(|a| a.join("mod-translator"))).map(|p| p.join("translate.sh")).find(|p| p.is_file())
}

/// Name and version of the translated ones in a folder of mods: the translator writes into each `mod.toml` what it was made from.
pub fn translated(mods: &Path) -> Vec<(String, String)> {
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

/// What the translator said last, for the player.
fn result(code: Option<i32>, lines: &[String]) -> (bool, String) {
    let line = |start: &str| lines.iter().rev().find_map(|l| l.strip_prefix(start)).map(|l| l.trim().to_string());
    match code {
        Some(0) => {
            let left = line("not taken over:").and_then(|l| l.split(',').next().map(String::from)).unwrap_or_default();
            (true, format!("{}. Left out: {left} things, see report.md in its folder.", line("taken over:").unwrap_or_default()))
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
        let job = Job { news, child: child.clone(), stopped: stopped.clone(), titles: marked.iter().map(|m| m.title.clone()).collect(), at: 0, step: "starting".into(), made: vec![], done: false };
        let (ids, host, loader) = (data.join("lang/en-US/idfields.tsv"), programs.join("trs_host"), crate::loader());
        std::thread::spawn(move || {
            for (i, m) in marked.iter().enumerate().take_while(|_| !stopped.load(SeqCst)) {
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
                        child.store(p.id(), SeqCst);
                        // Stopped while it started.
                        if stopped.load(SeqCst) {
                            kill(&child);
                        }
                        for l in BufReader::new(p.stdout.take().expect("piped")).split(b'\n').map_while(Result::ok) {
                            let l = String::from_utf8_lossy(&l).into_owned();
                            match l.strip_prefix("step: ") {
                                Some(s) => drop(tell.send(News::Step(i, s.into()))),
                                None => lines.push(l),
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
                let (well, said) = result(code, &lines);
                let _ = tell.send(News::One(Made { title: m.title.clone(), well, said }));
            }
            let _ = tell.send(News::End);
        });
        job
    }

    /// Whether something is new.
    pub fn poll(&mut self) -> bool {
        let mut new = false;
        while let Ok(n) = self.news.try_recv() {
            new = true;
            match n {
                News::Step(at, step) => (self.at, self.step) = (at, step),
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
    fn results_are_said_in_words() {
        let l = |t: &[&str]| t.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        assert_eq!(result(Some(0), &l(&["taken over: 3 items", "not taken over: 5, a little different: 2", "/x"])), (true, "3 items. Left out: 5 things, see report.md in its folder.".into()));
        assert!(!result(Some(3), &[]).0);
        assert!(result(Some(3), &l(&["made of: GlobalTile, ModSystem", "nothing"])).1.ends_with("does not know: GlobalTile, ModSystem."));
        assert_eq!(result(Some(1), &l(&["why", ""])), (false, "Failed: why".into()));
    }

    #[cfg(unix)]
    #[test]
    fn one_after_the_other_and_a_dropped_one_stops() {
        let d = std::env::temp_dir().join(format!("trs-job-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("t.sh"), "#!/bin/bash\necho \"step: at it\"\n[ \"$1\" = /slow ] && { sleep 2; touch \"$2/late\"; }\necho \"taken over: 1 items\"\n").unwrap();
        std::fs::set_permissions(d.join("t.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let m = |f: &str| Tmod { file: f.into(), name: f.into(), title: f.into(), version: "1".into(), bytes: 0, about: String::new() };
        let wait = |j: &mut Job, until: &dyn Fn(&Job) -> bool| (0..400).any(|_| { j.poll(); std::thread::sleep(std::time::Duration::from_millis(5)); until(j) });
        let mut j = Job::start(d.join("t.sh"), vec![m("/a"), m("/b")], d.clone(), &d, &d);
        assert!(wait(&mut j, &|j| j.done) && j.made.len() == 2 && j.made[1].well, "{:?}", j.made);
        let mut j = Job::start(d.join("t.sh"), vec![m("/slow")], d.clone(), &d, &d);
        assert!(wait(&mut j, &|j| j.step == "at it"));
        drop(j);
        std::thread::sleep(std::time::Duration::from_millis(2300));
        assert!(!d.join("late").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
