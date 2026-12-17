//! The mouse over (plan 70, 8e1h): layer 39 `DrawInterface_39_MouseOver` (Main.cs 46080, which only calls `DrawMouseOver`) and
//! `DrawMouseOver` (Main.cs 43773-43892): the world item hover, the other player hover, the NPC stage (`HoverOverNPCs`, 8e1i:
//! injected here as a closure) and the sign text box.
//!
//! Not in this part:
//! - the four hook calls before the item stage (`ResourceSetsManager.TryToHoverOverResources`, `AchievementAdvisor.DrawMouseHover`,
//!   `IngameOptions.MouseOver`, `IngameFancyUI.MouseOver`): none is ported as an out struct yet. The caller runs them and passes
//!   `Main.mouseText` as it stands after them (`MouseOverIn::mouse_text`).
//! - `HoverOverNPCs` (8e1i): the caller passes it as `npc_stage`, called with `Main.mouseText` at its entry.
//! - the zoom: `SetZoom_World` and `SetZoom_UI` are the caller's. The world mouse position (`ReverseGravitySupport(MouseScreen) +
//!   screenPosition`, taken in the world zoom) is an input (`MouseOverIn::mouse_world`).
//!
//! Writes (`HoverOut`): the mouse text cache (`MouseTextHackZoom`, applied by `draw_mouse_over` through `MouseTextCache::set`),
//! `Main.mouseText`, `LocalPlayer.cursorItemIconEnabled`, the global `Main.rare` of the world item hover, and the sign box. The
//! sign box is drawn by `draw_mouse_over` (its `Utils.DrawInvBG` and the four-way border strings), and `Begin`/`End` of the sign
//! path are the caller's batch (vanilla re-begins with the UI matrix; the draws keep vanilla's order).
//!
//! Caller inputs that the snapshot does not carry (the decisions of plan 70 8e1h): the world drop's `prefix`, `rare` and `expert`
//! (in `WorldDropIn::item`), its `GetDrawHitbox` size (`draw_hitbox`); the other player's `hostile`, `difficulty`, `ShouldNotDraw`
//! (`PLAYER_SNAP_DRAW_SHOULD_NOT_DRAW` is in the snapshot's draw flags, read by the caller), `Player.mouseInterface` and the sign
//! hover index (`Main.signHover`) with the sign's text; the `Game.PvPFlag` text.

use trs_render::ui::{UiBatch, UiError};
use terraria_rs::item_record::ItemRecord;

use crate::chat::Rgba;
use crate::draw::{color_mul, Assets};
use crate::fonts::wordwrap_string;
use crate::item_lines::LineText;
use crate::item_tooltip::draw_inv_bg;
use crate::mouse_text::{Hacked, MouseTextState};
use crate::textdraw::{draw_border_string_four_way, measure, FontId, TextFonts};

/// `Utils.WordwrapString(text, font, 460, 10, out lineAmount)` (Main.cs 43834).
pub const SIGN_WRAP_WIDTH: i32 = 460;
pub const SIGN_MAX_LINES: usize = 10;
/// The line step of the sign text (`30 * lineAmount`, `(float)(l * 30)`).
pub const SIGN_LINE_STEP: i32 = 30;

const BLACK: Rgba = [0, 0, 0, 255];
const WHITE: Rgba = [255, 255, 255, 255];
/// `new Color(23, 25, 81, 255) * 0.925f * 0.85f` (the sign's opaque box, Main.cs 43866).
const SIGN_BOX_COLOR: Rgba = [23, 25, 81, 255];

/// A world item drop under the mouse (one `SNAP_ITEM` row, slot order). `item.stack` is the row's `life` (the stack); `prefix`,
/// `rare` and `expert` are caller inputs (not in the snapshot row).
#[derive(Clone, Copy, Debug)]
pub struct WorldDropIn {
    /// The item record (`type_`, `stack`, `prefix`, `rare`, `expert`), built by the caller.
    pub item: ItemRecord,
    /// `Entity.position` (the row's `x`, `y`) and `width`, `height` (the row's sizes), for `Item.Bottom`.
    pub position: [f32; 2],
    pub size: [i32; 2],
    /// `Item.GetDrawHitbox(type, null)`: width and height (a caller input: a per-type table).
    pub draw_hitbox: [i32; 2],
}

/// Another player (a `SNAP_PLAYER` row). `index` is the slot; `size` is the row's `width` and `height`.
#[derive(Clone, Debug)]
pub struct OtherPlayerIn {
    pub index: i32,
    pub position: [f32; 2],
    pub size: [i32; 2],
    /// `player.dead`.
    pub dead: bool,
    /// `player.ShouldNotDraw` (the snapshot's draw flag `PLAYER_SNAP_DRAW_SHOULD_NOT_DRAW`).
    pub should_not_draw: bool,
    pub stealth: f32,
    pub name: String,
    /// `statLife` and `statLifeMax2`.
    pub stat_life: i32,
    pub stat_life_max2: i32,
    /// `player.hostile`: the ` (PvP)` flag, `Language.GetTextValue("Game.PvPFlag")`.
    pub hostile: bool,
    /// `player.difficulty` (the mouse text's diff).
    pub difficulty: u8,
}

/// The inputs of `DrawMouseOver`.
pub struct MouseOverIn<'a> {
    /// `Main.mouseX`, `Main.mouseY` (the sign box's origin).
    pub mouse: [i32; 2],
    /// `ReverseGravitySupport(MouseScreen) + screenPosition` (taken in the world zoom).
    pub mouse_world: [f32; 2],
    /// `Main.screenWidth`, `Main.screenHeight`.
    pub screen: [i32; 2],
    /// `Main.myPlayer`: the other player loop skips it.
    pub my_index: i32,
    /// `Main.mouseText` after the four hook calls (caller).
    pub mouse_text: bool,
    /// `player[myPlayer].mouseInterface` (a sim field, not in the snapshot: caller input).
    pub mouse_interface: bool,
    /// `SettingsEnabled_OpaqueBoxBehindTooltips`.
    pub opaque_box: bool,
    /// `Main.mouseTextColor` (the pulse, `TextInput::pulse`).
    pub mouse_text_color: u8,
    /// The world drops, in slot order (the active `SNAP_ITEM` rows).
    pub world_items: &'a [WorldDropIn],
    /// The other players (the `SNAP_PLAYER` rows, slot order).
    pub players: &'a [OtherPlayerIn],
    /// `Main.signHover` (-1 for none).
    pub sign_hover: i32,
    /// `sign[signHover].text` (`None` when the sign slot is null; the caller reads it from the world, not the snapshot).
    pub sign_text: Option<&'a str>,
    /// The English strings: `hover_name` (the item name with ` (stack)`), and `Game.PvPFlag`.
    pub text: &'a dyn LineText,
    pub pvp_flag: &'a str,
}

/// `MouseTextHackZoom(text, rare, diff)`: the cache write of a hover (the hacks are -1, no buff tooltip, no override).
#[derive(Clone, Debug, PartialEq)]
pub struct HoverText {
    pub text: String,
    pub rare: i32,
    pub diff: u8,
}

/// The sign text box as vanilla draws it (Main.cs 43834-43891): the wrapped lines, the origin, the opaque box, the colours.
#[derive(Clone, Debug, PartialEq)]
pub struct SignBox {
    pub lines: Vec<Vec<u16>>,
    pub origin: [f32; 2],
    /// `Utils.DrawInvBG` rectangle and colour, when the opaque box is on.
    pub bg: Option<([i32; 4], Rgba)>,
    /// The text colour (`mouseTextColor` in all four channels, or white with the opaque box).
    pub text_color: Rgba,
}

/// What the NPC stage (`HoverOverNPCs`, 8e1i) writes. The 8e1h caller passes the default when no NPC stage is wired.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NpcStageOut {
    /// `HoveringOverAnNPC` (set false at the start of the stage, true when a town NPC's gate opens).
    pub hovering_over_npc: bool,
    /// `currentNPCShowingChatBubble` (the NPC slot), when set.
    pub chat_bubble: Option<i32>,
    /// `player.noThrow = 4` (a sim field: a write the caller applies).
    pub no_throw: Option<i32>,
    /// `player.cursorItemIconEnabled` written by the stage.
    pub cursor_item_icon_enabled: Option<bool>,
    /// `player.cursorItemIconID` and `cursorItemIconText` (the elder slime's 327 icon), when written.
    pub cursor_item_icon_id: Option<i32>,
    pub cursor_item_icon_text: Option<String>,
    /// `MouseTextHackZoom(text)` (rare 0, diff 0) of the NPC name hover.
    pub hover_text: Option<HoverText>,
    /// `npcChatRelease = false` (a click was read this frame).
    pub npc_chat_release_clear: bool,
    /// `player.releaseInventory = false` (a click with the gamepad).
    pub release_inventory_clear: bool,
    /// A click the stage read but does not run (a sim command: the caller runs the vanilla function or stops).
    pub pending_click: Option<NpcClick>,
}

/// The NPC clicks of `HoverOverNPCs` (not run by the port: sim commands, plan 70 8e1i).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NpcClick {
    /// `IngameUIWindows.CloseAll`, `dropItemCheck`, `SetTalkNPC(i)`, `npcChatText = GetChat()`, sound 24 (Main.cs 43987-43996).
    Talk(i32),
    /// `TryFreeingElderSlime(i)`: when it is true, `NPC.TransformElderSlime(i)` and sound 22 (Main.cs 43913-43919).
    ElderSlimeFree(i32),
}

/// What `DrawMouseOver` writes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HoverOut {
    /// The cache write of the item, player or NPC hover (at most one: each stage is guarded by `Main.mouseText`).
    pub hover_text: Option<HoverText>,
    /// `Main.mouseText` after the function.
    pub mouse_text: bool,
    /// `player.cursorItemIconEnabled` (the last write of the function), when written.
    pub cursor_item_icon_enabled: Option<bool>,
    /// `Main.rare` (the world item hover writes it: `inner.rare`, or -12 for an expert item).
    pub main_rare: Option<i32>,
    /// The sign box, when it takes the hover.
    pub sign: Option<SignBox>,
    /// The NPC stage's writes.
    pub npc: NpcStageOut,
}

/// `Rectangle.Intersects` of the 1x1 mouse rectangle at `(mx, my)` with `(x, y, w, h)` (XNA: half-open on the far edges).
pub(crate) fn hit_mouse(mouse: [i32; 2], r: [i32; 4]) -> bool {
    let [mx, my] = mouse;
    let [x, y, w, h] = r;
    x < mx + 1 && mx < x + w && y < my + 1 && my < y + h
}

/// The sign box (Main.cs 43834-43866): the wrap at 460 px (10 lines), the width (at most 460), the origin (the mouse + 16, +8/+2
/// with the opaque box), the clamps to the screen, the colours and the box.
pub fn plan_sign(fonts: &TextFonts, text: &str, i: &MouseOverIn) -> SignBox {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (wrapped, n) = wordwrap_string(fonts.font(FontId::MouseText), &units, SIGN_WRAP_WIDTH, SIGN_MAX_LINES, false);
    let lines: Vec<Vec<u16>> = wrapped.into_iter().take(n).map(|l| l.unwrap_or_default()).collect();
    let mut width = 0.0f32;
    for l in &lines {
        let x = measure(fonts, FontId::MouseText, l)[0];
        if width < x {
            width = x;
        }
    }
    if width > SIGN_WRAP_WIDTH as f32 {
        width = SIGN_WRAP_WIDTH as f32;
    }
    let opaque = i.opaque_box;
    let mut x = i.mouse[0] as f32 + 16.0;
    let mut y = i.mouse[1] as f32 + 16.0;
    if opaque {
        x += 8.0;
        y += 2.0;
    }
    let n_i = n as i32;
    if y > (i.screen[1] - SIGN_LINE_STEP * n_i) as f32 {
        y = (i.screen[1] - SIGN_LINE_STEP * n_i) as f32;
    }
    if x > i.screen[0] as f32 - width {
        x = i.screen[0] as f32 - width;
    }
    let p = i.mouse_text_color;
    let (text_color, bg) = if opaque {
        // `Color.Lerp(color, White, 1f)` is white; the box is drawn at (int)X - 10, (int)Y - 5, (int)width + 20 and
        // 30 * lineAmount + 5 + 5 / 2 high.
        let c = color_mul(color_mul(SIGN_BOX_COLOR, 0.925), 0.85);
        let rect = [x as i32 - 10, y as i32 - 5, width as i32 + 20, SIGN_LINE_STEP * n_i + 5 + 5 / 2];
        (WHITE, Some((rect, c)))
    } else {
        ([p, p, p, p], None)
    };
    SignBox { lines, origin: [x, y], bg, text_color }
}

/// `DrawMouseOver`'s decisions (Main.cs 43773-43892), pure: no draws, no cache write. The order is vanilla's: the world items,
/// then the other players, then the NPC stage, then the sign. Each stage runs only while `Main.mouseText` is false (the world
/// items and the players, the sign), and the NPC stage runs with the value the players left.
pub fn plan_mouse_over(fonts: &TextFonts, i: &MouseOverIn, npc_stage: &dyn Fn(bool) -> NpcStageOut) -> HoverOut {
    let mut out = HoverOut { mouse_text: i.mouse_text, ..HoverOut::default() };
    let mouse = [i.mouse_world[0] as i32, i.mouse_world[1] as i32];

    if !out.mouse_text {
        for d in i.world_items {
            let bottom = [d.position[0] + d.size[0] as f32 * 0.5, d.position[1] + d.size[1] as f32];
            let hb = d.draw_hitbox;
            let r = [(bottom[0] - hb[0] as f32 * 0.5) as i32, (bottom[1] - hb[1] as f32) as i32, hb[0], hb[1]];
            if hit_mouse(mouse, r) {
                out.cursor_item_icon_enabled = Some(false);
                let mut rare = d.item.rare;
                if d.item.expert != 0 {
                    rare = -12;
                }
                out.main_rare = Some(rare);
                let text = i.text.hover_name(&d.item, d.item.stack);
                out.hover_text = Some(HoverText { text, rare, diff: 0 });
                out.mouse_text = true;
                break;
            }
        }
    }

    for p in i.players {
        if p.index == i.my_index || p.dead || p.should_not_draw || !((p.stealth as f64) > 0.5) {
            continue;
        }
        // `(int)((double)X + width * 0.5 - 16.0)`, `(int)(Y + (float)height - 48f)`, 32 by 48.
        let x = (p.position[0] as f64 + p.size[0] as f64 * 0.5 - 16.0) as i32;
        let y = (p.position[1] + p.size[1] as f32 - 48.0) as i32;
        if !out.mouse_text && hit_mouse(mouse, [x, y, 32, 48]) {
            out.cursor_item_icon_enabled = Some(false);
            let life = p.stat_life.max(0);
            let mut text = format!("{}: {}/{}", p.name, life, p.stat_life_max2);
            if p.hostile {
                text = text + " " + i.pvp_flag;
            }
            out.hover_text = Some(HoverText { text, rare: 0, diff: p.difficulty });
            out.mouse_text = true;
        }
    }

    let npc = npc_stage(out.mouse_text);
    if let Some(e) = npc.cursor_item_icon_enabled {
        out.cursor_item_icon_enabled = Some(e);
    }
    if let Some(h) = &npc.hover_text {
        if !out.mouse_text {
            out.hover_text = Some(h.clone());
            out.mouse_text = true;
        }
    }
    out.npc = npc;

    if !out.mouse_text && i.sign_hover != -1 && !i.mouse_interface {
        if let Some(text) = i.sign_text {
            if !text.trim().is_empty() {
                out.sign = Some(plan_sign(fonts, text, i));
                out.mouse_text = true;
            }
        }
    }
    out
}

/// `DrawMouseOver`: plans the hover, applies its cache write (`MouseTextCache::set`, the hacks at -1) and draws the sign box
/// into the layer's batch. Returns what was written (the caller applies `main_rare`, `cursor_item_icon_enabled`, `no_throw`,
/// `chat_bubble` and `hovering_over_npc` to the client and sim state).
pub fn draw_mouse_over(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    state: &mut MouseTextState,
    i: &MouseOverIn,
    npc_stage: &dyn Fn(bool) -> NpcStageOut,
) -> Result<HoverOut, UiError> {
    let out = plan_mouse_over(fonts, i, npc_stage);
    if let Some(h) = &out.hover_text {
        state.cache.set(Some(h.text.as_str()), None, h.rare, h.diff, Hacked::NONE, false);
    }
    if let Some(s) = &out.sign {
        if let Some((rect, c)) = s.bg {
            draw_inv_bg(batch, assets, rect, c)?;
        }
        for (l, line) in s.lines.iter().enumerate() {
            let y = s.origin[1] + (l as i32 * SIGN_LINE_STEP) as f32;
            draw_border_string_four_way(batch, fonts, FontId::MouseText, line, s.origin[0], y, s.text_color, BLACK, [0.0, 0.0], 1.0)?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse_text::test_support::{assets, fonts};
    use trs_render::{Blend, SpriteSampler};

    /// The English strings of the tests: the hover name is `HOVER:type:stack`, the PvP flag is `PVP`.
    struct Text;
    impl LineText for Text {
        fn value(&self, key: &str, _args: &[i64]) -> String {
            key.to_string()
        }
        fn value_named(&self, key: &str, name: &str) -> String {
            format!("{key}[{name}]")
        }
        fn hover_name(&self, item: &ItemRecord, stack: i32) -> String {
            let ty = item.type_;
            if stack > 1 {
                format!("HOVER:{ty}:({stack})")
            } else {
                format!("HOVER:{ty}")
            }
        }
        fn item_name(&self, ty: i32) -> String {
            format!("ITEM:{ty}")
        }
        fn item_tooltip(&self, _ty: i32) -> Vec<String> {
            Vec::new()
        }
    }

    fn no_npc(_mouse_text: bool) -> NpcStageOut {
        NpcStageOut::default()
    }

    fn drop_at(x: f32, y: f32, ty: i32, stack: i32, expert: u8, rare: i32) -> WorldDropIn {
        let mut item = ItemRecord::new_item();
        item.type_ = ty;
        item.stack = stack;
        item.expert = expert;
        item.rare = rare;
        // Bottom = (x + 8, y + 16) for a 16 x 16 entity; the 16 x 16 draw hitbox sits on it.
        WorldDropIn { item, position: [x, y], size: [16, 16], draw_hitbox: [16, 16] }
    }

    fn base<'a>(text: &'a Text, items: &'a [WorldDropIn], players: &'a [OtherPlayerIn]) -> MouseOverIn<'a> {
        MouseOverIn {
            mouse: [300, 200],
            mouse_world: [300.0, 200.0],
            screen: [1280, 720],
            my_index: 0,
            mouse_text: false,
            mouse_interface: false,
            opaque_box: false,
            mouse_text_color: 200,
            world_items: items,
            players,
            sign_hover: -1,
            sign_text: None,
            text,
            pvp_flag: "PVP",
        }
    }

    fn player(index: i32, x: f32, y: f32) -> OtherPlayerIn {
        OtherPlayerIn {
            index,
            position: [x, y],
            size: [20, 42],
            dead: false,
            should_not_draw: false,
            stealth: 1.0,
            name: "Ann".to_string(),
            stat_life: 180,
            stat_life_max2: 400,
            hostile: false,
            difficulty: 0,
        }
    }

    #[test]
    fn a_world_item_under_the_mouse_names_it_and_sets_the_rarity_and_the_icon_flag() {
        let text = Text;
        // Bottom (300 + 8, 190 + 16) = (308, 206): the hitbox is x 300..316, y 190..206, so the mouse (300, 200) hits it.
        let items = [drop_at(300.0, 190.0, 75, 3, 0, 2)];
        let i = base(&text, &items, &[]);
        let out = plan_mouse_over(&fonts(&mut assets()), &i, &no_npc);
        assert_eq!(out.hover_text, Some(HoverText { text: "HOVER:75:(3)".to_string(), rare: 2, diff: 0 }));
        assert_eq!(out.main_rare, Some(2));
        assert_eq!(out.cursor_item_icon_enabled, Some(false));
        assert!(out.mouse_text && out.sign.is_none());
    }

    #[test]
    fn an_expert_world_item_is_rarity_minus_twelve() {
        let text = Text;
        let items = [drop_at(300.0, 190.0, 75, 1, 1, 2)];
        let out = plan_mouse_over(&fonts(&mut assets()), &base(&text, &items, &[]), &no_npc);
        assert_eq!(out.main_rare, Some(-12));
        assert_eq!(out.hover_text.map(|h| h.rare), Some(-12));
    }

    #[test]
    fn the_first_world_item_under_the_mouse_wins_and_a_miss_writes_nothing() {
        let text = Text;
        let items = [drop_at(0.0, 0.0, 1, 1, 0, 0), drop_at(300.0, 190.0, 75, 1, 0, 2), drop_at(300.0, 190.0, 9, 1, 0, 0)];
        let out = plan_mouse_over(&fonts(&mut assets()), &base(&text, &items, &[]), &no_npc);
        assert_eq!(out.hover_text.map(|h| h.text), Some("HOVER:75".to_string()));
        let far = [drop_at(0.0, 0.0, 1, 1, 0, 0)];
        let none = plan_mouse_over(&fonts(&mut assets()), &base(&text, &far, &[]), &no_npc);
        assert_eq!(none, HoverOut::default());
    }

    #[test]
    fn another_player_under_the_mouse_shows_name_life_and_pvp_flag() {
        let text = Text;
        // The hitbox: x = (int)(px + 10 - 16) = 284 .. 316, y = (int)(py + 42 - 48) = 194 .. 242 for px 290, py 200.
        let mut p = player(1, 290.0, 200.0);
        p.hostile = true;
        p.difficulty = 2;
        let players = [p];
        let out = plan_mouse_over(&fonts(&mut assets()), &base(&text, &[], &players), &no_npc);
        assert_eq!(out.hover_text, Some(HoverText { text: "Ann: 180/400 PVP".to_string(), rare: 0, diff: 2 }));
        assert_eq!(out.cursor_item_icon_enabled, Some(false));
        assert!(out.mouse_text);
    }

    #[test]
    fn the_own_player_and_hidden_or_dead_players_are_skipped() {
        let text = Text;
        let mut own = player(0, 290.0, 200.0);
        let mut hidden = player(2, 290.0, 200.0);
        hidden.stealth = 0.5;
        let mut dead = player(3, 290.0, 200.0);
        dead.dead = true;
        own.name = "Me".to_string();
        let players = [own, hidden, dead];
        let out = plan_mouse_over(&fonts(&mut assets()), &base(&text, &[], &players), &no_npc);
        assert_eq!(out, HoverOut::default());
    }

    #[test]
    fn the_sign_takes_the_hover_when_nothing_else_does_and_wraps_to_its_box() {
        let text = Text;
        let mut a = assets();
        a.add("Images/Inventory_Back13", 52, 52);
        let f = fonts(&mut a);
        let sign = "Welcome home";
        let mut i = base(&text, &[], &[]);
        i.sign_hover = 4;
        i.sign_text = Some(sign);
        i.opaque_box = true;
        i.mouse = [300, 200];
        let out = plan_mouse_over(&f, &i, &no_npc);
        let s = out.sign.clone().expect("the sign box");
        assert!(out.mouse_text && out.hover_text.is_none());
        // One line of 12 glyphs at 6 px: 72 px wide. Origin (300 + 16 + 8, 200 + 16 + 2), the box 10 px left and 5 px above.
        assert_eq!(s.lines.len(), 1);
        assert_eq!(s.origin, [324.0, 218.0]);
        assert_eq!(s.text_color, WHITE);
        let (rect, c) = s.bg.expect("the opaque box");
        assert_eq!(rect, [314, 213, 92, 30 + 5 + 2]);
        assert_eq!(c, color_mul(color_mul(SIGN_BOX_COLOR, 0.925), 0.85));
    }

    #[test]
    fn the_sign_is_clamped_to_the_screen_and_is_not_drawn_under_an_item_or_the_mouse_interface() {
        let text = Text;
        let mut a = assets();
        a.add("Images/Inventory_Back13", 52, 52);
        let f = fonts(&mut a);
        let mut i = base(&text, &[], &[]);
        i.sign_hover = 1;
        i.sign_text = Some("A sign at the edge");
        i.mouse = [1275, 715];
        i.mouse_world = [1275.0, 715.0];
        let s = plan_mouse_over(&f, &i, &no_npc).sign.expect("the sign box");
        // The box is 18 characters = 108 px wide: x clamps to 1280 - 108, y to 720 - 30.
        assert_eq!(s.origin, [1172.0, 690.0]);
        assert_eq!(s.text_color, [200, 200, 200, 200]);
        assert!(s.bg.is_none());
        // Behind an item: the item stage takes the hover, the sign does not.
        let items = [drop_at(1270.0, 700.0, 75, 1, 0, 0)];
        let behind = MouseOverIn { world_items: &items, mouse_world: [1275.0, 715.0], ..i };
        let out = plan_mouse_over(&f, &behind, &no_npc);
        assert!(out.sign.is_none());
        assert!(out.hover_text.is_some());
        // The mouse interface closes the sign.
        let mut mi = base(&text, &[], &[]);
        mi.sign_hover = 1;
        mi.sign_text = Some("x");
        mi.mouse_interface = true;
        assert!(plan_mouse_over(&f, &mi, &no_npc).sign.is_none());
    }

    #[test]
    fn the_npc_stage_gets_the_mouse_text_of_the_players_and_its_hover_takes_only_a_free_mouse_text() {
        let text = Text;
        let stage = |mouse_text: bool| {
            assert!(!mouse_text, "no item or player hover before the NPC stage");
            NpcStageOut { hover_text: Some(HoverText { text: "Guide".to_string(), rare: 0, diff: 0 }), ..NpcStageOut::default() }
        };
        let out = plan_mouse_over(&fonts(&mut assets()), &base(&text, &[], &[]), &stage);
        assert_eq!(out.hover_text.map(|h| h.text), Some("Guide".to_string()));
        assert!(out.mouse_text);
        // A player hover before the stage: the stage's text is not written (the guard), and it sees mouseText true.
        let players = [player(1, 290.0, 200.0)];
        let seen = |mouse_text: bool| {
            assert!(mouse_text);
            NpcStageOut { hover_text: Some(HoverText { text: "Guide".to_string(), rare: 0, diff: 0 }), ..NpcStageOut::default() }
        };
        let both = plan_mouse_over(&fonts(&mut assets()), &base(&text, &[], &players), &seen);
        assert_eq!(both.hover_text.map(|h| h.text), Some("Ann: 180/400".to_string()));
    }

    #[test]
    fn draw_mouse_over_sets_the_cache_for_a_hover_and_draws_the_sign_box() {
        let text = Text;
        let mut a = assets();
        a.add("Images/Inventory_Back13", 52, 52);
        let f = fonts(&mut a);
        let items = [drop_at(300.0, 190.0, 75, 1, 0, 2)];
        let i = base(&text, &items, &[]);
        let mut state = MouseTextState::default();
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let out = draw_mouse_over(&mut batch, &a, &f, &mut state, &i, &no_npc).expect("draws");
        assert!(out.mouse_text);
        assert!(state.cache.is_valid);
        assert_eq!(state.cache.cursor_text.as_deref(), Some("HOVER:75"));
        assert_eq!(state.cache.rare, 2);
        // The sign hover draws its box and lines; nothing else is in the batch.
        let mut sb_state = MouseTextState::default();
        let mut sb_i = base(&text, &[], &[]);
        sb_i.sign_hover = 4;
        sb_i.sign_text = Some("Hi");
        let mut sb_batch = UiBatch::new();
        sb_batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let sb = draw_mouse_over(&mut sb_batch, &a, &f, &mut sb_state, &sb_i, &no_npc).expect("draws");
        assert!(sb.sign.is_some());
        assert!(!sb_state.cache.is_valid, "a sign does not write the mouse text cache");
        assert!(!sb_batch.calls().is_empty(), "the sign's box and lines are recorded");
    }
}
