//! Borrowing of caller-supplied arrays at the FFI boundary.
//!
//! `std::slice::from_raw_parts` is undefined behaviour for a null pointer even with length 0, and an empty array
//! marshals as a null pointer on some P/Invoke paths. These helpers make a zero length the empty slice without
//! touching the pointer. A null pointer with a positive length is still the caller's error: each entry point rejects it
//! with `is_bad` before it borrows, so the helpers never see it.

/// Borrows `len` elements at `ptr`. A zero length returns the empty slice regardless of `ptr`.
///
/// # Safety
/// When `len > 0`, `ptr` must be non-null, aligned, and valid for `len` reads for the returned lifetime.
pub(crate) unsafe fn slice<'a, T>(ptr: *const T, len: usize) -> &'a [T] {
    if len == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(ptr, len)
    }
}

/// Mutable form of [`slice`].
///
/// # Safety
/// When `len > 0`, `ptr` must be non-null, aligned, and valid for `len` writes for the returned lifetime.
pub(crate) unsafe fn slice_mut<'a, T>(ptr: *mut T, len: usize) -> &'a mut [T] {
    if len == 0 {
        &mut []
    } else {
        std::slice::from_raw_parts_mut(ptr, len)
    }
}

/// True when a caller-supplied array cannot be borrowed: a negative count, or a null pointer with a positive count.
/// Entry points return their error code for this case before they borrow.
pub(crate) fn is_bad<T>(ptr: *const T, count: i32) -> bool {
    count < 0 || (count > 0 && ptr.is_null())
}
