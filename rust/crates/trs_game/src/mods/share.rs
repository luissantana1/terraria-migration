//! Plan 82, 14i: how much of the time each mod's own code takes. Measured only when asked (`trs_host --ticks`).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Share {
    pub on: Cell<bool>,
    /// By where the function lies: the mod's name and its own, the time, and how often it was called.
    all: RefCell<HashMap<usize, (String, String, Duration, u64)>>,
    /// What calls inside the running one have taken: a mod that is called while another waits counts by itself.
    inner: Cell<Duration>,
}
impl Share {
    #[inline]
    pub fn begin(&self) -> Option<(Instant, Duration)> {
        self.on.get().then(|| (Instant::now(), self.inner.take()))
    }
    #[inline]
    pub fn end(&self, place: usize, names: impl FnOnce() -> (String, String), began: Option<(Instant, Duration)>) {
        let Some((at, before)) = began else { return };
        let whole = at.elapsed();
        let own = whole.saturating_sub(self.inner.get());
        self.inner.set(before + whole);
        let mut all = self.all.borrow_mut();
        let a = all.entry(place).or_insert_with(|| {
            let (of, name) = names();
            (of, name, Duration::ZERO, 0)
        });
        a.2 += own;
        a.3 += 1;
    }
    /// Of a tick, the milliseconds and the calls: one line for each mod, then the functions that take the most.
    pub fn lines(&self, ticks: u64) -> Vec<String> {
        let n = ticks.max(1) as f64;
        let line = |what: &str, of: &str, (t, c): (Duration, u64)| format!("[{what}] {of:40} {:7.3} ms a tick, {:7.1} calls", t.as_secs_f64() * 1e3 / n, c as f64 / n);
        let all = self.all.borrow();
        let mut mods: BTreeMap<&str, (Duration, u64)> = BTreeMap::new();
        for (of, _, t, c) in all.values() {
            let m = mods.entry(of).or_default();
            *m = (m.0 + *t, m.1 + c);
        }
        let mut lines: Vec<_> = mods.iter().map(|(of, v)| line("MOD", of, *v)).collect();
        let mut each: Vec<_> = all.values().map(|(of, name, t, c)| (format!("{of}:{name}"), (*t, *c))).collect();
        each.sort_by_key(|f| std::cmp::Reverse(f.1 .0));
        lines.extend(each.iter().take(20).map(|(name, v)| line("FUNCTION", name, *v)));
        lines
    }
}
