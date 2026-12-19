//! Plan 72, 10a.11 follow-up items 5 and 6: the hover facts down-frame (kind 0x92, `csharp/common/PortDiag/HoverFeed.cs`, no snapshot
//! bump). The host sends the local player's `manaSickReduction` and `manaHeat`, per active NPC slot its `townNPC` and `catchItem`, and,
//! when the worn head, body and legs changed, the armour set tooltip texts of every set piece. [`HoverState`] keeps the set table
//! between ticks (the host sends it only on a change).

use std::collections::HashMap;

/// The frame kind (the host's `HoverFeed.Kind`).
pub const HOVER_KIND: u8 = 0x92;
/// The version the decoder reads.
pub const HOVER_VERSION: u8 = 1;

/// One set piece's texts: the grey single-piece line and the worn line with its complete flag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetPiece {
    pub single: String,
    pub worn: String,
    pub complete: bool,
}

/// One active NPC slot's facts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpcFact {
    pub slot: u8,
    pub town_npc: bool,
    pub catch_item: i16,
}

/// The decoded frame.
#[derive(Clone, Debug, PartialEq)]
pub struct HostHoverFacts {
    pub mana_sick_reduction: f32,
    pub mana_heat: f32,
    pub npcs: Vec<NpcFact>,
    /// The set table, when this tick sent it.
    pub sets: Option<HashMap<i32, SetPiece>>,
}

struct Cur<'a> {
    b: &'a [u8],
    at: usize,
}

impl Cur<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.b.len() < self.at + n {
            return Err(format!("hover facts end at {} bytes, wanted {n} more at {}", self.b.len(), self.at));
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
    fn f32(&mut self) -> Result<f32, String> {
        let s = self.take(4)?;
        Ok(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn string(&mut self) -> Result<String, String> {
        let n = self.u16()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

/// Decodes a payload (the bytes after the u32 length). Rejects a wrong kind or version, unknown flag bits, a flag byte other than 0
/// or 1 and trailing bytes.
pub fn decode_hover_facts(b: &[u8]) -> Result<HostHoverFacts, String> {
    let mut c = Cur { b, at: 0 };
    let kind = c.u8()?;
    if kind != HOVER_KIND {
        return Err(format!("hover facts kind {kind:#x}, want {HOVER_KIND:#x}"));
    }
    let version = c.u8()?;
    if version != HOVER_VERSION {
        return Err(format!("hover facts version {version}, want {HOVER_VERSION}"));
    }
    let flags = c.u8()?;
    if flags > 1 {
        return Err(format!("hover facts flags {flags:#x} have unknown bits"));
    }
    let mana_sick_reduction = c.f32()?;
    let mana_heat = c.f32()?;
    let n = c.u8()? as usize;
    let mut npcs = Vec::with_capacity(n);
    for _ in 0..n {
        let slot = c.u8()?;
        let f = c.u8()?;
        if f > 1 {
            return Err("hover facts NPC flags have unknown bits".into());
        }
        let s = c.take(2)?;
        npcs.push(NpcFact { slot, town_npc: f == 1, catch_item: i16::from_le_bytes([s[0], s[1]]) });
    }
    let sets = if flags & 1 != 0 {
        let count = c.u16()? as usize;
        let mut m = HashMap::with_capacity(count);
        for _ in 0..count {
            let t = c.u16()? as i32;
            let single = c.string()?;
            let worn = c.string()?;
            let complete = c.u8()? == 1;
            m.insert(t, SetPiece { single, worn, complete });
        }
        Some(m)
    } else {
        None
    };
    if c.at != b.len() {
        return Err(format!("hover facts have {} trailing bytes", b.len() - c.at));
    }
    Ok(HostHoverFacts { mana_sick_reduction, mana_heat, npcs, sets })
}

/// What the client keeps from the frames.
#[derive(Clone, Debug, Default)]
pub struct HoverState {
    pub mana_sick_reduction: f32,
    pub mana_heat: f32,
    /// Indexed by NPC slot (200).
    pub npcs: Vec<Option<NpcFact>>,
    pub sets: HashMap<i32, SetPiece>,
}

impl HoverState {
    pub fn apply(&mut self, f: &HostHoverFacts) {
        self.mana_sick_reduction = f.mana_sick_reduction;
        self.mana_heat = f.mana_heat;
        self.npcs.clear();
        self.npcs.resize(200, None);
        for n in &f.npcs {
            if let Some(s) = self.npcs.get_mut(n.slot as usize) {
                *s = Some(*n);
            }
        }
        if let Some(s) = &f.sets {
            self.sets = s.clone();
        }
    }

    /// `townNPC` of an NPC slot.
    pub fn town_npc(&self, slot: usize) -> Option<bool> {
        self.npcs.get(slot).copied().flatten().map(|n| n.town_npc)
    }

    /// `catchItem` of an NPC slot.
    pub fn catch_item(&self, slot: usize) -> Option<i32> {
        self.npcs.get(slot).copied().flatten().map(|n| n.catch_item as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(with_sets: bool) -> Vec<u8> {
        let mut v = vec![HOVER_KIND, HOVER_VERSION, with_sets as u8];
        v.extend_from_slice(&0.25f32.to_le_bytes());
        v.extend_from_slice(&1.3f32.to_le_bytes());
        v.push(2);
        v.extend_from_slice(&[5, 1, 0xFF, 0xFF]);
        v.extend_from_slice(&[9, 0, 7, 0]);
        if with_sets {
            v.extend_from_slice(&1u16.to_le_bytes());
            v.extend_from_slice(&727u16.to_le_bytes());
            for s in ["one", "two"] {
                v.extend_from_slice(&(s.len() as u16).to_le_bytes());
                v.extend_from_slice(s.as_bytes());
            }
            v.push(1);
        }
        v
    }

    #[test]
    fn a_frame_decodes_and_the_state_keeps_the_set_table_between_ticks() {
        let a = decode_hover_facts(&payload(true)).unwrap();
        assert_eq!((a.mana_sick_reduction, a.mana_heat), (0.25, 1.3));
        let mut s = HoverState::default();
        s.apply(&a);
        assert_eq!((s.town_npc(5), s.catch_item(5), s.town_npc(9), s.catch_item(9), s.town_npc(1)), (Some(true), Some(-1), Some(false), Some(7), None));
        assert_eq!(s.sets[&727], SetPiece { single: "one".into(), worn: "two".into(), complete: true });
        s.apply(&decode_hover_facts(&payload(false)).unwrap());
        assert!(s.sets.contains_key(&727), "a tick without the table keeps the last one");
    }

    #[test]
    fn a_wrong_or_short_or_long_frame_is_refused() {
        let mut p = payload(false);
        p[0] = 0x91;
        assert!(decode_hover_facts(&p).is_err());
        let mut p = payload(false);
        p[2] = 2;
        assert!(decode_hover_facts(&p).is_err());
        let p = payload(true);
        assert!(decode_hover_facts(&p[..p.len() - 1]).is_err());
        let mut p = payload(false);
        p.push(0);
        assert!(decode_hover_facts(&p).is_err());
    }
}
