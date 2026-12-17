//! The sacrifice page of the infinite items window (plan 70, 8g8c): `GameContent/UI/Elements/UICreativeInfiniteItemsDisplay.cs` lines
//! 291-606 (the research button tooltip 291, the faded hover 299-307, the cogs 310-331 and 403-431, the visual frame and the piston
//! animation 327-402, the description text 432-463, the sacrifice click 464-486, the stop 488-494, the animation timers 496-526, and
//! the window's `OnUpdate` 533-557 for the animation timer).
//!
//! The panel is 170 by 170 in the middle of the window's sacrifice container (8g8b). Its children are six cogs (two per gear, mirrored),
//! the framed pistons (`Research_FramedPistons`, 9 frames in one column) with the item slot (`ProvideItemSlotElement(0)`, drawn by the
//! caller's slot port: a 52 pixel element here, a gap), the count text and the confirm button.
//!
//! Client-kept state ([`SacrificeState`], UI only): the animation timer (`_sacrificeAnimationTimeLeft`, 60 down to 0), the research
//! completion flag (`_researchComplete`), the last sacrifice remembered for the text (`_lastItemIdSacrificed`,
//! `_lastItemAmountWeHad`, `_lastItemAmountWeNeededTotal`), the six cog rotations, the last frame, the sparks and the confirm button's
//! hover (for the enter sound).
//!
//! Caller inputs: the slot's sacrifice numbers per frame ([`SacrificeView`]: `GetSacrificeNumbers` and `Main.mouseItem.IsAir`), the
//! random burst (`Main.rand.NextVector2Circular(4, 3)`, supplied by the caller through `rng`), the texts.
//!
//! Out events: [`SacrificeOut::Request`] for the confirm click (`SacrificeItem`, the write, is the caller's: it replies with
//! [`apply_result`]), `Sound` (63 at the burst, 64 when the research completes, 12 on the confirm button's enter), and `MouseText` (the
//! research button tooltip key).
//!
//! Gaps: the slot's own item and its draw (the caller's slot port); the slot's size (52, to confirm in `UIItemSlot.cs`); the particles'
//! own timers beyond the scale rule; the gamepad snap points (decision 127).

use crate::bestiary_options::{lerp_color, scale_color, Rgba};
use crate::creative_infinite::{panel_colours, BLACK};
use crate::draw::Assets;
use crate::sliders::{get_lerp_value, OUR_FAVORITE_COLOR};
use crate::style::{Rect, StyleDimension as SD};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::widgets;
use crate::text;

pub const PANEL_SIZE: f32 = 170.0;
pub const SACRIFICE_TIME: i32 = 60;
pub const SOUND_HOVER: u32 = 12;
pub const SOUND_BURST: u32 = 63;
pub const SOUND_COMPLETE: u32 = 64;
/// The six cog textures in vanilla's order: the small, medium and big gear pairs (`AddCogsForSacrificeMenu`).
pub const COG_TEXTURES: [&str; 3] = ["Images/UI/Creative/Research_GearC", "Images/UI/Creative/Research_GearB", "Images/UI/Creative/Research_GearA"];
pub const PISTONS: &str = "Images/UI/Creative/Research_FramedPistons";
pub const SLOTS: &str = "Images/UI/Creative/Research_Slots";
pub const SPARK: &str = "Images/UI/Creative/Research_Spark";
/// The item slot's size (a gap: `UIItemSlot` is not read here).
pub const SLOT_SIZE: f32 = 52.0;
/// The offsets of the gear pairs before their half sizes are taken away (`cogOFfsetsInPixels`, `vector` -10, -10).
pub const COG_OFFSETS: [[f32; 2]; 3] = [[12.0, -9.0], [-9.0, 18.0], [-5.0, -5.0]];
/// The burst: acceleration per frame, the scale offset per frame, the start scale and the stop scale.
pub const SPARK_ACCEL: [f32; 2] = [0.0, 0.16350001];
pub const SPARK_SCALE_OFFSET: f32 = -1.0 / 60.0;
pub const SPARK_START_SCALE: f32 = 0.6;
pub const SPARK_COUNT: usize = 15;
/// The "(0/50)" text the description starts with, before any update.
pub const COUNT_START: &str = "(0/50)";

/// `CreativeUI.ItemSacrificeResult`: the caller maps the results it has (`CannotSacrifice` for the rest).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SacrificeResult {
    CannotSacrifice,
    SacrificedButNotDone,
    SacrificedAndDone,
}

/// The slot's sacrifice numbers and the mouse item, per frame (`GetSacrificeNumbers`, `Main.mouseItem.IsAir`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SacrificeView {
    /// `itemIdChecked`: the slot's item type, 0 when the slot is air.
    pub item_id_checked: i32,
    pub amount_have: i32,
    pub amount_needed: i32,
    /// The sacrifice slot's stack (`Main.mouseItem` is not read; the slot keeps the item, `_itemSlotsForUI[0].stack`): the sender reads it
    /// to build the count (plan 71 9e3, kind 22). 0 when the slot is air.
    pub slot_stack: i32,
    /// The return value of `GetSacrificeNumbers` (the tracker has the type).
    pub numbers_ok: bool,
    /// `Main.mouseItem.IsAir`.
    pub mouse_item_air: bool,
}

/// The sacrifice the confirm click asks the caller to make (the numbers of `GetSacrificeNumbers`, read before the write).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SacrificeRequest {
    pub item_id: i32,
    pub amount_have: i32,
    pub amount_needed: i32,
    /// The slot's stack when the request was made (the sender of kind 22 takes the count from it).
    pub slot_stack: i32,
}

/// The out events of the sacrifice page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SacrificeOut {
    Request(SacrificeRequest),
    Sound(u32),
    MouseText { key: String },
}

/// The client-kept state of the page (UI only).
#[derive(Clone, Debug, PartialEq)]
pub struct SacrificeState {
    /// `_sacrificeAnimationTimeLeft`.
    pub time_left: i32,
    /// `_researchComplete`.
    pub research_complete: bool,
    /// `_lastItemIdSacrificed`, `_lastItemAmountWeHad`, `_lastItemAmountWeNeededTotal`.
    pub last_item: i32,
    pub last_have: i32,
    pub last_needed: i32,
    /// The six cog rotations, in the order of [`SacrificeNodes::cogs`].
    pub cogs: [f32; 6],
    /// The piston frame (`SetFrame(1, 9, 0, frameY, 0, 0)`), 0 at rest.
    pub frame_y: i32,
    /// The text of the count (`uIText.SetText`), starts at [`COUNT_START`].
    pub count_text: String,
    /// The sparks of the burst (`UIParticleLayer`'s particles).
    pub sparks: Vec<Spark>,
    /// The confirm button was hovered at the last update (the enter sound).
    pub confirm_hovered: bool,
}

impl Default for SacrificeState {
    fn default() -> Self {
        SacrificeState {
            time_left: 0,
            research_complete: false,
            last_item: 0,
            last_have: 0,
            last_needed: 0,
            cogs: [0.0; 6],
            frame_y: 0,
            count_text: COUNT_START.to_string(),
            sparks: Vec::new(),
            confirm_hovered: false,
        }
    }
}

/// One spark of the burst (`CreativeSacrificeParticle`).
#[derive(Clone, Debug, PartialEq)]
pub struct Spark {
    pub velocity: [f32; 2],
    pub local: [f32; 2],
    pub scale: f32,
}

/// The element ids of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct SacrificeNodes {
    pub panel: NodeId,
    /// The six cogs: the small pair, the medium pair, the big pair (each pair left and right).
    pub cogs: [NodeId; 6],
    pub pistons: NodeId,
    pub slot: NodeId,
    pub count: NodeId,
    pub confirm: NodeId,
}

/// The texts of the page, as the caller localizes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SacrificeTexts {
    /// `CreativePowers.ConfirmInfiniteItemSacrifice`.
    pub confirm_label: String,
}

/// One cog's record: its rectangle, its centre (the rotation origin) and its rotation in radians.
#[derive(Clone, Debug, PartialEq)]
pub struct CogDraw {
    pub texture: &'static str,
    pub rect: Rect,
    pub centre: [f32; 2],
    pub rotation: f32,
}

/// One spark's record: its centre, its scale and its colour.
#[derive(Clone, Debug, PartialEq)]
pub struct SparkDraw {
    pub centre: [f32; 2],
    pub scale: f32,
    pub colour: Rgba,
}

/// The draw record of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct SacrificeDraw {
    pub panel: Rect,
    pub background: Rgba,
    pub border: Rgba,
    pub cogs: Vec<CogDraw>,
    pub slot: Rect,
    pub pistons: Rect,
    /// The source frame in [`PISTONS`]: `[0, frame_y * h, w, h]`.
    pub piston_source: [i32; 4],
    pub count: String,
    pub confirm: Rect,
    pub confirm_background: Rgba,
    pub confirm_border: Rgba,
    pub confirm_label: String,
    pub sparks: Vec<SparkDraw>,
}

/// `Utils.GetLerpValue(60, 0, time, clamped)`: 0 when the animation starts, 1 when it ends.
pub fn progress(time_left: i32) -> f32 {
    get_lerp_value(60.0, 0.0, time_left as f32, true)
}

/// The build of the panel (`BuildSacrificeMenuContents` after the window's own build): the panel in the centre, the cogs, the slot on
/// the framed pistons, the count text and the confirm button. `parent` is the window's sacrifice container.
pub fn build(tree: &mut ElementTree, assets: &Assets, parent: NodeId, texts: &SacrificeTexts) -> SacrificeNodes {
    let panel = widgets::new_panel(tree, assets, None);
    {
        let e = tree.get_mut(panel);
        e.width = SD::from_pixels(PANEL_SIZE);
        e.height = SD::from_pixels(PANEL_SIZE);
        e.v_align = 0.5;
        e.top = SD::from_pixels(0.0);
    }
    let (background, border) = panel_colours();
    crate::bestiary_screen::set_panel_colors(tree, panel, background, border);
    tree.append(parent, panel);

    // The cogs: an element of 280 by 170 (IgnoresMouse), with a pair per gear: the second one mirrored on the right.
    let cogs_holder = tree.new_element("UICreativeSacrificeCogs", KIND_ELEMENT);
    tree.set_padding(cogs_holder, 0.0);
    {
        let e = tree.get_mut(cogs_holder);
        e.width = SD::from_pixels(280.0);
        e.height = SD::from_pixels(PANEL_SIZE);
        e.v_align = 0.5;
        e.top = SD::from_pixels(0.0);
        e.ignores_mouse = true;
    }
    tree.append(panel, cogs_holder);
    let mut cogs = [panel; 6];
    for (pair, texture) in COG_TEXTURES.iter().enumerate() {
        let size = assets.get(texture).size;
        let (w, h) = (size[0] as f32, size[1] as f32);
        let off = [COG_OFFSETS[pair][0] - w / 2.0, COG_OFFSETS[pair][1] - h / 2.0];
        let left_node = crate::widgets::new_image(tree, assets, texture);
        {
            let e = tree.get_mut(left_node);
            e.left = SD::from_pixels(off[0]);
            e.top = SD::from_pixels(off[1]);
        }
        tree.append(cogs_holder, left_node);
        let right_node = crate::widgets::new_image(tree, assets, texture);
        {
            let e = tree.get_mut(right_node);
            e.h_align = 1.0;
            e.left = SD::from_pixels(-off[0]);
            e.top = SD::from_pixels(off[1]);
        }
        tree.append(cogs_holder, right_node);
        cogs[pair * 2] = left_node;
        cogs[pair * 2 + 1] = right_node;
    }

    // The slots image (centred, Top -20) and the framed pistons over it are the same centre; the slot sits in the slots image.
    let slots = crate::widgets::new_image(tree, assets, SLOTS);
    {
        let e = tree.get_mut(slots);
        e.h_align = 0.5;
        e.v_align = 0.5;
        e.top = SD::from_pixels(-20.0);
        e.left = SD::from_pixels(0.0);
    }
    tree.append(panel, slots);
    let piston_size = assets.get(PISTONS).size;
    let frame_h = piston_size[1] as i32 / 9;
    let pistons = crate::widgets::new_image_framed(tree, assets, PISTONS, [0, 0, piston_size[0] as i32, frame_h]);
    {
        let e = tree.get_mut(pistons);
        e.h_align = 0.5;
        e.v_align = 0.5;
        e.top = SD::from_pixels(-20.0);
        e.left = SD::from_pixels(0.0);
        e.ignores_mouse = true;
    }
    tree.append(panel, pistons);

    let slot = tree.new_element("UIItemSlot", KIND_ELEMENT);
    {
        let e = tree.get_mut(slot);
        e.width = SD::from_pixels(SLOT_SIZE);
        e.height = SD::from_pixels(SLOT_SIZE);
        e.h_align = 0.5;
        e.v_align = 0.5;
        e.top = SD::from_pixels(-15.0);
        e.left = SD::from_pixels(0.0);
    }
    tree.append(slots, slot);

    // The count text: "(0/50)" at 0.8, Top 10, centred, ignoring the mouse.
    let count = text::new_ui_text(tree, assets, COUNT_START, 0.8, false);
    {
        let e = tree.get_mut(count);
        e.top = SD::from_pixels(10.0);
        e.left = SD::from_pixels(0.0);
        e.h_align = 0.5;
        e.v_align = 0.5;
        e.ignores_mouse = true;
    }
    tree.append(panel, count);

    // The confirm button: a default panel (not the faded one), 124 by 30, at the bottom, with its label.
    let confirm = widgets::new_panel(tree, assets, None);
    {
        let e = tree.get_mut(confirm);
        e.top = SD::from_pixels(0.0);
        e.left = SD::from_pixels(0.0);
        e.h_align = 0.5;
        e.v_align = 1.0;
        e.width = SD::from_pixels(124.0);
        e.height = SD::from_pixels(30.0);
    }
    crate::bestiary_screen::set_panel_colors(tree, confirm, scale_color(crate::creative_infinite::PANEL_BASE, 0.7), BLACK);
    let label = text::new_ui_text(tree, assets, &texts.confirm_label, 0.8, false);
    {
        let e = tree.get_mut(label);
        e.ignores_mouse = true;
        e.h_align = 0.5;
        e.v_align = 0.5;
    }
    tree.append(confirm, label);
    tree.append(panel, confirm);

    SacrificeNodes { panel, cogs, pistons, slot, count, confirm }
}

/// `UpdateVisualFrame`: the cog rotations for the progress, the spark burst when the timer is at 56, the sound at 40 when the research
/// completes, and the piston frame. Returns the events; the burst's velocities come from `rng` (`NextVector2Circular(4, 3)`).
pub fn visual_frame(state: &mut SacrificeState, rng: &mut dyn FnMut() -> [f32; 2]) -> Vec<SacrificeOut> {
    let mut outs = Vec::new();
    let mut num: f32 = 0.05;
    let sacrifice_progress = progress(state.time_left);
    let lerp_value = get_lerp_value(1.0, 0.7, sacrifice_progress, true);
    let mut num2 = lerp_value * lerp_value;
    num2 *= 2.0;
    let num3 = 1.0 + num2;
    num *= num3;
    let num4: f32 = 1.1428572;
    let num5: f32 = 1.0;
    offset_pair(&mut state.cogs, 0, 2.0 * num);
    offset_pair(&mut state.cogs, 2, num4 * num);
    offset_pair(&mut state.cogs, 4, (0.0 - num5) * num);

    let mut frame_y = 0;
    if state.time_left != 0 {
        let num6: f32 = 0.1;
        let num7: f32 = 1.0 / 15.0;
        frame_y = if sacrifice_progress >= 1.0 - num6 {
            8
        } else if sacrifice_progress >= 1.0 - num6 * 2.0 {
            7
        } else if sacrifice_progress >= 1.0 - num6 * 3.0 {
            6
        } else if sacrifice_progress >= num7 * 4.0 {
            5
        } else if sacrifice_progress >= num7 * 3.0 {
            4
        } else if sacrifice_progress >= num7 * 2.0 {
            3
        } else if !(sacrifice_progress >= num7) {
            1
        } else {
            2
        };
        if state.time_left == 56 {
            outs.push(SacrificeOut::Sound(SOUND_BURST));
            for _ in 0..SPARK_COUNT {
                let v = rng();
                let mut vy = v[1];
                if vy > 0.0 {
                    vy = 0.0 - vy;
                }
                vy -= 2.0;
                state.sparks.push(Spark { velocity: [v[0], vy], local: [0.0, 0.0], scale: SPARK_START_SCALE });
            }
        }
        if state.time_left == 40 && state.research_complete {
            state.research_complete = false;
            outs.push(SacrificeOut::Sound(SOUND_COMPLETE));
        }
    }
    state.frame_y = frame_y;
    outs
}

/// `OffsetRotationsForCogs`: the first of the pair gains the offset, the second loses it.
fn offset_pair(cogs: &mut [f32; 6], first: usize, offset: f32) {
    cogs[first] += offset;
    cogs[first + 1] -= offset;
}

/// The burst's per-frame update (`CreativeSacrificeParticle.Update`): the velocity gains the acceleration, the position moves, the scale
/// shrinks; a spark at or below the stop scale (0) is removed.
pub fn update_sparks(state: &mut SacrificeState) {
    for s in state.sparks.iter_mut() {
        s.velocity[0] += SPARK_ACCEL[0];
        s.velocity[1] += SPARK_ACCEL[1];
        s.local[0] += s.velocity[0];
        s.local[1] += s.velocity[1];
        s.scale += SPARK_SCALE_OFFSET;
    }
    state.sparks.retain(|s| s.scale > 0.0);
}

/// `descriptionText_OnUpdate`: the count text. `Main.mouseItem` not air forgets the last sacrifice; an empty slot shows the last
/// sacrifice while it is unfinished, else "???"; a filled slot shows its numbers ("X" when the type cannot be counted).
pub fn update_count(state: &mut SacrificeState, view: &SacrificeView) {
    if !view.mouse_item_air {
        forget(state);
    }
    if view.item_id_checked == 0 {
        state.count_text = if state.last_item != 0 && state.last_needed != state.last_have {
            format!("({}/{})", state.last_have, state.last_needed)
        } else {
            "???".to_string()
        };
        return;
    }
    forget(state);
    state.count_text = if !view.numbers_ok { "X".to_string() } else { format!("({}/{})", view.amount_have, view.amount_needed) };
}

/// `ForgetItemSacrifice`.
fn forget(state: &mut SacrificeState) {
    state.last_item = 0;
    state.last_have = 0;
    state.last_needed = 0;
}

/// `UpdateSacrificeAnimation` (the window's `OnUpdate`, every frame): the timer counts down to 0.
pub fn tick(state: &mut SacrificeState) {
    if state.time_left > 0 {
        state.time_left -= 1;
    }
}

/// `SacrificeWhatYouCan`: the numbers of the slot and the request to the caller (the write is the caller's, see [`apply_result`]).
pub fn request(view: &SacrificeView) -> SacrificeOut {
    SacrificeOut::Request(SacrificeRequest { item_id: view.item_id_checked, amount_have: view.amount_have, amount_needed: view.amount_needed, slot_stack: view.slot_stack })
}

/// The reply to a [`SacrificeRequest`]: `SacrificedAndDone` completes the research and starts the animation, `SacrificedButNotDone` starts
/// it, and both remember the sacrifice (`amount_have` plus what was sacrificed). `CannotSacrifice` does nothing.
pub fn apply_result(state: &mut SacrificeState, req: SacrificeRequest, result: SacrificeResult, amount_sacrificed: i32) {
    match result {
        SacrificeResult::SacrificedAndDone => {
            state.research_complete = true;
            state.time_left = SACRIFICE_TIME;
            remember(state, req.item_id, req.amount_have + amount_sacrificed, req.amount_needed);
        }
        SacrificeResult::SacrificedButNotDone => {
            state.research_complete = false;
            state.time_left = SACRIFICE_TIME;
            remember(state, req.item_id, req.amount_have + amount_sacrificed, req.amount_needed);
        }
        SacrificeResult::CannotSacrifice => {}
    }
}

fn remember(state: &mut SacrificeState, item: i32, have: i32, needed: i32) {
    state.last_item = item;
    state.last_have = have;
    state.last_needed = needed;
}

/// `StopPlayingAnimation`: forget the sacrifice, stop the timer, clear the sparks and update the frame.
pub fn stop(state: &mut SacrificeState) {
    forget(state);
    state.time_left = 0;
    state.sparks.clear();
    visual_frame(state, &mut || [0.0, 0.0]);
}

/// The per-frame update of the page (the panel's `OnUpdate` then the children's): the visual frame, the count text, the confirm
/// button's tooltip while hovered and its enter sound, and the sparks. Returns the events.
pub fn update(tree: &ElementTree, nodes: &SacrificeNodes, state: &mut SacrificeState, view: &SacrificeView, rng: &mut dyn FnMut() -> [f32; 2]) -> Vec<SacrificeOut> {
    let mut outs = visual_frame(state, rng);
    update_count(state, view);
    let hovered = tree.get(nodes.confirm).is_mouse_hovering;
    if hovered {
        outs.push(SacrificeOut::MouseText { key: "CreativePowers.ResearchButtonTooltip".to_string() });
        if !state.confirm_hovered {
            outs.push(SacrificeOut::Sound(SOUND_HOVER));
        }
    }
    state.confirm_hovered = hovered;
    update_sparks(state);
    outs
}

/// `Draw` of the page: the panel, the cogs, the slot, the framed pistons, the count, the confirm button (its border is the favourite
/// colour while hovered: `FadedMouseOver`) and the sparks (the anchor is the pistons' centre; the colour fades in from scale 0.5 to 0.1).
pub fn draw(tree: &ElementTree, assets: &Assets, nodes: &SacrificeNodes, state: &SacrificeState, texts: &SacrificeTexts) -> SacrificeDraw {
    let panel = tree.dimensions(nodes.panel).to_rectangle();
    let (background, border) = panel_colours();
    let cogs = nodes
        .cogs
        .iter()
        .enumerate()
        .map(|(i, &node)| {
            let rect = tree.dimensions(node).to_rectangle();
            CogDraw {
                texture: COG_TEXTURES[i / 2],
                rect,
                centre: [rect.x as f32 + rect.width as f32 / 2.0, rect.y as f32 + rect.height as f32 / 2.0],
                rotation: state.cogs[i],
            }
        })
        .collect();
    let pistons = tree.dimensions(nodes.pistons).to_rectangle();
    let piston_size = assets.get(PISTONS).size;
    let frame_h = piston_size[1] as i32 / 9;
    let anchor = [pistons.x as f32 + pistons.width as f32 / 2.0, pistons.y as f32 + pistons.height as f32 / 2.0];
    let sparks = state
        .sparks
        .iter()
        .map(|s| SparkDraw {
            centre: [anchor[0] + s.local[0], anchor[1] + s.local[1]],
            scale: s.scale,
            colour: lerp_color([255, 255, 255, 255], [255, 255, 255, 0], get_lerp_value(0.1, 0.5, s.scale, false)),
        })
        .collect();
    let confirm_hovered = tree.get(nodes.confirm).is_mouse_hovering;
    SacrificeDraw {
        panel,
        background,
        border,
        cogs,
        slot: tree.dimensions(nodes.slot).to_rectangle(),
        pistons,
        piston_source: [0, state.frame_y * frame_h, piston_size[0] as i32, frame_h],
        count: state.count_text.clone(),
        confirm: tree.dimensions(nodes.confirm).to_rectangle(),
        confirm_background: scale_color(crate::creative_infinite::PANEL_BASE, 0.7),
        confirm_border: if confirm_hovered { OUR_FAVORITE_COLOR } else { BLACK },
        confirm_label: texts.confirm_label.clone(),
        sparks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_progress_runs_from_zero_at_the_start_to_one_at_the_end() {
        assert_eq!(progress(60), 0.0);
        assert_eq!(progress(0), 1.0);
        assert_eq!(progress(30), 0.5);
    }

    #[test]
    fn the_count_text_shows_the_numbers_or_x_or_the_last_sacrifice() {
        let mut s = SacrificeState::default();
        let filled = SacrificeView { item_id_checked: 5, amount_have: 3, amount_needed: 50, slot_stack: 0, numbers_ok: true, mouse_item_air: true };
        update_count(&mut s, &filled);
        assert_eq!(s.count_text, "(3/50)");
        update_count(&mut s, &SacrificeView { numbers_ok: false, ..filled });
        assert_eq!(s.count_text, "X");
        let empty = SacrificeView { item_id_checked: 0, ..filled };
        update_count(&mut s, &empty);
        assert_eq!(s.count_text, "???", "nothing remembered: ???");
        apply_result(&mut s, SacrificeRequest { item_id: 5, amount_have: 3, amount_needed: 50, slot_stack: 0 }, SacrificeResult::SacrificedButNotDone, 4);
        update_count(&mut s, &empty);
        assert_eq!(s.count_text, "(7/50)", "the unfinished sacrifice shows what was remembered");
    }

    #[test]
    fn a_held_item_forgets_the_last_sacrifice() {
        let mut s = SacrificeState::default();
        apply_result(&mut s, SacrificeRequest { item_id: 5, amount_have: 1, amount_needed: 9, slot_stack: 0 }, SacrificeResult::SacrificedButNotDone, 1);
        let held = SacrificeView { item_id_checked: 0, mouse_item_air: false, ..Default::default() };
        update_count(&mut s, &held);
        assert_eq!(s.last_item, 0);
        assert_eq!(s.count_text, "???");
    }

    #[test]
    fn the_animation_starts_at_60_and_ticks_down_and_a_done_research_sounds_at_40() {
        let mut s = SacrificeState::default();
        let req = SacrificeRequest { item_id: 5, amount_have: 49, amount_needed: 50, slot_stack: 0 };
        apply_result(&mut s, req, SacrificeResult::SacrificedAndDone, 1);
        assert_eq!((s.time_left, s.research_complete, s.last_have), (60, true, 50));
        let mut sounds = Vec::new();
        let mut rng = || [1.0, 1.0];
        for _ in 0..25 {
            tick(&mut s);
            sounds.extend(visual_frame(&mut s, &mut rng));
        }
        assert_eq!(s.time_left, 35);
        assert!(sounds.contains(&SacrificeOut::Sound(SOUND_COMPLETE)));
        assert!(!s.research_complete);
    }

    #[test]
    fn the_burst_adds_fifteen_sparks_at_56_with_the_downward_velocity_rule() {
        let mut s = SacrificeState { time_left: 56, ..Default::default() };
        let mut count = 0;
        let mut rng = || {
            count += 1;
            [1.0, 2.0]
        };
        let outs = visual_frame(&mut s, &mut rng);
        assert!(outs.contains(&SacrificeOut::Sound(SOUND_BURST)));
        assert_eq!(s.sparks.len(), SPARK_COUNT);
        assert_eq!(s.sparks[0].velocity, [1.0, -4.0], "a positive y is flipped, then 2 is taken");
        assert_eq!(count, 15);
    }

    #[test]
    fn the_piston_frame_follows_the_progress_and_is_zero_at_rest() {
        let mut s = SacrificeState::default();
        visual_frame(&mut s, &mut || [0.0, 0.0]);
        assert_eq!(s.frame_y, 0);
        s.time_left = 60;
        visual_frame(&mut s, &mut || [0.0, 0.0]);
        assert_eq!(s.frame_y, 1, "progress 0 is below 1/15");
        s.time_left = 1;
        visual_frame(&mut s, &mut || [0.0, 0.0]);
        assert_eq!(s.frame_y, 8);
    }

    #[test]
    fn the_cogs_turn_in_opposite_pairs() {
        let mut s = SacrificeState { time_left: 30, ..Default::default() };
        visual_frame(&mut s, &mut || [0.0, 0.0]);
        assert!(s.cogs[0] > 0.0 && (s.cogs[0] + s.cogs[1]).abs() < 1e-6);
        assert!(s.cogs[4] < 0.0 && (s.cogs[4] + s.cogs[5]).abs() < 1e-6);
    }

    #[test]
    fn the_sparks_fly_and_leave_below_the_stop_scale() {
        let mut s = SacrificeState { sparks: vec![Spark { velocity: [0.0, 0.0], local: [0.0, 0.0], scale: 0.6 }], ..Default::default() };
        for _ in 0..36 {
            update_sparks(&mut s);
        }
        assert!(s.sparks.is_empty());
    }

    #[test]
    fn stop_clears_the_timer_and_the_sparks_and_the_last_sacrifice() {
        let mut s = SacrificeState { time_left: 20, last_item: 5, sparks: vec![Spark { velocity: [0.0; 2], local: [0.0; 2], scale: 0.5 }], ..Default::default() };
        stop(&mut s);
        assert_eq!((s.time_left, s.last_item, s.sparks.len(), s.frame_y), (0, 0, 0, 0));
    }

    #[test]
    fn a_request_carries_the_numbers_read_before_the_write() {
        let view = SacrificeView { item_id_checked: 9, amount_have: 2, amount_needed: 7, slot_stack: 4, numbers_ok: true, mouse_item_air: true };
        assert_eq!(request(&view), SacrificeOut::Request(SacrificeRequest { item_id: 9, amount_have: 2, amount_needed: 7, slot_stack: 4 }));
        let mut s = SacrificeState::default();
        apply_result(&mut s, SacrificeRequest { item_id: 9, amount_have: 2, amount_needed: 7, slot_stack: 0 }, SacrificeResult::CannotSacrifice, 0);
        assert_eq!(s.time_left, 0);
    }
}
