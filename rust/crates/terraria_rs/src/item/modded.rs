//! The items mods add, as the client knows them (plan 82, 14a). The game sends them once (kind 0x9A, `frame`), before anything that names one; their numbers
//! follow vanilla's. Empty without mods.

use super::defaults_table::VANILLA_ITEM_COUNT;
use crate::item_record::ItemRecord;
use std::sync::{Arc, RwLock};

pub const KIND: u8 = 0x9A;

#[derive(Clone, Debug, PartialEq)]
pub struct ModItem {
    /// `mod:name`.
    pub key: String,
    /// The item of vanilla it is made from; its picture is used when there is no own one.
    pub like: i32,
    pub record: ItemRecord,
    pub color: [u8; 4],
    pub title: String,
    pub tooltip: String,
    /// The file of its picture, or empty.
    pub image: String,
}

/// How often they were set, and the items from `VANILLA_ITEM_COUNT` on.
static ITEMS: RwLock<(u64, Option<Arc<Vec<ModItem>>>)> = RwLock::new((0, None));

pub fn set(items: Vec<ModItem>) {
    let mut now = ITEMS.write().unwrap_or_else(|e| e.into_inner());
    // Every new connection says them; mostly nothing has changed.
    if now.1.as_deref() != Some(&items) {
        *now = (now.0 + 1, Some(Arc::new(items)));
    }
}

/// How often they changed, and the items.
pub fn all() -> (u64, Arc<Vec<ModItem>>) {
    let now = ITEMS.read().unwrap_or_else(|e| e.into_inner());
    (now.0, now.1.clone().unwrap_or_default())
}

pub fn get(id: i32) -> Option<ModItem> {
    if id < VANILLA_ITEM_COUNT {
        return None;
    }
    all().1.get((id - VANILLA_ITEM_COUNT) as usize).cloned()
}

/// `ItemID.Count` with the mods' items.
pub fn count() -> i32 {
    VANILLA_ITEM_COUNT + all().1.len() as i32
}

/// The item of vanilla a mod's item is made from; one of vanilla itself.
pub fn like(id: i32) -> i32 {
    get(id).map_or(id, |i| i.like)
}

/// The item whose picture is shown for this one: a mod's without a picture of its own has that of the one it is like.
pub fn look(id: i32) -> i32 {
    match get(id) {
        Some(i) if i.image.is_empty() => i.like,
        _ => id,
    }
}

const RECORD: usize = std::mem::size_of::<ItemRecord>();

/// Kind 0x9A.
pub fn frame(items: &[ModItem]) -> Vec<u8> {
    let mut b = vec![KIND];
    b.extend((items.len() as u32).to_le_bytes());
    for i in items {
        b.extend(i.like.to_le_bytes());
        // SAFETY: `ItemRecord` is packed plain numbers.
        b.extend(unsafe { std::slice::from_raw_parts((&raw const i.record).cast::<u8>(), RECORD) });
        b.extend(i.color);
        for s in [&i.key, &i.title, &i.tooltip, &i.image] {
            b.extend((s.len() as u32).to_le_bytes());
            b.extend(s.as_bytes());
        }
    }
    b
}

pub fn decode(b: &[u8]) -> Result<Vec<ModItem>, String> {
    struct Rest<'a>(&'a [u8]);
    impl<'a> Rest<'a> {
        fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
            let (a, rest) = self.0.split_at_checked(n).ok_or("a frame of kind 0x9A that ends early")?;
            self.0 = rest;
            Ok(a)
        }
        fn number(&mut self) -> Result<i32, String> {
            Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
        }
        fn text(&mut self) -> Result<String, String> {
            let n = self.number()? as u32 as usize;
            String::from_utf8(self.take(n)?.to_vec()).map_err(|e| e.to_string())
        }
    }
    let mut r = Rest(b);
    if r.take(1)? != [KIND] {
        return Err("not a frame of kind 0x9A".into());
    }
    let n = r.number()?;
    let mut items = Vec::new();
    for _ in 0..n {
        let like = r.number()?;
        // SAFETY: as in `frame`; any bytes are valid numbers.
        let record = unsafe { std::ptr::read_unaligned(r.take(RECORD)?.as_ptr().cast::<ItemRecord>()) };
        let color = r.take(4)?.try_into().unwrap();
        items.push(ModItem { like, record, color, key: r.text()?, title: r.text()?, tooltip: r.text()?, image: r.text()? });
    }
    if r.0.is_empty() { Ok(items) } else { Err("a frame of kind 0x9A with more than it says".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_read_back_and_a_cut_one_is_refused() {
        let mut record = ItemRecord::new_item();
        record.damage = 41;
        let item = ModItem { key: "test:blade".into(), like: 4, record, color: [1, 2, 3, 4], title: "Klinge ü".into(), tooltip: "a\nb".into(), image: String::new() };
        let b = frame(&[item.clone(), item.clone()]);
        assert_eq!(decode(&b), Ok(vec![item.clone(), item]));
        assert!((0..b.len()).all(|n| decode(&b[..n]).is_err()));
        assert!(decode(&[b.as_slice(), &[0]].concat()).is_err());
    }
}
