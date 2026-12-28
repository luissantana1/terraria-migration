//! The mods of tModLoader on this computer: where Steam and tModLoader keep them, and what each file says about itself. They are only read.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use trs_assets::root;

mod job;
pub use job::{newest, translated, translator, Job, Made, Translated, NO_TRANSLATOR};

/// tModLoader's number at Steam.
const APP: &str = "1281930";

#[derive(Clone, Debug, PartialEq)]
pub struct Tmod {
    pub file: PathBuf,
    /// Its own name, for the mod's folder; `title` is what the player reads.
    pub name: String,
    pub title: String,
    pub version: String,
    pub bytes: u64,
    /// Its description, in lines.
    pub about: String,
}

/// Steam's folder of subscribed mods, and tModLoader's own.
pub fn folders() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = root::steam_libraries().iter().map(|l| l.join("workshop/content").join(APP)).collect();
    #[cfg(windows)]
    v.extend(std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Documents/My Games/Terraria/tModLoader/Mods")));
    #[cfg(not(windows))]
    v.extend(std::env::var_os("XDG_DATA_HOME").filter(|p| !p.is_empty()).map(PathBuf::from).or(std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))).map(|d| d.join("Terraria/tModLoader/Mods")));
    v.retain(|p| p.is_dir());
    v
}

/// Where tModLoader itself is: the translator knows all of its names then.
pub fn loader() -> Option<PathBuf> {
    root::steam_libraries().into_iter().map(|l| l.join("common/tModLoader")).find(|p| p.join("tModLoader.dll").is_file())
}

/// The mods in these folders, by title; of one that is there for several versions of tModLoader the newest.
pub fn find(folders: &[PathBuf]) -> Vec<Tmod> {
    let mut files = vec![];
    folders.iter().for_each(|f| walk(f, 4, &mut files));
    let mut all: Vec<Tmod> = vec![];
    for m in files.iter().filter_map(|f| read(f).ok()) {
        match all.iter_mut().find(|a| a.name == m.name) {
            Some(a) if age(&m.file) > age(&a.file) => *a = m,
            Some(_) => {}
            None => all.push(m),
        }
    }
    all.sort_by_key(|m| (m.title.to_lowercase(), m.name.clone()));
    all
}

/// Steam keeps `ITEM/2025.10/NAME.tmod`.
fn age(file: &Path) -> Vec<u32> {
    let folder = file.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
    folder.split('.').map_while(|n| n.parse().ok()).collect()
}

fn walk(folder: &Path, deep: u32, to: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            if deep > 0 {
                walk(&p, deep - 1, to);
            }
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("tmod")) {
            to.push(p);
        }
    }
}

/// A text of .NET: its length in groups of seven bits, then UTF-8.
fn text(r: &mut impl Read) -> Result<String, String> {
    let (mut n, mut b) = (0usize, [0u8]);
    for shift in (0..).step_by(7) {
        r.read_exact(&mut b).map_err(|e| e.to_string())?;
        n |= ((b[0] & 127) as usize) << shift;
        if b[0] < 128 {
            break;
        }
        if shift > 14 {
            return Err("not a text".into());
        }
    }
    let mut t = vec![0; n];
    r.read_exact(&mut t).map_err(|e| e.to_string())?;
    String::from_utf8(t).map_err(|e| e.to_string())
}

fn number(r: &mut impl Read) -> Result<usize, String> {
    let mut b = [0; 4];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    usize::try_from(i32::from_le_bytes(b)).map_err(|e| e.to_string())
}

/// At most `n` letters.
pub fn short(text: &str, n: usize) -> String {
    if text.chars().count() <= n { text.into() } else { text.chars().take(n - 3).collect::<String>() + "..." }
}

pub fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1e6;
    if mb < 10.0 { format!("{mb:.1} MB") } else { format!("{mb:.0} MB") }
}

/// Reads only the head of the file and what the mod says about itself.
pub fn read(file: &Path) -> Result<Tmod, String> {
    let f = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let bytes = f.metadata().map_err(|e| e.to_string())?.len();
    let mut r = std::io::BufReader::new(f);
    let mut mark = [0; 4];
    r.read_exact(&mut mark).map_err(|e| e.to_string())?;
    if &mark != b"TMOD" {
        return Err("not a mod of tModLoader".into());
    }
    text(&mut r)?;
    // Check sum, signature, length.
    r.seek_relative(20 + 256 + 4).map_err(|e| e.to_string())?;
    let (name, version) = (text(&mut r)?, text(&mut r)?);
    let (mut at, mut info) = (0u64, None);
    for _ in 0..number(&mut r)? {
        let (n, full, packed) = (text(&mut r)?, number(&mut r)?, number(&mut r)?);
        if n == "Info" {
            info = Some((at, full, packed));
        }
        at += packed as u64;
    }
    let (mut title, mut about) = (name.clone(), String::new());
    if let Some((at, full, packed)) = info.filter(|i| i.2 < 1 << 20) {
        r.seek(SeekFrom::Current(at as i64)).map_err(|e| e.to_string())?;
        let mut b = vec![0; packed];
        r.read_exact(&mut b).map_err(|e| e.to_string())?;
        if full != packed {
            let mut all = vec![];
            flate2::read::DeflateDecoder::new(&b[..]).take(1 << 20).read_to_end(&mut all).map_err(|e| e.to_string())?;
            b = all;
        }
        let value = |key: &[u8]| {
            let i = b.windows(key.len()).position(|w| w == key)?;
            text(&mut &b[i + key.len()..]).map(|t| plain(&t)).ok().filter(|t| !t.is_empty())
        };
        title = value(b"\x0bdisplayName").unwrap_or(title);
        about = value(b"\x0bdescription").unwrap_or_default();
    }
    Ok(Tmod { file: file.into(), name, title, version, bytes, about })
}

/// Without the game's marks for colors and pictures: `[c/FF0000:Red]`, `[i:23]`.
fn plain(t: &str) -> String {
    let (mut out, mut rest) = (String::new(), t);
    while let Some(i) = rest.find('[') {
        let Some(j) = rest[i..].find(']').map(|j| i + j) else { break };
        out.push_str(&rest[..i]);
        let mark = &rest[i + 1..j];
        match mark.split_once(':') {
            Some((k, v)) if k.starts_with("c/") => out.push_str(v),
            Some((k, _)) if k == "i" || k.starts_with("i/") => {}
            _ => out.push_str(&rest[i..=j]),
        }
        rest = &rest[j + 1..];
    }
    (out + rest).trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_mod(name: &str, title: &str) -> Vec<u8> {
        let s = |t: &str| [&[t.len() as u8], t.as_bytes()].concat();
        let info = [s("displayName"), s(title), s("description"), s("Adds [c/00FF00:bows].\r\nMore."), s("")].concat();
        let n = |v: usize| (v as i32).to_le_bytes().to_vec();
        [b"TMOD".to_vec(), s("2025.1"), vec![0; 280], s(name), s("1.2"), n(2), s("a.dll"), n(3), n(3), s("Info"), n(info.len()), n(info.len()), vec![7; 3], info].concat()
    }

    #[test]
    fn the_newest_file_of_a_mod_is_listed_with_its_title() {
        let d = std::env::temp_dir().join(format!("trs-tmods-{}", std::process::id()));
        for (v, t) in [("2025.9", "Old"), ("2025.10", "[c/FF0000:New] mod [i:5]")] {
            std::fs::create_dir_all(d.join("11").join(v)).unwrap();
            std::fs::write(d.join("11").join(v).join("Foo.tmod"), a_mod("Foo", t)).unwrap();
        }
        std::fs::write(d.join("broken.tmod"), b"TMOD\xff\xff").unwrap();
        let all = find(std::slice::from_ref(&d));
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].title.as_str(), all[0].version.as_str(), all[0].name.as_str()), ("New mod", "1.2", "Foo"));
        assert_eq!(all[0].about, "Adds bows.\r\nMore.");
    }
}
