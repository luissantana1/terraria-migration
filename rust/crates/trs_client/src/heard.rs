//! Kind 0x99 (written by `trs_game/src/heard.rs`): the sounds of a tick, and what the music asks of the world.

use crate::sound_effects::FxSound;

pub const HEARD_KIND: u8 = 0x99;

/// A sound of the world: which of its `variations` it is, and how high, is drawn when it plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldSound {
    /// `PlayTrackedSound`.
    pub tracked: bool,
    pub id: i32,
    pub style: i32,
    pub variations: i32,
    /// (-1, -1): everywhere.
    pub at: [i32; 2],
    pub volume: f32,
    pub pitch: f32,
    pub pitch_variance: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// `Main.windSpeedTarget`.
    pub wind_speed_target: f32,
    /// `NPC.MoonLordCountdown`.
    pub moon_lord_countdown: i32,
    pub sounds: Vec<FxSound>,
}

pub fn decode(b: &[u8]) -> Result<Heard, String> {
    const ROW: usize = 33;
    let short = || "a frame of kind 0x99 that ends early".to_string();
    let four = |b: &[u8], at: usize| <[u8; 4]>::try_from(&b[at..at + 4]).unwrap();
    let (head, rows) = b.split_at_checked(11).ok_or_else(short)?;
    if head[0] != HEARD_KIND {
        return Err("not a frame of kind 0x99".into());
    }
    if rows.len() != u16::from_le_bytes([head[9], head[10]]) as usize * ROW {
        return Err(short());
    }
    let sounds = rows.chunks_exact(ROW).map(|r| {
        let (int, float) = (|k: usize| i32::from_le_bytes(four(r, 1 + 4 * k)), |k: usize| f32::from_le_bytes(four(r, 1 + 4 * k)));
        FxSound::World(WorldSound { tracked: r[0] != 0, id: int(0), style: int(1), variations: int(2), at: [int(3), int(4)], volume: float(5), pitch: float(6), pitch_variance: float(7) })
    });
    Ok(Heard { wind_speed_target: f32::from_le_bytes(four(head, 1)), moon_lord_countdown: i32::from_le_bytes(four(head, 5)), sounds: sounds.collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_read_back_and_a_cut_one_is_refused() {
        let mut b = vec![HEARD_KIND];
        b.extend(0.5f32.to_le_bytes());
        b.extend(120i32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.push(1);
        [42i32, 7, 3, -1, 900].iter().for_each(|n| b.extend(n.to_le_bytes()));
        [0.8f32, -0.25, 0.5].iter().for_each(|n| b.extend(n.to_le_bytes()));
        let sound = WorldSound { tracked: true, id: 42, style: 7, variations: 3, at: [-1, 900], volume: 0.8, pitch: -0.25, pitch_variance: 0.5 };
        assert_eq!(decode(&b), Ok(Heard { wind_speed_target: 0.5, moon_lord_countdown: 120, sounds: vec![FxSound::World(sound)] }));
        assert!(decode(&b[..b.len() - 1]).is_err() && decode(&b[..5]).is_err());
    }
}
