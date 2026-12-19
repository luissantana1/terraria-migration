//! The saved characters and worlds the title menu's select screens draw (plan 72, 10a.8b/c). The managed host reads the files
//! and sends the rows every tick as kind 0x8C (`csharp/common/PortDiag/MenuListFeed.cs`, a down-frame before the snapshot, no
//! bump). This module decodes the frame and turns the rows into the screens' inputs ([`PlayerIn`], [`WorldIn`]).
//!
//! Frame layout (the payload, kind first; little-endian; a string is a u16 byte length then UTF-8): kind u8 0x8C; u16 player
//! count; per player: path, name, file name, favourite u8, LastPlayed ticks i64, difficulty u8, play time seconds i64, life max
//! i32, mana max i32, load status u8. Then u16 world count; per world: path, name, display name, file name, favourite u8,
//! LastPlayed ticks i64, game mode i32, flags u8 (bit 0 hard mode, 1 corruption, 2 moonlord, 3 valid seed, 4 zenith, 5 drunk,
//! 6 for the worthy, 7 not the bees), flags2 u8 (bit 0 anniversary, 1 don't starve, 2 remix, 3 no traps, 4 skyblock), the raw
//! seed text (not used by the screens), the full seed text, the cropped full seed text, the size name, the created text,
//! load status i32.
//!
//! Not sent yet (named, owed): the player's preview body (`BodyIn` is zero here, so the character list draws no body until the
//! preview is fed, 8b-preview); the world's `played_by_active_player` (the map file check, false here); a failed load's name
//! (the status number is kept as text).

use trs_ui::character_list_item::{LoadStatus, PlayerIn};
use trs_ui::character_preview::BodyIn;
use trs_ui::world_list_item::{WorldIn, WorldSeeds};

/// The menu lists' kind byte (`MenuListFeed.MenuListKind`).
pub const MENU_LISTS_KIND: u8 = 0x8C;

/// One tick's lists: the characters and the worlds in the host's order (vanilla sorts them when it loads them).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostMenuLists {
    pub players: Vec<PlayerIn>,
    pub worlds: Vec<WorldIn>,
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.at + n > self.b.len() {
            return Err(format!("menu lists: {} bytes at {} run past the frame of {}", n, self.at, self.b.len()));
        }
        let s = &self.b[self.at..self.at + n];
        self.at += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    fn i32(&mut self) -> Result<i32, String> {
        let s = self.take(4)?;
        Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn i64(&mut self) -> Result<i64, String> {
        let s = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(s);
        Ok(i64::from_le_bytes(a))
    }
    fn string(&mut self) -> Result<String, String> {
        let n = self.u16()? as usize;
        let s = self.take(n)?;
        String::from_utf8(s.to_vec()).map_err(|e| format!("menu lists: a string is not UTF-8: {e}"))
    }
}

fn status(code: i32) -> LoadStatus {
    if code == 0 {
        LoadStatus::Ok
    } else {
        LoadStatus::Failed(format!("status {code}"))
    }
}

/// Decodes a menu lists frame (see the module docs). Rejects a wrong kind, a short frame and trailing bytes.
pub fn decode_menu_lists(b: &[u8]) -> Result<HostMenuLists, String> {
    if b.first() != Some(&MENU_LISTS_KIND) {
        return Err(format!("menu lists kind {:#x}, want {MENU_LISTS_KIND:#x}", b.first().copied().unwrap_or(0)));
    }
    let mut r = Reader { b, at: 1 };
    let np = r.u16()? as usize;
    let mut players = Vec::with_capacity(np);
    for _ in 0..np {
        let path = r.string()?;
        let name = r.string()?;
        let file_name = r.string()?;
        let favorite = r.u8()? != 0;
        let last_played = r.i64()?;
        let difficulty = r.u8()?;
        let play_time_secs = r.i64()?;
        let life_max = r.i32()?;
        let mana_max = r.i32()?;
        let load = r.u8()?;
        players.push(PlayerIn {
            id: path,
            name,
            file_name,
            is_favorite: favorite,
            last_played,
            difficulty,
            play_time_secs,
            life_max,
            mana_max,
            load_status: status(i32::from(load)),
            body: BodyIn { width: 0, height: 0, has_pet: false },
        });
    }
    let nw = r.u16()? as usize;
    let mut worlds = Vec::with_capacity(nw);
    for _ in 0..nw {
        let path = r.string()?;
        let name = r.string()?;
        let display_name = r.string()?;
        let file_name = r.string()?;
        let favorite = r.u8()? != 0;
        let last_played = r.i64()?;
        let game_mode = r.i32()?;
        let flags = r.u8()?;
        let flags2 = r.u8()?;
        let _raw_seed = r.string()?;
        let seed_text = r.string()?;
        let seed_text_cropped = r.string()?;
        let size_name = r.string()?;
        let created_text = r.string()?;
        let load = r.i32()?;
        worlds.push(WorldIn {
            id: path,
            name,
            display_name,
            file_name,
            is_favorite: favorite,
            last_played,
            game_mode,
            seeds: WorldSeeds {
                zenith: flags & 16 != 0,
                drunk: flags & 32 != 0,
                for_the_worthy: flags & 64 != 0,
                not_the_bees: flags & 128 != 0,
                anniversary: flags2 & 1 != 0,
                dont_starve: flags2 & 2 != 0,
                remix: flags2 & 4 != 0,
                no_traps: flags2 & 8 != 0,
                skyblock: flags2 & 16 != 0,
            },
            is_hard_mode: flags & 1 != 0,
            has_corruption: flags & 2 != 0,
            defeated_moonlord: flags & 4 != 0,
            has_seed: flags & 8 != 0,
            seed_text,
            seed_text_cropped,
            size_name,
            created_text,
            load_status: status(load),
            played_by_active_player: false,
        });
    }
    if r.at != b.len() {
        return Err(format!("menu lists: {} trailing bytes", b.len() - r.at));
    }
    Ok(HostMenuLists { players, worlds })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &mut Vec<u8>, text: &str) {
        v.extend_from_slice(&(text.len() as u16).to_le_bytes());
        v.extend_from_slice(text.as_bytes());
    }

    /// One character and two worlds, encoded as `MenuListFeed.Build` writes them (without the u32 length).
    fn sample() -> Vec<u8> {
        let mut v = vec![MENU_LISTS_KIND];
        v.extend_from_slice(&1u16.to_le_bytes());
        s(&mut v, "/saves/Players/a2.plr");
        s(&mut v, "a2");
        s(&mut v, "a2");
        v.push(1);
        v.extend_from_slice(&638_000_000_000_000_000i64.to_le_bytes());
        v.push(2);
        v.extend_from_slice(&3600i64.to_le_bytes());
        v.extend_from_slice(&400i32.to_le_bytes());
        v.extend_from_slice(&200i32.to_le_bytes());
        v.push(0);
        v.extend_from_slice(&2u16.to_le_bytes());
        for (name, flags, flags2) in [("Kingdom_of_Hoodlums", 0b0001_1011u8, 0u8), ("The_Dope_Base", 0b1000_0000u8, 0b1_0001u8)] {
            s(&mut v, &format!("/saves/Worlds/{name}.wld"));
            s(&mut v, name);
            s(&mut v, name);
            s(&mut v, name);
            v.push(0);
            v.extend_from_slice(&0i64.to_le_bytes());
            v.extend_from_slice(&1i32.to_le_bytes());
            v.push(flags);
            v.push(flags2);
            s(&mut v, "");
            s(&mut v, "seed text");
            s(&mut v, "seed");
            s(&mut v, "Medium");
            s(&mut v, "5 January 2026");
            v.extend_from_slice(&0i32.to_le_bytes());
        }
        v
    }

    #[test]
    fn a_frame_decodes_to_the_rows_the_screens_draw() {
        let l = decode_menu_lists(&sample()).expect("decode");
        assert_eq!(l.players.len(), 1);
        let p = &l.players[0];
        assert_eq!(p.id, "/saves/Players/a2.plr");
        assert_eq!(p.name, "a2");
        assert!(p.is_favorite);
        assert_eq!(p.difficulty, 2);
        assert_eq!(p.play_time_secs, 3600);
        assert_eq!((p.life_max, p.mana_max), (400, 200));
        assert_eq!(p.load_status, LoadStatus::Ok);
        assert_eq!(l.worlds.len(), 2);
        let w = &l.worlds[0];
        assert!(w.is_hard_mode && w.has_corruption && !w.defeated_moonlord && w.has_seed);
        assert!(w.seeds.zenith && !w.seeds.drunk);
        assert_eq!(w.seed_text, "seed text");
        assert_eq!(w.seed_text_cropped, "seed");
        assert_eq!(w.size_name, "Medium");
        assert!(!w.seeds.not_the_bees);
        let w2 = &l.worlds[1];
        assert!(w2.seeds.not_the_bees && w2.seeds.skyblock && !w2.is_hard_mode);
    }

    #[test]
    fn a_wrong_kind_a_short_frame_and_trailing_bytes_are_rejected() {
        let mut bad_kind = sample();
        bad_kind[0] = 0x8B;
        assert!(decode_menu_lists(&bad_kind).is_err());
        let full = sample();
        assert!(decode_menu_lists(&full[..full.len() - 1]).is_err());
        let mut extra = sample();
        extra.push(0);
        assert!(decode_menu_lists(&extra).is_err());
    }

    #[test]
    fn an_empty_list_is_a_valid_frame() {
        let v = vec![MENU_LISTS_KIND, 0, 0, 0, 0];
        let l = decode_menu_lists(&v).expect("decode");
        assert!(l.players.is_empty() && l.worlds.is_empty());
    }
}
