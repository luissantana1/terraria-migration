//! `TileObject.CanPlace` (pristine `TileObject.cs` 174-858), statement for statement. Names follow the pristine locals (num4 .. num48, flag ..).
use super::*;

/// `new Rectangle(0, 0, w, h)` fields.
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn pv(env: &dyn PlaceEnv, x: i32, y: i32, v: i32) {
    env.call(op::PV_CELL, &[x, y, v]);
}

pub fn run(env: &dyn PlaceEnv, x: i32, y: i32, ty: i32, style: i32, dir: i32, only_check: bool, forced_random: Option<i32>) -> (bool, TileObject, bool) {
    let mut object_data = TileObject::default();
    let Some(tile_data) = Data::load(env, ty, style, 0) else { return (false, object_data, false) };
    let num = x - tile_data.origin_x;
    let num2 = y - tile_data.origin_y;
    let max_x = env.call(op::FLAG, &[8]);
    let max_y = env.call(op::FLAG, &[9]);
    if num < 0 || num + tile_data.width >= max_x || num2 < 0 || num2 + tile_data.height >= max_y {
        return (false, object_data, false);
    }
    let flag = tile_data.random_style_range > 0;
    env.call(op::PC_RESET, &[]);
    let mut num3: i32 = 0;
    if tile_data.alternates_count != 0 {
        num3 = tile_data.alternates_count;
    }
    let mut num4: f32 = -1.0;
    let mut num5: f32 = -1.0;
    let mut num6: i32 = 0;
    let mut tile_object_data: Option<Data> = None;
    let mut num7: i32 = -1;
    let mut flag2 = false;
    while num7 < num3 {
        num7 += 1;
        let tile_data2 = Data::load(env, ty, style, num7).expect("alternate tile data");
        if tile_data2.direction != 0 && ((tile_data2.direction == 1 && dir == 1) || (tile_data2.direction == 2 && dir == -1)) {
            continue;
        }
        let num8 = x - tile_data2.origin_x;
        let num9 = y - tile_data2.origin_y;
        if num8 < 5 || num8 + tile_data2.width > max_x - 5 || num9 < 5 || num9 + tile_data2.height > max_y - 5 {
            return (false, object_data, false);
        }
        let mut rectangle = Rect { x: 0, y: 0, w: tile_data2.width, h: tile_data2.height };
        let mut num10: i32 = 0;
        let mut num11: i32 = 0;
        if tile_data2.anchor_top.tile_count != 0 {
            if rectangle.y == 0 {
                rectangle.y = -1;
                rectangle.h += 1;
                num11 += 1;
            }
            let check_start = tile_data2.anchor_top.check_start;
            if check_start < rectangle.x {
                rectangle.w += rectangle.x - check_start;
                num10 += rectangle.x - check_start;
                rectangle.x = check_start;
            }
            let num12 = check_start + tile_data2.anchor_top.tile_count - 1;
            let num13 = rectangle.x + rectangle.w - 1;
            if num12 > num13 {
                rectangle.w += num12 - num13;
            }
        }
        if tile_data2.anchor_bottom.tile_count != 0 {
            if rectangle.y + rectangle.h == tile_data2.height {
                rectangle.h += 1;
            }
            let check_start2 = tile_data2.anchor_bottom.check_start;
            if check_start2 < rectangle.x {
                rectangle.w += rectangle.x - check_start2;
                num10 += rectangle.x - check_start2;
                rectangle.x = check_start2;
            }
            let num14 = check_start2 + tile_data2.anchor_bottom.tile_count - 1;
            let num15 = rectangle.x + rectangle.w - 1;
            if num14 > num15 {
                rectangle.w += num14 - num15;
            }
        }
        if tile_data2.anchor_left.tile_count != 0 {
            if rectangle.x == 0 {
                rectangle.x = -1;
                rectangle.w += 1;
                num10 += 1;
            }
            let mut num16 = tile_data2.anchor_left.check_start;
            if (tile_data2.anchor_left.ty & anchor::TREE) == anchor::TREE {
                num16 -= 1;
            }
            if num16 < rectangle.y {
                rectangle.w += rectangle.y - num16;
                num11 += rectangle.y - num16;
                rectangle.y = num16;
            }
            let mut num17 = num16 + tile_data2.anchor_left.tile_count - 1;
            if (tile_data2.anchor_left.ty & anchor::TREE) == anchor::TREE {
                num17 += 2;
            }
            let num18 = rectangle.y + rectangle.h - 1;
            if num17 > num18 {
                rectangle.h += num17 - num18;
            }
        }
        if tile_data2.anchor_right.tile_count != 0 {
            if rectangle.x + rectangle.w == tile_data2.width {
                rectangle.w += 1;
            }
            // Pristine reads AnchorLeft.checkStart here (not AnchorRight); kept as is.
            let mut num19 = tile_data2.anchor_left.check_start;
            if (tile_data2.anchor_right.ty & anchor::TREE) == anchor::TREE {
                num19 -= 1;
            }
            if num19 < rectangle.y {
                rectangle.w += rectangle.y - num19;
                num11 += rectangle.y - num19;
                rectangle.y = num19;
            }
            let mut num20 = num19 + tile_data2.anchor_right.tile_count - 1;
            if (tile_data2.anchor_right.ty & anchor::TREE) == anchor::TREE {
                num20 += 2;
            }
            let num21 = rectangle.y + rectangle.h - 1;
            if num20 > num21 {
                rectangle.h += num20 - num21;
            }
        }
        if only_check {
            env.call(op::PV_RESET, &[]);
            env.call(op::PV_BEGIN, &[ty, style, num7, rectangle.w, rectangle.h, num10, num11, num8 - num10, num9 - num11]);
        }
        let mut num22: f32 = 0.0;
        let mut num23: f32 = (tile_data2.width * tile_data2.height) as f32;
        let mut num24: f32 = 0.0;
        let mut num25: f32 = 0.0;
        for i in 0..tile_data2.width {
            for j in 0..tile_data2.height {
                let (tx, tyy) = (num8 + i, num9 + j);
                let flag3 = env.call(op::LIQUID_PLACE, &[ty, style, num7, tx, tyy]) == 0;
                let mut flag4 = false;
                if tile_data2.anchor_wall {
                    num25 += 1.0;
                    if env.call(op::VALID_WALL, &[ty, style, num7, tg(env, tx, tyy, field::WALL)]) == 0 {
                        flag4 = true;
                    } else {
                        num24 += 1.0;
                    }
                }
                let mut flag5 = false;
                if tg(env, tx, tyy, field::ACTIVE) != 0 {
                    let t = tg(env, tx, tyy, field::TYPE);
                    if (!tset(env, set::TILE_CUT, t) || t == 484 || t == 654) && !tset(env, set::BREAKABLE_WHEN_PLACING, t) {
                        flag5 = true;
                    }
                }
                if flag5 | flag3 | flag4 {
                    if only_check {
                        pv(env, i + num10, j + num11, 2);
                    }
                    continue;
                }
                if only_check {
                    pv(env, i + num10, j + num11, 1);
                }
                num22 += 1.0;
            }
        }
        let valid_tile_anchor = |t: i32| env.call(op::VALID_TILE_ANCHOR, &[ty, style, num7, t]) != 0;
        let valid_alt_anchor = |t: i32| env.call(op::VALID_ALT_ANCHOR, &[ty, style, num7, t]) != 0;
        let mut anchor_bottom = tile_data2.anchor_bottom;
        if anchor_bottom.tile_count != 0 {
            num25 += anchor_bottom.tile_count as f32;
            let height = tile_data2.height;
            for k in 0..anchor_bottom.tile_count {
                let num26 = anchor_bottom.check_start + k;
                let (ax, ay) = (num8 + num26, num9 + height);
                let mut flag6 = false;
                if tg(env, ax, ay, field::NACTIVE) != 0 {
                    let t = tg(env, ax, ay, field::TYPE);
                    if (anchor_bottom.ty & anchor::SOLID_TILE) == anchor::SOLID_TILE
                        && tset(env, set::TILE_SOLID, t)
                        && !tset(env, set::TILE_SOLID_TOP, t)
                        && !tset(env, set::TILE_NO_ATTACH, t)
                        && (tile_data2.flatten_anchors || tg(env, ax, ay, field::BLOCK_TYPE) == 0)
                    {
                        flag6 = valid_tile_anchor(t);
                    }
                    if !flag6 && ((anchor_bottom.ty & anchor::SOLID_WITH_TOP) == anchor::SOLID_WITH_TOP || (anchor_bottom.ty & anchor::TABLE) == anchor::TABLE) {
                        if tset(env, set::PLATFORMS, t) {
                            let _ = tg(env, ax, ay, field::FRAME_X) / env.call(op::PLATFORM_FRAME_WIDTH, &[]);
                            if tg(env, ax, ay, field::HALF_BRICK) == 0 && env.call(op::PLATFORM_PROPER_TOP, &[tg(env, ax, ay, field::FRAME_X)]) != 0 {
                                flag6 = true;
                            }
                        } else if tset(env, set::TILE_SOLID, t) && tset(env, set::TILE_SOLID_TOP, t) {
                            flag6 = true;
                        }
                    }
                    if !flag6 && (anchor_bottom.ty & anchor::TABLE) == anchor::TABLE && !tset(env, set::PLATFORMS, t) && tset(env, set::TILE_TABLE, t) && tg(env, ax, ay, field::BLOCK_TYPE) == 0 {
                        flag6 = true;
                    }
                    if !flag6 && (anchor_bottom.ty & anchor::SOLID_SIDE) == anchor::SOLID_SIDE && tset(env, set::TILE_SOLID, t) && !tset(env, set::TILE_SOLID_TOP, t) {
                        let num27 = tg(env, ax, ay, field::BLOCK_TYPE);
                        if (num27 - 4) as u32 <= 1 {
                            flag6 = valid_tile_anchor(t);
                        }
                    }
                    if !flag6 && (anchor_bottom.ty & anchor::ALTERNATE_TILE) == anchor::ALTERNATE_TILE && valid_alt_anchor(t) {
                        flag6 = true;
                    }
                } else if !flag6 && (anchor_bottom.ty & anchor::EMPTY_TILE) == anchor::EMPTY_TILE {
                    flag6 = true;
                }
                if !flag6 {
                    if only_check {
                        pv(env, num26 + num10, height + num11, 2);
                    }
                    continue;
                }
                if only_check {
                    pv(env, num26 + num10, height + num11, 1);
                }
                num24 += 1.0;
            }
        }
        let mut num28: i32 = -1;
        anchor_bottom = tile_data2.anchor_top;
        if anchor_bottom.tile_count != 0 {
            num25 += anchor_bottom.tile_count as f32;
            let num29: i32 = -1;
            for l in 0..anchor_bottom.tile_count {
                let mut num30: i32 = -1;
                let num31 = anchor_bottom.check_start + l;
                let (ax, ay) = (num8 + num31, num9 + num29);
                let mut flag7 = false;
                if tg(env, ax, ay, field::NACTIVE) != 0 {
                    let t = tg(env, ax, ay, field::TYPE);
                    if tset(env, set::TILE_SOLID, t) && !tset(env, set::TILE_SOLID_TOP, t) && !tset(env, set::TILE_NO_ATTACH, t) && (tile_data2.flatten_anchors || tg(env, ax, ay, field::BLOCK_TYPE) == 0) {
                        flag7 = valid_tile_anchor(t);
                        if flag7 {
                            num30 = 0;
                        }
                    }
                    if !flag7
                        && (anchor_bottom.ty & anchor::SOLID_BOTTOM) == anchor::SOLID_BOTTOM
                        && ((tset(env, set::TILE_SOLID, t)
                            && (!tset(env, set::TILE_SOLID_TOP, t) || (tset(env, set::PLATFORMS, t) && (tg(env, ax, ay, field::HALF_BRICK) != 0 || tg(env, ax, ay, field::TOP_SLOPE) != 0))))
                            || tg(env, ax, ay, field::HALF_BRICK) != 0
                            || tg(env, ax, ay, field::TOP_SLOPE) != 0)
                        && !tset(env, set::NOT_REALLY_SOLID, t)
                        && tg(env, ax, ay, 10) == 0
                    {
                        flag7 = valid_tile_anchor(t);
                        if flag7 {
                            num30 = 0;
                        }
                    }
                    if !flag7 && (anchor_bottom.ty & anchor::PLATFORM) == anchor::PLATFORM && tset(env, set::PLATFORMS, t) {
                        flag7 = valid_tile_anchor(t);
                        if flag7 {
                            num30 = if tg(env, ax, ay, field::HALF_BRICK) == 0 && tg(env, ax, ay, field::TOP_SLOPE) == 0 { 8 } else { 0 };
                        }
                    }
                    if !flag7 && (anchor_bottom.ty & anchor::PLATFORM_NON_HAMMERED) == anchor::PLATFORM_NON_HAMMERED && tset(env, set::PLATFORMS, t) && tg(env, ax, ay, field::SLOPE) == 0 && tg(env, ax, ay, field::HALF_BRICK) == 0 {
                        flag7 = valid_tile_anchor(t);
                        if flag7 {
                            num30 = 8;
                        }
                    }
                    if !flag7 && (anchor_bottom.ty & anchor::PLANTER_BOX) == anchor::PLANTER_BOX && t == 380 {
                        flag7 = valid_tile_anchor(t);
                        if flag7 {
                            num30 = 0;
                        }
                    }
                    if !flag7 && (anchor_bottom.ty & anchor::SOLID_SIDE) == anchor::SOLID_SIDE && tset(env, set::TILE_SOLID, t) && !tset(env, set::TILE_SOLID_TOP, t) {
                        let num27 = tg(env, ax, ay, field::BLOCK_TYPE);
                        if (num27 - 2) as u32 <= 1 {
                            flag7 = valid_tile_anchor(t);
                        }
                        if flag7 {
                            num30 = 0;
                        }
                    }
                    if !flag7 && (anchor_bottom.ty & anchor::ALTERNATE_TILE) == anchor::ALTERNATE_TILE && valid_alt_anchor(t) {
                        flag7 = true;
                        if flag7 {
                            num30 = 0;
                        }
                    }
                } else if !flag7 && (anchor_bottom.ty & anchor::EMPTY_TILE) == anchor::EMPTY_TILE {
                    flag7 = true;
                    num30 = 0;
                }
                if flag7 && (anchor_bottom.ty & anchor::ALL_FLAT_HEIGHT) == anchor::ALL_FLAT_HEIGHT {
                    if num28 == -1 {
                        num28 = num30;
                    }
                    if num28 != num30 {
                        flag7 = false;
                    }
                }
                if !flag7 {
                    if only_check {
                        pv(env, num31 + num10, num29 + num11, 2);
                    }
                    continue;
                }
                if only_check {
                    pv(env, num31 + num10, num29 + num11, 1);
                }
                num24 += 1.0;
            }
        }
        anchor_bottom = tile_data2.anchor_right;
        if anchor_bottom.tile_count != 0 {
            num25 += anchor_bottom.tile_count as f32;
            let width = tile_data2.width;
            for m in 0..anchor_bottom.tile_count {
                let num32 = anchor_bottom.check_start + m;
                let (ax, ay) = (num8 + width, num9 + num32);
                let mut flag8 = false;
                if tg(env, ax, ay, field::NACTIVE) != 0 {
                    let t = tg(env, ax, ay, field::TYPE);
                    if tset(env, set::TILE_SOLID, t) && !tset(env, set::TILE_SOLID_TOP, t) && !tset(env, set::TILE_NO_ATTACH, t) && (tile_data2.flatten_anchors || tg(env, ax, ay, field::BLOCK_TYPE) == 0) {
                        flag8 = valid_tile_anchor(t);
                    }
                    if !flag8 && (anchor_bottom.ty & anchor::SOLID_SIDE) == anchor::SOLID_SIDE && tset(env, set::TILE_SOLID, t) && !tset(env, set::TILE_SOLID_TOP, t) {
                        let num27 = tg(env, ax, ay, field::BLOCK_TYPE);
                        if num27 == 2 || num27 == 4 {
                            flag8 = valid_tile_anchor(t);
                        }
                    }
                    if !flag8 && (anchor_bottom.ty & anchor::TREE) == anchor::TREE && tset(env, set::IS_A_TREE_TRUNK, t) {
                        flag8 = true;
                        if m == 0 {
                            num25 += 1.0;
                            let (bx, by) = (num8 + width, num9 + num32 - 1);
                            if tg(env, bx, by, field::NACTIVE) != 0 && tset(env, set::IS_A_TREE_TRUNK, tg(env, bx, by, field::TYPE)) {
                                num24 += 1.0;
                                if only_check {
                                    pv(env, width + num10, num32 + num11 - 1, 1);
                                }
                            } else if only_check {
                                pv(env, width + num10, num32 + num11 - 1, 2);
                            }
                        }
                        if m == anchor_bottom.tile_count - 1 {
                            num25 += 1.0;
                            let (bx, by) = (num8 + width, num9 + num32 + 1);
                            if tg(env, bx, by, field::NACTIVE) != 0 && tset(env, set::IS_A_TREE_TRUNK, tg(env, bx, by, field::TYPE)) {
                                num24 += 1.0;
                                if only_check {
                                    pv(env, width + num10, num32 + num11 + 1, 1);
                                }
                            } else if only_check {
                                pv(env, width + num10, num32 + num11 + 1, 2);
                            }
                        }
                    }
                    if !flag8 && (anchor_bottom.ty & anchor::ALTERNATE_TILE) == anchor::ALTERNATE_TILE && valid_alt_anchor(t) {
                        flag8 = true;
                    }
                } else if !flag8 && (anchor_bottom.ty & anchor::EMPTY_TILE) == anchor::EMPTY_TILE {
                    flag8 = true;
                }
                if !flag8 {
                    if only_check {
                        pv(env, width + num10, num32 + num11, 2);
                    }
                    continue;
                }
                if only_check {
                    pv(env, width + num10, num32 + num11, 1);
                }
                num24 += 1.0;
            }
        }
        anchor_bottom = tile_data2.anchor_left;
        if anchor_bottom.tile_count != 0 {
            num25 += anchor_bottom.tile_count as f32;
            let num33: i32 = -1;
            for n in 0..anchor_bottom.tile_count {
                let num34 = anchor_bottom.check_start + n;
                let (ax, ay) = (num8 + num33, num9 + num34);
                let mut flag9 = false;
                if tg(env, ax, ay, field::NACTIVE) != 0 {
                    let t = tg(env, ax, ay, field::TYPE);
                    if tset(env, set::TILE_SOLID, t) && !tset(env, set::TILE_SOLID_TOP, t) && !tset(env, set::TILE_NO_ATTACH, t) && (tile_data2.flatten_anchors || tg(env, ax, ay, field::BLOCK_TYPE) == 0) {
                        flag9 = valid_tile_anchor(t);
                    }
                    if !flag9 && (anchor_bottom.ty & anchor::SOLID_SIDE) == anchor::SOLID_SIDE && tset(env, set::TILE_SOLID, t) && !tset(env, set::TILE_SOLID_TOP, t) {
                        let num27 = tg(env, ax, ay, field::BLOCK_TYPE);
                        if num27 == 3 || num27 == 5 {
                            flag9 = valid_tile_anchor(t);
                        }
                    }
                    if !flag9 && (anchor_bottom.ty & anchor::TREE) == anchor::TREE && tset(env, set::IS_A_TREE_TRUNK, t) {
                        flag9 = true;
                        if n == 0 {
                            num25 += 1.0;
                            let (bx, by) = (num8 + num33, num9 + num34 - 1);
                            if tg(env, bx, by, field::NACTIVE) != 0 && tset(env, set::IS_A_TREE_TRUNK, tg(env, bx, by, field::TYPE)) {
                                num24 += 1.0;
                                if only_check {
                                    pv(env, num33 + num10, num34 + num11 - 1, 1);
                                }
                            } else if only_check {
                                pv(env, num33 + num10, num34 + num11 - 1, 2);
                            }
                        }
                        if n == anchor_bottom.tile_count - 1 {
                            num25 += 1.0;
                            let (bx, by) = (num8 + num33, num9 + num34 + 1);
                            if tg(env, bx, by, field::NACTIVE) != 0 && tset(env, set::IS_A_TREE_TRUNK, tg(env, bx, by, field::TYPE)) {
                                num24 += 1.0;
                                if only_check {
                                    pv(env, num33 + num10, num34 + num11 + 1, 1);
                                }
                            } else if only_check {
                                pv(env, num33 + num10, num34 + num11 + 1, 2);
                            }
                        }
                    }
                    if !flag9 && (anchor_bottom.ty & anchor::ALTERNATE_TILE) == anchor::ALTERNATE_TILE && valid_alt_anchor(t) {
                        flag9 = true;
                    }
                } else if !flag9 && (anchor_bottom.ty & anchor::EMPTY_TILE) == anchor::EMPTY_TILE {
                    flag9 = true;
                }
                if !flag9 {
                    if only_check {
                        pv(env, num33 + num10, num34 + num11, 2);
                    }
                    continue;
                }
                if only_check {
                    pv(env, num33 + num10, num34 + num11, 1);
                }
                num24 += 1.0;
            }
        }
        if tile_data2.has_check_hook {
            if env.call(op::CHECK_HOOK, &[ty, style, num7, x, y, dir]) != 0 {
                num24 = 0.0;
                num22 = 0.0;
                env.call(op::PV_ALL_INVALID, &[]);
            }
        }
        let mut num35: f32 = num24 / num25;
        if num25 == 0.0 {
            num35 = 1.0;
        }
        let mut num36: f32 = num22 / num23;
        if num36 == 1.0 && num25 == 0.0 {
            num23 = 1.0;
            num25 = 1.0;
            num35 = 1.0;
            num36 = 1.0;
        }
        if num35 == 1.0 && num36 == 1.0 {
            num4 = 1.0;
            num5 = 1.0;
            num6 = num7;
            tile_object_data = Some(tile_data2);
            break;
        }
        if !((num35 < 1.0) & flag2) && (num35 > num4 || (num35 == num4 && num36 > num5)) {
            flag2 = true;
            env.call(op::PC_COPY_FROM_PV, &[]);
            num4 = num35;
            num5 = num36;
            tile_object_data = Some(tile_data2);
            num6 = num7;
        }
    }
    let mut num37: i32 = -1;
    if flag {
        env.call(op::RC_ENSURE, &[]);
        let mut flag10 = false;
        if env.call(op::RC_GET, &[0]) == ty {
            let num38 = env.call(op::RC_GET, &[1]) + env.call(op::RC_GET, &[3]);
            let num39 = env.call(op::RC_GET, &[2]) + env.call(op::RC_GET, &[4]);
            let num40 = x - tile_data.origin_x;
            let num41 = y - tile_data.origin_y;
            if num38 != num40 || num39 != num41 {
                flag10 = true;
            }
        } else {
            flag10 = true;
        }
        let random_style_range = tile_data.random_style_range;
        let mut num42 = env.rand_next(tile_data.random_style_range);
        if let Some(fr) = forced_random {
            num42 = ((fr % random_style_range) + random_style_range) % random_style_range;
        }
        num37 = if !flag10 && forced_random.is_none() { env.call(op::RC_GET, &[5]) } else { num42 };
    }
    if let Some(spec) = &tile_data.specific_random_styles {
        env.call(op::RC_ENSURE, &[]);
        let mut flag11 = false;
        if env.call(op::RC_GET, &[0]) == ty {
            let num43 = env.call(op::RC_GET, &[1]) + env.call(op::RC_GET, &[3]);
            let num44 = env.call(op::RC_GET, &[2]) + env.call(op::RC_GET, &[4]);
            let num45 = x - tile_data.origin_x;
            let num46 = y - tile_data.origin_y;
            if num43 != num45 || num44 != num46 {
                flag11 = true;
            }
        } else {
            flag11 = true;
        }
        let num47 = spec.len() as i32;
        let mut num48 = env.rand_next(num47);
        if let Some(fr) = forced_random {
            num48 = ((fr % num47) + num47) % num47;
        }
        num37 = if !flag11 && forced_random.is_none() { env.call(op::RC_GET, &[5]) } else { spec[num48 as usize] - style };
    }
    if only_check {
        if num4 != 1.0 || num5 != 1.0 {
            env.call(op::PV_COPY_FROM_PC, &[]);
            num7 = num6;
        }
        env.call(op::PV_SET_RANDOM, &[num37]);
        if tile_data.random_style_range > 0 || tile_data.specific_random_styles.is_some() {
            env.call(op::RC_COPY_FROM_PV, &[]);
        }
    }
    if !only_check {
        // Vanilla dereferences a null `tileObjectData` here when every alternate was skipped by its direction (a NullReferenceException).
        let Some(tod) = tile_object_data.as_ref() else { return (false, object_data, true) };
        object_data.x_coord = x - tod.origin_x;
        object_data.y_coord = y - tod.origin_y;
        object_data.ty = ty;
        object_data.style = style;
        object_data.alternate = num7;
        object_data.random = num37;
    }
    if num4 == 1.0 {
        return (num5 == 1.0, object_data, false);
    }
    (false, object_data, false)
}
