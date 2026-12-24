//! What the translated passes stand on: C#'s variables, arrays, objects and conversions, with C#'s meaning.
//!
//! C# passes references around freely, and an argument can change what a later argument reads. So everything a pass can reach is a [`Var`] behind a
//! shared reference: `&Gen` is never `&mut`, reads and writes happen exactly where the C# text has them, and no borrow can be held across a call.
//! One generator runs on one thread: nothing here is `Sync`.

use std::cell::UnsafeCell;
use std::ops::Deref;
use std::rc::Rc;

/// A C# variable that lives in an object, an array or a static field.
pub struct Var<T>(UnsafeCell<T>);

impl<T: Clone> Var<T> {
    pub const fn new(v: T) -> Self {
        Var(UnsafeCell::new(v))
    }
    #[inline(always)]
    pub fn get(&self) -> T {
        // SAFETY: `Var` is not `Sync`. The shared borrow lasts for the clone only, and the `Clone` of the types stored here (plain values, `Rc`
        // handles, strings, options) never runs code that could write a `Var`.
        unsafe { (*self.0.get()).clone() }
    }
    #[inline(always)]
    pub fn set(&self, v: T) {
        // The old value is dropped after the write: its drop could free objects whose fields hold other variables.
        // SAFETY: as in `get`; no reference into the cell is alive (see `r`).
        let old = unsafe { std::mem::replace(&mut *self.0.get(), v) };
        drop(old);
    }
    /// The value in place, for `static[index]` without touching a reference count.
    ///
    /// # Safety
    /// The variable must not be written while the reference is alive. The translator uses it only for a static array or list whose index expression
    /// calls nothing.
    #[inline(always)]
    pub unsafe fn r(&self) -> &T {
        &*self.0.get()
    }
}

impl<T: Default + Clone> Default for Var<T> {
    fn default() -> Self {
        Var::new(T::default())
    }
}

#[cold]
#[inline(never)]
fn null() -> ! {
    panic!("NullReferenceException")
}

#[cold]
#[inline(never)]
fn out_of_range(i: usize, n: usize) -> ! {
    panic!("IndexOutOfRangeException: {} of {n}", i as i64)
}

/// `T[]`: a shared reference, null by default.
pub struct Arr<T>(Option<Rc<[Var<T>]>>);

impl<T> Clone for Arr<T> {
    fn clone(&self) -> Self {
        Arr(self.0.clone())
    }
}
impl<T> Default for Arr<T> {
    fn default() -> Self {
        Arr(None)
    }
}

impl<T: Clone> Arr<T> {
    pub fn from_vec(v: Vec<T>) -> Self {
        Arr(Some(v.into_iter().map(Var::new).collect()))
    }
    #[inline(always)]
    pub fn at(&self, i: usize) -> &Var<T> {
        let Some(a) = &self.0 else { null() };
        match a.get(i) {
            Some(v) => v,
            None => out_of_range(i, a.len()),
        }
    }
    pub fn len(&self) -> i32 {
        match &self.0 {
            Some(a) => a.len() as i32,
            None => null(),
        }
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
    pub fn same(&self, o: &Self) -> bool {
        match (&self.0, &o.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
    pub(crate) fn address(&self) -> usize {
        self.0.as_ref().map_or(0, |a| Rc::as_ptr(a) as *const u8 as usize)
    }
}
impl<T: Clone + Default> Arr<T> {
    pub fn new(n: i32) -> Self {
        assert!(n >= 0, "OverflowException: array of {n}");
        Arr(Some((0..n).map(|_| Var::default()).collect()))
    }
}

/// A reference to an object of a C# class, null by default.
pub struct Ref<T>(Option<Rc<T>>);

impl<T> Clone for Ref<T> {
    fn clone(&self) -> Self {
        Ref(self.0.clone())
    }
}
impl<T> Default for Ref<T> {
    fn default() -> Self {
        Ref(None)
    }
}
impl<T> Ref<T> {
    pub fn new(v: T) -> Self {
        Ref(Some(Rc::new(v)))
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
    pub fn same(&self, o: &Self) -> bool {
        match (&self.0, &o.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
    pub(crate) fn address(&self) -> usize {
        self.0.as_ref().map_or(0, |a| Rc::as_ptr(a) as *const u8 as usize)
    }
}
impl<T> Deref for Ref<T> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &T {
        match &self.0 {
            Some(v) => v,
            None => null(),
        }
    }
}

/// `List<T>`: a shared reference, null by default.
pub struct List<T>(Option<Rc<UnsafeCell<Vec<T>>>>);

impl<T> Clone for List<T> {
    fn clone(&self) -> Self {
        List(self.0.clone())
    }
}
impl<T> Default for List<T> {
    fn default() -> Self {
        List(None)
    }
}
impl<T: Clone> List<T> {
    pub fn new() -> Self {
        Self::from_vec(Vec::new())
    }
    pub fn from_vec(v: Vec<T>) -> Self {
        List(Some(Rc::new(UnsafeCell::new(v))))
    }
    /// Runs `f` on the elements. Private: `f` must not reach the list again.
    #[inline(always)]
    fn with<R>(&self, f: impl FnOnce(&mut Vec<T>) -> R) -> R {
        match &self.0 {
            // SAFETY: not `Sync`, and every `f` below is a plain `Vec` operation, so no second borrow can exist.
            Some(v) => f(unsafe { &mut *v.get() }),
            None => null(),
        }
    }
    pub fn count(&self) -> i32 {
        self.with(|v| v.len() as i32)
    }
    pub fn get(&self, i: i32) -> T {
        self.with(|v| match v.get(i as usize) {
            Some(x) => x.clone(),
            None => out_of_range(i as usize, v.len()),
        })
    }
    pub fn set(&self, i: i32, x: T) {
        let old = self.with(|v| match v.get_mut(i as usize) {
            Some(p) => std::mem::replace(p, x),
            None => out_of_range(i as usize, v.len()),
        });
        drop(old);
    }
    pub fn add(&self, x: T) {
        self.with(|v| v.push(x));
    }
    pub fn clear(&self) {
        drop(self.with(std::mem::take));
    }
    pub fn to_vec(&self) -> Vec<T> {
        self.with(|v| v.clone())
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
    pub(crate) fn address(&self) -> usize {
        self.0.as_ref().map_or(0, |a| Rc::as_ptr(a) as *const u8 as usize)
    }
}

/// `UnifiedRandom` as an object: the generator's stream (`Main.rand`, `WorldGen.genRand`).
pub struct Rand(UnsafeCell<terraria_rs::unified_random::UnifiedRandom>);

impl Rand {
    pub fn new(seed: i32) -> Self {
        Rand(UnsafeCell::new(terraria_rs::unified_random::UnifiedRandom::new(seed)))
    }
    #[inline(always)]
    fn with<R>(&self, f: impl FnOnce(&mut terraria_rs::unified_random::UnifiedRandom) -> R) -> R {
        // SAFETY: not `Sync`; the generator's methods call nothing back.
        f(unsafe { &mut *self.0.get() })
    }
    pub fn reseed(&self, seed: i32) {
        self.with(|r| r.set_seed(seed));
    }
    pub fn next(&self) -> i32 {
        self.with(|r| r.next())
    }
    pub fn next_i32(&self, max: i32) -> i32 {
        self.with(|r| r.next_max(max)).unwrap_or_else(|_| panic!("ArgumentOutOfRangeException: Next({max})"))
    }
    pub fn next_i32_i32(&self, min: i32, max: i32) -> i32 {
        self.with(|r| r.next_range(min, max)).unwrap_or_else(|_| panic!("ArgumentOutOfRangeException: Next({min}, {max})"))
    }
    pub fn next_double(&self) -> f64 {
        self.with(|r| r.next_double())
    }
    pub fn state(&self) -> (u32, [i32; 56]) {
        self.with(|r| r.export_state())
    }
    pub fn set_state(&self, inext: u32, a: [i32; 56]) {
        self.with(|r| r.import_state(inext, a)).expect("a random state with an index over 55")
    }
}

/// `string`: null by default.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Str(pub Option<Rc<str>>);

impl Str {
    pub fn new(s: &str) -> Self {
        Str(Some(s.into()))
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
}

/// `(int)x`: x86-64's conversion, which Mono uses as it is. Out of range and NaN give `int.MinValue`, not Rust's nearest value.
#[inline(always)]
pub fn i32_f64(x: f64) -> i32 {
    if x > -2147483649.0 && x < 2147483648.0 {
        x as i32
    } else {
        i32::MIN
    }
}
#[inline(always)]
pub fn i32_f32(x: f32) -> i32 {
    i32_f64(x as f64)
}
/// `(long)x`, the same rule.
#[inline(always)]
pub fn i64_f64(x: f64) -> i64 {
    if (-9223372036854775808.0..9223372036854775808.0).contains(&x) {
        x as i64
    } else {
        i64::MIN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions_follow_the_processor() {
        assert_eq!(i32_f64(-1.9), -1);
        assert_eq!(i32_f64(2147483647.9), i32::MAX);
        assert_eq!(i32_f64(-2147483648.9), i32::MIN);
        assert_eq!(i32_f64(2147483648.0), i32::MIN);
        assert_eq!(i32_f64(f64::NAN), i32::MIN);
        assert_eq!(i64_f64(1e30), i64::MIN);
    }

    #[test]
    fn arrays_and_lists_are_shared() {
        let a: Arr<i32> = Arr::new(3);
        let b = a.clone();
        b.at(1).set(7);
        assert_eq!(a.at(1).get(), 7);
        assert!(a.same(&b));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| a.at(-1i32 as usize).get())).is_err());
        let l: List<i32> = List::new();
        l.clone().add(4);
        assert_eq!((l.count(), l.get(0)), (1, 4));
        let n: Ref<i32> = Ref::default();
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| *n)).is_err());
    }
}
