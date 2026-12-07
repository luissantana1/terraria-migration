//! `NPC.CanTalk` (NPC.cs 6664-6673) on the generated table (`npc_cantalk`, from pristine SetDefaults; plan 69, 7c part 3,
//! step 2). The instance's `aiStyle` and `velocity.Y` are inputs: `aiStyle` is per instance (type 369 writes it at NPC.cs
//! 54024), so the caller passes it; the table gives the SetDefaults value.

use crate::npc_cantalk::{TalkRow, NPC_TOWN_LIKE};

/// The row of a town-like type (`isLikeATownNPC` at `SetDefaults`), `None` for the other types.
pub fn talk_row(npc_type: i32) -> Option<&'static TalkRow> {
    NPC_TOWN_LIKE.binary_search_by_key(&npc_type, |r| r.npc_type).ok().map(|i| &NPC_TOWN_LIKE[i])
}

/// `NPC.CanTalk` (NPC.cs 6664-6673): `isLikeATownNPC && aiStyle == 7 && velocity.Y == 0f`, then `!IsTownPet[type]`.
/// `ai_style` is the instance's `aiStyle` and `velocity_y` its `velocity.Y`; the type's own constants come from the table.
pub fn can_talk(npc_type: i32, ai_style: i32, velocity_y: f32) -> bool {
    match talk_row(npc_type) {
        Some(row) => ai_style == 7 && velocity_y == 0.0 && !row.is_town_pet,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_town_types() {
        assert_eq!(talk_row(22), Some(&TalkRow { npc_type: 22, ai_style: 7, is_town_pet: false }));
        assert_eq!(talk_row(453).map(|r| r.ai_style), Some(7), "type 453 is town-like without townNPC");
        assert!(talk_row(1).is_none(), "blue slime is not town-like");
        assert!(talk_row(638).is_some_and(|r| r.is_town_pet));
        assert_eq!(NPC_TOWN_LIKE.len(), 40);
    }

    #[test]
    fn can_talk_needs_the_town_style_on_the_ground_and_not_a_pet() {
        assert!(can_talk(22, 7, 0.0), "the Guide, grounded");
        assert!(!can_talk(22, 7, 0.5), "airborne (velocity.Y != 0)");
        assert!(!can_talk(22, 3, 0.0), "aiStyle is not 7");
        assert!(!can_talk(638, 7, 0.0), "IsTownPet");
        assert!(!can_talk(1, 7, 0.0), "not town-like");
        assert!(can_talk(453, 7, 0.0));
    }
}
