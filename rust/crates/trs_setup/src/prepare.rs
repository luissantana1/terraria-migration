//! Makes the data folder from the player's own copy of Terraria: the content as it is, the English texts out of `Terraria.exe`, and the empty
//! world that the game has open behind its menu. Nothing of the game comes with the port. The copy of Terraria is only read.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use trs_assets::{dotnet, extract, root};
use trs_worldgen::create::{create, NewWorld};
use trs_worldgen::order::{order, Moment, SeedOptions, Wish};
use trs_worldgen::tile::TileData;

/// First line of [`NOTE`]: another number makes the setup run again.
const FORMAT: &str = "terraria-rs setup 1";
/// Written last: with it, the folder is complete.
const NOTE: &str = "setup.txt";
/// The versions whose files the port has been run with. The port itself plays like the first.
const TRIED: [&str; 2] = ["1.4.5.8", "1.4.6.2"];
/// Some files of every part of the content.
const NEEDED: [&str; 7] = ["Images/Item_1.xnb", "Images/Tiles_1.xnb", "Images/Misc", "Fonts/Mouse_Text.xnb", "Sounds", "Wave Bank.xwb", "Sound Bank.xsb"];
const TEXTS: &str = "Terraria.Localization.Content.en-US.";

/// A usable copy of Terraria.
#[derive(Clone, Debug)]
pub struct Install {
    pub folder: PathBuf,
    pub version: String,
    pub bytes: u64,
}

impl Install {
    pub fn tried(&self) -> bool {
        TRIED.contains(&self.version.as_str())
    }
}

/// The version text in the program (`Main.versionNumber`, `v1.4.…`, two bytes a letter).
fn version(exe: &[u8]) -> Option<String> {
    let start: Vec<u8> = "v1.4.".bytes().flat_map(|b| [b, 0]).collect();
    exe.windows(start.len()).enumerate().filter(|(_, w)| *w == start).find_map(|(at, _)| {
        let text: String = exe[at + 2..].chunks_exact(2).map_while(|c| (c[1] == 0 && (c[0].is_ascii_digit() || c[0] == b'.')).then_some(c[0] as char)).take(16).collect();
        (text.split('.').count() == 4 && !text.ends_with('.')).then_some(text)
    })
}

/// Looks at a folder the player named: the game's folder, its `Content`, or a Mac's `Terraria.app`.
pub fn look(folder: &Path) -> Result<Install, String> {
    let mut places = vec![folder.to_path_buf(), folder.join("Contents/Resources"), folder.join("Terraria.app/Contents/Resources")];
    places.extend(folder.parent().filter(|_| folder.file_name().is_some_and(|n| n == "Content")).map(Path::to_path_buf));
    let Some(folder) = places.into_iter().find(|p| p.join("Content/Images").is_dir()) else {
        return Err("This is not a Terraria folder: it has no Content folder with images.".into());
    };
    let content = folder.join("Content");
    if let Some(gone) = NEEDED.iter().find(|n| !content.join(n).exists()) {
        return Err(format!("This copy of Terraria is not complete: Content/{gone} is missing."));
    }
    let exe = std::fs::read(folder.join("Terraria.exe")).map_err(|_| "Terraria.exe is missing in this folder. The game's texts are inside it.".to_string())?;
    let version = version(&exe).ok_or("This Terraria.exe is not a version this game can use. It needs Terraria 1.4.")?;
    texts(&exe)?;
    Ok(Install { bytes: extract::tree_size(&content), folder, version })
}

/// The copies in this computer's Steam that can be used.
pub fn steam() -> Result<Install, String> {
    let all = root::steam_installs();
    let mut why = "No Terraria was found in Steam. Install it there first, or choose a folder.".to_string();
    for p in &all {
        match look(p) {
            Ok(i) => return Ok(i),
            Err(e) => why = e,
        }
    }
    Err(why)
}

fn texts(exe: &[u8]) -> Result<Vec<(String, &[u8])>, String> {
    let all = dotnet::resources(exe).map_err(|e| format!("Terraria.exe cannot be read: {e}."))?;
    let english: Vec<_> = all.into_iter().filter(|(n, _)| n.starts_with(TEXTS) && n.ends_with(".json")).collect();
    // The name is about to be a file's.
    if english.is_empty() || english.iter().any(|(n, _)| n.contains(['/', '\\'])) {
        return Err("The English texts were not found in Terraria.exe.".into());
    }
    Ok(english)
}

/// Whether the folder is complete, so that the game can start.
pub fn ready(data: &Path) -> bool {
    let note = std::fs::read_to_string(data.join(NOTE)).unwrap_or_default();
    note.lines().next() == Some(FORMAT) && data.join("Content/Images").is_dir() && data.join("lang/en-US/netids.tsv").is_file() && menu_world(data).is_file()
}

pub fn menu_world(data: &Path) -> PathBuf {
    data.join("menu.wld")
}

pub fn write_menu_world(file: &Path) -> Result<(), String> {
    std::fs::write(file, empty_world()?).map_err(|e| format!("{}: {e}", file.display()))
}

pub fn saves(data: &Path) -> PathBuf {
    data.join("Saves")
}

/// What is being done, and how much of it.
pub type Tell<'a> = &'a mut dyn FnMut(&str, f32);

/// `ids`: the folder with the tables of names and numbers that come with the port.
pub fn prepare(from: &Install, data: &Path, ids: &Path, tell: Tell) -> Result<(), String> {
    let io = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    std::fs::create_dir_all(data).map_err(|e| io(data, e))?;
    let note = data.join(NOTE);
    // Until everything is there again.
    let _ = std::fs::remove_file(&note);

    let content = from.folder.join("Content");
    tell("Copying images, sounds and music", 0.0);
    extract::extract_watched(&content, &data.join("Content"), true, &mut |n| tell("Copying images, sounds and music", n as f32 / from.bytes.max(1) as f32))?;

    tell("Reading the texts", 0.0);
    let exe = from.folder.join("Terraria.exe");
    let exe = std::fs::read(&exe).map_err(|e| io(&exe, e))?;
    let (lang, new) = (data.join("lang/en-US"), data.join("lang/en-US.new"));
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(|e| io(&new, e))?;
    let write = |name: &str, bytes: &[u8]| std::fs::write(new.join(name), bytes).map_err(|e| io(&new.join(name), e));
    let mut names = String::new();
    for (name, text) in texts(&exe)? {
        write(&name, text)?;
        names += &format!("{name}\n");
    }
    write("resources.txt", names.as_bytes())?;
    for name in ["idfields.tsv", "netids.tsv"] {
        write(name, &std::fs::read(ids.join(name)).map_err(|e| io(&ids.join(name), e))?)?;
    }
    if lang.exists() {
        std::fs::remove_dir_all(&lang).map_err(|e| io(&lang, e))?;
    }
    std::fs::rename(&new, &lang).map_err(|e| io(&lang, e))?;

    tell("Making the world behind the menu", 0.0);
    write_menu_world(&menu_world(data))?;
    for folder in ["Players", "Worlds"] {
        let p = saves(data).join(folder);
        std::fs::create_dir_all(&p).map_err(|e| io(&p, e))?;
    }
    std::fs::write(&note, format!("{FORMAT}\nfrom: {}\nversion: {}\n", from.folder.display(), from.version)).map_err(|e| io(&note, e))?;
    tell("Done", 1.0);
    Ok(())
}

/// A small world of plain stone under an empty sky: the stand-in behind the menu needs ground, or it falls to the world's end.
fn empty_world() -> Result<Vec<u8>, String> {
    let wish = Wish { name: "Menu".into(), seed: "1".into(), secret_texts: vec![], size: 0, game_mode: 0, evil: 0 };
    let new: NewWorld = order(&wish, &SeedOptions::default(), &[], &Moment::now(), Default::default());
    create(&new, Arc::default(), |g, passes| {
        passes.passes.clear();
        let (spawn, bottom) = ((g.grid.width() / 2, 300), g.grid.height());
        g.main.spawn_tile_x.set(spawn.0);
        g.main.spawn_tile_y.set(spawn.1);
        g.main.world_surface.set(400.0);
        g.main.rock_layer.set(500.0);
        for x in 0..g.grid.width() {
            for y in spawn.1..bottom {
                let t = g.grid.make(x, y);
                // Stone; 32: there is a tile.
                t.set_data(TileData { type_: 1, header: 32, ..Default::default() });
            }
        }
    }).map_err(|e| format!("the world behind the menu: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_read_from_the_program() {
        let wide = |s: &str| s.bytes().flat_map(|b| [b, 0]).collect::<Vec<u8>>();
        let mut exe = vec![7; 33];
        exe.extend(wide("v1.4.x v1.4.5.8"));
        exe.extend([5, 1]);
        assert_eq!(version(&exe).as_deref(), Some("1.4.5.8"));
        assert_eq!(version(&wide("v1.3.5.3")), None);
    }

    #[test]
    fn folders_that_are_not_the_game_are_refused() {
        let d = std::env::temp_dir().join(format!("trs-setup-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Content/Images")).unwrap();
        assert!(look(&d.join("nothing")).unwrap_err().contains("not a Terraria folder"));
        assert!(look(&d).unwrap_err().contains("not complete"));
        assert!(look(&d.join("Content")).unwrap_err().contains("not complete"), "the Content folder itself is understood");
        assert!(!ready(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
