//! The localisation system (plan 70, 8b5): vanilla's `Terraria.Localization` and the `Lang` name caches, ported 1:1.
//!
//! - [`json`]: the tolerant reader of vanilla's table files (comments, trailing commas, duplicate keys).
//! - [`format`]: the .NET `string.Format` subset the tables use (composite fields, alignment, `N`, custom numeric sections).
//! - [`variable`]: `VariableText` (`{name}`, `{?name}`, `{?!name}`).
//! - [`manager`]: `LanguageManager`, `LocalizedText`, `Language`, `GameCulture`.
//! - [`network`]: `NetworkText` (literal, formattable, key) with vanilla's binary layout.
//! - [`names`]: the `Lang` name caches, `Item.AffixName`, and the ID-field table the caches are built from.
//! - [`data`]: the data folder the tables are read from (the English files, the manifest order and the probe's ID dumps).
//!
//! The table files and the ID dumps are derived from the user's install and are never committed (see `tools/gen-lang-data.sh`).

pub mod data;
pub mod format;
pub mod json;
pub mod manager;
pub mod map_legend;
pub mod names;
pub mod network;
pub mod variable;

pub use format::{Arg, FormatError};
pub use manager::{culture_from_legacy_id, culture_from_name, LanguageManager, LocalizedText, DEFAULT_CULTURE};
pub use names::{IdData, Lang};
pub use network::{NetError, NetworkText, Sub};
