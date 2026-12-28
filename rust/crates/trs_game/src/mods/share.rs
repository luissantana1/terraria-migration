//! Plan 82, 14i: how much of the time each mod's own code takes. Measured only when asked (`trs_host --ticks`).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Share {
    pub on: Cell<bool>,
    /// By the mod's name: the time, and how often it was called.
    all: RefCell<BTreeMap<String, (Duration, u64)>>,
    /// What calls inside the running one have taken: a mod that is called while another waits counts by itself.
    inner: Cell<Duration>,
}
impl Share {
    #[inline]
    pub fn begin(&self) -> Option<(Instant, Duration)> {
        self.on.get().then(|| (Instant::now(), self.inner.take()))
    }
    #[inline]
    pub fn end(&self, of: &str, began: Option<(Instant, Duration)>) {
        let Some((at, before)) = began else { return };
        let whole = at.elapsed();
        let own = whole.saturating_sub(self.inner.get());
        self.inner.set(before + whole);
        let mut all = self.all.borrow_mut();
        if !all.contains_key(of) {
            all.insert(of.to_string(), Default::default());
        }
        let a = all.get_mut(of).unwrap();
        *a = (a.0 + own, a.1 + 1);
    }
    /// One line for each mod: of a tick, the milliseconds and the calls.
    pub fn lines(&self, ticks: u64) -> Vec<String> {
        let n = ticks.max(1) as f64;
        self.all.borrow().iter().map(|(of, (t, c))| format!("[MOD] {of:20} {:7.3} ms a tick, {:7.1} calls", t.as_secs_f64() * 1e3 / n, *c as f64 / n)).collect()
    }
}
