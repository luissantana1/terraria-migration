//! `UIWorldListItem` and the logic of its base `AWorldListItem` (GameContent/UI/Elements/UIWorldListItem.cs 538 lines,
//! AWorldListItem.cs: `GetDifficulty`, `GetIcons`, `GetIconElement`, `UpdateGlitchAnimation`; plan 70, 8g3b): one saved world
//! in the world select list. A 96-high panel with the world icon (a cycling image, or the animated zenith icon), the play,
//! favourite, seed and rename buttons, the delete button, the hover label and the delete label, the "played before" and
//! "newly generated" icons, and its draw: the name (grey with the load status when the file did not load), the divider, and
//! the difficulty, size and created panels.
//!
//! Caller inputs (decision 128: the host reads the `.wld` files and sends the list): [`WorldIn`] per file (`id` is the
//! file path as an opaque key; every `WorldFileData` value the item reads, with the texts the host formats: the cropped name,
//! the seed text, the size name, the created date), [`WorldItemTexts`] (the vanilla language keys, resolved), [`WorldColors`]
//! and the screen's [`WorldItemContext`] (the active player's mode, `menuMultiplayer`, the English culture flag).
//!
//! Out events ([`WorldItemOut`], never performed here): `Play`, `Reject`, `ToggleFavorite`, `Rename`, `CopySeed`, `Delete`.
//! Sounds go to `ElementTree::sounds`. The handlers are [`handle_item`]; the screen is `world_select.rs`.
//!
//! The Steam cloud button is NOT built (decision 15b: `SocialAPI.Cloud` is null in 1.0): the seed, rename and delete buttons
//! sit at vanilla's x positions with the cloud button present (its 24 px gap stays, user decision 2026-12-16). The gamepad snap points are not ported
//! (decision 127). `AWorldListItem.GetIcon` (single icon, used by the creation preview) is 8g3c's, not built here.

use std::rc::Rc;

use trs_render::ui::{UiBatch, UiError};

use crate::character_list_item::{draw_inner_panel, LoadStatus, GRAY, WHITE};
use crate::draw::{color_mul, Assets, Tex};
use crate::input::MouseKind;
use crate::menu::MenuRandom;
use crate::style::StyleDimension as SD;
use crate::text;
use crate::textdraw::{TextFonts, TextInput};
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, Panel, Widget};

/// The seed flags of a world (`WorldFileData.ZenithWorld`, `DrunkWorld`, `ForTheWorthy`, `NotTheBees`, `Anniversary`,
/// `DontStarve`, `RemixWorld`, `NoTrapsWorld`, `SkyblockWorld`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldSeeds {
    pub zenith: bool,
    pub drunk: bool,
    pub for_the_worthy: bool,
    pub not_the_bees: bool,
    pub anniversary: bool,
    pub dont_starve: bool,
    pub remix: bool,
    pub no_traps: bool,
    pub skyblock: bool,
}

/// One saved world (`WorldFileData` as the UI reads it). Every value is the host's, read from the file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldIn {
    /// The file's path, an opaque key the out events carry back (decision 128).
    pub id: String,
    /// `Name` (the sort key and the rename box's text, `GetWorldName()`).
    pub name: String,
    /// `GetWorldName(allowCropping: true)`: the name the item draws.
    pub display_name: String,
    /// `GetFileName()`, the tie-break of the sorts.
    pub file_name: String,
    /// `IsFavorite`.
    pub is_favorite: bool,
    /// `LastPlayed` as .NET ticks; larger is more recent.
    pub last_played: i64,
    /// `GameMode`: 0 normal, 1 expert, 2 master, 3 creative.
    pub game_mode: i32,
    pub seeds: WorldSeeds,
    /// `IsHardMode`, `HasCorruption`, `DefeatedMoonlord`.
    pub is_hard_mode: bool,
    pub has_corruption: bool,
    pub defeated_moonlord: bool,
    /// `WorldGeneratorVersion != 0` (the seed button exists).
    pub has_seed: bool,
    /// `GetFullSeedText()` and `GetFullSeedText(allowCropping: true)`.
    pub seed_text: String,
    pub seed_text_cropped: String,
    /// `WorldSizeName`.
    pub size_name: String,
    /// The `{0}` of `UI.WorldCreatedFormat`: `CreationTime.ToString("d MMMM yyyy")` (English) or `ToShortDateString()`.
    pub created_text: String,
    /// `LoadStatus` (`IsValid` is `Ok`), with the failed status's name resolved by the caller (`StatusID.Search.GetName`).
    pub load_status: LoadStatus,
    /// `WorldMap.TryGetMapPath(ActivePlayerFileData, file, ...)`: the active player has a map of this world.
    pub played_by_active_player: bool,
}

/// The texts of the item (vanilla's `Language.GetTextValue` keys, a caller value). Formats carry `{0}`.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldItemTexts {
    pub play: String,
    pub favorite: String,
    pub unfavorite: String,
    pub rename: String,
    pub delete: String,
    pub cannot_delete_favorited: String,
    /// `UI.CopySeed` (`{0}` the cropped seed text), `UI.SeedCopied`.
    pub copy_seed: String,
    pub seed_copied: String,
    /// `UI.WorldNewlyGenerated`, `UI.WorldHasBeenPlayed`.
    pub newly_generated: String,
    pub has_been_played: String,
    /// `UI.Normal`, `UI.Expert`, `UI.Master`, `UI.Legendary`, `UI.Creative`.
    pub normal: String,
    pub expert: String,
    pub master: String,
    pub legendary: String,
    pub creative: String,
    /// `UI.WorldSizeFormat` and `UI.WorldCreatedFormat`.
    pub size_format: String,
    pub created_format: String,
    /// `UI.WorldCannotBeLoadedBecauseItHasAnInvalidGameMode`, `UI.PlayerIsCreativeAndWorldIsNotCreative`,
    /// `UI.PlayerIsNotCreativeAndWorldIsCreative`.
    pub invalid_game_mode: String,
    pub player_creative_world_not: String,
    pub player_not_creative_world_is: String,
}

/// `Main.mcColor`, `hcColor`, `creativeModeColor`, `legendaryModeColor`, as the caller resolves them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldColors {
    pub expert: [u8; 4],
    pub master: [u8; 4],
    pub creative: [u8; 4],
    pub legendary: [u8; 4],
}

/// What the screen gives every item.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldItemContext {
    pub texts: WorldItemTexts,
    pub colors: WorldColors,
    /// `GameCulture.FromCultureName(English).IsActive` (the size and the created panels are 40 wider when it is not).
    pub english: bool,
    /// `Main.ActivePlayerFileData.Player.difficulty == 3`.
    pub active_player_creative: bool,
    /// `Main.menuMultiplayer`.
    pub menu_multiplayer: bool,
}

/// The out events of an item (the host performs them).
#[derive(Clone, Debug, PartialEq)]
pub enum WorldItemOut {
    /// `PlayGame`: `_data.SetAsActive()`, sound 10, `clrInput`, `GetInputText("")`, `Main.menuMode = menu_mode` (30 for
    /// multiplayer, else 10), and `WorldGen.playWorld()` when `play_world` (not multiplayer).
    Play { id: String, menu_mode: i32, play_world: bool },
    /// `TryMovingToRejectionMenuIfNeeded`: sound 10, `Main.statusText = status_text`, `Main.menuMode = 1000000`.
    Reject { status_text: String },
    /// `_data.ToggleFavorite()` (the host writes the file); `favorite` is the new value.
    ToggleFavorite { id: String, favorite: bool },
    /// `RenameButtonClick`: the text box opens on `current_name` (title `Lang.menu[48]`, empty allowed, 27 characters); its
    /// result is trimmed, `Main.menuMode = 10` and `_data.Rename(name)`; its back is `Main.GoToWorldSelect()`.
    Rename { id: String, current_name: String },
    /// `Platform.Get<IClipboard>().Value = _data.GetFullSeedText()`.
    CopySeed { text: String },
    /// `DeleteButtonClick`: `Main.selectedWorld = index of the file`, `Main.menuMode = 9` (sound 10).
    Delete { id: String },
}

/// `AWorldListItem.GetDifficulty`: the text and the colour of the difficulty panel.
pub fn get_difficulty(w: &WorldIn, texts: &WorldItemTexts, colors: &WorldColors) -> (String, [u8; 4]) {
    if w.game_mode == 3 {
        return (texts.creative.clone(), colors.creative);
    }
    let mut num = 1;
    match w.game_mode {
        1 => num = 2,
        2 => num = 3,
        _ => {}
    }
    if w.seeds.for_the_worthy {
        num += 1;
    }
    match num {
        2 => (texts.expert.clone(), colors.expert),
        3 => (texts.master.clone(), colors.master),
        4 => (texts.legendary.clone(), colors.legendary),
        _ => (texts.normal.clone(), WHITE),
    }
}

/// `GetSeedIcon(seed, hardmodeVariants, evilVariants)`: `Images/UI/Icon` + `Hallow` + `Corruption` or `Crimson` + the seed.
fn seed_icon(w: &WorldIn, seed: &str, hardmode: bool, evil: bool) -> String {
    let mut t = String::from("Images/UI/Icon");
    if hardmode && w.is_hard_mode {
        t.push_str("Hallow");
    }
    if evil {
        t.push_str(if w.has_corruption { "Corruption" } else { "Crimson" });
    }
    t.push_str(seed);
    t
}

/// `AWorldListItem.GetIcon` (8g3c): the single icon, the first match of vanilla's chain (zenith, drunk, for the worthy, not the
/// bees, anniversary, don't starve, remix, no traps, skyblock), or the plain icon. Unlike [`get_icons`] it starts with the
/// zenith world's `Everything` (hardmode variants, no evil variants).
pub fn get_icon(w: &WorldIn) -> String {
    let s = &w.seeds;
    if s.zenith {
        return seed_icon(w, "Everything", true, false);
    }
    if s.drunk {
        return seed_icon(w, "CorruptionCrimson", true, false);
    }
    if s.for_the_worthy {
        return seed_icon(w, "FTW", true, true);
    }
    if s.not_the_bees {
        return seed_icon(w, "NotTheBees", true, true);
    }
    if s.anniversary {
        return seed_icon(w, "Anniversary", true, true);
    }
    if s.dont_starve {
        return seed_icon(w, "DontStarve", true, true);
    }
    if s.remix {
        return seed_icon(w, "Remix", true, true);
    }
    if s.no_traps {
        return seed_icon(w, "Traps", true, true);
    }
    if s.skyblock {
        return seed_icon(w, "Skyblock", false, false);
    }
    seed_icon(w, "", true, true)
}

/// `AWorldListItem.GetIcons`: one icon per seed flag in vanilla's order, or the plain icon when there is none.
pub fn get_icons(w: &WorldIn) -> Vec<String> {
    let mut list = Vec::new();
    if w.seeds.drunk {
        list.push(seed_icon(w, "CorruptionCrimson", true, false));
    }
    if w.seeds.for_the_worthy {
        list.push(seed_icon(w, "FTW", true, true));
    }
    if w.seeds.not_the_bees {
        list.push(seed_icon(w, "NotTheBees", true, true));
    }
    if w.seeds.anniversary {
        list.push(seed_icon(w, "Anniversary", true, true));
    }
    if w.seeds.dont_starve {
        list.push(seed_icon(w, "DontStarve", true, true));
    }
    if w.seeds.remix {
        list.push(seed_icon(w, "Remix", true, true));
    }
    if w.seeds.no_traps {
        list.push(seed_icon(w, "Traps", true, true));
    }
    if w.seeds.skyblock {
        list.push(seed_icon(w, "Skyblock", false, false));
    }
    if list.is_empty() {
        list.push(seed_icon(w, "", true, true));
    }
    list
}

/// `Color.Lerp(a, b, amount)` per channel, truncated (decision 98; see `difficulty_button.rs`).
fn lerp(a: [u8; 4], b: [u8; 4], amount: f32) -> [u8; 4] {
    let mut out = [0u8; 4];
    for i in 0..4 {
        let v = a[i] as f32 + (b[i] as f32 - a[i] as f32) * amount;
        out[i] = v.clamp(0.0, 255.0) as u8;
    }
    out
}

/// `SetColorsToHovered`: the background and the border (a world that cannot be played is greyed).
pub fn hovered_colors(can_be_played: bool) -> ([u8; 4], [u8; 4]) {
    let mut bg = [73, 94, 171, 255];
    let mut border = [89, 116, 213, 255];
    if !can_be_played {
        border = color_mul([150, 150, 150, 255], 1.0);
        bg = color_mul(lerp(bg, [120, 120, 120, 255], 0.5), 1.0);
    }
    (bg, border)
}

/// `SetColorsToNotHovered`.
pub fn not_hovered_colors(can_be_played: bool) -> ([u8; 4], [u8; 4]) {
    let mut bg = color_mul([63, 82, 151, 255], 0.7);
    let mut border = color_mul([89, 116, 213, 255], 0.7);
    if !can_be_played {
        border = color_mul([127, 127, 127, 255], 0.7);
        bg = color_mul(lerp([63, 82, 151, 255], [80, 80, 80, 255], 0.5), 0.7);
    }
    (bg, border)
}

/// The item's height (`Height.Set(96)`) and padding (`SetPadding(6)`).
pub const ITEM_HEIGHT: f32 = 96.0;
pub const ITEM_PADDING: f32 = 6.0;

/// The zenith icon's glitch animation (`_glitchFrameCounter`, `_glitchFrame`, `_glitchVariation`): client UI-only state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glitch {
    pub counter: i32,
    pub frame: i32,
    pub variation: i32,
}

/// The item's draw state and its nodes (the screen reads the nodes for the clicks, the labels and the favourite).
#[derive(Clone, Debug)]
pub struct WorldListItem {
    pub panel: Panel,
    pub fonts: Rc<TextFonts>,
    /// `_orderInList`: the `CompareTo` key.
    pub order: i32,
    pub id: String,
    /// `_canBePlayed`.
    pub can_be_played: bool,
    /// `_data.IsValid` and the world's `GameMode` (the play gate).
    pub is_valid: bool,
    pub game_mode: i32,
    /// The favourite flag as shown (`_data.IsFavorite`; flipped on the click).
    pub is_favorite: bool,
    /// `GetWorldName()`, the rename box's text.
    pub name: String,
    pub seed_text: String,
    pub seed_text_cropped: String,
    pub icon: NodeId,
    pub play: NodeId,
    pub favorite: NodeId,
    pub seed: Option<NodeId>,
    pub rename: NodeId,
    pub delete: NodeId,
    pub label: NodeId,
    pub delete_label: NodeId,
    pub played_icon: Option<NodeId>,
    pub new_icon: Option<NodeId>,
    /// The zenith icon is the animated one.
    pub zenith: bool,
    pub glitch: Glitch,
    /// What `DrawSelf` shows.
    pub shown_name: String,
    pub name_color: [u8; 4],
    pub difficulty_text: String,
    pub difficulty_color: [u8; 4],
    pub size_text: String,
    pub created_text: String,
    pub english: bool,
    pub divider: Tex,
    pub inner_panel: Tex,
}

impl WorldListItem {
    /// `DrawSelf`: the base panel, the name, the divider and the three inner panels (100, 150 (190), the rest of the row).
    pub fn draw_self(&self, id: NodeId, tree: &ElementTree, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
        let dims = tree.dimensions(id);
        self.panel.draw_self(dims, batch)?;
        let inner = tree.inner_dimensions(id);
        let wd = tree.dimensions(self.icon);
        let num = wd.x + wd.width;
        text::draw_border_small(&self.fonts, &self.shown_name, [num + 6.0, wd.y - 2.0], self.name_color, 1.0, input, batch)?;
        let w = dims.x + dims.width - num;
        let d = self.divider;
        batch.draw_rect(d.id, d.size, None, [num as i32, (inner.y + 21.0) as i32, (w / 8.0 * d.size[0] as f32) as i32, d.size[1] as i32], WHITE)?;
        let mut v = [num + 6.0, inner.y + 29.0];
        let num2 = 100.0;
        draw_inner_panel(self.inner_panel, batch, v[0], v[1], num2)?;
        let x = text::measure_small(&self.fonts, &self.difficulty_text, 1.0)[0];
        text::draw_border_small(&self.fonts, &self.difficulty_text, [v[0] + (num2 * 0.5 - x * 0.5), v[1] + 3.0], self.difficulty_color, 1.0, input, batch)?;
        v[0] += num2 + 5.0;
        let num3 = if self.english { 150.0 } else { 190.0 };
        draw_inner_panel(self.inner_panel, batch, v[0], v[1], num3)?;
        let x3 = text::measure_small(&self.fonts, &self.size_text, 1.0)[0];
        text::draw_border_small(&self.fonts, &self.size_text, [v[0] + (num3 * 0.5 - x3 * 0.5), v[1] + 3.0], WHITE, 1.0, input, batch)?;
        v[0] += num3 + 5.0;
        let num4 = inner.x + inner.width - v[0];
        draw_inner_panel(self.inner_panel, batch, v[0], v[1], num4)?;
        let x5 = text::measure_small(&self.fonts, &self.created_text, 1.0)[0];
        text::draw_border_small(&self.fonts, &self.created_text, [v[0] + (num4 * 0.5 - x5 * 0.5), v[1] + 3.0], WHITE, 1.0, input, batch)?;
        Ok(())
    }
}

/// `{0}` of a localized format.
pub fn format1(format: &str, arg: &str) -> String {
    format.replace("{0}", arg)
}

fn image_button(tree: &mut ElementTree, assets: &Assets, texture: &str) -> NodeId {
    widgets::new_image_button(tree, assets, texture, None)
}

fn place_bottom(tree: &mut ElementTree, id: NodeId, left: f32) {
    let e = tree.get_mut(id);
    e.v_align = 1.0;
    e.left = SD::new(left, 0.0);
}

/// The favourite button's texture and visibility (`SetImage` and `SetVisibility(1, on ? 0.8 : 0.4)`).
pub fn set_favorite_look(tree: &mut ElementTree, assets: &Assets, button: NodeId, favorite: bool) {
    crate::character_list_item::set_favorite_look(tree, assets, button, favorite);
}

/// A `UIImage` with the item's icon options (`ImageScale` .75, `UseTextureSizeForOrigin` false, right aligned, `Top` -6).
fn corner_icon(tree: &mut ElementTree, assets: &Assets, texture: &str, left: f32) -> NodeId {
    let id = widgets::new_image(tree, assets, texture);
    if let Widget::Image(i) = &mut tree.get_mut(id).widget {
        i.image_scale = 0.75;
        i.use_texture_size_for_origin = false;
    }
    let e = tree.get_mut(id);
    e.h_align = 1.0;
    e.left = SD::new(left, 0.0);
    e.top = SD::new(-6.0, 0.0);
    e.listens |= MouseKind::MouseOver.bit() | MouseKind::MouseOut.bit();
    id
}

/// Builds one list item (`new UIWorldListItem(data, orderInList, canBePlayed, hasBeenPlayedByActivePlayer, isNewlyGenerated)`)
/// with its children in vanilla's append order. The handlers are [`handle_item`]; the listens bits are set here.
pub fn build_item(tree: &mut ElementTree, assets: &Assets, w: &WorldIn, order: i32, can_be_played: bool, played: bool, newly: bool, ctx: &WorldItemContext) -> NodeId {
    let fonts = assets.fonts();
    let mut panel = widgets::make_panel(assets, None);
    let (bg, border) = not_hovered_colors(can_be_played);
    panel.background_color = bg;
    panel.border_color = border;
    let id = widgets::new_widget(tree, "UIWorldListItem", Widget::Plain);
    let is_fav = w.is_favorite;
    // The icon (`GetIconElement`): the animated zenith icon, or the cycling image of `GetIcons`, at left 4.
    let zenith = w.seeds.zenith;
    let icon = if zenith {
        let tex = assets.get("Images/UI/IconEverythingAnimated");
        let frame = [0, 0, (tex.size[0] / 7) as i32, (tex.size[1] / 16) as i32];
        widgets::new_image_framed(tree, assets, "Images/UI/IconEverythingAnimated", frame)
    } else {
        let names = get_icons(w);
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        widgets::new_cycling_image(tree, assets, &refs)
    };
    tree.get_mut(icon).left = SD::new(4.0, 0.0);
    tree.get_mut(icon).listens |= MouseKind::LeftDoubleClick.bit();
    if w.defeated_moonlord {
        let e = widgets::new_image(tree, assets, "Images/UI/IconCompletion");
        {
            let n = tree.get_mut(e);
            n.h_align = 0.5;
            n.v_align = 0.5;
            n.top = SD::new(-10.0, 0.0);
            n.left = SD::new(-3.0, 0.0);
            n.ignores_mouse = true;
        }
        tree.append(icon, e);
    }
    if get_icons(w).len() >= 2 && !zenith {
        let e = widgets::new_image(tree, assets, "Images/UI/IconMixedSeed");
        {
            let n = tree.get_mut(e);
            n.h_align = 0.0;
            n.v_align = 1.0;
            n.top = SD::new(0.0, 0.0);
            n.left = SD::new(0.0, 0.0);
        }
        tree.append(icon, e);
    }
    let mut num = 4.0f32;
    let play = image_button(tree, assets, "Images/UI/ButtonPlay");
    place_bottom(tree, play, num);
    num += 24.0;
    let favorite = image_button(tree, assets, if is_fav { "Images/UI/ButtonFavoriteActive" } else { "Images/UI/ButtonFavoriteInactive" });
    place_bottom(tree, favorite, num);
    if let Widget::ImageButton(b) = &mut tree.get_mut(favorite).widget {
        b.visibility_active = 1.0;
        b.visibility_inactive = if is_fav { 0.8 } else { 0.4 };
    }
    num += 24.0;
    // No cloud button (`SocialAPI.Cloud` is null in 1.0), but its 24 px gap stays (user decision 2026-12-16).
    num += 24.0;
    let seed = if w.has_seed {
        let b = image_button(tree, assets, "Images/UI/ButtonSeed");
        place_bottom(tree, b, num);
        num += 24.0;
        Some(b)
    } else {
        None
    };
    let rename = image_button(tree, assets, "Images/UI/ButtonRename");
    place_bottom(tree, rename, num);
    num += 24.0;
    let delete = image_button(tree, assets, "Images/UI/ButtonDelete");
    {
        let e = tree.get_mut(delete);
        e.v_align = 1.0;
        e.h_align = 1.0;
    }
    num += 4.0;
    let label = text::new_ui_text(tree, assets, "", 1.0, false);
    {
        let e = tree.get_mut(label);
        e.v_align = 1.0;
        e.left = SD::new(num, 0.0);
        e.top = SD::new(-3.0, 0.0);
    }
    let delete_label = text::new_ui_text(tree, assets, "", 1.0, false);
    {
        let e = tree.get_mut(delete_label);
        e.v_align = 1.0;
        e.h_align = 1.0;
        e.left = SD::new(-30.0, 0.0);
        e.top = SD::new(-3.0, 0.0);
    }
    let mut num2 = 0.0f32;
    let played_icon = if played {
        let i = corner_icon(tree, assets, "Images/UI/IconPlayedBefore", num2);
        num2 -= 24.0;
        Some(i)
    } else {
        None
    };
    let new_icon = if newly {
        let i = corner_icon(tree, assets, "Images/UI/IconNewlyGenerated", num2 - 2.0);
        Some(i)
    } else {
        None
    };

    let (difficulty_text, difficulty_color) = get_difficulty(w, &ctx.texts, &ctx.colors);
    let valid = w.load_status == LoadStatus::Ok;
    let (shown_name, name_color) = match &w.load_status {
        LoadStatus::Ok => (w.display_name.clone(), WHITE),
        LoadStatus::Failed(status) => (format!("({}) {}", status, w.display_name), GRAY),
    };
    let item = WorldListItem {
        panel,
        fonts,
        order,
        id: w.id.clone(),
        can_be_played,
        is_valid: valid,
        game_mode: w.game_mode,
        is_favorite: is_fav,
        name: w.name.clone(),
        seed_text: w.seed_text.clone(),
        seed_text_cropped: w.seed_text_cropped.clone(),
        icon,
        play,
        favorite,
        seed,
        rename,
        delete,
        label,
        delete_label,
        played_icon,
        new_icon,
        zenith,
        glitch: Glitch::default(),
        shown_name,
        name_color,
        difficulty_text,
        difficulty_color,
        size_text: format1(&ctx.texts.size_format, &w.size_name),
        created_text: format1(&ctx.texts.created_format, &w.created_text),
        english: ctx.english,
        divider: assets.get("Images/UI/Divider"),
        inner_panel: assets.get("Images/UI/InnerPanelBackground"),
    };
    tree.get_mut(id).widget = Widget::WorldListItem(item);
    tree.set_padding(id, ITEM_PADDING);
    {
        let e = tree.get_mut(id);
        e.height = SD::new(ITEM_HEIGHT, 0.0);
        e.width = SD::new(0.0, 1.0);
    }
    tree.append(id, icon);
    for child in [play, favorite] {
        tree.append(id, child);
    }
    if let Some(s) = seed {
        tree.append(id, s);
    }
    for child in [rename, delete, label, delete_label] {
        tree.append(id, child);
    }
    for child in [played_icon, new_icon].into_iter().flatten() {
        tree.append(id, child);
    }
    for k in [MouseKind::LeftDoubleClick, MouseKind::MouseOver, MouseKind::MouseOut] {
        tree.get_mut(id).listens |= k.bit();
    }
    let all = MouseKind::LeftClick.bit() | MouseKind::MouseOver.bit() | MouseKind::MouseOut.bit();
    for b in [play, favorite, rename].into_iter().chain(seed) {
        tree.get_mut(b).listens |= all;
    }
    if !is_fav {
        tree.get_mut(delete).listens |= MouseKind::LeftClick.bit();
    }
    tree.get_mut(delete).listens |= MouseKind::MouseOver.bit() | MouseKind::MouseOut.bit();
    id
}

/// The item's data of a node.
pub fn data(tree: &ElementTree, id: NodeId) -> Option<&WorldListItem> {
    match &tree.get(id).widget {
        Widget::WorldListItem(i) => Some(i),
        _ => None,
    }
}

fn data_mut(tree: &mut ElementTree, id: NodeId) -> &mut WorldListItem {
    match &mut tree.get_mut(id).widget {
        Widget::WorldListItem(i) => i,
        _ => panic!("not a world list item"),
    }
}

/// The item a node belongs to: the node itself, or its parent when the node is one of the item's children (the icon's own
/// children, the two overlay images, belong to the icon and bubble through it).
pub fn item_of(tree: &ElementTree, id: NodeId) -> Option<NodeId> {
    let mut cur = Some(id);
    while let Some(c) = cur {
        if data(tree, c).is_some() {
            return Some(c);
        }
        cur = tree.get(c).parent;
    }
    None
}

/// `AWorldListItem.UpdateGlitchAnimation`, the zenith icon's `OnUpdate`: the frame counter, the frame, the variation, and the
/// frame rectangle (`SetFrame(7, 16, variation, frame, 0, 0)`). The draws come from the caller's random stream.
pub fn update_glitch(tree: &mut ElementTree, id: NodeId, rng: &mut dyn MenuRandom) {
    let (icon, mut g) = match data(tree, id) {
        Some(d) if d.zenith => (d.icon, d.glitch),
        _ => return,
    };
    let (mut min, mut num) = (3, 3);
    if g.frame == 0 {
        min = 15;
        num = 120;
    }
    g.counter += 1;
    if g.counter >= rng.next_range(min, num + 1) {
        g.counter = 0;
        g.frame = (g.frame + 1) % 16;
        if (g.frame == 4 || g.frame == 8 || g.frame == 12) && rng.next_max(3) == 0 {
            g.variation = rng.next_max(7);
        }
    }
    data_mut(tree, id).glitch = g;
    if let Widget::ImageFramed(f) = &mut tree.get_mut(icon).widget {
        let (w, h) = (f.texture.size[0] as i32 / 7, f.texture.size[1] as i32 / 16);
        f.frame = [w * g.variation, h * g.frame, w, h];
    }
}

/// `TryMovingToRejectionMenuIfNeeded`: the status text of a refused world, or `None`.
fn rejection(item: &WorldListItem, ctx: &WorldItemContext) -> Option<String> {
    if !(0..4).contains(&item.game_mode) {
        return Some(ctx.texts.invalid_game_mode.clone());
    }
    let world_creative = item.game_mode == 3;
    if ctx.active_player_creative && !world_creative {
        return Some(ctx.texts.player_creative_world_not.clone());
    }
    if !ctx.active_player_creative && world_creative {
        return Some(ctx.texts.player_not_creative_world_is.clone());
    }
    None
}

fn set_label(tree: &mut ElementTree, node: NodeId, text_value: &str) {
    text::ui_text_set_text(tree, node, text_value);
}

/// The item's mouse handlers for one event of the screen's dispatch (`l` the listening element, `t` the target). Returns true
/// when the list order must be refreshed (`uList.UpdateOrder()` after a favourite toggle or a rename click).
pub fn handle_item(tree: &mut ElementTree, assets: &Assets, item: NodeId, l: NodeId, t: NodeId, k: MouseKind, ctx: &WorldItemContext, out: &mut Vec<WorldItemOut>) -> bool {
    let d = data(tree, item).expect("an item").clone();
    let texts = &ctx.texts;
    match k {
        // `PlayGame`: the double click on the item or its icon, and the play button's click (`listeningElement == evt.Target`).
        MouseKind::LeftDoubleClick if l == t && (l == item || l == d.icon) => play(tree, &d, ctx, out),
        MouseKind::LeftClick if l == d.play && t == d.play => play(tree, &d, ctx, out),
        // `MouseOver` and `MouseOut` overrides: they run for every event that bubbles through the item.
        MouseKind::MouseOver if l == item => {
            let (bg, border) = hovered_colors(d.can_be_played);
            let it = data_mut(tree, item);
            it.panel.background_color = bg;
            it.panel.border_color = border;
        }
        MouseKind::MouseOut if l == item => {
            let (bg, border) = not_hovered_colors(d.can_be_played);
            let it = data_mut(tree, item);
            it.panel.background_color = bg;
            it.panel.border_color = border;
        }
        // `FavoriteButtonClick`: the flag flips (the host writes the file), the look, the label and the delete listener follow.
        MouseKind::LeftClick if l == d.favorite => {
            let now = !d.is_favorite;
            data_mut(tree, item).is_favorite = now;
            set_favorite_look(tree, assets, d.favorite, now);
            let label = if now { &texts.unfavorite } else { &texts.favorite };
            set_label(tree, d.label, label);
            if now {
                tree.get_mut(d.delete).listens &= !MouseKind::LeftClick.bit();
            } else {
                tree.get_mut(d.delete).listens |= MouseKind::LeftClick.bit();
            }
            out.push(WorldItemOut::ToggleFavorite { id: d.id.clone(), favorite: now });
            return true;
        }
        // `RenameButtonClick`: the sound, then the rename (the box is the host's, decision 127), then `UpdateOrder`.
        MouseKind::LeftClick if l == d.rename => {
            tree.sounds.push(10);
            out.push(WorldItemOut::Rename { id: d.id.clone(), current_name: d.name.clone() });
            return true;
        }
        MouseKind::LeftClick if Some(l) == d.seed => {
            out.push(WorldItemOut::CopySeed { text: d.seed_text.clone() });
            set_label(tree, d.label, &texts.seed_copied);
        }
        // `DeleteButtonClick` (the listener is absent on a favourite).
        MouseKind::LeftClick if l == d.delete => {
            tree.sounds.push(10);
            out.push(WorldItemOut::Delete { id: d.id.clone() });
        }
        MouseKind::MouseOver if l == d.play => set_label(tree, d.label, &texts.play),
        MouseKind::MouseOver if l == d.favorite => {
            let s = if d.is_favorite { &texts.unfavorite } else { &texts.favorite };
            set_label(tree, d.label, s);
        }
        MouseKind::MouseOver if Some(l) == d.seed => {
            let s = format1(&texts.copy_seed, &d.seed_text_cropped);
            set_label(tree, d.label, &s);
        }
        MouseKind::MouseOver if l == d.rename => set_label(tree, d.label, &texts.rename),
        MouseKind::MouseOver if l == d.delete => {
            let s = if d.is_favorite { &texts.cannot_delete_favorited } else { &texts.delete };
            set_label(tree, d.delete_label, s);
        }
        MouseKind::MouseOver if Some(l) == d.new_icon => set_label(tree, d.delete_label, &texts.newly_generated),
        MouseKind::MouseOver if Some(l) == d.played_icon => set_label(tree, d.delete_label, &texts.has_been_played),
        MouseKind::MouseOut if l == d.play || l == d.favorite || l == d.rename || Some(l) == d.seed => set_label(tree, d.label, ""),
        MouseKind::MouseOut if l == d.delete || Some(l) == d.new_icon || Some(l) == d.played_icon => set_label(tree, d.delete_label, ""),
        _ => {}
    }
    false
}

/// `PlayGame` (C# 247-270 in the original numbering): only a valid world that passes the rejection rules plays.
fn play(tree: &mut ElementTree, d: &WorldListItem, ctx: &WorldItemContext, out: &mut Vec<WorldItemOut>) {
    if !d.is_valid {
        return;
    }
    if let Some(status_text) = rejection(d, ctx) {
        tree.sounds.push(10);
        out.push(WorldItemOut::Reject { status_text });
        return;
    }
    tree.sounds.push(10);
    // `menuMultiplayer && SocialAPI.Network != null` is never true here (no Steam, decision 15b).
    let menu_mode = if ctx.menu_multiplayer { 30 } else { 10 };
    out.push(WorldItemOut::Play { id: d.id.clone(), menu_mode, play_world: !ctx.menu_multiplayer });
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::character_list_item::test_support::test_assets;

    pub(crate) fn world_assets() -> Assets {
        let mut a = test_assets();
        for (n, w, h) in [
            ("Images/UI/ButtonSeed", 22, 22),
            ("Images/UI/IconPlayedBefore", 32, 32),
            ("Images/UI/IconNewlyGenerated", 32, 32),
            ("Images/UI/IconCompletion", 32, 32),
            ("Images/UI/IconMixedSeed", 32, 32),
            ("Images/UI/IconEverythingAnimated", 224, 512),
            ("Images/UI/IconCorruption", 64, 64),
            ("Images/UI/IconCrimson", 64, 64),
            ("Images/UI/IconHallowCorruption", 64, 64),
            ("Images/UI/IconHallowCrimson", 64, 64),
            ("Images/UI/IconCorruptionCrimson", 64, 64),
            ("Images/UI/IconHallowCorruptionCrimson", 64, 64),
            ("Images/UI/IconHallowCorruptionFTW", 64, 64),
            ("Images/UI/IconCorruptionFTW", 64, 64),
            ("Images/UI/IconCorruptionRemix", 64, 64),
            ("Images/UI/IconSkyblock", 64, 64),
            ("Images/UI/IconHallowCorruptionTraps", 64, 64),
            ("Images/UI/IconCorruptionTraps", 64, 64),
        ] {
            a.add(n, w, h);
        }
        a
    }

    pub(crate) fn texts() -> WorldItemTexts {
        WorldItemTexts {
            play: "Play".into(),
            favorite: "Favorite".into(),
            unfavorite: "Unfavorite".into(),
            rename: "Rename".into(),
            delete: "Delete".into(),
            cannot_delete_favorited: "Cannot delete".into(),
            copy_seed: "Copy seed {0}".into(),
            seed_copied: "Seed copied".into(),
            newly_generated: "Newly generated".into(),
            has_been_played: "Played".into(),
            normal: "Normal".into(),
            expert: "Expert".into(),
            master: "Master".into(),
            legendary: "Legendary".into(),
            creative: "Creative".into(),
            size_format: "{0} World".into(),
            created_format: "Created: {0}".into(),
            invalid_game_mode: "Invalid mode".into(),
            player_creative_world_not: "Creative player, normal world".into(),
            player_not_creative_world_is: "Normal player, creative world".into(),
        }
    }

    pub(crate) fn colors() -> WorldColors {
        WorldColors { expert: [255, 153, 0, 255], master: [255, 38, 25, 255], creative: [255, 120, 187, 255], legendary: [50, 205, 50, 255] }
    }

    pub(crate) fn ctx() -> WorldItemContext {
        WorldItemContext { texts: texts(), colors: colors(), english: true, active_player_creative: false, menu_multiplayer: false }
    }

    pub(crate) fn world(id: &str, name: &str) -> WorldIn {
        WorldIn {
            id: id.into(),
            name: name.into(),
            display_name: name.into(),
            file_name: format!("{id}.wld"),
            is_favorite: false,
            last_played: 0,
            game_mode: 0,
            seeds: WorldSeeds::default(),
            is_hard_mode: false,
            has_corruption: true,
            defeated_moonlord: false,
            has_seed: true,
            seed_text: "1234567".into(),
            seed_text_cropped: "1234567".into(),
            size_name: "Small".into(),
            created_text: "1 January 2020".into(),
            load_status: LoadStatus::Ok,
            played_by_active_player: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::draw::DrawInput;

    struct Seq(Vec<i32>, usize);
    impl MenuRandom for Seq {
        fn next_max(&mut self, _max: i32) -> i32 {
            self.next_range(0, 0)
        }
        fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
            let v = self.0[self.1 % self.0.len()];
            self.1 += 1;
            v
        }
    }

    fn one(w: &WorldIn, can: bool, played: bool, newly: bool, c: &WorldItemContext) -> (ElementTree, NodeId, NodeId, Assets) {
        let assets = world_assets();
        let mut tree = ElementTree::new([800.0, 600.0], 1.0);
        let root = tree.new_state("root");
        let item = build_item(&mut tree, &assets, w, 3, can, played, newly, c);
        tree.append(root, item);
        tree.recalculate(root);
        (tree, root, item, assets)
    }

    #[test]
    fn difficulty_and_icons_follow_the_vanilla_rules() {
        let t = texts();
        let c = colors();
        let mut w = world("a", "A");
        assert_eq!(get_difficulty(&w, &t, &c), ("Normal".to_string(), WHITE));
        w.game_mode = 1;
        assert_eq!(get_difficulty(&w, &t, &c), ("Expert".to_string(), c.expert));
        w.game_mode = 2;
        assert_eq!(get_difficulty(&w, &t, &c), ("Master".to_string(), c.master));
        w.seeds.for_the_worthy = true;
        assert_eq!(get_difficulty(&w, &t, &c), ("Legendary".to_string(), c.legendary));
        w.game_mode = 0;
        assert_eq!(get_difficulty(&w, &t, &c), ("Expert".to_string(), c.expert));
        w.game_mode = 3;
        assert_eq!(get_difficulty(&w, &t, &c), ("Creative".to_string(), c.creative));
        // The icons: the plain one, then one per flag.
        let mut w = world("a", "A");
        assert_eq!(get_icons(&w), vec!["Images/UI/IconCorruption"]);
        w.is_hard_mode = true;
        w.has_corruption = false;
        assert_eq!(get_icons(&w), vec!["Images/UI/IconHallowCrimson"]);
        w.seeds.drunk = true;
        w.seeds.remix = true;
        w.seeds.skyblock = true;
        assert_eq!(get_icons(&w), vec!["Images/UI/IconHallowCorruptionCrimson", "Images/UI/IconHallowCrimsonRemix", "Images/UI/IconSkyblock"]);
    }

    #[test]
    fn get_icon_is_the_first_match_of_the_seed_chain() {
        let mut w = world("a", "A");
        assert_eq!(get_icon(&w), "Images/UI/IconCorruption");
        w.is_hard_mode = true;
        w.has_corruption = false;
        assert_eq!(get_icon(&w), "Images/UI/IconHallowCrimson");
        w.seeds.skyblock = true;
        assert_eq!(get_icon(&w), "Images/UI/IconSkyblock");
        w.seeds.remix = true;
        assert_eq!(get_icon(&w), "Images/UI/IconHallowCrimsonRemix");
        w.seeds.for_the_worthy = true;
        assert_eq!(get_icon(&w), "Images/UI/IconHallowCrimsonFTW");
        w.seeds.drunk = true;
        assert_eq!(get_icon(&w), "Images/UI/IconHallowCorruptionCrimson");
        w.seeds.zenith = true;
        assert_eq!(get_icon(&w), "Images/UI/IconHallowEverything");
        w.is_hard_mode = false;
        assert_eq!(get_icon(&w), "Images/UI/IconEverything");
    }

    #[test]
    fn the_item_has_its_buttons_where_vanilla_puts_them() {
        let w = world("a", "A");
        let (tree, _, item, _) = one(&w, true, true, true, &ctx());
        let d = data(&tree, item).unwrap();
        assert_eq!(tree.get(d.play).left.pixels, 4.0);
        assert_eq!(tree.get(d.favorite).left.pixels, 28.0);
        assert_eq!(tree.get(d.seed.unwrap()).left.pixels, 76.0);
        assert_eq!(tree.get(d.rename).left.pixels, 100.0);
        assert_eq!(tree.get(d.label).left.pixels, 128.0);
        // The icons at the right: played at 0, newly generated at -24 - 2.
        assert_eq!(tree.get(d.played_icon.unwrap()).left.pixels, 0.0);
        assert_eq!(tree.get(d.new_icon.unwrap()).left.pixels, -26.0);
        assert_eq!(d.order, 3);
        // A world with no seed version has no seed button: rename at 76, label at 104 (the cloud gap stays).
        let mut w2 = world("b", "B");
        w2.has_seed = false;
        let (tree, _, item, _) = one(&w2, true, false, false, &ctx());
        let d = data(&tree, item).unwrap();
        assert!(d.seed.is_none() && d.played_icon.is_none() && d.new_icon.is_none());
        assert_eq!(tree.get(d.rename).left.pixels, 76.0);
        assert_eq!(tree.get(d.label).left.pixels, 104.0);
        // Only a newly generated world: the icon is at -2.
        let (tree, _, item, _) = one(&w2, true, false, true, &ctx());
        assert_eq!(tree.get(data(&tree, item).unwrap().new_icon.unwrap()).left.pixels, -2.0);
    }

    #[test]
    fn the_hover_colours_follow_can_be_played() {
        let w = world("a", "A");
        let c = ctx();
        let (mut tree, _, item, assets) = one(&w, false, false, false, &c);
        let mut out = vec![];
        assert_eq!(data(&tree, item).unwrap().panel.border_color, color_mul([127, 127, 127, 255], 0.7));
        handle_item(&mut tree, &assets, item, item, item, MouseKind::MouseOver, &c, &mut out);
        let d = data(&tree, item).unwrap();
        assert_eq!(d.panel.border_color, [150, 150, 150, 255]);
        assert_eq!(d.panel.background_color, [96, 107, 145, 255]);
        let (mut tree, _, item, assets) = one(&w, true, false, false, &c);
        handle_item(&mut tree, &assets, item, item, item, MouseKind::MouseOver, &c, &mut out);
        assert_eq!(data(&tree, item).unwrap().panel.background_color, [73, 94, 171, 255]);
        // A bubbled event from a child sets the colours too (vanilla's override runs for each bubbled event).
        let play = data(&tree, item).unwrap().play;
        handle_item(&mut tree, &assets, item, item, play, MouseKind::MouseOut, &c, &mut out);
        assert_eq!(data(&tree, item).unwrap().panel.background_color, color_mul([63, 82, 151, 255], 0.7));
    }

    #[test]
    fn play_follows_the_gates_and_the_rejections() {
        let mut c = ctx();
        let w = world("a", "A");
        let (mut tree, _, item, assets) = one(&w, true, false, false, &c);
        let d = data(&tree, item).unwrap().clone();
        let mut out = vec![];
        handle_item(&mut tree, &assets, item, item, item, MouseKind::LeftDoubleClick, &c, &mut out);
        assert_eq!(out, vec![WorldItemOut::Play { id: "a".into(), menu_mode: 10, play_world: true }]);
        // The icon's double click plays; a double click on a child (target differs) does not.
        out.clear();
        handle_item(&mut tree, &assets, item, d.icon, d.icon, MouseKind::LeftDoubleClick, &c, &mut out);
        assert_eq!(out.len(), 1);
        out.clear();
        handle_item(&mut tree, &assets, item, item, d.play, MouseKind::LeftDoubleClick, &c, &mut out);
        assert!(out.is_empty());
        handle_item(&mut tree, &assets, item, d.play, d.play, MouseKind::LeftClick, &c, &mut out);
        assert_eq!(out.len(), 1);
        // Multiplayer: menu mode 30 and no `playWorld`.
        c.menu_multiplayer = true;
        out.clear();
        handle_item(&mut tree, &assets, item, d.play, d.play, MouseKind::LeftClick, &c, &mut out);
        assert_eq!(out, vec![WorldItemOut::Play { id: "a".into(), menu_mode: 30, play_world: false }]);
        // A creative player and a normal world.
        c.menu_multiplayer = false;
        c.active_player_creative = true;
        out.clear();
        handle_item(&mut tree, &assets, item, d.play, d.play, MouseKind::LeftClick, &c, &mut out);
        assert_eq!(out, vec![WorldItemOut::Reject { status_text: "Creative player, normal world".into() }]);
        // An invalid game mode is rejected first; a corrupt file does nothing at all.
        let mut bad = world("b", "B");
        bad.game_mode = 7;
        let (mut tree, _, item, assets) = one(&bad, true, false, false, &c);
        let play = data(&tree, item).unwrap().play;
        out.clear();
        handle_item(&mut tree, &assets, item, play, play, MouseKind::LeftClick, &c, &mut out);
        assert_eq!(out, vec![WorldItemOut::Reject { status_text: "Invalid mode".into() }]);
        let mut lost = world("c", "C");
        lost.load_status = LoadStatus::Failed("Corrupted".into());
        let (mut tree, _, item, assets) = one(&lost, true, false, false, &ctx());
        let play = data(&tree, item).unwrap().play;
        out.clear();
        let before = tree.sounds.len();
        handle_item(&mut tree, &assets, item, play, play, MouseKind::LeftClick, &ctx(), &mut out);
        assert!(out.is_empty() && tree.sounds.len() == before);
        assert_eq!(data(&tree, item).unwrap().shown_name, "(Corrupted) C");
        assert_eq!(data(&tree, item).unwrap().name_color, GRAY);
    }

    #[test]
    fn favourite_seed_rename_delete_and_the_labels() {
        let c = ctx();
        let w = world("a", "Alpha");
        let (mut tree, _, item, assets) = one(&w, true, true, true, &c);
        let d = data(&tree, item).unwrap().clone();
        let mut out = vec![];
        let reorder = handle_item(&mut tree, &assets, item, d.favorite, d.favorite, MouseKind::LeftClick, &c, &mut out);
        assert!(reorder);
        assert_eq!(out, vec![WorldItemOut::ToggleFavorite { id: "a".into(), favorite: true }]);
        assert_eq!(tree.get(d.delete).listens & MouseKind::LeftClick.bit(), 0);
        handle_item(&mut tree, &assets, item, d.delete, d.delete, MouseKind::MouseOver, &c, &mut out);
        assert!(matches!(&tree.get(d.delete_label).widget, Widget::Text(t) if t.text == "Cannot delete"));
        out.clear();
        assert!(handle_item(&mut tree, &assets, item, d.rename, d.rename, MouseKind::LeftClick, &c, &mut out));
        assert_eq!(out, vec![WorldItemOut::Rename { id: "a".into(), current_name: "Alpha".into() }]);
        out.clear();
        let seed = d.seed.unwrap();
        handle_item(&mut tree, &assets, item, seed, seed, MouseKind::MouseOver, &c, &mut out);
        assert!(matches!(&tree.get(d.label).widget, Widget::Text(t) if t.text == "Copy seed 1234567"));
        handle_item(&mut tree, &assets, item, seed, seed, MouseKind::LeftClick, &c, &mut out);
        assert_eq!(out, vec![WorldItemOut::CopySeed { text: "1234567".into() }]);
        assert!(matches!(&tree.get(d.label).widget, Widget::Text(t) if t.text == "Seed copied"));
        // The icons' hover labels use the delete label.
        handle_item(&mut tree, &assets, item, d.new_icon.unwrap(), d.new_icon.unwrap(), MouseKind::MouseOver, &c, &mut out);
        assert!(matches!(&tree.get(d.delete_label).widget, Widget::Text(t) if t.text == "Newly generated"));
        handle_item(&mut tree, &assets, item, d.played_icon.unwrap(), d.played_icon.unwrap(), MouseKind::MouseOut, &c, &mut out);
        assert!(matches!(&tree.get(d.delete_label).widget, Widget::Text(t) if t.text.is_empty()));
        // Not a favourite: delete asks the host to delete.
        let (mut tree, _, item, assets) = one(&w, true, false, false, &c);
        let del = data(&tree, item).unwrap().delete;
        out.clear();
        handle_item(&mut tree, &assets, item, del, del, MouseKind::LeftClick, &c, &mut out);
        assert_eq!(out, vec![WorldItemOut::Delete { id: "a".into() }]);
    }

    #[test]
    fn the_item_draws_the_divider_and_three_panels_at_vanilla_positions() {
        let w = world("a", "A");
        let c = ctx();
        let (mut tree, root, item, assets) = one(&w, true, false, false, &c);
        let mut batch = crate::character_list_item::test_support::open_batch();
        crate::draw::draw_tree(&mut tree, root, DrawInput::default(), &mut batch).expect("draw");
        let d = data(&tree, item).unwrap().clone();
        let inner = tree.inner_dimensions(item);
        let wd = tree.dimensions(d.icon);
        let num = wd.x + wd.width;
        assert_eq!(wd.x, inner.x + 4.0);
        let inner_tex = assets.get("Images/UI/InnerPanelBackground").id;
        let mids: Vec<f32> = batch.sprites().iter().filter(|s| s.texture == inner_tex && s.src[0] == 8.0).map(|s| s.dst[2]).collect();
        assert_eq!(mids.len(), 3);
        assert_eq!(mids[0], 100.0 - 16.0);
        assert_eq!(mids[1], 150.0 - 16.0);
        let x4 = num + 6.0 + 100.0 + 5.0 + 150.0 + 5.0;
        assert_eq!(mids[2], ((inner.x + inner.width - x4) as i32 - 16) as f32);
        let div = batch.sprites().iter().find(|s| s.texture == assets.get("Images/UI/Divider").id).expect("divider");
        assert_eq!(div.dst[1], (inner.y + 21.0) as i32 as f32);
        // The icon: the cycling image draws its first texture.
        assert_eq!(batch.sprites().iter().filter(|s| s.texture == assets.get("Images/UI/IconCorruption").id).count(), 1);
        // A non-English culture widens the size panel by 40.
        let mut c2 = ctx();
        c2.english = false;
        let (mut tree, root, _, assets) = one(&w, true, false, false, &c2);
        let mut batch = crate::character_list_item::test_support::open_batch();
        crate::draw::draw_tree(&mut tree, root, DrawInput::default(), &mut batch).expect("draw");
        let inner_tex = assets.get("Images/UI/InnerPanelBackground").id;
        let mids: Vec<f32> = batch.sprites().iter().filter(|s| s.texture == inner_tex && s.src[0] == 8.0).map(|s| s.dst[2]).collect();
        assert_eq!(mids[1], 190.0 - 16.0);
    }

    #[test]
    fn the_zenith_icon_glitches_with_the_callers_random_draws() {
        let mut w = world("z", "Z");
        w.seeds.zenith = true;
        let c = ctx();
        let (mut tree, _, item, _) = one(&w, true, false, false, &c);
        let icon = data(&tree, item).unwrap().icon;
        match &tree.get(icon).widget {
            Widget::ImageFramed(f) => assert_eq!(f.frame, [0, 0, 32, 32]),
            _ => panic!("the zenith icon is framed"),
        }
        // Frame 0 waits 15 to 120 updates: a draw of 2 steps the counter only to 1; a draw of 1 flips the frame.
        let mut rng = Seq(vec![2, 1, 1, 1, 1], 0);
        update_glitch(&mut tree, item, &mut rng);
        assert_eq!(data(&tree, item).unwrap().glitch, Glitch { counter: 1, frame: 0, variation: 0 });
        update_glitch(&mut tree, item, &mut rng);
        assert_eq!(data(&tree, item).unwrap().glitch.frame, 1);
        assert_eq!(data(&tree, item).unwrap().glitch.counter, 0);
        match &tree.get(icon).widget {
            Widget::ImageFramed(f) => assert_eq!(f.frame, [0, 32, 32, 32]),
            _ => panic!(),
        }
    }
}
