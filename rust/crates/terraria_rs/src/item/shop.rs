//! `Chest.SetupShop(type)` (plans/59 ABI 41): the shop stock, run from the generated table (`shop_table.rs`, from
//! `tools/gen-shop.py`). Every value carries its C# type: `bool`, `int` (32-bit, unchecked: `+ - *` wrap), `long`
//! (64-bit, unchecked), `float` (f32) and `double` (f64). Binary operators use C#'s numeric promotion, assignments and
//! atoms use C#'s implicit conversions, and `(int)` / `(long)` casts are the unchecked conversions (an int cast of a
//! long wraps; a float cast of an out-of-range value saturates, as .NET 9 and later do).
//!
//! The player's inventory is read natively; the world, the NPCs and the bestiary are `ShopEnv` inputs. Each input
//! returns its pristine declared kind (`atom_kind` / `call_kind`); a widening to the declared kind is accepted, any
//! other mismatch is `ShopError::Kind`.

use super::bestiary::{bestiary_girl_is_fairy_torch_available, BestiaryEnv, BestiaryError};
use super::defaults::{apply_defaults, DefaultsEnv, DefaultsError};
use super::inventory::has_item;
use super::shop_table::{
    atom_kind, call_kind, SBin, SCase, SExpr, SKind, SStmt, ShopAtom, ShopCall, SETUP_SHOP, SHOP_LOCAL_KINDS, SHOP_LOCAL_SLOTS,
};
use super::value::buy_price;
use crate::item_record::ItemRecord;

/// A typed value of the shop body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SVal {
    Bool(bool),
    I32(i32),
    I64(i64),
    F32(f32),
    F64(f64),
}

impl SVal {
    /// The C# type of the value.
    pub fn kind(self) -> SKind {
        match self {
            SVal::Bool(_) => SKind::Bool,
            SVal::I32(_) => SKind::Int,
            SVal::I64(_) => SKind::Long,
            SVal::F32(_) => SKind::Float,
            SVal::F64(_) => SKind::Double,
        }
    }

    /// The value of a default-initialised local of `kind` (`bool` false, numbers zero).
    fn zero(kind: SKind) -> SVal {
        match kind {
            SKind::Bool => SVal::Bool(false),
            SKind::Int => SVal::I32(0),
            SKind::Long => SVal::I64(0),
            SKind::Float => SVal::F32(0.0),
            SKind::Double => SVal::F64(0.0),
        }
    }
}

/// The inputs the shop reads besides the inventory. The bestiary is one of them (`BestiaryEnv`, the managed registry).
pub trait ShopEnv: DefaultsEnv + BestiaryEnv {
    /// A world, player or NPC read (`ShopAtom`), of the kind `atom_kind` gives.
    fn atom(&self, atom: ShopAtom) -> SVal;
    /// An environment call (`ShopCall`) with its int arguments, returning the kind `call_kind` gives. The bestiary's
    /// `BestiaryGirl_IsFairyTorchAvailable` is native (see `bestiary.rs`) and is not sent here.
    fn call(&self, call: ShopCall, args: &[i64]) -> SVal;
}

/// The shop's slots: the item, its custom price (`shopCustomPrice`, nullable) and its special currency
/// (`shopSpecialCurrency`, -1 when none). The last two are not in the record.
#[derive(Clone, Debug, PartialEq)]
pub struct ShopSlots {
    pub items: Vec<ItemRecord>,
    pub custom_price: Vec<Option<i32>>,
    pub special_currency: Vec<i32>,
}

impl ShopSlots {
    /// `new Item()` in every slot (the body's first loop does this to `maxItems` slots).
    pub fn new(max_items: usize) -> Self {
        ShopSlots {
            items: vec![ItemRecord::new_item(); max_items],
            custom_price: vec![None; max_items],
            special_currency: vec![-1; max_items],
        }
    }
}

/// A failure of the shop body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShopError {
    Defaults(DefaultsError),
    /// A slot index past the shop's `maxItems` (pristine's IndexOutOfRange), or an inventory index past its end.
    Index(i64, usize),
    /// Integer division or remainder by zero (DivideByZeroException).
    DivideByZero,
    /// A bestiary read failed (`BestiaryGirl_IsFairyTorchAvailable` reads an entry the registry does not have).
    Bestiary(BestiaryError),
    /// `int.MinValue / -1` or `% -1` (OverflowException in C#).
    Overflow,
    /// A value of the wrong type for its use (a C# compile error in pristine, so a generator or input bug).
    Kind,
}

impl From<DefaultsError> for ShopError {
    fn from(e: DefaultsError) -> Self {
        ShopError::Defaults(e)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ctrl {
    Normal,
    Break,
    Continue,
    Return,
}

/// C# implicit conversion to `to`: the identity, or a widening (int to long, float or double; long to float or
/// double; float to double). Anything else is `ShopError::Kind`.
pub fn implicit(v: SVal, to: SKind) -> Result<SVal, ShopError> {
    use SVal::*;
    Ok(match (v, to) {
        (Bool(b), SKind::Bool) => Bool(b),
        (I32(x), SKind::Int) => I32(x),
        (I32(x), SKind::Long) => I64(x as i64),
        (I32(x), SKind::Float) => F32(x as f32),
        (I32(x), SKind::Double) => F64(x as f64),
        (I64(x), SKind::Long) => I64(x),
        (I64(x), SKind::Float) => F32(x as f32),
        (I64(x), SKind::Double) => F64(x as f64),
        (F32(x), SKind::Float) => F32(x),
        (F32(x), SKind::Double) => F64(x as f64),
        (F64(x), SKind::Double) => F64(x),
        _ => return Err(ShopError::Kind),
    })
}

/// A C# explicit numeric cast. An int cast of a long wraps; float to integer saturates (NaN gives 0).
pub fn cast(v: SVal, to: SKind) -> Result<SVal, ShopError> {
    use SVal::*;
    if v.kind() == SKind::Bool || to == SKind::Bool {
        return Err(ShopError::Kind);
    }
    Ok(match to {
        SKind::Int => I32(match v {
            I32(x) => x,
            I64(x) => x as i32,
            F32(x) => x as i32,
            F64(x) => x as i32,
            Bool(_) => return Err(ShopError::Kind),
        }),
        SKind::Long => I64(match v {
            I32(x) => x as i64,
            I64(x) => x,
            F32(x) => x as i64,
            F64(x) => x as i64,
            Bool(_) => return Err(ShopError::Kind),
        }),
        SKind::Float => F32(match v {
            I32(x) => x as f32,
            I64(x) => x as f32,
            F32(x) => x,
            F64(x) => x as f32,
            Bool(_) => return Err(ShopError::Kind),
        }),
        SKind::Double => F64(match v {
            I32(x) => x as f64,
            I64(x) => x as f64,
            F32(x) => x as f64,
            F64(x) => x,
            Bool(_) => return Err(ShopError::Kind),
        }),
        SKind::Bool => return Err(ShopError::Kind),
    })
}

/// The C# type of `x op y` for numeric operands: double, then float, then long, then int.
fn promoted(x: SVal, y: SVal) -> SKind {
    let (a, b) = (x.kind(), y.kind());
    if a == SKind::Double || b == SKind::Double {
        SKind::Double
    } else if a == SKind::Float || b == SKind::Float {
        SKind::Float
    } else if a == SKind::Long || b == SKind::Long {
        SKind::Long
    } else {
        SKind::Int
    }
}

macro_rules! float_bin {
    ($op:expr, $a:expr, $b:expr, $wrap:path) => {{
        let (a, b) = ($a, $b);
        match $op {
            SBin::Add => $wrap(a + b),
            SBin::Sub => $wrap(a - b),
            SBin::Mul => $wrap(a * b),
            SBin::Div => $wrap(a / b),
            SBin::Rem => $wrap(a % b),
            SBin::Eq => SVal::Bool(a == b),
            SBin::Ne => SVal::Bool(a != b),
            SBin::Lt => SVal::Bool(a < b),
            SBin::Le => SVal::Bool(a <= b),
            SBin::Gt => SVal::Bool(a > b),
            SBin::Ge => SVal::Bool(a >= b),
            SBin::BitAnd | SBin::BitOr => return Err(ShopError::Kind),
        }
    }};
}

macro_rules! int_bin {
    ($op:expr, $a:expr, $b:expr, $wrap:path, $min:expr) => {{
        let (a, b) = ($a, $b);
        match $op {
            SBin::Add => $wrap(a.wrapping_add(b)),
            SBin::Sub => $wrap(a.wrapping_sub(b)),
            SBin::Mul => $wrap(a.wrapping_mul(b)),
            SBin::Div | SBin::Rem => {
                if b == 0 {
                    return Err(ShopError::DivideByZero);
                }
                if b == -1 && a == $min {
                    return Err(ShopError::Overflow);
                }
                if matches!($op, SBin::Div) {
                    $wrap(a / b)
                } else {
                    $wrap(a % b)
                }
            }
            SBin::Eq => SVal::Bool(a == b),
            SBin::Ne => SVal::Bool(a != b),
            SBin::Lt => SVal::Bool(a < b),
            SBin::Le => SVal::Bool(a <= b),
            SBin::Gt => SVal::Bool(a > b),
            SBin::Ge => SVal::Bool(a >= b),
            SBin::BitAnd => $wrap(a & b),
            SBin::BitOr => $wrap(a | b),
        }
    }};
}

/// A C# binary operator over typed values. `bool` takes only the logical and comparison operators; numbers promote.
pub fn bin(op: SBin, x: SVal, y: SVal) -> Result<SVal, ShopError> {
    use SVal::*;
    if let (Bool(a), Bool(b)) = (x, y) {
        return Ok(match op {
            SBin::BitAnd => Bool(a & b),
            SBin::BitOr => Bool(a | b),
            SBin::Eq => Bool(a == b),
            SBin::Ne => Bool(a != b),
            _ => return Err(ShopError::Kind),
        });
    }
    if x.kind() == SKind::Bool || y.kind() == SKind::Bool {
        return Err(ShopError::Kind);
    }
    let k = promoted(x, y);
    let (x, y) = (implicit(x, k)?, implicit(y, k)?);
    Ok(match (x, y) {
        (F64(a), F64(b)) => float_bin!(op, a, b, F64),
        (F32(a), F32(b)) => float_bin!(op, a, b, F32),
        (I64(a), I64(b)) => int_bin!(op, a, b, I64, i64::MIN),
        (I32(a), I32(b)) => int_bin!(op, a, b, I32, i32::MIN),
        _ => return Err(ShopError::Kind),
    })
}

/// The C# `int` value of a call argument or an index (`int` or `long`).
fn as_i64(v: SVal) -> Result<i64, ShopError> {
    match v {
        SVal::I32(x) => Ok(x as i64),
        SVal::I64(x) => Ok(x),
        _ => Err(ShopError::Kind),
    }
}

fn truthy(v: SVal) -> Result<bool, ShopError> {
    match v {
        SVal::Bool(b) => Ok(b),
        _ => Err(ShopError::Kind),
    }
}

struct Run<'a, E: ShopEnv> {
    env: &'a E,
    inventory: &'a [ItemRecord],
    slots: ShopSlots,
    locals: Vec<SVal>,
}

impl<'a, E: ShopEnv> Run<'a, E> {
    fn index(&self, v: SVal) -> Result<usize, ShopError> {
        let i = as_i64(v)?;
        if i < 0 || i as usize >= self.slots.items.len() {
            return Err(ShopError::Index(i, self.slots.items.len()));
        }
        Ok(i as usize)
    }

    fn eval(&mut self, e: &SExpr) -> Result<SVal, ShopError> {
        Ok(match *e {
            SExpr::I32(v) => SVal::I32(v),
            SExpr::I64(v) => SVal::I64(v),
            SExpr::B(v) => SVal::Bool(v),
            SExpr::F32(v) => SVal::F32(v),
            SExpr::F64(v) => SVal::F64(v),
            SExpr::L(s) => self.locals[s as usize],
            SExpr::PostInc(s) => {
                let old = self.locals[s as usize];
                let new = bin(SBin::Add, old, SVal::I32(1))?;
                self.locals[s as usize] = implicit(new, old.kind())?;
                old
            }
            SExpr::Atom(a) => implicit(self.env.atom(a), atom_kind(a))?,
            SExpr::Call(c, args) => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(as_i64(self.eval(a)?)?);
                }
                let v = match c {
                    ShopCall::InventoryOfStack => {
                        let k = vals[0];
                        let item = self.inventory_item(k)?;
                        SVal::I32(item.stack)
                    }
                    ShopCall::InventoryOfType => {
                        let k = vals[0];
                        let item = self.inventory_item(k)?;
                        SVal::I32(item.type_)
                    }
                    ShopCall::MainPlayerHasItem => SVal::Bool(has_item(self.inventory, vals[0] as i32)),
                    ShopCall::BestiaryGirlIsFairyTorchAvailable => {
                        SVal::Bool(bestiary_girl_is_fairy_torch_available(self.env).map_err(ShopError::Bestiary)?)
                    }
                    other => self.env.call(other, &vals),
                };
                implicit(v, call_kind(c))?
            }
            SExpr::BuyPrice(args) => {
                let mut vals = [0i32; 4];
                for (k, a) in args.iter().enumerate() {
                    vals[k] = match implicit(self.eval(a)?, SKind::Int)? {
                        SVal::I32(x) => x,
                        _ => return Err(ShopError::Kind),
                    };
                }
                SVal::I32(buy_price(vals[0], vals[1], vals[2], vals[3]))
            }
            SExpr::Not(x) => SVal::Bool(!truthy(self.eval(x)?)?),
            SExpr::Cast(kind, x) => {
                let v = self.eval(x)?;
                cast(v, kind)?
            }
            SExpr::AndAlso(a, b) => {
                if !truthy(self.eval(a)?)? {
                    SVal::Bool(false)
                } else {
                    SVal::Bool(truthy(self.eval(b)?)?)
                }
            }
            SExpr::OrElse(a, b) => {
                if truthy(self.eval(a)?)? {
                    SVal::Bool(true)
                } else {
                    SVal::Bool(truthy(self.eval(b)?)?)
                }
            }
            SExpr::Cond(kind, c, a, b) => {
                let v = if truthy(self.eval(c)?)? { self.eval(a)? } else { self.eval(b)? };
                implicit(v, kind)?
            }
            SExpr::Bin(op, a, b) => {
                let x = self.eval(a)?;
                let y = self.eval(b)?;
                bin(op, x, y)?
            }
        })
    }

    fn inventory_item(&self, k: i64) -> Result<&ItemRecord, ShopError> {
        if k < 0 {
            return Err(ShopError::Index(k, self.inventory.len()));
        }
        self.inventory.get(k as usize).ok_or(ShopError::Index(k, self.inventory.len()))
    }

    fn run(&mut self, stmts: &[SStmt]) -> Result<Ctrl, ShopError> {
        for s in stmts {
            match self.exec(s)? {
                Ctrl::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Ctrl::Normal)
    }

    fn int_value(&mut self, e: &SExpr) -> Result<i32, ShopError> {
        match implicit(self.eval(e)?, SKind::Int)? {
            SVal::I32(x) => Ok(x),
            _ => Err(ShopError::Kind),
        }
    }

    fn exec(&mut self, s: &SStmt) -> Result<Ctrl, ShopError> {
        match *s {
            SStmt::Set(slot, kind, e) => {
                let v = self.eval(e)?;
                self.locals[slot as usize] = implicit(v, kind)?;
            }
            SStmt::Block(body) => return self.run(body),
            SStmt::If(c, then, otherwise) => {
                return if truthy(self.eval(c)?)? { self.run(then) } else { self.run(otherwise) };
            }
            SStmt::While(c, body) => loop {
                if !truthy(self.eval(c)?)? {
                    break;
                }
                match self.run(body)? {
                    Ctrl::Break => break,
                    Ctrl::Return => return Ok(Ctrl::Return),
                    Ctrl::Normal | Ctrl::Continue => {}
                }
            },
            SStmt::For(init, cond, step, body) => {
                self.run(init)?;
                loop {
                    if !truthy(self.eval(cond)?)? {
                        break;
                    }
                    match self.run(body)? {
                        Ctrl::Break => break,
                        Ctrl::Return => return Ok(Ctrl::Return),
                        Ctrl::Normal | Ctrl::Continue => {}
                    }
                    self.run(step)?;
                }
            }
            SStmt::Switch(subject, cases, default) => {
                let v = as_i64(self.eval(subject)?)?;
                let hit: Option<&SCase> = cases.iter().find(|c| c.labels.contains(&v));
                let body: &[SStmt] = match hit {
                    Some(c) => c.body,
                    None => default,
                };
                return match self.run(body)? {
                    Ctrl::Break => Ok(Ctrl::Normal),
                    other => Ok(other),
                };
            }
            SStmt::Break => return Ok(Ctrl::Break),
            SStmt::Continue => return Ok(Ctrl::Continue),
            SStmt::Return => return Ok(Ctrl::Return),
            SStmt::Clear(idx) => {
                let i = self.eval(idx)?;
                let i = self.index(i)?;
                self.slots.items[i] = ItemRecord::new_item();
                self.slots.custom_price[i] = None;
                self.slots.special_currency[i] = -1;
            }
            SStmt::Stock(idx, item) => {
                let i = self.eval(idx)?;
                let i = self.index(i)?;
                let t = self.int_value(item)?;
                let mut rec = ItemRecord::new_item();
                apply_defaults(&mut rec, t, self.env)?;
                self.slots.items[i] = rec;
                // SetDefaults resets the two fields outside the record (ResetStats).
                self.slots.custom_price[i] = None;
                self.slots.special_currency[i] = -1;
            }
            SStmt::CustomPrice(idx, value) => {
                let i = self.eval(idx)?;
                let i = self.index(i)?;
                let v = self.int_value(value)?;
                self.slots.custom_price[i] = Some(v);
            }
            SStmt::SpecialCurrency(idx, value) => {
                let i = self.eval(idx)?;
                let i = self.index(i)?;
                let v = self.int_value(value)?;
                self.slots.special_currency[i] = v;
            }
            SStmt::IsAShopItem(idx, value) => {
                let i = self.eval(idx)?;
                let i = self.index(i)?;
                let v = truthy(self.eval(value)?)?;
                self.slots.items[i].is_a_shop_item = v as u8;
            }
        }
        Ok(Ctrl::Normal)
    }
}

/// `Chest.SetupShop(type)` over a fresh shop of `max_items` slots, with the player's inventory and the environment.
pub fn setup_shop<E: ShopEnv>(env: &E, inventory: &[ItemRecord], shop_type: i32, max_items: usize) -> Result<ShopSlots, ShopError> {
    let mut locals: Vec<SVal> = SHOP_LOCAL_KINDS.iter().map(|&k| SVal::zero(k)).collect();
    debug_assert_eq!(locals.len(), SHOP_LOCAL_SLOTS);
    locals[0] = SVal::I32(shop_type);
    let mut run = Run { env, inventory, slots: ShopSlots::new(max_items), locals };
    run.run(SETUP_SHOP)?;
    Ok(run.slots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::bestiary::BestiaryUnlockState;
    use crate::item::stacking::ItemLookups;

    #[derive(Default)]
    struct Fake {
        hard_mode: i32,
        bestiary_discovered: bool,
    }

    impl DefaultsEnv for Fake {
        fn item_count(&self) -> i32 {
            6196
        }
        fn variant_condition(&self, _condition: u8) -> bool {
            false
        }
        fn infected_seed(&self) -> bool {
            false
        }
        fn is_a_material(&self, _id: i32) -> bool {
            false
        }
        fn proj_hook(&self, _id: i32) -> bool {
            false
        }
        fn dye_armor(&self, _id: i32) -> i32 {
            0
        }
        fn dye_hair(&self, _id: i32) -> i32 {
            0
        }
    }

    impl ItemLookups for Fake {
        fn proj_hook(&self, _id: i32) -> bool {
            false
        }
        fn vanity_pet(&self, _buff: i32) -> bool {
            false
        }
        fn light_pet(&self, _buff: i32) -> bool {
            false
        }
    }

    /// Zero (or the fake's value) in the declared kind of each read.
    fn typed(kind: SKind, v: i64) -> SVal {
        match kind {
            SKind::Bool => SVal::Bool(v != 0),
            SKind::Int => SVal::I32(v as i32),
            SKind::Long => SVal::I64(v),
            SKind::Float => SVal::F32(v as f32),
            SKind::Double => SVal::F64(v as f64),
        }
    }

    impl BestiaryEnv for Fake {
        fn unlock_state(&self, _npc_id: i32) -> Result<BestiaryUnlockState, BestiaryError> {
            // Every entry is discovered, or none is (the fairy torch needs 583, 584 and 585).
            Ok(if self.bestiary_discovered { BestiaryUnlockState::CanShowStats } else { BestiaryUnlockState::NotKnownAtAll })
        }
    }

    impl ShopEnv for Fake {
        fn atom(&self, atom: ShopAtom) -> SVal {
            let v = match atom {
                ShopAtom::MainHardMode => self.hard_mode as i64,
                ShopAtom::CustomCurrencyIdDefenderMedals => 42,
                _ => 0,
            };
            typed(atom_kind(atom), v)
        }
        fn call(&self, call: ShopCall, _args: &[i64]) -> SVal {
            typed(call_kind(call), 0)
        }
    }

    /// The player's inventory (59 slots, empty): the coin total reads slots 0..54.
    fn empty_inventory() -> Vec<ItemRecord> {
        vec![ItemRecord::new_item(); 59]
    }

    fn types(slots: &ShopSlots) -> Vec<i32> {
        slots.items.iter().map(|r| r.type_).take_while(|&t| t != 0).collect()
    }

    fn leak<T>(x: T) -> &'static T {
        Box::leak(Box::new(x))
    }

    fn leak_slice<T>(v: Vec<T>) -> &'static [T] {
        Box::leak(v.into_boxed_slice())
    }

    fn run_stmts(env: &Fake, inventory: &[ItemRecord], locals: Vec<SVal>, stmts: &'static [SStmt]) -> Result<Vec<SVal>, ShopError> {
        let mut run = Run { env, inventory, slots: ShopSlots::new(0), locals };
        run.run(stmts)?;
        Ok(run.locals)
    }

    fn eval_in(env: &Fake, e: SExpr) -> Result<SVal, ShopError> {
        let mut run = Run { env, inventory: &[], slots: ShopSlots::new(0), locals: vec![] };
        run.eval(leak(e))
    }

    #[test]
    fn the_first_stock_rows_of_shop_one_come_in_pristine_order() {
        let env = Fake::default();
        let slots = setup_shop(&env, &empty_inventory(), 1, 40).unwrap();
        // Pristine SetupShop case 1: 88, 87, 35, 1991, 3509, 3506, 8, then 28 (no Notsothe bees world, no hard mode).
        let t = types(&slots);
        assert_eq!(&t[..7], &[88, 87, 35, 1991, 3509, 3506, 8]);
        assert_eq!(t[7], 28);
        assert!(!t.contains(&188), "hard mode rows are off");
    }

    #[test]
    fn hard_mode_adds_its_rows() {
        let env = Fake { hard_mode: 1, ..Fake::default() };
        let slots = setup_shop(&env, &empty_inventory(), 1, 40).unwrap();
        assert!(types(&slots).contains(&188));
    }

    #[test]
    fn the_currency_input_reaches_the_slots_that_use_it() {
        let env = Fake::default();
        let slots = setup_shop(&env, &empty_inventory(), 1, 40).unwrap();
        // The defender medal currency is an input (CustomCurrencyID.DefenderMedals); some rows of shop types use it.
        let any_medal = (1..30).any(|k| setup_shop(&env, &empty_inventory(), k, 40).map(|s| s.special_currency.contains(&42)).unwrap_or(false));
        assert!(any_medal, "some shop row uses the defender medal currency");
        assert!(slots.special_currency.iter().any(|&c| c == -1), "rows without a currency keep -1");
    }

    #[test]
    fn a_shop_too_small_for_its_rows_is_an_index_error() {
        let env = Fake::default();
        assert!(matches!(setup_shop(&env, &empty_inventory(), 1, 2), Err(ShopError::Index(_, 2))));
    }

    #[test]
    fn the_fairy_torch_row_of_shop_23_follows_the_bestiary() {
        // Chest.cs case 23: `if (BestiaryGirl_IsFairyTorchAvailable()) array[num++].SetDefaults(4776);` then 4767.
        let all = Fake { bestiary_discovered: true, ..Fake::default() };
        assert!(types(&setup_shop(&all, &empty_inventory(), 23, 40).unwrap()).contains(&4776));
        let none = Fake::default();
        let t = types(&setup_shop(&none, &empty_inventory(), 23, 40).unwrap());
        assert!(!t.contains(&4776));
        assert!(t.contains(&4767));
    }

    #[test]
    fn the_inventory_reads_are_native() {
        let mut inv = empty_inventory();
        inv[0].type_ = 1;
        inv[0].stack = 1;
        assert!(has_item(&inv, 1));
        // A shop run sees the same inventory through `MainPlayerHasItem` (native) and the coin loop.
        let env = Fake::default();
        assert!(setup_shop(&env, &inv, 1, 40).is_ok());
    }

    #[test]
    fn the_declared_kinds_are_the_pristine_ones() {
        // Chest.cs reads: `Main.hardMode` is a bool, `Main.rockLayer` and `Main.worldSurface` are doubles,
        // `Main.maxTilesX` an int, `bestiaryProgressReport.CompletionPercent` a float, `Main.time` a double.
        assert_eq!(atom_kind(ShopAtom::MainHardMode), SKind::Bool);
        assert_eq!(atom_kind(ShopAtom::MainRockLayer), SKind::Double);
        assert_eq!(atom_kind(ShopAtom::MainWorldSurface), SKind::Double);
        assert_eq!(atom_kind(ShopAtom::MainMaxTilesX), SKind::Int);
        assert_eq!(atom_kind(ShopAtom::BestiaryReportCompletionPercent), SKind::Float);
        assert_eq!(atom_kind(ShopAtom::MainTime), SKind::Double);
        assert_eq!(call_kind(ShopCall::InventoryOfStack), SKind::Int);
        assert_eq!(call_kind(ShopCall::MainPlayerHasItem), SKind::Bool);
    }

    #[test]
    fn an_int_expression_wraps_as_csharp_does() {
        let env = Fake::default();
        // int.MaxValue + 1 is int.MinValue in unchecked C#.
        assert_eq!(eval_in(&env, SExpr::Bin(SBin::Add, leak(SExpr::I32(i32::MAX)), leak(SExpr::I32(1)))), Ok(SVal::I32(i32::MIN)));
        // 65536 * 65536 is 0 in int, and 2^32 in long.
        assert_eq!(eval_in(&env, SExpr::Bin(SBin::Mul, leak(SExpr::I32(65536)), leak(SExpr::I32(65536)))), Ok(SVal::I32(0)));
        assert_eq!(eval_in(&env, SExpr::Bin(SBin::Mul, leak(SExpr::I64(65536)), leak(SExpr::I32(65536)))), Ok(SVal::I64(1 << 32)));
        // The int wraps before a widening: (long)(int.MaxValue + 1) is -2147483648.
        let sum = SExpr::Bin(SBin::Add, leak(SExpr::I32(i32::MAX)), leak(SExpr::I32(1)));
        assert_eq!(eval_in(&env, SExpr::Cast(SKind::Long, leak(sum))), Ok(SVal::I64(i32::MIN as i64)));
        // A long cast back to int keeps the low 32 bits.
        assert_eq!(eval_in(&env, SExpr::Cast(SKind::Int, leak(SExpr::I64(0x1_0000_0001)))), Ok(SVal::I32(1)));
        // int.MinValue / -1 overflows in C#.
        assert_eq!(eval_in(&env, SExpr::Bin(SBin::Div, leak(SExpr::I32(i32::MIN)), leak(SExpr::I32(-1)))), Err(ShopError::Overflow));
        assert_eq!(eval_in(&env, SExpr::Bin(SBin::Div, leak(SExpr::I32(7)), leak(SExpr::I32(0)))), Err(ShopError::DivideByZero));
    }

    #[test]
    fn a_float_expression_keeps_its_width() {
        let env = Fake::default();
        // f32 arithmetic rounds in f32: 0.1f + 0.2f is the f32 sum, not the f64 one.
        let f = eval_in(&env, SExpr::Bin(SBin::Add, leak(SExpr::F32(0.1)), leak(SExpr::F32(0.2)))).unwrap();
        assert_eq!(f, SVal::F32(0.1f32 + 0.2f32));
        // A float with a double operand is a double.
        let d = eval_in(&env, SExpr::Bin(SBin::Add, leak(SExpr::F32(0.1)), leak(SExpr::F64(0.2)))).unwrap();
        assert_eq!(d, SVal::F64(0.1f32 as f64 + 0.2));
        // int and float promote to float.
        assert_eq!(eval_in(&env, SExpr::Bin(SBin::Div, leak(SExpr::I32(1)), leak(SExpr::F32(4.0)))), Ok(SVal::F32(0.25)));
    }

    #[test]
    fn the_coin_total_is_a_long_sum_and_an_int_sum_wraps() {
        let env = Fake::default();
        let mut inv = empty_inventory();
        inv[0].stack = 2_000_000_000;
        inv[1].stack = 2_000_000_000;
        // long num2 = 0; num2 += inventory[0].stack; num2 += inventory[1].stack;
        let stmts = leak_slice(vec![
            SStmt::Set(1, SKind::Long, leak(SExpr::I64(0))),
            SStmt::Set(1, SKind::Long, leak(SExpr::Bin(SBin::Add, leak(SExpr::L(1)), leak(SExpr::Call(ShopCall::InventoryOfStack, leak_slice(vec![SExpr::I32(0)])))))),
            SStmt::Set(1, SKind::Long, leak(SExpr::Bin(SBin::Add, leak(SExpr::L(1)), leak(SExpr::Call(ShopCall::InventoryOfStack, leak_slice(vec![SExpr::I32(1)])))))),
            // int total = inventory[0].stack + inventory[1].stack; (wraps)
            SStmt::Set(2, SKind::Int, leak(SExpr::Bin(SBin::Add, leak(SExpr::Call(ShopCall::InventoryOfStack, leak_slice(vec![SExpr::I32(0)]))), leak(SExpr::Call(ShopCall::InventoryOfStack, leak_slice(vec![SExpr::I32(1)])))))),
        ]);
        let locals = run_stmts(&env, &inv, vec![SVal::I32(0), SVal::I64(0), SVal::I32(0)], stmts).unwrap();
        assert_eq!(locals[1], SVal::I64(4_000_000_000));
        assert_eq!(locals[2], SVal::I32(-294_967_296));
    }

    #[test]
    fn a_long_local_takes_an_int_by_widening_and_rejects_a_bool() {
        let env = Fake::default();
        assert_eq!(implicit(SVal::I32(5), SKind::Long), Ok(SVal::I64(5)));
        assert_eq!(implicit(SVal::I64(5), SKind::Int), Err(ShopError::Kind), "no implicit narrowing");
        assert_eq!(implicit(SVal::Bool(true), SKind::Int), Err(ShopError::Kind));
        assert_eq!(eval_in(&env, SExpr::Bin(SBin::Add, leak(SExpr::B(true)), leak(SExpr::I32(1)))), Err(ShopError::Kind));
    }
}
