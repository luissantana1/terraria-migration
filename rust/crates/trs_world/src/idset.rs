//! A content table as a sparse set: a default value and the ids that differ, sorted, read by binary search
//! (PLATFORM_ARCHITECTURE.md §10 rule 1: nothing sized by a content count; the mod registry adds rows). The same shape
//! as `terraria_rs`'s `IdSet`, which this replaces once the simulation uses `trs_world`.

#[derive(Debug)]
pub struct IdSet {
    pub default: i32,
    pub entries: &'static [(u32, i32)],
}

impl IdSet {
    pub fn get(&self, id: u32) -> i32 {
        match self.entries.binary_search_by_key(&id, |e| e.0) {
            Ok(i) => self.entries[i].1,
            Err(_) => self.default,
        }
    }

    /// The value as a flag (bool sets hold 0 and 1).
    pub fn has(&self, id: u32) -> bool {
        self.get(id) != 0
    }
}

#[cfg(test)]
mod tests {
    use crate::tables::{self, main, tile_sets};

    /// The sweep: every value of every table against the dump it was generated from, when the dump is on this machine
    /// (`reports/world-tables/dump.txt`, kept out of the repository).
    #[test]
    fn tables_match_the_dump() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../reports/world-tables/dump.txt");
        let Ok(text) = std::fs::read_to_string(path) else {
            eprintln!("no dump at {path}; skipped");
            return;
        };
        let (mut tables_checked, mut values) = (0, 0);
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            let Some(set) = tables::by_name(parts[0]) else { continue };
            tables_checked += 1;
            for (id, v) in parts[3..].iter().enumerate() {
                assert_eq!(set.get(id as u32), v.parse::<i32>().unwrap(), "{}[{id}]", parts[0]);
                values += 1;
            }
        }
        assert_eq!(tables_checked, tables::NAMES.len());
        eprintln!("{tables_checked} tables, {values} values match the dump");
    }

    /// Facts from the source, independent of the dump.
    #[test]
    fn known_values() {
        assert!(main::TILE_SOLID.has(0) && main::TILE_SOLID.has(1), "dirt and stone are solid");
        assert!(!main::TILE_SOLID.has(3), "grass plants are not");
        assert!(main::TILE_FRAME_IMPORTANT.has(5) && !main::TILE_FRAME_IMPORTANT.has(1), "trees are frame-important");
        // TileID.Sets.SaveSlopes[i] = Main.tileSolid[i] || NonSolidSaveSlopes[i] (TileID.cs).
        for id in 0..tables::VANILLA_TILE_COUNT {
            assert_eq!(
                tile_sets::SAVE_SLOPES.has(id),
                main::TILE_SOLID.has(id) || tile_sets::NON_SOLID_SAVE_SLOPES.has(id),
                "SaveSlopes[{id}]"
            );
        }
        // Main.SetupTileMerge: (426 | 430..434) with (727..732), both ways.
        for k in 0..6u16 {
            let a = if k == 0 { 426 } else { 429 + k };
            assert!(tables::tile_merge(a, 727 + k) && tables::tile_merge(727 + k, a));
        }
        assert!(!tables::tile_merge(0, 1));
    }
}
