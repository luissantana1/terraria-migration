//! The secret seeds for the menus. The seeds themselves are in `terraria_rs::secret_seed`: the code that reads a world file needs them too.

pub use terraria_rs::secret_seed::*;

/// The [`WorldSeedHost`] of the client: the tables above, with the enabled secret seeds (`WorldGen.SecretSeed.Enabled`) as the
/// client keeps them (`enabled` holds `SECRET_SEEDS` indices; the creation screen's out events change it).
pub struct TableSeedHost<'a> {
    pub enabled: &'a [usize],
}

impl crate::world_creation::WorldSeedHost for TableSeedHost<'_> {
    fn try_apply_copied_seed(&mut self, text: &str) -> Option<crate::world_creation::CopiedSeed> {
        let p = try_parse_copied_seed(text)?;
        Some(crate::world_creation::CopiedSeed {
            processed_seed: p.processed_seed,
            secret_seed_texts: p.secret_seed_texts,
            size_id: p.size_id,
            difficulty_id: p.difficulty_id,
            evil_id: p.evil_id,
            option_mask: p.option_mask,
        })
    }

    fn has_option_for_seed_text(&mut self, text: &str) -> bool {
        option_from_seed_text(text).is_some()
    }

    fn check_secret_seed(&mut self, text: &str) -> Option<crate::world_creation::SecretSeedInfo> {
        let (index, _) = check_input_for_secret_seed(text)?;
        Some(crate::world_creation::SecretSeedInfo { id: index as i32, enabled: self.enabled.contains(&index) })
    }
}
