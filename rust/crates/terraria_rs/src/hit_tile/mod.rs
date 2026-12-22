//! Plan 72, 10b-9h2c: the tile-damage buffer `HitTile` (pristine HitTile.cs 9-332), native. The player's `hitTile` / `hitReplace` objects stay
//! managed (the client draws the cracks from them); the bridge pins their `data` (`HitTileObject[501]`) and `order` (`int[501]`) arrays and passes
//! `bufferLocation` by reference, so every method below works on the managed buffer in place. The host side is [`HitEnv`]: `HitTile`'s own private
//! static random stream and `lastCrack` (used by `HitTileObject.Clear`), `Main.rand` (`HitTileObject.AddDamage`) and the tile reads of `Prune`.
//! The constructor stays managed (a one-time fill per player).

pub mod ffi;

/// `HitTile.HitTileObject` as laid out by the managed struct.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitObj {
    pub x: i32,
    pub y: i32,
    pub damage: i32,
    pub ty: i32,
    pub time_to_live: i32,
    pub crack_style: i32,
    pub animation_time_elapsed: i32,
    pub dir_x: f32,
    pub dir_y: f32,
}

pub const SLOTS: usize = 501;

/// The unwinding payload of vanilla's `IndexOutOfRangeException` (the host rethrows it).
pub struct OutOfRange;

pub trait HitEnv {
    /// `HitTile.rand.Next(max)` (the class's own stream; created on first use as vanilla does).
    fn hit_rand_next(&mut self, max: i32) -> i32;
    fn last_crack(&mut self) -> i32;
    fn set_last_crack(&mut self, v: i32);
    /// `Main.rand.NextDouble()`.
    fn main_rand_double(&mut self) -> f64;
    /// `Main.tile[x, y]` as `Prune` reads it: an index outside the array throws on the host here; `None` for a null entry, which only throws
    /// where vanilla dereferences it ([`HitEnv::null_tile`]).
    fn tile(&mut self, x: i32, y: i32) -> Option<(bool, i32)>;
    /// Raises the `NullReferenceException` of dereferencing a null tile.
    fn null_tile(&mut self);
}

/// The buffer: `data`, `order` and `bufferLocation` of one `HitTile`.
pub struct Buf<'a> {
    pub data: &'a mut [HitObj],
    pub order: &'a mut [i32],
    pub buffer_location: &'a mut i32,
}

/// `HitTileObject.Clear()`.
fn obj_clear(o: &mut HitObj, env: &mut impl HitEnv) {
    o.x = 0;
    o.y = 0;
    o.damage = 0;
    o.ty = 0;
    o.time_to_live = 0;
    let last = env.last_crack();
    o.crack_style = env.hit_rand_next(4);
    while o.crack_style == last {
        o.crack_style = env.hit_rand_next(4);
    }
    env.set_last_crack(o.crack_style);
}

/// `HitTileObject.AddDamage(damageAmount)`.
fn obj_add_damage(o: &mut HitObj, amount: i32, env: &mut impl HitEnv) {
    o.damage = o.damage.wrapping_add(amount);
    o.time_to_live = 60;
    o.animation_time_elapsed = 0;
    let f = (env.main_rand_double() as f32) * (std::f32::consts::PI * 2.0);
    let (c, s) = ((f as f64).cos() as f32, (f as f64).sin() as f32);
    o.dir_x = c * 2.0;
    o.dir_y = s * 2.0;
}

impl Buf<'_> {
    fn ord(&self, i: usize) -> usize {
        self.order[i] as usize
    }

    /// `TryFinding(x, y, hitType)`.
    pub fn try_finding(&self, x: i32, y: i32, hit_type: i32) -> i32 {
        for i in 0..SLOTS {
            let num = self.ord(i);
            let o = self.data[num];
            if o.ty == hit_type {
                if o.x == x && o.y == y {
                    return num as i32;
                }
            } else if i != 0 && o.ty == 0 {
                break;
            }
        }
        -1
    }

    /// `TryClearingAndPruning(x, y, hitType)`.
    pub fn try_clearing_and_pruning(&mut self, x: i32, y: i32, hit_type: i32, env: &mut impl HitEnv) {
        let num = self.try_finding(x, y, hit_type);
        if num != -1 {
            self.clear(num, env);
            self.prune(env);
        }
    }

    /// `HitObject(x, y, hitType)`.
    pub fn hit_object(&mut self, x: i32, y: i32, hit_type: i32) -> i32 {
        let found = self.try_finding(x, y, hit_type);
        if found != -1 {
            return found;
        }
        let b = *self.buffer_location as usize;
        let o = &mut self.data[b];
        o.x = x;
        o.y = y;
        o.ty = hit_type;
        *self.buffer_location
    }

    /// `UpdatePosition(tileId, x, y)`.
    pub fn update_position(&mut self, tile_id: i32, x: i32, y: i32) {
        if (0..=500).contains(&tile_id) {
            let o = &mut self.data[tile_id as usize];
            o.x = x;
            o.y = y;
        }
    }

    /// `AddDamage(tileId, damageAmount, updateAmount)`.
    pub fn add_damage(&mut self, tile_id: i32, amount: i32, update: bool, env: &mut impl HitEnv) -> i32 {
        if !(0..=500).contains(&tile_id) {
            return 0;
        }
        if tile_id == *self.buffer_location && amount == 0 {
            return 0;
        }
        let t = tile_id as usize;
        if !update {
            return self.data[t].damage.wrapping_add(amount);
        }
        obj_add_damage(&mut self.data[t], amount, env);
        self.sort_slots(tile_id, env);
        self.data[t].damage
    }

    /// `SortSlots(tileId)`.
    fn sort_slots(&mut self, tile_id: i32, env: &mut impl HitEnv) {
        if tile_id == *self.buffer_location {
            *self.buffer_location = self.order[500];
            if tile_id != *self.buffer_location {
                let b = *self.buffer_location as usize;
                obj_clear(&mut self.data[b], env);
            }
            for num in (1..=500).rev() {
                self.order[num] = self.order[num - 1];
            }
            self.order[0] = *self.buffer_location;
        } else {
            let mut num = 0usize;
            while num <= 500 && self.order[num] != tile_id {
                num += 1;
            }
            if num == SLOTS {
                // `tileId` is not in `order`: vanilla's first swap reads `order[501]` and throws (nothing written yet).
                std::panic::panic_any(OutOfRange);
            }
            while num > 1 {
                self.order.swap(num - 1, num);
                num -= 1;
            }
            self.order[1] = tile_id;
        }
    }

    /// `Clear(tileId)`.
    pub fn clear(&mut self, tile_id: i32, env: &mut impl HitEnv) {
        if (0..=500).contains(&tile_id) {
            obj_clear(&mut self.data[tile_id as usize], env);
            let mut i = 0usize;
            while i < 500 && self.order[i] != tile_id {
                i += 1;
            }
            while i < 500 {
                self.order[i] = self.order[i + 1];
                i += 1;
            }
            self.order[500] = tile_id;
        }
    }

    /// `Prune()`.
    pub fn prune(&mut self, env: &mut impl HitEnv) {
        let mut flag = false;
        for i in 0..SLOTS {
            flag |= prune_one(&mut self.data[i], env);
        }
        if !flag {
            return;
        }
        let num = 1usize;
        while flag {
            flag = false;
            for j in num..500 {
                if self.data[self.ord(j)].ty == 0 && self.data[self.ord(j + 1)].ty != 0 {
                    self.order.swap(j, j + 1);
                    flag = true;
                }
            }
        }
    }

    /// `ClearThisTile(x, y)`.
    pub fn clear_this_tile(&mut self, x: i32, y: i32, env: &mut impl HitEnv) {
        for i in 0..SLOTS {
            let num = self.ord(i);
            let o = self.data[num];
            if o.x == x && o.y == y {
                self.clear(i as i32, env);
                self.prune(env);
            }
        }
    }
}

/// `HitTile.Prune(ref HitTileObject)`.
fn prune_one(o: &mut HitObj, env: &mut impl HitEnv) -> bool {
    if o.ty == 0 {
        return false;
    }
    let tile = env.tile(o.x, o.y);
    if o.time_to_live <= 1 {
        obj_clear(o, env);
        return true;
    }
    o.time_to_live = o.time_to_live.wrapping_sub(1);
    let ttl = o.time_to_live as f64;
    if ttl < 12.0 {
        o.damage = o.damage.wrapping_sub(10);
    } else if ttl < 24.0 {
        o.damage = o.damage.wrapping_sub(7);
    } else if ttl < 36.0 {
        o.damage = o.damage.wrapping_sub(5);
    } else if ttl < 48.0 {
        o.damage = o.damage.wrapping_sub(2);
    }
    if o.damage < 0 {
        obj_clear(o, env);
        return true;
    }
    let Some((active, wall)) = tile else {
        env.null_tile();
        return false;
    };
    if o.ty == 1 {
        if !active {
            obj_clear(o, env);
            return true;
        }
    } else if wall == 0 {
        obj_clear(o, env);
        return true;
    }
    false
}
