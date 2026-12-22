//! Plan 72 10b-8 part 2 (unit 58, entry 929): `Player.PlayerFrame()` ported, pristine Player.cs 36104-36997.
//!
//! The whole method's state logic is native: the swim counter, the effective head, body and legs, the capes, the werewolf and
//! merman outfits, the face, the social flags, the mount leg frames, the leg and body frame rectangles (the record carries the
//! four frame rectangles since this part: `body_frame_*`, `leg_frame_*`) and the item, pulley, grapple and swim poses.
//!
//! What stays managed (each is a SERVICE of this unit, a method of another system or a client-only effect; the method's own
//! statements around them are native, in pristine order):
//! * `UpdateVisibleAccessories()` (PF_SVC_VISIBLE_ACCESSORIES), `SetMatch` three times (PF_SVC_SET_MATCH: static armor-set table),
//!   `SetArmorEffectVisuals` (PF_SVC_ARMOR_EFFECTS);
//! * the hermes step sound defaults, `ApplyArmorSoundAndDustChanges()` and the legs-140 hermes sound (PF_SVC_SOUND_DUST; the
//!   method reads head, body and legs only);
//! * the set-bonus dust and the 267/236 set's dust (PF_PRESENT_SET_DUST, a presentation; `ArmorSetDye()` draws, so it plays
//!   where pristine runs it, before the mount block);
//! * `ShouldDrawFootball()` and `SetCompositeArmBack` (PF_SVC_FOOTBALL);
//! * the mount block `mount.TryBeginningFlight/UpdateFrame/TryLanding` with the type-0 flying dust (PF_SVC_MOUNT_FRAME; it
//!   answers `mount.BodyFrame`);
//! * `ChangeDir` (PF_SVC_CHANGE_DIR: it collides with tiles) and `rabbitOrderFrame.Update()` (PF_SVC_RABBIT_FRAME).
//! `Item.GetDrawHitbox(HeldItem.type, this)` (36517) only loads the item texture on a client and returns a rectangle nobody
//! reads: not ported (the Rust client loads textures its own way). `Main.OffsetsPlayerHeadgear` (20 rows) is here as its Y column.
//!
//! No `Main.rand` draw is native: every draw of the method sits inside a service or presentation.
//!
//! Phases: see the `P_*` constants. Locals: `extra[0]` = `flag3` (the werewolf or merman outfit), `extra[1]` = `mount.BodyFrame`,
//! `extra[2]` = `flag7` (the mount overrides the leg frames), `extra[3]` = `flag5` (the held item is visibly held), `extra[4]` =
//! `flag6` (the use style is not 10, 14 or 15).

use super::u11_liquid::should_float_in_water;
use super::u15_styles::can_visually_hold_style;
use super::u58_wing_frame::always_animated;
use super::*;

pub const PF_SVC_VISIBLE_ACCESSORIES: i32 = player_unit_id(PLAYER_UNIT_FRAME, 100);
/// i1 = `ArmorSlotRequested`, i2 head, i3 body, i4 legs. Answer: `int_value` = the match (-1 none), `ints[0]` = the `ref bool`.
pub const PF_SVC_SET_MATCH: i32 = player_unit_id(PLAYER_UNIT_FRAME, 101);
pub const PF_SVC_ARMOR_EFFECTS: i32 = player_unit_id(PLAYER_UNIT_FRAME, 102);
pub const PF_SVC_SOUND_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 103);
/// Answer: `int_value` = `mount.BodyFrame`.
pub const PF_SVC_MOUNT_FRAME: i32 = player_unit_id(PLAYER_UNIT_FRAME, 104);
pub const PF_SVC_FOOTBALL: i32 = player_unit_id(PLAYER_UNIT_FRAME, 105);
/// i1 = the new direction.
pub const PF_SVC_CHANGE_DIR: i32 = player_unit_id(PLAYER_UNIT_FRAME, 106);
pub const PF_SVC_RABBIT_FRAME: i32 = player_unit_id(PLAYER_UNIT_FRAME, 107);
/// Presentation: pristine 36345-36485 (the 267/236 set dust and every set-bonus dust of the `!isDisplayDollOrInanimate` block).
pub const PF_PRESENT_SET_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 20);

const P_ACC: u16 = 1;
const P_MATCH1: u16 = 2;
const P_MATCH2: u16 = 3;
const P_MATCH3: u16 = 4;
const P_EFFECTS: u16 = 5;
const P_SOUND: u16 = 6;
const P_SET_DUST: u16 = 7;
const P_FOOTBALL: u16 = 8;
const P_MOUNT: u16 = 9;
const P_DIR: u16 = 10;
const P_RABBIT: u16 = 11;

pub fn admits(entry: i32) -> bool {
    entry == PLAYER_ENTRY_PLAYER_FRAME
}

/// `Male`: `PlayerVariantID.Sets.Male[skinVariant]` (variants 0, 1, 2, 3, 8, 10).
pub fn is_male(skin_variant: i32) -> bool {
    matches!(skin_variant, 0 | 1 | 2 | 3 | 8 | 10)
}

/// `ArmorIDs.Body.Sets.IncludedCapeBack` / `IncludedCapeBackFemale` (default -1).
pub fn included_cape_back(body: i32, male: bool) -> i32 {
    match body {
        207 => 13,
        206 => 12,
        205 => 11,
        185 => 17,
        96 => 18,
        94 => 19,
        80 => 21,
        217 => {
            if male {
                22
            } else {
                23
            }
        }
        24 => 29,
        238 => 32,
        _ => -1,
    }
}

/// `ArmorIDs.Body.Sets.IncludedCapeFront` (default -1).
pub fn included_cape_front(body: i32) -> i32 {
    match body {
        184 => 6,
        248 => 13,
        _ => -1,
    }
}

/// `ArmorIDs.Body.Sets.IncludeCapeFrontAndBack`: `(frontCape, backCape)`; `(-1, -1)` is `Invalid`.
pub fn included_cape_front_and_back(body: i32) -> (i32, i32) {
    match body {
        85 => (7, 20),
        235 => (9, 30),
        236 => (10, 31),
        _ => (-1, -1),
    }
}

pub(super) fn back_in_backpack_layer(b: i32) -> bool {
    matches!(b, 7 | 8 | 9 | 10 | 15 | 16 | 32 | 33)
}

pub(super) fn back_in_tail_layer(b: i32) -> bool {
    matches!(b, 18 | 19 | 21 | 25 | 26 | 27 | 28)
}

fn face_overrides_helmet(f: i32) -> bool {
    matches!(f, 2 | 3 | 4 | 19)
}

/// `ArmorIDs.Face.Sets.AltFaceHead` (default -1).
fn alt_face_head(f: i32) -> i32 {
    match f {
        12 => 17,
        10 => 15,
        13 => 18,
        11 => 16,
        _ => -1,
    }
}

/// `ArmorIDs.Head.Sets.UseAltFaceHeadDraw` (pristine ArmorIDs.cs 28).
const USE_ALT_FACE_HEAD_DRAW: &[i32] = &[3, 4, 6, 7, 9, 17, 22, 27, 28, 31, 32, 37, 38, 39, 40, 42, 43, 45, 46, 47, 48, 49, 50, 57, 58, 61, 66, 69, 70, 72, 74, 75, 76, 77, 78, 82, 83, 86, 89, 93, 98, 101, 103, 104, 105, 107, 108, 109, 110, 111, 115, 118, 120, 122, 123, 124, 127, 128, 129, 131, 132, 134, 135, 136, 137, 142, 146, 147, 148, 149, 150, 151, 152, 153, 154, 155, 156, 157, 162, 164, 165, 168, 169, 170, 171, 172, 173, 174, 175, 176, 177, 178, 179, 185, 186, 187, 188, 189, 192, 193, 194, 200, 201, 202, 204, 207, 208, 209, 210, 211, 213, 214, 230, 236, 237, 239, 240, 241, 251, 254, 255, 258, 260, 266, 268, 269, 270, 271, 261, 8, 12, 30, 35, 36, 73, 79, 80, 84, 85, 87, 88, 90, 91, 102, 112, 141, 160, 180, 196, 205, 257, 256, 291, 292, 283, 287];

fn use_alt_face_head_draw(head: i32) -> bool {
    USE_ALT_FACE_HEAD_DRAW.contains(&head)
}

/// `Main.OffsetsPlayerHeadgear[k].Y` (20 rows).
fn headgear_offset_y(k: i32) -> Option<f32> {
    match k {
        0..=6 | 10..=13 | 17..=19 => Some(2.0),
        7..=9 | 14..=16 => Some(0.0),
        _ => None,
    }
}

fn svc(id: i32) -> PlayerCommand {
    service(id)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start(state),
        (P_ACC, Some(_)) => match_call(state, 1, P_MATCH1),
        (P_MATCH1, Some(h)) => {
            state.record.wears_robe = (h.ints[0] != 0) as u8;
            if h.int_value != -1 {
                state.record.legs = h.int_value;
            }
            match_call(state, 2, P_MATCH2)
        }
        (P_MATCH2, Some(h)) => {
            if h.int_value != -1 {
                state.record.legs = h.int_value;
            }
            match_call(state, 0, P_MATCH3)
        }
        (P_MATCH3, Some(h)) => {
            if h.int_value != -1 {
                state.record.head = h.int_value;
            }
            armor_logic(state)
        }
        (P_EFFECTS, Some(_)) => sound_dust(state),
        (P_SOUND, Some(_)) => after_sound(state, ctx),
        (P_SET_DUST, Some(_)) => football(state),
        (P_FOOTBALL, Some(_)) => mount_part(state, ctx),
        (P_MOUNT, Some(h)) => {
            state.extra[1] = h.int_value;
            frames(state, ctx)
        }
        (P_DIR, Some(_)) => {
            state.record.leg_frame_counter = 0.0;
            state.record.leg_frame_y = 0;
            tail(state)
        }
        (P_RABBIT, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// 36104-36120: the swim counter, the effective head, body and legs, then `UpdateVisibleAccessories` when alive.
fn start(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let slots = { state.facts.armor_slot };
    let r = &mut state.record;
    if r.swim_time > 0 {
        r.swim_time -= 1;
        if r.wet == 0 {
            r.swim_time = 0;
        }
    }
    r.head = if slots[3] >= 0 { slots[3] } else { slots[0] };
    r.body = if slots[4] >= 0 { slots[4] } else { slots[1] };
    r.legs = if slots[5] >= 0 { slots[5] } else { slots[2] };
    let dead = r.dead != 0;
    if !dead {
        return yield_at(state, P_ACC, svc(PF_SVC_VISIBLE_ACCESSORIES));
    }
    match_call(state, 1, P_MATCH1)
}

fn match_call(state: &mut PlayerState, slot: i32, next: u16) -> Result<PlayerCommand, i32> {
    let r = &state.record;
    let mut c = svc(PF_SVC_SET_MATCH);
    c.ints[1] = slot;
    c.ints[2] = r.head;
    c.ints[3] = r.body;
    c.ints[4] = r.legs;
    yield_at(state, next, c)
}

/// 36166-36291: the capes, the outfits and the effect flags; ends at `SetArmorEffectVisuals`.
fn armor_logic(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let sitting = state.facts.helper(PLAYER_HELPER_SITTING);
    let mount_slime = state.facts.mount_active() && state.facts.mount(PLAYER_MOUNT_SLIME);
    let animated = always_animated(&state.record, &state.facts);
    let r = &mut state.record;
    let body = r.body;
    if body == 93 {
        r.shield = 0;
        r.handoff = 0;
    }
    if body > 0 && body == 83 {
        r.handon = 0;
        r.handoff = 0;
    }
    if body > 0 && r.waist > 0 && (body == 83 || body == 82) && matches!(r.waist, 5 | 10 | 12 | 17) {
        r.waist = 0;
    }
    let mut flag = false;
    let mut flag2 = false;
    if r.dead == 0 && body >= 0 {
        let male = is_male(r.skin_variant);
        let b = included_cape_back(body, male);
        if b != -1 {
            if back_in_backpack_layer(b) {
                r.backpack = b as i8;
                r.c_backpack = r.c_body;
            } else if back_in_tail_layer(b) {
                r.tail = b as i8;
                r.c_tail = r.c_body;
            } else if r.back == -1 {
                r.back = b as i8;
                r.c_back = r.c_body;
            }
        }
        let b2 = included_cape_front(body);
        if b2 != -1 && r.front == -1 {
            flag = true;
            r.front = b2 as i8;
            r.c_front = r.c_body;
        }
        let (front_cape, back_cape) = included_cape_front_and_back(body);
        if !(front_cape == -1 && back_cape == -1) && r.back == -1 && r.front == -1 {
            flag = true;
            r.front = front_cape as i8;
            r.c_front = r.c_body;
            if back_in_backpack_layer(back_cape) {
                r.backpack = back_cape as i8;
                r.c_backpack = r.c_body;
            } else if back_in_tail_layer(back_cape) {
                r.tail = back_cape as i8;
                r.c_tail = r.c_body;
            } else if !sitting {
                flag2 = true;
                r.back = back_cape as i8;
                r.c_back = r.c_body;
            }
        }
    }
    if r.back == 38 && r.wings == 48 && animated {
        r.back = -1;
    }
    if r.legs == 67 || r.legs == 140 {
        r.shoe = 0;
    }
    let mut flag3 = false;
    if (r.were_wolf != 0 || r.force_werewolf != 0) && r.hide_wolf == 0 {
        r.head = 38;
        r.body = 21;
        r.legs = 20;
        if flag {
            r.front = -1;
        }
        if flag2 {
            r.back = -1;
        }
        flag3 = true;
    }
    let flag4 = r.wet != 0 && r.lava_wet == 0 && !mount_slime;
    if r.merman != 0 || r.force_merman != 0 {
        if r.hide_merman == 0 {
            r.head = 39;
            r.body = 22;
            r.legs = 21;
            if flag {
                r.front = -1;
            }
            if flag2 {
                r.back = -1;
            }
            flag3 = true;
        }
        if flag4 {
            r.wings = 0;
        }
    }
    r.social_shadow_rocket_boots = 0;
    r.social_ignore_light = 0;
    r.social_ghost = 0;
    r.armor_effect_draw_shadow = 0;
    r.armor_effect_draw_shadow_subtle = 0;
    r.armor_effect_draw_outlines = 0;
    r.armor_effect_draw_shadow_lokis = 0;
    r.armor_effect_draw_shadow_basilisk = 0;
    r.armor_effect_draw_outlines_forbidden = 0;
    r.armor_effect_draw_shadow_eoc_shield = 0;
    state.extra[0] = flag3 as i32;
    if state.record.is_display_doll_or_inanimate == 0 {
        return yield_at(state, P_EFFECTS, svc(PF_SVC_ARMOR_EFFECTS));
    }
    sound_dust(state)
}

/// 36296-36316: the turtle and spider armour flags, then the hermes sound defaults, `ApplyArmorSoundAndDustChanges` and the
/// legs-140 sound (one service: the three steps read head, body and legs only).
fn sound_dust(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    if r.head == 99 && r.body == 65 && r.legs == 54 {
        r.turtle_armor = 1;
    }
    if r.head == 162 && r.body == 170 && r.legs == 105 {
        r.spider_armor = 1;
    }
    yield_at(state, P_SOUND, svc(PF_SVC_SOUND_DUST))
}

/// 36317-36360: the face, the paused-or-frozen return, the social flags and the set dust.
fn after_sound(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let flag3 = state.extra[0] != 0;
    let paused = ctx.input.world_flags & PLAYER_WORLD_GAME_PAUSED != 0 && ctx.input.world_flags & PLAYER_WORLD_GAME_MENU == 0;
    let r = &mut state.record;
    if flag3 {
        r.face = -1;
        r.face_flower = -1;
        r.face_mask = -1;
        r.face_head = -1;
    }
    if r.head > 0 && r.face > 0 && (r.head != 287 || r.face != 23) {
        if face_overrides_helmet(r.face as i32) {
            r.head = -1;
            r.face_head = -1;
        } else if r.face != 5 {
            r.face = -1;
        }
    }
    if r.head > 0 && r.face_head > 0 && use_alt_face_head_draw(r.head) {
        let b3 = alt_face_head(r.face_head as i32);
        if b3 > 0 {
            r.face_head = b3 as i8;
        }
    }
    let ced = r.frozen != 0 || r.webbed != 0 || r.stoned != 0;
    if ced || paused {
        return finish(state, done());
    }
    if r.is_display_doll_or_inanimate == 0 {
        let (h, b, l) = (r.head, r.body, r.legs);
        if h == 5 && b == 5 && l == 5 {
            r.social_shadow_rocket_boots = 1;
        }
        if h == 76 && b == 49 && l == 45 {
            r.social_shadow_rocket_boots = 1;
        }
        if h == 74 && b == 48 && l == 44 {
            r.social_shadow_rocket_boots = 1;
        }
    }
    yield_at(state, P_SET_DUST, presentation(PF_PRESENT_SET_DUST))
}

fn football(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    // `drawingFootball = false` and the football pose are the service's (it reads `compositeBackArm`).
    yield_at(state, P_FOOTBALL, svc(PF_SVC_FOOTBALL))
}

/// 36516-36596: the held-item flags and the mount's leg frames, then the mount block as one service.
fn mount_part(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let f = state.facts;
    let flag5 = can_visually_hold_style(&state.record, &f, f.held_hold_style);
    let flag6 = f.held_use_style != 10 && f.held_use_style != 14 && f.held_use_style != 15;
    state.extra[3] = flag5 as i32;
    state.extra[4] = flag6 as i32;
    state.extra[2] = 0;
    if f.mount_active() {
        let r = &mut state.record;
        if crate::content_sets::mount::DOES_NOT_OVERRIDE_LEG_FRAMES.get(f.mount_type) == 0 {
            state.extra[2] = 1;
            r.leg_frame_counter = 0.0;
            r.leg_frame_y = r.leg_frame_h * 6;
            if f.mount_type == 23 || f.mount_type == 45 || f.mount_type == 48 {
                r.leg_frame_y = 0;
            }
        }
        return yield_at(state, P_MOUNT, svc(PF_SVC_MOUNT_FRAME));
    }
    state.extra[1] = 0;
    frames(state, ctx)
}

/// 36597-36996: the leg frames, the carpet and sandstorm poses and the body frame chain.
fn frames(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let f = state.facts;
    let flag5 = state.extra[3] != 0;
    let flag6 = state.extra[4] != 0;
    let flag7 = state.extra[2] != 0;
    let mount_body_frame = state.extra[1];
    let animated = always_animated(&state.record, &f);
    let float_in_water = should_float_in_water(&state.record, &f);
    let held_type = f.held_type;
    let use_style = f.held_use_style;
    let hold_style = f.held_hold_style;
    let no_wet = f.held_flags & PLAYER_HELD_NO_WET != 0;
    let mount_type = if f.mount_active() { f.mount_type } else { -1 };
    let r = &mut state.record;
    let lh = r.leg_frame_h;
    let bh = r.body_frame_h;
    if !flag7 && r.legs != 140 {
        if r.swim_time > 0 {
            r.leg_frame_counter += 2.0;
            while r.leg_frame_counter > 8.0 {
                r.leg_frame_counter -= 8.0;
                r.leg_frame_y += lh;
            }
            if r.leg_frame_y < lh * 7 {
                r.leg_frame_y = lh * 19;
            } else if r.leg_frame_y > lh * 19 {
                r.leg_frame_y = lh * 7;
            }
        } else if r.velocity_y != 0.0 || r.grappling_at(0) > -1 {
            r.leg_frame_counter = 0.0;
            r.leg_frame_y = lh * 5;
            if (r.wings == 22 || r.wings == 28 || r.wings == 45) && animated {
                r.leg_frame_y = 0;
            }
        } else if r.velocity_x != 0.0 {
            let roller = mount_type >= 0 && crate::content_sets::mount::IS_ROLLER_SKATES.get(mount_type) != 0;
            if (r.slippy != 0 || r.slippy2 != 0 || r.wind_pushed != 0 || roller) && r.control_left == 0 && r.control_right == 0 {
                r.leg_frame_counter = 0.0;
                r.leg_frame_y = 0;
            } else {
                let mut num19 = (r.velocity_x.abs() as f64) * 1.3;
                if roller && r.velocity_x.abs() >= r.max_run_speed {
                    num19 = 2.0;
                }
                r.leg_frame_counter += num19;
                while r.leg_frame_counter > 8.0 {
                    r.leg_frame_counter -= 8.0;
                    r.leg_frame_y += lh;
                }
                if r.leg_frame_y < lh * 7 {
                    r.leg_frame_y = lh * 19;
                } else if r.leg_frame_y > lh * 19 {
                    r.leg_frame_y = lh * 7;
                }
            }
        } else {
            r.leg_frame_counter = 0.0;
            r.leg_frame_y = 0;
        }
    }
    if r.carpet_frame >= 0 {
        r.leg_frame_counter = 0.0;
        r.leg_frame_y = 0;
    }
    if r.sand_storm != 0 {
        if r.grappling_at(0) >= 0 {
            r.sand_storm = 0;
        }
        if r.misc_counter % 4 == 0 && r.item_animation == 0 {
            let mut c = svc(PF_SVC_CHANGE_DIR);
            c.ints[1] = r.direction * -1;
            return yield_at(state, P_DIR, c);
        }
        r.leg_frame_counter = 0.0;
        r.leg_frame_y = 0;
        return tail(state);
    }
    let anim = r.item_animation as f64;
    let anim_max = r.item_animation_max as f64;
    if r.item_animation > 0 && flag6 {
        if use_style == 1 || held_type == 0 {
            r.body_frame_y = if anim < anim_max * 0.333 {
                bh * 3
            } else if anim < anim_max * 0.666 {
                bh * 2
            } else {
                bh
            };
        } else if use_style == 7 {
            r.body_frame_y = if anim > anim_max * 0.5 { bh * 3 } else { bh * 2 };
        } else if use_style == 2 {
            r.body_frame_y = bh * 3;
        } else if use_style == 11 {
            r.body_frame_y = if anim > anim_max * 0.5 {
                bh * 4
            } else if anim > anim_max * 0.15 {
                bh * 3
            } else {
                bh * 2
            };
        } else if use_style == 9 {
            r.body_frame_y = 0;
        } else if use_style == 6 {
            let mut num20 = 1.0f32 - r.item_animation as f32 / r.item_animation_max as f32;
            num20 *= 6.0;
            if num20 > 1.0 {
                num20 = 1.0;
            }
            r.body_frame_y = if num20 >= 0.5 { bh * 3 } else { bh * 2 };
        } else if use_style == 3 {
            r.body_frame_y = bh * 3;
        } else if use_style == 4 {
            r.body_frame_y = bh * 2;
        } else if use_style == 8 {
            r.body_frame_y = 0;
        } else if use_style == 12 {
            r.body_frame_y = bh * 3;
        } else if use_style == 13 {
            r.body_frame_y = if anim < anim_max * 0.333 {
                bh * 3
            } else if anim < anim_max * 0.666 {
                bh * 2
            } else {
                bh
            };
        } else if use_style == 5 {
            if held_type == 281 || held_type == 986 {
                r.body_frame_y = bh * 2;
            } else {
                let num21 = r.item_rotation * r.direction as f32;
                r.body_frame_y = bh * 3;
                if (num21 as f64) < -0.75 {
                    r.body_frame_y = bh * 2;
                    if r.grav_dir == -1.0 {
                        r.body_frame_y = bh * 4;
                    }
                }
                if (num21 as f64) > 0.6 {
                    r.body_frame_y = bh * 4;
                    if r.grav_dir == -1.0 {
                        r.body_frame_y = bh * 2;
                    }
                }
            }
        }
    } else if r.pulley != 0 {
        r.body_frame_y = if r.pulley_dir == 2 { bh } else { bh * 2 };
    } else if flag5 && hold_style == 1 && (r.wet == 0 || !no_wet) && (r.happy_fun_torch_time == 0 || f.held_create_tile != 4) {
        r.body_frame_y = bh * 3;
    } else if flag5 && hold_style == 2 && (r.wet == 0 || !no_wet) {
        r.body_frame_y = bh * 2;
    } else if flag5 && hold_style == 3 {
        r.body_frame_y = bh * 3;
    } else if flag5 && hold_style == 5 {
        r.body_frame_y = bh * 3;
    } else if flag5 && hold_style == 7 {
        r.body_frame_y = bh * 11;
    } else if flag5 && hold_style == 4 && r.velocity_y == 0.0 && r.grav_dir == 1.0 {
        r.body_frame_y = 0;
    } else if r.shield_raised != 0 {
        r.body_frame_y = bh * 10;
    } else if f.mount_active() && crate::content_sets::mount::DOES_NOT_OVERRIDE_BODY_FRAMES.get(mount_type) == 0 {
        r.body_frame_counter = 0.0;
        r.body_frame_y = bh * mount_body_frame;
    } else if r.grappling_at(0) >= 0 {
        r.sand_storm = 0;
        super::u7_jump::cancel_all_jump_visual_effects(r, true);
        let (px, py) = (r.position_x + r.width as f32 * 0.5, r.position_y + r.height as f32 * 0.5);
        let mut num22 = 0f32;
        let mut num23 = 0f32;
        for m in 0..r.grap_count.max(0) {
            let proj = ctx.projectile(r.grappling_at(m)).ok_or(PLAYER_ERR_BAD_STATE)?;
            num22 += proj.position_x + (proj.width / 2) as f32;
            num23 += proj.position_y + (proj.height / 2) as f32;
        }
        num22 /= r.grap_count as f32;
        num23 /= r.grap_count as f32;
        num22 -= px;
        num23 -= py;
        if num23 < 0.0 && num23.abs() > num22.abs() {
            r.body_frame_y = bh * 2;
            if r.grav_dir == -1.0 {
                r.body_frame_y = bh * 4;
            }
        } else if num23 > 0.0 && num23.abs() > num22.abs() {
            r.body_frame_y = bh * 4;
            if r.grav_dir == -1.0 {
                r.body_frame_y = bh * 2;
            }
        } else {
            r.body_frame_y = bh * 3;
        }
    } else if r.wet != 0 && float_in_water {
        r.body_frame_y = bh * 10;
    } else if r.swim_time > 0 {
        r.body_frame_y = if r.swim_time > 20 {
            0
        } else if r.swim_time > 10 {
            bh * 5
        } else {
            0
        };
    } else if r.velocity_y != 0.0 {
        if r.sliding != 0 {
            r.body_frame_y = bh * 3;
        } else if r.sand_storm != 0 || r.carpet_frame >= 0 {
            r.body_frame_y = bh * 6;
        } else if r.eoc_dash > 0 {
            r.body_frame_y = bh * 6;
        } else if r.wings > 0 {
            if r.wings == 22 || r.wings == 28 || r.wings == 45 {
                r.body_frame_y = 0;
            } else if r.velocity_y > 0.0 {
                r.body_frame_y = if r.control_jump != 0 { bh * 6 } else { bh * 5 };
            } else {
                r.body_frame_y = bh * 6;
            }
        } else {
            r.body_frame_y = bh * 5;
        }
        r.body_frame_counter = 0.0;
    } else if r.velocity_x != 0.0 {
        if r.legs == 140 {
            r.body_frame_counter += (r.velocity_x.abs() * 0.5f32) as f64;
            while r.body_frame_counter > 8.0 {
                r.body_frame_counter -= 8.0;
                r.body_frame_y += bh;
            }
            if r.body_frame_y < bh * 7 {
                r.body_frame_y = bh * 19;
            } else if r.body_frame_y > bh * 19 {
                r.body_frame_y = bh * 7;
            }
        } else {
            r.body_frame_counter += (r.velocity_x.abs() as f64) * 1.5;
            r.body_frame_y = r.leg_frame_y;
        }
    } else {
        r.body_frame_counter = 0.0;
        r.body_frame_y = 0;
    }
    tail(state)
}

/// 36965-36996: the legs-140 frames, the sitting legs and the rabbit order frame.
fn tail(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let sit_or_sleep = state.facts.helper(PLAYER_HELPER_SITTING) || state.facts.helper(PLAYER_HELPER_SLEEPING);
    let r = &mut state.record;
    let (lh, bh) = (r.leg_frame_h, r.body_frame_h);
    if r.legs == 140 {
        r.leg_frame_counter = 0.0;
        r.leg_frame_y = lh * (r.velocity_y != 0.0) as i32;
        let k = r.body_frame_y / bh;
        if headgear_offset_y(k).ok_or(PLAYER_ERR_BAD_STATE)? == 0.0 {
            r.leg_frame_y = lh * 7;
        }
        if r.wings == 22 || r.wings == 28 {
            r.leg_frame_y = 0;
        }
    }
    if r.legs == 217 && sit_or_sleep {
        r.leg_frame_counter = 0.0;
        r.leg_frame_y = lh * 5;
    }
    if r.head == 259 && r.skip_animating_values_in_player_frame == 0 {
        return yield_at(state, P_RABBIT, svc(PF_SVC_RABBIT_FRAME));
    }
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec() -> PlayerRecord {
        PlayerRecord { grav_dir: 1.0, leg_frame_h: 56, body_frame_h: 56, grappling: [-1; 20], carpet_frame: -1, back: -1, front: -1, face: -1, face_head: -1, ..PlayerRecord::default() }
    }

    /// Runs the entry to DONE, answering every service with `-1` (no set match) and recording the command ids.
    fn drive(record: PlayerRecord, facts: PlayerFacts, input: PlayerWorldInput) -> (Vec<i32>, PlayerRecord, PlayerState) {
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, entry: PLAYER_ENTRY_PLAYER_FRAME, record, facts, ..PlayerState::default() };
        state.args = PlayerCommand { kind: PLAYER_ENTRY_PLAYER_FRAME as u16, ..PlayerCommand::default() };
        let mut rng = UnifiedRandom::new(1);
        let mut ids = Vec::new();
        let mut host: Option<PlayerHostResult> = None;
        for _ in 0..40 {
            let c = advance(&mut state, host.as_ref(), &ctx, &mut rng).expect("step");
            if c.kind == PLAYER_CMD_DONE {
                return (ids, state.record, state);
            }
            ids.push(c.ints[0]);
            let mut h = PlayerHostResult::default();
            h.int_value = -1;
            host = Some(h);
        }
        panic!("no DONE");
    }

    #[test]
    fn a_standing_player_takes_the_vanity_head_and_the_idle_frames() {
        let facts = PlayerFacts { armor_slot: [3, 4, 5, -1, 7, -1], ..PlayerFacts::default() };
        let r = PlayerRecord { swim_time: 2, leg_frame_y: 112, body_frame_y: 112, ..rec() };
        let (ids, r, _) = drive(r, facts, PlayerWorldInput::default());
        // Alive: accessories, three set matches, sound and dust, set dust, football, then the chain.
        assert_eq!(ids, vec![PF_SVC_VISIBLE_ACCESSORIES, PF_SVC_SET_MATCH, PF_SVC_SET_MATCH, PF_SVC_SET_MATCH, PF_SVC_ARMOR_EFFECTS, PF_SVC_SOUND_DUST, PF_PRESENT_SET_DUST, PF_SVC_FOOTBALL]);
        assert_eq!(({ r.head }, { r.body }, { r.legs }), (3, 7, 5));
        // Dry: swimTime counts down to 0 at once; idle on the ground.
        assert_eq!(({ r.swim_time }, { r.leg_frame_y }, { r.body_frame_y }), (0, 0, 0));
    }

    #[test]
    fn walking_cycles_the_leg_frames_and_the_body_follows() {
        let r = PlayerRecord { velocity_x: 3.0, leg_frame_y: 56 * 7, ..rec() };
        let (_, r, _) = drive(r, PlayerFacts::default(), PlayerWorldInput::default());
        // 3 * 1.3 = 3.9 per tick: counter 3.9, frame unchanged until it passes 8.
        assert_eq!(({ r.leg_frame_y }, { r.body_frame_y }), (56 * 7, 56 * 7));
        assert!(({ r.leg_frame_counter } - 3.9).abs() < 1e-9);
        let r = PlayerRecord { velocity_x: 3.0, leg_frame_y: 56 * 19, leg_frame_counter: 7.0, ..rec() };
        let (_, r, _) = drive(r, PlayerFacts::default(), PlayerWorldInput::default());
        // 7 + 3.9 > 8: one step past frame 19 wraps to 7.
        assert_eq!({ r.leg_frame_y }, 56 * 7);
    }

    #[test]
    fn jumping_with_wings_uses_the_wing_poses() {
        let r = PlayerRecord { velocity_y: -2.0, wings: 3, ..rec() };
        let (_, r, _) = drive(r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!(({ r.leg_frame_y }, { r.body_frame_y }), (56 * 5, 56 * 6));
        let r = PlayerRecord { velocity_y: 2.0, wings: 3, control_jump: 1, ..rec() };
        let (_, r, _) = drive(r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!({ r.body_frame_y }, 56 * 6);
    }

    #[test]
    fn swinging_a_sword_steps_the_body_frames_by_the_animation() {
        let facts = PlayerFacts { held_use_style: 1, held_type: 4, ..PlayerFacts::default() };
        let mut r = PlayerRecord { item_animation: 20, item_animation_max: 20, ..rec() };
        assert_eq!({ drive(r, facts, PlayerWorldInput::default()).1.body_frame_y }, 56);
        r.item_animation = 10;
        assert_eq!({ drive(r, facts, PlayerWorldInput::default()).1.body_frame_y }, 56 * 2);
        r.item_animation = 5;
        assert_eq!({ drive(r, facts, PlayerWorldInput::default()).1.body_frame_y }, 56 * 3);
    }

    #[test]
    fn capes_werewolf_and_the_paused_return() {
        // A cape body sets the back slot with the body dye; a werewolf outfit hides it again.
        let facts = PlayerFacts { armor_slot: [0, 207, 0, -1, -1, -1], ..PlayerFacts::default() };
        let r = PlayerRecord { c_body: 9, ..rec() };
        let (_, r, _) = drive(r, facts, PlayerWorldInput::default());
        assert_eq!(({ r.back }, { r.c_back }), (13, 9));
        let r = PlayerRecord { c_body: 9, were_wolf: 1, ..rec() };
        let (_, r, _) = drive(r, facts, PlayerWorldInput::default());
        assert_eq!(({ r.head }, { r.body }, { r.legs }, { r.back }), (38, 21, 20, 13));
        // Frozen: returns right after the face logic, before the set dust.
        let r = PlayerRecord { frozen: 1, ..rec() };
        let (ids, _, _) = drive(r, PlayerFacts::default(), PlayerWorldInput::default());
        assert!(!ids.contains(&PF_PRESENT_SET_DUST) && !ids.contains(&PF_SVC_FOOTBALL));
        let paused = PlayerWorldInput { world_flags: PLAYER_WORLD_GAME_PAUSED, ..PlayerWorldInput::default() };
        let (ids, _, _) = drive(rec(), PlayerFacts::default(), paused);
        assert!(!ids.contains(&PF_PRESENT_SET_DUST));
    }

    #[test]
    fn the_sandstorm_pose_asks_for_the_direction_change_then_resets_the_legs() {
        let r = PlayerRecord { sand_storm: 1, misc_counter: 8, direction: 1, leg_frame_y: 112, ..rec() };
        let (ids, r, _) = drive(r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!(*ids.last().unwrap(), PF_SVC_CHANGE_DIR);
        assert_eq!(({ r.leg_frame_y }, { r.leg_frame_counter }), (0, 0.0));
    }

    #[test]
    fn the_entry_is_admitted_and_in_unit_58() {
        assert!(player_admitted(PLAYER_ENTRY_PLAYER_FRAME) && player_admitted(PLAYER_ENTRY_WING_FRAME));
        assert_eq!(PLAYER_ENTRY_PLAYER_FRAME >> 4, PLAYER_UNIT_FRAME);
        assert_eq!(player_item_rows(PLAYER_ENTRY_PLAYER_FRAME), 0);
    }
}
