//! Plan 72, 10a.10: the scene extras down-frame (kind 0x8F, `csharp/common/PortDiag/ExtrasFeed.cs`). It carries the local
//! player's selected item type (the music box follows from it), the torch and detector flags, and the named world chests with
//! their tile positions (the map's chest hover). Read every tick; nothing here is sim state.

/// The frame kind (the host's `ExtrasFeed.Kind`).
pub const EXTRAS_KIND: u8 = 0x8F;
/// The frame version the decoder reads (the host's `ExtrasFeed.Version`).
pub const EXTRAS_VERSION: u8 = 2;

/// One named chest: its tile position and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChestName {
    pub x: i32,
    pub y: i32,
    pub name: String,
}

/// The decoded frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostExtras {
    /// `Main.worldID` (plan 72, 10a.9 follow-up round 3, item 4): the cavern monster types follow from it.
    pub world_id: i32,
    /// `inventory[selectedItem].type` of the local player (0 for air).
    pub selected_item_type: i32,
    pub happy_fun_torch_time: bool,
    pub detect_creature: bool,
    pub chests: Vec<ChestName>,
}

struct Cur<'a> {
    b: &'a [u8],
    at: usize,
}

impl Cur<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.b.len() < self.at + n {
            return Err(format!("scene extras end at {} bytes, wanted {n} more at {}", self.b.len(), self.at));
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

/// Decodes the frame's payload (the bytes after the u32 length). Rejects a wrong kind or version, unknown flag bits, a flag
/// or detector byte other than 0 or 1, and a short payload; trailing bytes are an error.
pub fn decode_extras(b: &[u8]) -> Result<HostExtras, String> {
    let mut c = Cur { b, at: 0 };
    let kind = c.u8()?;
    if kind != EXTRAS_KIND {
        return Err(format!("scene extras kind {kind:#x}, want {EXTRAS_KIND:#x}"));
    }
    let version = c.u8()?;
    if version != EXTRAS_VERSION {
        return Err(format!("scene extras version {version}, want {EXTRAS_VERSION}"));
    }
    let flags = c.u8()?;
    if flags != 0 {
        return Err(format!("scene extras flags {flags:#x} are not zero"));
    }
    let world_id = c.i32()?;
    let selected_item_type = c.i32()?;
    let torch = c.u8()?;
    let detect = c.u8()?;
    if torch > 1 || detect > 1 {
        return Err("scene extras flags are not 0 or 1".into());
    }
    let count = c.u16()? as usize;
    let mut chests = Vec::with_capacity(count);
    for _ in 0..count {
        let x = c.u16()? as i32;
        let y = c.u16()? as i32;
        let n = c.u8()? as usize;
        let name = String::from_utf8_lossy(c.take(n)?).into_owned();
        chests.push(ChestName { x, y, name });
    }
    if c.at != b.len() {
        return Err(format!("scene extras have {} trailing bytes", b.len() - c.at));
    }
    Ok(HostExtras { world_id, selected_item_type, happy_fun_torch_time: torch == 1, detect_creature: detect == 1, chests })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hand-built payload: a pickaxe (item type 1 here), torch time on, detector off, one chest "Ab" at (10, 20).
    fn payload() -> Vec<u8> {
        let mut v = vec![EXTRAS_KIND, EXTRAS_VERSION, 0];
        v.extend_from_slice(&7i32.to_le_bytes());
        v.extend_from_slice(&1i32.to_le_bytes());
        v.push(1);
        v.push(0);
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&10u16.to_le_bytes());
        v.extend_from_slice(&20u16.to_le_bytes());
        v.push(2);
        v.extend_from_slice(b"Ab");
        v
    }

    #[test]
    fn a_frame_decodes_into_the_held_item_flags_and_the_named_chests() {
        let h = decode_extras(&payload()).unwrap();
        assert_eq!(h.world_id, 7, "the world id follows the flags (version 2)");
        assert_eq!(h.selected_item_type, 1);
        assert!(h.happy_fun_torch_time);
        assert!(!h.detect_creature);
        assert_eq!(h.chests, vec![ChestName { x: 10, y: 20, name: "Ab".into() }]);
    }

    #[test]
    fn a_wrong_kind_a_short_payload_or_trailing_bytes_are_errors() {
        let mut bad = payload();
        bad[0] = 0x8E;
        assert!(decode_extras(&bad).is_err());
        let short = &payload()[..10];
        assert!(decode_extras(short).is_err());
        let mut extra = payload();
        extra.push(0);
        assert!(decode_extras(&extra).is_err());
    }
}
