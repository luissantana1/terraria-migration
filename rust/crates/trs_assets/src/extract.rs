//! The one-time copy of the install's `Content/` into the port's own folder ([`crate::root::owned_content_dir`]), so
//! the game runs with no Steam install afterwards (user, 2026-12-10). The files are copied as they are (XNB, XACT
//! banks, everything under `Content/`); nothing is decoded here and nothing leaves the user's machine.

use std::path::{Path, PathBuf};

/// What one extract copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractReport {
    pub files: u64,
    pub bytes: u64,
    pub dest: PathBuf,
}

/// Name of the note written next to the copied folders: where they came from and how many files.
pub const MANIFEST: &str = "EXTRACTED.txt";

/// Copies `src` (a `Content` folder) to `dest` (the `Content` folder to create). The copy goes to `dest` + `.partial`
/// first and is renamed into place only once every file is copied and its size checked, so an interrupted run never
/// leaves a half folder that [`crate::AssetRoot::find`] would pick up. An existing `dest` is an error unless `force`;
/// with `force` it is replaced after the new copy is complete.
pub fn extract(src: &Path, dest: &Path, force: bool) -> Result<ExtractReport, String> {
    extract_watched(src, dest, force, &mut |_| {})
}

/// [`extract`], telling `copied` how many bytes are there after each file.
pub fn extract_watched(src: &Path, dest: &Path, force: bool, copied: &mut dyn FnMut(u64)) -> Result<ExtractReport, String> {
    if !src.join("Images").is_dir() {
        return Err(format!("{} is not a Content folder (no Images/)", src.display()));
    }
    let src = src.canonicalize().map_err(|e| format!("{}: {e}", src.display()))?;
    if dest.exists() && !force {
        return Err(format!("{} already exists (run with --force to replace it)", dest.display()));
    }
    let (parent, name) = match (dest.parent(), dest.file_name()) {
        (Some(p), Some(n)) => (if p.as_os_str().is_empty() { Path::new(".") } else { p }, n),
        _ => return Err(format!("{} has no parent folder", dest.display())),
    };
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let d = parent.canonicalize().map_err(|e| format!("{}: {e}", parent.display()))?.join(name);
    if d.starts_with(&src) || src.starts_with(&d) {
        return Err(format!("source {} and destination {} overlap", src.display(), d.display()));
    }
    let partial = with_suffix(dest, ".partial");
    if partial.exists() {
        std::fs::remove_dir_all(&partial).map_err(|e| format!("{}: {e}", partial.display()))?;
    }
    let (mut files, mut bytes) = (0u64, 0u64);
    copy_tree(&src, &partial, &mut files, &mut bytes, copied)?;
    let note = format!("source: {}\nfiles: {files}\nbytes: {bytes}\n", src.display());
    std::fs::write(partial.join(MANIFEST), note).map_err(|e| format!("{}: {e}", partial.display()))?;

    if dest.exists() {
        let old = with_suffix(dest, ".old");
        if old.exists() {
            std::fs::remove_dir_all(&old).map_err(|e| format!("{}: {e}", old.display()))?;
        }
        std::fs::rename(dest, &old).map_err(|e| format!("{}: {e}", dest.display()))?;
        std::fs::rename(&partial, dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        std::fs::remove_dir_all(&old).map_err(|e| format!("{}: {e}", old.display()))?;
    } else {
        std::fs::rename(&partial, dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    }
    Ok(ExtractReport { files, bytes, dest: dest.to_path_buf() })
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// The bytes of all files under `dir`.
pub fn tree_size(dir: &Path) -> u64 {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    entries.filter_map(|e| std::fs::metadata(e.path()).ok().map(|m| if m.is_dir() { tree_size(&e.path()) } else { m.len() })).sum()
}

/// Copies a folder with everything in it, telling `copied` how many bytes are there after each file. Files of the same name are replaced.
pub fn copy_folder(src: &Path, dst: &Path, copied: &mut dyn FnMut(u64)) -> Result<u64, String> {
    let (mut files, mut bytes) = (0, 0);
    copy_tree(src, dst, &mut files, &mut bytes, copied)?;
    Ok(files)
}

fn copy_tree(src: &Path, dst: &Path, files: &mut u64, bytes: &mut u64, copied: &mut dyn FnMut(u64)) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    let mut entries: Vec<_> = std::fs::read_dir(src)
        .map_err(|e| format!("{}: {e}", src.display()))?
        .collect::<Result<_, _>>()
        .map_err(|e| format!("{}: {e}", src.display()))?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let from = e.path();
        let to = dst.join(e.file_name());
        let meta = std::fs::metadata(&from).map_err(|e| format!("{}: {e}", from.display()))?;
        if meta.is_dir() {
            copy_tree(&from, &to, files, bytes, copied)?;
        } else if meta.is_file() {
            // Not `fs::copy`: on Windows its count comes from a callback, which Wine does not call.
            let n = std::fs::File::open(&from).and_then(|mut r| std::io::copy(&mut r, &mut std::fs::File::create(&to)?)).map_err(|e| format!("{}: {e}", from.display()))?;
            if n != meta.len() {
                return Err(format!("{}: copied {n} of {} bytes", from.display(), meta.len()));
            }
            *files += 1;
            *bytes += n;
            copied(*bytes);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AssetRoot;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("trs-extract-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn copies_whole_tree_and_refuses_to_overwrite() {
        let base = temp("tree");
        let src = base.join("install/Content");
        std::fs::create_dir_all(src.join("Images/Sub")).unwrap();
        std::fs::create_dir_all(src.join("Sounds")).unwrap();
        std::fs::write(src.join("Images/Tiles_1.xnb"), b"tile").unwrap();
        std::fs::write(src.join("Images/Sub/MixedCase.xnb"), b"y").unwrap();
        std::fs::write(src.join("Sounds/Wave Bank.xwb"), b"wave").unwrap();
        let dest = base.join("data/terraria-rs/Content");
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();

        let r = extract(&src, &dest, false).unwrap();
        assert_eq!((r.files, r.bytes), (3, 9));
        assert!(!with_suffix(&dest, ".partial").exists());
        let root = AssetRoot::new(&dest).unwrap();
        assert_eq!(root.read("images/sub/mixedcase").unwrap(), b"y");
        assert_eq!(std::fs::read(dest.join("Sounds/Wave Bank.xwb")).unwrap(), b"wave");
        assert!(std::fs::read_to_string(dest.join(MANIFEST)).unwrap().contains("files: 3"));

        // A second run without --force leaves the copy alone; with it, the copy is replaced.
        assert!(extract(&src, &dest, false).is_err());
        std::fs::write(src.join("Images/Tiles_1.xnb"), b"new").unwrap();
        extract(&src, &dest, true).unwrap();
        assert_eq!(std::fs::read(dest.join("Images/Tiles_1.xnb")).unwrap(), b"new");
        assert!(!with_suffix(&dest, ".old").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_non_content_and_overlap() {
        let base = temp("bad");
        std::fs::create_dir_all(base.join("Content/Images")).unwrap();
        assert!(extract(&base.join("nothing"), &base.join("out"), false).is_err());
        assert!(extract(&base.join("Content"), &base.join("Content/Images/x"), true).is_err());
        assert!(!base.join("Content/Images/x.partial").exists());
        assert!(extract(&base.join("Content"), &base.join("Content"), true).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
