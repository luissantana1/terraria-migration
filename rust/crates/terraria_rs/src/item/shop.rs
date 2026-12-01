//! `Chest.SetupShop(type)` (plans/59 ABI 41): the shop stock, run from the generated table (`shop_table.rs`, from
//! `tools/gen-shop.py`). Values are typed the way C# types them (int and long as i64 here, bool as 0/1, float as f32,
//! double as f64), with C#'s promotion and assignment conversion. The player's inventory is read natively; the world,
//! the NPCs, the bestiary and the travel shop are `ShopEnv` inputs.
//!
//! Limit: int arithmetic is done in 64 bits. The shop's int values are far from 2^31 (the coin total is a `long` by
//! design), so no wrap-around is reached; a value past that range would need the typed int path that this port does not
//! carry.

use super::defaults::{apply_defaults, DefaultsEnv, DefaultsError};
use super::inventory::has_item;
use super::shop_table::{SBin, SCase, SCast, SExpr, SLocalTy, SStmt, ShopAtom, ShopCall, SETUP_SHOP, SHOP_LOCAL_SLOTS};
use super::value::buy_price;
use crate::item_record::ItemRecord;

/// A typed value of the shop body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SVal {
    /// `int`, `long` and `bool` (0 or 1).
    I(i64),
    /// `float`.
    F(f32),
    /// `double`.
    D(f64),
}

impl SVal {
    fn truthy(self) -> bool {
        match self {
            SVal::I(v) => v != 0,
            SVal::F(v) => v != 0.0,
            SVal::D(v) => v != 0.0,
        }
    }
    fn as_i64(self) -> i64 {
        match self {
            SVal::I(v) => v,
            SVal::F(v) => v as i64,
            SVal::D(v) => v as i64,
        }
    }
    fn as_f32(self) -> f32 {
        match self {
            SVal::I(v) => v as f32,
            SVal::F(v) => v,
            SVal::D(v) => v as f32,
        }
    }
    fn as_f64(self) -> f64 {
        match self {
            SVal::I(v) => v as f64,
            SVal::F(v) => v as f64,
            SVal::D(v) => v,
        }
    }
}

/// The inputs the shop reads besides the inventory.
pub trait ShopEnv: DefaultsEnv {
    /// A world, player, NPC or bestiary read (`ShopAtom`), typed by its kind (`F` for the float atoms, `D` for the
    /// double ones, `I` for the rest).
    fn atom(&self, atom: ShopAtom) -> SVal;
    /// An environment call (`ShopCall`), with its int arguments. Returns `I` (bool or int) or `I` for the travel shop's
    /// item type.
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
    /// A slot index past the shop's `maxItems` (pristine's IndexOutOfRange).
    Index(i64, usize),
    /// Integer division or remainder by zero.
    DivideByZero,
    /// A float remainder (not in the table).
    FloatRem,
    /// A call's result of the wrong kind.
    Kind,
    /// A local read before the body declared it.
    Local(u8),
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

fn convert(v: SVal, ty: SLocalTy) -> SVal {
    match ty {
        SLocalTy::Int => SVal::I(v.as_i64() as i32 as i64),
        SLocalTy::Long => SVal::I(v.as_i64()),
        SLocalTy::Bool => SVal::I(v.truthy() as i64),
        SLocalTy::Float => SVal::F(v.as_f32()),
        SLocalTy::Double => SVal::D(v.as_f64()),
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
        let i = v.as_i64();
        if i < 0 || i as usize >= self.slots.items.len() {
            return Err(ShopError::Index(i, self.slots.items.len()));
        }
        Ok(i as usize)
    }

    fn eval(&mut self, e: &SExpr) -> Result<SVal, ShopError> {
        Ok(match *e {
            SExpr::I(v) => SVal::I(v),
            SExpr::F(v) => SVal::F(v),
            SExpr::D(v) => SVal::D(v),
            SExpr::L(s) => self.locals[s as usize],
            SExpr::PostInc(s) => {
                let old = self.locals[s as usize];
                self.locals[s as usize] = match old {
                    SVal::I(v) => SVal::I(v.wrapping_add(1)),
                    SVal::F(v) => SVal::F(v + 1.0),
                    SVal::D(v) => SVal::D(v + 1.0),
                };
                old
            }
            SExpr::Atom(ShopAtom::MaxItems) => SVal::I(self.slots.items.len() as i64),
            SExpr::Atom(a) => self.env.atom(a),
            SExpr::FAtom(a) => SVal::F(self.env.atom(a).as_f32()),
            SExpr::DAtom(a) => SVal::D(self.env.atom(a).as_f64()),
            SExpr::Call(c, args) => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(a)?.as_i64());
                }
                match c {
                    ShopCall::InventoryOfStack => {
                        let k = vals[0] as usize;
                        SVal::I(self.inventory.get(k).ok_or(ShopError::Index(vals[0], self.inventory.len()))?.stack as i64)
                    }
                    ShopCall::InventoryOfType => {
                        let k = vals[0] as usize;
                        SVal::I(self.inventory.get(k).ok_or(ShopError::Index(vals[0], self.inventory.len()))?.type_ as i64)
                    }
                    ShopCall::MainPlayerHasItem => SVal::I(has_item(self.inventory, vals[0] as i32) as i64),
                    other => self.env.call(other, &vals),
                }
            }
            SExpr::BuyPrice(args) => {
                let mut vals = [0i32; 4];
                for (k, a) in args.iter().enumerate() {
                    vals[k] = self.eval(a)?.as_i64() as i32;
                }
                SVal::I(buy_price(vals[0], vals[1], vals[2], vals[3]) as i64)
            }
            SExpr::Not(x) => SVal::I((!self.eval(x)?.truthy()) as i64),
            SExpr::Cast(kind, x) => {
                let v = self.eval(x)?;
                match kind {
                    SCast::Long => SVal::I(v.as_i64()),
                    SCast::Int => SVal::I(v.as_i64() as i32 as i64),
                    SCast::Float => SVal::F(v.as_f32()),
                    SCast::Double => SVal::D(v.as_f64()),
                }
            }
            SExpr::AndAlso(a, b) => {
                if !self.eval(a)?.truthy() {
                    SVal::I(0)
                } else {
                    SVal::I(self.eval(b)?.truthy() as i64)
                }
            }
            SExpr::OrElse(a, b) => {
                if self.eval(a)?.truthy() {
                    SVal::I(1)
                } else {
                    SVal::I(self.eval(b)?.truthy() as i64)
                }
            }
            SExpr::Cond(c, a, b) => {
                if self.eval(c)?.truthy() {
                    self.eval(a)?
                } else {
                    self.eval(b)?
                }
            }
            SExpr::Bin(op, a, b) => {
                let x = self.eval(a)?;
                let y = self.eval(b)?;
                bin(op, x, y)?
            }
        })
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

    fn exec(&mut self, s: &SStmt) -> Result<Ctrl, ShopError> {
        match *s {
            SStmt::Set(slot, ty, e) => {
                let v = self.eval(e)?;
                self.locals[slot as usize] = convert(v, ty);
            }
            SStmt::Block(body) => return self.run(body),
            SStmt::If(c, then, otherwise) => {
                return if self.eval(c)?.truthy() { self.run(then) } else { self.run(otherwise) };
            }
            SStmt::While(c, body) => loop {
                if !self.eval(c)?.truthy() {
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
                    if !self.eval(cond)?.truthy() {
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
                let v = self.eval(subject)?.as_i64();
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
                let t = self.eval(item)?.as_i64() as i32;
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
                let v = self.eval(value)?.as_i64() as i32;
                self.slots.custom_price[i] = Some(v);
            }
            SStmt::SpecialCurrency(idx, value) => {
                let i = self.eval(idx)?;
                let i = self.index(i)?;
                let v = self.eval(value)?.as_i64() as i32;
                self.slots.special_currency[i] = v;
            }
            SStmt::IsAShopItem(idx, value) => {
                let i = self.eval(idx)?;
                let i = self.index(i)?;
                let v = self.eval(value)?.truthy();
                self.slots.items[i].is_a_shop_item = v as u8;
            }
        }
        Ok(Ctrl::Normal)
    }
}

/// C# binary operators over typed values: the wider type wins (double, then float, then int).
fn bin(op: SBin, x: SVal, y: SVal) -> Result<SVal, ShopError> {
    let is_d = matches!(x, SVal::D(_)) || matches!(y, SVal::D(_));
    let is_f = matches!(x, SVal::F(_)) || matches!(y, SVal::F(_));
    if is_d {
        let (a, b) = (x.as_f64(), y.as_f64());
        return Ok(match op {
            SBin::Add => SVal::D(a + b),
            SBin::Sub => SVal::D(a - b),
            SBin::Mul => SVal::D(a * b),
            SBin::Div => SVal::D(a / b),
            SBin::Rem => SVal::D(a % b),
            SBin::Eq => SVal::I((a == b) as i64),
            SBin::Ne => SVal::I((a != b) as i64),
            SBin::Lt => SVal::I((a < b) as i64),
            SBin::Le => SVal::I((a <= b) as i64),
            SBin::Gt => SVal::I((a > b) as i64),
            SBin::Ge => SVal::I((a >= b) as i64),
            SBin::BitAnd | SBin::BitOr => return Err(ShopError::Kind),
        });
    }
    if is_f {
        let (a, b) = (x.as_f32(), y.as_f32());
        return Ok(match op {
            SBin::Add => SVal::F(a + b),
            SBin::Sub => SVal::F(a - b),
            SBin::Mul => SVal::F(a * b),
            SBin::Div => SVal::F(a / b),
            SBin::Rem => return Err(ShopError::FloatRem),
            SBin::Eq => SVal::I((a == b) as i64),
            SBin::Ne => SVal::I((a != b) as i64),
            SBin::Lt => SVal::I((a < b) as i64),
            SBin::Le => SVal::I((a <= b) as i64),
            SBin::Gt => SVal::I((a > b) as i64),
            SBin::Ge => SVal::I((a >= b) as i64),
            SBin::BitAnd | SBin::BitOr => return Err(ShopError::Kind),
        });
    }
    let (a, b) = (x.as_i64(), y.as_i64());
    Ok(SVal::I(match op {
        SBin::Add => a.wrapping_add(b),
        SBin::Sub => a.wrapping_sub(b),
        SBin::Mul => a.wrapping_mul(b),
        SBin::Div => {
            if b == 0 {
                return Err(ShopError::DivideByZero);
            }
            a.wrapping_div(b)
        }
        SBin::Rem => {
            if b == 0 {
                return Err(ShopError::DivideByZero);
            }
            a.wrapping_rem(b)
        }
        SBin::Eq => (a == b) as i64,
        SBin::Ne => (a != b) as i64,
        SBin::Lt => (a < b) as i64,
        SBin::Le => (a <= b) as i64,
        SBin::Gt => (a > b) as i64,
        SBin::Ge => (a >= b) as i64,
        SBin::BitAnd => a & b,
        SBin::BitOr => a | b,
    }))
}

/// `Chest.SetupShop(type)` over a fresh shop of `max_items` slots, with the player's inventory and the environment.
pub fn setup_shop<E: ShopEnv>(env: &E, inventory: &[ItemRecord], shop_type: i64, max_items: usize) -> Result<ShopSlots, ShopError> {
    let mut run = Run {
        env,
        inventory,
        slots: ShopSlots::new(max_items),
        locals: vec![SVal::I(0); SHOP_LOCAL_SLOTS],
    };
    run.locals[0] = SVal::I(shop_type);
    run.run(SETUP_SHOP)?;
    Ok(run.slots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::defaults::apply_defaults;
    use crate::item::stacking::ItemLookups;

    #[derive(Default)]
    struct Fake {
        hard_mode: i64,
    }

    impl DefaultsEnv for Fake {
        fn item_count(&self) -> i32 {
            6196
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

    impl ShopEnv for Fake {
        fn atom(&self, atom: ShopAtom) -> SVal {
            match atom {
                ShopAtom::MainHardMode => SVal::I(self.hard_mode),
                ShopAtom::CustomCurrencyIdDefenderMedals => SVal::I(42),
                _ => SVal::I(0),
            }
        }
        fn call(&self, _call: ShopCall, _args: &[i64]) -> SVal {
            SVal::I(0)
        }
    }

    /// The player's inventory (59 slots, empty): the coin total reads slots 0..54.
    fn empty_inventory() -> Vec<ItemRecord> {
        vec![ItemRecord::new_item(); 59]
    }

    fn types(slots: &ShopSlots) -> Vec<i32> {
        slots.items.iter().map(|r| r.type_).take_while(|&t| t != 0).collect()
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
        let env = Fake { hard_mode: 1 };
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
    fn the_inventory_reads_are_native() {
        let mut inv = empty_inventory();
        inv[0].type_ = 1;
        inv[0].stack = 1;
        assert!(has_item(&inv, 1));
        // A shop run sees the same inventory through `MainPlayerHasItem` (native) and the coin loop.
        let env = Fake::default();
        assert!(setup_shop(&env, &inv, 1, 40).is_ok());
    }
}
