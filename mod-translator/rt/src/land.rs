//! What biomes, mounts and townspeople ask for besides.

use crate::*;
use std::cell::RefCell;
use std::rc::Rc;

/// `Terraria.Utilities.WeightedRandom`: one of several, some more often than others.
#[derive(Clone)]
pub struct Weighted<T>(Rc<RefCell<Vec<(T, f64)>>>);
impl<T> Default for Weighted<T> { fn default() -> Self { Weighted(Rc::new(RefCell::new(vec![]))) } }
impl<T: Clone + Default> Weighted<T> {
    pub fn new() -> Self { Self::default() }
    pub fn add(&self, v: T, weight: f64) { self.0.borrow_mut().push((v, weight)) }
    /// Of nothing: nothing, as C#'s `default`.
    pub fn one(&self) -> T {
        let all = self.0.borrow();
        let mut at = next_double() * all.iter().map(|a| a.1).sum::<f64>();
        for (v, w) in all.iter() {
            if at < *w { return v.clone() }
            at -= w;
        }
        all.last().map(|a| a.0.clone()).unwrap_or_default()
    }
}
