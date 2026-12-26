//! The nearby chests frame (plan 72, 10a.6 item A2, kind 0x84): the containers vanilla's crafting reads (`Recipe.cs`
//! `CollectItemsFromChests`, 370-401), encoded by Rust from the native chest store, so the wire rows are the same 268-byte
//! [`ItemRow`]s the snapshot's container section uses.
//!
//! The managed host decides WHICH containers are in range (vanilla's `NearbyChests` rules, which need managed tiles,
//! projectiles and the player) and passes their store keys here: a world chest is its index (0..8000), a bank is
//! `chest_store::bank_key(slot, bank)`. The rows come from the store. Each container's rows are all its rows (no cap).
//!
//! Wire layout of the frame's payload (the transport adds the u32 length), all little-endian:
//! - header, 8 bytes: kind u8 = [`NEARBY_KIND`] (0x84), 3 zero bytes, count u32 (the containers that follow);
//! - per container, 12 bytes then its rows: key i32, flags u8 ([`NEARBY_FLAG_OPEN`] when it is `Player.chest`, [`NEARBY_FLAG_BANK`]
//!   for a bank), 3 zero bytes, rows u32, then `rows` x 268 bytes (the packed [`ItemRow`]s, list [`ITEM_LIST_CHEST`], slot k,
//!   colour zero: the crafting window reads counts, not colours).
//!
//! The managed side sends a frame only when its bytes change (and once on the first tick); the client keeps the last one.

use crate::chest_store::{self, BANK_BASE};
use crate::item_record::ItemRecord;
use crate::sim::snapshot::{self, ItemRow, ITEM_LIST_CHEST, UI_ITEM_ROW_SIZE};

/// The frame's type byte (the first payload byte).
pub const NEARBY_KIND: u8 = 0x84;
/// The header: kind, 3 zero bytes, count u32.
pub(crate) const NEARBY_HEADER_BYTES: usize = 8;
/// Per container, before its rows: key i32, flags u8, 3 zero bytes, rows u32.
pub(crate) const NEARBY_CHEST_HEADER_BYTES: usize = 12;
/// `flags` bit 0: the container is `Player.chest` (the open one).
pub(crate) const NEARBY_FLAG_OPEN: u8 = 1;
/// `flags` bit 1: the container is a bank (a key at or above [`BANK_BASE`]).
pub(crate) const NEARBY_FLAG_BANK: u8 = 2;
/// The most rows a container holds (`chest_store::MAX_ITEMS`); a larger row count is a protocol error.
pub(crate) const NEARBY_MAX_ROWS: usize = chest_store::MAX_ITEMS;
/// The most containers in one frame: every world chest and every bank of one player (a hard bound for the decoder).
pub(crate) const NEARBY_MAX_CHESTS: usize = chest_store::WORLD_CHESTS + chest_store::BANKS;

/// The wire bytes of one row (the packed [`ItemRow`]): [`UI_ITEM_ROW_SIZE`] (268) bytes.
pub(crate) const NEARBY_ROW_BYTES: usize = UI_ITEM_ROW_SIZE;

/// One container of the frame, as the client holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct NearbyChest {
    /// The store key: a world chest index, or a bank key.
    pub key: i32,
    /// `Player.chest` (the open container).
    pub open: bool,
    /// A bank (`Player.bank` to `bank4`, or the void bag).
    pub bank: bool,
    /// The rows, slot order.
    pub rows: Vec<ItemRow>,
}

#[cfg(test)]
/// Whether a down-frame payload is a nearby chests frame (its type byte).
pub(crate) fn is_nearby_payload(p: &[u8]) -> bool {
    p.first() == Some(&NEARBY_KIND)
}

/// Encodes the frame for `keys` (store keys, in the order the managed side lists them), with `open_key` the open container's
/// key (or -1 when none). An unknown key gives zero rows. Each row's colour is zero.
pub fn encode_nearby(keys: &[i32], open_key: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(NEARBY_HEADER_BYTES + keys.len() * NEARBY_CHEST_HEADER_BYTES);
    out.push(NEARBY_KIND);
    out.extend_from_slice(&[0, 0, 0]);
    out.extend_from_slice(&(keys.len() as u32).to_le_bytes());
    for &key in keys {
        let rows: Vec<ItemRow> = chest_store::with_store(|st| match st.get(key) {
            Ok(rec) => (0..rec.items.len().min(NEARBY_MAX_ROWS))
                .map(|k| ItemRow {
                    list: ITEM_LIST_CHEST,
                    slot: k as u8,
                    rec: if rec.present[k] != 0 { rec.items[k] } else { ItemRecord::default() },
                    color: [0; 4],
                })
                .collect(),
            Err(_) => Vec::new(),
        });
        let mut flags = 0u8;
        if key == open_key {
            flags |= NEARBY_FLAG_OPEN;
        }
        if key >= BANK_BASE {
            flags |= NEARBY_FLAG_BANK;
        }
        out.extend_from_slice(&key.to_le_bytes());
        out.push(flags);
        out.extend_from_slice(&[0, 0, 0]);
        out.extend_from_slice(&(rows.len() as u32).to_le_bytes());
        for r in &rows {
            out.extend_from_slice(&snapshot::item_row_bytes(r));
        }
    }
    out
}

/// Decodes a frame payload. Rejects a wrong type byte, non-zero reserved bytes, flag bits other than the two defined, a
/// container count or row count over the bounds, a bank flag on a key below [`BANK_BASE`] (and the reverse), and any length
/// that does not match the counts exactly.
pub fn decode_nearby(b: &[u8]) -> Result<Vec<NearbyChest>, String> {
    if b.len() < NEARBY_HEADER_BYTES {
        return Err(format!("nearby chests frame of {} bytes, shorter than its {NEARBY_HEADER_BYTES}-byte header", b.len()));
    }
    if b[0] != NEARBY_KIND {
        return Err(format!("nearby chests frame kind {:#x}, want {NEARBY_KIND:#x}", b[0]));
    }
    if b[1..4] != [0, 0, 0] {
        return Err("nearby chests header reserved bytes are not zero".into());
    }
    let count = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize;
    if count > NEARBY_MAX_CHESTS {
        return Err(format!("nearby chests count {count} is over {NEARBY_MAX_CHESTS}"));
    }
    let mut at = NEARBY_HEADER_BYTES;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let head = b.get(at..at + NEARBY_CHEST_HEADER_BYTES).ok_or("nearby chests frame ends inside a container header")?;
        let key = i32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        let flags = head[4];
        if flags & !(NEARBY_FLAG_OPEN | NEARBY_FLAG_BANK) != 0 {
            return Err(format!("nearby container flags {flags:#x} have undefined bits"));
        }
        if head[5..8] != [0, 0, 0] {
            return Err("nearby container reserved bytes are not zero".into());
        }
        let bank_flag = flags & NEARBY_FLAG_BANK != 0;
        if bank_flag != (key >= BANK_BASE) {
            return Err(format!("nearby container key {key} disagrees with its bank flag"));
        }
        if key < 0 {
            return Err(format!("nearby container key {key} is negative"));
        }
        let rows = u32::from_le_bytes([head[8], head[9], head[10], head[11]]) as usize;
        if rows > NEARBY_MAX_ROWS {
            return Err(format!("nearby container has {rows} rows, over {NEARBY_MAX_ROWS}"));
        }
        at += NEARBY_CHEST_HEADER_BYTES;
        let body = b.get(at..at + rows * NEARBY_ROW_BYTES).ok_or("nearby chests frame ends inside a container's rows")?;
        let rows_v: Vec<ItemRow> = body.chunks_exact(NEARBY_ROW_BYTES).map(decode_row).collect();
        at += rows * NEARBY_ROW_BYTES;
        out.push(NearbyChest { key, open: flags & NEARBY_FLAG_OPEN != 0, bank: bank_flag, rows: rows_v });
    }
    if at != b.len() {
        return Err(format!("nearby chests frame has {} trailing bytes", b.len() - at));
    }
    Ok(out)
}

/// One 268-byte row (packed, unaligned read; the caller checks the length).
fn decode_row(b: &[u8]) -> ItemRow {
    // SAFETY: `b` is exactly `NEARBY_ROW_BYTES` bytes (the chunk of a checked body) and `ItemRow` is packed plain data of that size.
    unsafe { std::ptr::read_unaligned(b.as_ptr() as *const ItemRow) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_is_header_then_containers_of_268_byte_rows() {
        assert_eq!(NEARBY_ROW_BYTES, 268);
        assert_eq!(NEARBY_HEADER_BYTES, 8);
        assert_eq!(NEARBY_CHEST_HEADER_BYTES, 12);
        // An empty frame is just the header with a zero count.
        let f = encode_nearby(&[], -1);
        assert_eq!(f, vec![0x84, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(decode_nearby(&f).unwrap(), Vec::new());
    }

    #[test]
    fn unknown_keys_give_zero_rows_and_no_open_flag() {
        let f = encode_nearby(&[5], -1);
        let got = decode_nearby(&f).unwrap();
        assert_eq!(got, vec![NearbyChest { key: 5, open: false, bank: false, rows: Vec::new() }]);
    }

    #[test]
    fn decoder_rejects_bad_type_reserved_flags_counts_and_lengths() {
        let f = encode_nearby(&[5], -1);
        let mut bad = f.clone();
        bad[0] = 0x81;
        assert!(decode_nearby(&bad).unwrap_err().contains("kind"));
        let mut bad = f.clone();
        bad[2] = 1;
        assert!(decode_nearby(&bad).unwrap_err().contains("reserved"));
        let mut bad = f.clone();
        bad[12] = 0x04;
        assert!(decode_nearby(&bad).unwrap_err().contains("undefined bits"));
        let mut bad = f.clone();
        bad[12] = NEARBY_FLAG_BANK; // a bank flag on world chest 5
        assert!(decode_nearby(&bad).unwrap_err().contains("bank flag"));
        let mut bad = f.clone();
        bad[4..8].copy_from_slice(&((NEARBY_MAX_CHESTS as u32) + 1).to_le_bytes());
        assert!(decode_nearby(&bad).unwrap_err().contains("count"));
        let mut bad = f.clone();
        bad[16..20].copy_from_slice(&1u32.to_le_bytes()); // one row claimed, none present
        assert!(decode_nearby(&bad).unwrap_err().contains("ends inside"));
        let mut long = f.clone();
        long.push(0);
        assert!(decode_nearby(&long).unwrap_err().contains("trailing"));
        assert!(decode_nearby(&f[..5]).is_err());
        assert!(!is_nearby_payload(&[0x80]));
        assert!(is_nearby_payload(&f));
    }

}
