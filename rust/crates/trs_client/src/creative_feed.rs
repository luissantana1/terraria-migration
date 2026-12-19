//! Plan 72, 10a.9 part 3 items 1 and 2 (2026-12-19, no snapshot bump): the creative feed, a typed down-frame before the snapshot,
//! kind u8 0x8E (`CREATIVE_KIND`). The writer is `csharp/common/PortDiag/CreativeFeed.cs`; the layout is in that file's header
//! and in plan 72 ("10a.9 part 3, creative feed 0x8E"). It carries the Journey power state (the 15 powers in registration order:
//! on, unlocked, permission, slider value) for the local player, and the sacrifice research counts of every item with a catalog
//! cap (sent only when they changed; a client keeps its copy otherwise). Bounded: 15 power records, at most 8192 research rows.

/// The frame's type byte (`CreativeKind` in the writer).
pub const CREATIVE_KIND: u8 = 0x8E;
/// The layout version the writer sends.
pub const CREATIVE_VERSION: u8 = 1;
/// Flag bits of byte 2.
pub const FLAG_JOURNEY: u8 = 1;
pub const FLAG_SACRIFICE: u8 = 2;
/// The power count of the writer (`PowerCount`), the research row cap (`SacrificeCap`).
pub const POWER_COUNT: usize = 15;
pub const SACRIFICE_CAP: usize = 8192;
/// Power record flag bits.
pub const POWER_ON: u8 = 1;
pub const POWER_UNLOCKED: u8 = 2;

/// One power's state (`CreativePowers` in registration order: the index is the power id).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostPower {
    /// A toggle's `Enabled`, or the local player's `IsEnabledForPlayer` (per-player toggles); false for buttons and sliders.
    pub on: bool,
    /// `GetIsUnlocked()`.
    pub unlocked: bool,
    /// `CurrentPermissionLevel`: 0 locked for everyone, 1 host alone, 2 everyone.
    pub permission: u8,
    /// A slider's cache (the local player's cache for the per-player slider); 0 otherwise.
    pub value: f32,
}

/// One sacrifice research row: the item's net id, the amount sacrificed so far and the catalog's total.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostResearch {
    pub item: u16,
    pub have: i32,
    pub needed: i32,
}

/// The creative feed of one tick.
#[derive(Clone, Debug, PartialEq)]
pub struct HostCreativeFeed {
    /// The world is a Journey world (`Main.IsJourneyMode`).
    pub journey: bool,
    /// The local player whose per-player powers these are.
    pub local_player: u8,
    /// The 15 powers, the index is the power id.
    pub powers: Vec<HostPower>,
    /// The research rows, when they changed this tick (`None`: keep the client's copy).
    pub research: Option<Vec<HostResearch>>,
}

struct Cur<'a> {
    b: &'a [u8],
    at: usize,
}

impl Cur<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.b.len() < self.at + n {
            return Err(format!("creative feed ends at {} bytes, wanted {n} more at {}", self.b.len(), self.at));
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
    fn f32(&mut self) -> Result<f32, String> {
        let s = self.take(4)?;
        Ok(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
}

/// Decodes a creative frame (see the module doc). Rejects a wrong kind or version, unknown flag bits, nonzero reserved bytes,
/// a power count other than 15, a permission above 2, a non-finite slider value, a research row with a negative amount or a
/// zero total, a row count above the cap, and any length that does not match the bytes.
pub fn decode_creative_feed(b: &[u8]) -> Result<HostCreativeFeed, String> {
    let mut c = Cur { b, at: 0 };
    let kind = c.u8()?;
    if kind != CREATIVE_KIND {
        return Err(format!("creative feed kind {kind:#x}, want {CREATIVE_KIND:#x}"));
    }
    let version = c.u8()?;
    if version != CREATIVE_VERSION {
        return Err(format!("creative feed version {version}, want {CREATIVE_VERSION}"));
    }
    let flags = c.u8()?;
    if flags & !(FLAG_JOURNEY | FLAG_SACRIFICE) != 0 {
        return Err(format!("creative feed flags {flags:#x} have unknown bits"));
    }
    let local_player = c.u8()?;
    if local_player > 254 {
        return Err(format!("creative feed local player {local_player} is out of range"));
    }
    let power_count = c.u16()? as usize;
    if power_count != POWER_COUNT {
        return Err(format!("creative feed has {power_count} powers, want {POWER_COUNT}"));
    }
    let research_count = c.u16()? as usize;
    if research_count > SACRIFICE_CAP {
        return Err(format!("creative feed has {research_count} research rows, the cap is {SACRIFICE_CAP}"));
    }
    let has_research = flags & FLAG_SACRIFICE != 0;
    if !has_research && research_count != 0 {
        return Err("creative feed has research rows without the flag".into());
    }
    let mut powers = Vec::with_capacity(POWER_COUNT);
    for _ in 0..POWER_COUNT {
        let f = c.u8()?;
        if f & !(POWER_ON | POWER_UNLOCKED) != 0 {
            return Err(format!("creative feed power flags {f:#x} have unknown bits"));
        }
        let permission = c.u8()?;
        if permission > 2 {
            return Err(format!("creative feed power permission {permission}"));
        }
        if c.take(2)? != [0, 0] {
            return Err("creative feed power padding is not zero".into());
        }
        let value = c.f32()?;
        if !value.is_finite() {
            return Err("creative feed slider value is not finite".into());
        }
        powers.push(HostPower { on: f & POWER_ON != 0, unlocked: f & POWER_UNLOCKED != 0, permission, value });
    }
    let research = if has_research {
        let mut rows = Vec::with_capacity(research_count);
        let mut last: Option<u16> = None;
        for _ in 0..research_count {
            let item = c.u16()?;
            if c.u16()? != 0 {
                return Err("creative feed research padding is not zero".into());
            }
            let have = c.i32()?;
            let needed = c.i32()?;
            if have < 0 || needed <= 0 {
                return Err(format!("creative feed research row for item {item} has {have} of {needed}"));
            }
            if last.is_some_and(|p| item <= p) {
                return Err("creative feed research rows are not in item id order".into());
            }
            last = Some(item);
            rows.push(HostResearch { item, have, needed });
        }
        Some(rows)
    } else {
        None
    };
    if c.at != b.len() {
        return Err(format!("creative feed has {} trailing bytes", b.len() - c.at));
    }
    Ok(HostCreativeFeed { journey: flags & FLAG_JOURNEY != 0, local_player, powers, research })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(flags: u8, powers: u16, research: u16) -> Vec<u8> {
        let mut h = vec![CREATIVE_KIND, CREATIVE_VERSION, flags, 3];
        h.extend_from_slice(&powers.to_le_bytes());
        h.extend_from_slice(&research.to_le_bytes());
        h
    }

    fn power(f: u8, permission: u8, value: f32) -> Vec<u8> {
        let mut p = vec![f, permission, 0, 0];
        p.extend_from_slice(&value.to_le_bytes());
        p
    }

    fn all_powers() -> Vec<u8> {
        (0..POWER_COUNT).flat_map(|i| power(if i == 0 { POWER_ON | POWER_UNLOCKED } else { POWER_UNLOCKED }, 2, i as f32 / 10.0)).collect()
    }

    #[test]
    fn the_power_state_decodes_in_registration_order() {
        let mut b = header(FLAG_JOURNEY, POWER_COUNT as u16, 0);
        b.extend_from_slice(&all_powers());
        let f = decode_creative_feed(&b).unwrap();
        assert!(f.journey);
        assert_eq!(f.local_player, 3);
        assert_eq!(f.powers.len(), POWER_COUNT);
        assert_eq!(f.powers[0], HostPower { on: true, unlocked: true, permission: 2, value: 0.0 });
        assert_eq!(f.powers[1].on, false);
        assert!(f.powers[1].unlocked);
        assert!((f.powers[8].value - 0.8).abs() < 1e-6);
        assert!(f.research.is_none());
    }

    #[test]
    fn the_research_rows_decode_in_item_order() {
        let mut b = header(FLAG_SACRIFICE, POWER_COUNT as u16, 2);
        b.extend_from_slice(&all_powers());
        for (item, have, needed) in [(5u16, 3i32, 50i32), (700u16, 0, 1)] {
            b.extend_from_slice(&item.to_le_bytes());
            b.extend_from_slice(&[0, 0]);
            b.extend_from_slice(&have.to_le_bytes());
            b.extend_from_slice(&needed.to_le_bytes());
        }
        let f = decode_creative_feed(&b).unwrap();
        assert_eq!(
            f.research.unwrap(),
            vec![HostResearch { item: 5, have: 3, needed: 50 }, HostResearch { item: 700, have: 0, needed: 1 }]
        );
        assert!(!f.journey);
    }

    #[test]
    fn the_bounds_and_the_checks_hold() {
        let mut ok = header(0, POWER_COUNT as u16, 0);
        ok.extend_from_slice(&all_powers());
        assert!(decode_creative_feed(&ok).is_ok());
        assert!(decode_creative_feed(&header(0, 14, 0)).is_err(), "power count");
        assert!(decode_creative_feed(&header(0, POWER_COUNT as u16, 9000)).is_err(), "research cap");
        assert!(decode_creative_feed(&header(0x04, POWER_COUNT as u16, 0)).is_err(), "unknown flag");
        assert!(decode_creative_feed(&header(0, POWER_COUNT as u16, 1)).is_err(), "rows without the flag");
        let mut bad_version = ok.clone();
        bad_version[1] = 2;
        assert!(decode_creative_feed(&bad_version).is_err());
        let mut trailing = ok.clone();
        trailing.push(0);
        assert!(decode_creative_feed(&trailing).is_err(), "trailing bytes");
        let mut bad_perm = header(0, POWER_COUNT as u16, 0);
        bad_perm.extend_from_slice(&power(0, 3, 0.0));
        bad_perm.extend_from_slice(&all_powers()[8..]);
        assert!(decode_creative_feed(&bad_perm).is_err(), "permission above 2");
        let mut nan = header(0, POWER_COUNT as u16, 0);
        nan.extend_from_slice(&power(0, 2, f32::NAN));
        nan.extend_from_slice(&all_powers()[8..]);
        assert!(decode_creative_feed(&nan).is_err(), "NaN slider");
    }

    #[test]
    fn a_research_row_must_be_plausible_and_sorted() {
        let mut base = header(FLAG_SACRIFICE, POWER_COUNT as u16, 1);
        base.extend_from_slice(&all_powers());
        let mut zero_total = base.clone();
        zero_total.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(decode_creative_feed(&zero_total).is_err(), "a zero total");
        let mut two = header(FLAG_SACRIFICE, POWER_COUNT as u16, 2);
        two.extend_from_slice(&all_powers());
        for item in [9u16, 4u16] {
            two.extend_from_slice(&item.to_le_bytes());
            two.extend_from_slice(&[0, 0, 1, 0, 0, 0, 5, 0, 0, 0]);
        }
        assert!(decode_creative_feed(&two).is_err(), "rows out of item order");
    }
}
