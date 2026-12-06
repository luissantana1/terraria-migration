//! Finding the install's `Content/` folder and resolving asset keys.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::AssetError;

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

    /// `TRS_CONTENT` (an install or `Content` folder) when set, otherwise the usual Steam locations. The error lists
    /// every path tried, for the missing-install message.
    pub fn find() -> Result<Self, AssetError> {
        let mut tried = Vec::new();
        for p in candidates() {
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

fn candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("TRS_CONTENT") {
        if !p.is_empty() {
            v.push(PathBuf::from(p));
        }
    }
    let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "windows") {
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
    fn missing_install_lists_paths() {
        match AssetRoot::new(Path::new("/nonexistent/terraria")) {
            Err(AssetError::NoInstall(p)) => assert_eq!(p, ["/nonexistent/terraria"]),
            _ => panic!(),
        }
    }
}
