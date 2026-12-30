//! `Main.DrawFPS`: the frames of the last second, at the top left of the menu and at the bottom left of the game. Vanilla writes its updates, liquids
//! and quality beside them, for its makers; here only what a player asks for.

use std::time::{Duration, Instant};

use trs_render::ui::{UiBatch, UiError};
use trs_ui::textdraw::{draw_border_string_four_way, FontId, TextFonts};

use crate::hud_inputs::HudScreen;

/// Counted whether it is shown or not, so that there is a number at once.
pub struct Fps {
    since: Instant,
    frames: u32,
    shown: u32,
}

impl Fps {
    pub fn new(now: Instant) -> Fps {
        Fps { since: now, frames: 0, shown: 0 }
    }

    pub fn frame(&mut self, now: Instant) {
        self.frames += 1;
        let time = now.saturating_duration_since(self.since);
        if time >= Duration::from_secs(1) {
            self.shown = (f64::from(self.frames) / time.as_secs_f64()).round() as u32;
            (self.since, self.frames) = (now, 0);
        }
    }

    pub fn draw(&self, batch: &mut UiBatch, fonts: &TextFonts, screen: &HudScreen, title: bool) -> Result<(), UiError> {
        let text: Vec<u16> = format!("{} FPS", self.shown).encode_utf16().collect();
        let y = if title { 4.0 } else { screen.height as f32 - 24.0 };
        batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(screen.ui_scale)))?;
        let drawn = draw_border_string_four_way(batch, fonts, FontId::MouseText, &text, 4.0, y, [255; 4], [0, 0, 0, 255], [0.0; 2], 1.0);
        batch.end().and(drawn.map(|_| ()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_how_many_frames_a_second_has() {
        let start = Instant::now();
        let mut f = Fps::new(start);
        (1..=143).for_each(|k| f.frame(start + Duration::from_secs_f64(f64::from(k) / 144.0)));
        assert_eq!(f.shown, 0, "no second is over");
        f.frame(start + Duration::from_secs(1));
        assert_eq!(f.shown, 144);
        // A standstill of two seconds counts as such.
        f.frame(start + Duration::from_secs(3));
        assert_eq!(f.shown, 1);
    }
}
