//! The NPC hover (plan 70, 8e1i): `Main.HoverOverNPCs` (Main.cs 43893-44023), the NPC stage of `DrawMouseOver` (8e1h's
//! `mouse_over`). It writes `NpcStageOut`: the hover text (`MouseTextHackZoom(GivenOrTypeName + life)`), `HoveringOverAnNPC`,
//! `currentNPCShowingChatBubble`, `player.noThrow`, the elder slime's cursor icon (327), and the release flags.
//!
//! The clicks (`mouseRight && npcChatRelease`) are NOT run here: they are sim commands (`SetTalkNPC`, `TryFreeingElderSlime`, the
//! chat text). They come out as `NpcStageOut::pending_click`; the caller runs them or stops (a decision, plan 70 8e1i).
//!
//! Caller inputs (not in the snapshot; the decisions of 8e1i): `NpcRowIn::town_npc` (`NPC.townNPC`), `NpcRowIn::hunter_friendly`
//! (`AppearsFriendlyToHunterPotion`: `catchItem`, the hunter override table), `NpcHoverIn::detect_creature`
//! (`Main.SceneMetrics.PerspectivePlayer.detectCreature`), `NpcHoverIn::owns_651` (`ownedProjectileCounts[651] > 0`), `stinky`,
//! `talk_npc`, `tile_interaction_happened`, the world region (`TileReachCheckSettings.Simple.GetWorldRegion`), the smart cursor's
//! NPC (`SmartInteractShowingGenuine`, `SmartInteractNPC`), `npcChatRelease`, `mouseRight`, `using_gamepad`, and the type names
//! (`Lang`, `GivenOrTypeName` of a nameless NPC).

use crate::mouse_over::{hit_mouse, HoverText, NpcClick, NpcStageOut};

/// One NPC slot. `npcs` must hold every slot in order (`index` == the position), with `active: false` for an empty slot: the
/// real-life lookup (`npc[realLife]`) reads the head's row whether or not the head is in the loop.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NpcRowIn {
    pub index: i32,
    pub active: bool,
    /// `type` (netID).
    pub type_: i32,
    /// `position` without `netOffset` (the row's `x`, `y`; the caller checks that the snapshot holds it without the offset).
    pub position: [f32; 2],
    /// `netOffset`, added to `position` for the test (taken back after it).
    pub net_offset: [f32; 2],
    /// `width`, `height` (the row's sizes).
    pub size: [i32; 2],
    /// `frame.Width`, `frame.Height` (the row's frame sizes).
    pub frame: [i32; 2],
    pub direction: i8,
    /// `ai[0]` and `ai[3]` are read; the others are not.
    pub ai: [f32; 4],
    /// `aiStyle`.
    pub ai_style: i32,
    /// `shimmerTransparency`.
    pub shimmer_transparency: f32,
    /// `AppearsFriendlyToHunterPotion()` (caller: `friendly || catchItem > 0 || (damage == 0 && lifeMax == 5)`, with the override).
    pub hunter_friendly: bool,
    /// `townNPC` (not in the snapshot).
    pub town_npc: bool,
    /// `realLife` (the worm's head, -1 for none).
    pub real_life: i32,
    pub life: i32,
    pub life_max: i32,
    /// `ShowLife` (the snapshot's `show_life`).
    pub show_life: bool,
    /// `GivenName` (the housing name of a town NPC); empty when none.
    pub given_name: String,
}

/// The inputs of `HoverOverNPCs`.
pub struct NpcHoverIn<'a> {
    /// Every NPC slot, in order (see `NpcRowIn`).
    pub npcs: &'a [NpcRowIn],
    /// The mouse rectangle's position (the `mouseRectangle` of `DrawMouseOver`, the ints of `ReverseGravitySupport` + zoom).
    pub mouse: [i32; 2],
    /// `TileReachCheckSettings.Simple.GetWorldRegion(player)`: x, y, width, height.
    pub world_region: [i32; 4],
    pub smart_showing_genuine: bool,
    pub smart_npc: i32,
    /// `player.dead`.
    pub player_dead: bool,
    /// `player.stinky`.
    pub stinky: bool,
    /// `player.mouseInterface`.
    pub mouse_interface: bool,
    /// `player.ownedProjectileCounts[651] > 0`.
    pub owns_651: bool,
    /// `Main.SceneMetrics.PerspectivePlayer.detectCreature`.
    pub detect_creature: bool,
    pub mouse_right: bool,
    pub npc_chat_release: bool,
    pub using_gamepad: bool,
    /// `player.talkNPC`, `player.tileInteractionHappened`.
    pub talk_npc: i32,
    pub tile_interaction_happened: bool,
    /// `Lang` type name of an NPC type (`TypeName`).
    pub type_name: &'a dyn Fn(i32) -> String,
}

/// `Utils.CenteredRectangle(center, size)`: `(int)(c - s / 2)` and the size as ints.
fn centered(c: [f32; 2], s: [f32; 2]) -> [i32; 4] {
    [(c[0] - s[0] / 2.0) as i32, (c[1] - s[1] / 2.0) as i32, s[0] as i32, s[1] as i32]
}

/// `Rectangle.Intersects` (XNA: the far edges are exclusive).
fn rect_intersects(a: [i32; 4], b: [i32; 4]) -> bool {
    b[0] < a[0] + a[2] && a[0] < b[0] + b[2] && b[1] < a[1] + a[3] && a[1] < b[1] + b[3]
}

/// `CurrentlyShimmerTransparent()`: `shimmerTransparency > 0`, hidden unless a detect-creature potion shows the friendly ones.
fn shimmer_transparent(row: &NpcRowIn, detect: bool) -> bool {
    if row.shimmer_transparency > 0.0 {
        if detect {
            return row.hunter_friendly;
        }
        return true;
    }
    false
}

pub const TOWN_LIKE: [i32; 8] = [105, 106, 123, 354, 376, 579, 453, 589];

/// `HoverOverNPCs(mouseRectangle)` with `Main.mouseText` as `mouse_text` at its entry (after the item and player stages).
/// Returns the stage's writes; `mouse_text` only gates them (the stage does not write it: the caller ORs the hover text in).
pub fn hover_over_npcs(i: &NpcHoverIn, mouse_text: bool) -> NpcStageOut {
    let mut out = NpcStageOut::default();
    let mt = mouse_text;
    for row in i.npcs {
        if !row.active || shimmer_transparent(row, i.detect_creature) {
            continue;
        }
        let pos = [row.position[0] + row.net_offset[0], row.position[1] + row.net_offset[1]];
        let w = row.size[0];
        let h = row.size[1];
        // `nPC.Bottom` and the frame rectangle: `(int)Bottom.X - frame.Width / 2` (an int division), `(int)Bottom.Y - frame.Height`.
        let bottom = [pos[0] + w as f32 / 2.0, pos[1] + h as f32];
        let mut value = [bottom[0] as i32 - row.frame[0] / 2, bottom[1] as i32 - row.frame[1], row.frame[0], row.frame[1]];
        let t = row.type_;
        if (87..=92).contains(&t) {
            value = [(pos[0] as f64 + w as f64 * 0.5 - 32.0) as i32, (pos[1] as f64 + h as f64 * 0.5 - 32.0) as i32, 64, 64];
        }
        if t == 677 {
            value = centered([pos[0] + w as f32 / 2.0, pos[1] + h as f32 / 2.0], [20.0, 20.0]);
        }
        if t == 696 || t == 695 {
            value = centered([bottom[0] - (row.direction as i32 * -10) as f32, bottom[1] - 20.0], [60.0, 40.0]);
        }
        let flag = hit_mouse(i.mouse, value);
        let flag2 = flag || (i.smart_showing_genuine && i.smart_npc == row.index);
        let gate = (t != 85 && t != 341 && t != 629 && row.ai_style != 87) || row.ai[0] != 0.0;
        if !(flag2 && gate && (t != 694 || row.ai[3] != 3.0) && t != 690 && t != 488) {
            continue;
        }
        if t == 685 {
            // The elder slime: the cursor icon 327 (only when no text is up), `noThrow`, and the free click.
            if !mt {
                out.cursor_item_icon_enabled = Some(true);
                out.cursor_item_icon_id = Some(327);
                out.cursor_item_icon_text = Some(String::new());
            }
            if !i.player_dead {
                out.no_throw = Some(4);
                if i.mouse_right && i.npc_chat_release {
                    out.npc_chat_release_clear = true;
                    if i.using_gamepad {
                        out.release_inventory_clear = true;
                    }
                    if i.talk_npc != row.index && !i.tile_interaction_happened {
                        out.pending_click = Some(NpcClick::ElderSlimeFree(row.index));
                    }
                }
            }
        } else {
            let mut flag3 = i.smart_showing_genuine && i.smart_npc == row.index;
            if row.town_npc || TOWN_LIKE.contains(&t) {
                // `worldRegion.Intersects((int)position.X, (int)position.Y, width, height)`.
                if rect_intersects(i.world_region, [pos[0] as i32, pos[1] as i32, w, h]) {
                    flag3 = true;
                }
            }
            if i.owns_651 || i.stinky || i.mouse_interface {
                flag3 = false;
            }
            if flag3 && !i.player_dead {
                out.no_throw = Some(4);
                out.hovering_over_npc = true;
                out.chat_bubble = Some(row.index);
                if i.mouse_right && i.npc_chat_release {
                    out.npc_chat_release_clear = true;
                    if i.using_gamepad {
                        out.release_inventory_clear = true;
                    }
                    if i.talk_npc != row.index && !i.tile_interaction_happened {
                        out.pending_click = Some(NpcClick::Talk(row.index));
                    }
                }
            }
            if flag && !mt {
                out.cursor_item_icon_enabled = Some(false);
                let mut text = if row.given_name.is_empty() { (i.type_name)(t) } else { row.given_name.clone() };
                // `npc[realLife >= 0 ? realLife : i]`: the life of the head (or of the NPC), when it has more than one and shows it.
                let num = if row.real_life >= 0 { row.real_life } else { row.index };
                if let Some(n) = i.npcs.get(num as usize) {
                    if n.life_max > 1 && n.show_life {
                        text = format!("{text}: {}/{}", n.life, n.life_max);
                    }
                }
                out.hover_text = Some(HoverText { text, rare: 0, diff: 0 });
                break;
            }
            if flag2 {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse_over::{plan_mouse_over, MouseOverIn, WorldDropIn};
    use crate::mouse_text::test_support::{assets, fonts};
    use crate::item_lines::LineText;
    use terraria_rs::item_record::ItemRecord;

    struct Text;
    impl LineText for Text {
        fn value(&self, key: &str, _args: &[i64]) -> String {
            key.to_string()
        }
        fn value_named(&self, key: &str, name: &str) -> String {
            format!("{key}[{name}]")
        }
        fn hover_name(&self, item: &ItemRecord, _stack: i32) -> String {
            let ty = item.type_;
            format!("HOVER:{ty}")
        }
        fn item_name(&self, ty: i32) -> String {
            format!("ITEM:{ty}")
        }
        fn item_tooltip(&self, _ty: i32) -> Vec<String> {
            Vec::new()
        }
    }

    fn type_name(t: i32) -> String {
        match t {
            1 => "Green Slime".to_string(),
            22 => "Guide".to_string(),
            685 => "Elder Slime".to_string(),
            _ => format!("NPC{t}"),
        }
    }

    /// A 20 x 30 NPC whose frame is 20 x 30 at `(x, y)`: its box is `(x, y, 20, 30)`.
    fn row(index: i32, t: i32, x: f32, y: f32) -> NpcRowIn {
        NpcRowIn { index, active: true, type_: t, position: [x, y], size: [20, 30], frame: [20, 30], real_life: -1, ..NpcRowIn::default() }
    }

    /// The slot table: the rows at their slots, empty slots as inactive rows up to the last one.
    fn table(rows: Vec<NpcRowIn>) -> Vec<NpcRowIn> {
        let n = rows.iter().map(|r| r.index as usize + 1).max().unwrap_or(0);
        let mut t: Vec<NpcRowIn> = (0..n).map(|k| NpcRowIn { index: k as i32, ..NpcRowIn::default() }).collect();
        for r in rows {
            let k = r.index as usize;
            t[k] = r;
        }
        t
    }

    fn input<'a>(npcs: &'a [NpcRowIn], tn: &'a dyn Fn(i32) -> String) -> NpcHoverIn<'a> {
        NpcHoverIn {
            npcs,
            mouse: [300, 200],
            world_region: [0, 0, 0, 0],
            smart_showing_genuine: false,
            smart_npc: -1,
            player_dead: false,
            stinky: false,
            mouse_interface: false,
            owns_651: false,
            detect_creature: false,
            mouse_right: false,
            npc_chat_release: false,
            using_gamepad: false,
            talk_npc: -1,
            tile_interaction_happened: false,
            type_name: tn,
        }
    }

    #[test]
    fn a_hostile_npc_under_the_mouse_shows_its_name_and_life() {
        let rows = table(vec![NpcRowIn { show_life: true, life: 20, life_max: 30, ..row(3, 1, 290.0, 180.0) }]);
        let tn = type_name;
        let out = hover_npcs_default(&rows, &tn, false);
        assert_eq!(out.hover_text, Some(HoverText { text: "Green Slime: 20/30".to_string(), rare: 0, diff: 0 }));
        assert!(!out.hovering_over_npc, "a hostile NPC is not a chat target");
        assert_eq!(out.chat_bubble, None);
        assert_eq!(out.no_throw, None);
        assert_eq!(out.cursor_item_icon_enabled, Some(false));
    }

    #[test]
    fn a_town_npc_shows_its_housing_name_and_life_and_opens_the_chat_bubble() {
        let rows = table(vec![NpcRowIn {
            town_npc: true,
            given_name: "Alice".to_string(),
            show_life: true,
            life: 250,
            life_max: 250,
            ..row(7, 22, 290.0, 180.0)
        }]);
        let tn = type_name;
        // a town NPC opens the chat only inside the world region (the reach of the player)
        let mut i = input(&rows, &tn);
        i.world_region = [0, 0, 1000, 1000];
        let out = hover_over_npcs(&i, false);
        assert_eq!(out.hover_text.map(|h| h.text), Some("Alice: 250/250".to_string()));
        assert!(out.hovering_over_npc);
        assert_eq!(out.chat_bubble, Some(7));
        assert_eq!(out.no_throw, Some(4));
        assert_eq!(out.pending_click, None);
    }

    #[test]
    fn the_three_flag_states_are_nothing_chat_only_and_the_hover_text_with_the_chat_bubble() {
        let tn = type_name;
        // (a) nothing under the mouse: every flag clear.
        let empty = table(vec![row(0, 1, 900.0, 600.0)]);
        assert_eq!(hover_npcs_default(&empty, &tn, false), NpcStageOut::default());
        // (b) a town NPC inside the world region, not under the mouse, but the smart cursor's NPC (flag2): the chat flags, no text.
        let mut region = input(&[], &tn);
        let town = table(vec![NpcRowIn { town_npc: true, ..row(2, 22, 400.0, 400.0) }]);
        region.npcs = &town;
        region.world_region = [380, 380, 100, 100];
        region.smart_showing_genuine = true;
        region.smart_npc = 2;
        let chat = hover_npcs(&region, false);
        assert!(chat.hovering_over_npc && chat.chat_bubble == Some(2) && chat.no_throw == Some(4));
        assert_eq!(chat.hover_text, None);
        // (c) the same NPC under the mouse while dead: text, no chat, no noThrow.
        let under = table(vec![NpcRowIn { town_npc: true, show_life: true, life: 5, life_max: 9, ..row(2, 22, 290.0, 180.0) }]);
        let mut dead = input(&under, &tn);
        dead.player_dead = true;
        let text = hover_npcs(&dead, false);
        assert!(!text.hovering_over_npc && text.chat_bubble.is_none() && text.no_throw.is_none());
        assert_eq!(text.hover_text.map(|h| h.text), Some("Guide: 5/9".to_string()));
    }

    #[test]
    fn a_worm_segment_shows_the_life_of_its_head() {
        let rows = table(vec![
            NpcRowIn { show_life: true, life: 40, life_max: 100, ..row(0, 13, 900.0, 900.0) },
            NpcRowIn { real_life: 0, ..row(5, 14, 290.0, 180.0) },
        ]);
        let tn = type_name;
        let out = hover_npcs_default(&rows, &tn, false);
        // the segment's name is its type, the life is the head's (slot 0 in the table)
        assert_eq!(out.hover_text.map(|h| h.text), Some("NPC14: 40/100".to_string()));
    }

    #[test]
    fn a_shimmer_transparent_npc_is_skipped_and_the_elder_slime_sets_the_icon() {
        let tn = type_name;
        let shim = table(vec![NpcRowIn { shimmer_transparency: 1.0, ..row(1, 1, 290.0, 180.0) }]);
        assert_eq!(hover_npcs_default(&shim, &tn, false), NpcStageOut::default());
        // with a detect creature potion, the hunter-friendly ones are the transparent ones (CurrentlyShimmerTransparent): the others show
        let mut det = input(&shim, &tn);
        let shim_hostile = table(vec![NpcRowIn { shimmer_transparency: 1.0, hunter_friendly: false, ..row(1, 1, 290.0, 180.0) }]);
        det.npcs = &shim_hostile;
        det.detect_creature = true;
        assert!(hover_npcs(&det, false).hover_text.is_some());
        let shim_friendly = table(vec![NpcRowIn { shimmer_transparency: 1.0, hunter_friendly: true, ..row(1, 1, 290.0, 180.0) }]);
        det.npcs = &shim_friendly;
        assert_eq!(hover_npcs(&det, false), NpcStageOut::default());
        // the elder slime (685) takes the icon 327 and noThrow, and no text
        let slime = table(vec![row(4, 685, 290.0, 180.0)]);
        let e = hover_npcs_default(&slime, &tn, false);
        assert_eq!((e.cursor_item_icon_enabled, e.cursor_item_icon_id, e.no_throw), (Some(true), Some(327), Some(4)));
        assert_eq!(e.hover_text, None);
    }

    #[test]
    fn a_click_is_pending_for_the_caller_and_the_release_flags_are_set() {
        let rows = table(vec![NpcRowIn { town_npc: true, ..row(7, 22, 290.0, 180.0) }]);
        let tn = type_name;
        let mut i = input(&rows, &tn);
        i.world_region = [0, 0, 1000, 1000];
        i.mouse_right = true;
        i.npc_chat_release = true;
        i.using_gamepad = true;
        i.talk_npc = -1;
        let out = hover_npcs(&i, false);
        assert_eq!(out.pending_click, Some(NpcClick::Talk(7)));
        assert!(out.npc_chat_release_clear && out.release_inventory_clear);
        // already talking to it: no click
        i.talk_npc = 7;
        assert_eq!(hover_npcs(&i, false).pending_click, None);
    }

    #[test]
    fn the_plan_gives_the_npc_stage_the_players_mouse_text_and_keeps_an_earlier_hover() {
        let rows = table(vec![NpcRowIn { show_life: true, life: 1, life_max: 2, ..row(3, 1, 290.0, 180.0) }]);
        let tn = type_name;
        let t = Text;
        let mut a = assets();
        let f = fonts(&mut a);
        // a world item under the mouse hides the NPC's text (the stage gets mouse_text = true)
        let items = [WorldDropIn {
            item: ItemRecord::new_item(),
            position: [300.0, 190.0],
            size: [16, 16],
            draw_hitbox: [16, 16],
        }];
        let inp = MouseOverIn {
            mouse: [300, 200],
            mouse_world: [300.0, 200.0],
            screen: [1280, 720],
            my_index: 0,
            mouse_text: false,
            mouse_interface: false,
            opaque_box: false,
            mouse_text_color: 0,
            world_items: &items,
            players: &[],
            sign_hover: -1,
            sign_text: None,
            text: &t,
            pvp_flag: "PVP",
        };
        let stage = |mt: bool| hover_over_npcs(&input(&rows, &tn), mt);
        let out = plan_mouse_over(&f, &inp, &stage);
        assert_eq!(out.hover_text.map(|h| h.text), Some("HOVER:0".to_string()));
        // the NPC stage ran with mouseText true: flag2 breaks it, and it writes no text and no icon
        assert_eq!(out.npc.hover_text, None);
        assert_eq!(out.npc.cursor_item_icon_enabled, None);
        assert!(!out.npc.hovering_over_npc);
    }

    fn hover_npcs(i: &NpcHoverIn, mt: bool) -> NpcStageOut {
        hover_over_npcs(i, mt)
    }

    fn hover_npcs_default(rows: &[NpcRowIn], tn: &dyn Fn(i32) -> String, mt: bool) -> NpcStageOut {
        hover_over_npcs(&input(rows, tn), mt)
    }
}
