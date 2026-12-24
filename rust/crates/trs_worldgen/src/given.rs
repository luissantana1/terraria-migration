//! Questions the generator's code asks the running game, answered for a world that is being made. The translator's table `Given` names them.

/// `Main.ShouldShowInvisibleBlocksAndWalls`: whether the player at the screen sees echo-coated blocks (an accessory or the Echo Monolith). It
/// decides how a wall joins its neighbours on screen. Nobody is in the world yet, so the answer is no.
#[inline(always)]
pub fn show_invisible_blocks_and_walls() -> bool {
    false
}
