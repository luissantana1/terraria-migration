//! `UICharacter` (GameContent/UI/Elements/UICharacter.cs, plan 70, 8g2a): the character preview box of a list item and of the
//! creation screen. The element draws its back panel (`Images/UI/PlayerBackground`) and then the player body. The body is drawn
//! by the player draw crate, so the element only records WHERE the body goes ([`CharacterPreview::body_position`]); the caller
//! draws the player (its animation frame, dyes, clone and pet projectile are the caller's, decision 128 pattern).
//!
//! The caller hands the finished body over before the draw ([`CharacterPreview::figure`]).
//!
//! Not ported here: the animation frame (`UpdateAnim`, from `GlobalTimeWrappedHourly`) and `PrepareAction` (the caller's
//! callback before the frame), the pet projectile's dummy (`PreparePetProjectiles`, the caller reads `has_pet`), and the
//! `PointClamp` sampler (`OverrideSamplerState`), which the caller applies to the body draw.

use trs_render::ui::{UiBatch, UiError};
use trs_render::Sprite;

use crate::draw::Tex;
use crate::style::CalculatedStyle;

/// `Images/UI/PlayerBackground`: the back panel of the preview.
pub const BACK_TEXTURE: &str = "Images/UI/PlayerBackground";

/// The body the preview shows: the player's `width` and `height` (the `Player` fields, in pixels) and whether the player's
/// misc slot 0 holds a pet item (`PreparePetProjectiles`: a pet moves the body 10 pixels left).
#[derive(Clone, Debug, PartialEq)]
pub struct BodyIn {
    pub width: i32,
    pub height: i32,
    pub has_pet: bool,
}

/// `UICharacter`: a 59 by 58 box (the constructor's `Width.Set(59)` and `Height.Set(58)`; the caller sets the size when it
/// places the element).
#[derive(Clone, Debug)]
pub struct CharacterPreview {
    pub back: Tex,
    pub has_back_panel: bool,
    /// `_animated` (`SetAnimated`): the caller animates the body while this is set.
    pub animated: bool,
    /// `_characterScale`.
    pub character_scale: f32,
    /// The caller's key of the player (the saved file's id, decision 128).
    pub id: String,
    pub body: BodyIn,
    /// The body's quads, from the player's top left, already in scale.
    pub figure: Vec<Sprite>,
}

/// Draws quads that were made around (0, 0) at `at`.
pub fn draw_figure(figure: &[Sprite], at: [f32; 2], batch: &mut UiBatch) -> Result<(), UiError> {
    figure.iter().try_for_each(|s| batch.push(Sprite { dst: [s.dst[0] + at[0], s.dst[1] + at[1], s.dst[2], s.dst[3]], ..*s }))
}

/// A body draw the caller makes: the player `id`, its origin in the box (`position`, before the caller adds the screen
/// position), the `scale` and whether it is `animated`.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyDraw {
    pub id: String,
    pub position: [f32; 2],
    pub scale: f32,
    pub animated: bool,
}

impl CharacterPreview {
    /// `DrawSelf`'s back panel: `spriteBatch.Draw(_texture, dimensions.Position(), White)` when `_drawsBackPanel`.
    pub fn draw_self(&self, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
        if self.has_back_panel {
            batch.draw_rect(self.back.id, self.back.size, None, [dims.x as i32, dims.y as i32, self.back.size[0] as i32, self.back.size[1] as i32], [255; 4])?;
        }
        draw_figure(&self.figure, self.body_position(dims), batch)
    }

    /// `GetPlayerPosition` (the body's origin in the box, before the caller adds the screen position): the box centre minus
    /// half the player's size (`width >> 1`, `height >> 1`), and 10 pixels left with a pet.
    pub fn body_position(&self, dims: CalculatedStyle) -> [f32; 2] {
        let mut x = dims.x + dims.width * 0.5 - (self.body.width >> 1) as f32;
        let y = dims.y + dims.height * 0.5 - (self.body.height >> 1) as f32;
        if self.body.has_pet {
            x -= 10.0;
        }
        [x, y]
    }
}
