//! The native `.plr` reader (plan 72, 10a.12; the writer stays the managed host until step 15, decision Q5). Pristine `Player.LoadPlayer`
//! (Player.cs 58747) and `Player.Deserialize` for the current file version 326: AES-128-CBC with `ENCRYPTION_KEY` as key and IV
//! ([`crate::aes`]), then `BinaryReader` fields: the version, the `FileMetadata` (magic "relogic" plus the file type, a revision and
//! the favourite flags) and the player. The reader returns what the character screens, the stand-in check and the save compare need:
//! the identity, the stats, the colours, the equipment, the inventory and the four banks, the buffs. The fields after the buffs
//! (spawn points, hide flags, the creative tracker, loadouts and the rest) are not read (`tail_unread`); a later version, or a file
//! older than 135 or than the current one, is refused with a named error (the managed host still reads those).

use crate::aes::decrypt_cbc;

/// `Player.ENCRYPTION_KEY`: `new UnicodeEncoding().GetBytes("h3y_gUyZ")`.
pub const ENCRYPTION_KEY: [u8; 16] = *b"h\x003\x00y\x00_\x00g\x00U\x00y\x00Z\x00";
/// The file version this reader knows (`Main.curRelease`).
pub const FILE_VERSION: i32 = 326;
/// `Player.maxBuffs`.
pub const MAX_BUFFS: usize = 44;

/// One item row: an armour or dye row has no stack (it is 1 when the type is set, 0 for air) and a bank row no favourite flag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlrItem {
    pub type_: i32,
    pub stack: i32,
    pub prefix: u8,
    pub favorited: bool,
}

/// The character.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plr {
    pub version: i32,
    /// `FileMetadata`: the file type (3 is a player), the revision and the favourite bit.
    pub file_type: u8,
    pub revision: u32,
    pub favorite: bool,
    pub name: String,
    pub difficulty: u8,
    /// `GetPlayTime().Ticks`.
    pub play_time_ticks: i64,
    pub hair: i32,
    pub hair_dye: u8,
    pub team: u8,
    pub hide_visible_accessory: [bool; 10],
    pub hide_misc: u8,
    pub skin_variant: u8,
    pub stat_life: i32,
    pub stat_life_max: i32,
    pub stat_mana: i32,
    pub stat_mana_max: i32,
    pub extra_accessory: bool,
    pub unlocked_biome_torches: bool,
    pub using_biome_torches: bool,
    pub ate_artisan_bread: bool,
    pub used_aegis_crystal: bool,
    pub used_aegis_fruit: bool,
    pub used_arcane_crystal: bool,
    pub used_galaxy_pearl: bool,
    pub used_gummy_worm: bool,
    pub used_ambrosia: bool,
    pub downed_dd2_event_any_difficulty: bool,
    pub tax_money: i32,
    pub deaths_pve: i32,
    pub deaths_pvp: i32,
    /// hair, skin, eye, shirt, undershirt, pants, shoes: r, g, b each.
    pub colours: [[u8; 3]; 7],
    /// 20 rows (`armor`), 10 (`dye`), 58 (`inventory`), 5 (`miscEquips`), 5 (`miscDyes`), then the four banks of 40.
    pub armor: Vec<PlrItem>,
    pub dye: Vec<PlrItem>,
    pub inventory: Vec<PlrItem>,
    pub misc_equips: Vec<PlrItem>,
    pub misc_dyes: Vec<PlrItem>,
    pub bank: Vec<PlrItem>,
    pub bank2: Vec<PlrItem>,
    pub bank3: Vec<PlrItem>,
    pub bank4: Vec<PlrItem>,
    pub void_vault_info: u8,
    /// (type, time) of the 44 buff slots.
    pub buffs: Vec<(i32, i32)>,
    /// The bytes after the buffs are not read.
    pub tail_unread: usize,
}

/// A reader error: the file is not readable natively.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlrError(pub String);

impl std::fmt::Display for PlrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

struct Rd<'a> {
    b: &'a [u8],
    at: usize,
}

impl Rd<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], PlrError> {
        if self.at + n > self.b.len() {
            return Err(PlrError(format!("the player file ends at {}, wanted {n} more", self.at)));
        }
        let s = &self.b[self.at..self.at + n];
        self.at += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, PlrError> {
        Ok(self.take(1)?[0])
    }
    fn bool(&mut self) -> Result<bool, PlrError> {
        Ok(self.u8()? != 0)
    }
    fn i32(&mut self) -> Result<i32, PlrError> {
        let s = self.take(4)?;
        Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn u32(&mut self) -> Result<u32, PlrError> {
        Ok(self.i32()? as u32)
    }
    fn i64(&mut self) -> Result<i64, PlrError> {
        let s = self.take(8)?;
        Ok(i64::from_le_bytes(s.try_into().unwrap()))
    }
    /// `BinaryReader.ReadString`: a 7-bit encoded length, then UTF-8.
    fn string(&mut self) -> Result<String, PlrError> {
        let mut n = 0usize;
        let mut shift = 0;
        loop {
            let b = self.u8()?;
            n |= ((b & 0x7F) as usize) << shift;
            if b & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 28 {
                return Err(PlrError("a string length is too long".into()));
            }
        }
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

/// Decrypts a `.plr` file's bytes (the `RijndaelManaged` read with the key as the IV).
pub fn decrypt(file: &[u8]) -> Vec<u8> {
    decrypt_cbc(file, &ENCRYPTION_KEY, &ENCRYPTION_KEY)
}

/// Reads the character of a `.plr` file's bytes.
pub fn read_plr(file: &[u8]) -> Result<Plr, PlrError> {
    let plain = decrypt(file);
    let mut r = Rd { b: &plain, at: 0 };
    let mut p = Plr { version: r.i32()?, ..Plr::default() };
    if p.version < 135 || p.version > FILE_VERSION {
        return Err(PlrError(format!("player file version {} is not read natively (135 to {FILE_VERSION})", p.version)));
    }
    if p.version != FILE_VERSION {
        return Err(PlrError(format!("player file version {} is older than {FILE_VERSION}: the managed host reads it", p.version)));
    }
    let magic = r.i64()? as u64;
    if magic & 0x00FF_FFFF_FFFF_FFFF != 0x0063_6967_6F6C_6572 {
        return Err(PlrError("not a Re-Logic file".into()));
    }
    p.file_type = (magic >> 56) as u8;
    if p.file_type != 3 {
        return Err(PlrError(format!("file type {} is not a player", p.file_type)));
    }
    p.revision = r.u32()?;
    p.favorite = r.i64()? & 1 != 0;
    p.name = r.string()?;
    p.difficulty = r.u8()?;
    p.play_time_ticks = r.i64()?;
    p.hair = r.i32()?;
    p.hair_dye = r.u8()?;
    p.team = r.u8()?;
    let lo = r.u8()?;
    let hi = r.u8()?;
    for i in 0..8 {
        p.hide_visible_accessory[i] = lo >> i & 1 != 0;
    }
    for i in 0..2 {
        p.hide_visible_accessory[8 + i] = hi >> i & 1 != 0;
    }
    p.hide_misc = r.u8()?;
    p.skin_variant = r.u8()?;
    p.stat_life = r.i32()?;
    p.stat_life_max = r.i32()?;
    p.stat_mana = r.i32()?;
    p.stat_mana_max = r.i32()?;
    p.extra_accessory = r.bool()?;
    p.unlocked_biome_torches = r.bool()?;
    p.using_biome_torches = r.bool()?;
    p.ate_artisan_bread = r.bool()?;
    r.bool()?; // the reserved `false`
    p.used_aegis_crystal = r.bool()?;
    p.used_aegis_fruit = r.bool()?;
    p.used_arcane_crystal = r.bool()?;
    p.used_galaxy_pearl = r.bool()?;
    p.used_gummy_worm = r.bool()?;
    p.used_ambrosia = r.bool()?;
    p.downed_dd2_event_any_difficulty = r.bool()?;
    p.tax_money = r.i32()?;
    p.deaths_pve = r.i32()?;
    p.deaths_pvp = r.i32()?;
    for c in p.colours.iter_mut() {
        for v in c.iter_mut() {
            *v = r.u8()?;
        }
    }
    let row_tp_fav = |r: &mut Rd| -> Result<PlrItem, PlrError> {
        let type_ = r.i32()?;
        let prefix = r.u8()?;
        let favorited = r.bool()?;
        Ok(PlrItem { type_, stack: if type_ > 0 { 1 } else { 0 }, prefix, favorited })
    };
    for _ in 0..20 {
        p.armor.push(row_tp_fav(&mut r)?);
    }
    for _ in 0..10 {
        p.dye.push(row_tp_fav(&mut r)?);
    }
    for _ in 0..58 {
        let (type_, stack, prefix, favorited) = (r.i32()?, r.i32()?, r.u8()?, r.bool()?);
        p.inventory.push(PlrItem { type_, stack, prefix, favorited });
    }
    for _ in 0..5 {
        let (te, pe, td, pd) = (r.i32()?, r.u8()?, r.i32()?, r.u8()?);
        p.misc_equips.push(PlrItem { type_: te, stack: if te > 0 { 1 } else { 0 }, prefix: pe, favorited: false });
        p.misc_dyes.push(PlrItem { type_: td, stack: if td > 0 { 1 } else { 0 }, prefix: pd, favorited: false });
    }
    for bank in 0..4 {
        let mut rows = Vec::with_capacity(40);
        for _ in 0..40 {
            let (type_, stack, prefix) = (r.i32()?, r.i32()?, r.u8()?);
            // `bank4` (the void vault) also writes the favourite flag.
            let favorited = if bank == 3 { r.bool()? } else { false };
            rows.push(PlrItem { type_, stack, prefix, favorited });
        }
        match bank {
            0 => p.bank = rows,
            1 => p.bank2 = rows,
            2 => p.bank3 = rows,
            _ => p.bank4 = rows,
        }
    }
    p.void_vault_info = r.u8()?;
    for _ in 0..MAX_BUFFS {
        let (t, time) = (r.i32()?, r.i32()?);
        p.buffs.push((t, time));
    }
    p.tail_unread = plain.len() - r.at;
    Ok(p)
}

/// Reads the file at `path`.
pub fn load_plr(path: &std::path::Path) -> Result<Plr, PlrError> {
    let b = std::fs::read(path).map_err(|e| PlrError(format!("{}: {e}", path.display())))?;
    read_plr(&b)
}

impl Plr {
    /// Plan 72, 10a.12 close-out 2b: what vanilla's `Player.Spawn(SpawningIntoWorld)` does to the life of a character that enters a world
    /// (`WorldGen.playWorld`, WorldGen.cs 6799; Player.cs 37955-37962): a saved life of 0 or less becomes `max(100, max(statLifeMax,
    /// statLifeMax2) / 2)` (`statLifeMax2` is at least `statLifeMax`; the max is the saved `statLifeMax` here, so a character whose
    /// equipment raises the max is the one case this cannot see). Every other field is untouched. The saved file of a character that
    /// entered a world equals the original in every field except this one, in vanilla and in the port alike.
    pub fn after_entering_world(mut self) -> Plr {
        if self.stat_life <= 0 {
            self.stat_life = (self.stat_life_max / 2).max(100);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_the_utf16_text() {
        let units: Vec<u8> = "h3y_gUyZ".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert_eq!(units, ENCRYPTION_KEY);
    }

    #[test]
    fn a_short_or_foreign_file_is_refused_with_a_name() {
        assert!(read_plr(&[0u8; 16]).unwrap_err().0.contains("version"));
        assert!(read_plr(&[]).is_err());
    }

    /// A scratch profile's character (skipped unless `TRS_PLR_FIXTURE` names a `.plr`): the file reads, its rows have the vanilla
    /// shapes and the tail is what is left.
    #[test]
    fn a_real_character_reads_when_a_fixture_is_named() {
        let Ok(path) = std::env::var("TRS_PLR_FIXTURE") else { return };
        let p = load_plr(std::path::Path::new(&path)).unwrap();
        assert_eq!((p.armor.len(), p.dye.len(), p.inventory.len(), p.misc_equips.len(), p.bank.len(), p.bank4.len(), p.buffs.len()), (20, 10, 58, 5, 40, 40, 44));
        assert!(!p.name.is_empty());
        println!("{} difficulty {} life {}/{} mana {}/{} tail {} bytes", p.name, p.difficulty, p.stat_life, p.stat_life_max, p.stat_mana, p.stat_mana_max, p.tail_unread);
    }

    #[test]
    fn a_dead_save_gets_vanillas_spawn_life_and_a_live_one_is_unchanged() {
        let mut p = Plr::default();
        p.stat_life = 0;
        p.stat_life_max = 100;
        assert_eq!(p.clone().after_entering_world().stat_life, 100);
        p.stat_life_max = 400;
        assert_eq!(p.clone().after_entering_world().stat_life, 200);
        p.stat_life = 37;
        assert_eq!(p.clone().after_entering_world().stat_life, 37);
    }
}

