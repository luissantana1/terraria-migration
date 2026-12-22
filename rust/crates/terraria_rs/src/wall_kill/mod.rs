//! Plan 72, 10b-9h2: breaking a wall, native. 9h2a: `WorldGen.KillWall_MakeWallDust` (pristine WorldGen.cs 61956-62769) and
//! `WorldGen.KillWall_PlaySounds` (61034-61052).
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
    fn sounds() {
        assert_eq!(wall_sound(90), sound::GLASS);
        assert_eq!(wall_sound(64), sound::GRASS);
        assert_eq!(wall_sound(357), sound::NPC_HIT25);
        assert_eq!(wall_sound(1), sound::DIG);
    }
}
