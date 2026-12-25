//! A connection inside one program. Its time are the ticks of the test, so a run repeats exactly.

use crate::{Connection, Message};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

/// The ticks that have passed, shared by all connections of a test.
#[derive(Clone, Default)]
pub struct Clock(Rc<Cell<u64>>);

impl Clock {
    pub fn tick(&self) {
        self.0.set(self.0.get() + 1);
    }
    pub fn now(&self) -> u64 {
        self.0.get()
    }
}

/// How bad the line is: every message takes `delay` ticks and up to `jitter` more. The order stays, as on every real line of this kind.
#[derive(Clone, Copy, Default)]
pub struct Line {
    pub delay: u64,
    pub jitter: u64,
    pub seed: u64,
    pub local: bool,
}

/// One direction.
struct Way {
    /// When it arrives, and what; none: the end.
    under_way: RefCell<VecDeque<(u64, Option<Message>)>>,
    dice: Cell<u64>,
    closed: Cell<bool>,
}

impl Way {
    fn new(seed: u64) -> Rc<Way> {
        Rc::new(Way { under_way: Default::default(), dice: Cell::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1), closed: Cell::new(false) })
    }
    fn put(&self, clock: &Clock, line: &Line, m: Option<Message>) {
        let mut d = self.dice.get();
        d ^= d << 13;
        d ^= d >> 7;
        d ^= d << 17;
        self.dice.set(d);
        let mut all = self.under_way.borrow_mut();
        let at = clock.now() + line.delay + (d >> 16) % (line.jitter + 1);
        let at = all.back().map_or(at, |l| l.0.max(at));
        all.push_back((at, m));
    }
}

pub struct Memory {
    clock: Clock,
    line: Line,
    out: Rc<Way>,
    inward: Rc<Way>,
    cut: Rc<Cell<bool>>,
}

/// The switch that ends a connection the hard way: what is under way is lost, both ends notice.
pub struct Cutter(Rc<Cell<bool>>);

impl Cutter {
    pub fn cut(&self) {
        self.0.set(true);
    }
}

pub fn pair(clock: &Clock, line: Line) -> (Memory, Memory, Cutter) {
    let (a, b, cut) = (Way::new(line.seed.wrapping_add(1)), Way::new(line.seed.wrapping_add(2)), Rc::new(Cell::new(false)));
    let end = |out: &Rc<Way>, inward: &Rc<Way>| Memory { clock: clock.clone(), line, out: out.clone(), inward: inward.clone(), cut: cut.clone() };
    (end(&a, &b), end(&b, &a), Cutter(cut.clone()))
}

impl Connection for Memory {
    fn send(&mut self, m: &Message) {
        if !self.cut.get() && !self.out.closed.get() {
            self.out.put(&self.clock, &self.line, Some(m.clone()));
        }
    }
    fn receive(&mut self) -> Option<Message> {
        if self.cut.get() {
            return None;
        }
        let mut all = self.inward.under_way.borrow_mut();
        // The end stays in front: nothing comes after it.
        if all.front().is_some_and(|m| m.0 <= self.clock.now() && m.1.is_some()) { all.pop_front().and_then(|m| m.1) } else { None }
    }
    fn is_open(&self) -> bool {
        let ended = self.inward.under_way.borrow().front().is_some_and(|m| m.0 <= self.clock.now() && m.1.is_none());
        !self.cut.get() && !ended && !self.out.closed.get()
    }
    fn close(&mut self) {
        if !self.out.closed.replace(true) {
            self.out.put(&self.clock, &self.line, None);
        }
    }
    fn is_local(&self) -> bool {
        self.line.local
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(b: u8) -> Message {
        vec![3, 0, b].into()
    }

    #[test]
    fn a_message_takes_its_time_and_keeps_its_place() {
        let clock = Clock::default();
        let (mut a, mut b, _) = pair(&clock, Line { delay: 3, jitter: 5, seed: 7, local: false });
        (0..50).for_each(|i| a.send(&m(i)));
        let mut got = vec![];
        for _ in 0..3 {
            assert!(b.receive().is_none());
            clock.tick();
        }
        for _ in 0..6 {
            got.extend(std::iter::from_fn(|| b.receive()).map(|x| x[2]));
            clock.tick();
        }
        assert_eq!(got, (0..50).collect::<Vec<u8>>());
    }

    #[test]
    fn what_was_sent_before_the_end_arrives() {
        let clock = Clock::default();
        let (mut a, mut b, _) = pair(&clock, Line { delay: 1, ..Default::default() });
        a.send(&m(1));
        drop(a);
        assert!(b.is_open());
        clock.tick();
        assert!(b.is_open() && b.receive().is_some());
        assert!(!b.is_open() && b.receive().is_none());
    }

    #[test]
    fn a_cut_loses_what_is_under_way() {
        let clock = Clock::default();
        let (mut a, mut b, cutter) = pair(&clock, Line { delay: 2, ..Default::default() });
        a.send(&m(1));
        cutter.cut();
        (0..5).for_each(|_| clock.tick());
        assert!(!a.is_open() && !b.is_open() && b.receive().is_none());
    }
}
