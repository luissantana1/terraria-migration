//! `EmoteBubble.CheckForNPCsToReactToEmoteBubble` (GameContent/UI/EmoteBubble.cs 152-167; plan 70, 8g7a): the town NPCs
//! near a player who has just made an emote turn to face the player and get `ai[0]` 19 (a reaction of about 220 ticks).
//!
//! This is NPC AI state, so it is an OUT EVENT list, not a write: the function returns one [`NpcReact`] per NPC that vanilla
//! would change, in slot order, and the NPC owner (the sim, or the C# executor of `CALL 631` until the NPC port) applies it.
//! Nothing here changes an NPC. The line-of-sight check (`Collision.CanHitLine`, zero widths) is a caller closure, because
//! the tile grid belongs to the world.
//!
//! Vanilla's `emoteID` parameter is not read by the body, so the port does not take it. The NPC's `netUpdate` flag is carried
//! as [`NpcReact::net_update`] (always true, as vanilla sets it). No snapshot, input, CALL, command-kind or ABI change.

/// One NPC slot as the check reads it (`Main.npc[i]`). `top` is `Entity.Top` and `center` is `Entity.Center`, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReactNpc {
    pub active: bool,
    pub ai_style: i32,
    pub town_npc: bool,
    pub ai0: f32,
    pub position_x: f32,
    pub top: [f32; 2],
    pub center: [f32; 2],
}

/// The player who made the emote (`Player player`): `whoAmI`, `CanBeTalkedTo`, `Center`, `Top` and `position.X`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReactPlayer {
    pub who_am_i: i32,
    pub can_be_talked_to: bool,
    pub center: [f32; 2],
    pub top: [f32; 2],
    pub position_x: f32,
}

/// The out event for one NPC: vanilla's writes to `Main.npc[npc]` (`ai[0]`, `ai[1]`, `ai[2]`, `direction`, `netUpdate`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcReact {
    /// The slot index in `Main.npc`.
    pub npc: usize,
    /// `ai[0] = 19f`, `ai[1] = 220f`, `ai[2] = player.whoAmI` (as a float).
    pub ai: [f32; 3],
    /// `direction`: `(nPC.position.X < player.position.X).ToDirectionInt()`, so +1 when the NPC is left of the player.
    pub direction: i32,
    pub net_update: bool,
}

/// `Vector2.Distance(a, b)` in single precision.
fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    (dx * dx + dy * dy).sqrt()
}

/// `CheckForNPCsToReactToEmoteBubble(emoteID, player)`: the events for every NPC slot that vanilla turns to face the player.
///
/// The test per NPC, in vanilla's order: active, `aiStyle == 7`, `townNPC`, `!(ai[0] >= 2)`, and then either
/// (`player.CanBeTalkedTo` and the distance to the player's centre `< 200`) or the line of sight from the NPC's top to the
/// player's top being blocked. `can_hit_line(top1, top2)` is `Collision.CanHitLine(top1, 0, 0, top2, 0, 0)`; it is asked only
/// when the distance test does not already decide (vanilla's `||` short-circuit).
pub fn check_for_npcs_to_react<F: FnMut([f32; 2], [f32; 2]) -> bool>(
    player: &ReactPlayer,
    npcs: &[ReactNpc],
    mut can_hit_line: F,
) -> Vec<NpcReact> {
    let mut out = Vec::new();
    for (i, n) in npcs.iter().enumerate() {
        if !(n.active && n.ai_style == 7 && n.town_npc) || n.ai0 >= 2.0 {
            continue;
        }
        let near = player.can_be_talked_to && distance(n.center, player.center) < 200.0;
        let reacts = near || !can_hit_line(n.top, player.top);
        if !reacts {
            continue;
        }
        let direction = if n.position_x < player.position_x { 1 } else { -1 };
        out.push(NpcReact { npc: i, ai: [19.0, 220.0, player.who_am_i as f32], direction, net_update: true });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town(x: f32, center: [f32; 2]) -> ReactNpc {
        ReactNpc { active: true, ai_style: 7, town_npc: true, ai0: 0.0, position_x: x, top: center, center }
    }

    fn player(center: [f32; 2]) -> ReactPlayer {
        ReactPlayer { who_am_i: 3, can_be_talked_to: true, center, top: [center[0], center[1] - 21.0], position_x: center[0] - 8.0 }
    }

    /// A line of sight that is always clear, counting its calls.
    fn clear(calls: &mut u32) -> impl FnMut([f32; 2], [f32; 2]) -> bool + '_ {
        move |_, _| {
            *calls += 1;
            true
        }
    }

    #[test]
    fn a_town_npc_within_200_px_turns_to_the_talking_player() {
        let p = player([1000.0, 500.0]);
        let npcs = [town(900.0, [1100.0, 500.0])];
        let mut calls = 0;
        let out = check_for_npcs_to_react(&p, &npcs, clear(&mut calls));
        assert_eq!(out, vec![NpcReact { npc: 0, ai: [19.0, 220.0, 3.0], direction: 1, net_update: true }]);
        assert_eq!(calls, 0, "the distance test decided: no line-of-sight query");
    }

    #[test]
    fn direction_is_minus_one_when_the_npc_is_right_of_the_player() {
        let p = player([1000.0, 500.0]);
        let npcs = [town(1100.0, [1100.0, 500.0])];
        let mut calls = 0;
        let out = check_for_npcs_to_react(&p, &npcs, clear(&mut calls));
        assert_eq!(out[0].direction, -1, "ToDirectionInt(false)");
    }

    #[test]
    fn an_npc_that_is_far_away_with_a_clear_line_is_not_changed() {
        let p = player([1000.0, 500.0]);
        let npcs = [town(400.0, [400.0, 500.0])];
        let mut calls = 0;
        let out = check_for_npcs_to_react(&p, &npcs, clear(&mut calls));
        assert!(out.is_empty());
        assert_eq!(calls, 1, "the line of sight is asked when the distance fails");
    }

    #[test]
    fn a_blocked_line_turns_a_far_npc_too() {
        let p = player([1000.0, 500.0]);
        let npcs = [town(400.0, [400.0, 500.0])];
        let out = check_for_npcs_to_react(&p, &npcs, |_, _| false);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn a_player_who_cannot_be_talked_to_turns_a_near_npc_only_through_a_blocked_line() {
        let mut p = player([1000.0, 500.0]);
        p.can_be_talked_to = false;
        let npcs = [town(900.0, [1100.0, 500.0])];
        let mut calls = 0;
        assert!(check_for_npcs_to_react(&p, &npcs, clear(&mut calls)).is_empty());
        assert_eq!(calls, 1);
        assert_eq!(check_for_npcs_to_react(&p, &npcs, |_, _| false).len(), 1);
    }

    #[test]
    fn distance_is_strictly_under_200() {
        let p = player([1000.0, 500.0]);
        let mut calls = 0;
        let at_200 = [town(800.0, [1200.0, 500.0])];
        assert!(check_for_npcs_to_react(&p, &at_200, clear(&mut calls)).is_empty(), "200 is not < 200");
        let under = [town(801.0, [1199.0, 500.0])];
        assert_eq!(check_for_npcs_to_react(&p, &under, clear(&mut calls)).len(), 1);
    }

    #[test]
    fn excluded_npcs_are_skipped_before_any_check() {
        let p = player([1000.0, 500.0]);
        let mut calls = 0;
        let mut inactive = town(900.0, [1100.0, 500.0]);
        inactive.active = false;
        let mut other_style = town(900.0, [1100.0, 500.0]);
        other_style.ai_style = 8;
        let mut not_town = town(900.0, [1100.0, 500.0]);
        not_town.town_npc = false;
        let mut busy = town(900.0, [1100.0, 500.0]);
        busy.ai0 = 2.0;
        let npcs = [inactive, other_style, not_town, busy];
        assert!(check_for_npcs_to_react(&p, &npcs, clear(&mut calls)).is_empty());
        assert_eq!(calls, 0);
    }

    #[test]
    fn ai0_just_under_two_still_reacts_and_the_events_keep_slot_order() {
        let p = player([1000.0, 500.0]);
        let mut low = town(900.0, [1100.0, 500.0]);
        low.ai0 = 1.9;
        let npcs = [town(900.0, [1100.0, 500.0]), low];
        let mut calls = 0;
        let out = check_for_npcs_to_react(&p, &npcs, clear(&mut calls));
        assert_eq!(out.iter().map(|r| r.npc).collect::<Vec<_>>(), vec![0, 1]);
    }
}
