//! `GenerationProgress`: what the world creation screen shows.

use crate::rt::Var;

#[derive(Default)]
pub struct Progress {
    /// The text as its localisation key: the client looks it up in the player's language.
    pub message: Var<String>,
    pub value: Var<f64>,
    pub weight: Var<f64>,
    pub done: Var<f64>,
    pub total: Var<f64>,
}

impl Progress {
    pub fn start(&self, weight: f64) {
        self.weight.set(weight);
        self.value.set(0.0);
    }
    pub fn end(&self) {
        self.done.set(self.done.get() + self.weight.get());
        self.weight.set(0.0);
        self.value.set(0.0);
    }
    pub fn set_f64(&self, value: f64) {
        self.value.set(value.clamp(0.0, 1.0));
    }
    pub fn set_f64_f64_f64(&self, value: f64, min: f64, max: f64) {
        self.set_f64(min + value * (max - min));
    }
    pub fn text(&self, key: &str) {
        self.message.set(key.to_string());
    }
    /// The share of the whole generation that is done, 0 to 1.
    pub fn overall(&self) -> f64 {
        let t = self.total.get();
        if t == 0.0 { 0.0 } else { (self.done.get() + self.value.get() * self.weight.get()) / t }
    }
}
