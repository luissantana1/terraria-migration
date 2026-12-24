//! The check of a native pass: put vanilla's state before the pass into a [`Gen`], run the pass, and compare everything with vanilla's state after it.
//!
//! Static fields and object fields are found by their C# names (the generated `visit` functions). What the native side does not have must not have
//! changed in vanilla either: such a change is reported too, so a forgotten side effect cannot hide.

use crate::dump::{Changes, Object, State, Value};
use crate::rt::{Arr, Arr2, Arr3, Triple, Boxed, Cut, Fun, List, Map, Pair, Queue, Ref, Set, Str, Var};
use crate::tile::{TileData, TileRef};
use std::any::Any;
use std::rc::Rc;
use std::collections::{HashMap, HashSet};

/// A type a C# variable can have.
pub trait Val: Clone + Default + 'static {
    fn load(v: &Value, l: &mut Loader) -> Self;
    fn check(&self, v: &Value, c: &mut Checker, path: &str);
}

/// A C# class with its fields.
pub trait Fields: Default + 'static {
    fn visit(&self, f: &mut dyn FnMut(&str, &dyn Field));
    /// Tells an object that stands for a family of classes which of them it is, by the C# name.
    fn set_class(&self, _name: &str) {}
}

/// A variable, whatever its type.
pub trait Field {
    /// The variable itself, for code that knows its type.
    fn any(&self) -> Option<&dyn Any> {
        None
    }
    fn load(&self, v: &Value, l: &mut Loader);
    fn check(&self, v: &Value, c: &mut Checker, path: &str);
}
impl<T: Val> Field for Var<T> {
    fn any(&self) -> Option<&dyn Any> {
        Some(self)
    }
    fn load(&self, v: &Value, l: &mut Loader) {
        self.set(T::load(v, l));
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        self.get().check(v, c, path)
    }
}

/// Builds native objects out of a state; the same vanilla object becomes the same native object.
pub struct Loader<'a> {
    pub state: &'a State,
    made: HashMap<i32, Box<dyn Any>>,
    pub find: Option<FindMethod>,
}
impl<'a> Loader<'a> {
    pub fn new(state: &'a State) -> Self {
        Loader { state, made: HashMap::new(), find: None }
    }
    fn known<T: Clone + 'static>(&self, id: i32) -> Option<T> {
        self.made.get(&id).map(|b| b.downcast_ref::<T>().expect("one vanilla object, two native types").clone())
    }
}

/// Compares the native state with vanilla's and collects the differences.
pub struct Checker<'a> {
    pub state: &'a State,
    /// Vanilla object to native address, and back: one object on one side must be one object on the other.
    pairs: HashMap<i32, usize>,
    back: HashMap<usize, i32>,
    /// The fields of each class that the native side has.
    fields: HashMap<String, HashSet<String>>,
    whole: HashSet<i32>,
    pub differences: Vec<String>,
    pub find: Option<FindMethod>,
}
impl<'a> Checker<'a> {
    pub fn new(state: &'a State) -> Self {
        Checker { state, pairs: HashMap::new(), back: HashMap::new(), fields: HashMap::new(), whole: HashSet::new(), differences: Vec::new(), find: None }
    }
    /// The classes of the objects compared so far, with the fields the native side has.
    pub fn compared(&self) -> &HashMap<String, HashSet<String>> {
        &self.fields
    }
    pub fn differ(&mut self, path: &str, native: impl std::fmt::Display, vanilla: impl std::fmt::Display) {
        self.differences.push(format!("{path}: native {native}, vanilla {vanilla}"));
    }
    /// The vanilla object behind `v`, if its contents still have to be compared.
    fn enter(&mut self, v: &Value, address: usize, path: &str) -> Option<(i32, Rc<Object>)> {
        match (v, address) {
            (Value::Null, 0) => None,
            (Value::Object(id), a) if a != 0 => {
                let known = (self.pairs.get(id).copied(), self.back.get(&a).copied());
                if known == (None, None) {
                    self.pairs.insert(*id, a);
                    self.back.insert(a, *id);
                    return Some((*id, self.state.object(*id)));
                }
                if known != (Some(a), Some(*id)) {
                    self.differ(path, "shares its object differently", format!("object {id}"));
                }
                None
            }
            _ => {
                self.differ(path, if address == 0 { "null" } else { "an object" }, format!("{v:?}"));
                None
            }
        }
    }

    /// Reports what vanilla changed in this pass and the native state does not know.
    pub fn unknown_changes(&mut self, changes: &Changes, known: &HashSet<String>) {
        for s in changes.statics.iter().filter(|s| !known.contains(*s)) {
            let v = self.state.static_field(s);
            self.differences.push(format!("{s}: vanilla changed it, the native state does not have it ({:.80})", format!("{v:?}")));
        }
        // The runner's own record of the finished passes is not a pass's doing.
        let mut runner = HashSet::new();
        if let Some(Value::Object(m)) = self.state.static_field("Terraria.WorldGen.Manifest") {
            runner.insert(m);
            if let Object::Class(_, fields) = &*self.state.object(m) {
                runner.extend(fields.iter().filter_map(|f| if let Value::Object(id) = f.1 { Some(id) } else { None }));
            }
        }
        for (id, old) in &changes.objects {
            // A new object that nothing known points to is reported where it hangs: at the static field or object that changed.
            let Some(old) = old else { continue };
            if self.whole.contains(id) || runner.contains(id) {
                continue;
            }
            match (&State::decode(old), &*self.state.object(*id)) {
                (Object::Class(name, a), Object::Class(_, b)) => {
                    for ((f, a), (_, b)) in a.iter().zip(b) {
                        // The sound and the tooltip text of an item follow from its kind; the client looks them up.
                        if name == "Terraria.Item" && matches!(f.as_str(), "UseSound" | "ToolTip") {
                            continue;
                        }
                        if a != b && !(self.pairs.contains_key(id) && self.fields.get(name).is_some_and(|k| k.contains(f))) && name != "Terraria.Utilities.UnifiedRandom" {
                            self.differences.push(format!("{name}.{f} (object {id}): vanilla changed it from {a:?} to {b:?}, the native state does not have it"));
                        }
                    }
                }
                (_, now) => self.differences.push(format!("object {id}: vanilla changed it, the native state does not have it ({:.120})", format!("{now:?}"))),
            }
        }
    }
}

macro_rules! plain {
    ($($t:ty, $tag:pat, $from:expr, $show:expr;)*) => { $(
        impl Val for $t {
            fn load(v: &Value, _: &mut Loader) -> Self {
                let Value::Plain($tag, b) = v else { panic!("{v:?} is not {}", stringify!($t)) };
                #[allow(clippy::redundant_closure_call)]
                ($from)(*b)
            }
            fn check(&self, v: &Value, c: &mut Checker, path: &str) {
                let Value::Plain($tag, b) = v else { return c.differ(path, format!("{self:?}"), format!("{v:?}")) };
                #[allow(clippy::redundant_closure_call)]
                let o: $t = ($from)(*b);
                // Bits, so that -0.0 and NaN count.
                #[allow(clippy::redundant_closure_call)]
                if ($show)(*self) != ($show)(o) {
                    c.differ(path, format!("{self:?}"), format!("{o:?}"));
                }
            }
        }
    )* };
}
plain! {
    bool, 1, |b| b != 0, |v| v;
    u8, 2, |b| b as u8, |v| v;
    i8, 3, |b| b as i8, |v| v;
    i16, 4, |b| b as i16, |v| v;
    u16, 5 | 12, |b| b as u16, |v| v;
    i32, 6, |b| b as i32, |v| v;
    u32, 7, |b| b as u32, |v| v;
    i64, 8, |b| b as i64, |v| v;
    u64, 9, |b| b, |v| v;
    f32, 10, |b| f32::from_bits(b as u32), |v: f32| v.to_bits();
    f64, 11, f64::from_bits, |v: f64| v.to_bits();
}

impl Val for Str {
    fn load(v: &Value, _: &mut Loader) -> Self {
        match v {
            Value::Null => Str(None),
            Value::Str(s) => Str::new(s),
            // A text in the player's language: the state has its key elsewhere.
            Value::Other(t) if t == "Terraria.Localization.LocalizedText" => Str(None),
            _ => panic!("{v:?} is not a string"),
        }
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        let o = match v {
            Value::Str(s) => Some(s.as_str()),
            Value::Other(t) if t == "Terraria.Localization.LocalizedText" => return,
            _ => None,
        };
        let mine = self.0.as_deref().map(|s| c.state.texts.get(s).map_or(s, |t| t));
        if mine != o {
            c.differ(path, format!("{:?}", self.0), format!("{o:?}"));
        }
    }
}

/// `Nullable<T>`: the dump's runtime sees the value itself or null.
impl<T: Val> Val for Option<T> {
    fn load(v: &Value, l: &mut Loader) -> Self {
        (*v != Value::Null).then(|| T::load(v, l))
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        match (self, v) {
            (None, Value::Null) => (),
            (Some(x), v) if *v != Value::Null => x.check(v, c, path),
            _ => c.differ(path, if self.is_some() { "a value" } else { "null" }, format!("{v:?}")),
        }
    }
}

fn check_items<T: Val>(mine: &[T], vanilla: &[Value], c: &mut Checker, path: &str) {
    if mine.len() != vanilla.len() {
        return c.differ(path, format!("{} elements", mine.len()), vanilla.len());
    }
    for (i, (m, v)) in mine.iter().zip(vanilla).enumerate() {
        m.check(v, c, &format!("{path}[{i}]"));
    }
}

impl<T: Val> Val for Arr<T> {
    fn load(v: &Value, l: &mut Loader) -> Self {
        let id = match v {
            Value::Null => return Arr::default(),
            Value::Object(id) => *id,
            _ => panic!("{v:?} is not an array"),
        };
        if let Some(a) = l.known(id) {
            return a;
        }
        let o = l.state.object(id);
        let Object::Array(dims, items) = &*o else { panic!("object {id} is not an array") };
        assert_eq!(dims.len(), 1, "object {id} has {} dimensions", dims.len());
        let a = Arr::from_vec(items.iter().map(|_| T::default()).collect());
        l.made.insert(id, Box::new(a.clone()));
        for (i, v) in items.iter().enumerate() {
            a.at(i).set(T::load(v, l));
        }
        a
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        // C# hands out one empty array for every `params` that is left out: nothing can be written to it, so which one it is does not matter.
        if let (Value::Object(id), false) = (v, self.is_null()) {
            if self.len() == 0 && matches!(&*c.state.object(*id), Object::Array(d, _) if d[..] == [0]) {
                return;
            }
        }
        let Some((id, o)) = c.enter(v, self.address(), path) else { return };
        c.whole.insert(id);
        let Object::Array(_, items) = &*o else { return c.differ(path, "an array", format!("{o:?}")) };
        let mine: Vec<T> = (0..self.len() as usize).map(|i| self.at(i).get()).collect();
        check_items(&mine, &items, c, path);
    }
}

impl<T: Val> Val for List<T> {
    fn load(v: &Value, l: &mut Loader) -> Self {
        let id = match v {
            Value::Null => return List::default(),
            Value::Object(id) => *id,
            _ => panic!("{v:?} is not a list"),
        };
        if let Some(a) = l.known(id) {
            return a;
        }
        let o = l.state.object(id);
        let Object::List(items) = &*o else { panic!("object {id} is not a list") };
        let a: List<T> = List::new();
        l.made.insert(id, Box::new(a.clone()));
        for v in items {
            a.add(T::load(v, l));
        }
        a
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        let Some((id, o)) = c.enter(v, self.address(), path) else { return };
        c.whole.insert(id);
        let Object::List(items) = &*o else { return c.differ(path, "a list", format!("{o:?}")) };
        check_items(&self.to_vec(), &items, c, path);
    }
}

impl<T: Val> Val for Arr2<T> {
    fn load(v: &Value, l: &mut Loader) -> Self {
        let Value::Object(id) = v else { return Arr2::default() };
        if let Some(a) = l.known(*id) {
            return a;
        }
        let o = l.state.object(*id);
        let Object::Array(dims, items) = &*o else { panic!("object {id} is not an array") };
        assert_eq!(dims.len(), 2, "object {id} has {} dimensions", dims.len());
        let a = Arr2::from_vec(dims[0], dims[1], items.iter().map(|v| T::load(v, l)).collect());
        l.made.insert(*id, Box::new(a.clone()));
        a
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        let Some((id, o)) = c.enter(v, self.flat().address(), path) else { return };
        c.whole.insert(id);
        let Object::Array(dims, items) = &*o else { return c.differ(path, "an array", format!("{o:?}")) };
        if *dims != [self.size().0, self.size().1] {
            return c.differ(path, format!("{:?}", self.size()), format!("{dims:?}"));
        }
        let mine: Vec<T> = (0..self.len() as usize).map(|i| self.flat().at(i).get()).collect();
        check_items(&mine, &items, c, path);
    }
}

impl<T: Val> Val for Arr3<T> {
    fn load(v: &Value, l: &mut Loader) -> Self {
        let Value::Object(id) = v else { return Arr3::default() };
        if let Some(a) = l.known(*id) {
            return a;
        }
        let o = l.state.object(*id);
        let Object::Array(dims, items) = &*o else { panic!("object {id} is not an array") };
        assert_eq!(dims.len(), 3, "object {id} has {} dimensions", dims.len());
        let a = Arr3::from_vec([dims[0], dims[1], dims[2]], items.iter().map(|v| T::load(v, l)).collect());
        l.made.insert(*id, Box::new(a.clone()));
        a
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        let Some((id, o)) = c.enter(v, self.flat().address(), path) else { return };
        c.whole.insert(id);
        let Object::Array(dims, items) = &*o else { return c.differ(path, "an array", format!("{o:?}")) };
        if *dims != self.size() {
            return c.differ(path, format!("{:?}", self.size()), format!("{dims:?}"));
        }
        let mine: Vec<T> = (0..self.flat().len() as usize).map(|i| self.flat().at(i).get()).collect();
        check_items(&mine, &items, c, path);
    }
}

/// Wiring's work lists: empty whenever a state is written, so only whether they are there counts.
impl<T: Val> Val for crate::rt::DoubleStack<T> {
    fn load(v: &Value, _: &mut Loader) -> Self {
        if matches!(v, Value::Object(_)) { Self::new() } else { Self::default() }
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        if self.is_null() == matches!(v, Value::Object(_)) || !self.is_null() && self.count() != 0 {
            c.differ(path, "an empty list", format!("{v:?}"));
        }
    }
}

impl<T: Val> Val for Queue<T> {
    fn load(v: &Value, l: &mut Loader) -> Self {
        let Value::Object(id) = v else { return Queue::default() };
        if let Some(a) = l.known(*id) {
            return a;
        }
        let o = l.state.object(*id);
        let Object::Queue(items) = &*o else { panic!("object {id} is not a queue") };
        let a = Queue::new();
        l.made.insert(*id, Box::new(a.clone()));
        items.iter().for_each(|v| a.enqueue(T::load(v, l)));
        a
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        let Some((id, o)) = c.enter(v, self.address(), path) else { return };
        c.whole.insert(id);
        let Object::Queue(items) = &*o else { return c.differ(path, "a queue", format!("{o:?}")) };
        check_items(&self.to_vec(), &items, c, path);
    }
}

impl<K: Val + Eq + std::hash::Hash + std::fmt::Debug, V: Val> Val for Map<K, V> {
    fn load(v: &Value, l: &mut Loader) -> Self {
        let Value::Object(id) = v else { return Map::default() };
        if let Some(a) = l.known(*id) {
            return a;
        }
        let o = l.state.object(*id);
        let Object::Map(items) = &*o else { panic!("object {id} is not a dictionary") };
        let a = Map::new();
        l.made.insert(*id, Box::new(a.clone()));
        items.iter().for_each(|(k, v)| a.set(K::load(k, l), V::load(v, l)));
        a
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        let Some((id, o)) = c.enter(v, self.address(), path) else { return };
        c.whole.insert(id);
        let Object::Map(items) = &*o else { return c.differ(path, "a dictionary", format!("{o:?}")) };
        // By key: the order of the entries depends on slots freed earlier, which the dump does not hold. The translator refuses to walk a dictionary.
        if items.len() != self.count() as usize {
            c.differ(path, format!("{} entries", self.count()), items.len());
        }
        let state = c.state;
        for (k, v) in items {
            let k = K::load(k, &mut Loader::new(state));
            match self.contains_key(&k) {
                true => self.get(&k).check(v, c, &format!("{path}[{k:?}]")),
                false => c.differ(path, "no entry", format!("{k:?}")),
            }
        }
    }
}

impl<T: Val + Eq + std::hash::Hash> Val for Set<T> {
    fn load(v: &Value, l: &mut Loader) -> Self {
        let Value::Object(id) = v else { return Set::default() };
        if let Some(a) = l.known(*id) {
            return a;
        }
        let o = l.state.object(*id);
        let Object::Set(items) = &*o else { panic!("object {id} is not a set") };
        let a = Set::new();
        l.made.insert(*id, Box::new(a.clone()));
        items.iter().for_each(|v| drop(a.add(T::load(v, l))));
        a
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        let Some((id, o)) = c.enter(v, self.address(), path) else { return };
        c.whole.insert(id);
        let Object::Set(items) = &*o else { return c.differ(path, "a set", format!("{o:?}")) };
        check_items(&self.to_vec(), &items, c, path);
    }
}

/// Gives the method of a C# name, as a `Fun` in a box.
pub type FindMethod = fn(&str) -> Option<Box<dyn Any>>;

/// The dump holds a delegate as the name of its method. No pass changes one, so they are compared only where the methods can be found.
impl<T: ?Sized + 'static> Val for Fun<T> {
    fn load(v: &Value, l: &mut Loader) -> Self {
        match v {
            Value::Null => Fun::Null,
            Value::Str(s) if l.find.is_some() => l.find.unwrap()(s).and_then(|f| f.downcast::<Fun<T>>().ok()).map_or_else(|| Fun::Cut(s.to_string().leak()), |f| *f),
            Value::Str(s) => crate::generated::delegates::find(s).unwrap_or_else(|| Fun::Cut(s.to_string().leak())),
            _ => panic!("{v:?} is not a delegate"),
        }
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        let Some(find) = c.find else { return };
        let same = match v {
            // A lambda and a method of an object: only that there is one can be compared.
            Value::Str(_) if matches!(self, Fun::Known(_)) => true,
            Value::Str(s) => matches!(self, Fun::Cut(n) if *n == s.as_str()) || find(s).and_then(|f| f.downcast::<Fun<T>>().ok()).is_some_and(|f| *f == *self),
            v => matches!((v, self), (Value::Null, Fun::Null)),
        };
        if !same {
            c.differ(path, format!("{self:?}"), format!("{v:?}"));
        }
    }
}
/// Objects of the running game.
/// A matrix is never compared: only the angle is kept.
impl Val for crate::vals::Turn {
    fn load(_: &Value, _: &mut Loader) -> Self {
        Default::default()
    }
    fn check(&self, _: &Value, _: &mut Checker, _: &str) {}
}
impl Val for Cut {
    fn load(_: &Value, _: &mut Loader) -> Self {
        Cut
    }
    fn check(&self, _: &Value, _: &mut Checker, _: &str) {}
}

thread_local! {
    /// Where the n-th field of a visit was found last, by class: every object of a class has its fields in the same order.
    static PLACES: std::cell::RefCell<HashMap<String, Vec<usize>>> = Default::default();
}

fn field<'v>(fields: &'v [(String, Value)], name: &str, what: &str, nth: &mut usize) -> &'v Value {
    let n = *nth;
    *nth += 1;
    if fields.len() < 16 {
        return &fields.iter().find(|f| f.0 == name).unwrap_or_else(|| panic!("{what} has no field {name} in the dump")).1;
    }
    PLACES.with_borrow_mut(|p| {
        if !p.contains_key(what) {
            p.insert(what.to_string(), Vec::new());
        }
        let p = p.get_mut(what).unwrap();
        if let Some(f) = p.get(n).and_then(|&i| fields.get(i)).filter(|f| f.0 == name) {
            return &f.1;
        }
        let i = fields.iter().position(|f| f.0 == name).unwrap_or_else(|| panic!("{what} has no field {name} in the dump"));
        p.resize(p.len().max(n + 1), 0);
        p[n] = i;
        &fields[i].1
    })
}

impl<T: Val + Copy> Fields for Boxed<T> {
    fn visit(&self, f: &mut dyn FnMut(&str, &dyn Field)) {
        f("Value", &self.value);
    }
}
/// The random streams of the running game's state. (The world generator's own one is compared by worldgen_check.)
impl Fields for crate::rt::Rand {
    fn visit(&self, f: &mut dyn FnMut(&str, &dyn Field)) {
        f("SeedArray", &RandTable(self));
        f("inext", &RandPlace(self));
    }
}
struct RandTable<'a>(&'a crate::rt::Rand);
struct RandPlace<'a>(&'a crate::rt::Rand);
impl Field for RandTable<'_> {
    fn load(&self, v: &Value, l: &mut Loader) {
        let Value::Object(id) = v else { panic!("{v:?} is not a random stream's table") };
        let o = l.state.object(*id);
        let Object::Array(_, items) = &*o else { panic!("object {id} is not an array") };
        let mut a = [0i32; 56];
        a.iter_mut().zip(items).for_each(|(a, v)| *a = i32::load(v, l));
        self.0.set_state(self.0.state().0, a);
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        let Value::Object(id) = v else { return c.differ(path, "a table", format!("{v:?}")) };
        c.whole.insert(*id);
        let o = c.state.object(*id);
        let Object::Array(_, items) = &*o else { return c.differ(path, "a table", format!("{o:?}")) };
        check_items(&self.0.state().1, items, c, path);
    }
}
impl Field for RandPlace<'_> {
    fn load(&self, v: &Value, l: &mut Loader) {
        self.0.set_state(u32::load(v, l), self.0.state().1);
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        self.0.state().0.check(v, c, path)
    }
}
impl<A: Val + Default + Clone + 'static, B: Val + Default + Clone + 'static, C: Val + Default + Clone + 'static> Fields for Triple<A, B, C> {
    fn visit(&self, f: &mut dyn FnMut(&str, &dyn Field)) {
        f("m_Item1", &self.item1);
        f("m_Item2", &self.item2);
        f("m_Item3", &self.item3);
    }
}
impl<A: Val + Default + Clone + 'static, B: Val + Default + Clone + 'static> Fields for Pair<A, B> {
    fn visit(&self, f: &mut dyn FnMut(&str, &dyn Field)) {
        f("m_Item1", &self.item1);
        f("m_Item2", &self.item2);
    }
}
impl<T: Fields> Val for Ref<T> {
    fn load(v: &Value, l: &mut Loader) -> Self {
        let id = match v {
            // An object the dump leaves closed (StateDump.cs: the player slots nobody plays in).
            Value::Null | Value::Other(_) => return Ref::default(),
            Value::Object(id) => *id,
            _ => panic!("{v:?} is not an object"),
        };
        if let Some(a) = l.known(id) {
            return a;
        }
        let o = l.state.object(id);
        let Object::Class(name, fields) = &*o else { panic!("object {id} is not a class object") };
        let a = Ref::new(T::default());
        l.made.insert(id, Box::new(a.clone()));
        a.set_class(&name);
        let mut k = 0;
        a.visit(&mut |f, var| var.load(field(&fields, f, &name, &mut k), l));
        a
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        // Closed: the state file does not say what is in it.
        if matches!(v, Value::Other(_)) {
            return;
        }
        let Some((_, o)) = c.enter(v, self.address(), path) else { return };
        let Object::Class(name, fields) = &*o else { return c.differ(path, "an object", format!("{o:?}")) };
        if !c.fields.contains_key(name) {
            let mut known = HashSet::new();
            self.visit(&mut |f, _| drop(known.insert(f.to_string())));
            c.fields.insert(name.clone(), known);
        }
        // One text for all fields: only its end changes.
        let (mut k, mut text) = (0, format!("{path}."));
        let keep = text.len();
        self.visit(&mut |f, var| {
            text.truncate(keep);
            text.push_str(f);
            var.check(field(&fields, f, &name, &mut k), c, &text);
        });
    }
}

/// `Val` for a struct of plain values: its fields with their C# names.
#[macro_export]
macro_rules! struct_val {
    ($t:ty { $($f:ident = $name:literal),* $(,)? }) => {
        impl $crate::check::Val for $t {
            fn load(v: &$crate::dump::Value, l: &mut $crate::check::Loader) -> Self {
                let $crate::dump::Value::Struct(fs) = v else { panic!("{v:?} is not {}", stringify!($t)) };
                Self { $($f: $crate::check::Val::load($crate::check::struct_field(fs, $name), l)),* }
            }
            fn check(&self, v: &$crate::dump::Value, c: &mut $crate::check::Checker, path: &str) {
                let $crate::dump::Value::Struct(fs) = v else { return c.differ(path, stringify!($t), format!("{v:?}")) };
                $( self.$f.check($crate::check::struct_field(fs, $name), c, &format!("{path}.{}", $name)); )*
            }
        }
    };
}
pub fn struct_field<'v>(fields: &'v [(String, Value)], name: &str) -> &'v Value {
    field(fields, name, "a struct", &mut 0)
}

/// Compares the tiles: the number of different ones, where they lie, and the first few.
pub fn check_tiles(grid: &crate::tile::Grid, s: &State, out: &mut Vec<String>) {
    let (mut n, mut first) = (0usize, Vec::new());
    let (mut x0, mut x1, mut y0, mut y1) = (i32::MAX, 0, i32::MAX, 0);
    for x in 0..s.width {
        let vanilla = &s.tiles[(x * s.height) as usize..][..s.height as usize];
        for (y, (t, v)) in grid.column(x).iter().zip(vanilla).enumerate() {
            let (t, y): (TileData, i32) = (TileRef::new(t).data(), y as i32);
            if t != *v {
                n += 1;
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
                if first.len() < 5 {
                    first.push(format!("tile {x}, {y}: native {t:?}, vanilla {v:?}"));
                }
            }
        }
    }
    if n > 0 {
        out.push(format!("{n} tiles differ, x {x0}..{x1}, y {y0}..{y1}"));
        out.extend(first);
    }
}

/// The list that a class such as `DitherSnake : List<T>` is: vanilla's state has its private array, with room to spare, and its size.
pub fn list_base<T: Val>(list: &Var<List<T>>, f: &mut dyn FnMut(&str, &dyn Field)) {
    f("_items", &BaseItems(list));
    f("_size", &BaseSize(list));
    f("_version", &BaseVersion);
}
struct BaseItems<'a, T>(&'a Var<List<T>>);
struct BaseSize<'a, T>(&'a Var<List<T>>);
/// Counts the changes; nothing depends on it.
struct BaseVersion;

impl<T: Val> Field for BaseItems<'_, T> {
    fn load(&self, v: &Value, l: &mut Loader) {
        let Value::Object(id) = v else { panic!("{v:?} is not a list's array") };
        let o = l.state.object(*id);
        let Object::Array(_, items) = &*o else { panic!("object {id} is not an array") };
        self.0.set(List::new());
        items.iter().for_each(|v| self.0.get().add(T::load(v, l)));
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        let Value::Object(id) = v else { return c.differ(path, "an array", format!("{v:?}")) };
        c.whole.insert(*id);
        let o = c.state.object(*id);
        let Object::Array(_, items) = &*o else { return c.differ(path, "an array", format!("{o:?}")) };
        let mine = self.0.get().to_vec();
        if mine.len() <= items.len() {
            check_items(&mine, &items[..mine.len()], c, path);
        }
    }
}
impl<T: Val> Field for BaseSize<'_, T> {
    fn load(&self, v: &Value, l: &mut Loader) {
        let list = self.0.get();
        let n = i32::load(v, l);
        while list.count() > n {
            list.remove_at(list.count() - 1);
        }
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        self.0.get().count().check(v, c, path)
    }
}
impl Field for BaseVersion {
    fn load(&self, _: &Value, _: &mut Loader) {}
    fn check(&self, _: &Value, _: &mut Checker, _: &str) {}
}

/// Only objects a pass makes for itself hold a tile, never the state.
impl Val for crate::tile::HeldTile {
    fn load(v: &Value, _: &mut Loader) -> Self {
        panic!("{v:?}: an object of the state holds a tile")
    }
    fn check(&self, _: &Value, c: &mut Checker, path: &str) {
        c.differ(path, "a tile", "an object of the state".to_string())
    }
}
