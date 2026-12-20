//! Plan 72, 10a visual follow-up round 9 (no snapshot bump): the host's interact feed (down-frame kind 0x94,
//! `csharp/common/PortDiag/InteractFeed.cs`) and the client's side of it: the cursor item icon (`DrawInterface_40_InteractItemIcon`, with
//! the client-kept `_itemIconCacheTime` of `Main.ItemIconCacheVerification`) and the tile and wall cracks (`Main.DrawTileCracks`).

/// The feed's kind byte.
pub const INTERACT_KIND: u8 = 0x94;
pub const CRACK_MAX: usize = 255;

/// One crack entry (a `HitTile` record with damage >= 20).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crack {
    /// A wall crack (`type == 2`); false is a tile crack.
    pub wall: bool,
    /// From `hitReplace` (drawn before `hitTile`).
    pub replace: bool,
    pub x: i32,
    pub y: i32,
    pub damage: i32,
    pub crack_style: i32,
}

/// The interact feed of one tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostInteractFeed {
    pub cursor_icon_enabled: bool,
    pub cursor_icon_reversed: bool,
    pub cursor_icon_id: i32,
    pub cursor_icon_push: i32,
    pub cursor_icon_text: String,
    /// `Main.ItemIconCacheUpdate` ran in the tick, with the item id it was given.
    pub cache_updated: bool,
    pub cache_item_id: i32,
    pub cracks: Vec<Crack>,
}

/// Decodes an interact feed payload. Refuses a wrong kind or version, a count over the bound, a short or over-long payload.
pub fn decode_interact_feed(b: &[u8]) -> Result<HostInteractFeed, String> {
    let mut at = 0usize;
    let mut take = |n: usize| -> Result<&[u8], String> {
        if b.len() < at + n {
            return Err(format!("interact feed cut short at byte {at}"));
        }
        let s = &b[at..at + n];
        at += n;
        Ok(s)
    };
    let i32_of = |s: &[u8]| i32::from_le_bytes(s.try_into().unwrap());
    let kind = take(1)?[0];
    if kind != INTERACT_KIND {
        return Err(format!("interact feed kind {kind:#x}, want {INTERACT_KIND:#x}"));
    }
    let version = take(1)?[0];
    if version != 1 {
        return Err(format!("interact feed version {version}, want 1"));
    }
    let flags = take(1)?[0];
    let mut f = HostInteractFeed { cursor_icon_enabled: flags & 1 != 0, cursor_icon_reversed: flags & 2 != 0, cache_updated: flags & 4 != 0, ..Default::default() };
    f.cursor_icon_id = i32_of(take(4)?);
    f.cursor_icon_push = i32_of(take(4)?);
    f.cache_item_id = i32_of(take(4)?);
    let n = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
    f.cursor_icon_text = String::from_utf8(take(n)?.to_vec()).map_err(|_| "interact feed text is not UTF-8".to_string())?;
    let count = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
    if count > CRACK_MAX {
        return Err(format!("interact feed crack count {count} is above {CRACK_MAX}"));
    }
    for _ in 0..count {
        let fl = take(1)?[0];
        let (x, y, damage, crack_style) = (i32_of(take(4)?), i32_of(take(4)?), i32_of(take(4)?), i32_of(take(4)?));
        f.cracks.push(Crack { wall: fl & 1 != 0, replace: fl & 2 != 0, x, y, damage, crack_style });
    }
    if at != b.len() {
        return Err(format!("interact feed has {} trailing bytes", b.len() - at));
    }
    Ok(f)
}

/// `Main._itemIconCacheTime`, its mouse position and its item id, kept across draw frames (`ItemIconCacheUpdate` on a tick that ran it,
/// `ItemIconCacheVerification` in each draw).
#[derive(Clone, Copy, Debug, Default)]
pub struct IconCache {
    pub time: i32,
    pub pos: [f32; 2],
    pub item: i32,
}

impl IconCache {
    /// `ItemIconCacheUpdate` for a tick whose feed says it ran: the mouse position of the update is the current one.
    pub fn update(&mut self, item: i32, mouse: [f32; 2]) {
        self.pos = mouse;
        self.item = item;
        self.time = 10;
    }

    /// `ItemIconCacheVerification` (Main.cs 47531-47548) with the held item's type.
    pub fn verify(&mut self, mouse: [f32; 2], held_type: i32) {
        if self.time > 0 {
            let d = ((self.pos[0] - mouse[0]).powi(2) + (self.pos[1] - mouse[1]).powi(2)).sqrt();
            if d != 0.0 {
                self.time -= 1;
            }
            if d > 4.0 {
                self.time = 0;
            }
            if self.item != held_type {
                self.time = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut b = vec![INTERACT_KIND, 1, 5];
        b.extend(2343i32.to_le_bytes());
        b.extend(3i32.to_le_bytes());
        b.extend(7i32.to_le_bytes());
        b.extend(2u16.to_le_bytes());
        b.extend(b"ab");
        b.extend(1u16.to_le_bytes());
        b.push(3);
        for v in [10i32, 20, 45, 2] {
            b.extend(v.to_le_bytes());
        }
        b
    }

    #[test]
    fn decodes() {
        let f = decode_interact_feed(&sample()).unwrap();
        assert!(f.cursor_icon_enabled && !f.cursor_icon_reversed && f.cache_updated);
        assert_eq!((f.cursor_icon_id, f.cursor_icon_push, f.cache_item_id), (2343, 3, 7));
        assert_eq!(f.cursor_icon_text, "ab");
        assert_eq!(f.cracks, vec![Crack { wall: true, replace: true, x: 10, y: 20, damage: 45, crack_style: 2 }]);
    }

    #[test]
    fn refuses_bad_payloads() {
        let mut s = sample();
        s.push(0);
        assert!(decode_interact_feed(&s).is_err());
        assert!(decode_interact_feed(&sample()[..10]).is_err());
        let mut k = sample();
        k[0] = 0x93;
        assert!(decode_interact_feed(&k).is_err());
    }

    #[test]
    fn cache_runs_out_when_the_mouse_moves_ten_times() {
        let mut c = IconCache::default();
        c.update(5, [100.0, 100.0]);
        c.verify([100.0, 100.0], 5);
        assert_eq!(c.time, 10);
        for k in 1..=3 {
            c.verify([100.0 + k as f32, 100.0], 5);
        }
        assert_eq!(c.time, 7);
        c.verify([200.0, 100.0], 5);
        assert_eq!(c.time, 0);
    }
}
