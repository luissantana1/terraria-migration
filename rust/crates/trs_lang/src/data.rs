//! The data folder of the localisation system. `tools/gen-lang-data.sh` fills it from the install (the English table files
//! the game embeds, in the order the assembly lists them, and the ID dumps of the vanilla probe):
//!   `resources.txt`   the en-US resource names in manifest order, one per line
//!   `<resource name>` one table file per resource name (the JSON text)
//!   `idfields.tsv`    the static fields of the ID classes (probe dump)
//!   `netids.tsv`      the net id mappings (probe dump, `itemnet` and `npcnet` lines)

use std::fs;
use std::path::Path;

use crate::manager::LanguageManager;
use crate::names::{IdData, Lang};

/// The English tables and the name caches, built as vanilla builds them at start-up.
pub struct Localization {
    pub manager: LanguageManager,
    pub lang: Lang,
}

impl Localization {
    /// The text of a legacy table (`Lang.inter`, `menu`, `gen`, ...; `Lang::legacy` holds their KEYS, as vanilla's `LocalizedText` array
    /// holds the texts): each entry resolved by the manager (a missing key stays the key), as `Lang.inter[n].Value` reads it.
    pub fn legacy_values(&self, name: &str) -> Option<Vec<String>> {
        let keys = self.lang.legacy.get(name)?;
        Some(keys.iter().map(|k| self.manager.get_text_value(k).unwrap_or_else(|_| k.clone())).collect())
    }
}

/// Loads the English culture from the data folder: the table files, then `Lang.InitializeLegacyLocalization`.
/// The folder of the English tables: `lang/en-US` under the port's data folder (`trs_assets::root::data_dir`'s rule).
pub fn english_folder() -> std::path::PathBuf {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    let data = var("TRS_DATA").unwrap_or_else(|| var(if cfg!(windows) { "APPDATA" } else { "XDG_DATA_HOME" }).unwrap_or_else(|| var("HOME").unwrap_or_default().join(".local/share")).join("terraria-rs"));
    data.join("lang/en-US")
}

pub fn load_english(dir: &Path) -> Result<Localization, String> {
    let names = fs::read_to_string(dir.join("resources.txt")).map_err(|e| format!("resources.txt: {e}"))?;
    let mut files: Vec<(String, String)> = Vec::new();
    for name in names.lines().filter(|l| !l.is_empty()) {
        let text = fs::read_to_string(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
        files.push((name.to_string(), text));
    }
    let refs: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    let mut manager = LanguageManager::new();
    let failures = manager.load_english(&refs).map_err(|e| e.0)?;
    if !failures.is_empty() {
        return Err(format!("table files: {}", failures.join("; ")));
    }
    let idfields = fs::read_to_string(dir.join("idfields.tsv")).map_err(|e| format!("idfields.tsv: {e}"))?;
    let netids = fs::read_to_string(dir.join("netids.tsv")).map_err(|e| format!("netids.tsv: {e}"))?;
    let data = IdData::from_probe_lines(&idfields, &netids)?;
    let lang = Lang::initialize(&mut manager, data)?;
    Ok(Localization { manager, lang })
}
