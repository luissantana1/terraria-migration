//! Recipe book exports (plans/59, ABI 37). The book (`RecipeBook`, the table plus the reverse recipes and the derived
//! sets) is built once, on the first call after the registry count is set, and read by index. The C# sweep compares each
//! row with managed `Main.recipe[i]` after `Recipe.SetupRecipes`. Return codes: a count or 0, or a negative `ERR_*`.

use super::defaults_env::{ERR_ENV_RANGE, ERR_NULL};
use super::recipe::{RecipeBook, RecipeEntry};
use super::registry;
use std::sync::OnceLock;

/// `Recipe.maxRequirements` (ingredients and accepted groups), and the shimmer results the table uses (the generator
/// checks the row count against these; a row that does not fit is an error at build).
pub const MAX_INGREDIENTS: usize = 15;
pub const MAX_GROUPS: usize = 15;
pub const MAX_SHIMMER: usize = 8;

/// The recipe book could not be built (an ingredient the strict defaults refuse, or a shape the book does not hold).
pub const ERR_RECIPE_BOOK: i32 = -11;

static BOOK: OnceLock<RecipeBook> = OnceLock::new();

/// One recipe as the C# sweep reads it. `ingredients` and `shimmer` are (type, stack) pairs, `groups` are RegisteredIds;
/// the counts say how many entries are valid, in order.
#[repr(C)]
pub struct RecipeOut {
    pub result_type: i32,
    pub result_stack: i32,
    pub station: i32,
    pub flags: i32,
    pub ingredient_count: i32,
    pub ingredients: [[i32; 2]; MAX_INGREDIENTS],
    pub group_count: i32,
    pub groups: [i32; MAX_GROUPS],
    pub shimmer_count: i32,
    pub shimmer: [[i32; 2]; MAX_SHIMMER],
}

/// The book, built on first use. Needs the registry count (`ERR_ENV_NOT_SET` before the bridge set it).
pub(crate) fn book() -> Result<&'static RecipeBook, i32> {
    if let Some(b) = BOOK.get() {
        return Ok(b);
    }
    registry::item_count()?;
    let built = RecipeBook::build().map_err(|_| ERR_RECIPE_BOOK)?;
    Ok(BOOK.get_or_init(|| built))
}

fn fill(e: &RecipeEntry, out: &mut RecipeOut) -> Result<(), i32> {
    if e.ingredients.len() > MAX_INGREDIENTS || e.groups.len() > MAX_GROUPS || e.shimmer.len() > MAX_SHIMMER {
        return Err(ERR_RECIPE_BOOK);
    }
    *out = RecipeOut {
        result_type: e.result.0,
        result_stack: e.result.1,
        station: e.station,
        flags: e.flags as i32,
        ingredient_count: e.ingredients.len() as i32,
        ingredients: [[0; 2]; MAX_INGREDIENTS],
        group_count: e.groups.len() as i32,
        groups: [0; MAX_GROUPS],
        shimmer_count: e.shimmer.len() as i32,
        shimmer: [[0; 2]; MAX_SHIMMER],
    };
    for (i, &(t, s)) in e.ingredients.iter().enumerate() {
        out.ingredients[i] = [t, s];
    }
    for (i, &g) in e.groups.iter().enumerate() {
        out.groups[i] = g;
    }
    for (i, &(t, s)) in e.shimmer.iter().enumerate() {
        out.shimmer[i] = [t, s];
    }
    Ok(())
}

/// The number of recipes in the book (vanilla rows plus the reverse recipes), or a negative error.
#[no_mangle]
pub extern "C" fn trs_recipe_count() -> i32 {
    crate::guard(|| match book() {
        Ok(b) => b.entries.len() as i32,
        Err(e) => e,
    })
}

/// Recipe `index` of the book, in `Main.recipe` order, into `out`. Returns 0, `ERR_NULL`, `ERR_ENV_RANGE` for an index
/// outside the book, or a book error.
#[no_mangle]
pub extern "C" fn trs_recipe_get(index: i32, out: *mut RecipeOut) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return ERR_NULL;
        }
        let b = match book() {
            Ok(b) => b,
            Err(e) => return e,
        };
        if index < 0 || index as usize >= b.entries.len() {
            return ERR_ENV_RANGE;
        }
        match fill(&b.entries[index as usize], unsafe { &mut *out }) {
            Ok(()) => 0,
            Err(e) => e,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_matches_the_book_row_by_row() {
        let _ = registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        let book = RecipeBook::build().unwrap();
        assert_eq!(trs_recipe_count(), book.entries.len() as i32);
        let mut out: RecipeOut = unsafe { std::mem::zeroed() };
        for (i, e) in book.entries.iter().enumerate() {
            assert_eq!(trs_recipe_get(i as i32, &mut out), 0, "row {i}");
            assert_eq!((out.result_type, out.result_stack), e.result, "row {i} result");
            assert_eq!(out.ingredient_count as usize, e.ingredients.len(), "row {i} ingredient count");
            for (j, &(t, s)) in e.ingredients.iter().enumerate() {
                assert_eq!(out.ingredients[j], [t, s], "row {i} ingredient {j}");
            }
            assert_eq!(out.station, e.station, "row {i} station");
            assert_eq!(out.flags as u16, e.flags, "row {i} flags");
            assert_eq!(out.group_count as usize, e.groups.len(), "row {i} group count");
            assert_eq!(out.shimmer_count as usize, e.shimmer.len(), "row {i} shimmer count");
        }
        assert_eq!(trs_recipe_get(book.entries.len() as i32, &mut out), ERR_ENV_RANGE);
        assert_eq!(trs_recipe_get(-1, &mut out), ERR_ENV_RANGE);
        assert_eq!(trs_recipe_get(0, std::ptr::null_mut()), ERR_NULL);
    }
}
