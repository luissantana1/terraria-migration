//! Plan 72, 10b-9g2: the golf pieces left after projectile ABI 27 (which ported `GolfHelper.StepGolfBall`, `BallCollision` and the swing
//! math in `projectile/golf.rs`): `Player.TryPlacingAGolfBallNearANearbyTee` (pristine Player.cs 50292-50351) with
//! `Player.GetPreferredGolfBallToUse` (50353-50383) and `GolfHelper.IsPlayerHoldingClub` (GolfHelper.cs 304-316). The hole-in-cup text and
//! burst (`PutBallInCup_TextAndEffects`, `EmitGolfballExplosion`) are in `proj_burst`.
//!
//! The managed game stays behind [`TeeEnv`]: the reach box (`TileReachCheckSettings.Simple.GetTileRegion`), `Framing.GetTileSafely`, the
//! projectile table reads, `Projectile.Kill`, the item slot reads and `Projectile.NewProjectile` with the tile-interaction source.

pub mod ffi;

/// Item facts of one slot: (`IsAir`, `shoot`).
pub type SlotItem = (bool, i32);

pub trait TeeEnv {
    /// `TileReachCheckSettings.Simple.GetTileRegion(player, out LX, out LY, out HX, out HY)`.
    fn tile_region(&mut self) -> (i32, i32, i32, i32);
    /// `Framing.GetTileSafely(x, y)`: (active, type).
    fn tile_safely(&mut self, x: i32, y: i32) -> (bool, i32);
    /// `ProjectileID.Sets.IsAGolfBall[Main.projectile[i].type] && Main.projectile[i].owner == whoAmI`.
    fn owned_golf_ball(&mut self, i: i32) -> bool;
    /// `Main.projectile[i].Kill()`.
    fn kill_projectile(&mut self, i: i32);
    /// `ProjectileID.Sets.IsAGolfBall[t]`.
    fn is_golf_ball(&mut self, t: i32) -> bool;
    /// `inventory[selectedItem]`.
    fn selected_item(&mut self) -> SlotItem;
    /// `IsItemSlotUnlockedAndUsable(slot)`.
    fn slot_usable(&mut self, slot: i32) -> bool;
    /// `GetEffectiveArmor(slot)`.
    fn effective_armor(&mut self, slot: i32) -> SlotItem;
    /// `inventory[i]`.
    fn inventory(&mut self, i: i32) -> SlotItem;
    /// `Projectile.NewProjectile(GetProjectileSource_TileInteraction(tx, ty), x, y, 0f, 0f, ty_proj, 0, 0f, whoAmI, 0f, -1f)`.
    fn new_ball(&mut self, tx: i32, ty: i32, x: f32, y: f32, proj: i32);
}

/// What the tee placement reads from the world and the input.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TeeCtx {
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub screen_x: f32,
    pub screen_y: f32,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub screen_height: i32,
    pub grav_dir: f32,
    /// Unused (vanilla's kill loop is the literal 1000); kept so the layout stays fixed.
    pub max_projectiles: i32,
}

fn clamp(v: i32, lo: i32, hi: i32) -> i32 {
    // `Utils.Clamp`: the max test first (it matters when min > max).
    if v > hi {
        hi
    } else if v < lo {
        lo
    } else {
        v
    }
}

/// `GolfHelper.IsPlayerHoldingClub(player)` for the held item type (`None` when the player or the held item is null).
pub fn is_holding_club(held: Option<i32>) -> bool {
    match held {
        Some(t) => t == 4039 || (t.wrapping_sub(4092) as u32) <= 2 || (t.wrapping_sub(4587) as u32) <= 11,
        None => false,
    }
}

/// `Player.GetPreferredGolfBallToUse(out projType)`.
pub fn preferred_golf_ball(env: &mut impl TeeEnv) -> i32 {
    let (air, shoot) = env.selected_item();
    if !air && shoot > 0 && env.is_golf_ball(shoot) {
        return shoot;
    }
    for slot in (0..=19).rev() {
        if env.slot_usable(slot) {
            let (air, shoot) = env.effective_armor(slot);
            if !air && shoot > 0 && env.is_golf_ball(shoot) {
                return shoot;
            }
        }
    }
    for i in 0..50 {
        let (air, shoot) = env.inventory(i);
        if !air && shoot > 0 && env.is_golf_ball(shoot) {
            return shoot;
        }
    }
    721
}

/// `Player.TryPlacingAGolfBallNearANearbyTee(placePosition)`.
pub fn try_place_ball_near_tee(c: &TeeCtx, env: &mut impl TeeEnv, px: f32, py: f32) -> bool {
    let (mut lx, mut ly, mut hx, mut hy) = env.tile_region();
    lx = clamp(lx, 10, c.max_tiles_x - 10);
    hx = clamp(hx, 10, c.max_tiles_x - 10);
    ly = clamp(ly, 10, c.max_tiles_y - 10);
    hy = clamp(hy, 10, c.max_tiles_y - 10);
    let mut value = (c.screen_x + c.mouse_x as f32, c.screen_y + c.mouse_y as f32);
    if c.grav_dir == -1.0 {
        value.1 = c.screen_y + c.screen_height as f32 - c.mouse_y as f32;
    }
    let point = (crate::proj_burst::cs_int_pub(px) >> 4, crate::proj_burst::cs_int_pub(py) >> 4);
    let mut list: Vec<(i32, i32)> = Vec::new();
    for i in -2..=2 {
        for j in -2..=2 {
            let (x, y) = (point.0 + i, point.1 + j);
            if !(x < 1 || x >= c.max_tiles_x - 1 || y < 1 || y >= c.max_tiles_y - 1) {
                let (active, ty) = env.tile_safely(x, y);
                if active && ty == 494 {
                    list.push((x, y));
                    break;
                }
            }
        }
    }
    let mut result = false;
    if !list.is_empty() {
        let mut best = -1.0f32;
        let mut tuple = list[0];
        for &(x, y) in &list {
            let (dx, dy) = ((x as f32 * 16.0 + 8.0) - value.0, (y as f32 * 16.0 + 8.0) - value.1);
            let d = ((dx * dx + dy * dy) as f64).sqrt() as f32;
            if best == -1.0 || d < best {
                best = d;
                tuple = (x, y);
            }
        }
        if !(tuple.0 < lx || tuple.0 > hx || tuple.1 < ly || tuple.1 > hy) {
            result = true;
            for l in 0..1000 {
                if env.owned_golf_ball(l) {
                    env.kill_projectile(l);
                }
            }
            let proj = preferred_golf_ball(env);
            env.new_ball(tuple.0, tuple.1, (tuple.0 * 16) as f32 + 8.5, (tuple.1 * 16 + 6) as f32, proj);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clubs() {
        assert!(is_holding_club(Some(4039)));
        assert!(is_holding_club(Some(4094)));
        assert!(!is_holding_club(Some(4095)));
        assert!(is_holding_club(Some(4598)));
        assert!(!is_holding_club(Some(4599)));
        assert!(!is_holding_club(None));
        assert!(!is_holding_club(Some(0)));
    }
}
