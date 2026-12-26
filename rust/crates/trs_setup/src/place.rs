//! Where the port's own folder is (user, 2026-12-26): beside the AppImage or `terraria-rs.exe`, or where the player chose.

use std::path::{Path, PathBuf};

use crate::prepare::ready;

/// The folder's name, beside the program or in a folder the player picks.
pub const FOLDER: &str = "Terraria-port-data";
/// Beside the program: the path of the folder, when it is not [`FOLDER`] there.
const NOTE: &str = "Terraria-port-folder.txt";

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub data: PathBuf,
    /// A complete folder from before, elsewhere: its characters and worlds must not be lost from sight.
    pub old: Option<PathBuf>,
}

/// The two places the port looks at.
#[derive(Clone, Debug)]
pub struct Places {
    /// The folder with the AppImage or the program.
    pub program: PathBuf,
    /// The user's own data folder (`trs_assets::root::data_dir`), the only place until 2026-12-26.
    pub user: Option<PathBuf>,
}

/// The folder the player started the program from. In an AppImage the program itself lies in a mounted picture that is gone afterwards.
pub fn program_folder(programs: &Path) -> PathBuf {
    let var = |n| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute());
    // Another AppImage (a terminal) that started this program leaves its own names in the environment.
    match (var("APPIMAGE"), var("APPDIR")) {
        (Some(file), Some(mounted)) if programs.starts_with(&mounted) => file.parent().map(Path::to_path_buf).unwrap_or_else(|| programs.into()),
        _ => programs.into(),
    }
}

/// Whether files can be made in this folder.
fn writable(folder: &Path) -> bool {
    let probe = folder.join(format!(".terraria-port-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

impl Places {
    pub fn beside(&self) -> PathBuf {
        self.program.join(FOLDER)
    }

    fn note(&self) -> Option<PathBuf> {
        let notes = [Some(self.program.join(NOTE)), self.user.as_ref().map(|u| u.join(NOTE))];
        notes.into_iter().flatten().filter_map(|p| std::fs::read_to_string(p).ok()).map(|t| PathBuf::from(t.trim_end_matches(['\r', '\n']))).find(|p| p.is_absolute())
    }

    pub fn find(&self) -> Place {
        let beside = self.beside();
        if ready(&beside) {
            return Place { data: beside, old: None };
        }
        if let Some(data) = self.note() {
            return Place { data, old: None };
        }
        match &self.user {
            Some(u) if !beside.exists() && !writable(&self.program) => Place { data: u.clone(), old: None },
            u => Place { data: beside, old: u.clone().filter(|u| ready(u)) },
        }
    }

    /// For the next start.
    pub fn remember(&self, data: &Path) -> Result<(), String> {
        let mine = self.program.join(NOTE);
        let theirs = self.user.as_ref().map(|u| u.join(NOTE));
        let _ = std::fs::remove_file(&mine);
        if let Some(t) = &theirs {
            let _ = std::fs::remove_file(t);
        }
        if self.find() == (Place { data: data.into(), old: None }) {
            return Ok(());
        }
        let text = format!("{}\n", data.to_str().ok_or("The name of this folder cannot be written down.")?);
        if std::fs::write(&mine, &text).is_ok() {
            return Ok(());
        }
        let theirs = theirs.ok_or("The chosen folder cannot be remembered: there is no home folder.")?;
        theirs.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&theirs, &text)).map_err(|e| format!("{}: {e}", theirs.display()))
    }
}

/// The port's folder for a folder the player picked: a new one in it, so that its other files stay apart; or that folder, if it is one.
pub fn within(picked: &Path) -> PathBuf {
    if picked.file_name().is_some_and(|n| n == FOLDER) || ready(picked) {
        picked.into()
    } else {
        picked.join(FOLDER)
    }
}

/// Whether the port can keep its files there.
pub fn check(data: &Path) -> Result<(), String> {
    if data.to_str().is_none_or(|p| p.contains(['"', '\n'])) {
        return Err(format!("The game cannot use this folder, because of a letter in its name: {}", data.display()));
    }
    trs_saveguard::check_write(&data.join("Saves")).map_err(|_| "This is the original game's own save folder. Please choose another one.".to_string())?;
    let there = data.ancestors().find(|p| p.is_dir()).ok_or(format!("This folder is not there: {}", data.display()))?;
    if writable(there) { Ok(()) } else { Err(format!("Files cannot be written there: {}", there.display())) }
}

/// Brings a whole folder to its new place. On another drive it is copied, and the old one stays.
pub fn bring(old: &Path, new: &Path, tell: &mut dyn FnMut(&str, f32)) -> Result<(), String> {
    let io = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    tell("Moving the files", 0.0);
    if let Some(p) = new.parent() {
        std::fs::create_dir_all(p).map_err(|e| io(p, e))?;
    }
    // Not over something: an empty folder may be replaced, others not (Linux and Windows both refuse).
    if new.exists() && std::fs::remove_dir(new).is_err() {
        return Err(format!("There are already other files in {}", new.display()));
    }
    if std::fs::rename(old, new).is_ok() {
        return Ok(());
    }
    let whole = trs_assets::extract::tree_size(old).max(1);
    let half = new.with_file_name(format!("{FOLDER}.partial"));
    let _ = std::fs::remove_dir_all(&half);
    trs_assets::extract::copy_folder(old, &half, &mut |n| tell("Copying the files", n as f32 / whole as f32))?;
    std::fs::rename(&half, new).map_err(|e| io(new, e))
}

/// Characters, worlds and settings into a folder that was made anew elsewhere. The old ones stay.
pub fn bring_saves(old: &Path, new: &Path) -> Result<(), String> {
    let (from, to) = (old.join("Saves"), new.join("Saves"));
    let used = |p: &Path| ["Players", "Worlds"].iter().any(|f| std::fs::read_dir(p.join(f)).is_ok_and(|mut d| d.next().is_some()));
    if old == new || used(&to) || !from.is_dir() {
        return Ok(());
    }
    trs_assets::extract::copy_folder(&from, &to, &mut |_| {}).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("trs-place-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A folder that `ready` takes for complete, with a character in it.
    fn complete(d: &Path) {
        for f in ["Content/Images", "lang/en-US", "Saves/Players", "Saves/Worlds"] {
            std::fs::create_dir_all(d.join(f)).unwrap();
        }
        for f in ["lang/en-US/netids.tsv", "menu.wld", "Saves/Players/me.plr"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        std::fs::write(d.join("setup.txt"), "terraria-rs setup 1\n").unwrap();
    }

    #[test]
    fn beside_the_program_first_then_the_chosen_one() {
        let d = folder("find");
        let p = Places { program: d.join("app"), user: Some(d.join("user")) };
        std::fs::create_dir_all(&p.program).unwrap();
        assert_eq!(p.find(), Place { data: p.beside(), old: None });
        complete(&d.join("user"));
        assert_eq!(p.find(), Place { data: p.beside(), old: Some(d.join("user")) });
        // Left where it is: not asked again.
        p.remember(&d.join("user")).unwrap();
        assert_eq!(p.find(), Place { data: d.join("user"), old: None });
        p.remember(&d.join("else where")).unwrap();
        assert_eq!(p.find(), Place { data: d.join("else where"), old: None });
        complete(&p.beside());
        p.remember(&p.beside()).unwrap();
        assert!(!p.program.join(NOTE).exists());
        assert_eq!(p.find(), Place { data: p.beside(), old: None });
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn moving_keeps_the_characters_and_writes_over_nothing() {
        let d = folder("bring");
        let (old, new) = (d.join("old"), d.join("new").join(FOLDER));
        complete(&old);
        bring(&old, &new, &mut |_, _| {}).unwrap();
        assert!(ready(&new) && new.join("Saves/Players/me.plr").is_file() && !old.exists());
        complete(&old);
        assert!(bring(&old, &new, &mut |_, _| {}).unwrap_err().contains("already other files"));
        assert!(ready(&old));
        let third = d.join("third");
        std::fs::create_dir_all(third.join("Saves/Players")).unwrap();
        bring_saves(&old, &third).unwrap();
        assert!(third.join("Saves/Players/me.plr").is_file() && old.join("Saves/Players/me.plr").is_file());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_picked_folder_gets_a_folder_of_its_own() {
        assert_eq!(within(Path::new("/games")), Path::new("/games").join(FOLDER));
        assert_eq!(within(&Path::new("/games").join(FOLDER)), Path::new("/games").join(FOLDER));
        assert!(check(Path::new("/a\"b")).is_err());
    }
}
