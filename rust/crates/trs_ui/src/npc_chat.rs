//! The NPC chat bubble (plan 70, 8e3a): `Main.DrawNPCChatBubble` (Main.cs 44043-44069) and the bubble half of layer 1.1
//! `DrawInterface_1_1_DrawEmoteBubblesInWorld` (Main.cs 47462-47472): `EmoteBubble.DrawAll` runs first (trs_present), then the
//! bubble over the NPC that the hover chose (`currentNPCShowingChatBubble`), then the slot is cleared.
//!
//! Inputs (no snapshot change): the NPC row (`EntitySnap` fields `x`, `y`, `width`, `sprite_direction`, `type_`, `ai[0]`), the
//! screen (`Screen`: `screenPosition`, `screenHeight`, `gravDir`), and `mouseTextColor` (a client value). The slot is the output of
//! the NPC hover (`NpcStageOut::chat_bubble`, 8e1i), which the caller keeps as `Main.instance.currentNPCShowingChatBubble`.
//!
//! The bubble's own `SpriteBatch.Begin(ZoomMatrix)` and `_uiScaleMatrix` restore are not run here: the layer's matrix is the
//! caller's (as `sign_bubble`, 8c1). Checked at the live compare (plan 70, 8e3a gap 1).

use trs_render::ui::{UiBatch, UiError, FLIP_HORIZONTALLY, FLIP_VERTICALLY};

use crate::draw::Assets;
use crate::inworld::Screen;

/// `TextureAssets.Chat` (`Images\Chat`, AssetInitializer.cs 862).
pub const CHAT_BUBBLE: &str = "Images/Chat";

/// The NPC type whose bubble is lifted by 18 px while `ai[0]` is 5 (`npc[i].type == 637 && npc[i].ai[0] == 5f`).
pub const LIFTED_NPC_TYPE: i32 = 637;

/// The NPC row the bubble reads (`npc[i]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleNpc {
    /// `type` (netID).
    pub type_: i32,
    /// `position` (world pixels, the row's `x`, `y`).
    pub position: [f32; 2],
    /// `width` (the row's width in pixels).
    pub width: i32,
    /// `spriteDirection` (-1 faces left).
    pub sprite_direction: i8,
    /// `ai[0]`.
    pub ai0: f32,
}

/// The bubble's position and flip bits for one NPC, as `DrawNPCChatBubble` computes them (the same float order as the C#).
/// `tex` is the size of `Images/Chat`. Returns `(position, fx)` where `fx` holds `FLIP_HORIZONTALLY` and/or `FLIP_VERTICALLY`.
pub fn bubble_position(npc: &BubbleNpc, screen: &Screen, tex: [u32; 2]) -> ([f32; 2], u8) {
    let chat_w = tex[0] as i32;
    let chat_h = tex[1] as i32;
    // int num = -(width / 2 + 8); float num2 = position.Y - Chat.Height - (int)screenPosition.Y;
    let mut num: i32 = -(npc.width / 2 + 8);
    let mut num2: f32 = npc.position[1] - chat_h as f32 - (screen.position[1] as i32) as f32;
    if npc.type_ == LIFTED_NPC_TYPE && npc.ai0 == 5.0 {
        num2 -= 18.0;
    }
    let mut fx = 0u8;
    if npc.sprite_direction == -1 {
        fx |= FLIP_HORIZONTALLY;
        num = npc.width / 2 + 8;
    }
    if screen.grav_dir != 1.0 {
        fx |= FLIP_VERTICALLY;
        num2 = screen.height as f32 - num2 - chat_h as f32;
    }
    // position.X + (float)(width / 2) - screenPosition.X - (float)(Chat.Width / 2) - (float)num
    let x = npc.position[0] + (npc.width / 2) as f32 - screen.position[0] - (chat_w / 2) as f32 - num as f32;
    ([x, num2], fx)
}

/// `Main.DrawNPCChatBubble(i)`: the bubble over one NPC, in `Images/Chat`, tinted with `mouseTextColor` on all four channels.
pub fn draw_npc_chat_bubble(batch: &mut UiBatch, assets: &Assets, screen: &Screen, npc: &BubbleNpc, mouse_text_color: u8) -> Result<(), UiError> {
    let tex = assets.get(CHAT_BUBBLE);
    let (pos, fx) = bubble_position(npc, screen, tex.size);
    let c = mouse_text_color;
    batch.draw_at(
        tex.id,
        tex.size,
        Some([0, 0, tex.size[0] as i32, tex.size[1] as i32]),
        pos,
        [c, c, c, c],
        0.0,
        [0.0, 0.0],
        [1.0, 1.0],
        fx,
        0.0,
    )
}

/// The error of the layer: the slot does not name a row of `npcs` (vanilla's `npc[i]` would throw).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatBubbleError {
    SlotOutOfRange(i32),
    Draw(UiError),
}

impl From<UiError> for ChatBubbleError {
    fn from(e: UiError) -> Self {
        ChatBubbleError::Draw(e)
    }
}

/// The bubble half of layer 1.1 (Main.cs 47467-47471): when `slot` (`currentNPCShowingChatBubble`) is not -1, the bubble of
/// `npcs[slot]` is drawn; then the slot is ALWAYS reset to -1, as vanilla does (the hover sets it again next frame).
/// `Ok(true)` when a bubble was drawn.
pub fn draw_chat_bubble_layer(batch: &mut UiBatch, assets: &Assets, screen: &Screen, npcs: &[BubbleNpc], slot: &mut i32, mouse_text_color: u8) -> Result<bool, ChatBubbleError> {
    let mut drawn = false;
    let result = if *slot != -1 {
        match usize::try_from(*slot).ok().and_then(|i| npcs.get(i)) {
            Some(npc) => {
                draw_npc_chat_bubble(batch, assets, screen, npc, mouse_text_color)?;
                drawn = true;
                Ok(true)
            }
            None => Err(ChatBubbleError::SlotOutOfRange(*slot)),
        }
    } else {
        Ok(false)
    };
    *slot = -1;
    result.map(|_| drawn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::{Blend, SpriteSampler};

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn assets() -> Assets {
        let mut a = Assets::new();
        a.add(CHAT_BUBBLE, 34, 22);
        a
    }

    fn screen(grav: f32) -> Screen {
        Screen { width: 1152, height: 864, position: [5900.0, 4400.0], mouse: [0, 0], grav_dir: grav }
    }

    fn npc(sprite: i8, ai0: f32, type_: i32) -> BubbleNpc {
        BubbleNpc { type_, position: [6000.0, 4500.0], width: 20, sprite_direction: sprite, ai0 }
    }

    #[test]
    fn right_facing_npc_bubble_sits_left_of_the_npc_centre() {
        // num = -(10 + 8) = -18; num2 = 4500 - 22 - 4400 = 78; x = 6000 + 10 - 5900 - 17 + 18 = 111.
        let (pos, fx) = bubble_position(&npc(1, 0.0, 1), &screen(1.0), [34, 22]);
        assert_eq!(pos, [111.0, 78.0]);
        assert_eq!(fx, 0);
    }

    #[test]
    fn left_facing_npc_flips_the_bubble_and_moves_it_the_other_way() {
        // num = 18; x = 110 - 17 - 18 = 75; flipped horizontally.
        let (pos, fx) = bubble_position(&npc(-1, 0.0, 1), &screen(1.0), [34, 22]);
        assert_eq!(pos, [75.0, 78.0]);
        assert_eq!(fx, FLIP_HORIZONTALLY);
    }

    #[test]
    fn the_lift_of_18_px_applies_to_type_637_at_ai0_5_only() {
        let (lifted, _) = bubble_position(&npc(1, 5.0, 637), &screen(1.0), [34, 22]);
        assert_eq!(lifted[1], 78.0 - 18.0);
        let (other_ai, _) = bubble_position(&npc(1, 4.0, 637), &screen(1.0), [34, 22]);
        assert_eq!(other_ai[1], 78.0);
        let (other_type, _) = bubble_position(&npc(1, 5.0, 638), &screen(1.0), [34, 22]);
        assert_eq!(other_type[1], 78.0);
    }

    #[test]
    fn gravity_flip_mirrors_the_bubble_about_the_screen_height() {
        // num2 = 864 - 78 - 22 = 764, flipped vertically.
        let (pos, fx) = bubble_position(&npc(1, 0.0, 1), &screen(-1.0), [34, 22]);
        assert_eq!(pos, [111.0, 764.0]);
        assert_eq!(fx, FLIP_VERTICALLY);
    }

    #[test]
    fn the_draw_is_one_sprite_at_the_position_with_the_mouse_text_tint() {
        let a = assets();
        let mut batch = begun();
        draw_npc_chat_bubble(&mut batch, &a, &screen(1.0), &npc(-1, 0.0, 1), 128).unwrap();
        let sprites = batch.sprites();
        assert_eq!(sprites.len(), 1);
        assert_eq!([sprites[0].dst[0], sprites[0].dst[1]], [75.0, 78.0]);
        assert!(sprites[0].flip_x);
        let c = 128.0 / 255.0;
        // The batch stores the tint premultiplied: alpha is c, and each colour channel is c * c.
        assert!((sprites[0].color[3] - c).abs() < 1e-3 && (sprites[0].color[0] - c * c).abs() < 1e-3);
    }

    #[test]
    fn the_layer_draws_the_chosen_bubble_and_always_clears_the_slot() {
        let a = assets();
        let npcs = [npc(1, 0.0, 1), npc(1, 0.0, 2)];
        let mut batch = begun();
        let mut slot = 1;
        assert_eq!(draw_chat_bubble_layer(&mut batch, &a, &screen(1.0), &npcs, &mut slot, 255), Ok(true));
        assert_eq!(slot, -1);
        assert_eq!(batch.sprites().len(), 1);
    }

    #[test]
    fn the_layer_with_no_slot_draws_nothing_and_stays_at_minus_one() {
        let a = assets();
        let mut batch = begun();
        let mut slot = -1;
        assert_eq!(draw_chat_bubble_layer(&mut batch, &a, &screen(1.0), &[], &mut slot, 255), Ok(false));
        assert_eq!(slot, -1);
        assert!(batch.sprites().is_empty());
    }

    #[test]
    fn a_slot_past_the_rows_is_an_error_and_the_slot_is_still_cleared() {
        let a = assets();
        let mut batch = begun();
        let mut slot = 3;
        let r = draw_chat_bubble_layer(&mut batch, &a, &screen(1.0), &[npc(1, 0.0, 1)], &mut slot, 255);
        assert_eq!(r, Err(ChatBubbleError::SlotOutOfRange(3)));
        assert_eq!(slot, -1);
        assert!(batch.sprites().is_empty());
    }
}
