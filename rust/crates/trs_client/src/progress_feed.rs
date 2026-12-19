//! Plan 72, 10a.9 decision 2 (2026-12-19): the progress feed, a typed down-frame before the snapshot, kind u8 0x8D
//! (`PROGRESS_KIND`). The writer is `csharp/common/PortDiag/ProgressFeed.cs`; the layout is pinned in plan 72 ("10a.9 progress
//! feed (0x8D)") and in the writer's header comment. It carries the player emote bubbles, the achievement completion bits and
//! list, and the bestiary tracker per NPC type. Bounded: at most 64 bubbles, 1024 achievements (names of 1 to 64 ASCII bytes),
//! and the bestiary block is sent only when it changed (the client keeps its last copy).

/// The frame's type byte (`ProgressKind` in the writer).
pub const PROGRESS_KIND: u8 = 0x8D;
/// The layout version the writer sends.
pub const PROGRESS_VERSION: u8 = 1;
/// Flag bits of byte 2.
pub const FLAG_LIST: u8 = 1;
pub const FLAG_CUT: u8 = 2;
pub const FLAG_BESTIARY: u8 = 4;
/// The caps of the writer (`BubbleCap`, `AchievementCap`) and the name limit.
pub const BUBBLE_CAP: usize = 64;
pub const ACHIEVEMENT_CAP: usize = 1024;
pub const NAME_MAX: usize = 64;
/// Bestiary flag bits of a row.
pub const BESTIARY_NEARBY: u8 = 1;
pub const BESTIARY_CHAT: u8 = 2;

/// One player emote bubble (`EmoteBubble`): its id, the emote, the life left and the life it started with, and the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostBubble {
    pub id: i32,
    pub emote: i32,
    pub life: i32,
    pub life_start: i32,
    pub player: u8,
}

/// One achievement of the list (`CreateAchievementsList` order): the name key, the category (-1 is None), the icon index and
/// whether it has a tracker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AchievementRec {
    pub name: String,
    pub category: i8,
    pub icon: u16,
    pub has_tracker: bool,
}

/// One bestiary row (NPC type `n` is row `n`): the kill count and the two flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BestiaryRow {
    pub kills: i32,
    pub nearby: bool,
    pub chat: bool,
}

/// The progress feed of one tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostProgressFeed {
    pub bubbles: Vec<HostBubble>,
    /// More bubbles were live than the cap: the rest are not sent.
    pub bubbles_cut: bool,
    /// The completion bit of each achievement (list order).
    pub achievement_done: Vec<bool>,
    /// The achievement list, when it was sent this tick (`None`: keep the client's copy).
    pub achievement_list: Option<Vec<AchievementRec>>,
    /// The bestiary rows, when they changed this tick (`None`: keep the client's copy).
    pub bestiary: Option<Vec<BestiaryRow>>,
}

struct Cur<'a> {
    b: &'a [u8],
    at: usize,
}

impl Cur<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.b.len() < self.at + n {
            return Err(format!("progress feed ends at {} bytes, wanted {n} more at {}", self.b.len(), self.at));
        }
        let s = &self.b[self.at..self.at + n];
        self.at += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    fn i32(&mut self) -> Result<i32, String> {
        let s = self.take(4)?;
        Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
}

/// Decodes a progress frame (see the module doc). Rejects a wrong kind or version, unknown flag bits, nonzero reserved bytes,
/// a count above its cap, a bestiary block whose row count is not the header's, an achievement name outside 1 to 64 printable
/// ASCII bytes, and any length that does not match the bytes.
pub fn decode_progress_feed(b: &[u8]) -> Result<HostProgressFeed, String> {
    let mut c = Cur { b, at: 0 };
    let kind = c.u8()?;
    if kind != PROGRESS_KIND {
        return Err(format!("progress feed kind {kind:#x}, want {PROGRESS_KIND:#x}"));
    }
    let version = c.u8()?;
    if version != PROGRESS_VERSION {
        return Err(format!("progress feed version {version}, want {PROGRESS_VERSION}"));
    }
    let flags = c.u8()?;
    if flags & !(FLAG_LIST | FLAG_CUT | FLAG_BESTIARY) != 0 {
        return Err(format!("progress feed flags {flags:#x} have unknown bits"));
    }
    if c.u8()? != 0 {
        return Err("progress feed reserved byte 3 is not zero".into());
    }
    let bubble_count = c.u16()? as usize;
    let achievement_count = c.u16()? as usize;
    let bestiary_rows = c.u16()? as usize;
    if c.u16()? != 0 {
        return Err("progress feed reserved word at 10 is not zero".into());
    }
    if bubble_count > BUBBLE_CAP {
        return Err(format!("progress feed has {bubble_count} bubbles, the cap is {BUBBLE_CAP}"));
    }
    if achievement_count > ACHIEVEMENT_CAP {
        return Err(format!("progress feed has {achievement_count} achievements, the cap is {ACHIEVEMENT_CAP}"));
    }
    let has_bestiary = flags & FLAG_BESTIARY != 0;
    if has_bestiary && bestiary_rows == 0 {
        return Err("progress feed has the bestiary flag but no rows".into());
    }
    if !has_bestiary && bestiary_rows != 0 {
        return Err("progress feed has rows without the bestiary flag".into());
    }
    let mut bubbles = Vec::with_capacity(bubble_count);
    for _ in 0..bubble_count {
        let id = c.i32()?;
        let emote = c.i32()?;
        let life = c.i32()?;
        let life_start = c.i32()?;
        let player = c.u8()?;
        if c.take(3)? != [0, 0, 0] {
            return Err("progress feed bubble padding is not zero".into());
        }
        bubbles.push(HostBubble { id, emote, life, life_start, player });
    }
    let bits = c.take(achievement_count.div_ceil(8))?.to_vec();
    let achievement_done: Vec<bool> = (0..achievement_count).map(|i| bits[i / 8] & (1 << (i % 8)) != 0).collect();
    let achievement_list = if flags & FLAG_LIST != 0 {
        let mut list = Vec::with_capacity(achievement_count);
        for _ in 0..achievement_count {
            let n = c.u8()? as usize;
            if !(1..=NAME_MAX).contains(&n) {
                return Err(format!("progress feed achievement name of {n} bytes"));
            }
            let raw = c.take(n)?;
            if !raw.iter().all(|&x| (0x20..0x7F).contains(&x)) {
                return Err("progress feed achievement name is not printable ASCII".into());
            }
            let name = String::from_utf8_lossy(raw).into_owned();
            let category = c.u8()? as i8;
            let icon = c.u16()?;
            let has_tracker = match c.u8()? {
                0 => false,
                1 => true,
                other => return Err(format!("progress feed tracker byte {other}")),
            };
            list.push(AchievementRec { name, category, icon, has_tracker });
        }
        Some(list)
    } else {
        None
    };
    let bestiary = if has_bestiary {
        let mut rows = Vec::with_capacity(bestiary_rows);
        for _ in 0..bestiary_rows {
            let kills = c.i32()?;
            if kills < 0 {
                return Err("progress feed kill count is negative".into());
            }
            let f = c.u8()?;
            if f & !(BESTIARY_NEARBY | BESTIARY_CHAT) != 0 {
                return Err(format!("progress feed bestiary flags {f:#x} have unknown bits"));
            }
            if c.take(3)? != [0, 0, 0] {
                return Err("progress feed bestiary padding is not zero".into());
            }
            rows.push(BestiaryRow { kills, nearby: f & BESTIARY_NEARBY != 0, chat: f & BESTIARY_CHAT != 0 });
        }
        Some(rows)
    } else {
        None
    };
    if c.at != b.len() {
        return Err(format!("progress feed has {} trailing bytes", b.len() - c.at));
    }
    Ok(HostProgressFeed { bubbles, bubbles_cut: flags & FLAG_CUT != 0, achievement_done, achievement_list, bestiary })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(flags: u8, bubbles: u16, achievements: u16, rows: u16) -> Vec<u8> {
        let mut h = vec![PROGRESS_KIND, PROGRESS_VERSION, flags, 0];
        h.extend_from_slice(&bubbles.to_le_bytes());
        h.extend_from_slice(&achievements.to_le_bytes());
        h.extend_from_slice(&rows.to_le_bytes());
        h.extend_from_slice(&[0, 0]);
        h
    }

    #[test]
    fn an_empty_frame_decodes_with_no_lists() {
        let f = decode_progress_feed(&header(0, 0, 0, 0)).unwrap();
        assert!(f.bubbles.is_empty() && f.achievement_done.is_empty());
        assert!(f.achievement_list.is_none() && f.bestiary.is_none() && !f.bubbles_cut);
    }

    #[test]
    fn bubbles_and_completion_bits_decode_in_order() {
        let mut b = header(FLAG_CUT, 1, 9, 0);
        b.extend_from_slice(&7i32.to_le_bytes());
        b.extend_from_slice(&3i32.to_le_bytes());
        b.extend_from_slice(&120i32.to_le_bytes());
        b.extend_from_slice(&360i32.to_le_bytes());
        b.extend_from_slice(&[2, 0, 0, 0]);
        b.extend_from_slice(&[0b0000_0101, 0b0000_0001]);
        let f = decode_progress_feed(&b).unwrap();
        assert_eq!(f.bubbles, vec![HostBubble { id: 7, emote: 3, life: 120, life_start: 360, player: 2 }]);
        assert!(f.bubbles_cut);
        assert_eq!(f.achievement_done.len(), 9);
        assert_eq!(f.achievement_done.iter().filter(|&&d| d).count(), 3);
        assert!(f.achievement_done[0] && !f.achievement_done[1] && f.achievement_done[2] && f.achievement_done[8]);
    }

    #[test]
    fn the_achievement_list_and_the_bestiary_block_decode() {
        let mut b = header(FLAG_LIST | FLAG_BESTIARY, 0, 1, 2);
        b.push(1); // the completion byte: achievement 0 completed
        b.push(4);
        b.extend_from_slice(b"Slay");
        b.push(0xFF); // category -1
        b.extend_from_slice(&12u16.to_le_bytes());
        b.push(1);
        b.extend_from_slice(&5i32.to_le_bytes());
        b.extend_from_slice(&[BESTIARY_NEARBY | BESTIARY_CHAT, 0, 0, 0]);
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&[0, 0, 0, 0]);
        let f = decode_progress_feed(&b).unwrap();
        let list = f.achievement_list.unwrap();
        assert_eq!(list, vec![AchievementRec { name: "Slay".into(), category: -1, icon: 12, has_tracker: true }]);
        assert_eq!(
            f.bestiary.unwrap(),
            vec![BestiaryRow { kills: 5, nearby: true, chat: true }, BestiaryRow { kills: 0, nearby: false, chat: false }]
        );
    }

    #[test]
    fn the_bounds_and_the_padding_are_checked() {
        assert!(decode_progress_feed(&header(0, 65, 0, 0)).is_err(), "bubble cap");
        assert!(decode_progress_feed(&header(0, 0, 1025, 0)).is_err(), "achievement cap");
        assert!(decode_progress_feed(&header(0x08, 0, 0, 0)).is_err(), "unknown flag bit");
        assert!(decode_progress_feed(&header(0, 0, 0, 3)).is_err(), "rows without the flag");
        assert!(decode_progress_feed(&header(FLAG_BESTIARY, 0, 0, 0)).is_err(), "flag without rows");
        let mut bad_version = header(0, 0, 0, 0);
        bad_version[1] = 2;
        assert!(decode_progress_feed(&bad_version).is_err());
        let mut trailing = header(0, 0, 0, 0);
        trailing.push(0);
        assert!(decode_progress_feed(&trailing).is_err(), "trailing bytes");
        let mut short = header(0, 1, 0, 0);
        short.extend_from_slice(&[0; 19]);
        assert!(decode_progress_feed(&short).is_err(), "a bubble cut short");
        let mut pad = header(0, 1, 0, 0);
        pad.extend_from_slice(&[0; 19]);
        pad.push(1);
        assert!(decode_progress_feed(&pad).is_err(), "a bubble with a nonzero pad byte");
    }

    #[test]
    fn a_name_must_be_printable_ascii_of_one_to_sixty_four_bytes() {
        let mut b = header(FLAG_LIST, 0, 1, 0);
        b.push(0);
        b.extend_from_slice(&[0, 0, 0, 0]);
        assert!(decode_progress_feed(&b).is_err(), "an empty name");
        let mut b = header(FLAG_LIST, 0, 1, 0);
        b.push(1);
        b.push(0x01);
        b.extend_from_slice(&[0, 0, 0, 0]);
        assert!(decode_progress_feed(&b).is_err(), "a control byte");
    }
}
