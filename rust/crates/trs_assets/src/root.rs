//! Finding the install's `Content/` folder and resolving asset keys.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

use crate::AssetError;

/// What a mod shows in a key's place: a file of its own, or another key.
#[derive(Clone, Debug, PartialEq)]
pub enum Instead {
    File(PathBuf),
    Key(String),
}

static INSTEAD: RwLock<Option<HashMap<String, Instead>>> = RwLock::new(None);

/// The pictures of mods, by the key the game asks for. Replaces the ones before.
pub fn set_instead(all: HashMap<String, Instead>) {
    *INSTEAD.write().unwrap_or_else(|e| e.into_inner()) = Some(all).filter(|a| !a.is_empty());
}

/// `Content/` of the user's install. Keys are content paths without the extension, `/`-separated:
/// `Images/Tiles_1`, `Fonts/Mouse_Text`.
pub struct AssetRoot {
    content: PathBuf,
    /// Per folder: lower-case file name → real file name. Filled on the first case-insensitive miss.
    folders: Mutex<HashMap<PathBuf, HashMap<String, String>>>,
}

impl AssetRoot {
    /// Uses `content` (the `Content` folder itself, or the install folder holding it).
    pub fn new(path: &Path) -> Result<Self, AssetError> {
        for c in [path.join("Content"), path.to_path_buf()] {
            if c.join("Images").is_dir() {
                return Ok(Self { content: c, folders: Mutex::new(HashMap::new()) });
            }
        }
        Err(AssetError::NoInstall(vec![path.display().to_string()]))
    }

    /// `TRS_CONTENT` (an install or `Content` folder) when set, then the port's own copy ([`owned_content_dir`], made
    /// once by `trs-extract-assets`), then the usual Steam locations. The error lists every path tried, for the
    /// missing-install message.
    pub fn find() -> Result<Self, AssetError> {
        let mut v = env_candidate();
        if let Some(d) = owned_content_dir() {
            v.push(d);
        }
        v.extend(install_candidates());
        Self::first_of(v)
    }

    /// The game's own install only (`TRS_CONTENT`, then the Steam locations), never the port's copy: the source of
    /// `trs-extract-assets`.
    pub fn find_install() -> Result<Self, AssetError> {
        let mut v = env_candidate();
        v.extend(install_candidates());
        Self::first_of(v)
    }

    fn first_of(paths: Vec<PathBuf>) -> Result<Self, AssetError> {
        let mut tried = Vec::new();
        for p in paths {
            match Self::new(&p) {
                Ok(r) => return Ok(r),
                Err(_) => tried.push(p.display().to_string()),
            }
        }
        Err(AssetError::NoInstall(tried))
    }

    pub fn content_dir(&self) -> &Path {
        &self.content
    }

    /// The file for `key` (`.xnb` added). Exact case first; then a case-insensitive match per path component, as the
    /// game's own code names files in mixed case and Linux file systems are case-sensitive.
    pub fn resolve(&self, key: &str) -> Result<PathBuf, AssetError> {
        let instead = INSTEAD.read().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|a| a.get(key).cloned());
        let key = match &instead {
            Some(Instead::File(f)) => return Ok(f.clone()),
            Some(Instead::Key(k)) => k.as_str(),
            None => key,
        };
        let parts: Vec<&str> = key.split(['/', '\\']).collect();
        if key.is_empty() || parts.iter().any(|p| p.is_empty() || *p == "." || *p == "..") || key.contains(':') {
            return Err(AssetError::BadKey(key.to_string()));
        }
        let exact = self.content.join(format!("{}.xnb", parts.join("/")));
        if exact.is_file() {
            return Ok(exact);
        }
        let mut dir = self.content.clone();
        for (i, part) in parts.iter().enumerate() {
            let last = i == parts.len() - 1;
            let name = if last { format!("{part}.xnb") } else { part.to_string() };
            let direct = dir.join(&name);
            if direct.exists() {
                dir = direct;
                continue;
            }
            let real = self.lookup(&dir, &name).ok_or_else(|| AssetError::NotFound(key.to_string()))?;
            dir = dir.join(real);
        }
        if dir.is_file() {
            Ok(dir)
        } else {
            Err(AssetError::NotFound(key.to_string()))
        }
    }

    pub fn read(&self, key: &str) -> Result<Vec<u8>, AssetError> {
        let path = self.resolve(key)?;
        std::fs::read(&path).map_err(|e| AssetError::Io(format!("{}: {e}", path.display())))
    }

    fn lookup(&self, dir: &Path, name: &str) -> Option<String> {
        let mut folders = self.folders.lock().unwrap_or_else(|e| e.into_inner());
        let map = folders.entry(dir.to_path_buf()).or_insert_with(|| {
            let mut m = HashMap::new();
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    if let Some(n) = e.file_name().to_str() {
                        m.insert(n.to_lowercase(), n.to_string());
                    }
                }
            }
            m
        });
        map.get(&name.to_lowercase()).cloned()
    }
}

/// The port's own copy of `Content/`, so the game runs with no Steam install: `$TRS_DATA/Content` when `TRS_DATA` is
/// set, otherwise `terraria-rs/Content` under the platform's data folder (`$XDG_DATA_HOME` or `~/.local/share` on
/// Linux, `~/Library/Application Support` on macOS, `%APPDATA%` on Windows). `None` when no home folder is known.
pub fn owned_content_dir() -> Option<PathBuf> {
    data_dir().map(|d| d.join("Content"))
}

/// The port's data folder (`$TRS_DATA`, else `terraria-rs` under the platform's data folder): `Content/` (the owned copy)
/// and `lang/en-US` (the localisation tables, `tools/gen-lang-data.sh`) live under it.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("TRS_DATA").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)?
    } else if cfg!(target_os = "macos") {
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support")
    } else {
        match std::env::var_os("XDG_DATA_HOME").filter(|p| !p.is_empty()) {
            Some(x) => PathBuf::from(x),
            None => PathBuf::from(std::env::var_os("HOME")?).join(".local/share"),
        }
    };
    Some(base.join("terraria-rs"))
}

/// The `steamapps` folders of this computer's Steam, those on other drives too.
pub fn steam_libraries() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = install_candidates().iter().filter_map(|p| p.ancestors().find(|a| a.file_name().is_some_and(|n| n == "steamapps")).map(Path::to_path_buf)).collect();
    for apps in v.clone() {
        let list = std::fs::read_to_string(apps.join("libraryfolders.vdf")).unwrap_or_default();
        v.extend(library_folders(&list).into_iter().map(|l| l.join("steamapps")));
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| p.canonicalize().is_ok_and(|p| seen.insert(p)));
    v
}

/// The Terraria folders of this computer's Steam: the usual places, then the libraries on other drives that Steam's own list names.
pub fn steam_installs() -> Vec<PathBuf> {
    let mut v = install_candidates();
    for usual in v.clone() {
        // <Steam>/steamapps/common/Terraria
        let Some(apps) = usual.ancestors().find(|a| a.file_name().is_some_and(|n| n == "steamapps")) else { continue };
        let list = std::fs::read_to_string(apps.join("libraryfolders.vdf")).unwrap_or_default();
        v.extend(library_folders(&list).into_iter().map(|l| l.join("steamapps/common/Terraria")));
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| p.join("Content/Images").is_dir() && p.canonicalize().is_ok_and(|p| seen.insert(p)));
    v
}

/// The `"path"` lines of Steam's `libraryfolders.vdf`.
fn library_folders(list: &str) -> Vec<PathBuf> {
    list.lines().filter_map(|l| l.trim().strip_prefix("\"path\"")?.trim().strip_prefix('"')?.strip_suffix('"').map(|p| PathBuf::from(p.replace("\\\\", "\\")))).collect()
}

fn env_candidate() -> Vec<PathBuf> {
    match std::env::var("TRS_CONTENT") {
        Ok(p) if !p.is_empty() => vec![PathBuf::from(p)],
        _ => Vec::new(),
    }
}

/// Where Steam says it is installed (`HKEY_CURRENT_USER\Software\Valve\Steam`, `SteamPath`).
#[cfg(windows)]
fn steam_folder() -> Option<PathBuf> {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: isize, path: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u16, bytes: *mut u32) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (path, name) = (wide(r"Software\Valve\Steam"), wide("SteamPath"));
    let mut text = [0u16; 1024];
    let mut bytes = std::mem::size_of_val(&text) as u32;
    // SAFETY: the names end with a zero, `bytes` is the size of `text`. -0x7FFFFFFF: HKEY_CURRENT_USER; 2: only a text.
    let end = unsafe { RegGetValueW(-0x7FFF_FFFF, path.as_ptr(), name.as_ptr(), 2, std::ptr::null_mut(), text.as_mut_ptr(), &mut bytes) };
    let text = String::from_utf16_lossy(&text[..text.iter().position(|c| *c == 0).unwrap_or(0)]);
    // `components` turns Steam's `c:/program files` into the usual spelling.
    (end == 0 && !text.is_empty()).then(|| Path::new(&text).components().collect())
}
#[cfg(not(windows))]
fn steam_folder() -> Option<PathBuf> {
    None
}

fn install_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "windows") {
        v.extend(steam_folder().map(|s| s.join(r"steamapps\common\Terraria")));
        v.push(PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\Terraria"));
    } else if cfg!(target_os = "macos") {
        v.push(home.join("Library/Application Support/Steam/steamapps/common/Terraria/Terraria.app/Contents/Resources"));
    } else {
        v.push(home.join(".local/share/Steam/steamapps/common/Terraria"));
        v.push(home.join(".steam/steam/steamapps/common/Terraria"));
        v.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/common/Terraria"));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_install() -> PathBuf {
        let d = std::env::temp_dir().join(format!("trs-assets-root-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Content/Images/Sub")).unwrap();
        std::fs::write(d.join("Content/Images/Tiles_1.xnb"), b"x").unwrap();
        std::fs::write(d.join("Content/Images/Sub/MixedCase.xnb"), b"y").unwrap();
        d
    }

    #[test]
    fn exact_then_case_insensitive() {
        let d = temp_install();
        let root = AssetRoot::new(&d).unwrap();
        assert!(root.resolve("Images/Tiles_1").unwrap().ends_with("Images/Tiles_1.xnb"));
        assert!(root.resolve("images/tiles_1").unwrap().ends_with("Images/Tiles_1.xnb"));
        assert_eq!(root.read("IMAGES/sub/mixedcase").unwrap(), b"y");
        assert!(matches!(root.resolve("Images/Missing"), Err(AssetError::NotFound(_))));
        // The Content folder itself works too.
        assert!(AssetRoot::new(&d.join("Content")).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rejects_escapes() {
        let d = temp_install();
        let root = AssetRoot::new(&d).unwrap();
        for k in ["../Content/Images/Tiles_1", "Images/../Images/Tiles_1", "", "Images//Tiles_1", "/etc/passwd", "C:/x"] {
            assert!(matches!(root.resolve(k), Err(AssetError::BadKey(_))), "{k}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn steams_list_names_its_libraries() {
        let list = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"/home/a b/Steam\"\n\t\t\"label\"\t\t\"\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Games\"\n\t}\n}";
        assert_eq!(library_folders(list), [PathBuf::from("/home/a b/Steam"), PathBuf::from("D:\\Games")]);
    }

    #[test]
    fn missing_install_lists_paths() {
        match AssetRoot::new(Path::new("/nonexistent/terraria")) {
            Err(AssetError::NoInstall(p)) => assert_eq!(p, ["/nonexistent/terraria"]),
            _ => panic!(),
        }
    }
}
