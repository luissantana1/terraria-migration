//! The explored map's file (`<player's folder>/<world's unique id>.map`, `WorldMap.Load` and `Save`; the format is `trs_world::map_file`).
//! Vanilla loads it when a world opens and saves it together with the character: on the autosave and on Save and Quit.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use trs_world::map_file::{encode_map, load_map_file, map_file_path, MapFileIo, MapFileMetadata, MapLoadContext};
use trs_world::wld::WorldInfo;
use trs_world::World;

use crate::map_client::MapStore;

/// `WorldFileData.UseGuidAsMapName`: worlds made since this generator version name the file by the unique id, older ones by the world id.
const GUID_NAMES_SINCE: u64 = 777_389_080_577;

pub struct MapSave {
    /// Where the file is written, and where it is read from when that one does not exist yet.
    path: PathBuf,
    older: PathBuf,
    world_name: String,
    world_id: i32,
    meta: Arc<Mutex<MapFileMetadata>>,
    writing: Option<JoinHandle<()>>,
}

/// `Guid.ToString()` of the 16 bytes as .NET stores them.
fn guid_text(b: &[u8; 16]) -> String {
    let hex = |r: &[u8]| r.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let turned = |r: &[u8]| hex(&r.iter().rev().copied().collect::<Vec<_>>());
    format!("{}-{}-{}-{}-{}", turned(&b[..4]), turned(&b[4..6]), turned(&b[6..8]), hex(&b[8..10]), hex(&b[10..]))
}

impl MapSave {
    pub fn new(player: &Path, world: &WorldInfo) -> Option<Self> {
        let older = map_file_path(player, &world.world_id.to_string())?;
        let path = if world.generator_version >= GUID_NAMES_SINCE { map_file_path(player, &guid_text(&world.unique_id))? } else { older.clone() };
        Some(MapSave { path, older, world_name: world.name.clone(), world_id: world.world_id, meta: Arc::default(), writing: None })
    }

    /// `WorldMap.Load`, then the whole picture of the map. A file that cannot be read is kept as `.bad`, and the map starts empty.
    pub fn load(&mut self, store: &mut MapStore, world: &World) {
        let from = if self.path.is_file() { &self.path } else { &self.older };
        let ctx = MapLoadContext {
            world_id: self.world_id,
            max_tiles_x: world.width as i32,
            max_tiles_y: world.height as i32,
            world_surface: world.world_surface,
            rock_layer: world.rock_layer,
        };
        match load_map_file(&mut store.copy, &store.tables, from, &ctx) {
            Ok(None) => {}
            Ok(Some(h)) => {
                *self.meta.lock().unwrap() = h.metadata;
                store.redraw();
                eprintln!("[client] map loaded: {}", from.display());
            }
            Err(e) => {
                eprintln!("[client] the map {} cannot be read: {e:?}", from.display());
                let _ = trs_saveguard::write(&from.with_extension("map.bad"), &std::fs::read(from).unwrap_or_default());
                *store = MapStore::new(world.width, world.height);
            }
        }
    }

    /// `WorldMap.Save`, on a thread of its own as in vanilla.
    pub fn save(&mut self, store: &MapStore) {
        self.finish();
        let (copy, tables, meta) = (store.copy.clone(), store.tables.clone(), self.meta.clone());
        let (name, id, path) = (self.world_name.clone(), self.world_id, self.path.clone());
        self.writing = Some(std::thread::spawn(move || {
            let file = encode_map(&copy, &tables, &mut meta.lock().unwrap(), &name, id).map_err(|e| format!("{e:?}"));
            match file.and_then(|f| MapFileIo::write(&path, &f).map_err(|e| e.to_string())) {
                Ok(()) => eprintln!("[client] map saved: {}", path.display()),
                Err(e) => eprintln!("[client] the map was not saved to {}: {e}", path.display()),
            }
        }));
    }

    /// Waits for a save that still runs.
    pub fn finish(&mut self) {
        if let Some(t) = self.writing.take() {
            let _ = t.join();
        }
    }
}

impl Drop for MapSave {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_map_comes_back_with_its_picture() {
        let folder = std::env::temp_dir().join(format!("trs-map-save-{}", std::process::id()));
        let player = folder.join("a.plr");
        let mut id = [0u8; 16];
        id.iter_mut().enumerate().for_each(|(i, b)| *b = i as u8);
        let mut info = WorldInfo { name: "W".into(), world_id: 77, unique_id: id, generator_version: GUID_NAMES_SINCE, ..WorldInfo::default() };
        let mut world = World::new(400, 300);
        (world.world_surface, world.rock_layer) = (100.0, 150.0);
        let mut store = MapStore::new(400, 300);
        let ty = store.tables.tile_lookup[1];
        for x in 60..90 {
            store.copy.set_tile(x, 70, trs_world::map_colour::MapTile::create(ty, 255, 0));
        }
        store.redraw();
        // An older world names the file by its number; its next save goes to the unique id's name.
        info.generator_version = 0;
        let mut old = MapSave::new(&player, &info).unwrap();
        old.save(&store);
        old.finish();
        assert!(folder.join("a/77.map").is_file());
        info.generator_version = GUID_NAMES_SINCE;
        let mut m = MapSave::new(&player, &info).unwrap();
        let mut back = MapStore::new(400, 300);
        m.load(&mut back, &world);
        assert_eq!(back.copy.tile(75, 70).tile_type, ty);
        assert_eq!(back.renderer.texture.copy_piece(0, 0), store.renderer.texture.copy_piece(0, 0));
        assert_ne!(back.renderer.texture.copy_piece(0, 0), MapStore::new(400, 300).renderer.texture.copy_piece(0, 0));
        m.save(&back);
        m.finish();
        let file = folder.join("a/03020100-0504-0706-0809-0a0b0c0d0e0f.map");
        assert_eq!(trs_world::map_file::read_header(&std::fs::read(&file).unwrap()).unwrap().metadata.revision, 2);
        // A damaged file is put aside and the map starts empty.
        std::fs::write(&file, b"broken").unwrap();
        m.load(&mut back, &world);
        assert_eq!(back.copy, MapStore::new(400, 300).copy);
        assert!(file.with_extension("map.bad").is_file());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
