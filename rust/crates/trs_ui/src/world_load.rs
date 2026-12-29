//! `UIWorldLoad` (GameContent/UI/States/UIWorldLoad.cs, 137 lines) and its two elements `UIGenProgressBar`
//! (Elements/UIGenProgressBar.cs, the drawn bar) and `UIHeader` (the message, `text::new_header`): the world generation and
//! world load progress screen (plan 70, 8g3a). Pattern A: an element tree owned by its [`UserInterface`].
//!
//! Caller inputs (decision 128: the host runs worldgen and owns `WorldGenerator`): [`WorldLoadFrame`] per frame (the
//! generation progress `TotalProgress`, `Value`, `Message`, whether the controller exists and has a queued abort, the
//! inventory trigger, the screen height, the world-gen flags the message and the bar read) and [`WorldLoadTexts`]
//! (`UI.Canceling`, `UI.WorldGenEasterEgg_GeneratingBees`). The random draws (`Main.rand`, the drunk text and the drunk bar)
//! come from the caller's [`MenuRandom`].
//!
//! Out events: `QueueAbort` (`WorldGenerator.CurrentController.QueuedAbort = true`, with sound 11). The tips
//! (`Main.gameTips.Update/Draw`) are drawn by the caller after the tree draw ([`WorldLoadDrawn::draw_tips`]); the `UIWorldGenDebug`
//! F5 hook is a developer screen (decision 130) and is not ported; the gamepad squiggle and link point 3000 are not ported
//! (decision 127).

use trs_render::ui::{UiBatch, UiError};

use crate::draw::{Assets, DrawInput, Tex};
use crate::menu::MenuRandom;
use crate::sliders::get_lerp_value;
use crate::style::{CalculatedStyle, StyleDimension as SD};
use crate::text;
use crate::tree::{ElementTree, NodeId};
use crate::user_interface::{FrameInput, UserInterface};
use crate::widgets::{self, Widget};

/// `WorldGenerator.CurrentGenerationProgress` as the UI reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct GenProgressIn {
    /// `TotalProgress` and `Value` (0 to 1).
    pub total_progress: f64,
    pub value: f64,
    /// `Message`.
    pub message: String,
}

/// The `WorldGen` static flags the screen reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldGenFlags {
    pub drunk_world_gen_text: bool,
    pub placing_traps: bool,
    pub get_good_world_gen: bool,
    pub not_the_bees: bool,
    /// `Main.zenithWorld`.
    pub zenith_world: bool,
    pub no_traps_world_gen: bool,
    /// `WorldGen.crimson`, `generatingRandomEvil`, `drunkWorldGen`.
    pub crimson: bool,
    pub generating_random_evil: bool,
    pub drunk_world_gen: bool,
    pub tenth_anniversary_world_gen: bool,
}

/// What the screen reads each frame.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldLoadFrame {
    /// `Main.screenHeight`.
    pub screen_height: f32,
    /// `WorldGenerator.CurrentGenerationProgress` (null draws nothing).
    pub progress: Option<GenProgressIn>,
    /// `WorldGenerator.CurrentController != null`, and its `QueuedAbort`.
    pub controller_present: bool,
    pub queued_abort: bool,
    /// `PlayerInput.Triggers.Current.Inventory`.
    pub inventory_pressed: bool,
    pub flags: WorldGenFlags,
}

/// `UI.Canceling` and `UI.WorldGenEasterEgg_GeneratingBees`.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldLoadTexts {
    pub canceling: String,
    pub generating_bees: String,
}

/// The out events of the screen (the host performs them).
#[derive(Clone, Debug, PartialEq)]
pub enum WorldLoadOut {
    /// `WorldGenerator.CurrentController.QueuedAbort = true` (sound 11 is in `ElementTree::sounds`).
    QueueAbort,
}

/// What a draw did: whether the tree drew (progress present) and whether the caller draws the tips (`Main.gameTips`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldLoadDrawn {
    pub drew: bool,
    pub draw_tips: bool,
}

/// `Color.PackedValue` (R in the low byte).
pub fn packed(v: u32) -> [u8; 4] {
    [(v & 255) as u8, ((v >> 8) & 255) as u8, ((v >> 16) & 255) as u8, (v >> 24) as u8]
}

fn lerp(a: [u8; 4], b: [u8; 4], amount: f32) -> [u8; 4] {
    let mut out = [0u8; 4];
    for i in 0..4 {
        out[i] = (a[i] as f32 + (b[i] as f32 - a[i] as f32) * amount).clamp(0.0, 255.0) as u8;
    }
    out
}

const BLACK: [u8; 4] = [0, 0, 0, 255];
/// `_smallBarWidth` and `_longBarWidth`.
pub const SMALL_BAR_WIDTH: i32 = 508;
pub const LONG_BAR_WIDTH: i32 = 570;

/// `UIGenProgressBar`: the target progress values and the textures. The size (612 by 70, set by `Recalculate`) is set once at
/// build (nothing else changes it). `crimson` and `random_evil` are `DrawSelf`'s `flag` and `flag2`, set by the screen before
/// the draw (they read `Main.rand` in vanilla's draw).
#[derive(Clone, Debug)]
pub struct GenProgressBar {
    corrupt: Tex,
    crimson_tex: Tex,
    random: Tex,
    lower: Tex,
    pixel: Tex,
    pub visual_overall: f32,
    pub target_overall: f32,
    pub visual_current: f32,
    pub target_current: f32,
    pub crimson: bool,
    pub random_evil: bool,
}

impl GenProgressBar {
    pub(crate) fn new(assets: &Assets) -> Self {
        GenProgressBar {
            corrupt: assets.get("Images/UI/WorldGen/Outer_Corrupt"),
            crimson_tex: assets.get("Images/UI/WorldGen/Outer_Crimson"),
            random: assets.get("Images/UI/WorldGen/Outer_Random"),
            lower: assets.get("Images/UI/WorldGen/Outer_Lower"),
            pixel: assets.get("Images/MagicPixel"),
            visual_overall: 0.0,
            target_overall: 0.0,
            visual_current: 0.0,
            target_current: 0.0,
            crimson: false,
            random_evil: false,
        }
    }

    /// `SetProgress(overallProgress, currentProgress)`.
    pub fn set_progress(&mut self, overall: f32, current: f32) {
        self.target_current = current;
        self.target_overall = overall;
    }

    /// `DrawFilling2`: the filled part, the empty part and the 2-pixel separator, three `MagicPixel` rectangles.
    fn filling2(&self, batch: &mut UiBatch, top_left: [f32; 2], height: i32, completed: i32, total: i32, filled: [u8; 4], separator: [u8; 4], empty: [u8; 4]) -> Result<(), UiError> {
        let completed = if completed % 2 != 0 { completed - 1 } else { completed };
        let (x, y) = (top_left[0] as i32, top_left[1] as i32);
        let p = self.pixel;
        batch.draw_rect(p.id, p.size, Some([0, 0, 1, 1]), [x, y, completed, height], filled)?;
        batch.draw_rect(p.id, p.size, Some([0, 0, 1, 1]), [x + completed, y, total - completed, height], empty)?;
        batch.draw_rect(p.id, p.size, Some([0, 0, 1, 1]), [x + completed - 2, y, 2, height], separator)
    }

    /// `DrawSelf`: the long bar (overall), the short bar (current), the outer frame and the lower piece.
    pub fn draw_self(&mut self, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
        self.visual_overall = self.target_overall;
        self.visual_current = self.target_current;
        let completed_long = (self.visual_overall * LONG_BAR_WIDTH as f32) as i32;
        let completed_small = (self.visual_current * SMALL_BAR_WIDTH as f32) as i32;
        let v = [dims.x, dims.y];
        let color = packed(if self.random_evil { 4292696893 } else if self.crimson { 4286836223 } else { 4283888223 });
        self.filling2(batch, [v[0] + 20.0, v[1] + 40.0], 16, completed_long, LONG_BAR_WIDTH, color, lerp(color, BLACK, 0.5), [48, 48, 48, 255])?;
        let color = packed(4290947159);
        self.filling2(batch, [v[0] + 50.0, v[1] + 60.0], 8, completed_small, SMALL_BAR_WIDTH, color, lerp(color, BLACK, 0.5), [33, 33, 33, 255])?;
        // `r.X -= 8`, then the frame at `r.TopLeft()`; the lower piece at (44, 60) from it.
        let r = dims.to_rectangle();
        let (rx, ry) = ((r.x - 8) as f32, r.y as f32);
        let outer = if self.random_evil { self.random } else if self.crimson { self.crimson_tex } else { self.corrupt };
        batch.draw_at(outer.id, outer.size, None, [rx, ry], [255; 4], 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
        let l = self.lower;
        batch.draw_at(l.id, l.size, None, [rx + 44.0, ry + 60.0], [255; 4], 0.0, [0.0; 2], [1.0; 2], 0, 0.0)
    }
}

/// `UIWorldLoad`: the screen, its interface and its nodes.
pub struct WorldLoadScreen {
    pub ui: UserInterface,
    root: NodeId,
    bar: NodeId,
    message: NodeId,
    texts: WorldLoadTexts,
}

impl WorldLoadScreen {
    /// The constructor (C# 22-31): the bar at top 270, centred, the message copying its style 70 higher; both recalculated.
    pub fn new(screen: [f32; 2], ui_scale: f32, assets: &Assets, texts: WorldLoadTexts) -> Self {
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UIWorldLoad");
        let bar = widgets::new_widget(&mut tree, "UIGenProgressBar", Widget::GenProgressBar(GenProgressBar::new(assets)));
        widgets::set_size(&mut tree, bar, 612.0, 70.0);
        {
            let e = tree.get_mut(bar);
            e.top = SD::new(270.0, 0.0);
            e.h_align = 0.5;
            e.v_align = 0.0;
        }
        tree.recalculate(bar);
        let message = text::new_header(&mut tree, assets, None);
        tree.copy_style(message, bar);
        tree.get_mut(message).top.pixels -= 70.0;
        tree.recalculate(message);
        tree.append(root, bar);
        tree.append(root, message);
        tree.recalculate(root);
        let mut ui = UserInterface::new(tree);
        ui.is_visible = false;
        WorldLoadScreen { ui, root, bar, message, texts }
    }

    /// `OnActivate` (the state is set; the gamepad point is not ported).
    pub fn open(&mut self, input: &FrameInput) {
        self.ui.set_state(Some(self.root), input);
    }

    /// The message text (`UIHeader.Text`).
    pub fn message_text(&self) -> String {
        match &self.ui.tree.get(self.message).widget {
            Widget::Header(h) => h.text.clone().unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// `Update` (C# 39-60): the abort request on the inventory trigger, the layout of the bar and the message by the screen
    /// height, then the base update.
    pub fn update(&mut self, frame: &WorldLoadFrame, input: &FrameInput) -> Vec<WorldLoadOut> {
        self.ui.events.clear();
        self.ui.update(input);
        self.ui.events.clear();
        let mut out = Vec::new();
        if frame.controller_present && frame.inventory_pressed && !frame.queued_abort {
            self.ui.tree.sounds.push(11);
            out.push(WorldLoadOut::QueueAbort);
        }
        let top = 270.0 + (370.0 - 270.0) * get_lerp_value(600.0, 700.0, frame.screen_height, true);
        self.ui.tree.get_mut(self.bar).top.pixels = top;
        self.ui.tree.get_mut(self.message).top.pixels = top - 70.0;
        self.ui.tree.recalculate(self.bar);
        self.ui.tree.recalculate(self.message);
        out
    }

    /// `DrawSelf`'s message rules (C# 75-115), in vanilla's order, with the random draws of the caller's stream.
    fn message_for(&self, frame: &WorldLoadFrame, p: &GenProgressIn, rng: &mut dyn MenuRandom) -> String {
        let mut text = p.message.clone();
        if frame.queued_abort {
            text = self.texts.canceling.clone();
        }
        let f = &frame.flags;
        if f.drunk_world_gen_text && !f.placing_traps && !f.get_good_world_gen {
            text = rng.next_max(999999999).to_string();
            for _ in 0..3 {
                if rng.next_max(2) == 0 {
                    text.push_str(&rng.next_max(999999999).to_string());
                }
            }
        }
        if f.not_the_bees && !f.zenith_world {
            text = self.texts.generating_bees.clone();
        }
        if f.get_good_world_gen && (!f.no_traps_world_gen || !f.placing_traps) {
            let mut units: Vec<u16> = text.encode_utf16().collect();
            units.reverse();
            text = String::from_utf16_lossy(&units);
        }
        text
    }

    /// `Draw` (C# 62-70) with `DrawSelf`: nothing is drawn without a progress; otherwise the bar's values, the message, the
    /// bar's drunk flags (the draw's random draws), then the tree. The tips are the caller's (`draw_tips`).
    pub fn draw(&mut self, frame: &WorldLoadFrame, rng: &mut dyn MenuRandom, input: &DrawInput, batch: &mut UiBatch) -> Result<WorldLoadDrawn, UiError> {
        let Some(p) = frame.progress.clone() else {
            return Ok(WorldLoadDrawn { drew: false, draw_tips: false });
        };
        let (overall, current) = (p.total_progress as f32, p.value as f32);
        let message = self.message_for(frame, &p, rng);
        let f = frame.flags;
        let (mut crimson, mut random_evil) = (f.crimson, f.generating_random_evil);
        if f.drunk_world_gen && rng.next_max(2) == 0 {
            crimson = rng.next_max(2) == 0;
            random_evil = rng.next_max(4) == 0;
        }
        if let Widget::GenProgressBar(b) = &mut self.ui.tree.get_mut(self.bar).widget {
            b.set_progress(overall, current);
            b.crimson = crimson;
            b.random_evil = random_evil;
        }
        text::header_set_text(&mut self.ui.tree, self.message, &message);
        if let Widget::Header(h) = &mut self.ui.tree.get_mut(self.message).widget {
            h.hot_pink = f.tenth_anniversary_world_gen && !f.zenith_world;
        }
        crate::draw::draw_tree(&mut self.ui.tree, self.root, *input, batch)?;
        Ok(WorldLoadDrawn { drew: true, draw_tips: true })
    }

    /// `GetStatusText()`: `{0:0.0%} - message - {1:0.0%}` (percent with one decimal, culture-invariant here).
    pub fn status_text(progress: Option<&GenProgressIn>) -> String {
        match progress {
            None => "0.0% - ... - 0.0%".to_string(),
            Some(p) => format!("{:.1}% - {} - {:.1}%", p.total_progress * 100.0, p.message, p.value * 100.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character_list_item::test_support::{open_batch, test_assets};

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

    fn assets() -> Assets {
        let mut a = test_assets();
        for (n, w, h) in [
            ("Images/UI/WorldGen/Outer_Corrupt", 612, 70),
            ("Images/UI/WorldGen/Outer_Crimson", 612, 70),
            ("Images/UI/WorldGen/Outer_Random", 612, 70),
            ("Images/UI/WorldGen/Outer_Lower", 520, 10),
        ] {
            a.add(n, w, h);
        }
        a
    }

    fn screen() -> WorldLoadScreen {
        WorldLoadScreen::new([1280.0, 720.0], 1.0, &assets(), WorldLoadTexts { canceling: "Canceling".into(), generating_bees: "Bees".into() })
    }

    fn frame(progress: Option<GenProgressIn>) -> WorldLoadFrame {
        WorldLoadFrame { screen_height: 720.0, progress, controller_present: true, queued_abort: false, inventory_pressed: false, flags: WorldGenFlags::default() }
    }

    fn input() -> FrameInput {
        FrameInput { mouse: [0.0, 0.0], left: false, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: true, ignore_mouse_interface: false }
    }

    fn prog(total: f64, value: f64, m: &str) -> GenProgressIn {
        GenProgressIn { total_progress: total, value, message: m.into() }
    }

    #[test]
    fn the_packed_colours_are_the_vanilla_bytes() {
        assert_eq!(packed(4283888223), [95, 242, 86, 255]);
        assert_eq!(packed(4286836223), [255, 237, 131, 255]);
        assert_eq!(packed(4292696893), [61, 91, 221, 255]);
        assert_eq!(packed(4290947159), [87, 168, 194, 255]);
    }

    #[test]
    fn the_layout_follows_the_screen_height() {
        let mut s = screen();
        s.open(&input());
        s.update(&frame(None), &input());
        // 720 high: the bar at 370, the message 70 above.
        assert_eq!(s.ui.tree.get(s.bar).top.pixels, 370.0);
        assert_eq!(s.ui.tree.get(s.message).top.pixels, 300.0);
        let mut f = frame(None);
        f.screen_height = 650.0;
        s.update(&f, &input());
        assert_eq!(s.ui.tree.get(s.bar).top.pixels, 320.0);
        f.screen_height = 500.0;
        s.update(&f, &input());
        assert_eq!(s.ui.tree.get(s.bar).top.pixels, 270.0);
        assert_eq!(s.ui.tree.dimensions(s.bar).width, 612.0);
    }

    #[test]
    fn the_abort_request_is_one_event_and_one_sound() {
        let mut s = screen();
        s.open(&input());
        let mut f = frame(None);
        f.inventory_pressed = true;
        assert_eq!(s.update(&f, &input()), vec![WorldLoadOut::QueueAbort]);
        assert_eq!(s.ui.tree.sounds, vec![11]);
        f.queued_abort = true;
        assert!(s.update(&f, &input()).is_empty());
        f.queued_abort = false;
        f.controller_present = false;
        assert!(s.update(&f, &input()).is_empty());
    }

    #[test]
    fn no_progress_draws_nothing_and_a_progress_draws_the_bar() {
        let mut s = screen();
        s.open(&input());
        s.update(&frame(None), &input());
        let mut rng = Seq(vec![1], 0);
        let mut batch = open_batch();
        let d = s.draw(&frame(None), &mut rng, &DrawInput::default(), &mut batch).unwrap();
        assert_eq!(d, WorldLoadDrawn { drew: false, draw_tips: false });
        assert!(batch.sprites().is_empty());
        let a = assets();
        let f = frame(Some(prog(0.5, 0.25, "Making dirt")));
        let d = s.draw(&f, &mut rng, &DrawInput::default(), &mut batch).unwrap();
        assert_eq!(d, WorldLoadDrawn { drew: true, draw_tips: true });
        assert_eq!(s.message_text(), "Making dirt");
        let dims = s.ui.tree.dimensions(s.bar);
        let px = a.get("Images/MagicPixel").id;
        let rects: Vec<[f32; 4]> = batch.sprites().iter().filter(|x| x.texture == px).map(|x| x.dst).collect();
        // The long bar: 570 * 0.5 = 285, rounded down to even 284; the short one 508 * 0.25 = 127, rounded down to 126.
        let (x1, y1) = ((dims.x + 20.0) as i32 as f32, (dims.y + 40.0) as i32 as f32);
        assert_eq!(rects[0], [x1, y1, 284.0, 16.0]);
        assert_eq!(rects[1], [x1 + 284.0, y1, 570.0 - 284.0, 16.0]);
        assert_eq!(rects[2], [x1 + 282.0, y1, 2.0, 16.0]);
        let (x2, y2) = ((dims.x + 50.0) as i32 as f32, (dims.y + 60.0) as i32 as f32);
        assert_eq!(rects[3], [x2, y2, 126.0, 8.0]);
        assert_eq!(rects.len(), 6);
        // The frame (corruption) at the rectangle's left less 8, and the lower piece 44 and 60 from it.
        let r = dims.to_rectangle();
        let outer = batch.sprites().iter().find(|x| x.texture == a.get("Images/UI/WorldGen/Outer_Corrupt").id).expect("frame");
        assert_eq!(outer.dst[0], (r.x - 8) as f32);
        let lower = batch.sprites().iter().find(|x| x.texture == a.get("Images/UI/WorldGen/Outer_Lower").id).expect("lower");
        assert_eq!(lower.dst[0], (r.x - 8) as f32 + 44.0);
        assert_eq!(lower.dst[1], r.y as f32 + 60.0);
    }

    #[test]
    fn the_crimson_and_random_frames_and_the_cancel_text() {
        let mut s = screen();
        s.open(&input());
        let mut rng = Seq(vec![1], 0);
        let a = assets();
        let mut f = frame(Some(prog(0.1, 0.1, "x")));
        f.flags.crimson = true;
        f.queued_abort = true;
        let mut batch = open_batch();
        s.draw(&f, &mut rng, &DrawInput::default(), &mut batch).unwrap();
        assert_eq!(s.message_text(), "Canceling");
        assert!(batch.sprites().iter().any(|x| x.texture == a.get("Images/UI/WorldGen/Outer_Crimson").id));
        f.flags.generating_random_evil = true;
        let mut batch = open_batch();
        s.draw(&f, &mut rng, &DrawInput::default(), &mut batch).unwrap();
        assert!(batch.sprites().iter().any(|x| x.texture == a.get("Images/UI/WorldGen/Outer_Random").id));
        // The random evil fill colour is the packed 4292696893.
        let px = a.get("Images/MagicPixel").id;
        let want = packed(4292696893).map(|c| c as f32 / 255.0);
        let got = batch.sprites().iter().find(|x| x.texture == px).unwrap().color;
        assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-5), "{got:?} vs {want:?}");
    }

    #[test]
    fn the_message_rules_run_in_vanilla_order() {
        let mut s = screen();
        s.open(&input());
        let p = prog(0.0, 0.0, "Hello");
        let mut f = frame(Some(p.clone()));
        f.flags.get_good_world_gen = true;
        let mut rng = Seq(vec![0], 0);
        assert_eq!(s.message_for(&f, &p, &mut rng), "olleH");
        // The bees text replaces the message, then it is reversed too.
        f.flags.not_the_bees = true;
        assert_eq!(s.message_for(&f, &p, &mut rng), "seeB");
        f.flags.zenith_world = true;
        assert_eq!(s.message_for(&f, &p, &mut rng), "olleH");
        // The drunk text: a number, then up to three more appended on a draw of 0 (`Next(2) == 0`).
        let mut f = frame(Some(p.clone()));
        f.flags.drunk_world_gen_text = true;
        let mut rng = Seq(vec![123, 0, 45, 1, 1], 0);
        assert_eq!(s.message_for(&f, &p, &mut rng), "12345");
        // `placingTraps` turns the drunk text off.
        f.flags.placing_traps = true;
        assert_eq!(s.message_for(&f, &p, &mut Seq(vec![0], 0)), "Hello");
    }

    #[test]
    fn the_status_text_is_vanillas() {
        assert_eq!(WorldLoadScreen::status_text(None), "0.0% - ... - 0.0%");
        assert_eq!(WorldLoadScreen::status_text(Some(&prog(0.5, 0.125, "Hills"))), "50.0% - Hills - 12.5%");
    }
}
