//! Terraria's `UnifiedRandom`, migrated from the decompiled C# implementation.
//!
//! The C ABI uses generation-checked integer handles rather than exposing Rust pointers. During
//! the strangler migration C# keeps an independent instance and compares every public operation;
//! once a caller is native it can use [`UnifiedRandom`] directly and avoid the boundary entirely.

use std::sync::Mutex;

const MSEED: i32 = 161_803_398;
const SAMPLE_SCALE: f64 = 4.656_612_875_245_797e-10;

pub const OK: i32 = 0;
pub const BAD_HANDLE: i32 = -1;
pub const BAD_ARGUMENT: i32 = -2;
pub const PANICKED: i32 = i32::MIN;

#[derive(Clone, Debug, PartialEq)]
pub struct UnifiedRandom {
    inext: u32,
    seed_array: [i32; 56],
}

impl UnifiedRandom {
    pub fn new(seed: i32) -> Self {
        let mut out = Self {
            inext: 0,
            seed_array: [0; 56],
        };
        out.set_seed(seed);
        out
    }

    pub fn set_seed(&mut self, seed: i32) {
        self.seed_array.fill(0);
        // The C# special-cases Int32.MinValue before Math.Abs. Calling i32::abs first would panic
        // in debug builds and is the subtle Math.* dependency omitted by the old plans/17 text.
        let num = if seed == i32::MIN {
            i32::MAX
        } else {
            seed.abs()
        };
        let mut num2 = MSEED.wrapping_sub(num);
        self.seed_array[55] = num2;
        let mut num3 = 1i32;
        for j in 1..55usize {
            let num4 = (21 * j) % 55;
            self.seed_array[num4] = num3;
            num3 = num2.wrapping_sub(num3);
            if num3 < 0 {
                num3 = num3.wrapping_add(i32::MAX);
            }
            num2 = self.seed_array[num4];
        }
        for _ in 1..5 {
            for l in 1..56usize {
                self.seed_array[l] =
                    self.seed_array[l].wrapping_sub(self.seed_array[1 + (l + 30) % 55]);
                if self.seed_array[l] < 0 {
                    self.seed_array[l] = self.seed_array[l].wrapping_add(i32::MAX);
                }
            }
        }
        self.inext = 0;
    }

    /// A generator in the given state (`inext`, `SeedArray`), as read from a managed `UnifiedRandom`.
    pub fn from_state(inext: u32, seed_array: [i32; 56]) -> Result<Self, ()> {
        let mut out = Self { inext: 0, seed_array: [0; 56] };
        out.import_state(inext, seed_array)?;
        Ok(out)
    }

    /// The state to write back into a managed `UnifiedRandom` (`inext`, `SeedArray`).
    pub fn export_state(&self) -> (u32, [i32; 56]) {
        (self.inext, self.seed_array)
    }

    pub fn import_state(&mut self, inext: u32, seed_array: [i32; 56]) -> Result<(), ()> {
        if inext > 55 {
            return Err(());
        }
        self.inext = inext;
        self.seed_array = seed_array;
        Ok(())
    }

    fn internal_sample(&mut self) -> i32 {
        let mut num = self.inext + 1;
        if num > 55 {
            num = 1;
        }
        let mut num2 = num + 21;
        if num2 > 55 {
            num2 -= 55;
        }
        let i = num as usize;
        let i2 = num2 as usize;
        let mut num3 = self.seed_array[i].wrapping_sub(self.seed_array[i2]);
        if num3 == i32::MAX {
            num3 -= 1;
        }
        num3 = num3.wrapping_add((num3 >> 31) & i32::MAX);
        self.seed_array[i] = num3;
        self.inext = num;
        num3
    }

    pub fn peek(&self) -> i32 {
        let mut num = self.inext + 1;
        if num > 55 {
            num = 1;
        }
        let mut num2 = num + 21;
        if num2 > 55 {
            num2 -= 55;
        }
        self.seed_array[num as usize].wrapping_sub(self.seed_array[num2 as usize])
    }

    pub fn next(&mut self) -> i32 {
        self.internal_sample()
    }

    fn sample(&mut self) -> f64 {
        f64::from(self.internal_sample()) * SAMPLE_SCALE
    }

    fn sample_large_range(&mut self) -> f64 {
        let mut value = self.internal_sample();
        if self.internal_sample() % 2 == 0 {
            value = value.wrapping_neg();
        }
        (f64::from(value) + 2_147_483_646.0) / 4_294_967_293.0
    }

    pub fn next_range(&mut self, min: i32, max: i32) -> Result<i32, ()> {
        if min > max {
            return Err(());
        }
        let range = i64::from(max) - i64::from(min);
        if range <= i64::from(i32::MAX) {
            Ok((self.sample() * range as f64) as i32).map(|v| v.wrapping_add(min))
        } else {
            let offset = (self.sample_large_range() * range as f64) as i64;
            Ok(offset.wrapping_add(i64::from(min)) as i32)
        }
    }

    pub fn next_max(&mut self, max: i32) -> Result<i32, ()> {
        if max < 0 {
            return Err(());
        }
        Ok((self.sample() * f64::from(max)) as i32)
    }

    pub fn next_double(&mut self) -> f64 {
        self.sample()
    }

    pub fn next_bytes(&mut self, bytes: &mut [u8]) {
        for byte in bytes {
            *byte = (self.internal_sample() % 256) as u8;
        }
    }
}

struct Slot {
    generation: u32,
    rng: Option<UnifiedRandom>,
}

static REGISTRY: Mutex<Vec<Slot>> = Mutex::new(Vec::new());

fn encode(index: usize, generation: u32) -> u64 {
    (u64::from(generation) << 32) | (index as u64 + 1)
}

fn decode(handle: u64) -> Option<(usize, u32)> {
    let low = (handle & 0xffff_ffff) as u32;
    if low == 0 {
        return None;
    }
    Some(((low - 1) as usize, (handle >> 32) as u32))
}

fn with_rng<R>(handle: u64, f: impl FnOnce(&mut UnifiedRandom) -> R) -> Result<R, i32> {
    let (index, generation) = decode(handle).ok_or(BAD_HANDLE)?;
    let mut slots = REGISTRY.lock().map_err(|_| PANICKED)?;
    let slot = slots.get_mut(index).ok_or(BAD_HANDLE)?;
    if slot.generation != generation {
        return Err(BAD_HANDLE);
    }
    let rng = slot.rng.as_mut().ok_or(BAD_HANDLE)?;
    Ok(f(rng))
}

fn guarded(f: impl FnOnce() -> i32 + std::panic::UnwindSafe) -> i32 {
    std::panic::catch_unwind(f).unwrap_or(PANICKED)
}

#[no_mangle]
pub extern "C" fn trs_rng_create(seed: i32, out_handle: *mut u64) -> i32 {
    if out_handle.is_null() {
        return BAD_ARGUMENT;
    }
    guarded(|| {
        let mut slots = REGISTRY.lock().map_err(|_| PANICKED).unwrap();
        let index = slots
            .iter()
            .position(|s| s.rng.is_none())
            .unwrap_or_else(|| {
                slots.push(Slot {
                    generation: 0,
                    rng: None,
                });
                slots.len() - 1
            });
        let slot = &mut slots[index];
        slot.generation = slot.generation.wrapping_add(1).max(1);
        slot.rng = Some(UnifiedRandom::new(seed));
        unsafe { *out_handle = encode(index, slot.generation) };
        OK
    })
}

#[no_mangle]
pub extern "C" fn trs_rng_destroy(handle: u64) -> i32 {
    guarded(|| {
        let Some((index, generation)) = decode(handle) else {
            return BAD_HANDLE;
        };
        let Ok(mut slots) = REGISTRY.lock() else {
            return PANICKED;
        };
        let Some(slot) = slots.get_mut(index) else {
            return BAD_HANDLE;
        };
        if slot.generation != generation || slot.rng.is_none() {
            return BAD_HANDLE;
        }
        slot.rng = None;
        OK
    })
}

#[no_mangle]
pub extern "C" fn trs_rng_set_seed(handle: u64, seed: i32) -> i32 {
    guarded(|| with_rng(handle, |r| r.set_seed(seed)).map_or_else(|e| e, |_| OK))
}

#[no_mangle]
pub extern "C" fn trs_rng_import_state(
    handle: u64,
    inext: u32,
    seed_array: *const i32,
    len: i32,
) -> i32 {
    if crate::ffi_slice::is_bad(seed_array, 56 as i32) { return BAD_ARGUMENT; }
    if len != 56 || seed_array.is_null() || inext > 55 {
        return BAD_ARGUMENT;
    }
    let mut imported = [0i32; 56];
    unsafe {
        imported.copy_from_slice(crate::ffi_slice::slice(seed_array, 56));
    }
    guarded(|| match with_rng(handle, |r| r.import_state(inext, imported)) {
        Ok(Ok(())) => OK,
        Ok(Err(())) => BAD_ARGUMENT,
        Err(e) => e,
    })
}

/// Writes a handle's state (`inext`, the 56-entry `SeedArray`) so the host can copy it into a managed instance.
#[no_mangle]
pub extern "C" fn trs_rng_export_state(handle: u64, inext: *mut u32, seed_array: *mut i32, len: i32) -> i32 {
    if inext.is_null() || seed_array.is_null() || len != 56 {
        return BAD_ARGUMENT;
    }
    if crate::ffi_slice::is_bad(seed_array as *const i32, 56) { return BAD_ARGUMENT; }
    guarded(|| match with_rng(handle, |r| r.export_state()) {
        Ok((value, array)) => {
            unsafe {
                *inext = value;
                crate::ffi_slice::slice_mut(seed_array, 56).copy_from_slice(&array);
            }
            OK
        }
        Err(e) => e,
    })
}

macro_rules! out_call {
    ($name:ident, $ty:ty, |$rng:ident| $body:expr) => {
        #[no_mangle]
        pub extern "C" fn $name(handle: u64, out: *mut $ty) -> i32 {
            if out.is_null() {
                return BAD_ARGUMENT;
            }
            guarded(|| match with_rng(handle, |$rng| $body) {
                Ok(value) => {
                    unsafe { *out = value };
                    OK
                }
                Err(e) => e,
            })
        }
    };
}

out_call!(trs_rng_peek, i32, |rng| rng.peek());
out_call!(trs_rng_next, i32, |rng| rng.next());
out_call!(trs_rng_next_double, f64, |rng| rng.next_double());

#[no_mangle]
pub extern "C" fn trs_rng_next_max(handle: u64, max: i32, out: *mut i32) -> i32 {
    if out.is_null() || max < 0 {
        return BAD_ARGUMENT;
    }
    guarded(|| match with_rng(handle, |r| r.next_max(max)) {
        Ok(Ok(value)) => {
            unsafe { *out = value };
            OK
        }
        Ok(Err(())) => BAD_ARGUMENT,
        Err(e) => e,
    })
}

#[no_mangle]
pub extern "C" fn trs_rng_next_range(handle: u64, min: i32, max: i32, out: *mut i32) -> i32 {
    if out.is_null() || min > max {
        return BAD_ARGUMENT;
    }
    guarded(|| match with_rng(handle, |r| r.next_range(min, max)) {
        Ok(Ok(value)) => {
            unsafe { *out = value };
            OK
        }
        Ok(Err(())) => BAD_ARGUMENT,
        Err(e) => e,
    })
}

#[no_mangle]
pub extern "C" fn trs_rng_next_bytes(handle: u64, bytes: *mut u8, len: i32) -> i32 {
    if crate::ffi_slice::is_bad(bytes, len as i32) { return BAD_ARGUMENT; }
    if len < 0 || (len > 0 && bytes.is_null()) {
        return BAD_ARGUMENT;
    }
    guarded(|| {
        let slice = if len == 0 {
            &mut []
        } else {
            unsafe { crate::ffi_slice::slice_mut(bytes, len as usize) }
        };
        with_rng(handle, |r| r.next_bytes(slice)).map_or_else(|e| e, |_| OK)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_import_round_trip_continues_the_stream() {
        let mut a = UnifiedRandom::new(4242);
        for _ in 0..77 { a.next(); }
        let (inext, array) = a.export_state();
        let mut b = UnifiedRandom::from_state(inext, array).unwrap();
        for _ in 0..200 { assert_eq!(a.next_max(1000), b.next_max(1000)); }
        let mut handle = 0u64;
        assert_eq!(trs_rng_create(9, &mut handle), OK);
        let mut out_inext = 0u32;
        let mut out_array = [0i32; 56];
        assert_eq!(trs_rng_export_state(handle, &mut out_inext, out_array.as_mut_ptr(), 56), OK);
        assert_eq!((out_inext, out_array), UnifiedRandom::new(9).export_state());
        assert_eq!(trs_rng_export_state(handle, &mut out_inext, out_array.as_mut_ptr(), 55), BAD_ARGUMENT);
        assert_eq!(trs_rng_destroy(handle), OK);
        assert!(UnifiedRandom::from_state(56, [0; 56]).is_err());
    }

    #[test]
    fn known_reference_sequence() {
        let mut rng = UnifiedRandom::new(12346);
        let got: Vec<i32> = (0..8).map(|_| rng.next_max(1000).unwrap()).collect();
        assert_eq!(got, [589, 363, 473, 724, 248, 701, 614, 237]);
    }

    #[test]
    fn every_seed_boundary_is_reproducible() {
        for seed in [i32::MIN, -1, 0, 1, i32::MAX] {
            let mut a = UnifiedRandom::new(seed);
            let mut b = UnifiedRandom::new(seed);
            for _ in 0..1000 {
                assert_eq!(a.next(), b.next());
            }
        }
    }

    #[test]
    fn peek_does_not_advance() {
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(rng.peek(), rng.peek());
        assert_eq!(rng.peek(), rng.next());
    }

    #[test]
    fn large_range_consumes_two_samples() {
        let mut ranged = UnifiedRandom::new(42);
        let _ = ranged.next_range(i32::MIN, i32::MAX).unwrap();
        let after = ranged.next();
        let mut raw = UnifiedRandom::new(42);
        raw.next();
        raw.next();
        assert_eq!(after, raw.next());
    }

    #[test]
    fn byte_generation_matches_raw_modulo() {
        let mut bytes_rng = UnifiedRandom::new(99);
        let mut raw_rng = UnifiedRandom::new(99);
        let mut bytes = [0; 128];
        bytes_rng.next_bytes(&mut bytes);
        let expected: Vec<u8> = (0..128).map(|_| (raw_rng.next() % 256) as u8).collect();
        assert_eq!(bytes, expected.as_slice());
    }

    #[test]
    fn handles_reject_use_after_destroy() {
        let mut handle = 0;
        assert_eq!(trs_rng_create(1, &mut handle), OK);
        let mut value = 0;
        assert_eq!(trs_rng_next(handle, &mut value), OK);
        assert_eq!(trs_rng_destroy(handle), OK);
        assert_eq!(trs_rng_next(handle, &mut value), BAD_HANDLE);
        let mut replacement = 0;
        assert_eq!(trs_rng_create(2, &mut replacement), OK);
        assert_ne!(handle, replacement);
        assert_eq!(trs_rng_destroy(replacement), OK);
    }

    #[test]
    fn imported_state_resumes_exact_stream() {
        let mut source = UnifiedRandom::new(731);
        for _ in 0..19 {
            source.next();
        }
        let mut handle = 0;
        assert_eq!(trs_rng_create(0, &mut handle), OK);
        assert_eq!(
            trs_rng_import_state(handle, source.inext, source.seed_array.as_ptr(), 56),
            OK
        );
        for _ in 0..100 {
            let mut actual = 0;
            assert_eq!(trs_rng_next(handle, &mut actual), OK);
            assert_eq!(actual, source.next());
        }
        assert_eq!(trs_rng_destroy(handle), OK);
    }

    #[test]
    fn rejected_import_does_not_mutate_state() {
        let mut handle = 0;
        assert_eq!(trs_rng_create(91, &mut handle), OK);
        let mut expected = UnifiedRandom::new(91);
        let state = [7i32; 56];
        assert_eq!(trs_rng_import_state(handle, 56, state.as_ptr(), 56), BAD_ARGUMENT);
        assert_eq!(trs_rng_import_state(handle, 0, state.as_ptr(), 55), BAD_ARGUMENT);
        assert_eq!(trs_rng_import_state(handle, 0, std::ptr::null(), 56), BAD_ARGUMENT);
        let mut actual = 0;
        assert_eq!(trs_rng_next(handle, &mut actual), OK);
        assert_eq!(actual, expected.next());
        assert_eq!(trs_rng_destroy(handle), OK);
    }

    #[test]
    fn ffi_rejects_bad_arguments() {
        assert_eq!(trs_rng_create(1, std::ptr::null_mut()), BAD_ARGUMENT);
        let mut handle = 0;
        assert_eq!(trs_rng_create(1, &mut handle), OK);
        assert_eq!(trs_rng_next(handle, std::ptr::null_mut()), BAD_ARGUMENT);
        assert_eq!(trs_rng_next_max(handle, -1, &mut 0), BAD_ARGUMENT);
        assert_eq!(trs_rng_next_range(handle, 2, 1, &mut 0), BAD_ARGUMENT);
        assert_eq!(
            trs_rng_next_bytes(handle, std::ptr::null_mut(), 1),
            BAD_ARGUMENT
        );
        assert_eq!(trs_rng_destroy(handle), OK);
    }
}
