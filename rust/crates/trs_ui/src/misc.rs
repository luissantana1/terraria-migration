//! Base widgets of vanilla's `GameContent/UI/Elements`, part 2 (plan 70, 8b3b), slice 1: `UIHorizontalSeparator`,
//! `UIVerticalSeparator` (UIHorizontalSeparator.cs, UIVerticalSeparator.cs), `UICyclingImage` (UICyclingImage.cs) and
//! `UIParticleLayer` (UIParticleLayer.cs, with the `ParticleRenderer` it owns, `Graphics/Renderers`), ported 1:1. The
//! particles themselves are the caller's (`IParticle`): the layer only keeps, updates, removes and draws them.

use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::Rc;

use trs_render::ui::{UiBatch, UiError};

use crate::draw::{dst_rect, Tex};
use crate::style::CalculatedStyle;
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{set_size, Image, Widget};

// ---- UIHorizontalSeparator and UIVerticalSeparator ----

/// A separator's texture and colour. `UIHorizontalSeparator` keeps `EdgeWidth` at 0 (its constructor's parameter of that name
/// shadows the field, so vanilla never sets the field).
#[derive(Clone, Debug, PartialEq)]
pub struct Separator {
    pub texture: Tex,
    pub color: [u8; 4],
    pub edge_width: i32,
}

impl Separator {
    /// `UIHorizontalSeparator.DrawSelf`: `Utils.DrawPanel(texture, EdgeWidth, 0, sb, Position().Floor(), Width, Color)`.
    pub fn draw_horizontal(&self, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
        let p = dims.position();
        draw_panel(self.texture, self.edge_width, 0, [p[0].floor(), p[1].floor()], dims.width, self.color, batch)
    }

    /// `UIVerticalSeparator.DrawSelf`: `spriteBatch.Draw(texture, dimensions.ToRectangle(), Color)`.
    pub fn draw_vertical(&self, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
        batch.draw_rect(self.texture.id, self.texture.size, None, dst_rect(dims), self.color)
    }
}

/// `Utils.DrawPanel` (Utils.cs 2782-2789): the left edge at its own size, the middle stretched to the width, and the right
/// edge at its own size. A source of zero width (the edge 0) draws nothing (the 2026-12-08 rule of the sprite layer).
pub fn draw_panel(tex: Tex, edge_width: i32, edge_shove: i32, pos: [f32; 2], width: f32, color: [u8; 4], batch: &mut UiBatch) -> Result<(), UiError> {
    let tw = tex.size[0] as i32;
    let th = tex.size[1] as i32;
    let e = edge_width;
    batch.draw_at(tex.id, tex.size, Some([0, 0, e, th]), pos, color, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
    let mid_w = tw - (e + edge_shove) * 2;
    let scale_x = (width - (e * 2) as f32) / mid_w as f32;
    batch.draw_at(
        tex.id,
        tex.size,
        Some([e + edge_shove, 0, mid_w, th]),
        [pos[0] + e as f32, pos[1]],
        color,
        0.0,
        [0.0; 2],
        [scale_x, 1.0],
        0,
        0.0,
    )?;
    batch.draw_at(tex.id, tex.size, Some([tw - e, 0, e, th]), [pos[0] + width - e as f32, pos[1]], color, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)
}

// ---- UICyclingImage (UICyclingImage.cs) ----

/// `UICyclingImage : UIImage`: the image changes to the next texture of its list every `FramesPerCycle` updates. The counter
/// is per `Update` call (vanilla's `++_framesCounted` in `Update`), not a clock.
#[derive(Clone, Debug, PartialEq)]
pub struct CyclingImage {
    pub image: Image,
    pub frames: Vec<Tex>,
    pub frames_per_cycle: i32,
    pub current: usize,
    pub counted: i32,
}

/// `UICyclingImage.Update`'s own part, after `base.Update` (no children here). `SetImage` resizes the element to the new
/// texture (`AllowResizingDimensions`), as `UIImage.SetImage` does.
pub fn cycling_update(tree: &mut ElementTree, id: NodeId) {
    let next = {
        let Widget::CyclingImage(c) = &mut tree.get_mut(id).widget else { return };
        c.counted += 1;
        if c.counted < c.frames_per_cycle {
            return;
        }
        c.counted = 0;
        c.current += 1;
        if c.current >= c.frames.len() {
            c.current = 0;
        }
        let t = c.frames[c.current];
        c.image.texture = t;
        t
    };
    set_size(tree, id, next.size[0] as f32, next.size[1] as f32);
}

// ---- UIParticleLayer (UIParticleLayer.cs, Graphics/Renderers/ParticleRenderer.cs) ----

/// `ParticleRendererSettings`: the anchor position the particles read (set by the layer's `Recalculate`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleSettings {
    pub anchor: [f32; 2],
}

/// `IParticle`: a particle of a layer. Its random draws and timers are the particle's own (the caller's type decides them);
/// the layer owns no clock.
pub trait Particle: Debug {
    /// `ShouldBeRemovedFromRenderer`.
    fn should_be_removed(&self) -> bool;
    /// `Update(ref settings)`.
    fn update(&mut self, settings: &ParticleSettings);
    /// `Draw(ref settings, spriteBatch)`.
    fn draw(&self, settings: &ParticleSettings, batch: &mut UiBatch) -> Result<(), UiError>;
}

/// `UIParticleLayer`: a `ParticleRenderer` drawn in the element. It ignores the mouse, its particles are updated once per
/// `Update` (the `OnUpdate` event, before the children), and its anchor follows the element (`Recalculate`).
#[derive(Clone, Debug)]
pub struct ParticleLayer {
    pub settings: ParticleSettings,
    pub anchor_percents: [f32; 2],
    pub anchor_pixels: [f32; 2],
    pub particles: Vec<Rc<RefCell<dyn Particle>>>,
}

impl ParticleLayer {
    /// `ParticleRenderer.Add`.
    pub fn add(&mut self, particle: Rc<RefCell<dyn Particle>>) {
        self.particles.push(particle);
    }

    /// `ParticleRenderer.Clear`: pooled particles would go back to their pool here; the port has none.
    pub fn clear(&mut self) {
        self.particles.clear();
    }

    /// `ParticleRenderer.Update`: a particle that asks to go is removed (its index is not advanced, as vanilla's `i--`), the
    /// others are updated in order.
    pub fn update(&mut self) {
        let mut i = 0;
        while i < self.particles.len() {
            if self.particles[i].borrow().should_be_removed() {
                self.particles.remove(i);
            } else {
                self.particles[i].borrow_mut().update(&self.settings);
                i += 1;
            }
        }
    }

    /// `ParticleRenderer.Draw`: each particle that is not to be removed, in order.
    pub fn draw(&self, batch: &mut UiBatch) -> Result<(), UiError> {
        for p in &self.particles {
            let p = p.borrow();
            if !p.should_be_removed() {
                p.draw(&self.settings, batch)?;
            }
        }
        Ok(())
    }
}

/// `UIParticleLayer.Recalculate`, after `base.Recalculate()`: the anchor is the rectangle's top left, plus its size times the
/// percent offset, plus the pixel offset (`AnchorPositionOffsetByPercents * r.Size()`, the vector product of the two).
pub fn after_recalculate(tree: &mut ElementTree, id: NodeId) {
    let dims = tree.dimensions(id).to_rectangle();
    let Widget::ParticleLayer(p) = &mut tree.get_mut(id).widget else { return };
    let top_left = [dims.x as f32, dims.y as f32];
    let size = [dims.width as f32, dims.height as f32];
    let a = p.anchor_percents;
    let px = p.anchor_pixels;
    p.settings.anchor = [top_left[0] + a[0] * size[0] + px[0], top_left[1] + a[1] * size[1] + px[1]];
}

/// `UIParticleLayer.DrawSelf`: `ParticleSystem.Draw(spriteBatch)`.
pub fn particle_draw(layer: &ParticleLayer, batch: &mut UiBatch) -> Result<(), UiError> {
    layer.draw(batch)
}

/// `UIParticleLayer`'s `OnUpdate` (`ParticleSystemUpdate`): `ParticleSystem.Update()`, before the children update.
pub fn particle_update(tree: &mut ElementTree, id: NodeId) {
    if let Widget::ParticleLayer(p) = &mut tree.get_mut(id).widget {
        p.update();
    }
}
