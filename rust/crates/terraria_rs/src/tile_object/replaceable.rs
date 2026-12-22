//! `WorldGen.IsTileReplaceable` (pristine `WorldGen.cs` 62945-62993).
use super::*;

fn g(env: &dyn PlaceEnv, x: i32, y: i32, f: i32) -> i32 {
    env.call(op::TILE_GET, &[x, y, f])
}

pub fn run(env: &dyn PlaceEnv, x: i32, y: i32) -> bool {
    let tile_exists = env.call(op::TILE_EXISTS, &[x, y]) != 0;
    if y >= 1 {
        let tile2_exists = env.call(op::TILE_EXISTS, &[x, y - 1]) != 0;
        if !tile_exists || !tile2_exists {
            return false;
        }
        if g(env, x, y, field::WALL) == 350 {
            return false;
        }
        if g(env, x, y - 1, field::ACTIVE) != 0 {
            let t2 = g(env, x, y - 1, field::TYPE);
            if t2 == 80 {
                return false;
            }
            if t2 == 488 {
                return false;
            }
            if tset(env, set::PREVENTS_TILE_REPLACE_IF_ON_TOP, t2) && g(env, x, y, field::TYPE) != t2 {
                let fx = g(env, x, y - 1, field::FRAME_X);
                let fy = g(env, x, y - 1, field::FRAME_Y);
                if tset(env, set::IS_A_TREE_TRUNK, t2) {
                    if (fx == 66 && fy >= 0 && fy <= 44) || (fx == 88 && fy >= 66 && fy <= 110) || fy >= 198 {
                        return true;
                    }
                    return false;
                }
                if t2 == 323 {
                    if fx == 66 || fx == 220 {
                        return false;
                    }
                    return true;
                }
                return false;
            }
        }
    }
    true
}
