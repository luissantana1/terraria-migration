//! Plan 72, 10a.9 decision 9 (2026-12-19): the advanced seed menu's option list, from the generated vanilla table
//! (`trs_worldgen/src/seed_options_gen.rs`, `tools/gen-seed-options.py`). `WorldGenerationOptions.Options` is the Register order; each option's
//! title is `UI.<key>_Title`, its description `UI.<key>`, and its icon `Images/UI/WorldCreation/<key>` (the zenith option, the
//! `Seed_Everything` key, is the framed icon of `WorldSeedOption_Everything.ProvideUIElement`).
//!
//! The screen's routing is owed (plan 72 "10a.9i status": `OpenAdvancedSeedMenu` is still a note in `menu_client`).

use trs_ui::world_creation_advanced::{SeedIcon, SeedOptionIn};

pub use trs_worldgen::seed_options_gen::{SeedOptionRow, SEED_OPTIONS};

/// The screen's option list: the caller's id is the vanilla key, the title and description come from `lookup` (the language
/// keys), and the icon follows the option (the zenith option is the framed one).
pub fn option_list(lookup: &dyn Fn(&str) -> String) -> Vec<SeedOptionIn> {
    SEED_OPTIONS
        .iter()
        .map(|row| {
            let texture = format!("Images/UI/WorldCreation/{}", row.key);
            SeedOptionIn {
                id: row.key.to_string(),
                title: lookup(&format!("UI.{}_Title", row.key)),
                description: lookup(&format!("UI.{}", row.key)),
                icon: if row.class == "WorldSeedOption_Everything" { SeedIcon::Everything(texture) } else { SeedIcon::Image(texture) },
            }
        })
        .collect()
}

/// The option whose typed seed matches (`GetOptionFromSeedText`: the seed text is compared with each option's special names).
pub fn option_for_seed_text(text: &str) -> Option<&'static SeedOptionRow> {
    SEED_OPTIONS.iter().find(|row| row.special_names.contains(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_has_the_ten_vanilla_options_in_register_order() {
        assert_eq!(SEED_OPTIONS.len(), 10);
        assert_eq!(SEED_OPTIONS[0].class, "WorldSeedOption_Normal");
        assert_eq!(SEED_OPTIONS[0].server_config, None, "the normal world has no config name");
        assert_eq!(SEED_OPTIONS[9].class, "WorldSeedOption_Skyblock");
    }

    #[test]
    fn the_typed_and_numeric_seeds_are_the_vanilla_ones() {
        // WorldSeedOption_Drunk: no names, the value 5162020; DontStarve: four names and no value.
        let drunk = SEED_OPTIONS.iter().find(|r| r.class == "WorldSeedOption_Drunk").unwrap();
        assert_eq!(drunk.special_values, &[5162020]);
        let dont = SEED_OPTIONS.iter().find(|r| r.class == "WorldSeedOption_DontStarve").unwrap();
        assert_eq!(dont.special_names, &["constant", "theconstant", "eye4aneye", "eyeforaneye"]);
        assert_eq!(option_for_seed_text("eye4aneye").map(|r| r.key), Some("Seed_TheConstant"));
        assert_eq!(option_for_seed_text("no such seed"), None);
    }

    #[test]
    fn the_list_takes_its_titles_and_icons_from_the_keys() {
        let list = option_list(&|k| format!("<{k}>"));
        assert_eq!(list.len(), 10);
        assert_eq!(list[1].id, "Seed_NotTheBees");
        assert_eq!(list[1].title, "<UI.Seed_NotTheBees_Title>");
        assert_eq!(list[1].description, "<UI.Seed_NotTheBees>");
        assert_eq!(list[1].icon, SeedIcon::Image("Images/UI/WorldCreation/Seed_NotTheBees".into()));
        let zenith = list.iter().find(|o| o.id == "Seed_Everything").unwrap();
        assert!(matches!(zenith.icon, SeedIcon::Everything(_)));
    }
}
