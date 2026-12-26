//! Kind 0x99 (approved by the user 2026-12-26): the sounds of the tick, and what the music asks of the world that the snapshot does not
//! carry. The client reads it in `trs_client/src/heard.rs`. Nothing the player does depends on it.

use crate::game::Game;

pub const KIND: u8 = 0x99;
/// A tick asks for a few; more than this is a fault, and the rest of them is not heard.
const MOST: usize = 1000;

/// The numbers of a noted sound (`effects::sound`): id, style, variations, x, y, volume, pitch, pitch variance.
pub struct Sound {
    pub tracked: bool,
    pub numbers: [f64; 8],
}

pub fn frame(g: &Game, sounds: &[Sound]) -> Vec<u8> {
    let sounds = &sounds[..sounds.len().min(MOST)];
    let mut b = vec![KIND];
    b.extend(g.main.wind_speed_target.get().to_le_bytes());
    b.extend(g.npc.moon_lord_countdown.get().to_le_bytes());
    b.extend((sounds.len() as u16).to_le_bytes());
    for s in sounds {
        b.push(s.tracked as u8);
        s.numbers[..5].iter().for_each(|n| b.extend((*n as i32).to_le_bytes()));
        s.numbers[5..].iter().for_each(|n| b.extend((*n as f32).to_le_bytes()));
    }
    b
}
