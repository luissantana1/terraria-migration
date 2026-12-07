//! The draw list: sprites with a sort key, emitted in key order. Within a key, insertion order holds, so a stand-in
//! drawn after another with the same key lands on top of it.

use trs_render::Sprite;

/// Where a sprite goes: a layer (coarse: the background, the entities, the UI), then an order inside the layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SortKey {
    pub layer: i32,
    pub order: i32,
}

#[derive(Clone, Debug, Default)]
pub struct DrawList {
    items: Vec<(SortKey, Sprite)>,
}

impl DrawList {
    pub fn push(&mut self, key: SortKey, sprite: Sprite) {
        self.items.push((key, sprite));
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Appends the sprites to `out` in key order (a stable sort, so equal keys keep their insertion order).
    pub fn append_sorted(&mut self, out: &mut Vec<Sprite>) {
        self.items.sort_by_key(|(key, _)| *key);
        out.extend(self.items.iter().map(|(_, s)| *s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(x: f32) -> Sprite {
        Sprite::solid(x, 0.0, 1.0, 1.0, [1.0; 4])
    }

    #[test]
    fn sorted_by_layer_then_order_and_stable() {
        let mut list = DrawList::default();
        list.push(SortKey { layer: 2, order: 0 }, solid(1.0));
        list.push(SortKey { layer: 1, order: 5 }, solid(2.0));
        list.push(SortKey { layer: 1, order: 0 }, solid(3.0));
        list.push(SortKey { layer: 2, order: 0 }, solid(4.0));
        let mut out = Vec::new();
        list.append_sorted(&mut out);
        let xs: Vec<f32> = out.iter().map(|s| s.dst[0]).collect();
        assert_eq!(xs, vec![3.0, 2.0, 1.0, 4.0]);
        list.clear();
        assert!(list.is_empty());
    }
}
