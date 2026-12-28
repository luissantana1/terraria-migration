//! `SoundID` and `MusicID` as registries (plan 70, 8h0a). The vanilla data is generated (`ids_gen.rs`, by
//! `tools/gen-sound-tables.py`); the registries own it as `Vec`s so a mod can add styles, trackable sounds and music
//! (mod-ready rule 1: every count is a length, none is assumed).

/// `Main.maxMusic`.
pub const VANILLA_MUSIC: usize = 105;

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::ids_gen;

/// `Terraria.Audio.SoundType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SoundType {
    Sound = 0,
    Ambient = 1,
    Music = 2,
}

impl SoundType {
    pub const fn from_u8(v: u8) -> SoundType {
        match v {
            1 => SoundType::Ambient,
            2 => SoundType::Music,
            _ => SoundType::Sound,
        }
    }
}

/// One `LegacySoundStyle` as a constant (the generated table's row).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StyleDef {
    pub name: &'static str,
    /// `SoundId` (the legacy sound type; 42 is a trackable sound).
    pub sound_id: i32,
    /// `_style` (for a trackable sound: the first index into the trackable path list).
    pub style: i32,
    pub variations: i32,
    pub sound_type: u8,
    pub volume: f32,
    pub pitch_variance: f32,
    /// `_maxTrackedInstances`.
    pub max_instances: i32,
}

impl StyleDef {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        name: &'static str,
        sound_id: i32,
        style: i32,
        variations: i32,
        sound_type: u8,
        volume: f32,
        pitch_variance: f32,
        max_instances: i32,
    ) -> StyleDef {
        StyleDef { name, sound_id, style, variations, sound_type, volume, pitch_variance, max_instances }
    }
}

/// A registered style: `StyleDef` with an owned name (mods register at run time).
#[derive(Clone, Debug, PartialEq)]
pub struct StyleEntry {
    pub name: String,
    pub sound_id: i32,
    pub style: i32,
    pub variations: i32,
    pub sound_type: SoundType,
    pub volume: f32,
    pub pitch_variance: f32,
    pub max_instances: i32,
}

impl StyleEntry {
    fn from_def(d: &StyleDef) -> StyleEntry {
        StyleEntry {
            name: d.name.to_string(),
            sound_id: d.sound_id,
            style: d.style,
            variations: d.variations,
            sound_type: SoundType::from_u8(d.sound_type),
            volume: d.volume,
            pitch_variance: d.pitch_variance,
            max_instances: d.max_instances,
        }
    }

    /// `SoundStyle.IsTrackable`: `SoundId == 42`.
    pub fn is_trackable(&self) -> bool {
        self.sound_id == 42
    }

    /// `LegacySoundStyle.Includes`.
    pub fn includes(&self, sound_id: i32, style: i32) -> bool {
        self.sound_id == sound_id && style >= self.style && style < self.style + self.variations
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterError {
    DuplicateName(String),
    /// `Invariant.Assert(variations > 0)`.
    NoVariations,
}

/// The sound id tables: styles in declaration order, the trackable path list, and name lookup.
#[derive(Clone, Debug)]
pub struct SoundRegistry {
    styles: Vec<StyleEntry>,
    by_name: HashMap<String, usize>,
    trackable_paths: Vec<String>,
}

impl SoundRegistry {
    /// An empty registry (a total conversion could start here).
    pub fn empty() -> SoundRegistry {
        SoundRegistry { styles: Vec::new(), by_name: HashMap::new(), trackable_paths: Vec::new() }
    }

    /// Vanilla's tables, as `SoundID`'s static initialisers leave them.
    pub fn vanilla() -> SoundRegistry {
        let mut r = SoundRegistry::empty();
        for d in ids_gen::LEGACY_STYLES {
            r.by_name.insert(d.name.to_string(), r.styles.len());
            r.styles.push(StyleEntry::from_def(d));
        }
        r.trackable_paths = ids_gen::TRACKABLE_PATHS.iter().map(|s| s.to_string()).collect();
        r
    }

    pub fn styles(&self) -> &[StyleEntry] {
        &self.styles
    }

    /// Number of styles (vanilla's `SoundByName.Count`).
    pub fn style_count(&self) -> usize {
        self.styles.len()
    }

    pub fn style(&self, index: usize) -> Option<&StyleEntry> {
        self.styles.get(index)
    }

    /// Declaration-order index of a style by its field name.
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).copied()
    }

    pub fn style_by_name(&self, name: &str) -> Option<&StyleEntry> {
        self.index_of(name).map(|i| &self.styles[i])
    }

    /// `SoundID.TrackableLegacySoundCount`.
    pub fn trackable_count(&self) -> usize {
        self.trackable_paths.len()
    }

    /// `SoundID.GetTrackableLegacySoundPath`.
    pub fn trackable_path(&self, id: usize) -> Option<&str> {
        self.trackable_paths.get(id).map(|s| s.as_str())
    }

    pub fn trackable_paths(&self) -> &[String] {
        &self.trackable_paths
    }

    /// Add a style (a mod's `LegacySoundStyle` field). Names are unique.
    pub fn register_style(&mut self, entry: StyleEntry) -> Result<usize, RegisterError> {
        if entry.variations <= 0 {
            return Err(RegisterError::NoVariations);
        }
        if self.by_name.contains_key(&entry.name) {
            return Err(RegisterError::DuplicateName(entry.name));
        }
        let i = self.styles.len();
        self.by_name.insert(entry.name.clone(), i);
        self.styles.push(entry);
        Ok(i)
    }

    /// `SoundID.CreateTrackable(name, variations, type, maxInstances)`: appends `name` (one variation) or
    /// `name_0 .. name_{n-1}` to the path list and returns the new style (sound id 42, first index = the old count).
    /// The style is returned, not registered under a name; pass it to `register_style` to name it.
    pub fn create_trackable(
        &mut self,
        name: &str,
        variations: i32,
        sound_type: SoundType,
        max_instances: i32,
    ) -> Result<StyleEntry, RegisterError> {
        if variations <= 0 {
            return Err(RegisterError::NoVariations);
        }
        let count = self.trackable_paths.len() as i32;
        if variations == 1 {
            self.trackable_paths.push(name.to_string());
        } else {
            for i in 0..variations {
                self.trackable_paths.push(format!("{name}_{i}"));
            }
        }
        Ok(StyleEntry {
            name: name.to_string(),
            sound_id: 42,
            style: count,
            variations,
            sound_type,
            volume: 1.0,
            pitch_variance: 0.0,
            max_instances,
        })
    }

    /// `SoundID.FillAccessMap`: the styles sorted by name with the caller's comparer. Vanilla sorts with
    /// `string.Compare(a.Name, b.Name)`, which is the current culture's compare (Mono); the index of a style in that
    /// order is its wire index (`MessageBuffer` 4165, `IndexByName`). The comparer is a parameter because the
    /// culture tables live in `trs_ui` (`culture_compare`), not here.
    pub fn build_access_map<F: FnMut(&str, &str) -> Ordering>(&self, mut cmp: F) -> AccessMap {
        let mut order: Vec<usize> = (0..self.styles.len()).collect();
        order.sort_by(|&a, &b| cmp(&self.styles[a].name, &self.styles[b].name));
        let mut index_by_name = HashMap::with_capacity(order.len());
        for (rank, &i) in order.iter().enumerate() {
            index_by_name.insert(self.styles[i].name.clone(), rank as u16);
        }
        AccessMap { order, index_by_name }
    }
}

/// `SoundID.IndexByName` and `SoundByIndex`.
#[derive(Clone, Debug)]
pub struct AccessMap {
    /// `order[rank]` = declaration-order style index.
    order: Vec<usize>,
    index_by_name: HashMap<String, u16>,
}

impl AccessMap {
    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// `IndexByName[name]`.
    pub fn index_by_name(&self, name: &str) -> Option<u16> {
        self.index_by_name.get(name).copied()
    }

    /// `SoundByIndex[key]`: the declaration-order style index of a wire index.
    pub fn style_index(&self, key: u16) -> Option<usize> {
        self.order.get(key as usize).copied()
    }
}

/// The music id tables (`MusicID`): names by id and `Sets.CanBeRecorded`.
#[derive(Clone, Debug)]
pub struct MusicRegistry {
    names: Vec<String>,
    can_be_recorded: Vec<bool>,
}

impl MusicRegistry {
    pub fn vanilla() -> MusicRegistry {
        MusicRegistry {
            names: ids_gen::MUSIC_NAMES.iter().map(|s| s.to_string()).collect(),
            can_be_recorded: ids_gen::MUSIC_CAN_BE_RECORDED.to_vec(),
        }
    }

    /// `MusicID.Count`.
    pub fn count(&self) -> usize {
        self.names.len()
    }

    pub fn name(&self, id: usize) -> Option<&str> {
        self.names.get(id).map(|s| s.as_str())
    }

    pub fn id_of(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    /// `MusicID.Sets.CanBeRecorded[id]` (false outside the table).
    pub fn can_be_recorded(&self, id: usize) -> bool {
        self.can_be_recorded.get(id).copied().unwrap_or(false)
    }

    /// Add a track (a mod's music id); returns its id.
    pub fn register(&mut self, name: &str, can_be_recorded: bool) -> Result<usize, RegisterError> {
        if self.id_of(name).is_some() {
            return Err(RegisterError::DuplicateName(name.to_string()));
        }
        self.names.push(name.to_string());
        self.can_be_recorded.push(can_be_recorded);
        Ok(self.names.len() - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{music_id, sound_id, style};

    #[test]
    fn vanilla_counts() {
        let r = SoundRegistry::vanilla();
        assert_eq!(r.style_count(), 506);
        assert_eq!(ids_gen::VANILLA_STYLE_COUNT, r.style_count());
        assert_eq!(r.trackable_count(), 337);
        assert_eq!(ids_gen::VANILLA_TRACKABLE_COUNT, r.trackable_count());
        let m = MusicRegistry::vanilla();
        assert_eq!(m.count(), 105);
        assert_eq!(ids_gen::VANILLA_MUSIC_COUNT, m.count());
        // every trackable style's range lies inside the path list
        for s in r.styles().iter().filter(|s| s.is_trackable()) {
            assert!((s.style + s.variations) as usize <= r.trackable_count(), "{}", s.name);
        }
    }

    #[test]
    fn spot_check_styles() {
        let r = SoundRegistry::vanilla();
        let e = &r.styles()[style::ITEM1];
        assert_eq!((e.name.as_str(), e.sound_id, e.style, e.variations), ("Item1", 2, 1, 1));
        assert_eq!(e.volume, 1.0);
        let e = r.style_by_name("DD2_SonicBoomBladeSlash").unwrap();
        assert_eq!((e.sound_id, e.variations, e.volume, e.pitch_variance), (42, 3, 0.5, 0.06f32));
        let e = r.style_by_name("DD2_FlameburstTowerShot").unwrap();
        assert_eq!((e.variations, e.max_instances), (3, 6));
        let e = r.style_by_name("BlizzardInsideBuildingLoop").unwrap();
        assert_eq!(e.sound_type, SoundType::Ambient);
        let e = r.style_by_name("Item113_Quiet").unwrap();
        assert!((e.volume - ((2.0f32 / 3.0f32) as f64).powf(1.6609f32 as f64) as f32).abs() < 1e-7);
        // derived styles reuse the base's trackable range
        let a = r.style_by_name("DD2_BetsyFireballShot").unwrap();
        let b = r.style_by_name("DD2_BetsysWrathShot").unwrap();
        assert_eq!((a.style, a.variations), (b.style, b.variations));
        assert_eq!(b.volume, 0.4);
        assert_eq!(r.trackable_path(b.style as usize), Some("dd2_betsy_fireball_shot_0"));
        assert_eq!(r.trackable_path(0), Some("achievement_complete"));
        assert_eq!(r.trackable_paths().last().map(|s| s.as_str()), Some("fuse"));
        assert!(e.includes(2, 113) && !e.includes(2, 114) && !e.includes(3, 113));
    }

    #[test]
    fn id_constants() {
        assert_eq!(sound_id::DIG, 0);
        assert_eq!(sound_id::TRACKABLE, 42);
        assert_eq!(sound_id::TOUCAN, 69);
        assert_eq!(music_id::NONE, 0);
        assert_eq!(music_id::SKELETRON, 104);
        let m = MusicRegistry::vanilla();
        assert_eq!(m.name(music_id::SKELETRON as usize), Some("Skeletron"));
        assert_eq!(m.id_of("Boss2"), Some(12));
        for id in [0, 28, 45, 102] {
            assert!(!m.can_be_recorded(id));
        }
        assert!(m.can_be_recorded(1) && m.can_be_recorded(104));
        assert!(!m.can_be_recorded(105));
        assert_eq!(ids_gen::NPC_DEATH_COUNT, 69);
        assert_eq!(ids_gen::ITEM_SOUND_COUNT, 211);
    }

    #[test]
    fn names_are_unique_and_index_matches() {
        let r = SoundRegistry::vanilla();
        for (i, s) in r.styles().iter().enumerate() {
            assert_eq!(r.index_of(&s.name), Some(i));
        }
        assert_eq!(r.by_name.len(), r.style_count());
    }

    #[test]
    fn registering_extends_without_assuming_counts() {
        let mut r = SoundRegistry::vanilla();
        let base = r.trackable_count();
        let mut e = r.create_trackable("mod_zap", 2, SoundType::Sound, 3).unwrap();
        assert_eq!((e.sound_id, e.style as usize), (42, base));
        assert_eq!(r.trackable_path(base), Some("mod_zap_0"));
        assert_eq!(r.trackable_path(base + 1), Some("mod_zap_1"));
        e.name = "ModZap".into();
        assert_eq!(r.register_style(e.clone()), Ok(506));
        assert_eq!(r.register_style(e), Err(RegisterError::DuplicateName("ModZap".into())));
        assert_eq!(r.create_trackable("x", 0, SoundType::Sound, 0).unwrap_err(), RegisterError::NoVariations);
        let mut m = MusicRegistry::vanilla();
        assert_eq!(m.register("ModTrack", true), Ok(105));
        assert_eq!(m.count(), 106);
        assert!(m.register("ModTrack", true).is_err());
    }

    #[test]
    fn access_map_ranks_by_comparer() {
        let r = SoundRegistry::vanilla();
        let ord = r.build_access_map(|a, b| a.cmp(b));
        assert_eq!(ord.len(), r.style_count());
        let first = ord.style_index(0).unwrap();
        assert_eq!(r.styles()[first].name, "AbigailAttack");
        assert_eq!(ord.index_by_name("AbigailAttack"), Some(0));
        for key in 0..ord.len() as u16 {
            let i = ord.style_index(key).unwrap();
            assert_eq!(ord.index_by_name(&r.styles()[i].name), Some(key));
        }
        assert_eq!(ord.style_index(ord.len() as u16), None);
        // a different comparer gives a different order (the culture compare is the caller's)
        let rev = r.build_access_map(|a, b| b.cmp(a));
        assert_ne!(rev.style_index(0), ord.style_index(0));
    }

    fn read_pristine(rel: &str) -> Option<String> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pristine/Terraria").join(rel);
        std::fs::read_to_string(p).ok()
    }

    /// `public const int Name = N;` lines of a C# file, in order (the `Sets`/`Count` members are not matches).
    fn cs_int_consts(src: &str) -> Vec<(String, i32)> {
        src.lines()
            .filter_map(|l| {
                let l = l.trim().strip_prefix("public const int ")?;
                let (n, v) = l.split_once(" = ")?;
                Some((n.to_string(), v.trim_end_matches(';').parse().ok()?))
            })
            .collect()
    }

    #[test]
    fn sound_tables_equal_the_pristine_source() {
        let Some(src) = read_pristine("ID/SoundID.cs") else { return };
        let r = SoundRegistry::vanilla();
        // 506 styles: the `LegacySoundStyle` fields, in declaration order, with the same names.
        let names: Vec<&str> = src
            .lines()
            .filter_map(|l| {
                let l = l.trim().strip_prefix("public static readonly LegacySoundStyle ")?;
                Some(l.split(" = ").next()?)
            })
            .collect();
        assert_eq!(names.len(), 506);
        assert_eq!(r.style_count(), names.len());
        for (i, n) in names.iter().enumerate() {
            assert_eq!(r.styles()[i].name, *n, "style {i}");
            assert_eq!(r.index_of(n), Some(i));
        }
        // 70 int constants (the legacy sound ids): the generated `sound_id` module has the same names and values.
        let ints = cs_int_consts(&src);
        assert_eq!(ints.len(), 70);
        assert!(ints.iter().enumerate().all(|(i, (_, v))| *v == i as i32), "ids are 0..69 in order");
        let gen = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ids_gen.rs")).unwrap();
        let start = gen.find("pub mod sound_id {").unwrap();
        let body = &gen[start..start + gen[start..].find("\n}\n").unwrap()];
        let mut gen_ints = Vec::new();
        let mut doc_name = String::new();
        for l in body.lines() {
            let l = l.trim();
            if let Some(d) = l.strip_prefix("/// `SoundID.") {
                doc_name = d.trim_end_matches('`').to_string();
            } else if let Some(c) = l.strip_prefix("pub const ") {
                let (_, v) = c.split_once(": i32 = ").unwrap();
                gen_ints.push((doc_name.clone(), v.trim_end_matches(';').parse::<i32>().unwrap()));
            }
        }
        assert_eq!(gen_ints, ints);
        // The trackable path list: 337 entries, and the count the generator wrote.
        assert_eq!(r.trackable_count(), 337);
    }

    #[test]
    fn music_table_equals_the_pristine_source() {
        let Some(src) = read_pristine("ID/MusicID.cs") else { return };
        let m = MusicRegistry::vanilla();
        let ints = cs_int_consts(&src);
        let (count, ids): (Vec<_>, Vec<_>) = ints.into_iter().partition(|(n, _)| n == "Count");
        assert_eq!(count, vec![("Count".to_string(), 105)]);
        assert_eq!(ids.len(), 105);
        assert_eq!(m.count(), 105);
        for (n, v) in &ids {
            assert_eq!(m.name(*v as usize), Some(n.as_str()), "music {v}");
            assert_eq!(m.id_of(n), Some(*v as usize));
        }
        // `Sets.CanBeRecorded`: `CreateBoolSet(true, 0, 28, 45, 102)` = everything but those four.
        for id in 0..105usize {
            assert_eq!(m.can_be_recorded(id), ![0, 28, 45, 102].contains(&id), "recordable {id}");
        }
    }

    #[test]
    fn a_mod_sound_and_music_leave_vanilla_ids_alone() {
        let before = SoundRegistry::vanilla();
        let mut r = SoundRegistry::vanilla();
        let mut e = r.create_trackable("mod_blast", 3, SoundType::Sound, 2).unwrap();
        e.name = "ModBlast".into();
        let id = r.register_style(e).unwrap();
        assert_eq!(id, 506);
        assert_eq!(r.style_count(), 507);
        assert_eq!(r.index_of("ModBlast"), Some(506));
        assert_eq!(r.style_by_name("ModBlast").unwrap().variations, 3);
        // Every vanilla style, its index and its name are as before; the path list only grew at the end.
        assert_eq!(&r.styles()[..506], before.styles());
        for (i, s) in before.styles().iter().enumerate() {
            assert_eq!(r.index_of(&s.name), Some(i));
        }
        assert_eq!(&r.trackable_paths()[..337], before.trackable_paths());
        assert_eq!(r.trackable_count(), 340);
        // A plain (non-trackable) mod style registered by hand.
        let plain = StyleEntry { name: "ModPlain".into(), sound_id: 2, style: 1, variations: 1, sound_type: SoundType::Sound, volume: 1.0, pitch_variance: 0.0, max_instances: 0 };
        assert_eq!(r.register_style(plain), Ok(507));
        // A vanilla name cannot be taken.
        let dup = StyleEntry { name: "Item1".into(), ..r.styles()[0].clone() };
        assert_eq!(r.register_style(dup), Err(RegisterError::DuplicateName("Item1".into())));
        // The wire order (sorted by name) re-ranks with a new name, as vanilla's `FillAccessMap` does for a mod's field.
        let map = r.build_access_map(|a, b| a.cmp(b));
        assert_eq!(map.len(), 508);
        // Music: a new track takes the next id; vanilla ids and recordable flags keep their values.
        let before_m = MusicRegistry::vanilla();
        let mut m = MusicRegistry::vanilla();
        assert_eq!(m.register("ModTrack", false), Ok(105));
        assert_eq!(m.id_of("ModTrack"), Some(105));
        assert_eq!(m.name(105), Some("ModTrack"));
        assert!(!m.can_be_recorded(105));
        for id in 0..105 {
            assert_eq!(m.name(id), before_m.name(id));
            assert_eq!(m.can_be_recorded(id), before_m.can_be_recorded(id));
        }
        assert_eq!(m.register("Boss2", true), Err(RegisterError::DuplicateName("Boss2".into())));
        assert_eq!(m.count(), 106);
    }
}
