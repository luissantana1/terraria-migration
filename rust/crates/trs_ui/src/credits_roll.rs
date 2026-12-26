//! The credits of the title menu (`GameContent/Skies/CreditsRollSky.cs`, `CreditsRoll/CreditsRollComposer.cs`,
//! `Animations/Segments.cs` `LocalizedTextSegment`): the names that roll up, at vanilla's times.
//!
//! The scenes between the blocks of names are the client's (`trs_client/src/credits_stage.rs`).

use trs_present::npc_draw::hsl_to_rgb;
use trs_render::ui::{UiBatch, UiError};

use crate::textdraw::{self, FontId, TextFonts};

/// Each block of names and when it starts, without the time that the names of the blocks before it take. The numbers are what
/// `CreditsRollComposer.FillSegments(.., inGame: false)` gives when `PlaySegment_TextRoll` counts as 0.
const BLOCKS: [(&str, i32); 18] = [
    ("Creator", 180),
    ("ExecutiveProducer", 1197),
    ("Designer", 2824),
    ("Programming", 4276),
    ("Graphics", 5183),
    ("Music", 6560),
    ("Sound", 7767),
    ("Dialog", 8567),
    ("QualityAssurance", 9954),
    ("BusinessDevelopment", 10996),
    ("Marketing", 12193),
    ("PublicRelations", 13405),
    ("Webmaster", 14366),
    ("Playtesting", 15693),
    ("Localization", 17260),
    ("SpecialThanksto", 17470),
    ("Dedication", 17890),
    ("EndingNotes", 19095),
];
const END: i32 = 19555;
/// The ticks between two names of a block.
const LINE: i32 = 55;

/// `Utils.GetLerpValue(from, to, t, clamped: true)`.
fn lerp_value(from: f32, to: f32, t: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

#[derive(Default)]
pub struct CreditsRoll {
    /// The tick at which each line is in the middle, the line, and the number of its block.
    lines: Vec<(i32, Vec<u16>, usize)>,
    /// The ticks that the names of the blocks up to and with each one take.
    names: Vec<i32>,
    end: i32,
    time: i32,
    opacity: f32,
    wanted: bool,
}

impl CreditsRoll {
    /// `Activate`. `block` gives the lines of `CreditsRollCategory_<name>` in the order of the language file.
    pub fn start(&mut self, block: &dyn Fn(&str) -> Vec<String>) {
        self.wanted = true;
        if self.opacity > 0.0 {
            return;
        }
        (self.time, self.lines, self.names) = (0, Vec::new(), Vec::new());
        // A test switch: the roll starts at this tick.
        self.time = std::env::var("TRS_CREDITS_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        let mut before = 0;
        for (k, (name, at)) in BLOCKS.into_iter().enumerate() {
            let texts = block(name);
            self.lines.extend(texts.iter().enumerate().map(|(i, t)| (at + before + i as i32 * LINE, t.encode_utf16().collect(), k)));
            before += texts.len() as i32 * LINE - LINE;
            self.names.push(before);
        }
        self.end = END + before;
    }

    /// `Update`, one tick; `on_page`: the credits page is open (`Main.CanPlayCreditsRoll`).
    pub fn tick(&mut self, on_page: bool) {
        if !self.wanted && self.opacity == 0.0 {
            return;
        }
        self.time += 1;
        self.opacity = (self.opacity + if self.wanted { 1.0 / 15.0 } else { -1.0 / 15.0 }).clamp(0.0, 1.0);
        self.wanted &= on_page && self.time < self.end;
    }

    pub fn is_seen(&self) -> bool {
        self.opacity > 0.0
    }

    /// `_opacity`, the `DisplayOpacity` of everything on the page.
    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    /// The number of a block of names.
    pub fn block(&self, name: &str) -> Option<usize> {
        BLOCKS.iter().position(|b| b.0 == name)
    }

    /// The time on the clock of the scene that follows a block: without the ticks that names take.
    pub fn time_after(&self, name: &str) -> Option<i32> {
        self.names.get(self.block(name)?).map(|before| self.time - before)
    }

    /// `Draw`, under the menu, of these blocks of names; `seconds` is `Main.GlobalTimeWrappedHourly`.
    pub fn draw(&self, batch: &mut UiBatch, fonts: &TextFonts, screen_width: f32, seconds: f32, blocks: std::ops::Range<usize>) -> Result<(), UiError> {
        if self.opacity == 0.0 {
            return Ok(());
        }
        let hue = hsl_to_rgb((seconds * 0.02) % 1.0, 1.0, 0.5);
        for (peak, text, _) in self.lines.iter().filter(|l| blocks.contains(&l.2)) {
            let (peak, t) = (*peak as f32, self.time as f32);
            let near = lerp_value(peak - 250.0, peak, t) * lerp_value(peak + 250.0, peak, t);
            if near <= 0.0 {
                continue;
            }
            // The anchor of the title screen, the blocks' offset there (80) less `PlaySegment_TextRoll`'s 40.
            let at = [screen_width / 2.0, 300.0 + (peak - t) * 0.75 + 40.0];
            let size = textdraw::measure(fonts, FontId::DeathText, text);
            let origin = [size[0] * 0.5, size[1] * 0.5];
            let shown = 1.0 - (1.0 - near) * (1.0 - near);
            let faded = |c: [u8; 4], by: f32| c.map(|v| (f32::from(v) * by) as u8);
            textdraw::draw_colored_string_shadow(batch, fonts, FontId::DeathText, text, at, faded(hue, shown * shown * 0.25 * self.opacity), 0.0, origin, [0.7; 2], -1.0, 2.0)?;
            textdraw::draw_colored_string(batch, fonts, FontId::DeathText, text, at, faded([255; 4], shown * self.opacity), 0.0, origin, [0.7; 2], -1.0, false)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blocks_follow_each_other_and_the_roll_ends_with_its_page() {
        let mut c = CreditsRoll::default();
        c.start(&|name| if name == "Creator" { vec!["Creator".into(), "Someone".into(), "Another".into()] } else { vec![name.into()] });
        // The three lines of the first block move everything after it by two lines.
        assert_eq!(c.lines.iter().take(4).map(|l| l.0).collect::<Vec<_>>(), [180, 235, 290, 1197 + 110]);
        assert_eq!(c.end, END + 110);
        assert_eq!((c.time_after("Creator"), c.time_after("Dedication"), c.time_after("Nobody")), (Some(-110), Some(-110), None));
        for _ in 0..20 {
            c.tick(true);
        }
        assert_eq!((c.time, c.opacity), (20, 1.0));
        for _ in 0..40 {
            c.tick(false);
        }
        assert_eq!(c.opacity, 0.0);
        c.start(&|name| vec![name.into()]);
        assert_eq!(c.time, 0);
        c.time = c.end - 1;
        c.tick(true);
        assert!(!c.wanted);
    }
}
