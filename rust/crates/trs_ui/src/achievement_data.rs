//! The achievement data the achievement screens, the advisor and the popups read (plan 70, 8g8g, 8g8h, 8g9a; decision 130: the data
//! stays LOCAL, step 15b). Nothing here is read from the simulation or the snapshot: the caller builds the list.
//!
//! Vanilla reads these from `Main.Achievements` (`Achievement.cs`, `AchievementCategory.cs`, `AchievementTracker`), and
//! `Main.Achievements.GetIconIndex(name)` gives the icon cell. The caller gives that index.
//!
//! Also here: the icon frame arithmetic shared by the list item, the advisor card and the popup (`Images/UI/Achievements`, 64 px
//! cells on a 66 px step, eight per row; the locked cell is 528 px to the right), the `CompareTo` order of the list items, and the
//! localized text input.

use crate::bestiary_options::Rgba;
use crate::textdraw::FontId;

/// The icon cell size and step (`_iconSize` 64, `_iconSizeWithSpace` 66) and the cells per row (`_iconsPerRow` 8).
pub const ICON_SIZE: i32 = 64;
pub const ICON_STEP: i32 = 66;
pub const ICONS_PER_ROW: i32 = 8;
/// The locked copy of an icon sits this far to the right (`_iconFrameLocked.X += 528`, `frame.X += 528` in the advisor).
pub const LOCKED_OFFSET: i32 = 528;

/// `AchievementCategory`: `None = -1`, then the four categories in this order (`Slayer`, `Collector`, `Explorer`, `Challenger`).
/// The category buttons of the menu are indexed by these values (`_categoryButtons[(int)category]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    None,
    Slayer,
    Collector,
    Explorer,
    Challenger,
}

impl Category {
    /// The `(int)` value of the enum (`None` is -1).
    pub fn value(self) -> i32 {
        match self {
            Category::None => -1,
            Category::Slayer => 0,
            Category::Collector => 1,
            Category::Explorer => 2,
            Category::Challenger => 3,
        }
    }
}

/// `AchievementTracker<T>` as the list item reads it: `Value` and `MaxValue` of an int or a float tracker. The item converts both to
/// `decimal` (`GetTrackerValues`); the text takes `(int)` of each, and the bar takes their ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tracker {
    Int { value: i32, max: i32 },
    Float { value: f32, max: f32 },
}

impl Tracker {
    /// `GetTrackerValues` as decimals (`Tuple<decimal, decimal>`).
    pub fn values(self) -> (f64, f64) {
        match self {
            Tracker::Int { value, max } => (value as f64, max as f64),
            Tracker::Float { value, max } => (value as f64, max as f64),
        }
    }
}

/// One achievement as the caller gives it (in `CreateAchievementsList` order).
#[derive(Clone, Debug, PartialEq)]
pub struct AchievementIn {
    /// `Achievement.Id` (the list item sort key after completion).
    pub id: i32,
    /// `Achievement.Name`, the key (`GetAchievement("TIMBER")`).
    pub name: String,
    /// `FriendlyName.Value` (the title, already localized).
    pub friendly_name: String,
    /// `Description.Value` (the description, already localized).
    pub description: String,
    /// `Description.Key` (the language key, for the item tooltip the advisor shows).
    pub description_key: String,
    pub category: Category,
    /// `IsCompleted`.
    pub completed: bool,
    /// `Main.Achievements.GetIconIndex(Name)`.
    pub icon_index: i32,
    /// `HasTracker` and its value; `None` when the achievement has no tracker (vanilla's `(0, 0)`).
    pub tracker: Option<Tracker>,
}

/// `new Rectangle(index % 8 * 66, index / 8 * 66, 64, 64)`: the unlocked icon cell of an index.
pub fn icon_frame(index: i32) -> [i32; 4] {
    [index % ICONS_PER_ROW * ICON_STEP, index / ICONS_PER_ROW * ICON_STEP, ICON_SIZE, ICON_SIZE]
}

/// The frame a list item or a popup shows: the locked copy when `locked` (the item's `UpdateIconFrame`).
pub fn icon_frame_for(index: i32, locked: bool) -> [i32; 4] {
    let mut f = icon_frame(index);
    if locked {
        f[0] += LOCKED_OFFSET;
    }
    f
}

/// `Utils.Frame(4, 2, frameX)` of `Images/UI/Achievement_Categories`: the category cell (the sheet is four cells across, one row
/// used). `tex` is the sheet's size.
pub fn category_frame(tex: [u32; 2], category: Category) -> [i32; 4] {
    let w = (tex[0] / 4) as i32;
    let h = (tex[1] / 2) as i32;
    [w * category.value(), 0, w, h]
}

/// `Color.Lerp(a, b, t)` per channel (`a + (b - a) * t`, truncated), as the item's colour blends.
pub fn lerp_color(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let ch = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8;
    [ch(0), ch(1), ch(2), ch(3)]
}

/// `XNA Color * float` (the decision 98 truncation), the same as the draw helper's `color_mul`.
pub fn mul(c: Rgba, f: f32) -> Rgba {
    crate::draw::color_mul(c, f)
}

/// XNA's named colours the achievement screens use.
pub const WHITE: Rgba = [255, 255, 255, 255];
pub const BLACK: Rgba = [0, 0, 0, 255];
pub const GOLD: Rgba = [255, 215, 0, 255];
pub const SILVER: Rgba = [192, 192, 192, 255];
pub const DARK_GRAY: Rgba = [169, 169, 169, 255];
pub const GRAY: Rgba = [128, 128, 128, 255];
pub const RED: Rgba = [255, 0, 0, 255];

/// `Main.OurFavoriteColor` (also `Colors.FancyUIFatButtonMouseOver`, which is that colour): a caller input.
pub type FavoriteColor = Rgba;

/// The `IComparable` order of the list items (`UIAchievementListItem.CompareTo`): a completed achievement sorts first, then by
/// `Id` ascending. The ids are unique, so the order is total and the result does not depend on the input order.
pub fn compare(a: &AchievementIn, b: &AchievementIn) -> i32 {
    if a.completed && !b.completed {
        return -1;
    }
    if !a.completed && b.completed {
        return 1;
    }
    a.id.cmp(&b.id) as i32
}

/// Text of the draw sizes the caller measures (`ChatManager.GetStringSize(font, text, scale, maxWidth)`): the caller owns the wrap.
/// `max_width` is `None` when vanilla's overload has no width.
pub type SizeFn<'a> = &'a dyn Fn(FontId, &str, [f32; 2], Option<f32>) -> [f32; 2];

/// `Utils.FormatWith` with the placeholder pairs (`{DisplayName}`, `{FullId}`): a plain replace of each `{Name}`, as the keys are
/// fixed in vanilla's wrappers.
pub fn format_with(text: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = text.to_string();
    for (k, v) in pairs {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// The localized strings the achievement screens show (`Language.GetText` values, resolved by the caller).
#[derive(Clone, Debug, PartialEq)]
pub struct AchievementTexts {
    /// `UI.Achievements` (the title) and `UI.Back` (the back button).
    pub title: String,
    pub back: String,
    /// `Achievements.SlayerCategory`, `CollectorCategory`, `ExplorerCategory`, `ChallengerCategory` (button order: 0 to 3),
    /// and `Achievements.NoCategory` (the fallback).
    pub categories: [String; 4],
    pub no_category: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(id: i32, completed: bool) -> AchievementIn {
        AchievementIn {
            id,
            name: format!("A{id}"),
            friendly_name: String::new(),
            description: String::new(),
            description_key: String::new(),
            category: Category::Slayer,
            completed,
            icon_index: 0,
            tracker: None,
        }
    }

    #[test]
    fn icon_cells_follow_the_eight_per_row_grid_and_the_locked_copy_moves_528_right() {
        assert_eq!(icon_frame(0), [0, 0, 64, 64]);
        assert_eq!(icon_frame(9), [66, 66, 64, 64]);
        assert_eq!(icon_frame(17), [66, 2 * 66, 64, 64]);
        assert_eq!(icon_frame_for(9, true), [66 + 528, 66, 64, 64]);
    }

    #[test]
    fn category_frames_take_the_column_of_the_category_in_a_four_wide_sheet() {
        assert_eq!(category_frame([128, 64], Category::Explorer), [64, 0, 32, 32]);
        assert_eq!(Category::None.value(), -1);
        assert_eq!(Category::Challenger.value(), 3);
    }

    #[test]
    fn completed_items_sort_first_then_by_id() {
        let mut v = vec![a(5, false), a(2, true), a(1, false), a(9, true)];
        v.sort_by(|x, y| if compare(x, y) < 0 { std::cmp::Ordering::Less } else if compare(x, y) > 0 { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Equal });
        let ids: Vec<i32> = v.iter().map(|x| x.id).collect();
        assert_eq!(ids, vec![2, 9, 1, 5]);
    }

    #[test]
    fn tracker_values_become_decimals_for_both_kinds() {
        assert_eq!(Tracker::Int { value: 3, max: 10 }.values(), (3.0, 10.0));
        assert_eq!(Tracker::Float { value: 0.5, max: 2.0 }.values(), (0.5, 2.0));
    }

    #[test]
    fn format_with_replaces_each_named_placeholder() {
        assert_eq!(format_with("{DisplayName} ({FullId}) wants in", &[("DisplayName", "Ann"), ("FullId", "x:1")]), "Ann (x:1) wants in");
    }

    #[test]
    fn colour_lerp_truncates_each_channel() {
        assert_eq!(lerp_color(GOLD, WHITE, 0.5), [255, 235, 127, 255]);
        assert_eq!(mul([33, 43, 79, 255], 0.8), [26, 34, 63, 204]);
    }
}
