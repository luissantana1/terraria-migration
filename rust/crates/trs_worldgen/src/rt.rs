//! What the translated passes stand on: C#'s variables, arrays, objects and conversions, with C#'s meaning.
//!
//! C# passes references around freely, and an argument can change what a later argument reads. So everything a pass can reach is a [`Var`] behind a
//! shared reference: `&Gen` is never `&mut`, reads and writes happen exactly where the C# text has them, and no borrow can be held across a call.
//! One generator runs on one thread: nothing here is `Sync`.

use std::cell::{Cell, UnsafeCell};
use std::ops::Deref;
use std::rc::Rc;

/// A C# variable that lives in an object, an array or a static field.
#[repr(transparent)]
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

/// A C# exception on its way to a `catch`.
pub struct Exception(pub String);

/// The end of a run that reached code of the running game (see [`cut`]). No translated `catch` stops it.
pub struct NotPorted(pub &'static str);

/// `throw`. Not a Rust panic with its message and backtrace: vanilla's generator throws and catches as part of its normal work.
#[cold]
#[inline(never)]
pub fn throw(what: &str) -> ! {
    // WORLDGEN_TRACE=1: where it came from.
    if std::env::var_os("WORLDGEN_TRACE").is_some() {
        eprintln!("{what}\n{}", std::backtrace::Backtrace::force_capture());
    }
    std::panic::resume_unwind(Box::new(Exception(what.to_string())))
}

/// Stands where vanilla's code uses the running game (players, NPCs, projectiles, saving). The generator should never get there.
#[cold]
#[inline(never)]
pub fn cut<T>(what: &'static str) -> T {
    std::panic::resume_unwind(Box::new(NotPorted(what)))
}

/// An `IEntitySource`: what made an item, an NPC or a projectile, by the name of its class; empty: null.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Source(pub &'static str);

impl Source {
    pub fn is(&self, classes: &[&str]) -> bool {
        classes.contains(&self.0)
    }
    pub fn is_null(&self) -> bool {
        self.0.is_empty()
    }
}

/// A variable of a type of the running game. It has no contents.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct Cut;

impl Cut {
    pub fn is_null(&self) -> bool {
        cut("a null check on an object of the running game")
    }
}

/// How the body of a `try` ended: it ran to its end, returned from the method, or left a loop outside the `try`.
pub enum Flow<R> {
    Next,
    Return(R),
    Jump(u32),
}

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// Runs the body of a `try`; none when it threw. All recursion of the tile checks goes through here (`TileFrame` has a `try`), so this is also
/// where endless recursion ends: vanilla has a few cases, and its process dies there (Mono throws a StackOverflowException that the `catch` takes).
pub fn attempt<R>(f: impl FnOnce() -> Flow<R>) -> Option<Flow<R>> {
    caught(None, f)
}

/// The same for a `catch` of one class of exceptions; the others go on.
pub fn attempt_of<R>(class: &str, f: impl FnOnce() -> Flow<R>) -> Option<Flow<R>> {
    caught(Some(class), f)
}

#[inline(always)]
fn caught<R>(class: Option<&str>, f: impl FnOnce() -> Flow<R>) -> Option<Flow<R>> {
    let depth = DEPTH.get();
    if depth > 10_000 {
        cut::<()>("endless recursion");
    }
    DEPTH.set(depth + 1);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    DEPTH.set(depth);
    match r {
        Ok(r) => Some(r),
        Err(e) if e.is::<NotPorted>() || class.is_some_and(|c| e.downcast_ref::<Exception>().is_none_or(|x| x.0 != c)) => std::panic::resume_unwind(e),
        Err(_) => None,
    }
}

#[cold]
#[inline(never)]
fn null() -> ! {
    throw("NullReferenceException")
}

#[cold]
#[inline(never)]
fn out_of_range(i: usize, n: usize) -> ! {
    throw(&format!("IndexOutOfRangeException: {} of {n}", i as i64))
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

impl Arr<bool> {
    /// The values as bytes, 0 or 1, without a copy.
    ///
    /// # Safety
    /// Nobody may write into the array while the bytes are held.
    pub unsafe fn bytes(&self) -> &[u8] {
        let a = self.0.as_deref().unwrap_or_else(|| throw("NullReferenceException"));
        // SAFETY: `Var<bool>` is laid out as `bool`, which is one byte; the caller sees to the rest.
        unsafe { std::slice::from_raw_parts(a.as_ptr().cast(), a.len()) }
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
    pub fn address(&self) -> usize {
        self.0.as_ref().map_or(0, |a| Rc::as_ptr(a) as *const u8 as usize)
    }
}
/// `ArraySegment`: a piece of an array.
#[derive(Clone)]
pub struct Segment<T> {
    pub array: Arr<T>,
    pub offset: i32,
    pub count: i32,
}
impl<T: Clone> Arr<T> {
    pub fn to_list(&self) -> List<T> {
        List::from_vec((0..self.len() as usize).map(|i| self.at(i).get()).collect())
    }
    /// `Clone()`.
    pub fn copy(&self) -> Self {
        Arr::from_vec((0..self.len() as usize).map(|i| self.at(i).get()).collect())
    }
}
impl<T: Clone + Default> Arr<T> {
    pub fn new(n: i32) -> Self {
        if n < 0 {
            throw("OverflowException: an array of negative length");
        }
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
    pub fn address(&self) -> usize {
        self.0.as_ref().map_or(0, |a| Rc::as_ptr(a) as *const u8 as usize)
    }
}
impl<T> PartialEq for Ref<T> {
    fn eq(&self, o: &Self) -> bool {
        self.same(o)
    }
}
impl<T> Eq for Ref<T> {}
impl<T> std::hash::Hash for Ref<T> {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.address().hash(h)
    }
}
impl<T> std::fmt::Debug for Ref<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(if self.is_null() { "null" } else { "an object" })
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
fn swap_if_greater<T>(v: &mut [T], f: &mut impl FnMut(&T, &T) -> i32, a: usize, b: usize) {
    if a != b && f(&v[a], &v[b]) > 0 {
        v.swap(a, b);
    }
}

/// `ArraySortHelper<T>.IntroSort` of `v[lo..=hi]`.
fn intro_sort<T: Clone>(v: &mut [T], lo: usize, mut hi: usize, mut depth: usize, f: &mut impl FnMut(&T, &T) -> i32) {
    while hi > lo {
        match hi - lo + 1 {
            2 => return swap_if_greater(v, f, lo, hi),
            3 => {
                swap_if_greater(v, f, lo, hi - 1);
                swap_if_greater(v, f, lo, hi);
                return swap_if_greater(v, f, hi - 1, hi);
            }
            4..=16 => {
                for i in lo..hi {
                    let mut j = i + 1;
                    while j > lo && f(&v[j], &v[j - 1]) < 0 {
                        v.swap(j, j - 1);
                        j -= 1;
                    }
                }
                return;
            }
            _ => (),
        }
        if depth == 0 {
            return heap_sort(&mut v[lo..=hi], f);
        }
        depth -= 1;
        let middle = lo + (hi - lo) / 2;
        swap_if_greater(v, f, lo, middle);
        swap_if_greater(v, f, lo, hi);
        swap_if_greater(v, f, middle, hi);
        let pivot = v[middle].clone();
        v.swap(middle, hi - 1);
        let (mut left, mut right) = (lo, hi - 1);
        while left < right {
            left += 1;
            while f(&v[left], &pivot) < 0 {
                left += 1;
            }
            right -= 1;
            while f(&pivot, &v[right]) < 0 {
                right -= 1;
            }
            if left >= right {
                break;
            }
            v.swap(left, right);
        }
        v.swap(left, hi - 1);
        intro_sort(v, left + 1, hi, depth, f);
        hi = left - 1;
    }
}

fn heap_sort<T: Clone>(v: &mut [T], f: &mut impl FnMut(&T, &T) -> i32) {
    let n = v.len();
    let mut down = |v: &mut [T], mut i: usize, n: usize| {
        let d = v[i - 1].clone();
        while i <= n / 2 {
            let mut child = 2 * i;
            if child < n && f(&v[child - 1], &v[child]) < 0 {
                child += 1;
            }
            if f(&d, &v[child - 1]) >= 0 {
                break;
            }
            v[i - 1] = v[child - 1].clone();
            i = child;
        }
        v[i - 1] = d;
    };
    for i in (1..=n / 2).rev() {
        down(v, i, n);
    }
    for i in (2..=n).rev() {
        v.swap(0, i - 1);
        down(v, 1, i - 1);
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
    /// `new List<T>(list)`.
    pub fn copy(&self) -> Self {
        Self::from_vec(self.to_vec())
    }
    pub fn to_array(&self) -> Arr<T> {
        Arr::from_vec(self.to_vec())
    }
    /// `AddRange` of what is no list of the game's.
    pub fn append(&self, more: &[T]) {
        self.with(|v| v.extend_from_slice(more));
    }
    pub fn add_range(&self, o: List<T>) {
        let more = o.to_vec();
        self.with(|v| v.extend(more));
    }
    pub fn insert(&self, i: i32, x: T) {
        self.with(|v| if i as usize <= v.len() { v.insert(i as usize, x) } else { out_of_range(i as usize, v.len()) })
    }
    pub fn remove_at(&self, i: i32) {
        drop(self.with(|v| if (i as usize) < v.len() { v.remove(i as usize) } else { out_of_range(i as usize, v.len()) }))
    }
    pub fn reverse(&self) {
        self.with(|v| v.reverse());
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
    pub fn address(&self) -> usize {
        self.0.as_ref().map_or(0, |a| Rc::as_ptr(a) as *const u8 as usize)
    }
}

/// The queries of `System.Linq` and the list methods that take a condition. Each makes its result at once.
impl<T: Clone> List<T> {
    fn made(&self, f: impl FnOnce(Vec<T>) -> Vec<T>) -> Self {
        Self::from_vec(f(self.to_vec()))
    }
    pub fn skip(&self, n: i32) -> Self {
        self.made(|v| v.into_iter().skip(n.max(0) as usize).collect())
    }
    pub fn remove_range(&self, from: i32, n: i32) {
        if from < 0 || n < 0 || from + n > self.count() {
            throw("ArgumentException: RemoveRange");
        }
        (0..n).for_each(|_| self.remove_at(from));
    }
    pub fn concat(&self, o: &Self) -> Self {
        self.made(|mut v| {
            v.extend(o.to_vec());
            v
        })
    }
    /// `Except`: what the other list does not have, each only once.
    pub fn except(&self, o: &Self) -> Self
    where
        T: PartialEq,
    {
        let gone = o.to_vec();
        self.made(|v| {
            let mut kept: Vec<T> = Vec::new();
            v.into_iter().for_each(|x| {
                if !gone.contains(&x) && !kept.contains(&x) {
                    kept.push(x);
                }
            });
            kept
        })
    }
    pub fn take_while(&self, mut f: impl FnMut(T) -> bool) -> Self {
        self.made(|v| v.into_iter().take_while(|x| f(x.clone())).collect())
    }
    pub fn filter(&self, mut f: impl FnMut(T) -> bool) -> Self {
        self.made(|v| v.into_iter().filter(|x| f(x.clone())).collect())
    }
    /// How many are gone.
    pub fn remove_all(&self, mut f: impl FnMut(T) -> bool) -> i32 {
        let old = self.to_vec();
        let kept: Vec<T> = old.iter().filter(|x| !f((*x).clone())).cloned().collect();
        let gone = old.len() - kept.len();
        self.with(|v| *v = kept);
        gone as i32
    }
    pub fn find_index(&self, mut f: impl FnMut(T) -> bool) -> i32 {
        self.to_vec().into_iter().position(|x| f(x)).map_or(-1, |i| i as i32)
    }
    pub fn select<U: Clone>(&self, f: impl FnMut(T) -> U) -> List<U> {
        List::from_vec(self.to_vec().into_iter().map(f).collect())
    }
    pub fn select_many<U: Clone>(&self, mut f: impl FnMut(T) -> List<U>) -> List<U> {
        List::from_vec(self.to_vec().into_iter().flat_map(|x| f(x).to_vec()).collect())
    }
    pub fn first(&self) -> T {
        self.with(|v| v.first().cloned()).unwrap_or_else(|| throw("InvalidOperationException: no elements"))
    }
    pub fn last(&self) -> T {
        self.with(|v| v.last().cloned()).unwrap_or_else(|| throw("InvalidOperationException: no elements"))
    }
    pub fn any(&self) -> bool {
        self.count() > 0
    }
    pub fn first_where(&self, mut f: impl FnMut(T) -> bool) -> T {
        self.to_vec().into_iter().find(|x| f(x.clone())).unwrap_or_else(|| throw("InvalidOperationException: no elements"))
    }
    pub fn single_or_default(&self, f: impl FnMut(T) -> bool) -> T
    where
        T: Default,
    {
        let hits = self.filter(f);
        match hits.count() {
            0 => T::default(),
            1 => hits.get(0),
            _ => throw("InvalidOperationException"),
        }
    }
    pub fn all_where(&self, f: impl FnMut(T) -> bool) -> bool {
        self.to_vec().into_iter().all(f)
    }
    /// `List.Find`: the first one, or null.
    pub fn find_where(&self, mut f: impl FnMut(T) -> bool) -> T
    where
        T: Default,
    {
        self.to_vec().into_iter().find(|x| f(x.clone())).unwrap_or_default()
    }
    pub fn any_where(&self, f: impl FnMut(T) -> bool) -> bool {
        self.to_vec().into_iter().any(f)
    }
    pub fn min_i32(&self, f: impl FnMut(T) -> i32) -> i32 {
        self.to_vec().into_iter().map(f).min().unwrap_or_else(|| throw("InvalidOperationException: no elements"))
    }
    pub fn sum_i32(&self, f: impl FnMut(T) -> i32) -> i32 {
        self.to_vec().into_iter().map(f).sum()
    }
    pub fn max_i32(&self, f: impl FnMut(T) -> i32) -> i32 {
        self.to_vec().into_iter().map(f).max().unwrap_or_else(|| throw("InvalidOperationException: no elements"))
    }
    /// `Sort(comparison)`: .NET's introspective sort, step by step. It does not keep the order of equal elements, so another sort could give another list.
    pub fn sort(&self, mut f: impl FnMut(T, T) -> i32) {
        let mut v = self.to_vec();
        if v.len() > 1 {
            let (last, depth) = (v.len() - 1, 2 * (v.len().ilog2() as usize + 1));
            intro_sort(&mut v, 0, last, depth, &mut |a, b| f(a.clone(), b.clone()));
        }
        self.with(|w| *w = v);
    }
    /// `Distinct()`: the first of equal elements stays.
    pub fn distinct(&self) -> Self
    where
        T: PartialEq,
    {
        let mut r: Vec<T> = vec![];
        for x in self.to_vec() {
            if !r.contains(&x) {
                r.push(x);
            }
        }
        List::from_vec(r)
    }
    /// Equal keys keep their order.
    pub fn order_by_int(&self, mut f: impl FnMut(T) -> i32) -> Self {
        self.made(|mut v| {
            v.sort_by_cached_key(|x| f(x.clone()));
            v
        })
    }
    /// Equal keys keep their order; NaN comes first, as `double.CompareTo` has it.
    pub fn order_by_f64(&self, mut f: impl FnMut(T) -> f64) -> Self {
        self.made(|v| {
            let mut k: Vec<(f64, T)> = v.into_iter().map(|x| (f(x.clone()), x)).collect();
            k.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or_else(|| b.0.is_nan().cmp(&a.0.is_nan())));
            k.into_iter().map(|x| x.1).collect()
        })
    }
    pub fn average_f64(&self, f: impl FnMut(T) -> f64) -> f64 {
        let v: Vec<f64> = self.to_vec().into_iter().map(f).collect();
        if v.is_empty() {
            throw("InvalidOperationException: no elements");
        }
        v.iter().fold(0.0, |a, b| a + b) / v.len() as f64
    }
}
impl List<f64> {
    /// `Max()`: NaN only when there is nothing else.
    pub fn max_f64(&self) -> f64 {
        self.to_vec().into_iter().reduce(|a, b| if b > a || a.is_nan() { b } else { a }).unwrap_or_else(|| throw("InvalidOperationException: no elements"))
    }
}
impl<T: Clone + Eq + std::hash::Hash> List<T> {
    pub fn to_set(&self) -> Set<T> {
        let s = Set::new();
        self.to_vec().into_iter().for_each(|x| {
            s.add(x);
        });
        s
    }
}

impl<T: Clone + PartialEq> List<T> {
    pub fn index_of(&self, x: &T) -> i32 {
        self.with(|v| v.iter().position(|y| y == x).map_or(-1, |i| i as i32))
    }
    pub fn contains(&self, x: &T) -> bool {
        self.index_of(x) >= 0
    }
    pub fn remove(&self, x: &T) -> bool {
        let i = self.index_of(x);
        if i >= 0 {
            self.remove_at(i);
        }
        i >= 0
    }
}

/// `T[,]`: a shared reference, null by default.
pub struct Arr2<T>(Arr<T>, i32, i32);

impl<T> Clone for Arr2<T> {
    fn clone(&self) -> Self {
        Arr2(self.0.clone(), self.1, self.2)
    }
}
impl<T> Default for Arr2<T> {
    fn default() -> Self {
        Arr2(Arr(None), 0, 0)
    }
}
impl<T: Clone> Arr2<T> {
    pub fn from_vec(a: i32, b: i32, v: Vec<T>) -> Self {
        assert_eq!(v.len(), a as usize * b as usize);
        Arr2(Arr::from_vec(v), a, b)
    }
    #[inline(always)]
    pub fn at(&self, i: i32, j: i32) -> &Var<T> {
        if self.is_null() {
            null()
        }
        if i as u32 >= self.1 as u32 || j as u32 >= self.2 as u32 {
            out_of_range(if i as u32 >= self.1 as u32 { i } else { j } as usize, self.2 as usize)
        }
        self.0.at(i as usize * self.2 as usize + j as usize)
    }
    pub fn len(&self) -> i32 {
        self.0.len()
    }
    pub fn get_length(&self, dimension: i32) -> i32 {
        if self.is_null() {
            null()
        }
        [self.1, self.2].get(dimension as usize).copied().unwrap_or_else(|| throw("IndexOutOfRangeException: GetLength"))
    }
    pub fn size(&self) -> (i32, i32) {
        (self.1, self.2)
    }
    pub fn is_null(&self) -> bool {
        self.0.is_null()
    }
    pub(crate) fn flat(&self) -> &Arr<T> {
        &self.0
    }
}
impl<T: Clone + Default> Arr2<T> {
    /// `(T[,])a.Clone()`.
    pub fn copy(&self) -> Self {
        let (w, h) = (self.get_length(0), self.get_length(1));
        Self::from_vec(w, h, (0..w).flat_map(|x| (0..h).map(move |y| (x, y))).map(|(x, y)| self.at(x, y).get()).collect())
    }
    pub fn new(a: i32, b: i32) -> Self {
        Arr2(Arr::new(a * b), a, b)
    }
    /// `Array.Clear`: counts through the rows.
    pub fn clear_range(&self, from: i32, n: i32) {
        self.0.clear_range(from, n);
    }
}
impl<T: Clone + Default> Arr<T> {
    /// `Array.Clear`.
    pub fn clear_range(&self, from: i32, n: i32) {
        if from < 0 || n < 0 || from + n > self.len() {
            throw("IndexOutOfRangeException: Array.Clear");
        }
        (from..from + n).for_each(|i| self.at(i as usize).set(T::default()));
    }
}

/// `T[,,]`: a shared reference, null by default.
pub struct Arr3<T>(Arr<T>, [i32; 3]);

impl<T> Clone for Arr3<T> {
    fn clone(&self) -> Self {
        Arr3(self.0.clone(), self.1)
    }
}
impl<T> Default for Arr3<T> {
    fn default() -> Self {
        Arr3(Arr(None), [0; 3])
    }
}
impl<T: Clone> Arr3<T> {
    pub fn from_vec(size: [i32; 3], v: Vec<T>) -> Self {
        assert_eq!(v.len(), size.iter().map(|n| *n as usize).product::<usize>());
        Arr3(Arr::from_vec(v), size)
    }
    #[inline(always)]
    pub fn at(&self, i: i32, j: i32, k: i32) -> &Var<T> {
        if self.is_null() {
            null()
        }
        for (x, n) in [i, j, k].into_iter().zip(self.1) {
            if x as u32 >= n as u32 {
                out_of_range(x as usize, n as usize)
            }
        }
        self.0.at(((i * self.1[1] + j) * self.1[2] + k) as usize)
    }
    pub fn is_null(&self) -> bool {
        self.0.is_null()
    }
    pub fn get_length(&self, dimension: i32) -> i32 {
        self.1[dimension as usize]
    }
    pub fn size(&self) -> [i32; 3] {
        self.1
    }
    pub(crate) fn flat(&self) -> &Arr<T> {
        &self.0
    }
}
impl<T: Clone + Default> Arr3<T> {
    pub fn new(a: i32, b: i32, c: i32) -> Self {
        Arr3(Arr::new(a * b * c), [a, b, c])
    }
}

/// `Terraria.DataStructures.DoubleStack<T>`: a list that grows at both ends. Its `PopBack` and `PeekBack` give the empty place behind the last entry;
/// nothing uses them.
pub struct DoubleStack<T>(Queue<T>);

impl<T> Clone for DoubleStack<T> {
    fn clone(&self) -> Self {
        DoubleStack(self.0.clone())
    }
}
impl<T> Default for DoubleStack<T> {
    fn default() -> Self {
        DoubleStack(Queue(None))
    }
}
impl<T: Clone> DoubleStack<T> {
    pub fn new() -> Self {
        DoubleStack(Queue::new())
    }
    pub fn is_null(&self) -> bool {
        self.0 .0.is_none()
    }
    pub fn push_front(&self, x: T) {
        self.0.with(|v| v.push_front(x));
    }
    pub fn push_back(&self, x: T) {
        self.0.enqueue(x);
    }
    pub fn pop_front(&self) -> T {
        self.0.dequeue()
    }
    pub fn peek_front(&self) -> T {
        self.0.with(|v| v.front().cloned()).unwrap_or_else(|| throw("InvalidOperationException: an empty queue"))
    }
    pub fn count(&self) -> i32 {
        self.0.count()
    }
    /// The argument says whether the old entries stay in memory.
    pub fn clear(&self, _quick: bool) {
        self.0.with(|v| v.clear());
    }
}

impl<T: Clone + Default> Arr<T> {
    /// `Array.Resize`: a new array with the old entries, unless the length is right already.
    pub fn resized(&self, n: i32) -> Arr<T> {
        let old = if self.is_null() { 0 } else { self.len() };
        if !self.is_null() && old == n {
            return self.clone();
        }
        Arr::from_vec((0..n).map(|i| if i < old { self.at(i as usize).get() } else { T::default() }).collect())
    }
}

/// `Queue<T>`.
pub struct Queue<T>(Option<Rc<UnsafeCell<std::collections::VecDeque<T>>>>);

impl<T> Clone for Queue<T> {
    fn clone(&self) -> Self {
        Queue(self.0.clone())
    }
}
impl<T> Default for Queue<T> {
    fn default() -> Self {
        Queue(None)
    }
}
impl<T: Clone> Queue<T> {
    pub fn new() -> Self {
        Queue(Some(Default::default()))
    }
    fn with<R>(&self, f: impl FnOnce(&mut std::collections::VecDeque<T>) -> R) -> R {
        match &self.0 {
            // SAFETY: as in `List::with`.
            Some(v) => f(unsafe { &mut *v.get() }),
            None => null(),
        }
    }
    pub fn enqueue(&self, x: T) {
        self.with(|v| v.push_back(x));
    }
    pub fn peek(&self) -> T {
        self.with(|v| v.front().cloned()).unwrap_or_else(|| throw("InvalidOperationException: an empty queue"))
    }
    pub fn dequeue(&self) -> T {
        self.with(|v| v.pop_front()).unwrap_or_else(|| throw("InvalidOperationException: an empty queue"))
    }
    pub fn count(&self) -> i32 {
        self.with(|v| v.len() as i32)
    }
    pub fn clear(&self) {
        drop(self.with(std::mem::take));
    }
    pub fn to_vec(&self) -> Vec<T> {
        self.with(|v| v.iter().cloned().collect())
    }
    pub fn to_list(&self) -> List<T> {
        List::from_vec(self.to_vec())
    }
    pub fn address(&self) -> usize {
        self.0.as_ref().map_or(0, |a| Rc::as_ptr(a) as *const u8 as usize)
    }
}

/// `Dictionary<K, V>`. Entries keep .NET's order: new ones go to the slot that was freed last, else to the end.
pub struct Map<K, V>(Option<Rc<UnsafeCell<MapData<K, V>>>>);

struct MapData<K, V> {
    slots: Vec<Option<(K, V)>>,
    free: Vec<usize>,
    index: std::collections::HashMap<K, usize>,
}

impl<K, V> Clone for Map<K, V> {
    fn clone(&self) -> Self {
        Map(self.0.clone())
    }
}
impl<K, V> Default for Map<K, V> {
    fn default() -> Self {
        Map(None)
    }
}
impl<K: Clone + Eq + std::hash::Hash, V: Clone + Default> Map<K, V> {
    pub fn new() -> Self {
        Map(Some(Rc::new(UnsafeCell::new(MapData { slots: Vec::new(), free: Vec::new(), index: Default::default() }))))
    }
    fn with<R>(&self, f: impl FnOnce(&mut MapData<K, V>) -> R) -> R {
        match &self.0 {
            // SAFETY: as in `List::with`.
            Some(v) => f(unsafe { &mut *v.get() }),
            None => null(),
        }
    }
    /// `map[k] = v`.
    pub fn set(&self, k: K, v: V) {
        let old = self.with(|m| {
            if let Some(&i) = m.index.get(&k) {
                return m.slots[i].replace((k, v));
            }
            let i = m.free.pop().unwrap_or(m.slots.len());
            if i == m.slots.len() {
                m.slots.push(None);
            }
            m.index.insert(k.clone(), i);
            m.slots[i].replace((k, v))
        });
        drop(old);
    }
    pub fn add(&self, k: K, v: V) {
        if self.contains_key(&k) {
            throw("ArgumentException: the key is there already");
        }
        self.set(k, v);
    }
    pub fn try_get_value(&self, k: &K, out: &mut V) -> bool {
        let v = self.with(|m| m.index.get(k).map(|&i| m.slots[i].as_ref().unwrap().1.clone()));
        let found = v.is_some();
        *out = v.unwrap_or_default();
        found
    }
    pub fn get(&self, k: &K) -> V {
        let mut v = V::default();
        if !self.try_get_value(k, &mut v) {
            throw("KeyNotFoundException");
        }
        v
    }
    pub fn contains_key(&self, k: &K) -> bool {
        self.with(|m| m.index.contains_key(k))
    }
    pub fn remove(&self, k: &K) -> bool {
        let old = self.with(|m| {
            m.index.remove(k).map(|i| {
                m.free.push(i);
                m.slots[i].take()
            })
        });
        old.is_some()
    }
    pub fn count(&self) -> i32 {
        self.with(|m| m.index.len() as i32)
    }
    pub fn clear(&self) {
        drop(self.with(|m| {
            m.index.clear();
            m.free.clear();
            std::mem::take(&mut m.slots)
        }));
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
    pub fn to_vec(&self) -> Vec<(K, V)> {
        self.with(|m| m.slots.iter().flatten().cloned().collect())
    }
    pub fn address(&self) -> usize {
        self.0.as_ref().map_or(0, |a| Rc::as_ptr(a) as *const u8 as usize)
    }
}

/// `KeyValuePair<K, V>`: an entry a walk through a dictionary gives.
#[derive(Clone, Default, PartialEq)]
pub struct KeyValue<K, V> {
    pub key: K,
    pub value: V,
}
impl<K: Clone + Eq + std::hash::Hash, V: Clone + Default> Map<K, V> {
    /// The entries a `foreach` sees. None of the generator's loops changes the dictionary it walks (in C# that throws).
    pub fn to_array(&self) -> Arr<KeyValue<K, V>> {
        Arr::from_vec(self.to_list().to_vec())
    }
    pub fn to_list(&self) -> List<KeyValue<K, V>> {
        List::from_vec(self.to_vec().into_iter().map(|(key, value)| KeyValue { key, value }).collect())
    }
}

/// `HashSet<T>`. Like a dictionary without values: a walk goes through the slots, and a new element takes the slot freed last.
pub struct Set<T>(Map<T, ()>);

impl<T> Clone for Set<T> {
    fn clone(&self) -> Self {
        Set(self.0.clone())
    }
}
impl<T> Default for Set<T> {
    fn default() -> Self {
        Set(Map(None))
    }
}
impl<T: Clone + Eq + std::hash::Hash> Set<T> {
    pub fn new() -> Self {
        Set(Map::new())
    }
    pub fn add(&self, x: T) -> bool {
        let new = !self.0.contains_key(&x);
        if new {
            self.0.set(x, ());
        }
        new
    }
    pub fn remove(&self, x: &T) -> bool {
        self.0.remove(x)
    }
    pub fn contains(&self, x: &T) -> bool {
        self.0.contains_key(x)
    }
    pub fn count(&self) -> i32 {
        self.0.count()
    }
    pub fn clear(&self) {
        self.0.clear()
    }
    pub fn to_vec(&self) -> Vec<T> {
        self.0.to_vec().into_iter().map(|e| e.0).collect()
    }
    /// The elements in the order of a walk.
    pub fn to_list(&self) -> List<T> {
        List::from_vec(self.to_vec())
    }
    /// `new HashSet<T>(set)`.
    pub fn copy(&self) -> Self {
        let s = Set::new();
        self.to_vec().into_iter().for_each(|x| drop(s.add(x)));
        s
    }
    pub fn is_null(&self) -> bool {
        self.0.is_null()
    }
    pub fn address(&self) -> usize {
        self.0.address()
    }
}

/// A delegate: a method or a closure, null by default. `T` is its type, `dyn Fn(&Gen, ...)`.
pub enum Fun<T: ?Sized> {
    Null,
    /// A closure: equal to itself only.
    Known(Rc<T>),
    /// A static method by its name: two delegates of one method are equal.
    Method(&'static str, Rc<T>),
    /// A method of the running game the generator does not have.
    Cut(&'static str),
}
impl<T: ?Sized> Clone for Fun<T> {
    fn clone(&self) -> Self {
        match self {
            Fun::Null => Fun::Null,
            Fun::Known(f) => Fun::Known(f.clone()),
            Fun::Method(n, f) => Fun::Method(n, f.clone()),
            Fun::Cut(n) => Fun::Cut(n),
        }
    }
}
impl<T: ?Sized> Default for Fun<T> {
    fn default() -> Self {
        Fun::Null
    }
}
impl<T: ?Sized> std::fmt::Debug for Fun<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Fun::Null => "null",
            Fun::Known(_) => "a delegate",
            Fun::Method(n, _) | Fun::Cut(n) => n,
        })
    }
}
impl<T: ?Sized> PartialEq for Fun<T> {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Fun::Null, Fun::Null) => true,
            (Fun::Known(a), Fun::Known(b)) => Rc::ptr_eq(a, b),
            (Fun::Method(a, _), Fun::Method(b, _)) | (Fun::Cut(a), Fun::Cut(b)) => a == b,
            _ => false,
        }
    }
}
impl<T: ?Sized> Fun<T> {
    pub fn f(&self) -> &T {
        match self {
            Fun::Known(f) | Fun::Method(_, f) => f,
            Fun::Cut(name) => cut(name),
            Fun::Null => null(),
        }
    }
    pub fn same(&self, o: &Self) -> bool {
        self == o
    }
    pub fn is_null(&self) -> bool {
        matches!(self, Fun::Null)
    }
}

/// `Terraria.Ref<T>`: an object that holds one value.
#[derive(Default)]
pub struct Boxed<T: Copy> {
    pub value: Var<T>,
}

/// `Tuple<A, B>`.
#[derive(Default)]
pub struct Pair<A: Clone, B: Clone> {
    pub item1: Var<A>,
    pub item2: Var<B>,
}
/// `Tuple<A, B, C>`.
#[derive(Default)]
pub struct Triple<A: Clone, B: Clone, C: Clone> {
    pub item1: Var<A>,
    pub item2: Var<B>,
    pub item3: Var<C>,
}

/// `List<T>.Enumerator`.
pub struct Enumerator<T> {
    list: List<T>,
    next: i32,
}
impl<T: Clone> Enumerator<T> {
    pub fn new(l: &List<T>) -> Self {
        Enumerator { list: l.clone(), next: 0 }
    }
    pub fn move_next(&mut self) -> bool {
        self.next += 1;
        self.next <= self.list.count()
    }
    pub fn current(&self) -> T {
        self.list.get(self.next - 1)
    }
}

/// `UnifiedRandom` as an object: the generator's stream (`Main.rand`, `WorldGen.genRand`).
pub struct Rand(UnsafeCell<terraria_rs::unified_random::UnifiedRandom>);

impl Default for Rand {
    fn default() -> Self {
        Rand::new(0)
    }
}
impl Rand {
    pub fn new(seed: i32) -> Self {
        Rand(UnsafeCell::new(terraria_rs::unified_random::UnifiedRandom::new(seed)))
    }
    /// `UnifiedRandom.SetSeed`.
    pub fn set_seed(&self, seed: i32) {
        self.with(|r| *r = terraria_rs::unified_random::UnifiedRandom::new(seed))
    }
    #[inline(always)]
    pub fn with<R>(&self, f: impl FnOnce(&mut terraria_rs::unified_random::UnifiedRandom) -> R) -> R {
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
        self.with(|r| r.next_max(max)).unwrap_or_else(|_| throw("ArgumentOutOfRangeException: Next(max)"))
    }
    pub fn next_i32_i32(&self, min: i32, max: i32) -> i32 {
        self.with(|r| r.next_range(min, max)).unwrap_or_else(|_| throw("ArgumentOutOfRangeException: Next(min, max)"))
    }
    /// `Utils.NextFromList`.
    pub fn next_from_list<T: Clone>(&self, a: &Arr<T>) -> T {
        a.at(self.next_i32(a.len()) as usize).get()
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

/// `string`: null by default. Equal by its text, as in C#.
#[derive(Clone, Default, PartialEq, Eq, Hash, Debug)]
pub struct Str(pub Option<Rc<str>>);

impl Str {
    /// Texts of the game (`NetworkText`) are compared as what they say.
    pub fn same(&self, o: &Str) -> bool {
        self == o
    }
    pub fn new(s: &str) -> Self {
        Str(Some(s.into()))
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
    pub fn is_null_or_empty(&self) -> bool {
        self.0.as_ref().is_none_or(|s| s.is_empty())
    }
    pub fn is_null_or_white_space(&self) -> bool {
        self.0.as_ref().is_none_or(|s| s.chars().all(char::is_whitespace))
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
    fn a_try_holds_exceptions_but_not_the_engine_boundary() {
        let mut n = 0;
        assert!(attempt::<()>(|| {
            n = 5;
            throw("x")
        })
        .is_none());
        assert_eq!(n, 5, "what the body did before stays done");
        assert!(matches!(attempt(|| Flow::Return(3)), Some(Flow::Return(3))));
        let e = std::panic::catch_unwind(|| attempt::<()>(|| cut("NPC.NewNPC"))).err().unwrap();
        assert_eq!(e.downcast_ref::<NotPorted>().unwrap().0, "NPC.NewNPC");
    }

    #[test]
    fn a_map_reuses_the_slot_freed_last() {
        let m: Map<i32, i32> = Map::new();
        (0..4).for_each(|i| m.set(i, i * 10));
        assert!(m.remove(&1) && m.remove(&2) && !m.remove(&2));
        m.set(7, 70);
        assert_eq!(m.to_vec(), [(0, 0), (7, 70), (3, 30)].map(|x| x));
        let mut v = 5;
        assert!(!m.try_get_value(&1, &mut v) && v == 0);
        assert_eq!((m.count(), m.get(&7)), (3, 70));
    }

    #[test]
    fn copies_are_apart_and_sets_keep_their_order() {
        let a: Arr<i32> = Arr::new(2);
        let l: List<i32> = List::new();
        l.add(1);
        let (b, m) = (a.copy(), l.copy());
        b.at(0).set(5);
        m.add(2);
        assert_eq!((a.at(0).get(), l.count(), m.count()), (0, 1, 2));
        let s: Set<i32> = Set::new();
        assert!(s.add(4) && s.add(2) && !s.add(4));
        let t = s.copy();
        assert!(s.remove(&4) && !s.contains(&4) && t.contains(&4));
        s.add(9);
        assert_eq!((s.to_vec(), t.to_vec()), (vec![9, 2], vec![4, 2]), "the freed place is used again, as in .NET");
        assert_eq!(t.to_list().count(), 2);
    }

    #[test]
    fn a_function_can_hold_what_it_captured() {
        let n = std::rc::Rc::new(Var::new(1));
        let m = n.clone();
        let f: Fun<dyn Fn(i32) -> i32> = Fun::Known(std::rc::Rc::new(move |x| {
            m.set(m.get() + x);
            m.get()
        }));
        assert_eq!((f.f()(2), f.clone().f()(3), n.get()), (3, 6, 6));
        assert!(!f.is_null() && Fun::<dyn Fn()>::default().is_null());
        // Two delegates of one method are equal, two closures are not.
        let m = |name| Fun::<dyn Fn()>::Method(name, std::rc::Rc::new(|| ()));
        let c = || Fun::<dyn Fn()>::Known(std::rc::Rc::new(|| ()));
        assert!(m("a").same(&m("a")) && !m("a").same(&m("b")) && !c().same(&c()) && f.same(&f.clone()));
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
        let two: Arr2<u8> = Arr2::new(2, 3);
        two.at(1, 2).set(9);
        assert_eq!(two.at(1, 2).get(), 9);
        assert!(attempt(|| Flow::Return(two.at(0, 3).get())).is_none(), "inside the block, outside the row");
        let n: Ref<i32> = Ref::default();
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| *n)).is_err());
    }
}

#[cfg(test)]
mod query_tests {
    use super::*;

    #[test]
    fn queries_give_new_lists() {
        let l = List::from_vec(vec![3, 1, 2, 1]);
        assert_eq!(l.skip(2).to_vec(), [2, 1]);
        assert_eq!(l.skip(-1).concat(&l.skip(9)).to_vec(), [3, 1, 2, 1]);
        assert_eq!(l.take_while(|x| x != 2).to_vec(), [3, 1]);
        assert_eq!(l.filter(|x| x == 1).count(), 2);
        assert_eq!((l.find_index(|x| x == 1), l.find_index(|x| x == 7)), (1, -1));
        assert_eq!(l.select_many(|x| List::from_vec(vec![x; x as usize])).count(), 7);
        assert_eq!(l.to_set().to_vec(), [3, 1, 2]);
        assert_eq!((l.first(), l.last(), l.any(), List::<i32>::new().any()), (3, 1, true, false));
        assert_eq!(l.to_vec(), [3, 1, 2, 1]);
    }

    #[test]
    fn ordering_is_stable_and_empty_lists_throw() {
        let l = List::from_vec(vec![(2.0, 'a'), (1.0, 'b'), (2.0, 'c'), (f64::NAN, 'd'), (1.0, 'e')]);
        assert_eq!(l.order_by_f64(|x| x.0).select(|x| x.1).to_vec(), ['d', 'b', 'e', 'a', 'c']);
        assert_eq!(List::from_vec(vec![1.0, 4.0]).average_f64(|x| x), 2.5);
        assert_eq!(List::from_vec(vec![f64::NAN, 1.0, 4.0, 2.0]).max_f64(), 4.0);
        assert!(std::panic::catch_unwind(|| List::<f64>::new().max_f64()).is_err());
    }

    #[test]
    fn sort_moves_equal_elements_as_dotnet_does() {
        let sorted = |v: Vec<(i32, char)>| {
            let l = List::from_vec(v);
            l.sort(|a, b| a.0.cmp(&b.0) as i32);
            l.to_vec().into_iter().map(|x| x.1).collect::<String>()
        };
        // Three elements: the first and the last change places, the equal ones turn around.
        assert_eq!(sorted(vec![(2, 'a'), (2, 'b'), (1, 'c')]), "cba");
        assert_eq!(sorted(vec![(2, 'a'), (2, 'b'), (1, 'c'), (1, 'd')]), "cdab");
        assert_eq!(sorted(vec![(1, 'a'), (1, 'b')]), "ab");
        let l = List::from_vec(vec![4, -2, 9]);
        assert_eq!((l.min_i32(|x| x), l.max_i32(|x| x + 1)), (-2, 10));
        assert!(std::panic::catch_unwind(|| List::<i32>::new().min_i32(|x| x)).is_err());
    }

    /// The numbers come from .NET's own `List<int>.Sort(comparison)` on the same lists; many elements are equal.
    #[test]
    fn sorting_ends_in_the_same_order_as_dotnet() {
        let hash = |h: u64, v: i32| (h ^ v as u32 as u64).wrapping_mul(1099511628211);
        let (mut s, mut h) = (1u32, 14695981039346656037u64);
        let mut next = || {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            s >> 8
        };
        for n in 0..400 {
            let m = 1 + next() % (n + 1);
            let l = List::from_vec((0..n as i32).map(|i| (next() % m) as i32 * 1000 + i).collect());
            l.sort(|a, b| (a / 1000).cmp(&(b / 1000)) as i32);
            h = l.to_vec().into_iter().fold(h, hash);
        }
        assert_eq!(h, 14220965931642456851);
        // A list that splits badly every time, for the heap sort.
        let (n, k) = (2000, 1000);
        let mut a = vec![0; n];
        for i in 0..k {
            a[i] = if i % 2 == 0 { i + 1 } else { k + i } as i32;
            a[k + i] = 2 * (i as i32 + 1);
        }
        let (l, mut calls) = (List::from_vec(a), 0);
        l.sort(|x, y| {
            calls += 1;
            (x / 3).cmp(&(y / 3)) as i32
        });
        assert_eq!((l.to_vec().into_iter().fold(14695981039346656037, hash), calls), (16612965946063941125, 32166));
    }

    #[test]
    fn a_walk_through_a_dictionary_takes_the_freed_slot_first() {
        let m = Map::new();
        (1..=3).for_each(|k| m.add(k, k * 10));
        m.remove(&2);
        m.add(9, 90);
        m.set(1, 11);
        assert_eq!(m.to_list().select(|e| (e.key, e.value)).to_vec(), [(1, 11), (9, 90), (3, 30)]);
    }

    #[test]
    fn objects_are_equal_by_identity_in_sets() {
        let (a, b) = (Ref::new(1), Ref::new(1));
        let s = Set::new();
        assert!(s.add(a.clone()) && s.add(b) && !s.add(a.clone()) && s.contains(&a) && s.count() == 2);
        let mut e = Enumerator::new(&List::from_vec(vec![5, 6]));
        assert!(e.move_next() && e.current() == 5 && e.move_next() && e.current() == 6 && !e.move_next());
    }
}

// Arrays and lists as fields of structs: the same object or not, as in C#.
impl<T> PartialEq for Arr<T> {
    fn eq(&self, o: &Self) -> bool {
        match (&self.0, &o.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}
impl<T> PartialEq for List<T> {
    fn eq(&self, o: &Self) -> bool {
        match (&self.0, &o.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}
impl<T> std::fmt::Debug for Arr<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(if self.0.is_none() { "null" } else { "an array" })
    }
}
impl<T> std::fmt::Debug for List<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(if self.0.is_none() { "null" } else { "a list" })
    }
}
