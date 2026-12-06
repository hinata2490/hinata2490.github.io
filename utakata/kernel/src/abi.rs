//! C ABI for WebAssembly hosts. Deliberately tiny so that no binding generator
//! is needed:
//!
//! ```text
//! ptr = uk_alloc(len)            host writes the UTF-8 JSON request at ptr
//! n   = uk_call(ptr, len)        returns the response length in bytes
//! out = uk_out_ptr()             response bytes live here until the next uk_call
//! uk_free(ptr, len)
//! ```
//!
//! If the kernel panics, the message is kept and can be read with
//! `uk_panic_ptr` / `uk_panic_len` after the trap.

use crate::api::Session;
use std::cell::RefCell;

thread_local! {
    static SESSION: RefCell<Session> = RefCell::new(Session::new());
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static PANIC: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn install_panic_hook() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let msg = info.to_string();
            PANIC.with(|p| {
                if let Ok(mut p) = p.try_borrow_mut() {
                    *p = msg.into_bytes();
                }
            });
        }));
    });
}

#[no_mangle]
pub extern "C" fn uk_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len.max(1));
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// # Safety
/// `ptr`/`len` must come from a matching `uk_alloc(len)` and not be freed twice.
#[no_mangle]
pub unsafe extern "C" fn uk_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
    }
}

/// # Safety
/// `ptr` must point to `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn uk_call(ptr: *const u8, len: usize) -> usize {
    install_panic_hook();
    let bytes: &[u8] = if ptr.is_null() || len == 0 { &[] } else { std::slice::from_raw_parts(ptr, len) };
    let request = String::from_utf8_lossy(bytes);
    let response = SESSION.with(|s| s.borrow_mut().handle(&request));
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        *o = response.into_bytes();
        o.len()
    })
}

#[no_mangle]
pub extern "C" fn uk_out_ptr() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn uk_panic_ptr() -> *const u8 {
    PANIC.with(|p| p.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn uk_panic_len() -> usize {
    PANIC.with(|p| p.borrow().len())
}
