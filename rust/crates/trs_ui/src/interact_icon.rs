//! The interact icon (plan 70, 8e1j): vanilla's layer 40 `DrawInterface_40_InteractItemIcon` (pristine Main.cs 45970-46050) and
//! `TryGetAmmo` (46051-46079). The icon at the cursor: the cursor item icon (`cursorItemIconID`, a tile's interact icon), else
//! the held item's icon, with the ammo icon of the held item (paint and coating, the tile wand) and the dye tint of the selected
//! row. Ported 1:1 on `trs_render::ui::UiBatch`; the caller begins the batch and owns the layer's Begin and End.
//!
//! `TryGetAmmo` is a pure function over the inventory rows (`FindPaintOrCoating`, Player.cs 42334). The flexible tile wand
//! (`GetFlexibleTileWand`, Item.cs 49517, and `TryGetPlacementOption`) has no Rust port: its resolved option is a caller input.
//!
//! Outputs (`InteractOut`): the cursor text that vanilla passes to `MouseText(text, 0, 0)` (the caller writes the cache, as in
//! the other layers). The cache verification (`ItemIconCacheVerification`, a client static) runs before this layer: its values
//! are inputs.

use terraria_rs::item_record::ItemRecord;
use trs_present::player_colour::Rgba;
use trs_present::player_held::{item_get_alpha, item_get_color, item_get_light};
use trs_render::ui::{Dst, UiBatch, UiError, FLIP_HORIZONTALLY};

use crate::draw::Assets;

const WHITE: [u8; 4] = [255, 255, 255, 255];
const TRANSPARENT: [u8; 4] = [0, 0, 0, 0];

fn rgba(c: [u8; 4]) -> Rgba {
    Rgba { r: c[0], g: c[1], b: c[2], a: c[3] }
}

fn arr(c: Rgba) -> [u8; 4] {
    [c.r, c.g, c.b, c.a]
}

/// The client-kept light values of the item draws (`Main.essScale`, `Main.DiscoR/G/B`, and the glow fade `Main.gFade`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemLightEnv {
    pub ess_scale: f32,
    pub g_fade: u8,
    pub disco: [i32; 3],
    /// The game ticks so far, for the items whose picture moves (`draw_hitbox` gives one frame of them).
    pub item_ticks: u32,
}

/// The per-frame inputs of the layer (`DrawInterface_40_InteractItemIcon`).
pub struct InteractIn<'a> {
    /// `Main.mouseX`, `Main.mouseY` (the UI scale).
    pub mouse: [i32; 2],
    /// `HoveringOverAnNPC` (8e1i) and `LocalPlayer.mouseInterface`: either one makes the layer return at once.
    pub hovering_npc: bool,
    pub mouse_interface: bool,
    /// `LocalPlayer.inventory` (the rows). The held item is `inventory[selected]` (`HeldItem`, Player.cs 3837).
    pub inventory: &'a [ItemRecord],
    pub selected: usize,
    /// `inventory[selected].color` (`Item.color`, RGBA): not a field of `ItemRecord`, so an input.
    pub selected_color: [u8; 4],
    /// `num` after the biome torch hold style (`BiomeTorchHoldStyle` and `BiomeCampfireHoldStyle`, Player methods that read
    /// the sim's torch state): the caller's value; the held item's type when no torch is used.
    pub held_display: i32,
    /// `cursorItemIconID`, `cursorItemIconPush`, `cursorItemIconReversed`, `cursorItemIconEnabled` and `cursorItemIconText`.
    pub cursor_item_icon_id: i32,
    pub cursor_item_icon_push: i32,
    pub cursor_item_icon_reversed: bool,
    pub cursor_item_icon_enabled: bool,
    pub cursor_item_icon_text: &'a str,
    /// `MouseDisplayItem.IsAir` and `Main.mouseItem.type`.
    pub mouse_item_air: bool,
    pub mouse_item_type: i32,
    /// `_itemIconCacheTime` and `_itemIconCacheSelectedItemID`, after `ItemIconCacheVerification()` (client statics, inputs here).
    pub cache_time: i32,
    pub cache_item_id: i32,
    /// `Main.cursorScale` (the cursor pulse's scale, `CursorColor::scale`, 8e1a).
    pub cursor_scale: f32,
    /// The flexible tile wand's resolved ammo for the held item: `GetFlexibleTileWand()`, `ShowsHoverAmmoIcon` and
    /// `TryGetPlacementOption` (not ported: None when the held item has no such option).
    pub wand_ammo: Option<ItemRecord>,
    /// `Item.GetDrawHitbox(type, null)`: the draw size of an item type (a content table: the caller's, not in Rust yet).
    pub draw_hitbox: &'a dyn Fn(i32) -> [i32; 2],
}

/// An ammo icon of the held item (`TryGetAmmo`): the ammo item row, its colour, the scale factor and the offset from the mouse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ammo {
    pub item: ItemRecord,
    pub color: [u8; 4],
    pub scale: f32,
    pub offset: [f32; 2],
}

/// `Player.FindPaintOrCoating` (Player.cs 42334): the first row of 54..57 with a stack and a paint or coating, then of 0..57.
/// `Item.PaintOrCoating` (Item.cs 353): `paint > 0`, or `paintCoating > 0` when `paint <= 0`.
pub fn find_paint_or_coating(inventory: &[ItemRecord]) -> Option<&ItemRecord> {
    let ok = |r: &ItemRecord| r.stack > 0 && (r.paint > 0 || r.paint_coating > 0);
    (54..58).chain(0..58).filter_map(|i| inventory.get(i)).find(|r| ok(r))
}

/// `TryGetAmmo` (Main.cs 46051-46079) for the held item `held`. The paint roller and scraper types (1071, 1543, 1072, 1544) show
/// the paint or coating row (offset 22, or 28 for 1072 and 1544); other held items show the wand's option (offset 28).
pub fn try_get_ammo(held: &ItemRecord, inventory: &[ItemRecord], wand: Option<&ItemRecord>) -> Option<Ammo> {
    let t = held.type_;
    if t == 1071 || t == 1543 || t == 1072 || t == 1544 {
        let o = if t == 1072 || t == 1544 { 28.0 } else { 22.0 };
        let item = *find_paint_or_coating(inventory)?;
        return Some(Ammo { item, color: WHITE, scale: 0.8, offset: [o, o] });
    }
    let item = *wand?;
    Some(Ammo { item, color: WHITE, scale: 0.8, offset: [28.0, 28.0] })
}

/// What vanilla writes besides the draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InteractOut {
    /// The layer drew (false for the early returns).
    pub drawn: bool,
    /// `player.cursorItemIconText` (non-empty): vanilla's `MouseText(text, 0, 0)`, for the caller to write the cache.
    pub cursor_text: Option<String>,
}

/// The item icon of `DrawInterface_40` (`ItemSlot.DrawItemIcon` with sizeLimit 9999: no fit to 32). The texture is the full
/// frame; the light is `GetItemLight` on the environment colour, and the alpha is the content item's (0).
/// `moves`: the picture is a strip of frames.
fn draw_item_icon(batch: &mut UiBatch, assets: &Assets, env: &ItemLightEnv, t: i32, center: [f32; 2], scale: f32, environment: [u8; 4], moves: bool) -> Result<(), UiError> {
    let tex = assets.get(&format!("Images/Item_{t}"));
    let size = [tex.size[0] as i32, tex.size[1] as i32];
    let frame = if moves { crate::slot::animation_frame(t, env.item_ticks, size) } else { [0, 0, size[0], size[1]] };
    let mut scale2: f32 = 1.0;
    let light = item_get_light(rgba(environment), &mut scale2, t, 1.0, env.ess_scale, env.disco);
    let color = item_get_alpha(t, light, 0, env.g_fade, env.disco);
    let final_scale = scale * scale2;
    let origin = [frame[2] as f32 / 2.0, frame[3] as f32 / 2.0];
    batch.draw(tex.id, tex.size, Some(frame), Dst::Pos(center), arr(color), 0.0, origin, [final_scale, final_scale], 0, 0.0)
}

/// `DrawInterface_40_InteractItemIcon` (Main.cs 45970-46050). Draws into the open batch (the caller's layer begin and end).
pub fn draw_interact_icon(batch: &mut UiBatch, assets: &Assets, env: &ItemLightEnv, i: &InteractIn) -> Result<InteractOut, UiError> {
    let mut out = InteractOut::default();
    if i.hovering_npc || i.mouse_interface {
        return Ok(out);
    }
    let sel = i.inventory[i.selected];
    // `num`: the held type (after the torch style), replaced by the cursor item icon when set.
    let mut num = i.held_display;
    if i.cursor_item_icon_id != 0 {
        num = i.cursor_item_icon_id;
    }
    let flag = i.cursor_item_icon_enabled && num != 0 && i.mouse_item_air;
    let flag2 = i.cache_time > 0 && i.mouse_item_type < 1;
    if !(flag || flag2) {
        return Ok(out);
    }
    // `if (!flag) Utils.Swap(ref t, ref cursorItemIconID)`: the checks below read the swapped value, which is the cache's id.
    let cursor_id = if flag { i.cursor_item_icon_id } else { i.cache_item_id };
    let num2 = i.cursor_scale;
    // The selected row's colour: `GetAlpha(White)` and `GetColor(White)`; both are White or transparent for a cursor icon.
    let mut current = item_get_alpha(sel.type_, rgba(WHITE), sel.alpha, env.g_fade, env.disco);
    let mut color = item_get_color(rgba(i.selected_color), rgba(WHITE));
    if cursor_id != 0 {
        current = rgba(WHITE);
        color = rgba(TRANSPARENT);
    }
    // `ItemSlot.GetItemLight(ref currentColor, num)`.
    let mut unused_scale: f32 = 1.0;
    let current = arr(item_get_light(current, &mut unused_scale, num, 1.0, env.ess_scale, env.disco));
    let effects = if i.cursor_item_icon_reversed { FLIP_HORIZONTALLY } else { 0 };
    let (mx, my) = (i.mouse[0], i.mouse[1]);
    out.drawn = true;

    if num > 0 {
        let num3 = 10 + i.cursor_item_icon_push;
        // `Item.GetDrawHitbox(num, null).Size() * num2 * 0.5f`, added to the mouse plus `num3`.
        let hb = (i.draw_hitbox)(num);
        let vector = [hb[0] as f32 * num2 * 0.5, hb[1] as f32 * num2 * 0.5];
        let center = [(mx + num3) as f32 + vector[0], (my + num3) as f32 + vector[1]];
        let moves = hb[1] < assets.get(&format!("Images/Item_{num}")).size[1] as i32;
        draw_item_icon(batch, assets, env, num, center, num2, current, moves)?;
        // `num == heldItem.type && TryGetAmmo(...)`: the ammo icon, drawn at the mouse plus 10 plus its offset.
        if num == sel.type_ {
            if let Some(am) = try_get_ammo(&sel, i.inventory, i.wand_ammo.as_ref()) {
                let scale = num2 * am.scale;
                let t = am.item.type_;
                let alpha = item_get_alpha(t, rgba(am.color), am.item.alpha, env.g_fade, env.disco);
                let tex = assets.get(&format!("Images/Item_{t}"));
                let src = (i.draw_hitbox)(t);
                let pos = [(mx + 10) as f32 + am.offset[0], (my + 10) as f32 + am.offset[1]];
                batch.draw(tex.id, tex.size, Some([0, 0, src[0], src[1]]), Dst::Pos(pos), arr(alpha), 0.0, [0.0, 0.0], [scale, scale], effects, 0.0)?;
            }
        }
    }
    if !i.cursor_item_icon_text.is_empty() {
        out.cursor_text = Some(i.cursor_item_icon_text.to_string());
    }
    // The dye tint of the selected row, when no cursor icon is set (`cursorItemIconID == 0`), at the mouse plus 10.
    if cursor_id == 0 && i.selected_color != TRANSPARENT {
        let t = sel.type_;
        let tex = assets.get(&format!("Images/Item_{t}"));
        let src = (i.draw_hitbox)(t);
        let pos = [(mx + 10) as f32, (my + 10) as f32];
        batch.draw(tex.id, tex.size, Some([0, 0, src[0], src[1]]), Dst::Pos(pos), arr(color), 0.0, [0.0, 0.0], [num2, num2], 0, 0.0)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::ui::UiCall;
    use trs_render::{Blend, SpriteSampler};

    fn assets() -> Assets {
        let mut a = Assets::new();
        for t in [1, 1071, 5, 1543] {
            a.add(&format!("Images/Item_{t}"), 16, 16);
        }
        a
    }

    fn item(t: i32, stack: i32) -> ItemRecord {
        ItemRecord { type_: t, stack, alpha: 0, ..ItemRecord::default() }
    }

    fn paint(stack: i32, paint: u8) -> ItemRecord {
        ItemRecord { type_: 1, stack, paint, ..ItemRecord::default() }
    }

    fn env() -> ItemLightEnv {
        ItemLightEnv { ess_scale: 1.0, g_fade: 0, disco: [0, 0, 0], item_ticks: 0 }
    }

    /// One draw of the batch: the texture's asset name, the destination, the colour, the source, the origin and the scale.
    #[derive(Debug, Clone, PartialEq)]
    struct Draw {
        name: String,
        pos: [f32; 2],
        color: [u8; 4],
        src: Option<[i32; 4]>,
        scale: [f32; 2],
        fx: u8,
    }

    fn run(i: &InteractIn, a: &Assets) -> (Vec<Draw>, InteractOut) {
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let out = draw_interact_icon(&mut batch, a, &env(), i).unwrap();
        batch.end().unwrap();
        let draws = batch
            .calls()
            .iter()
            .filter_map(|c| match c {
                UiCall::Texture { texture, src, dst, color, scale, fx, .. } => {
                    let pos = match dst {
                        Dst::Pos(p) => *p,
                        Dst::Rect(r) => [r[0] as f32, r[1] as f32],
                    };
                    Some(Draw { name: a.name(*texture).to_string(), pos, color: *color, src: *src, scale: *scale, fx: *fx })
                }
                _ => None,
            })
            .collect();
        (draws, out)
    }

    /// The draw size of every item: 16 x 16 (the test hitbox).
    fn hitbox(_t: i32) -> [i32; 2] {
        [16, 16]
    }

    fn base<'a>(inv: &'a [ItemRecord], text: &'a str) -> InteractIn<'a> {
        InteractIn {
            mouse: [300, 200],
            hovering_npc: false,
            mouse_interface: false,
            inventory: inv,
            selected: 0,
            selected_color: TRANSPARENT,
            held_display: inv[0].type_,
            cursor_item_icon_id: 0,
            cursor_item_icon_push: 0,
            cursor_item_icon_reversed: false,
            cursor_item_icon_enabled: true,
            cursor_item_icon_text: text,
            mouse_item_air: true,
            mouse_item_type: 0,
            cache_time: 0,
            cache_item_id: 0,
            cursor_scale: 1.0,
            wand_ammo: None,
            draw_hitbox: &hitbox,
        }
    }

    #[test]
    fn with_ammo_draws_the_held_icon_and_the_paint_row_at_its_offset() {
        // The paint roller (1071) with a paint row at 54: the ammo icon of 22 px, at the mouse plus 10 plus 22.
        let mut inv = vec![item(1071, 1)];
        inv.resize(58, ItemRecord::default());
        inv[54] = paint(3, 7);
        let i = base(&inv, "");
        let (d, out) = run(&i, &assets());
        assert!(out.drawn);
        assert_eq!(out.cursor_text, None);
        assert_eq!(d.len(), 2, "held icon and ammo icon: {d:?}");
        // The held icon: centre (300 + 10 + 16 * 1 * 0.5, 200 + 10 + 8) = (318, 218).
        assert_eq!(d[0].name, "Images/Item_1071");
        assert_eq!(d[0].pos, [318.0, 218.0]);
        assert_eq!(d[0].scale, [1.0, 1.0]);
        // The ammo: scale 0.8, at (310 + 22, 210 + 22), source the 16 x 16 hitbox.
        assert_eq!(d[1].name, "Images/Item_1");
        assert_eq!(d[1].pos, [332.0, 232.0]);
        assert_eq!(d[1].scale, [0.8, 0.8]);
        assert_eq!(d[1].src, Some([0, 0, 16, 16]));
        assert_eq!(d[1].fx, 0);
    }

    #[test]
    fn without_ammo_draws_only_the_held_icon() {
        // A pickaxe (type 5 here) with no paint row: no ammo icon, no dye, no text.
        let inv = vec![item(5, 1)];
        let mut inv = inv;
        inv.resize(58, ItemRecord::default());
        let i = base(&inv, "");
        let (d, out) = run(&i, &assets());
        assert!(out.drawn);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0].name, "Images/Item_5");
        assert_eq!(d[0].pos, [318.0, 218.0]);
    }

    #[test]
    fn tile_interact_icon_replaces_the_held_icon_white_with_text_and_no_dye() {
        // A cursor item icon (type 1543 here, a tile's interact icon) with a text: the icon is drawn White-lit, the text is
        // returned for the caller's MouseText, and the selected row's dye is NOT drawn (cursorItemIconID != 0).
        let mut inv = vec![item(5, 1)];
        inv.resize(58, ItemRecord::default());
        let mut i = base(&inv, "Chest");
        i.cursor_item_icon_id = 1543;
        i.cursor_item_icon_enabled = true;
        i.cursor_item_icon_push = 2;
        i.cursor_item_icon_reversed = true;
        i.selected_color = [200, 0, 0, 255];
        let (d, out) = run(&i, &assets());
        assert!(out.drawn);
        assert_eq!(out.cursor_text.as_deref(), Some("Chest"));
        // Only the cursor icon: the held type 5 is not drawn, the ammo (num != held type) is not drawn, no dye.
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0].name, "Images/Item_1543");
        // num3 = 10 + push 2 = 12: centre (300 + 12 + 8, 200 + 12 + 8).
        assert_eq!(d[0].pos, [320.0, 220.0]);
        // The White colour path: the colour is the helper composition of White (the held row's colour is not used).
        let e = env();
        let mut unused: f32 = 1.0;
        let light = item_get_light(rgba(WHITE), &mut unused, 1543, 1.0, e.ess_scale, e.disco);
        assert_eq!(d[0].color, arr(item_get_alpha(1543, light, 0, e.g_fade, e.disco)));
    }

    #[test]
    fn npc_hover_or_mouse_interface_draws_nothing() {
        let mut inv = vec![item(5, 1)];
        inv.resize(58, ItemRecord::default());
        let mut i = base(&inv, "");
        i.hovering_npc = true;
        let (d, out) = run(&i, &assets());
        assert!(d.is_empty() && !out.drawn);
    }

    #[test]
    fn try_get_ammo_paint_scraper_takes_offset_28_and_none_without_paint() {
        let mut inv = vec![item(1544, 1)];
        inv.resize(58, ItemRecord::default());
        let held = inv[0];
        assert!(try_get_ammo(&held, &inv, None).is_none(), "no paint row: false");
        inv[10] = paint(0, 4);
        assert!(try_get_ammo(&held, &inv, None).is_none(), "a row with no stack is not paint");
        inv[10] = paint(2, 0);
        let mut inv2 = inv.clone();
        inv2[11] = ItemRecord { type_: 2, stack: 1, paint_coating: 9, ..ItemRecord::default() };
        let am = try_get_ammo(&held, &inv2, None).unwrap();
        let ammo_type = am.item.type_;
        assert_eq!(ammo_type, 2, "the coating row (slot 11) is the first paint-or-coating row");
        assert_eq!(am.offset, [28.0, 28.0]);
        assert_eq!(am.scale, 0.8);
    }
}
