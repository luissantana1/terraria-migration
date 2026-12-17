//! The draw records of the follow-up layers (plan 70, `## 8i follow-up status`): Radial Hotbars, Town NPC House Banners and
//! Invasion Progress Bars. Each layer returns a list of [`LayerDraw`] in the C# call order (a pure function of its inputs: the
//! tests count and compare the records); [`draw_layer_records`] puts them on the batch. The records name textures by asset path
//! (`Assets::get`), as the other hand-laid draws do.

use trs_render::ui::{Dst, UiBatch, UiError};

use crate::draw::Assets;
use crate::item_tooltip::draw_inv_bg;
use crate::slot::{draw_inventory_slot, SlotDraw, SlotDrawError, SlotFrame};
use crate::coin::CoinDrawState;
use crate::textdraw::{draw_border_string, TextFonts, TextInput};

/// `SpriteEffects` as the batch takes them (XNA values).
pub const FX_NONE: u8 = 0;
pub const FX_FLIP_HORIZONTALLY: u8 = 1;
pub const FX_FLIP_VERTICALLY: u8 = 2;

/// One draw call of a layer.
#[derive(Clone, Debug, PartialEq)]
pub enum LayerDraw {
    /// `spriteBatch.Draw(texture, position, source, colour, rotation, origin, scale, effects, 0)`.
    Sprite { tex: String, src: Option<[i32; 4]>, pos: [f32; 2], color: [u8; 4], rotation: f32, origin: [f32; 2], scale: [f32; 2], effects: u8 },
    /// `Utils.DrawInvBG(spriteBatch, rect, colour)`.
    InvBg { rect: [i32; 4], color: [u8; 4] },
    /// `Utils.DrawBorderString(spriteBatch, text, position, colour, scale, anchorX, anchorY)`.
    BorderString { text: String, pos: [f32; 2], color: [u8; 4], scale: f32, anchor: [f32; 2] },
    /// `ItemSlot.Draw(spriteBatch, items, 14, slot, position, Color.White)` with `Main.inventoryScale` set to `draw.scale`.
    Slot { draw: SlotDraw },
}

#[derive(Debug, Clone, PartialEq)]
pub enum LayerDrawError {
    Ui(UiError),
    Slot(SlotDrawError),
    Chat(String),
}

impl From<UiError> for LayerDrawError {
    fn from(e: UiError) -> Self {
        LayerDrawError::Ui(e)
    }
}

impl From<SlotDrawError> for LayerDrawError {
    fn from(e: SlotDrawError) -> Self {
        LayerDrawError::Slot(e)
    }
}

/// Puts the records on the (open) batch, in order. `frame` is the slot draw's frame (only `Slot` records read it).
pub fn draw_layer_records(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, frame: &SlotFrame, input: &TextInput, records: &[LayerDraw]) -> Result<(), LayerDrawError> {
    for r in records {
        match r {
            LayerDraw::Sprite { tex, src, pos, color, rotation, origin, scale, effects } => {
                let t = assets.get(tex);
                batch.draw(t.id, t.size, *src, Dst::Pos(*pos), *color, *rotation, *origin, *scale, *effects, 0.0)?;
            }
            LayerDraw::InvBg { rect, color } => draw_inv_bg(batch, assets, *rect, *color)?,
            LayerDraw::BorderString { text, pos, color, scale, anchor } => {
                match draw_border_string(batch, fonts, text, *pos, *color, *scale, anchor[0], anchor[1], -1, input)? {
                    Ok(()) => {}
                    Err(e) => return Err(LayerDrawError::Chat(format!("{e:?}"))),
                }
            }
            LayerDraw::Slot { draw } => draw_inventory_slot(batch, assets, fonts, frame, draw, &CoinDrawState::default(), input)?,
        }
    }
    Ok(())
}
