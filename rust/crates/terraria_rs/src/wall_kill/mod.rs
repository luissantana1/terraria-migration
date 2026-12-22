//! Plan 72, 10b-9h2: breaking a wall, native. 9h2a: `WorldGen.KillWall_MakeWallDust` (pristine WorldGen.cs 61956-62769) and
//! `WorldGen.KillWall_PlaySounds` (61034-61052). 9h2b: `KillWall_GetItemDrops` (61063-61954, generated too), `KillWall_CheckFailure` (61021-61032),
//! `KillWall_DropItems` (61054-61061) and `WorldGen.KillWall` itself (60979-61019).
//!
//! The dust type is chosen natively from the wall type with every `genRand` draw in vanilla's order (`gen.rs`, generated from the pristine text by
//! `tools/gen-wall-dust.py`); the spawn tail is ported here as a variant and the C# host (`WallKillBridge`) makes the `Dust.NewDust` call and its
//! writes as vanilla does (the 9a pattern). `genRand` is `Main.rand`, drawn through the host. The break sound is chosen here and played by the host.

pub mod ffi;
pub mod gen;

/// The random stream (`WorldGen.genRand`, which is `Main.rand`).
pub trait WallDustEnv {
    fn rand_next(&mut self, max: i32) -> i32;
    fn rand_range(&mut self, min: i32, max: i32) -> i32;
}

/// The spawn tail of `KillWall_MakeWallDust`: what the host does with the chosen dust type.
pub mod spawn {
    /// No dust.
    pub const NONE: i32 = 0;
    /// Wall 348: `Main.dust[Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num)].velocity *= 0.4f`.
    pub const SLOW: i32 = 1;
    /// Walls 44 and 346: `Dust.NewDust(..., 16, 16, 66, 0f, 0f, 100, new Color(Main.DiscoR, Main.DiscoG, Main.DiscoB), 0.75f)` with `noGravity`.
    pub const DISCO: i32 = 2;
    /// Wall 76: `Dust.NewDust(..., 16, 16, num, 0f, 0f, 75, new Color(0, 80, 255, 100), 0.75f)`.
    pub const BLUE: i32 = 3;
    /// `Dust.NewDust(..., 16, 16, num)`.
    pub const PLAIN: i32 = 4;
}

/// `KillWall_MakeWallDust`'s choice: (spawn variant, dust type).
pub fn make_wall_dust(w: i32, env: &mut impl WallDustEnv) -> (i32, i32) {
    let num = gen::dust_type(w, env);
    let variant = if w == 348 {
        spawn::SLOW
    } else if w == 44 || w == 346 {
        spawn::DISCO
    } else if (w < 133 || w > 135) && (w < 116 || w > 125) && (w < 126 || w > 132) {
        if w == 76 {
            spawn::BLUE
        } else if num >= 0 {
            spawn::PLAIN
        } else {
            spawn::NONE
        }
    } else {
        spawn::NONE
    };
    (variant, num)
}

/// The sound of `KillWall_PlaySounds`.
pub mod sound {
    /// `SoundEngine.PlaySound(13, i * 16, j * 16)`.
    pub const GLASS: i32 = 13;
    /// `SoundEngine.PlaySound(6, i * 16, j * 16)`.
    pub const GRASS: i32 = 6;
    /// `SoundEngine.PlaySound(SoundID.NPCHit25, i * 16, j * 16)`.
    pub const NPC_HIT25: i32 = -25;
    /// `SoundEngine.PlaySound(0, i * 16, j * 16)`.
    pub const DIG: i32 = 0;
}

/// `KillWall_PlaySounds`' choice.
pub fn wall_sound(w: i32) -> i32 {
    if w == 241 || (88..=93).contains(&w) || matches!(w, 21 | 186 | 136 | 137 | 168 | 169 | 172 | 226 | 227 | 242 | 243 | 347 | 365) {
        sound::GLASS
    } else if (63..=70).contains(&w) || matches!(w, 264 | 268 | 265) {
        sound::GRASS
    } else if w == 357 {
        sound::NPC_HIT25
    } else {
        sound::DIG
    }
}

/// The host side of `KillWall` beyond the random stream.
pub trait KillWallEnv: WallDustEnv {
    fn max_tiles(&mut self) -> (i32, i32);
    /// `Main.tile[i, j] != null`.
    fn tile_exists(&mut self, i: i32, j: i32) -> bool;
    /// `Main.tile[i, j] = new Tile()`.
    fn new_tile(&mut self, i: i32, j: i32);
    fn wall(&mut self, i: i32, j: i32) -> i32;
    /// `Main.wallDungeon[w]`.
    fn wall_dungeon(&mut self, w: i32) -> bool;
    /// (`NPC.downedBoss3`, `NPC.downedGolemBoss`).
    fn downed(&mut self) -> (bool, bool);
    /// Plays the [`sound`] of a wall break at tile (i, j).
    fn play_sound(&mut self, i: i32, j: i32, kind: i32);
    /// Makes the [`spawn`] variant's dust at tile (i, j).
    fn spawn_dust(&mut self, i: i32, j: i32, variant: i32, num: i32);
    /// `Item.NewItem(GetItemSource_FromWallBreak(i, j), i * 16, j * 16, 16, 16, t)`.
    fn new_item(&mut self, i: i32, j: i32, t: i32);
    /// `tile.wall = 0; tile.ClearWallPaintAndCoating()`.
    fn clear_wall(&mut self, i: i32, j: i32);
    fn square_wall_frame(&mut self, i: i32, j: i32);
    /// `tile.type >= 0 && tile.type < TileID.Count && TileID.Sets.FramesOnKillWall[tile.type]` for the tile at (i, j).
    fn frames_on_kill_wall(&mut self, i: i32, j: i32) -> bool;
    /// `WorldGen.TileFrame(i, j)`.
    fn tile_frame(&mut self, i: i32, j: i32);
}

/// `KillWall_CheckFailure(fail, tileCache)` for wall `w`.
pub fn check_failure(env: &mut impl KillWallEnv, fail: bool, w: i32) -> bool {
    let mut fail = fail;
    let (boss3, golem) = env.downed();
    if env.wall_dungeon(w) && !boss3 {
        fail = true;
    }
    if w == 87 && !golem {
        fail = true;
    }
    fail
}

/// `KillWall_DropItems(i, j, tileCache)` for wall `w`.
pub fn drop_items(env: &mut impl KillWallEnv, i: i32, j: i32, w: i32) {
    let num = gen::item_drop(w);
    if num > 0 {
        env.new_item(i, j, num);
    }
}

/// `WorldGen.KillWall(i, j, fail)`.
pub fn kill_wall(env: &mut impl KillWallEnv, i: i32, j: i32, fail: bool) {
    let (mx, my) = env.max_tiles();
    if i < 0 || j < 0 || i >= mx || j >= my {
        return;
    }
    if !env.tile_exists(i, j) {
        env.new_tile(i, j);
    }
    let w = env.wall(i, j);
    if w <= 0 {
        return;
    }
    let fail = check_failure(env, fail, w);
    env.play_sound(i, j, wall_sound(w));
    let num = if fail { 3 } else { 10 };
    for _ in 0..num {
        let (variant, dust) = make_wall_dust(w, env);
        env.spawn_dust(i, j, variant, dust);
    }
    if fail {
        env.square_wall_frame(i, j);
        return;
    }
    drop_items(env, i, j, w);
    env.clear_wall(i, j);
    env.square_wall_frame(i, j);
    if env.frames_on_kill_wall(i, j) {
        env.tile_frame(i, j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct R(Vec<i32>, Vec<String>);
    impl WallDustEnv for R {
        fn rand_next(&mut self, max: i32) -> i32 {
            let v = if self.0.is_empty() { 0 } else { self.0.remove(0) };
            self.1.push(format!("next {max}"));
            v
        }
        fn rand_range(&mut self, min: i32, max: i32) -> i32 {
            self.1.push(format!("range {min} {max}"));
            min
        }
    }

    #[test]
    fn known_walls() {
        let mut r = R(vec![], vec![]);
        assert_eq!(make_wall_dust(348, &mut r), (spawn::SLOW, 57));
        assert_eq!(make_wall_dust(44, &mut r).0, spawn::DISCO);
        assert_eq!(make_wall_dust(76, &mut r), (spawn::BLUE, 4));
        assert_eq!(make_wall_dust(148, &mut r), (spawn::NONE, -1));
        assert_eq!(make_wall_dust(120, &mut r).0, spawn::NONE);
        let mut r = R(vec![1], vec![]);
        assert_eq!(make_wall_dust(27, &mut r), (spawn::PLAIN, 1));
        assert_eq!(r.1, vec!["next 2"]);
    }

    #[test]
    fn drops_table() {
        assert_eq!(gen::item_drop(237), 4233);
        assert_eq!(gen::item_drop(90), 1269);
        assert_eq!(gen::item_drop(139), 2211);
        assert_eq!(gen::item_drop(0), 0);
    }

    #[test]
    fn sounds() {
        assert_eq!(wall_sound(90), sound::GLASS);
        assert_eq!(wall_sound(64), sound::GRASS);
        assert_eq!(wall_sound(357), sound::NPC_HIT25);
        assert_eq!(wall_sound(1), sound::DIG);
    }
}
