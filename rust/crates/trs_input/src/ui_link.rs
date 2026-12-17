//! `UILinkPoint` (pristine/Terraria/UI/Gamepad/UILinkPoint.cs 1-57) and `UILinkPage` (UILinkPage.cs 1-169): one point
//! of the gamepad link graph and one page of points (plan 71, step 9, sub-step 9c1a). The navigator that moves the
//! cursor between them (`UILinkPointNavigator`, 9c1b) and the pages that fill them (9c4 to 9c8) come later.
//!
//! **The context.** C# events are closures over the game (`Main`, `Main.LocalPlayer`, the inventory). Here every
//! handler gets two things: the page or point it belongs to, and a `LinkEnv` the caller implements:
//! - `change_point(id)` is `UILinkPointNavigator.ChangePoint` and `change_page(id)` is `UILinkPointNavigator.ChangePage`
//!   (the page's travel and page swaps call them; the navigator owns the registries and the current page);
//! - `host()` returns the game state as `&mut dyn Any`. The 9c4+ handlers downcast it to the caller's host struct (the
//!   `Main` reads and writes they need). Nothing here knows what the host is.
//!
//! **Multicast.** C# `event` fields are multicast. Here each event keeps a `Vec` of handlers, called in subscription
//! order. Action events (`Update`, `Enter`, `TravelEvent` ...) call all of them. Func events (`IsValid`, `CanEnter`,
//! `SpecialInteracts`, `SpecialInteractsLate`, a point's `SpecialInteracts`) return the value of the LAST handler, as a
//! C# multicast delegate does, and the default when there is none (`true`, `true`, `""`). While an event runs, its list
//! is taken out of the page; a handler that subscribes to the same event meanwhile is appended after the others when the
//! run ends, so it runs from the next call (a re-entrant call of the same event from inside its own handler runs no
//! handler of that event; vanilla does not re-enter here).
//!
//! **Borrowing.** A running page is `&mut`, so the navigator must take the page out of its registry while the page runs
//! and put it back after (the `env` may call `change_point`, which reaches the registry). This is the caller's rule.
//!
//! **Panics.** `TravelUp`, `TravelDown`, `TravelLeft` and `TravelRight` read `LinkMap[CurrentPoint]`, which throws in C#
//! when the current point is not in the map (`KeyNotFoundException`); here they panic the same way. `LinkMap.Add`
//! throws on a duplicate key in C#; `LinkMap::add` panics the same way.
//!
//! Mod-ready (plan 71): the ids are plain integers (`gamepad_ids_gen`), the handlers are boxed closures, and a page or
//! point is data plus closures, so a mod page is registered with its id and linked from a vanilla page's neighbours.

use std::any::Any;
use std::collections::HashMap;
use std::ops::{Index, IndexMut};

use crate::gamepad_ids_gen::point::{END_DOWN, END_LEFT, END_RIGHT, END_UP};

/// The caller's side of the link graph: the navigator operations the pages call, and the game state the handlers read.
pub trait LinkEnv {
    /// `UILinkPointNavigator.ChangePoint(id)`.
    fn change_point(&mut self, point_id: i32);
    /// `UILinkPointNavigator.ChangePage(id)`.
    fn change_page(&mut self, page_id: i32);
    /// The game state the handlers downcast (`Any::downcast_mut`). The caller defines the concrete type.
    fn host(&mut self) -> &mut dyn Any;
    /// Called by the pages right after a handler, or a `change_point`/`change_page`, returns. The navigator applies the
    /// requests it queued to the page the call was made on (that page is held out of its registry while it runs, so
    /// the navigator cannot reach it otherwise). Default: nothing (the test environments need no more).
    fn settle(&mut self, _page: &mut UILinkPage) {}
}

/// `UILinkPoint.OnSpecialInteracts` (`Func<string>`).
pub type PointText = Box<dyn FnMut(&mut UILinkPoint, &mut dyn LinkEnv) -> String>;
/// An `Action` event of a page (`UpdateEvent`, `LeaveEvent`, `EnterEvent`, `TravelEvent`).
pub type PageAction = Box<dyn FnMut(&mut UILinkPage, &mut dyn LinkEnv)>;
/// A `Func<bool>` event of a page (`IsValidEvent`, `CanEnterEvent`).
pub type PageFlag = Box<dyn FnMut(&mut UILinkPage, &mut dyn LinkEnv) -> bool>;
/// A `Func<string>` event of a page (`OnSpecialInteracts`, `OnSpecialInteractsLate`).
pub type PageText = Box<dyn FnMut(&mut UILinkPage, &mut dyn LinkEnv) -> String>;
/// `ReachEndEvent` (`Action<int, int>`): the handler gets the current point and the negative end it reached.
pub type ReachEnd = Box<dyn FnMut(&mut UILinkPage, &mut dyn LinkEnv, i32, i32)>;
/// `OnPageMoveAttempt` (`Action<int>`): -1 for a swap left, 1 for a swap right.
pub type PageMove = Box<dyn FnMut(&mut UILinkPage, &mut dyn LinkEnv, i32)>;

fn take_list<F>(list: &mut Vec<F>) -> Vec<F> {
    std::mem::take(list)
}

fn put_back<F>(list: &mut Vec<F>, mut taken: Vec<F>) {
    // Subscriptions made while the list was out go after the old ones.
    taken.append(list);
    *list = taken;
}

/// `UILinkPoint` (UILinkPoint.cs 1-57): one point with its four neighbours.
pub struct UILinkPoint {
    pub id: i32,
    pub enabled: bool,
    /// `Vector2 Position` (x, y).
    pub position: (f32, f32),
    pub left: i32,
    pub right: i32,
    pub up: i32,
    pub down: i32,
    page: i32,
    special_interacts: Vec<PointText>,
}

impl UILinkPoint {
    /// `new UILinkPoint(id, enabled, left, right, up, down)`. The page is 0 and the position (0, 0), as in C#.
    pub fn new(id: i32, enabled: bool, left: i32, right: i32, up: i32, down: i32) -> Self {
        UILinkPoint {
            id,
            enabled,
            position: (0.0, 0.0),
            left,
            right,
            up,
            down,
            page: 0,
            special_interacts: Vec::new(),
        }
    }

    /// `Page` (set by `SetPage`).
    pub fn page(&self) -> i32 {
        self.page
    }

    /// `SetPage(page)`.
    pub fn set_page(&mut self, page: i32) {
        self.page = page;
    }

    /// `Unlink()`: left -3 (`EndLeft`), right -4 (`EndRight`), up -1 (`EndUp`), down -2 (`EndDown`). `enabled`, the
    /// position and the page are kept.
    pub fn unlink(&mut self) {
        self.left = END_LEFT;
        self.right = END_RIGHT;
        self.up = END_UP;
        self.down = END_DOWN;
    }

    /// `event Func<string> OnSpecialInteracts`: subscribe.
    pub fn on_special_interacts<F>(&mut self, f: F)
    where
        F: FnMut(&mut UILinkPoint, &mut dyn LinkEnv) -> String + 'static,
    {
        self.special_interacts.push(Box::new(f));
    }

    /// `SpecialInteractions()`: the last handler's text, or "" with none.
    pub fn special_interactions(&mut self, env: &mut dyn LinkEnv) -> String {
        let mut list = take_list(&mut self.special_interacts);
        let mut text = String::new();
        for h in list.iter_mut() {
            text = h(self, env);
        }
        put_back(&mut self.special_interacts, list);
        text
    }
}

/// `LinkMap`: `Dictionary<int, UILinkPoint>` with the enumeration order of C# when nothing is removed (vanilla never
/// removes a point: `grep LinkMap.Remove` is empty in pristine). The key is kept apart from the point's `id`, since
/// `UILinksInitializer` adds some points under a key that differs from their `ID`.
#[derive(Default)]
pub struct LinkMap {
    entries: Vec<(i32, UILinkPoint)>,
    index: HashMap<i32, usize>,
}

impl LinkMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains_key(&self, key: i32) -> bool {
        self.index.contains_key(&key)
    }

    pub fn get(&self, key: i32) -> Option<&UILinkPoint> {
        self.index.get(&key).map(|&i| &self.entries[i].1)
    }

    pub fn get_mut(&mut self, key: i32) -> Option<&mut UILinkPoint> {
        match self.index.get(&key) {
            Some(&i) => Some(&mut self.entries[i].1),
            None => None,
        }
    }

    /// `LinkMap.Add(key, point)`: panics on a duplicate key (C# throws `ArgumentException`).
    pub fn add(&mut self, key: i32, point: UILinkPoint) {
        assert!(!self.contains_key(key), "LinkMap.Add: duplicate key {key}");
        self.index.insert(key, self.entries.len());
        self.entries.push((key, point));
    }

    /// `LinkMap[key] = point`: replaces in place, or adds at the end.
    pub fn set(&mut self, key: i32, point: UILinkPoint) {
        match self.index.get(&key) {
            Some(&i) => self.entries[i].1 = point,
            None => self.add(key, point),
        }
    }

    /// The keys and points in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (i32, &UILinkPoint)> {
        self.entries.iter().map(|(k, p)| (*k, p))
    }

    /// The keys and points in insertion order, points mutable (the navigator sets each point's page with it).
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (i32, &mut UILinkPoint)> {
        self.entries.iter_mut().map(|(k, p)| (*k, p))
    }
}

impl IndexMut<i32> for LinkMap {
    fn index_mut(&mut self, key: i32) -> &mut UILinkPoint {
        match self.get_mut(key) {
            Some(p) => p,
            None => panic!("KeyNotFoundException: LinkMap has no key {key}"),
        }
    }
}

impl Index<i32> for LinkMap {
    type Output = UILinkPoint;

    fn index(&self, key: i32) -> &UILinkPoint {
        match self.get(key) {
            Some(p) => p,
            None => panic!("KeyNotFoundException: LinkMap has no key {key}"),
        }
    }
}

/// `UILinkPage` (UILinkPage.cs 1-169): a page of points with its events and its neighbour pages.
pub struct UILinkPage {
    pub id: i32,
    /// `PageOnLeft` (-1 by default).
    pub page_on_left: i32,
    /// `PageOnRight` (-1 by default).
    pub page_on_right: i32,
    pub default_point: i32,
    pub current_point: i32,
    pub link_map: LinkMap,
    update_event: Vec<PageAction>,
    leave_event: Vec<PageAction>,
    enter_event: Vec<PageAction>,
    travel_event: Vec<PageAction>,
    is_valid_event: Vec<PageFlag>,
    can_enter_event: Vec<PageFlag>,
    reach_end_event: Vec<ReachEnd>,
    page_move_attempt: Vec<PageMove>,
    special_interacts: Vec<PageText>,
    special_interacts_late: Vec<PageText>,
}

impl Default for UILinkPage {
    /// `new UILinkPage()`: ID 0.
    fn default() -> Self {
        Self::with_id(0)
    }
}

impl UILinkPage {
    /// `new UILinkPage()` with `ID` 0.
    pub fn new() -> Self {
        Self::default()
    }

    /// `new UILinkPage(id)`.
    pub fn with_id(id: i32) -> Self {
        UILinkPage {
            id,
            page_on_left: -1,
            page_on_right: -1,
            default_point: 0,
            current_point: 0,
            link_map: LinkMap::new(),
            update_event: Vec::new(),
            leave_event: Vec::new(),
            enter_event: Vec::new(),
            travel_event: Vec::new(),
            is_valid_event: Vec::new(),
            can_enter_event: Vec::new(),
            reach_end_event: Vec::new(),
            page_move_attempt: Vec::new(),
            special_interacts: Vec::new(),
            special_interacts_late: Vec::new(),
        }
    }

    /// `event Action UpdateEvent`: subscribe.
    pub fn on_update<F>(&mut self, f: F)
    where
        F: FnMut(&mut UILinkPage, &mut dyn LinkEnv) + 'static,
    {
        self.update_event.push(Box::new(f));
    }

    /// `event Action LeaveEvent`: subscribe.
    pub fn on_leave<F>(&mut self, f: F)
    where
        F: FnMut(&mut UILinkPage, &mut dyn LinkEnv) + 'static,
    {
        self.leave_event.push(Box::new(f));
    }

    /// `event Action EnterEvent`: subscribe.
    pub fn on_enter<F>(&mut self, f: F)
    where
        F: FnMut(&mut UILinkPage, &mut dyn LinkEnv) + 'static,
    {
        self.enter_event.push(Box::new(f));
    }

    /// `event Action TravelEvent`: subscribe. It runs after a point change, and after a reached end only when a
    /// `ReachEndEvent` handler exists (see `travel`).
    pub fn on_travel<F>(&mut self, f: F)
    where
        F: FnMut(&mut UILinkPage, &mut dyn LinkEnv) + 'static,
    {
        self.travel_event.push(Box::new(f));
    }

    /// `event Func<bool> IsValidEvent`: subscribe.
    pub fn on_is_valid<F>(&mut self, f: F)
    where
        F: FnMut(&mut UILinkPage, &mut dyn LinkEnv) -> bool + 'static,
    {
        self.is_valid_event.push(Box::new(f));
    }

    /// `event Func<bool> CanEnterEvent`: subscribe.
    pub fn on_can_enter<F>(&mut self, f: F)
    where
        F: FnMut(&mut UILinkPage, &mut dyn LinkEnv) -> bool + 'static,
    {
        self.can_enter_event.push(Box::new(f));
    }

    /// `event Action<int, int> ReachEndEvent`: subscribe.
    pub fn on_reach_end<F>(&mut self, f: F)
    where
        F: FnMut(&mut UILinkPage, &mut dyn LinkEnv, i32, i32) + 'static,
    {
        self.reach_end_event.push(Box::new(f));
    }

    /// `event Action<int> OnPageMoveAttempt`: subscribe.
    pub fn on_page_move_attempt<F>(&mut self, f: F)
    where
        F: FnMut(&mut UILinkPage, &mut dyn LinkEnv, i32) + 'static,
    {
        self.page_move_attempt.push(Box::new(f));
    }

    /// `event Func<string> OnSpecialInteracts`: subscribe.
    pub fn on_special_interacts<F>(&mut self, f: F)
    where
        F: FnMut(&mut UILinkPage, &mut dyn LinkEnv) -> String + 'static,
    {
        self.special_interacts.push(Box::new(f));
    }

    /// `event Func<string> OnSpecialInteractsLate`: subscribe.
    pub fn on_special_interacts_late<F>(&mut self, f: F)
    where
        F: FnMut(&mut UILinkPage, &mut dyn LinkEnv) -> String + 'static,
    {
        self.special_interacts_late.push(Box::new(f));
    }

    /// `Update()`: every `UpdateEvent` handler, in order.
    pub fn update(&mut self, env: &mut dyn LinkEnv) {
        let mut list = take_list(&mut self.update_event);
        for h in list.iter_mut() {
            h(self, env);
            env.settle(self);
        }
        put_back(&mut self.update_event, list);
    }

    /// `Leave()`: every `LeaveEvent` handler, in order.
    pub fn leave(&mut self, env: &mut dyn LinkEnv) {
        let mut list = take_list(&mut self.leave_event);
        for h in list.iter_mut() {
            h(self, env);
            env.settle(self);
        }
        put_back(&mut self.leave_event, list);
    }

    /// `Enter()`: every `EnterEvent` handler, in order.
    pub fn enter(&mut self, env: &mut dyn LinkEnv) {
        let mut list = take_list(&mut self.enter_event);
        for h in list.iter_mut() {
            h(self, env);
            env.settle(self);
        }
        put_back(&mut self.enter_event, list);
    }

    /// `IsValid()`: the last `IsValidEvent` handler's value, true with none.
    pub fn is_valid(&mut self, env: &mut dyn LinkEnv) -> bool {
        let mut list = take_list(&mut self.is_valid_event);
        let mut value = true;
        for h in list.iter_mut() {
            value = h(self, env);
            env.settle(self);
        }
        put_back(&mut self.is_valid_event, list);
        value
    }

    /// `CanEnter()`: the last `CanEnterEvent` handler's value, true with none.
    pub fn can_enter(&mut self, env: &mut dyn LinkEnv) -> bool {
        let mut list = take_list(&mut self.can_enter_event);
        let mut value = true;
        for h in list.iter_mut() {
            value = h(self, env);
            env.settle(self);
        }
        put_back(&mut self.can_enter_event, list);
        value
    }

    /// `TravelUp()`: `Travel(LinkMap[CurrentPoint].Up)`.
    pub fn travel_up(&mut self, env: &mut dyn LinkEnv) {
        let next = self.current_link().up;
        self.travel(next, env);
    }

    /// `TravelDown()`: `Travel(LinkMap[CurrentPoint].Down)`.
    pub fn travel_down(&mut self, env: &mut dyn LinkEnv) {
        let next = self.current_link().down;
        self.travel(next, env);
    }

    /// `TravelLeft()`: `Travel(LinkMap[CurrentPoint].Left)`.
    pub fn travel_left(&mut self, env: &mut dyn LinkEnv) {
        let next = self.current_link().left;
        self.travel(next, env);
    }

    /// `TravelRight()`: `Travel(LinkMap[CurrentPoint].Right)`.
    pub fn travel_right(&mut self, env: &mut dyn LinkEnv) {
        let next = self.current_link().right;
        self.travel(next, env);
    }

    /// `SwapPageLeft()`: `OnPageMoveAttempt(-1)` (when subscribed), then `ChangePage(PageOnLeft)`.
    pub fn swap_page_left(&mut self, env: &mut dyn LinkEnv) {
        self.run_page_move(-1, env);
        env.change_page(self.page_on_left);
        env.settle(self);
    }

    /// `SwapPageRight()`: `OnPageMoveAttempt(1)` (when subscribed), then `ChangePage(PageOnRight)`.
    pub fn swap_page_right(&mut self, env: &mut dyn LinkEnv) {
        self.run_page_move(1, env);
        env.change_page(self.page_on_right);
        env.settle(self);
    }

    /// `SpecialInteractions()` (page): the last `OnSpecialInteracts` handler's text, or "".
    pub fn special_interactions(&mut self, env: &mut dyn LinkEnv) -> String {
        let mut list = take_list(&mut self.special_interacts);
        let mut text = String::new();
        for h in list.iter_mut() {
            text = h(self, env);
            env.settle(self);
        }
        put_back(&mut self.special_interacts, list);
        text
    }

    /// `SpecialInteractionsLate()`: the last `OnSpecialInteractsLate` handler's text, or "".
    pub fn special_interactions_late(&mut self, env: &mut dyn LinkEnv) -> String {
        let mut list = take_list(&mut self.special_interacts_late);
        let mut text = String::new();
        for h in list.iter_mut() {
            text = h(self, env);
            env.settle(self);
        }
        put_back(&mut self.special_interacts_late, list);
        text
    }

    fn current_link(&self) -> &UILinkPoint {
        &self.link_map[self.current_point]
    }

    fn run_page_move(&mut self, direction: i32, env: &mut dyn LinkEnv) {
        let mut list = take_list(&mut self.page_move_attempt);
        for h in list.iter_mut() {
            h(self, env, direction);
            env.settle(self);
        }
        put_back(&mut self.page_move_attempt, list);
    }

    fn run_travel(&mut self, env: &mut dyn LinkEnv) {
        let mut list = take_list(&mut self.travel_event);
        for h in list.iter_mut() {
            h(self, env);
            env.settle(self);
        }
        put_back(&mut self.travel_event, list);
    }

    /// `Travel(next)`. A negative `next` is an end: with a `ReachEndEvent` subscriber, the handler runs with
    /// (CurrentPoint, next) and then `TravelEvent` runs; with none, nothing runs at all (not even `TravelEvent`), as in
    /// vanilla. A non-negative `next` is a point change: `ChangePoint(next)`, then `TravelEvent`.
    fn travel(&mut self, next: i32, env: &mut dyn LinkEnv) {
        if next < 0 {
            if !self.reach_end_event.is_empty() {
                let current = self.current_point;
                let mut list = take_list(&mut self.reach_end_event);
                for h in list.iter_mut() {
                    h(self, env, current, next);
                    env.settle(self);
                }
                put_back(&mut self.reach_end_event, list);
                self.run_travel(env);
            }
        } else {
            env.change_point(next);
            env.settle(self);
            self.run_travel(env);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamepad_ids_gen::{page, point};
    use std::cell::RefCell;
    use std::rc::Rc;

    /// A test environment: the navigator calls are logged, the host is a plain counter.
    #[derive(Default)]
    struct TestEnv {
        log: Vec<String>,
        host: u32,
    }

    impl LinkEnv for TestEnv {
        fn change_point(&mut self, point_id: i32) {
            self.log.push(format!("point {point_id}"));
        }
        fn change_page(&mut self, page_id: i32) {
            self.log.push(format!("page {page_id}"));
        }
        fn host(&mut self) -> &mut dyn Any {
            &mut self.host
        }
    }

    fn point4(id: i32, left: i32, right: i32, up: i32, down: i32) -> UILinkPoint {
        UILinkPoint::new(id, true, left, right, up, down)
    }

    /// The C# source under `pristine/`, if this checkout has it (skipped when absent, the 9a1 pattern).
    fn pristine_ids(file: &str) -> Option<Vec<(String, i32)>> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../pristine/Terraria/UI/Gamepad/");
        let text = std::fs::read_to_string(format!("{path}{file}")).ok()?;
        let mut out = Vec::new();
        for line in text.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("public const int ") {
                let (name, value) = rest.trim_end_matches(';').split_once(" = ").unwrap();
                out.push((name.to_string(), value.parse().unwrap()));
            }
        }
        Some(out)
    }

    #[test]
    fn id_tables_equal_pristine() {
        let Some(points) = pristine_ids("GamepadPointID.cs") else {
            eprintln!("pristine/ absent: skipped");
            return;
        };
        let Some(pages) = pristine_ids("GamepadPageID.cs") else {
            eprintln!("pristine/ absent: skipped");
            return;
        };
        assert_eq!(points.len(), point::ALL.len());
        for ((name, value), (gen_name, gen_value)) in points.iter().zip(point::ALL) {
            assert_eq!((name.as_str(), *value), (*gen_name, *gen_value));
        }
        assert_eq!(pages.len(), page::ALL.len());
        for ((name, value), (gen_name, gen_value)) in pages.iter().zip(page::ALL) {
            assert_eq!((name.as_str(), *value), (*gen_name, *gen_value));
        }
        assert_eq!(point::END_LEFT, -3);
        assert_eq!(page::MAIN_MENU, 1000);
    }

    #[test]
    fn point_unlink_and_neighbours() {
        let mut p = UILinkPoint::new(7, false, 1, 2, 3, 4);
        assert_eq!((p.id, p.enabled, p.left, p.right, p.up, p.down), (7, false, 1, 2, 3, 4));
        assert_eq!(p.position, (0.0, 0.0));
        p.set_page(5);
        p.position = (1.5, -2.0);
        p.unlink();
        assert_eq!((p.left, p.right, p.up, p.down), (-3, -4, -1, -2));
        // Unlink keeps the enabled flag, the position and the page.
        assert!(!p.enabled);
        assert_eq!(p.position, (1.5, -2.0));
        assert_eq!(p.page(), 5);
    }

    #[test]
    fn point_special_interactions_last_wins() {
        let mut env = TestEnv::default();
        let mut p = point4(1, 0, 0, 0, 0);
        assert_eq!(p.special_interactions(&mut env), "");
        p.on_special_interacts(|_, _| "first".to_string());
        p.on_special_interacts(|pt, env| {
            let h = env.host().downcast_mut::<u32>().unwrap();
            *h += 1;
            format!("second {}", pt.id)
        });
        assert_eq!(p.special_interactions(&mut env), "second 1");
        assert_eq!(env.host, 1);
    }

    #[test]
    fn link_map_order_and_keys() {
        let mut m = LinkMap::new();
        m.add(9, point4(3, 0, 0, 0, 0));
        m.add(2, point4(2, 0, 0, 0, 0));
        m.set(9, point4(4, 0, 0, 0, 0));
        assert_eq!(m.len(), 2);
        let keys: Vec<i32> = m.iter().map(|(k, _)| k).collect();
        assert_eq!(keys, vec![9, 2]);
        // The key is kept apart from the point's id.
        assert_eq!(m[9].id, 4);
        assert!(m.get(3).is_none());
        m.get_mut(2).unwrap().up = 8;
        assert_eq!(m[2].up, 8);
    }

    #[test]
    #[should_panic(expected = "duplicate key")]
    fn link_map_add_duplicate_panics() {
        let mut m = LinkMap::new();
        m.add(1, point4(1, 0, 0, 0, 0));
        m.add(1, point4(1, 0, 0, 0, 0));
    }

    #[test]
    fn travel_to_point_calls_change_point_then_travel_event() {
        let mut env = TestEnv::default();
        let mut page = UILinkPage::with_id(10);
        page.link_map.add(0, point4(0, -3, 5, -1, 0));
        page.link_map.add(5, point4(5, 0, 0, 0, 0));
        page.current_point = 0;
        let travelled = Rc::new(RefCell::new(0));
        let t = travelled.clone();
        page.on_travel(move |_, _| *t.borrow_mut() += 1);
        page.travel_right(&mut env);
        assert_eq!(env.log, vec!["point 5"]);
        assert_eq!(*travelled.borrow(), 1);
    }

    #[test]
    fn travel_to_end_without_reach_end_runs_nothing() {
        // C#: TravelEvent runs only inside the ReachEndEvent branch, so no subscriber means no travel either.
        let mut env = TestEnv::default();
        let mut page = UILinkPage::with_id(10);
        page.link_map.add(0, point4(0, -3, 5, -1, 0));
        let travelled = Rc::new(RefCell::new(0));
        let t = travelled.clone();
        page.on_travel(move |_, _| *t.borrow_mut() += 1);
        page.travel_up(&mut env);
        page.travel_left(&mut env);
        assert!(env.log.is_empty());
        assert_eq!(*travelled.borrow(), 0);
    }

    #[test]
    fn travel_to_end_with_reach_end_gets_point_and_end() {
        let mut env = TestEnv::default();
        let mut page = UILinkPage::with_id(10);
        page.link_map.add(4, point4(4, -3, -4, -1, -2));
        page.current_point = 4;
        let seen = Rc::new(RefCell::new(Vec::new()));
        let s = seen.clone();
        page.on_reach_end(move |_, _, cur, next| s.borrow_mut().push((cur, next)));
        let travelled = Rc::new(RefCell::new(0));
        let t = travelled.clone();
        page.on_travel(move |_, _| *t.borrow_mut() += 1);
        page.travel_up(&mut env);
        page.travel_left(&mut env);
        page.travel_down(&mut env);
        page.travel_right(&mut env);
        assert_eq!(*seen.borrow(), vec![(4, -1), (4, -3), (4, -2), (4, -4)]);
        assert_eq!(*travelled.borrow(), 4);
        assert!(env.log.is_empty());
    }

    #[test]
    #[should_panic(expected = "KeyNotFoundException")]
    fn travel_from_missing_point_panics() {
        let mut env = TestEnv::default();
        let mut page = UILinkPage::with_id(1);
        page.current_point = 99;
        page.travel_up(&mut env);
    }

    #[test]
    fn page_defaults_and_swaps() {
        let mut env = TestEnv::default();
        let mut page = UILinkPage::new();
        assert_eq!((page.id, page.page_on_left, page.page_on_right), (0, -1, -1));
        assert_eq!((page.default_point, page.current_point), (0, 0));
        page.page_on_left = 3;
        page.page_on_right = 7;
        let moves = Rc::new(RefCell::new(Vec::new()));
        let m = moves.clone();
        page.on_page_move_attempt(move |_, _, d| m.borrow_mut().push(d));
        page.swap_page_left(&mut env);
        page.swap_page_right(&mut env);
        assert_eq!(*moves.borrow(), vec![-1, 1]);
        assert_eq!(env.log, vec!["page 3", "page 7"]);
    }

    #[test]
    fn update_enter_leave_run_in_order_and_flags_default() {
        let mut env = TestEnv::default();
        let mut page = UILinkPage::with_id(2);
        assert!(page.is_valid(&mut env));
        assert!(page.can_enter(&mut env));
        let log = Rc::new(RefCell::new(Vec::new()));
        for tag in ["a", "b"] {
            let l = log.clone();
            page.on_update(move |_, _| l.borrow_mut().push(format!("update {tag}")));
        }
        let l = log.clone();
        page.on_enter(move |_, _| l.borrow_mut().push("enter".to_string()));
        let l = log.clone();
        page.on_leave(move |_, _| l.borrow_mut().push("leave".to_string()));
        page.update(&mut env);
        page.enter(&mut env);
        page.leave(&mut env);
        assert_eq!(*log.borrow(), vec!["update a", "update b", "enter", "leave"]);
    }

    #[test]
    fn update_rewrites_link_map_through_page_argument() {
        let mut env = TestEnv::default();
        let mut page = UILinkPage::with_id(2);
        page.link_map.add(5, point4(5, 0, 0, 0, 0));
        page.on_update(|pg, env| {
            let h = env.host().downcast_mut::<u32>().unwrap();
            *h += 10;
            pg.link_map[5].up = -1;
        });
        page.update(&mut env);
        assert_eq!(page.link_map[5].up, -1);
        assert_eq!(env.host, 10);
    }

    #[test]
    fn func_events_return_the_last_handler() {
        let mut env = TestEnv::default();
        let mut page = UILinkPage::with_id(2);
        page.on_is_valid(|_, _| false);
        page.on_is_valid(|_, _| true);
        page.on_can_enter(|_, _| false);
        assert!(page.is_valid(&mut env));
        assert!(!page.can_enter(&mut env));
        page.on_special_interacts(|_, _| "x".to_string());
        page.on_special_interacts_late(|_, _| "late".to_string());
        assert_eq!(page.special_interactions(&mut env), "x");
        assert_eq!(page.special_interactions_late(&mut env), "late");
    }

    #[test]
    fn unlink_point_then_travel_ends() {
        let mut env = TestEnv::default();
        let mut page = UILinkPage::with_id(1);
        page.link_map.add(0, point4(0, 3, 4, 5, 6));
        page.link_map[0].unlink();
        let ends = Rc::new(RefCell::new(Vec::new()));
        let e = ends.clone();
        page.on_reach_end(move |_, _, _, next| e.borrow_mut().push(next));
        page.travel_left(&mut env);
        page.travel_up(&mut env);
        assert_eq!(*ends.borrow(), vec![-3, -1]);
        assert!(env.log.is_empty());
    }
}
