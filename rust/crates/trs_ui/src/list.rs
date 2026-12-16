//! Vanilla's `UIList` (GameContent/UI/Elements/UIList.cs), ported 1:1 (plan 70, 8b3a). The list is an element with an inner
//! child (`_innerList`, the kind `UIInnerList`) that holds the items in insertion order; the list's own `_items` are sorted by
//! `UpdateOrder`. The scroll bar moves the inner list up by its view position. The list clips its children (`OverflowHidden`):
//! the overflow walk is in `draw.rs`, the clipping rectangle is `clipping_rectangle` here.
//!
//! Where vanilla's `List<T>` runs .NET code, the port runs the same code: `dotnet_sort` is .NET's introsort (`List.Sort` with a
//! `Comparison`), which is not stable, so equal keys can change places after 16 items. Vanilla's `CompareTo` is 0 for every
//! element that does not override it, so the sort order is the introsort's, not the insertion order.
//!
//! Not ported: `ManualSortMethod` (no caller in the 8b3a fixtures; a caller's sort is a delegate), the `CompareTo` overrides of the
//! list items (none in the fixtures), `GetSnapPoints` for the list (the generic children walk is used), `GetViewCullingArea` (not
//! read by the draw path here).

use trs_render::ui::{Affine2, UiBatch, UiError};
use trs_render::{Blend, SpriteSampler};

use crate::style::{CalculatedStyle, StyleDimension};
use crate::tree::{ElementTree, NodeId, KIND_INNER_LIST, KIND_LIST};
use crate::widgets::Widget;

/// The list's data (the fields of `UIList`), kept on the element so the layout hooks can reach it while the widget is drawn.
#[derive(Clone, Debug)]
pub struct List {
    /// `_items`, in `UpdateOrder`'s order.
    pub items: Vec<NodeId>,
    /// `_innerList`: the child that holds the items (in insertion order) and is moved by the scroll bar.
    pub inner: NodeId,
    /// `_scrollbar`, if set.
    pub scrollbar: Option<NodeId>,
    /// `_innerListHeight`: the total height of the items with their padding.
    pub inner_height: f32,
    /// `ListPadding`: 5 by default.
    pub list_padding: f32,
    /// `ManualSortMethod` is set (vanilla's caller order, for a method that does not reorder, as the info page's no-op): the
    /// items keep their order and `UpdateOrder` only updates the bar.
    pub manual_sort: bool,
}

/// `new UIList()`: the inner list (`UIInnerList`, 100 percent wide and high, not clipped) is appended to the list, which clips.
pub fn new_list(tree: &mut ElementTree, name: &str) -> NodeId {
    let list = tree.new_element(name, KIND_LIST);
    let inner = tree.new_element("UIInnerList", KIND_INNER_LIST);
    {
        let e = tree.get_mut(inner);
        e.overflow_hidden = false;
        e.width = StyleDimension::new(0.0, 1.0);
        e.height = StyleDimension::new(0.0, 1.0);
    }
    tree.get_mut(list).overflow_hidden = true;
    tree.get_mut(list).list = Some(List { items: Vec::new(), inner, scrollbar: None, inner_height: 0.0, list_padding: 5.0, manual_sort: false });
    tree.append(list, inner);
    list
}

fn data(tree: &ElementTree, list: NodeId) -> &List {
    tree.get(list).list.as_ref().expect("a UIList element")
}

fn data_mut(tree: &mut ElementTree, list: NodeId) -> &mut List {
    tree.get_mut(list).list.as_mut().expect("a UIList element")
}

/// `Count`.
pub fn count(tree: &ElementTree, list: NodeId) -> usize {
    data(tree, list).items.len()
}

/// `GetTotalHeight()`.
pub fn total_height(tree: &ElementTree, list: NodeId) -> f32 {
    data(tree, list).inner_height
}

/// `Add(item)`: `_items.Add`, `_innerList.Append(item)`, `UpdateOrder()`, `_innerList.Recalculate()`.
pub fn add(tree: &mut ElementTree, list: NodeId, item: NodeId) {
    let inner = data(tree, list).inner;
    data_mut(tree, list).items.push(item);
    tree.append(inner, item);
    update_order(tree, list);
    tree.recalculate(inner);
}

/// `Remove(item)`: `_innerList.RemoveChild(item)`, `UpdateOrder()`, then `_items.Remove(item)`. The sort runs with the item still
/// in the list, as vanilla's does. Returns whether the item was in the list.
pub fn remove(tree: &mut ElementTree, list: NodeId, item: NodeId) -> bool {
    let inner = data(tree, list).inner;
    tree.remove_child(inner, item);
    update_order(tree, list);
    let items = &mut data_mut(tree, list).items;
    match items.iter().position(|&x| x == item) {
        Some(i) => {
            items.remove(i);
            true
        }
        None => false,
    }
}

/// `Clear()`: `_innerList.RemoveAllChildren()` and `_items.Clear()`. Neither the scroll bar nor the inner height is updated (as
/// vanilla's).
pub fn clear(tree: &mut ElementTree, list: NodeId) {
    let inner = data(tree, list).inner;
    tree.remove_all_children(inner);
    data_mut(tree, list).items.clear();
}

/// `Goto(searchMethod)`: the first item the search accepts scrolls the view to its top. The predicate sees the item's id.
pub fn goto(tree: &mut ElementTree, list: NodeId, mut search: impl FnMut(&ElementTree, NodeId) -> bool) {
    let items = data(tree, list).items.clone();
    for item in items {
        if search(tree, item) {
            let top = tree.get(item).top.pixels;
            if let Some(sb) = data(tree, list).scrollbar {
                if let Widget::Scrollbar(s) = &mut tree.get_mut(sb).widget {
                    s.set_view_position(top);
                }
            }
            break;
        }
    }
}

/// `SetScrollbar(scrollbar)`: sets the bar and sizes it (`UpdateScrollbar`).
pub fn set_scrollbar(tree: &mut ElementTree, list: NodeId, scrollbar: NodeId) {
    data_mut(tree, list).scrollbar = Some(scrollbar);
    update_scrollbar(tree, list);
}

/// `UpdateOrder()`: `ManualSortMethod` (not ported), else `_items.Sort(SortMethod)`, then `UpdateScrollbar()`.
pub fn update_order(tree: &mut ElementTree, list: NodeId) {
    update_order_with(tree, list, &|_a: NodeId, _b: NodeId| 0);
}

/// `UpdateOrder()` with a `CompareTo` override: `cmp(a, b)` is the items' `CompareTo` (the character list items compare their
/// order in the list, `UICharacterListItem.CompareTo`). The same `ManualSortMethod` and bar update as [`update_order`].
pub fn update_order_with(tree: &mut ElementTree, list: NodeId, cmp: &dyn Fn(NodeId, NodeId) -> i32) {
    if !data(tree, list).manual_sort {
        let mut items = data(tree, list).items.clone();
        dotnet_sort(&mut items, cmp);
        data_mut(tree, list).items = items;
    }
    update_scrollbar(tree, list);
}

/// The list's settings of the constructor: `ListPadding` and whether a `ManualSortMethod` is set (see [`List::manual_sort`]).
pub fn configure(tree: &mut ElementTree, list: NodeId, list_padding: f32, manual_sort: bool) {
    let d = data_mut(tree, list);
    d.list_padding = list_padding;
    d.manual_sort = manual_sort;
}

/// `UpdateScrollbar()`: the bar's view is the inner height of the list against the total height of the items.
pub fn update_scrollbar(tree: &mut ElementTree, list: NodeId) {
    let Some(sb) = data(tree, list).scrollbar else { return };
    let height = tree.inner_dimensions(list).height;
    let total = data(tree, list).inner_height;
    if let Widget::Scrollbar(s) = &mut tree.get_mut(sb).widget {
        s.set_view(height, total);
    }
}

/// `UIList.RecalculateChildren`'s part after the base (the inner list): each item in `_items` order gets the top `num` and is
/// recalculated; `num` grows by the item's outer height and the padding (none when there is one item).
pub fn recalculate_items(tree: &mut ElementTree, list: NodeId) {
    let items = data(tree, list).items.clone();
    let padding = data(tree, list).list_padding;
    let mut num = 0.0f32;
    for item in items {
        let pad = if count(tree, list) == 1 { 0.0 } else { padding };
        tree.get_mut(item).top = StyleDimension::new(num, 0.0);
        tree.recalculate(item);
        num += tree.outer_dimensions(item).height + pad;
    }
    data_mut(tree, list).inner_height = num;
}

/// `UIList.DrawSelf`: the inner list's top is `0 - scrollbar value` (when there is a bar), then the list is recalculated.
pub fn draw_self(tree: &mut ElementTree, list: NodeId) {
    let inner = data(tree, list).inner;
    if let Some(sb) = data(tree, list).scrollbar {
        let value = match &tree.get(sb).widget {
            Widget::Scrollbar(s) => s.view_position,
            _ => 0.0,
        };
        tree.get_mut(inner).top = StyleDimension::new(0.0 - value, 0.0);
    }
    tree.recalculate(list);
}

/// `UIList.ScrollWheel`'s own part, after the base has bubbled to the parent: `ViewPosition -= ScrollWheelValue`.
pub fn scroll_wheel_own(tree: &mut ElementTree, list: NodeId, scroll: i32) {
    if let Some(sb) = data(tree, list).scrollbar {
        if let Widget::Scrollbar(s) = &mut tree.get_mut(sb).widget {
            s.set_view_position(s.view_position - scroll as f32);
        }
    }
}

/// `Utils.Clamp(int, min, max)`: the maximum is tested first, then the minimum.
fn clamp_i(value: i32, min: i32, max: i32) -> i32 {
    if value > max {
        max
    } else if value < min {
        min
    } else {
        value
    }
}

/// `UIElement.GetClippingRectangle`: the inner rectangle through `Main.UIScaleMatrix`, clamped to the screen times the UI scale,
/// then clamped to the device scissor (`device`, `None` the whole screen). Returns (x, y, w, h).
pub fn clipping_rectangle(tree: &ElementTree, id: NodeId, device: Option<[i32; 4]>) -> [i32; 4] {
    let inner: CalculatedStyle = tree.inner_dimensions(id);
    let scale = Affine2::scale(tree.ui_scale);
    let v0 = scale.apply([inner.x, inner.y]);
    let v1 = scale.apply([inner.width + inner.x, inner.height + inner.y]);
    let (mut x, mut y) = (v0[0] as i32, v0[1] as i32);
    let mut w = (v1[0] - v0[0]) as i32;
    let mut h = (v1[1] - v0[1]) as i32;
    let num = (tree.screen[0] * tree.ui_scale) as i32;
    let num2 = (tree.screen[1] * tree.ui_scale) as i32;
    x = clamp_i(x, 0, num);
    y = clamp_i(y, 0, num2);
    w = clamp_i(w, 0, num - x);
    h = clamp_i(h, 0, num2 - y);
    let s = device.unwrap_or([0, 0, tree.screen[0] as i32, tree.screen[1] as i32]);
    let (s_left, s_top) = (s[0], s[1]);
    let (s_right, s_bottom) = (s[0] + s[2], s[1] + s[3]);
    let num3 = clamp_i(x, s_left, s_right);
    let num4 = clamp_i(y, s_top, s_bottom);
    let num5 = clamp_i(x + w, s_left, s_right);
    let num6 = clamp_i(y + h, s_top, s_bottom);
    [num3, num4, num5 - num3, num6 - num4]
}

/// `UIList.Draw` of the overflow walk's `Begin` matrix and sampler: `Main.UIScaleMatrix` and `SamplerState.AnisotropicClamp`.
pub fn overflow_matrix(tree: &ElementTree) -> Option<Affine2> {
    Some(Affine2::scale(tree.ui_scale))
}

/// `Begin` of the overflow walk (`UIElement.Draw`): the clip is the element's clipping rectangle, with the anisotropic sampler.
pub fn begin_overflow(tree: &ElementTree, batch: &mut UiBatch, clip: Option<[i32; 4]>) -> Result<(), UiError> {
    batch.begin_scissored(Blend::Alpha, SpriteSampler::Anisotropic, overflow_matrix(tree), clip)
}

/// `UIInnerList.DrawChildren`'s culling: a child is drawn when its rectangle overlaps the list's (`Collision.CheckAABBvAABBCollision`).
pub fn inner_list_culls_in(parent: CalculatedStyle, child: CalculatedStyle) -> bool {
    let (p1x, p1y, d1x, d1y) = (parent.x, parent.y, parent.width, parent.height);
    let (p2x, p2y, d2x, d2y) = (child.x, child.y, child.width, child.height);
    if p1x < p2x + d2x && p1y < p2y + d2y && p1x + d1x > p2x {
        return p1y + d1y > p2y;
    }
    false
}

/// The mouse handler after the base for a list: the scroll wheel (`UIList.ScrollWheel`, after the bubbling to the parent).
pub fn event_post_scroll(tree: &mut ElementTree, id: NodeId, scroll: i32) {
    if tree.get(id).list.is_some() {
        scroll_wheel_own(tree, id, scroll);
    }
}

// ---- .NET's introsort (System.Collections.Generic.ArraySortHelper<T>.IntrospectiveSort, with a Comparison<T>) ----

/// `List<T>.Sort(Comparison<T>)` as .NET runs it: introsort with a depth limit of `2 * (floor(log2 n) + 1)`, insertion sort for
/// up to 16 keys (and the 2- and 3-key cases), median-of-three partitions, and heap sort past the depth limit.
pub fn dotnet_sort<T: Copy>(keys: &mut [T], cmp: &dyn Fn(T, T) -> i32) {
    let n = keys.len();
    if n > 1 {
        let log2 = (usize::BITS - 1 - n.leading_zeros()) as usize;
        intro_sort(keys, 2 * (log2 + 1), cmp);
    }
}

fn swap_if_greater<T: Copy>(keys: &mut [T], cmp: &dyn Fn(T, T) -> i32, i: usize, j: usize) {
    if i != j && cmp(keys[i], keys[j]) > 0 {
        keys.swap(i, j);
    }
}

fn intro_sort<T: Copy>(keys: &mut [T], mut depth_limit: usize, cmp: &dyn Fn(T, T) -> i32) {
    let mut partition_size = keys.len();
    while partition_size > 1 {
        if partition_size <= 16 {
            if partition_size == 2 {
                swap_if_greater(keys, cmp, 0, 1);
                return;
            }
            if partition_size == 3 {
                swap_if_greater(keys, cmp, 0, 1);
                swap_if_greater(keys, cmp, 0, 2);
                swap_if_greater(keys, cmp, 1, 2);
                return;
            }
            insertion_sort(&mut keys[..partition_size], cmp);
            return;
        }
        if depth_limit == 0 {
            heap_sort(&mut keys[..partition_size], cmp);
            return;
        }
        depth_limit -= 1;
        let p = pick_pivot_and_partition(&mut keys[..partition_size], cmp);
        intro_sort(&mut keys[p + 1..partition_size], depth_limit, cmp);
        partition_size = p;
    }
}

fn pick_pivot_and_partition<T: Copy>(keys: &mut [T], cmp: &dyn Fn(T, T) -> i32) -> usize {
    let hi = keys.len() - 1;
    let middle = hi >> 1;
    swap_if_greater(keys, cmp, 0, middle);
    swap_if_greater(keys, cmp, 0, hi);
    swap_if_greater(keys, cmp, middle, hi);
    let pivot = keys[middle];
    keys.swap(middle, hi - 1);
    let mut left = 0usize;
    let mut right = hi - 1;
    while left < right {
        loop {
            left += 1;
            if cmp(keys[left], pivot) >= 0 {
                break;
            }
        }
        loop {
            right -= 1;
            if cmp(pivot, keys[right]) >= 0 {
                break;
            }
        }
        if left >= right {
            break;
        }
        keys.swap(left, right);
    }
    if left != hi - 1 {
        keys.swap(left, hi - 1);
    }
    left
}

fn insertion_sort<T: Copy>(keys: &mut [T], cmp: &dyn Fn(T, T) -> i32) {
    for i in 0..keys.len().saturating_sub(1) {
        let t = keys[i + 1];
        let mut j = i as isize;
        while j >= 0 && cmp(t, keys[j as usize]) < 0 {
            keys[(j + 1) as usize] = keys[j as usize];
            j -= 1;
        }
        keys[(j + 1) as usize] = t;
    }
}

fn heap_sort<T: Copy>(keys: &mut [T], cmp: &dyn Fn(T, T) -> i32) {
    let n = keys.len();
    for i in (1..=n >> 1).rev() {
        down_heap(keys, i, n, cmp);
    }
    for i in (2..=n).rev() {
        keys.swap(0, i - 1);
        down_heap(keys, 1, i - 1, cmp);
    }
}

/// `DownHeap` with the 1-based index `i`, as .NET writes it.
fn down_heap<T: Copy>(keys: &mut [T], mut i: usize, n: usize, cmp: &dyn Fn(T, T) -> i32) {
    let d = keys[i - 1];
    while i <= n >> 1 {
        let mut child = 2 * i;
        if child < n && cmp(keys[child - 1], keys[child]) < 0 {
            child += 1;
        }
        if cmp(d, keys[child - 1]) >= 0 {
            break;
        }
        keys[i - 1] = keys[child - 1];
        i = child;
    }
    keys[i - 1] = d;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_sorts_are_stable_for_equal_keys() {
        // Insertion sort keeps equal keys in place (vanilla's list of 16 or fewer items keeps its order).
        let mut v: Vec<(i32, u8)> = (0..16).map(|i| (0, i as u8)).collect();
        dotnet_sort(&mut v, &|a: (i32, u8), b: (i32, u8)| a.0 - b.0);
        let order: Vec<u8> = v.iter().map(|x| x.1).collect();
        assert_eq!(order, (0..16).collect::<Vec<u8>>());
    }

    #[test]
    fn sorts_by_key_past_the_insertion_threshold() {
        let mut v: Vec<i32> = (0..200).map(|i| (i * 37) % 101).collect();
        dotnet_sort(&mut v, &|a: i32, b: i32| a - b);
        let mut want = v.clone();
        want.sort();
        assert_eq!(v, want);
    }

    #[test]
    fn clamp_tests_the_maximum_first() {
        assert_eq!(clamp_i(5, 0, 3), 3);
        assert_eq!(clamp_i(-5, 0, 3), 0);
        assert_eq!(clamp_i(2, 0, 3), 2);
    }

    #[test]
    fn aabb_collision_is_strict_on_the_far_edges() {
        let p = CalculatedStyle::new(0.0, 0.0, 10.0, 10.0);
        assert!(inner_list_culls_in(p, CalculatedStyle::new(9.0, 9.0, 5.0, 5.0)));
        assert!(!inner_list_culls_in(p, CalculatedStyle::new(10.0, 0.0, 5.0, 5.0)));
        assert!(!inner_list_culls_in(p, CalculatedStyle::new(0.0, 10.0, 5.0, 5.0)));
    }
}
