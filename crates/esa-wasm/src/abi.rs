//! # ABI
//!
//! The functions a host calls, and the rules for the memory they share. Text crosses the
//! boundary as UTF-8 bytes in the module's linear memory:
//!
//! 1. The host calls `esa_alloc(length)` and writes its text at the returned address.
//! 2. It calls `esa_analyze`, `esa_duplicates` or `esa_handles` with that address and length.
//! 3. `esa_analyze` and `esa_duplicates` return the address and length of the response, packed
//!    into one number.
//! 4. The host releases every buffer, its own and the response, with `esa_free`.
//!
//! decision: no binding generator is used. A few functions over bytes need none, and the module
//! then imports nothing from its host.
//! invariant: a panic aborts the module. A host must discard an instance that trapped; its
//! memory is not in a usable state.

use crate::request::{handles, respond};

/// How far the response's address is shifted in the number `esa_analyze` returns; the length is
/// in the bits below.
const ADDRESS_SHIFT: u32 = 32;

/// Reserve `length` bytes for the host to write into.
#[unsafe(no_mangle)]
pub extern "C" fn esa_alloc(length: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; length].into_boxed_slice()).cast()
}

/// Release a buffer that `esa_alloc` or a function that answers a request handed out.
///
/// # Safety
/// `address` and `length` must be exactly what one of those functions returned, and each buffer
/// must be released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn esa_free(address: *mut u8, length: usize) {
    // SAFETY: the caller passes a buffer this module allocated as a boxed slice of this length.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(address, length)) });
}

/// The host's text at an address.
///
/// decision: invalid UTF-8 is replaced, not rejected, as the CLI's file reader does.
///
/// # Safety
/// `address` must point at `length` initialized bytes that stay untouched during the call.
unsafe fn host_text<'a>(address: *const u8, length: usize) -> std::borrow::Cow<'a, str> {
    // SAFETY: guaranteed by the caller.
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(address, length) })
}

/// A response handed to the host: its address in the high 32 bits and its length in the low 32
/// bits. The host releases it with `esa_free`.
fn packed(response: String) -> u64 {
    let response = response.into_boxed_str();
    let response_length = response.len() as u64;
    let response_address = Box::into_raw(response).cast::<u8>() as u64;
    (response_address << ADDRESS_SHIFT) | response_length
}

/// Answer the JSON request at `address` (see `request`). The result holds the response's
/// address in its high 32 bits and its length in its low 32 bits.
///
/// # Safety
/// `address` must point at `length` initialized bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn esa_analyze(address: *const u8, length: usize) -> u64 {
    // SAFETY: guaranteed by the caller.
    packed(respond(&unsafe { host_text(address, length) }))
}

/// Answer the JSON duplicates request at `address` (see `duplicates`), as `esa_analyze` answers
/// an analysis request.
///
/// # Safety
/// `address` must point at `length` initialized bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn esa_duplicates(address: *const u8, length: usize) -> u64 {
    // SAFETY: guaranteed by the caller.
    packed(crate::duplicates::respond(&unsafe {
        host_text(address, length)
    }))
}

/// Whether this module can analyze the file named by the text at `address`: 1 or 0.
///
/// # Safety
/// `address` must point at `length` initialized bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn esa_handles(address: *const u8, length: usize) -> i32 {
    // SAFETY: guaranteed by the caller.
    i32::from(handles(&unsafe { host_text(address, length) }))
}

/// Answer the JSON history request at `address` (see `hotspots`), as `esa_analyze` answers an
/// analysis request. Only the module built with the `hotspots` feature has it.
///
/// # Safety
/// `address` must point at `length` initialized bytes.
#[cfg(feature = "hotspots")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn esa_hotspots(address: *const u8, length: usize) -> u64 {
    // SAFETY: guaranteed by the caller.
    packed(crate::hotspots::respond(&unsafe {
        host_text(address, length)
    }))
}
