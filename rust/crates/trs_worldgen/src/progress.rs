//! `GenerationProgress`: what the world creation screen shows.

use crate::rt::Var;
use std::cell::OnceCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// The progress as another thread sees it, and that thread's wish to stop.
#[derive(Default)]
pub struct Watch {
    message: Mutex<String>,
    /// Bits of the shares done, 0 to 1: of the pass and of the whole generation.
    value: AtomicU64,
    overall: AtomicU64,
    /// The generation ends before the next pass.
    pub stop: AtomicBool,
}

impl Watch {
    /// What is done after the generation (the mods' own places): a text as it stands, and its share.
    pub fn after(&self, text: String, share: f64) {
        *self.message.lock().unwrap() = text;
        self.value.store(share.to_bits(), Relaxed);
        self.overall.store(share.to_bits(), Relaxed);
    }
    /// The text's localisation key, the pass's share and the whole's.
    pub fn now(&self) -> (String, f64, f64) {
        let share = |a: &AtomicU64| f64::from_bits(a.load(Relaxed));
        (self.message.lock().unwrap().clone(), share(&self.value), share(&self.overall))
    }
}

#[derive(Default)]
pub struct Progress {
    /// The text as its localisation key: the client looks it up in the player's language.
    pub message: Var<String>,
    pub value: Var<f64>,
    pub weight: Var<f64>,
    pub done: Var<f64>,
    pub total: Var<f64>,
    pub watch: OnceCell<Arc<Watch>>,
}

impl Progress {
    pub fn start(&self, weight: f64) {
        self.weight.set(weight);
        self.set_f64(0.0);
    }
    pub fn end(&self) {
        self.done.set(self.done.get() + self.weight.get());
        self.weight.set(0.0);
        self.set_f64(0.0);
    }
    pub fn set_f64(&self, value: f64) {
        self.value.set(value.clamp(0.0, 1.0));
        if let Some(w) = self.watch.get() {
            w.value.store(self.value.get().to_bits(), Relaxed);
            w.overall.store(self.overall().to_bits(), Relaxed);
        }
    }
    pub fn set_f64_f64_f64(&self, value: f64, min: f64, max: f64) {
        self.set_f64(min + value * (max - min));
    }
    pub fn text(&self, key: &str) {
        self.message.set(key.to_string());
        if let Some(w) = self.watch.get() {
            *w.message.lock().unwrap() = key.to_string();
        }
    }
    /// The share of the whole generation that is done, 0 to 1.
    pub fn overall(&self) -> f64 {
        let t = self.total.get();
        if t == 0.0 { 0.0 } else { (self.done.get() + self.value.get() * self.weight.get()) / t }
    }
}
