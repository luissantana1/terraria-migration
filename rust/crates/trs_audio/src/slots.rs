//! `ReLogic.Utilities.SlotVector<T>` as the sound player uses it: stable ids with a generation, a free list, and
//! iteration in slot order. The ReLogic source is not in the repo; the free list is LIFO (an assumption, it only
//! changes which index a new sound gets, never a decision).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SlotId {
    index: u32,
    generation: u32,
}

impl SlotId {
    /// `SlotId.Invalid`.
    pub const INVALID: SlotId = SlotId { index: u32::MAX, generation: 0 };

    pub fn is_valid(&self) -> bool {
        self.index != u32::MAX
    }
}

struct Slot<T> {
    generation: u32,
    item: Option<T>,
}

pub struct SlotVec<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
    capacity: usize,
    len: usize,
}

impl<T> SlotVec<T> {
    pub fn new(capacity: usize) -> SlotVec<T> {
        SlotVec { slots: Vec::new(), free: Vec::new(), capacity, len: 0 }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// `None` when all `capacity` slots are in use.
    pub fn add(&mut self, item: T) -> Option<SlotId> {
        let index = if let Some(i) = self.free.pop() {
            i
        } else if self.slots.len() < self.capacity {
            self.slots.push(Slot { generation: 0, item: None });
            (self.slots.len() - 1) as u32
        } else {
            return None;
        };
        let s = &mut self.slots[index as usize];
        s.item = Some(item);
        self.len += 1;
        Some(SlotId { index, generation: s.generation })
    }

    pub fn has(&self, id: SlotId) -> bool {
        self.get(id).is_some()
    }

    pub fn get(&self, id: SlotId) -> Option<&T> {
        let s = self.slots.get(id.index as usize)?;
        if s.generation == id.generation {
            s.item.as_ref()
        } else {
            None
        }
    }

    pub fn get_mut(&mut self, id: SlotId) -> Option<&mut T> {
        let s = self.slots.get_mut(id.index as usize)?;
        if s.generation == id.generation {
            s.item.as_mut()
        } else {
            None
        }
    }

    pub fn remove(&mut self, id: SlotId) -> Option<T> {
        let s = self.slots.get_mut(id.index as usize)?;
        if s.generation != id.generation {
            return None;
        }
        let item = s.item.take()?;
        s.generation = s.generation.wrapping_add(1);
        self.free.push(id.index);
        self.len -= 1;
        Some(item)
    }

    pub fn clear(&mut self) {
        for (i, s) in self.slots.iter_mut().enumerate() {
            if s.item.take().is_some() {
                s.generation = s.generation.wrapping_add(1);
                self.free.push(i as u32);
            }
        }
        self.len = 0;
    }

    /// Ids of the occupied slots in slot order (a snapshot, so the caller may remove while walking).
    pub fn ids(&self) -> Vec<SlotId> {
        self.iter().map(|(id, _)| id).collect()
    }

    pub fn iter(&self) -> impl Iterator<Item = (SlotId, &T)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.item.as_ref().map(|t| (SlotId { index: i as u32, generation: s.generation }, t)))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (SlotId, &mut T)> {
        self.slots
            .iter_mut()
            .enumerate()
            .filter_map(|(i, s)| {
                let g = s.generation;
                s.item.as_mut().map(move |t| (SlotId { index: i as u32, generation: g }, t))
            })
    }
}
