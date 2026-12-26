//! The write guard of the native side (plan 72, "10a.12 close-out status", 2a). Every file the client creates, replaces, copies,
//! renames or deletes goes through [`write`], [`create_dir_all`], [`copy`], [`rename`], [`remove_file`] or [`remove_dir_all`] (or
//! calls [`check_write`] first). A path under the real saves or under the sandbox originals is refused, with a logged error and
//! `io::ErrorKind::PermissionDenied`, before anything is touched, unless `TRS_ALLOW_REAL_SAVES=1` is set. Reads are not guarded.
//!
//! The forbidden places:
//! - `<home>/.local/share/Terraria` (vanilla's save folder on Linux) and `$XDG_DATA_HOME/Terraria`, where `<home>` is `$HOME` and
//!   the home of the process's user in `/etc/passwd` (so a changed `$HOME` does not hide the real folder);
//! - `<home>/.cache/ref-sandbox-1` (the sandbox originals);
//! - any path with the components `.local/share/Terraria` in a row, or a component `ref-sandbox-1`, wherever it is.
//! - Windows: `Documents\My Games\Terraria` of the user (vanilla's folder there), and any path with `My Games\Terraria` in a row,
//!   in any case of letters, so also when Documents was moved to another drive or to OneDrive.
//!
//! The path is made absolute, `.` and `..` are folded, and symbolic links are resolved through the longest part that exists, so
//! a link into a forbidden folder is caught too. The host has the same rule in `csharp/common/PortDiag/SaveGuard.cs`.

use std::io;
use std::path::{Component, Path, PathBuf};

/// The opt-in: `1` allows writing under the real saves and the sandbox originals.
pub const ENV_ALLOW: &str = "TRS_ALLOW_REAL_SAVES";

/// What the guard knows about the machine: the places it protects. [`Roots::from_env`] reads them from the process.
#[derive(Clone, Debug, Default)]
pub struct Roots {
    pub dirs: Vec<PathBuf>,
}

impl Roots {
    /// The roots for the given homes and data home (a testable form of [`Roots::from_env`]).
    pub fn new(homes: &[PathBuf], xdg_data_home: Option<&Path>) -> Roots {
        let mut dirs = Vec::new();
        for h in homes {
            dirs.push(h.join(".local/share/Terraria"));
            dirs.push(h.join(".cache/ref-sandbox-1"));
        }
        if let Some(x) = xdg_data_home.filter(|x| !x.as_os_str().is_empty()) {
            dirs.push(x.join("Terraria"));
        }
        Roots { dirs }
    }

    /// `$HOME`, the passwd home of the user, and `$XDG_DATA_HOME`.
    pub fn from_env() -> Roots {
        let mut homes: Vec<PathBuf> = Vec::new();
        if let Some(h) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            homes.push(PathBuf::from(h));
        }
        if let Some(h) = passwd_home() {
            if !homes.contains(&h) {
                homes.push(h);
            }
        }
        let mut roots = Roots::new(&homes, std::env::var_os("XDG_DATA_HOME").as_deref().map(Path::new));
        if let Some(h) = std::env::var_os("USERPROFILE").filter(|h| cfg!(windows) && !h.is_empty()) {
            roots.dirs.push(Path::new(&h).join(r"Documents\My Games\Terraria"));
        }
        roots
    }
}

/// The home directory of the process's user from `/etc/passwd` (Linux), `None` when it cannot be read.
fn passwd_home() -> Option<PathBuf> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let uid = status.lines().find_map(|l| l.strip_prefix("Uid:"))?.split_whitespace().next()?.to_string();
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    passwd.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() >= 6 && f[2] == uid && !f[5].is_empty()).then(|| PathBuf::from(f[5]))
    })
}

/// The path with `.` and `..` folded (no file system access), made absolute against the current directory.
fn lexical(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(path) };
    let mut out = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The path with symbolic links resolved through its longest existing ancestor; the missing tail is appended as it is.
fn resolved(path: &Path) -> PathBuf {
    let lex = lexical(path);
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = lex.as_path();
    loop {
        if let Ok(real) = std::fs::canonicalize(cur) {
            let mut out = real;
            for t in tail.iter().rev() {
                out.push(t);
            }
            return out;
        }
        match (cur.file_name(), cur.parent()) {
            (Some(name), Some(parent)) => {
                tail.push(name.to_os_string());
                cur = parent;
            }
            _ => return lex,
        }
    }
}

fn has_forbidden_components(path: &Path) -> bool {
    let names: Vec<String> = path.components().filter_map(|c| if let Component::Normal(n) = c { Some(n.to_string_lossy().into_owned()) } else { None }).collect();
    if names.iter().any(|n| n == "ref-sandbox-1") {
        return true;
    }
    if names.windows(2).any(|w| w[0].eq_ignore_ascii_case("My Games") && w[1].eq_ignore_ascii_case("Terraria")) {
        return true;
    }
    names.windows(3).any(|w| w[0] == ".local" && w[1] == "share" && w[2] == "Terraria")
}

/// Why `path` is forbidden under `roots`, or `None` when it may be written.
pub fn forbidden_reason(path: &Path, roots: &Roots) -> Option<String> {
    let lex = lexical(path);
    let real = resolved(path);
    for candidate in [&lex, &real] {
        if has_forbidden_components(candidate) {
            return Some("it is inside the real saves or the sandbox originals".to_string());
        }
    }
    for root in &roots.dirs {
        let root_lex = lexical(root);
        let root_real = resolved(root);
        for candidate in [&lex, &real] {
            if candidate.starts_with(&root_lex) || candidate.starts_with(&root_real) {
                return Some(format!("it is inside {}", root.display()));
            }
        }
    }
    None
}

/// The check with every input explicit: `Ok` when `allow` is set or the path is not forbidden. The message names the path.
pub fn check_write_with(path: &Path, roots: &Roots, allow: bool) -> Result<(), String> {
    if allow {
        return Ok(());
    }
    match forbidden_reason(path, roots) {
        None => Ok(()),
        Some(why) => Err(format!("refusing to write {}: {why}; use a scratch copy (set {ENV_ALLOW}=1 only for the real saves on purpose)", path.display())),
    }
}

/// True when `TRS_ALLOW_REAL_SAVES=1`.
pub fn allowed() -> bool {
    std::env::var(ENV_ALLOW).map_or(false, |v| v == "1")
}

/// The check for the running process; a refusal is logged to stderr (`[saveguard]`) and returned.
pub fn check_write(path: &Path) -> Result<(), String> {
    check_write_with(path, &Roots::from_env(), allowed()).map_err(|e| {
        eprintln!("[saveguard] {e}");
        e
    })
}

fn gate(path: &Path) -> io::Result<()> {
    check_write(path).map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))
}

/// `std::fs::write`, refused before it opens the file when `path` is forbidden.
pub fn write(path: &Path, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    gate(path)?;
    std::fs::write(path, bytes)
}

/// `std::fs::create_dir_all`, guarded.
pub fn create_dir_all(path: &Path) -> io::Result<()> {
    gate(path)?;
    std::fs::create_dir_all(path)
}

/// `std::fs::copy`, guarded on the destination.
pub fn copy(from: &Path, to: &Path) -> io::Result<u64> {
    gate(to)?;
    std::fs::copy(from, to)
}

/// `std::fs::rename`, guarded on both paths (the source is removed).
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    gate(from)?;
    gate(to)?;
    std::fs::rename(from, to)
}

/// `std::fs::remove_file`, guarded.
pub fn remove_file(path: &Path) -> io::Result<()> {
    gate(path)?;
    std::fs::remove_file(path)
}

/// `std::fs::remove_dir_all`, guarded.
pub fn remove_dir_all(path: &Path) -> io::Result<()> {
    gate(path)?;
    std::fs::remove_dir_all(path)
}

/// `File::create`, guarded.
pub fn create_file(path: &Path) -> io::Result<std::fs::File> {
    gate(path)?;
    std::fs::File::create(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_roots(home: &Path) -> Roots {
        Roots::new(&[home.to_path_buf()], Some(&home.join("xdg")))
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("trs-saveguard-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_real_saves_and_the_sandbox_originals_are_refused() {
        let home = scratch("refuse");
        let r = fake_roots(&home);
        for p in [
            home.join(".local/share/Terraria/config.json"),
            home.join(".local/share/Terraria/Players/a.plr"),
            home.join(".local/share/Terraria"),
            home.join(".cache/ref-sandbox-1/Worlds/x.wld"),
            home.join("xdg/Terraria/Worlds/x.wld"),
            home.join(".local/share/Terraria/../Terraria/config.json"),
        ] {
            assert!(check_write_with(&p, &r, false).is_err(), "{}", p.display());
        }
    }

    #[test]
    fn scratch_paths_and_look_alikes_are_allowed() {
        let home = scratch("allow");
        let r = fake_roots(&home);
        for p in [
            home.join("scratch-repro/slot/config.json"),
            home.join(".cache/ref-sandbox-slots/preview/config.json"),
            home.join(".local/share/terraria-rs/Content/x"),
            home.join(".local/share/Terraria2/config.json"),
            home.join(".local/share/Terraria/../terraria-rs/config.json"),
        ] {
            assert!(check_write_with(&p, &r, false).is_ok(), "{}", p.display());
        }
    }

    #[test]
    fn the_opt_in_allows_the_real_paths() {
        let home = scratch("optin");
        let r = fake_roots(&home);
        assert!(check_write_with(&home.join(".local/share/Terraria/config.json"), &r, true).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_into_a_forbidden_folder_is_caught() {
        let home = scratch("link");
        let real = home.join(".local/share/Terraria");
        std::fs::create_dir_all(&real).unwrap();
        let link = home.join("innocent");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let r = fake_roots(&home);
        assert!(check_write_with(&link.join("config.json"), &r, false).is_err());
        assert!(check_write_with(&link.join("new/dir/config.json"), &r, false).is_err());
        let fine = home.join("fine");
        std::fs::create_dir_all(&fine).unwrap();
        assert!(check_write_with(&fine.join("config.json"), &r, false).is_ok());
    }

    #[test]
    fn a_component_match_catches_a_folder_outside_the_known_homes() {
        let r = Roots::default();
        assert!(check_write_with(Path::new("/elsewhere/.local/share/Terraria/config.json"), &r, false).is_err());
        assert!(check_write_with(Path::new("/elsewhere/ref-sandbox-1/Players/a.plr"), &r, false).is_err());
        assert!(check_write_with(Path::new("/d/OneDrive/Documents/my games/Terraria/Players/a.plr"), &r, false).is_err());
        assert!(check_write_with(Path::new("/d/Documents/My Games/Terraria port/a.plr"), &r, false).is_ok());
        assert!(check_write_with(Path::new("/elsewhere/ref-sandbox-slots/x/a.plr"), &r, false).is_ok());
    }

    #[test]
    fn a_refused_write_creates_nothing() {
        // The process environment is the real one here: the real folder is protected whatever HOME says.
        let forbidden = Roots::from_env();
        if let Some(root) = forbidden.dirs.first().cloned() {
            let probe = root.join("trs-saveguard-never-written.txt");
            if !allowed() {
                assert!(write(&probe, b"x").is_err());
                assert!(!probe.exists());
                assert!(create_dir_all(&root.join("trs-saveguard-never-dir")).is_err());
                assert!(!root.join("trs-saveguard-never-dir").exists());
            }
        }
        let d = scratch("ok");
        assert!(write(&d.join("a.txt"), b"x").is_ok());
        assert!(copy(&d.join("a.txt"), &d.join("b.txt")).is_ok());
        assert!(rename(&d.join("b.txt"), &d.join("c.txt")).is_ok());
        assert!(remove_file(&d.join("c.txt")).is_ok());
    }
}
