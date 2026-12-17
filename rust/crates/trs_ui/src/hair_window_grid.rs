//! The hair window's style grid (plan 70, 8e3i): `Main.DrawHairWindow` 45017-45062 (15 cells, 5 per row, 56 px apart) and the
//! unlock list it reads (`Hairstyles.AvailableHairstyles`, a caller input: the list is managed, achievement and save data).
//!
//! Each cell: the background (`Inventory_Back14` when the cell is the player's hair, else `Inventory_Back8`, both at colour
//! `(200, 200, 200, 200)`), the hover frame (the `PanelBorder` spliced panel in `OurFavoriteColor`) and the click (the hair
//! becomes the cell's style, the release is consumed, sound 12), then the figure: the body layers through the caller's
//! `body` callback (`Players[0, 0..2]`: the skin, the shirt layer and the eyes, with the player's colours; the body textures
//! are not in this module), then the hair texture `Player_Hair_{style + 1}` in `selColor` at `GetHairDrawOffset * Directions`
//! (the offset is a caller input: a method of the player's data).
//!
//! The cell's figure is positioned as vanilla: `x = cell_x + 52 / 2 - hair_width / 2`, `y = cell_y + 4`.
//! The index `hairStart + m` outside the list is `HairError::Index` (vanilla throws). With fewer than 15 styles the grid cannot
//! be drawn; the list the port gets must hold at least 15 entries past `hairStart`.
//!
//! Client-kept state: `hair_start` and `sel_color` (`HairState`). Out values: `SetHair`, the sound 12 and the release consumed
//! flag. The player's hair is `input.hair` at the start and follows the click for the later cells of the frame (vanilla writes
//! `player.hair` in place).

use trs_render::ui::{Margins, UiBatch};

use crate::picker_state::PickerState;
use crate::chat::Rgba;
use crate::draw::Assets;
use crate::hair_window::{strict_hit, HairError, HairEvent, HairLayout, HairMouse, HairOut, HairState, BACK_COLOR, SOUND_SELECT};
use crate::link_points::LinkPointOut;
use crate::npc_chat_portrait::OUR_FAVORITE;

/// `TextureAssets.InventoryBack` (`Images\Inventory_Back`, the cell size), `InventoryBack8` and `InventoryBack14`.
pub const INVENTORY_BACK: &str = "Images/Inventory_Back";
pub const INVENTORY_BACK8: &str = "Images/Inventory_Back8";
pub const INVENTORY_BACK14: &str = "Images/Inventory_Back14";
/// `Images/UI/PanelBorder`: the hover frame (`Utils.DrawSplicedPanel`).
pub const PANEL_BORDER: &str = "Images/UI/PanelBorder";
/// The cells: 15 in rows of 5, 56 px apart.
pub const CELLS: i32 = 15;
pub const COLUMNS: i32 = 5;
pub const CELL: i32 = 56;
/// The height of the hair draw's source rectangle (`new Rectangle(0, 0, width, 56)`).
pub const FIGURE_HEIGHT: i32 = 56;

/// The hair texture of a style: `Images/Player_Hair_{style + 1}` (`AssetInitializer`).
pub fn hair_texture_name(style: i32) -> String {
    format!("Images/Player_Hair_{}", style + 1)
}

/// The body layers of one cell, for the caller's `body` callback: the cell's style, the figure's top left (`x`, `y` as the
/// vanilla floats), the hair texture's width (the body's source width), and the player's skin and eye colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellBody {
    pub style: i32,
    pub pos: [f32; 2],
    pub hair_width: i32,
    pub skin: Rgba,
    pub eye: Rgba,
}

/// The grid's inputs.
pub struct GridIn<'a> {
    /// The mouse (`mouseX`, `mouseY`, `mouseLeft`, `mouseLeftRelease`).
    pub mouse: HairMouse,
    /// `player.hair` at the grid's start (after the picker).
    pub hair: i32,
    /// `Hairstyles.AvailableHairstyles` (refreshed by `UpdateUnlocks` before the window's draw).
    pub available: &'a [i32],
    /// `player.skinColor` and `player.eyeColor`.
    pub skin: Rgba,
    pub eye: Rgba,
    /// `player.GetHairDrawOffset(style, hatHair: false) * player.Directions`.
    pub hair_offset: &'a dyn Fn(i32) -> [f32; 2],
}

/// The grid (Main.cs 45017-45062). `body` draws the body layers of each cell (called once per cell, before the hair).
pub fn draw_grid(
    batch: &mut UiBatch,
    assets: &Assets,
    layout: &HairLayout,
    state: &mut HairState,
    picker: &PickerState,
    input: &GridIn,
    body: &mut dyn FnMut(&mut UiBatch, &Assets, &CellBody) -> Result<(), HairError>,
    out: &mut HairOut,
) -> Result<(), HairError> {
    let inv = assets.get(INVENTORY_BACK);
    let (bw, bh) = (inv.size[0] as i32, inv.size[1] as i32);
    let [gx, gy] = layout.grid;
    let mut hair = input.hair;
    let mut release = input.mouse.left_release;
    for m in 0..CELLS {
        let index = state.hair_start + m;
        let style = usize::try_from(index)
            .ok()
            .and_then(|i| input.available.get(i).copied())
            .ok_or(HairError::Index { index, len: input.available.len() })?;
        let x = gx + (m % COLUMNS) * CELL;
        let y = gy + (m / COLUMNS) * CELL;
        // `SetPosition(2605 + m, new Vector2(num30, num31) + InventoryBack.Size() * 0.75f)` (Main.cs 45024-45025).
        out.link_points.push(LinkPointOut { id: 2605 + m, position: [x as f32 + inv.size[0] as f32 * 0.75, y as f32 + inv.size[1] as f32 * 0.75] });

        // The background: the player's own style is the lit cell.
        let back = assets.get(if hair == style { INVENTORY_BACK14 } else { INVENTORY_BACK8 });
        batch.draw_at(back.id, back.size, Some([0, 0, bw, bh]), [x as f32, y as f32], BACK_COLOR, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;

        // The hover frame and the click (`mouseLeftRelease = false`, the hair, the sound).
        if strict_hit(input.mouse, x, y, bw, bh) {
            let p = assets.get(PANEL_BORDER);
            let (pw, ph) = (p.size[0] as i32, p.size[1] as i32);
            let margins = Margins { left: pw / 2 - 1, right: pw / 2 - 1, top: ph / 2 - 1, bottom: ph / 2 - 1 };
            batch.nine_slice(p.id, p.size, [x, y, bw, bh], margins, OUR_FAVORITE)?;
            if input.mouse.left && release {
                release = false;
                out.mouse_left_release_cleared = true;
                hair = style;
                out.events.push(HairEvent::SetHair(style));
                out.events.push(HairEvent::Sound(SOUND_SELECT));
            }
        }

        // The figure: the body layers, then the hair.
        let hair_tex = assets.get(&hair_texture_name(style));
        let hw = hair_tex.size[0] as i32;
        let fx = x + bw / 2 - hw / 2;
        let fy = y + 4;
        body(batch, assets, &CellBody { style, pos: [fx as f32, fy as f32], hair_width: hw, skin: input.skin, eye: input.eye })?;
        let off = (input.hair_offset)(style);
        batch.draw_at(
            hair_tex.id,
            hair_tex.size,
            Some([0, 0, hw, FIGURE_HEIGHT]),
            [fx as f32 + off[0], fy as f32 + off[1]],
            picker.sel_color,
            0.0,
            [0.0, 0.0],
            [1.0, 1.0],
            0,
            0.0,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picker_state::PickerState;
    use crate::hair_window::{hair_layout, HAIR_BACK};
    use crate::mouse_text::test_support::assets as base_assets;
    use trs_render::{Blend, SpriteSampler};

    /// The unlock list of the fixture: 20 styles, not contiguous.
    const LIST: [i32; 20] = [3, 7, 11, 19, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40];

    fn assets(styles: &[i32]) -> Assets {
        let mut a = base_assets();
        a.add(HAIR_BACK, 300, 100);
        a.add(INVENTORY_BACK, 52, 52);
        a.add(INVENTORY_BACK8, 52, 52);
        a.add(INVENTORY_BACK14, 52, 52);
        a.add(PANEL_BORDER, 14, 14);
        for &s in styles {
            a.add(&hair_texture_name(s), 40, 56);
        }
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn input<'a>(mouse: HairMouse, hair: i32, available: &'a [i32], off: &'a dyn Fn(i32) -> [f32; 2]) -> GridIn<'a> {
        GridIn { mouse, hair, available, skin: [240, 200, 160, 255], eye: [30, 60, 90, 255], hair_offset: off }
    }

    #[test]
    fn fifteen_cells_are_drawn_in_rows_of_five_with_the_vanilla_figure_position() {
        let a = assets(&LIST);
        let l = hair_layout(1024, 768, 300, 100);
        let mut pk = PickerState::default();
        let mut st = HairState::default();
        let off = |_s: i32| [0.0f32, 0.0];
        let mut seen: Vec<CellBody> = Vec::new();
        let mut body = |_b: &mut UiBatch, _a: &Assets, c: &CellBody| {
            seen.push(*c);
            Ok(())
        };
        let mut out = HairOut::default();
        draw_grid(&mut begun(), &a, &l, &mut st, &mut pk, &input(HairMouse::default(), 0, &LIST, &off), &mut body, &mut out).unwrap();
        assert_eq!(seen.len(), 15, "one body per cell");
        let (gx, gy) = (l.grid[0], l.grid[1]);
        // Cell 0: x = gx + 26 - 20 (the 52 px cell, the 40 px hair), y = gy + 4.
        assert_eq!(seen[0].pos, [(gx + 6) as f32, (gy + 4) as f32]);
        assert_eq!(seen[0].style, 3);
        // Cell 4 is the last of row 0; cell 5 starts row 1 at gy + 56.
        assert_eq!(seen[4].pos, [(gx + 4 * 56 + 6) as f32, (gy + 4) as f32]);
        assert_eq!(seen[5].pos, [(gx + 6) as f32, (gy + 56 + 4) as f32]);
        // Cell 14: row 2, column 4.
        assert_eq!(seen[14].pos, [(gx + 4 * 56 + 6) as f32, (gy + 2 * 56 + 4) as f32]);
        assert_eq!(seen[14].style, LIST[14]);
        assert_eq!(seen[0].skin, [240, 200, 160, 255]);
        assert!(out.events.is_empty(), "no hover, no click, no event");
    }

    #[test]
    fn the_list_starts_at_hair_start() {
        let a = assets(&LIST);
        let l = hair_layout(1024, 768, 300, 100);
        let mut pk = PickerState::default();
        let mut st = HairState { hair_start: 5, ..HairState::default() };
        let off = |_s: i32| [0.0f32, 0.0];
        let mut seen: Vec<i32> = Vec::new();
        let mut body = |_b: &mut UiBatch, _a: &Assets, c: &CellBody| {
            seen.push(c.style);
            Ok(())
        };
        draw_grid(&mut begun(), &a, &l, &mut st, &mut pk, &input(HairMouse::default(), 0, &LIST, &off), &mut body, &mut HairOut::default()).unwrap();
        assert_eq!(seen, LIST[5..20].to_vec());
    }

    #[test]
    fn five_styles_cannot_fill_the_fifteen_cells() {
        let short = [3, 7, 11, 19, 25];
        let a = assets(&short);
        let l = hair_layout(1024, 768, 300, 100);
        let mut pk = PickerState::default();
        let mut st = HairState::default();
        let off = |_s: i32| [0.0f32, 0.0];
        let mut body = |_b: &mut UiBatch, _a: &Assets, _c: &CellBody| Ok(());
        let r = draw_grid(&mut begun(), &a, &l, &mut st, &mut pk, &input(HairMouse::default(), 0, &short, &off), &mut body, &mut HairOut::default());
        assert_eq!(r, Err(HairError::Index { index: 5, len: 5 }), "vanilla throws here; the port reports the index");
    }

    #[test]
    fn a_click_on_a_cell_sets_the_hair_once_and_consumes_the_release() {
        let a = assets(&LIST);
        let l = hair_layout(1024, 768, 300, 100);
        let mut pk = PickerState::default();
        let mut st = HairState::default();
        let off = |_s: i32| [0.0f32, 0.0];
        let (gx, gy) = (l.grid[0], l.grid[1]);
        // Cell 2 (style 11): the mouse inside its 52 px box, the release set.
        let mouse = HairMouse { x: gx + 2 * 56 + 10, y: gy + 10, left: true, left_release: true };
        let mut body = |_b: &mut UiBatch, _a: &Assets, _c: &CellBody| Ok(());
        let mut out = HairOut::default();
        draw_grid(&mut begun(), &a, &l, &mut st, &mut pk, &input(mouse, 0, &LIST, &off), &mut body, &mut out).unwrap();
        assert_eq!(out.events, vec![HairEvent::SetHair(11), HairEvent::Sound(12)]);
        assert!(out.mouse_left_release_cleared);
    }

    #[test]
    fn a_hover_without_the_release_does_nothing() {
        let a = assets(&LIST);
        let l = hair_layout(1024, 768, 300, 100);
        let mut pk = PickerState::default();
        let mut st = HairState::default();
        let off = |_s: i32| [0.0f32, 0.0];
        let (gx, gy) = (l.grid[0], l.grid[1]);
        let mouse = HairMouse { x: gx + 10, y: gy + 10, left: true, left_release: false };
        let mut body = |_b: &mut UiBatch, _a: &Assets, _c: &CellBody| Ok(());
        let mut out = HairOut::default();
        draw_grid(&mut begun(), &a, &l, &mut st, &mut pk, &input(mouse, 0, &LIST, &off), &mut body, &mut out).unwrap();
        assert!(out.events.is_empty());
        assert!(!out.mouse_left_release_cleared);
    }

    #[test]
    fn every_cell_draws_a_back_and_a_hair() {
        // The offset and the colour are the caller's values; this checks the sprite count only (one back and one hair per cell).
        let a = assets(&LIST);
        let l = hair_layout(1024, 768, 300, 100);
        let mut pk = PickerState { sel_color: [10, 20, 30, 255], ..PickerState::default() };
        let mut st = HairState::default();
        let off = |s: i32| [s as f32, 1.0];
        let mut body = |_b: &mut UiBatch, _a: &Assets, _c: &CellBody| Ok(());
        let mut out = HairOut::default();
        let mut batch = begun();
        draw_grid(&mut batch, &a, &l, &mut st, &mut pk, &input(HairMouse::default(), 0, &LIST, &off), &mut body, &mut out).unwrap();
        assert_eq!(batch.sprites().len(), 30, "a back and a hair per cell");
    }

    /// `SetPosition(2605 + m, (num30, num31) + InventoryBack.Size() * 0.75f)` (Main.cs 45024-45025). The fixture cell is 52 px, so
    /// the offset is 52 * 0.75 = 39. The cell origin is `num5 + (m % 5) * 56`, `num6 + (m / 5) * 56` (Main.cs 45030-45062: 56 a
    /// cell, back to `num5` after five cells). At UI scales 1.0, 1.5 and 2.0 the navigator stores the position times the scale.
    #[test]
    fn each_style_cell_records_its_point_at_the_hand_position() {
        let a = assets(&LIST);
        let l = hair_layout(1024, 768, 300, 100);
        let mut pk = PickerState::default();
        let mut st = HairState::default();
        let off = |_s: i32| [0.0f32, 0.0];
        let mut body = |_b: &mut UiBatch, _a: &Assets, _c: &CellBody| Ok(());
        let mut out = HairOut::default();
        draw_grid(&mut begun(), &a, &l, &mut st, &mut pk, &input(HairMouse::default(), 0, &LIST, &off), &mut body, &mut out).unwrap();
        assert_eq!(out.link_points.len(), 15);
        let (gx, gy) = (l.grid[0], l.grid[1]);
        for m in 0..15i32 {
            let (x, y) = (gx + (m % 5) * 56, gy + (m / 5) * 56);
            let want = [x as f32 + 39.0, y as f32 + 39.0];
            let got = out.link_points[m as usize];
            assert_eq!(got.id, 2605 + m);
            assert_eq!(got.position, want, "cell {m}");
            assert_eq!(got.stored(1.5), [want[0] * 1.5, want[1] * 1.5]);
            assert_eq!(got.stored(2.0), [want[0] * 2.0, want[1] * 2.0]);
        }
    }
}
