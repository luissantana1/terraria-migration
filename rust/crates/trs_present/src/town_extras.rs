//! What a townsperson wears and holds beyond the body: `Main.DrawNPCExtras` (Main.cs 27405-27967), the party hat and the item that is shown
//! (`ai[0] == 23`). Not here: the weapons and tools of an attack (Main.cs 27687-27895).

use trs_render::{Sprite, TextureId};

use crate::npc_draw::{get_alpha, sprite, NpcDraw, Rgba};

/// `TextureAssets.Extra[72]`: twenty hats in a row.
pub const HATS: &str = "Images/Extra_72";

/// `NPCID.Sets.TownNPCsFramingGroups`: how far the head goes up and down in each frame.
const HEADS: [&[i32]; 8] = [
    &[0, 0, 0, -2, -2, -2, 0, 0, 0, 0, -2, -2, -2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    &[0, 0, 0, -2, -2, -2, 0, 0, 0, -2, -2, -2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    &[0, 0, 0, -2, -2, -2, 0, 0, -2, -2, -2, -2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    &[0, 0, -2, 0, 0, 0, 0, -2, -2, -2, 0, 0, 0, 0, -2, -2, 0, 0, 0, 0, 0, 0],
    &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 2, 4, 6, 4, 2, 2, -2, -4, -6, -4, -2, -4, -4, -6, -6, -6, -4],
    &[0, 0, 0, 0, 0, 0, 0, 0, -2, -2, -2, 0, 0, -2, -2, 0, 0, 4, 6, 6, 6, 6, 4, 4, 4, 4, 4, 4],
    &[0, 0, -2, -4, -4, -2, 0, -2, 0, 0, 2, 4, 6, 4, 2, 0, -2, -4, -6, -6, -6, -6, -6, -6, -4, -2],
    &[0, -2, 0, -2, -4, -6, -4, -2, 0, 0, 2, 2, 4, 2],
];

/// `NPCID.Sets.NPCFramingGroup`.
fn framing_group(t: i32) -> usize {
    match t {
        18 | 20 | 208 | 178 | 124 | 353 | 633 => 1,
        369 => 2,
        160 => 3,
        637 => 4,
        638 => 5,
        656 => 6,
        670 | 678..=684 => 7,
        _ => 0,
    }
}

/// `NPCID.Sets.HatOffsetY`.
fn hat_offset_y(t: i32) -> i32 {
    match t {
        227 | 229 | 37 | 54 | 209 | 656 => 4,
        107 | 108 | 17 | 208 | 142 | 124 | 453 | 588 | 663 => 2,
        38 => 8,
        160 => -10,
        369 | 441 => 6,
        353 | 633 | 550 => -2,
        _ => 0,
    }
}

/// `NPCID.Sets.IsTownSlime`.
fn town_slime(t: i32) -> bool {
    matches!(t, 670 | 678..=684)
}

/// `NPC.GetPartyHatColor` of somebody of this name in the slot `who`: 1 (blue), 2 (pink), 3 (cyan) or 4 (purple), as `PartyHatColor`; 0 for no name.
pub fn party_hat_color(name: &str, who: i32, moon_phase: i32, day_time: bool) -> i32 {
    let Some(first) = name.encode_utf16().next() else { return 0 };
    let moon = moon_phase - i32::from(day_time);
    let n = name.encode_utf16().count() as i32 + i32::from(first) + who + moon * if who % 2 == 0 { 1 } else { -1 };
    let n = if n < 0 { n + 5 } else { n } % 5;
    if n == 0 { 1 } else { n }
}

/// The party hat (Main.cs 27407-27683), in `npcColor` times the NPC's opacity. `color`: [`party_hat_color`]; `shimmered`: `IsShimmerVariant`.
pub fn party_hat(n: &NpcDraw, color: i32, shimmered: bool, sheet: (TextureId, (i32, i32)), out: &mut Vec<Sprite>) {
    let t = n.npc_type;
    let heads = HEADS[framing_group(t)];
    let mut row = (n.frame[1] / n.frame[3].max(1)) as usize;
    if row >= heads.len() {
        row = 0;
    }
    // The blue one (1) is the first of the sheet.
    let hat = match color {
        2 => 16,
        3 => 17,
        4 => 18,
        5 => 19,
        _ => 0,
    };
    let (w, h) = (sheet.1 .0 / 20, sheet.1 .1);
    let (mut x, mut y) = (0, 0);
    let mut facing = n.sprite_direction;
    match t {
        663 => x = 1,
        637 => x = 6 + match row { 19 | 22..=27 => -2, 11..=15 => 2, _ => 0 },
        638 => x = 12,
        656 => x = 6 + match row { 1..=3 | 8 => -2, 18..=25 => -4, _ => 0 },
        _ => {}
    }
    if town_slime(t) {
        facing = -facing;
        (x, y) = match t {
            670 | 679 => (-1, 0),
            681 => (-2, 0),
            682 => (-1, 2),
            683 => (-1, -2),
            684 => (-4, 0),
            _ => (1, 0),
        };
    }
    if shimmered {
        match t {
            38 => (x, y) = (x + 2, -2),
            178 | 228 => (x, y) = (-4, -4),
            107 => (x, y) = (2, -6),
            54 => y = -6,
            160 => y = -2,
            108 | 124 | 208 | 209 | 227 => y = -4,
            _ => {}
        }
    }
    // Sitting.
    let sits = if n.ai0 == 5f32 { match t { 38 | 663 => -8, 124 => -2, 550 | 588 => -4, 108 | 178 => -6, 637 => -12, _ => -4 } } else { 0 };
    let mut off = [(-2 * facing) as f32, -(n.height as f32) + n.gfx_offset_y];
    off[0] += (x * facing) as f32;
    off[1] += (heads[row] + y + hat_offset_y(t) + sits) as f32;
    if t == 229 && n.ai0 == 12f32 {
        off[0] -= (facing * 4) as f32;
    }
    if t == 550 && n.ai0 == 5f32 {
        off[0] += (facing * 7) as f32;
    }
    let side = match t {
        550 | 227 => -4,
        228 | 678 | 681 | 682 => -2,
        17..=20 | 22 | 124 | 229 | 353 | 633 | 637 | 638 | 656 | 670 | 679 | 680 | 683 | 684 => -1,
        37 | 38 | 54 | 107 | 108 | 160 | 207 | 209 => -3,
        178 | 208 | 369 => 1,
        _ => 0,
    };
    off[0] += (side * facing) as f32;
    off[0] += (4 * facing) as f32;
    let at = [
        n.position[0] + n.width as f32 / 2f32 + off[0] * n.scale - n.screen[0],
        n.position[1] + n.height as f32 + off[1] * n.scale - n.screen[1],
    ];
    let shown = (1f32 - n.alpha as f32 / 255f32) * if n.shimmer > 0f32 { 1f32 - n.shimmer } else { 1f32 };
    let tint: Rgba = n.light.map(|c| (f32::from(c) * shown) as u8);
    let src = [(w * hat) as f32, 0f32, (w - 2) as f32, (h - 2) as f32];
    let origin = [(w - 2 - (w - 2) / 2) as f32, (h - 2 - 12) as f32];
    let flip = (n.sprite_direction == 1) != town_slime(t);
    out.push(sprite(sheet.0, src, at, tint, 0f32, origin, n.scale, flip));
}

/// The item somebody shows (`ai[0] == 23`, the item `ai[2]`; Main.cs 27896-27966). `item`: its sheet and `Main.GetItemDrawFrame`.
pub fn shown_item(n: &NpcDraw, frame_counter: f64, item: (TextureId, (i32, i32)), frame: [f32; 4], out: &mut Vec<Sprite>) {
    let id = n.ai2 as i32;
    if n.ai0 != 23f32 || id <= 0 {
        return;
    }
    let mut frame = frame;
    // It comes out of the pocket and goes back there.
    let mut off = if (frame_counter as i32) < 6 || n.ai1 < 6f32 { [10f32, 6f32] } else { [16f32, 0f32] };
    if n.sprite_direction != 1 {
        off[0] *= -1f32;
    }
    match n.npc_type {
        369 => off = [off[0] * 0.5, off[1] + 4f32],
        453 => off[1] += 8f32,
        550 => {
            if id == 353 {
                let h = item.1 .1 / 3;
                frame = [0f32, h as f32, item.1 .0 as f32, h as f32];
            }
            off[1] += 6f32;
        }
        _ => {}
    }
    let at = [
        ((n.position[0] + n.width as f32 / 2f32 + off[0] - n.screen[0]) as i32) as f32,
        ((n.position[1] + n.height as f32 / 2f32 + off[1] - n.screen[1]) as i32) as f32,
    ];
    let origin = [if n.sprite_direction != 1 { frame[2] } else { 0f32 }, frame[3]];
    out.push(sprite(item.0, frame, at, get_alpha(n, n.light), 0f32, origin, n.scale, n.sprite_direction != 1));
}

/// `TownNPCProfiles`: the sheet of a townsperson with these looks; `None` for who has none of his own there.
pub fn town_sheet(npc_type: i32, alt_texture: i32, variant: i32) -> Option<String> {
    let pet = |name: &str, looks: [&str; 6]| looks.get(variant as usize).map(|l| format!("Images/TownNPCs/{name}_{l}"));
    // The name, and whether the party hat is painted on a sheet of its own: so also when shimmered.
    let (name, party, shimmered_party) = match npc_type {
        22 => ("Guide", false, false),
        20 => ("Dryad", false, false),
        19 => ("ArmsDealer", false, false),
        107 => ("GoblinTinkerer", false, false),
        160 => ("Truffle", false, false),
        208 => ("PartyGirl", false, false),
        228 => ("WitchDoctor", false, false),
        550 => ("Tavernkeep", false, false),
        37 => ("OldMan", false, false),
        369 => ("Angler", true, false),
        54 => ("Clothier", true, false),
        588 => ("Golfer", true, false),
        227 => ("Painter", true, false),
        178 => ("Steampunker", true, false),
        209 => ("Cyborg", true, true),
        38 => ("Demolitionist", true, true),
        207 => ("DyeTrader", true, true),
        124 => ("Mechanic", true, true),
        17 => ("Merchant", true, true),
        18 => ("Nurse", true, true),
        229 => ("Pirate", true, true),
        142 => ("Santa", true, true),
        353 => ("Stylist", true, true),
        441 => ("TaxCollector", true, true),
        108 => ("Wizard", true, true),
        663 => ("Princess", true, true),
        453 => ("SkeletonMerchant", true, true),
        368 => ("TravelingMerchant", true, true),
        670 => ("SlimeBlue", false, false),
        678 => ("SlimeGreen", true, true),
        679 => ("SlimeOld", true, true),
        680 => ("SlimePurple", true, true),
        681 => ("SlimeRainbow", true, true),
        682 => ("SlimeRed", true, true),
        683 => ("SlimeYellow", true, true),
        684 => ("SlimeCopper", true, true),
        637 => return pet("Cat", ["Siamese", "Black", "OrangeTabby", "RussianBlue", "Silver", "White"]),
        638 => return pet("Dog", ["Labrador", "PitBull", "Beagle", "Corgi", "Dalmation", "Husky"]),
        656 => return pet("Bunny", ["White", "Angora", "Dutch", "Flemish", "Lop", "Silver"]),
        633 => {
            let (folder, end) = match (variant == 1, alt_texture) {
                (false, 3) => ("", "_Credits"),
                (true, 2) => ("Shimmered/", "_Transformed"),
                (true, _) => ("Shimmered/", ""),
                (false, 2) => ("", "_Transformed"),
                (false, _) => ("", ""),
            };
            return Some(format!("Images/TownNPCs/{folder}BestiaryGirl_Default{end}"));
        }
        _ => return None,
    };
    let shimmered = variant == 1 && !(670..=684).contains(&npc_type);
    let folder = if shimmered { "Shimmered/" } else { "" };
    let end = if alt_texture == 1 && if shimmered { shimmered_party } else { party } { "_Party" } else { "" };
    Some(format!("Images/TownNPCs/{folder}{name}_Default{end}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_party_dresses_who_has_a_sheet_for_it() {
        assert_eq!(town_sheet(209, 1, 0).unwrap(), "Images/TownNPCs/Cyborg_Default_Party");
        assert_eq!(town_sheet(208, 1, 0).unwrap(), "Images/TownNPCs/PartyGirl_Default");
        assert_eq!(town_sheet(633, 3, 0).unwrap(), "Images/TownNPCs/BestiaryGirl_Default_Credits");
        assert_eq!(town_sheet(637, 0, 4).unwrap(), "Images/TownNPCs/Cat_Silver");
        assert_eq!(town_sheet(3, 0, 0), None);
        assert!((1..5).contains(&party_hat_color("Party Girl", 0, 3, true)));
        assert_eq!(party_hat_color("", 0, 0, true), 0);
    }
}
