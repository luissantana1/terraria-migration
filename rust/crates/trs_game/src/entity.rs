//! `Terraria.Entity` where the code does not say which kind it is (the translator's type for `Entity` and `IEntitySourceTarget`).

use crate::state::{item, npc, player, projectile, world_item};
use std::rc::Rc;
use trs_worldgen::check::{Checker, Loader, Val};
use trs_worldgen::dump::Value;
use trs_worldgen::rt::{throw, Ref, Str, Var};
use trs_worldgen::vals::Vector2;

#[derive(Clone, Default, Debug, PartialEq)]
pub enum Entity {
    #[default]
    Null,
    Player(Ref<player::Object>),
    NPC(Ref<npc::Object>),
    Projectile(Ref<projectile::Object>),
    WorldItem(Ref<world_item::Object>),
    /// An item in an inventory: it can be a source, but has no place in the world.
    Item(Ref<item::Object>),
}

macro_rules! kinds {
    ($($kind:ident $module:ident $get:ident),*) => {
        $(impl From<Ref<$module::Object>> for Entity {
            fn from(o: Ref<$module::Object>) -> Entity {
                if o.is_null() { Entity::Null } else { Entity::$kind(o) }
            }
        })*
        impl Entity {
            $(/// The object, or null if it is of another kind.
            pub fn $get(&self) -> Ref<$module::Object> {
                match self {
                    Entity::$kind(o) => o.clone(),
                    _ => Ref::default(),
                }
            })*
        }
    };
}
kinds!(Player player as_player, NPC npc as_npc, Projectile projectile as_projectile, WorldItem world_item as_world_item, Item item as_item);

macro_rules! fields {
    ($($name:ident: $type:ty),*) => {
        impl Entity {
            $(pub fn $name(&self) -> &Var<$type> {
                match self {
                    Entity::Player(o) => &o.$name,
                    Entity::NPC(o) => &o.$name,
                    Entity::Projectile(o) => &o.$name,
                    Entity::WorldItem(o) => &o.$name,
                    _ => throw("NullReferenceException"),
                }
            })*
        }
        /// The same for an object whose class is known: a method of `Terraria.Entity` is written once for each class.
        pub trait Body {
            $(fn $name(&self) -> &Var<$type>;)*
        }
        body!(player $($name: $type),*);
        body!(npc $($name: $type),*);
        body!(projectile $($name: $type),*);
        body!(world_item $($name: $type),*);
    };
}
macro_rules! body {
    ($module:ident $($name:ident: $type:ty),*) => {
        impl Body for Ref<$module::Object> {
            $(#[inline(always)]
            fn $name(&self) -> &Var<$type> {
                &self.$name
            })*
        }
    };
}
fields!(who_am_i: i32, position: Vector2, velocity: Vector2, old_position: Vector2, old_velocity: Vector2, old_direction: i32, direction: i32, width: i32, height: i32, wet: bool, shimmer_wet: bool, honey_wet: bool, wet_count: u8, lava_wet: bool);

impl Entity {
    pub fn is_null(&self) -> bool {
        matches!(self, Entity::Null)
    }
    pub fn same(&self, o: &Entity) -> bool {
        self == o
    }
}

/// C#'s `object`: what a mount keeps for itself, whom a dust follows, the words of a text.
#[derive(Clone, Default)]
pub enum Any {
    #[default]
    Null,
    Entity(Entity),
    /// An object of a class, as its `Ref`.
    Object(Rc<dyn std::any::Any>, usize),
    /// A number, a struct: a boxed value.
    Value(Rc<dyn std::any::Any>),
    Words(Rc<Vec<(&'static str, Str)>>),
}
impl Any {
    pub fn object<T: 'static>(o: Ref<T>) -> Any {
        if o.is_null() {
            return Any::Null;
        }
        let at = o.address();
        Any::Object(Rc::new(o), at)
    }
    pub fn of<T: 'static>(v: T) -> Any {
        Any::Value(Rc::new(v))
    }
    pub fn words(w: &[(&'static str, Str)]) -> Any {
        Any::Words(Rc::new(w.to_vec()))
    }
    fn inner<T: Clone + 'static>(&self) -> Option<T> {
        match self {
            Any::Object(o, _) | Any::Value(o) => o.downcast_ref::<T>().cloned(),
            _ => None,
        }
    }
    /// The object as this class, or null.
    pub fn to<T: Clone + Default + 'static>(&self) -> T {
        match self.inner() {
            Some(v) => v,
            None if self.is_null() => T::default(),
            None => throw("InvalidCastException"),
        }
    }
    /// The boxed value.
    pub fn value<T: Clone + 'static>(&self) -> T {
        self.inner().unwrap_or_else(|| throw(if self.is_null() { "NullReferenceException" } else { "InvalidCastException" }))
    }
    pub fn is<T: Clone + 'static>(&self) -> bool {
        self.inner::<T>().is_some()
    }
    pub fn is_null(&self) -> bool {
        matches!(self, Any::Null)
    }
    fn entity(&self) -> Entity {
        if let Any::Entity(e) = self { e.clone() } else { Entity::Null }
    }
    pub fn as_player(&self) -> Ref<player::Object> {
        self.entity().as_player()
    }
    pub fn as_npc(&self) -> Ref<npc::Object> {
        self.entity().as_npc()
    }
    pub fn as_projectile(&self) -> Ref<projectile::Object> {
        self.entity().as_projectile()
    }
    pub fn as_world_item(&self) -> Ref<world_item::Object> {
        self.entity().as_world_item()
    }
    pub fn as_item(&self) -> Ref<item::Object> {
        self.entity().as_item()
    }
    pub fn same(&self, o: &Any) -> bool {
        self == o
    }
}
impl PartialEq for Any {
    fn eq(&self, o: &Any) -> bool {
        match (self, o) {
            (Any::Null, Any::Null) => true,
            (Any::Entity(a), Any::Entity(b)) => a == b,
            (Any::Object(_, a), Any::Object(_, b)) => a == b,
            (Any::Value(a), Any::Value(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}
impl std::fmt::Debug for Any {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Any::Null => "null",
            Any::Entity(_) => "an entity",
            Any::Object(..) => "an object",
            Any::Value(_) => "a value",
            Any::Words(_) => "words",
        })
    }
}

/// The class of the object a state file has in such a field.
fn class(v: &Value, s: &trs_worldgen::dump::State) -> Option<String> {
    match v {
        Value::Object(id) => match &*s.object(*id) {
            trs_worldgen::dump::Object::Class(name, _) => Some(name.to_string()),
            _ => None,
        },
        _ => None,
    }
}
impl Val for Entity {
    fn load(v: &Value, l: &mut Loader) -> Self {
        match class(v, l.state).as_deref() {
            Some("Terraria.Player") => Entity::Player(Val::load(v, l)),
            Some("Terraria.NPC") => Entity::NPC(Val::load(v, l)),
            Some("Terraria.Projectile") => Entity::Projectile(Val::load(v, l)),
            Some("Terraria.WorldItem") => Entity::WorldItem(Val::load(v, l)),
            Some("Terraria.Item") => Entity::Item(Val::load(v, l)),
            _ => Entity::Null,
        }
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        match self {
            Entity::Player(o) => o.check(v, c, path),
            Entity::NPC(o) => o.check(v, c, path),
            Entity::Projectile(o) => o.check(v, c, path),
            Entity::WorldItem(o) => o.check(v, c, path),
            Entity::Item(o) => o.check(v, c, path),
            Entity::Null => {
                if let Some(n) = class(v, c.state) {
                    c.differ(path, "null", n);
                }
            }
        }
    }
}
/// `object`: an entity is known by its class. What else can be in such a field starts as null, and is not compared.
impl Val for Any {
    fn load(v: &Value, l: &mut Loader) -> Self {
        match Entity::load(v, l) {
            Entity::Null => Any::Null,
            e => Any::Entity(e),
        }
    }
    fn check(&self, v: &Value, c: &mut Checker, path: &str) {
        if let Any::Entity(e) = self {
            e.check(v, c, path);
        }
    }
}
/// Which sound plays is the client's.
impl Val for crate::effects::SlotId {
    fn load(_: &Value, _: &mut Loader) -> Self {
        Default::default()
    }
    fn check(&self, _: &Value, _: &mut Checker, _: &str) {}
}
