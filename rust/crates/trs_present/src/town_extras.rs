//! What a townsperson wears and holds beyond the body: `Main.DrawNPCExtras` (Main.cs 27405-27967), the party hat and the item that is shown
//! (`ai[0] == 23`), the weapons and tools of an attack ([`held`], Main.cs 27687-27895).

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

/// `NPC.UsesPartyHat` of a townsperson while a party is up.
pub fn wears_hat(npc_type: i32, variant: i32) -> bool {
    !matches!(npc_type, 441 | 37 | 633) && !(npc_type == 20 && variant == 1)
}

/// `NPC.GetSwingStats` of an item of `size` pixels both ways: where its handle is, and its angle. `at`: how far the swing is, of `of`.
fn swing(n: &NpcDraw, of: i32, at: i32, size: i32) -> ([f32; 2], f32) {
    let (dir, middle) = (n.sprite_direction as f32, n.position[0] + n.width as f32 / 2f32);
    let far = |k: f32| (size as f32 * 0.5f32 - k) * dir;
    // The three sizes used are at most 32 pixels.
    let p = if f64::from(at) < f64::from(of) * 0.333 {
        [middle + far(10f32), n.position[1] + 24f32]
    } else if f64::from(at) < f64::from(of) * 0.666 {
        [middle + far(10f32), n.position[1] + 10f32]
    } else {
        [middle - far(6f32), n.position[1] + 10f32]
    };
    (p, (at as f32 / of as f32 - 0.5f32) * -dir * 3.5f32 - dir * 0.3f32)
}

/// Who swings a weapon at `ai[0] == 15`: the item, its size, how far out it is held, the time of an attack, and whether it is behind the body.
fn swinger(t: i32) -> Option<(i32, i32, f32, i32, bool)> {
    Some(match t {
        207 => (3349, 32, 0.15f32, 15, false),
        353 => (3352, 32, 0.15f32, 12, true),
        441 => (3351, 28, 0.1f32, 15, true),
        _ => return None,
    })
}

/// Who shoots at `ai[0] == 12`: the item, how far back it is held, its scale, and what it is moved by.
fn shooter(t: i32, hard_mode: bool, aim: f32, direction: i32) -> Option<(i32, i32, f32, [f32; 2])> {
    Some(match (t, hard_mode) {
        (19, true) => (98, 4, 1f32, [(-10 * direction) as f32, 4f32]),
        (19, false) => (95, 4, 1f32, [0f32; 2]),
        (22, _) => (39, 18, 1f32, [0f32, if aim > -0.1f32 { 4f32 } else { 0f32 }]),
        (178, _) => (434, 4, 1f32, [0f32; 2]),
        (227, _) => (3350, 16, 0.85f32, [0f32; 2]),
        (368, true) => (2223, 18, 1f32, [0f32, if aim > -0.1f32 { 4f32 } else { 0f32 }]),
        (368, false) => (2269, if aim < -0.1f32 { 28 } else { 4 }, 0.75f32, [0f32, if aim < -0.1f32 { -8f32 } else { 0f32 }]),
        _ => return None,
    })
}

/// `NPC.GetMagicAuraColor` of who casts at `ai[0] == 14`.
fn aura(t: i32, variant: i32) -> Option<Rgba> {
    Some(match (t, variant == 1) {
        (54, _) => [100, 4, 227, 127],
        (108, _) => [255, 80, 60, 127],
        (160, false) => [40, 80, 255, 127],
        (160, true) => [255, 80, 40, 127],
        (20, false) => [40, 255, 80, 127],
        (20, true) => [90, 20, 210, 127],
        (663, false) => {
            let c = crate::npc_draw::hsl_to_rgb(0.92f32, 1f32, 0.78f32);
            [c[0], c[1], c[2], 127]
        }
        (663, true) => [255, 0, 77, 127],
        _ => return None,
    })
}

/// The sheets [`held`] needs now.
pub fn held_sheets(t: i32, ai: [f32; 4], variant: i32, hard_mode: bool) -> Vec<String> {
    let mut all = Vec::new();
    if ai[0] == 12f32 {
        all.extend(shooter(t, hard_mode, ai[2], 1).map(|s| format!("Images/Item_{}", s.0)));
        all.extend(match t {
            22 => Some(if variant == 1 { "Images/Extra_264" } else { "Images/Extra_52" }.to_string()),
            368 => Some(if variant == 1 { "Images/Extra_265" } else { "Images/Extra_53" }.to_string()),
            _ => None,
        });
    }
    if matches!(ai[0], 14f32 | 24f32) && aura(t, variant).is_some() {
        all.push("Images/Extra_51".into());
    }
    if ai[0] == 15f32 {
        all.extend(swinger(t).map(|s| format!("Images/Item_{}", s.0)));
    }
    if t == 550 && ai[0] == 18f32 {
        all.push("Images/Item_353".into());
    }
    all
}

/// The weapon, the magic circle or the mug of somebody who attacks or serves; `before` the body or after it. `tex_size`: the body's sheet.
#[allow(clippy::too_many_arguments)]
pub fn held(n: &NpcDraw, tex_size: (i32, i32), direction: i32, variant: i32, hard_mode: bool, frame_counter: f64, before: bool, sheet: &dyn Fn(&str) -> Option<(TextureId, (i32, i32))>, out: &mut Vec<Sprite>) {
    let (left, t) = (n.sprite_direction != 1, n.npc_type);
    let on_screen = |p: [f32; 2]| [((p[0] - n.screen[0]) as i32) as f32, ((p[1] - n.screen[1]) as i32) as f32];
    let bottom = [n.position[0] + n.width as f32 / 2f32, n.position[1] + n.height as f32];
    if let (12f32, false, Some((item, back, scale, by))) = (n.ai0, before, shooter(t, hard_mode, n.ai2, direction)) {
        let hand = [bottom[0] + if left { -14f32 } else { 14f32 } + by[0], bottom[1] - 26f32 + by[1]];
        if let Some((tex, size)) = sheet(&format!("Images/Item_{item}")) {
            let (w, h) = (size.0 as f32, size.1 as f32);
            let x = crate::player_held_table::draw_player_item_pos(1f32, item, [w / 2f32, h / 2f32])[0] as i32 - back;
            let origin = [if n.sprite_direction == -1 { w + x as f32 } else { -x as f32 }, (size.1 / 2) as f32];
            let angle = n.ai2 * (std::f32::consts::PI / 2f32) * n.sprite_direction as f32;
            out.push(sprite(tex, [0f32, 0f32, w, h], on_screen(hand), n.light, angle, origin, n.scale * scale, left));
        }
        // The arm over the weapon.
        let row = n.frame[1] / n.frame[3].max(1);
        let arm = match (t, variant == 1) {
            (22, false) => "Images/Extra_52",
            (22, true) => "Images/Extra_264",
            (368, false) => "Images/Extra_53",
            (368, true) => "Images/Extra_265",
            _ => "",
        };
        if let Some((tex, size)) = sheet(arm).filter(|_| row >= 21) {
            let h = size.1 / 5;
            let half = crate::npc_draw::half_size(t, tex_size, n.frame, n.wet);
            let at = crate::npc_draw::bottom_place(n, tex_size, half);
            out.push(sprite(tex, [0f32, (h * (row - 21)) as f32, size.0 as f32, h as f32], at, get_alpha(n, n.light), n.rotation, half, n.scale, !left));
        }
    }
    if let (true, false, Some(color)) = (n.ai0 == 14f32 || n.ai0 == 24f32 && frame_counter < 240.0, before, aura(t, variant)) {
        if let Some((tex, size)) = sheet("Images/Extra_51") {
            let h = size.1 / 4;
            let src = [0f32, (h * (frame_counter as i32 % 48 / 12)) as f32, size.0 as f32, h as f32];
            out.push(sprite(tex, src, on_screen([bottom[0], bottom[1] + n.gfx_offset_y + 4f32]), color, 0f32, [size.0 as f32 * 0.5f32, h as f32], n.scale, left));
        }
    }
    let swung = match swinger(t) {
        Some((item, size, out, time, behind)) if n.ai0 == 15f32 && behind == before => {
            let down = if n.ai1 > time as f32 * 0.66f32 { 12f32 } else { 0f32 };
            Some((item, swing(n, time * 2, n.ai1 as i32, size), out, down))
        }
        // The tavernkeep's mug.
        _ if t == 550 && n.ai0 == 18f32 && !before => Some((353, swing(n, 40, 12, 32), 0.15f32, 0f32)),
        _ => None,
    };
    let Some((item, (p, angle), far, down)) = swung else { return };
    let Some((tex, size)) = sheet(&format!("Images/Item_{item}")) else { return };
    let h = if item == 353 { size.1 / 3 } else { size.1 };
    let src = [0f32, if item == 353 { h as f32 } else { 0f32 }, size.0 as f32, h as f32];
    let middle = [bottom[0], n.position[1] + n.height as f32 / 2f32];
    let at = [p[0] + (p[0] - middle[0]) * far, p[1] + (p[1] - middle[1]) * far + down];
    out.push(sprite(tex, src, on_screen(at), get_alpha(n, n.light), angle, [if left { src[2] } else { 0f32 }, src[3]], n.scale, left));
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
