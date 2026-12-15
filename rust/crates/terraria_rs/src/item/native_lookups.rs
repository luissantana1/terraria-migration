//! The native item lookups (plans/59 ABI 38, step 2b): the managed statics that `SetDefaults` and `CanBeEquipped` read.
//!
//! - `IsAMaterial`: the recipe book's material set (`RecipeBook::materials`, the recipe groups included).
//! - `Main.projHook[id]`: `Projectile.SetDefaults(id).aiStyle == 7`, from the native projectile defaults table.
//! - the dyes (`GameShaders.Armor` / `Hair` by item id) and `Main.vanityPet` / `Main.lightPet`: the generated sparse
//!   tables (`lookup_table.rs`, from `tools/gen-item-lookups.py`).
//!
//! No table here is sized by a content count: the generated ones are sorted sparse sets, the material set is built from
//! the recipe rows, and the projectile table is indexed by the type the caller asks for.

use std::collections::BTreeSet;

use super::lookup_table::{DYE_ARMOR, DYE_HAIR, LIGHT_PET, VANITY_PET};
use super::recipe_export::book;

/// `aiStyle` of a projectile that `Main.projHook` marks (`Main.Initialize`, `aiStyle == 7`).
const HOOK_AI_STYLE: i32 = 7;

/// `ItemID.Sets.IsAMaterial[id]`, or the recipe book's error.
pub fn is_a_material(id: i32) -> Result<bool, i32> {
    let materials: &BTreeSet<i32> = &book()?.materials;
    Ok(materials.contains(&id))
}

/// `Main.projHook[id]`: false for a type outside the native projectile table.
pub fn proj_hook(id: i32) -> bool {
    crate::projectile::default_ai_style(id) == Some(HOOK_AI_STYLE)
}

/// `GameShaders.Armor.GetShaderIdFromItemId(id)`: 0 when the item has no armor shader.
pub fn dye_armor(id: i32) -> i32 {
    DYE_ARMOR.get(id)
}

/// `GameShaders.Hair.GetShaderIdFromItemId(id)`: -1 when the item has no hair shader (`HairShaderDataSet` returns -1, not 0 like
/// the armor set; the table's default 0 is "not bound"). Plan 70 8d2e E-c found the 0: `SetDefaults(t)` through the native
/// defaults left `hairDye` 0 instead of the managed -1 for every item without a hair dye.
pub fn dye_hair(id: i32) -> i32 {
    match DYE_HAIR.get(id) {
        0 => -1,
        v => v,
    }
}

/// `Main.vanityPet[buff]`.
pub fn vanity_pet(buff: i32) -> bool {
    VANITY_PET.get(buff) != 0
}

/// `Main.lightPet[buff]`.
pub fn light_pet(buff: i32) -> bool {
    LIGHT_PET.get(buff) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dye_bindings_match_the_bind_order_in_pristine() {
        // The first base dye (1007) binds first, its black dye (1007 + 12) second; the last basic dye (2874) binds 49.
        assert_eq!(dye_armor(1007), 1);
        assert_eq!(dye_armor(1019), 2);
        assert_eq!(dye_armor(2874), 49);
        assert_eq!(dye_armor(1), 0, "an unbound item has no shader");
        // Hair: the legacy binds first (1977 is 1), then the twilight dye (3259) last.
        assert_eq!(dye_hair(1977), 1);
        assert_eq!(dye_hair(3259), 12);
        assert_eq!(dye_hair(1), -1, "HairShaderDataSet.GetShaderIdFromItemId returns -1 for an unbound item");
    }

    #[test]
    fn pet_sets_match_main() {
        assert!(vanity_pet(40), "Main.vanityPet[40]");
        assert!(light_pet(19), "Main.lightPet[19]");
        assert!(!vanity_pet(19) && !light_pet(40));
    }

    #[test]
    fn the_hook_projectile_is_the_ai_style_seven_type() {
        // Pristine Projectile.SetDefaults: `type == 13` sets aiStyle 7, so `Main.projHook[13]` is set.
        assert!(proj_hook(13));
        assert!(!proj_hook(0));
        assert!(!proj_hook(-1));
    }

    #[test]
    fn wood_and_gel_are_materials_from_the_torch_recipe() {
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        // The first recipe (torch) takes Gel (23) and Wood (9): both are materials, nothing else in the row is named here.
        assert_eq!(is_a_material(9), Ok(true));
        assert_eq!(is_a_material(23), Ok(true));
        assert_eq!(is_a_material(0), Ok(false));
    }
}
