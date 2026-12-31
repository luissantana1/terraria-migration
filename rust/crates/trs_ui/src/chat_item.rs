//! The chat item snippet (plan 70, 8e2b): vanilla's `ItemTagHandler` (GameContent/UI/Chat/ItemTagHandler.cs 16-62, the
//! `ItemSnippet` class) as pure functions and one draw. The tag's options come from `chat_tags::parse_item_options` (8e2a);
//! the parse of a real id is `chat::Kind::Item` (8e2b).
//!
//! Caller inputs (not computed here): the defaulted item record (`Item.SetDefaults(id)`, with `max_stack`, `damage`, `rare` and
//! the rest of the defaults), the `accessory` and `vanity` flags of that record, the affix name (`Item.AffixName()`, `trs_lang`)
//! and the item name (`Item.Name`), `Main.mouseTextColor` (the colour of an unlisted rarity), the slot frame (`SlotFrame`), the
//! call's scale (`Main.inventoryScale` before the 0.75), and `Main.itemAnimations[type] != null` (`animated`).
//!
//! The prefix: every `p` entry is `Item.Prefix(n)` over the defaulted record, with `Main.rand` as the random source (Item.cs
//! 505-619, `WorldGen.genRand` only while generating or loading a world). A fitting n > 0 draws no random number. A refused n
//! (`TryGetPrefixStatMultipliersForItem` says no) draws `Next(4)` and `RollAPrefix` as vanilla does (decision 103 of 2026-12-16:
//! the client rolls). The roll is the shared `terraria_rs::item::prefix::prefix_item` loop, so this module adds no roll of its own.
//! Compile and unit tests only (VALIDATION_RULES item 1).

use terraria_rs::item::prefix::{can_have_prefixes, prefix_item, try_get_prefix_stat_multipliers};
use terraria_rs::item_record::ItemRecord;
use terraria_rs::unified_random::UnifiedRandom;
use trs_render::ui::UiBatch;

use crate::chat::{Rgba, BLACK, WHITE};
use crate::chat_tags::{clamp_prefix, clamp_stack, ItemOptions};
use crate::coin::CoinDrawState;
use crate::draw::Assets;
use crate::slot::{draw_inventory_slot, SlotDraw, SlotDrawError, SlotFrame};
use crate::textdraw::{TextFonts, TextInput};

/// `scale *= 0.75f` in `ItemSnippet.UniqueDraw` (ItemTagHandler.cs 45).
pub const ITEM_SNIPPET_SCALE: f32 = 0.75;
/// `ItemSlot.Draw(..., 14, ...)`: the context of the chat item (the slot draw's context 14, no background).
pub const ITEM_SLOT_CONTEXT: i32 = 14;
/// `new Vector2(32f)`: the unscaled size of the item box.
const ITEM_BOX: f32 = 32.0;

/// What one `p` entry did, as `Item.Prefix` does it for the tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrefixStep {
    /// `Prefix(0)`, a type that takes no prefixes, or a call that changed nothing: pristine returns false.
    Unchanged,
    /// A prefix was applied. `top_tier` is `rolledPrefixIsTopTier`. `rolled` is true when the wanted prefix did not fit and the
    /// client's `Main.rand` chose the prefix that was applied (the vanilla roll of `Item.Prefix`).
    Applied { top_tier: bool, rolled: bool },
}

/// A built item tag: the record after the tag's stack and prefixes, the stack, and what each prefix did.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemTag {
    pub item: ItemRecord,
    pub stack: i32,
    pub steps: Vec<PrefixStep>,
}

/// One `item.Prefix(want)` call of the tag (`want` already clamped by `clamp_prefix`), with the client's `Main.rand`.
pub fn prefix_step(item: &mut ItemRecord, want: i32, accessory: bool, vanity: bool, rng: &mut UnifiedRandom) -> PrefixStep {
    if want == 0 || !can_have_prefixes(item.type_, accessory, vanity) {
        return PrefixStep::Unchanged;
    }
    let fits = try_get_prefix_stat_multipliers(want, item.damage, item.use_animation, item.mana, item.knock_back, &[]).is_some();
    match prefix_item(item, want, rng, accessory, vanity, Default::default()) {
        Ok(Some(top_tier)) => PrefixStep::Applied { top_tier, rolled: !fits },
        _ => PrefixStep::Unchanged,
    }
}

/// `ItemTagHandler.Parse` after `SetDefaults` and the option loop (ItemTagHandler.cs 36-80): `stack = 1`, the last `s`/`x`
/// clamped to `1..maxStack`, then each `p` in order through [`prefix_step`] (each call compounds, and a refused one rolls
/// `rng`, the client's `Main.rand`).
pub fn build_item_tag(defaulted: ItemRecord, accessory: bool, vanity: bool, options: &ItemOptions, rng: &mut UnifiedRandom) -> ItemTag {
    let mut item = defaulted;
    let stack = options.stack.map(|raw| clamp_stack(raw, item.max_stack)).unwrap_or(1);
    let mut steps = Vec::new();
    for &raw in &options.prefixes {
        let want = clamp_prefix(raw);
        steps.push(prefix_step(&mut item, want, accessory, vanity, rng));
    }
    item.stack = stack;
    ItemTag { item, stack, steps }
}

/// `ItemRarity.GetColor(rare)` (GameContent/UI/ItemRarity.cs 27-35; the colours of `Colors.Rarity*`, alpha 255). A rarity that is
/// not in the table (0, 10 and up, -12, -13) is the grey of `Main.mouseTextColor` in all four channels.
pub fn item_rarity_colour(rare: i32, mouse_text_colour: u8) -> Rgba {
    let rgb: Option<[u8; 3]> = match rare {
        -11 => Some([255, 175, 0]),
        -1 => Some([130, 130, 130]),
        1 => Some([150, 150, 255]),
        2 => Some([150, 255, 150]),
        3 => Some([255, 200, 150]),
        4 => Some([255, 150, 150]),
        5 => Some([255, 150, 255]),
        6 => Some([210, 160, 255]),
        7 => Some([150, 255, 10]),
        8 => Some([255, 255, 10]),
        9 => Some([5, 200, 255]),
        _ => None,
    };
    match rgb {
        Some([r, g, b]) => [r, g, b, 255],
        None => {
            let m = mouse_text_colour;
            [m, m, m, m]
        }
    }
}

/// `ItemSnippet.UniqueDraw(justCheckingString: true)` size: `Vector2(32) * scale` with `scale` already times 0.75.
pub fn item_snippet_size(scale: f32) -> [f32; 2] {
    let s = scale * ITEM_SNIPPET_SCALE;
    [ITEM_BOX * s, ITEM_BOX * s]
}

/// The out event of `ItemSnippet.OnHover` (ItemTagHandler.cs 32-35): `Main.HoverItem = _item.Clone()` and
/// `Main.instance.MouseText(_item.Name, _item.rare, 0)`. The name is the caller's input; the difficulty argument is 0.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemHover {
    pub item: ItemRecord,
    pub name: String,
    pub rare: i32,
    pub difficulty: u8,
}

pub fn item_hover(tag: &ItemTag, name: &str) -> ItemHover {
    ItemHover { item: tag.item.clone(), name: name.to_string(), rare: tag.item.rare, difficulty: 0 }
}

/// `ItemSnippet.UniqueDraw(justCheckingString: false, ...)` (ItemTagHandler.cs 36-62): `scale *= 0.75`; unless the colour is
/// `Color.Black`, `Main.inventoryScale = scale` and `ItemSlot.Draw(batch, ref item, 14, position - 10 * scale, Color.White)`.
/// Context 14 has no background (ItemSlot.cs 2225-2229 and 2337). Returns the box size. `LoadItem` (the client's texture load)
/// is the caller's.
#[allow(clippy::too_many_arguments)]
pub fn draw_item_snippet(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    frame: &SlotFrame,
    tag: &ItemTag,
    position: [f32; 2],
    scale: f32,
    color: Rgba,
    animated: bool,
    input: &TextInput,
) -> Result<[f32; 2], SlotDrawError> {
    let size = item_snippet_size(scale);
    if color == BLACK {
        return Ok(size);
    }
    let s = scale * ITEM_SNIPPET_SCALE;
    let d = SlotDraw {
        link_point_id: -1,
        item: tag.item,
        color: [0, 0, 0, 0],
        context: ITEM_SLOT_CONTEXT,
        slot: 0,
        position: [position[0] - 10.0 * s, position[1] - 10.0 * s],
        light: WHITE,
        scale: s,
        count: -1,
        animated,
        pulse: 0,
        glow: Default::default(),
    };
    draw_inventory_slot(batch, assets, fonts, frame, &d, &CoinDrawState::default(), input)?;
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_tags::{item_snippet_text, parse_item_options};
    use trs_render::ui::UiCall;
    use terraria_rs::item::prefix::rollable_prefixes;
    use trs_render::{Blend, SpriteSampler};

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// A prefixable sword (type 1: `PREFIXES_FOR_SWORDS`), scale 1, max stack 20, defaulted stack 9 (which the tag overwrites).
    /// `glow_mask` -1 is the "no glow mask" a `SetDefaults` record has (the slot draw's hook fails on 0).
    fn sword(damage: i32) -> ItemRecord {
        ItemRecord { type_: 1, damage, use_animation: 20, scale: 1.0, rare: 0, max_stack: 20, stack: 9, glow_mask: -1, ..ItemRecord::default() }
    }

    fn build(item: ItemRecord, options: &str, rng: &mut UnifiedRandom) -> ItemTag {
        build_item_tag(item, false, false, &parse_item_options(&u(options)), rng)
    }

    #[test]
    fn stack_is_clamped_to_one_and_max_stack() {
        let mut rng = UnifiedRandom::new(1);
        assert_eq!(build(sword(20), "s5", &mut rng).stack, 5);
        assert_eq!(build(sword(20), "x5", &mut rng).stack, 5);
        assert_eq!(build(sword(20), "s50", &mut rng).stack, 20);
        assert_eq!(build(sword(20), "s0", &mut rng).stack, 1);
        assert_eq!(build(sword(20), "s-3", &mut rng).stack, 1);
        // no stack option: the tag sets 1 whatever the defaulted record had (ItemTagHandler.cs 40: `item.stack = 1`).
        let none = build(sword(20), "", &mut rng);
        assert_eq!((none.stack, none.item.stack), (1, 1));
    }

    #[test]
    fn a_fitting_prefix_is_applied_natively_and_draws_no_random_number() {
        // Prefix 1 (size 1.12, no damage or speed multiplier, so any damage fits).
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        let tag = build(sword(20), "p1", &mut rng);
        assert!(matches!(tag.steps.as_slice(), [PrefixStep::Applied { rolled: false, .. }]), "steps {:?}", tag.steps);
        assert_eq!(tag.item.prefix, 1);
        let scale = tag.item.scale;
        assert!((scale - 1.12).abs() < 1e-6, "scale {scale}");
        assert_eq!(rng, before, "a fitting prefix (n > 0) draws no Main.rand number");
    }

    #[test]
    fn a_refused_prefix_rolls_main_rand_as_vanilla() {
        // Prefix 3 (damage 1.05): `round(1 * 1.05) == 1` is the refusal of TryGetPrefixStatMultipliersForItem, so pristine rolls
        // `Next(4)` and `RollAPrefix` with the client's Main.rand. The result must be the same as the pristine loop run directly.
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        let tag = build(sword(1), "p3", &mut rng);
        assert!(matches!(tag.steps.as_slice(), [PrefixStep::Applied { rolled: true, .. }]), "steps {:?}", tag.steps);
        assert_ne!(rng, before, "the refused prefix consumed Main.rand (Next(4) at least)");
        let mut expect_rng = before.clone();
        let mut expect = sword(1);
        let _ = prefix_item(&mut expect, 3, &mut expect_rng, false, false, Default::default());
        assert_eq!({ tag.item.prefix }, { expect.prefix }, "the rolled prefix is the one pristine's loop picks");
        assert_eq!({ tag.item.scale }, { expect.scale });
        assert_eq!(rng, expect_rng);
        let legal = rollable_prefixes(1, false, false).unwrap();
        assert!(tag.item.prefix == 0 || legal.contains(&(tag.item.prefix as i32)), "prefix {}", tag.item.prefix);
    }

    #[test]
    fn a_refused_prefix_roll_is_deterministic_for_a_seed() {
        let mut a = UnifiedRandom::new(12345);
        let mut b = UnifiedRandom::new(12345);
        let ta = build(sword(1), "p3,p1", &mut a);
        let tb = build(sword(1), "p3,p1", &mut b);
        assert_eq!(ta, tb);
        assert_eq!(a, b);
        assert_eq!(ta.steps.len(), 2);
        assert!(matches!(ta.steps[0], PrefixStep::Applied { rolled: true, .. }));
    }

    #[test]
    fn a_prefix_after_a_refused_one_applies_to_the_rolled_result() {
        // "p3,p1": p1 is an ordinary call after the roll, so it applies on top of whatever p3 rolled (vanilla's order).
        let mut rng = UnifiedRandom::new(7);
        let tag = build(sword(1), "p3,p1", &mut rng);
        assert_eq!(tag.steps.len(), 2);
        assert!(matches!(tag.steps[0], PrefixStep::Applied { rolled: true, .. }));
    }

    #[test]
    fn repeated_prefixes_apply_in_order_and_compound() {
        // Each `p` is an `Item.Prefix` call: "p1,p1" is two size prefixes (1.12 * 1.12).
        let mut rng = UnifiedRandom::new(7);
        let tag = build(sword(20), "p1,p1", &mut rng);
        assert_eq!(tag.steps.len(), 2);
        assert!(tag.steps.iter().all(|s| matches!(s, PrefixStep::Applied { .. })));
        let scale = tag.item.scale;
        assert!((scale - 1.12 * 1.12).abs() < 1e-5, "scale {scale}");
    }

    #[test]
    fn prefix_zero_and_a_type_without_prefixes_change_nothing() {
        let mut rng = UnifiedRandom::new(7);
        let zero = build(sword(20), "p0", &mut rng);
        assert_eq!(zero.steps, vec![PrefixStep::Unchanged]);
        assert_eq!((zero.item.prefix, zero.item.scale), (0, 1.0));
        // type 2 is in no prefix group and is not an accessory: CanHavePrefixes is false (Item.cs 494-497).
        let plain = ItemRecord { type_: 2, scale: 1.0, max_stack: 20, ..ItemRecord::default() };
        let no = build(plain, "p1", &mut rng);
        assert_eq!(no.steps, vec![PrefixStep::Unchanged]);
        assert_eq!((no.item.prefix, no.item.scale), (0, 1.0));
    }

    #[test]
    fn rarity_colours_follow_the_table_and_the_grey_fallback() {
        assert_eq!(item_rarity_colour(1, 200), [150, 150, 255, 255]);
        assert_eq!(item_rarity_colour(9, 0), [5, 200, 255, 255]);
        assert_eq!(item_rarity_colour(-11, 0), [255, 175, 0, 255]);
        assert_eq!(item_rarity_colour(-1, 0), [130, 130, 130, 255]);
        // rarity 0 and the unlisted ones (10, -12) are the mouse text grey in all four channels.
        assert_eq!(item_rarity_colour(0, 77), [77, 77, 77, 77]);
        assert_eq!(item_rarity_colour(10, 255), [255, 255, 255, 255]);
        assert_eq!(item_rarity_colour(-12, 40), [40, 40, 40, 40]);
    }

    #[test]
    fn snippet_text_and_size_follow_the_stack_and_the_scale() {
        // "[" + AffixName + " (" + stack + ")" when stack > 1 + "]"
        assert_eq!(item_snippet_text(&u("Large Copper Shortsword"), 5), u("[Large Copper Shortsword (5)]"));
        assert_eq!(item_snippet_text(&u("Copper Shortsword"), 1), u("[Copper Shortsword]"));
        assert_eq!(item_snippet_size(1.0), [24.0, 24.0]);
        assert_eq!(item_snippet_size(2.0), [48.0, 48.0]);
    }

    #[test]
    fn hover_is_an_out_event_with_a_clone_of_the_item() {
        let mut rng = UnifiedRandom::new(1);
        let tag = build(sword(20), "p1,s3", &mut rng);
        let h = item_hover(&tag, "Copper Shortsword");
        assert_eq!(h.item, tag.item);
        assert_eq!((h.rare, h.difficulty), (tag.item.rare, 0));
        assert_eq!(h.name, "Copper Shortsword");
    }

    /// Five empty fonts (no glyphs), as the crafting tests build them: the snippet with stack 1 draws no text.
    fn empty_fonts(a: &mut Assets) -> std::rc::Rc<TextFonts> {
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = std::collections::HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                crate::textdraw::FontEntry {
                    font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' },
                    pages: Vec::new(),
                }
            })
            .collect();
        TextFonts::new(entries, glyph, false)
    }

    fn frame() -> SlotFrame {
        SlotFrame {
            selected_item: 0,
            hotbar: 0,
            has_override: false,
            inventory_back: [200, 200, 200, 200],
            mouse_text_colour: 255,
            ess_scale: 1.0,
            g_fade: 255,
            disco: [0, 0, 0],
            new_and_shiny_override: false,
            lit: None,
            do_glowing_mouse_item_draw: false,
            owned_notification_projectiles: false,
            potion_delay: 0,
            potion_delay_time: 1,
            mana_potion_delay: 0,
            item_ticks: 0,
        }
    }

    fn texture_calls(batch: &UiBatch) -> usize {
        batch.calls().iter().filter(|c| matches!(c, UiCall::Texture { .. })).count()
    }

    #[test]
    fn the_snippet_draws_only_the_icon_at_context_14_and_returns_the_box() {
        // `Images/Inventory_Back` is there for its size (the icon centre), not for a draw: the batch must hold the icon only.
        let mut assets = Assets::new();
        assets.add("Images/Item_1", 32, 32);
        assets.add("Images/Inventory_Back", 52, 52);
        let fonts = empty_fonts(&mut assets);
        let mut rng = UnifiedRandom::new(1);
        let tag = build(sword(20), "", &mut rng);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let size = draw_item_snippet(&mut batch, &assets, &fonts, &frame(), &tag, [100.0, 50.0], 1.0, [150, 150, 255, 255], false, &TextInput::default()).unwrap();
        assert_eq!(size, [24.0, 24.0]);
        assert_eq!(texture_calls(&batch), 1, "the icon only: context 14 has no background");
    }

    #[test]
    fn a_black_snippet_colour_draws_nothing_and_keeps_the_size() {
        let mut assets = Assets::new();
        assets.add("Images/Item_1", 32, 32);
        let fonts = empty_fonts(&mut assets);
        let mut rng = UnifiedRandom::new(1);
        let tag = build(sword(20), "", &mut rng);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let size = draw_item_snippet(&mut batch, &assets, &fonts, &frame(), &tag, [0.0, 0.0], 2.0, BLACK, false, &TextInput::default()).unwrap();
        assert_eq!(size, [48.0, 48.0]);
        assert_eq!(texture_calls(&batch), 0, "Color.Black skips UniqueDraw's slot draw");
    }
}
