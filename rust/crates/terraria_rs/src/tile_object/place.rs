//! `TileObject.Place` (pristine `TileObject.cs` 29-172).
use super::*;

/// `Main.tile[x, y]` is solid and not top-solid and has a non-flat block type: the anchor tiles `FlattenAnchors` slopes.
fn flatten(env: &dyn PlaceEnv, x: i32, y: i32) {
    let ty = tg(env, x, y, field::TYPE);
    if tset(env, set::TILE_SOLID, ty) && !tset(env, set::TILE_SOLID_TOP, ty) && tg(env, x, y, field::BLOCK_TYPE) != 0 {
        env.call(op::SLOPE_TILE, &[x, y]);
    }
}

pub fn run(env: &dyn PlaceEnv, p: &TileObject) -> bool {
    let Some(tile_data) = Data::load(env, p.ty, p.style, p.alternate) else { return false };
    if tile_data.has_place_hook {
        let (x, y);
        if tile_data.place_hook_processed {
            x = p.x_coord;
            y = p.y_coord;
        } else {
            x = p.x_coord + tile_data.origin_x;
            y = p.y_coord + tile_data.origin_y;
        }
        if env.call(op::PLACE_HOOK, &[p.ty, p.style, p.alternate, x, y]) != 0 {
            return false;
        }
    } else {
        let num = p.ty;
        let mut num2: i32 = 0;
        let mut num3: i32 = 0;
        let mut num4: i32 = env.call(op::CALC_STYLE, &[p.ty, p.style, p.alternate, p.random]);
        let mut num5: i32 = 0;
        if tile_data.style_wrap_limit > 0 {
            num5 = num4 / tile_data.style_wrap_limit * tile_data.style_line_skip;
            num4 %= tile_data.style_wrap_limit;
        }
        if tile_data.style_horizontal {
            num2 = tile_data.coordinate_full_width * num4;
            num3 = tile_data.coordinate_full_height * num5;
        } else {
            num2 = tile_data.coordinate_full_width * num5;
            num3 = tile_data.coordinate_full_height * num4;
        }
        let num6 = p.x_coord;
        let num7 = p.y_coord;
        for i in 0..tile_data.width {
            for j in 0..tile_data.height {
                if tg(env, num6 + i, num7 + j, field::ACTIVE) != 0 {
                    let t = tg(env, num6 + i, num7 + j, field::TYPE);
                    if t != 484 && (tset(env, set::TILE_CUT, t) || tset(env, set::BREAKABLE_WHEN_PLACING, t)) {
                        env.call(op::KILL_TILE, &[num6 + i, num7 + j]);
                        if env.call(op::TILE_GET, &[num6 + i, num7 + j, field::ACTIVE]) == 0 && env.call(op::NET_MODE, &[]) != 0 {
                            env.call(op::SEND_TILE, &[num6 + i, num7 + j]);
                        }
                    }
                }
            }
        }
        for k in 0..tile_data.width {
            let num8 = num2 + k * (tile_data.coordinate_width + tile_data.coordinate_padding);
            let mut num9 = num3;
            for l in 0..tile_data.height {
                if tg(env, num6 + k, num7 + l, field::ACTIVE) == 0 {
                    env.call(op::TILE_SET_SAFE, &[num6 + k, num7 + l, field::ACTIVE, 1]);
                    env.call(op::TILE_SET_SAFE, &[num6 + k, num7 + l, field::FRAME_X, num8]);
                    env.call(op::TILE_SET_SAFE, &[num6 + k, num7 + l, field::FRAME_Y, num9]);
                    env.call(op::TILE_SET_SAFE, &[num6 + k, num7 + l, field::TYPE, num]);
                }
                num9 += tile_data.coordinate_heights[l as usize] + tile_data.coordinate_padding;
            }
        }
    }
    if tile_data.flatten_anchors {
        let a = tile_data.anchor_bottom;
        if a.tile_count != 0 && (a.ty & anchor::SOLID_TILE) == anchor::SOLID_TILE {
            let num10 = p.x_coord + a.check_start;
            let j2 = p.y_coord + tile_data.height;
            for m in 0..a.tile_count {
                flatten(env, num10 + m, j2);
            }
        }
        let a = tile_data.anchor_top;
        if a.tile_count != 0 && (a.ty & anchor::SOLID_TILE) == anchor::SOLID_TILE {
            let num11 = p.x_coord + a.check_start;
            let j3 = p.y_coord - 1;
            for n in 0..a.tile_count {
                flatten(env, num11 + n, j3);
            }
        }
        let a = tile_data.anchor_right;
        if a.tile_count != 0 && (a.ty & anchor::SOLID_TILE) == anchor::SOLID_TILE {
            let i2 = p.x_coord + tile_data.width;
            let num12 = p.y_coord + a.check_start;
            for n in 0..a.tile_count {
                flatten(env, i2, num12 + n);
            }
        }
        let a = tile_data.anchor_left;
        if a.tile_count != 0 && (a.ty & anchor::SOLID_TILE) == anchor::SOLID_TILE {
            let i3 = p.x_coord - 1;
            let num14 = p.y_coord + a.check_start;
            for n in 0..a.tile_count {
                flatten(env, i3, num14 + n);
            }
        }
    }
    true
}
