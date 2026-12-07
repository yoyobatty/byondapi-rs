use crate::static_global::byond;
use std::cell::RefCell;
use std::ffi::CString;

thread_local! {
    /// The message of the last runtime, kept here because nothing on the stack is dropped after Byond_CRASH
    static LAST_MESSAGE: RefCell<CString> = RefCell::new(CString::default());
}

/// Immediately returns a runtime from this context. Nul bytes in the message are dropped.
/// # Safety
///
/// ## This function will immediately longjump to byond, Drop destructors or catch_unwind will be ignored.
/// ## Make sure you drop everything before you call this.
pub unsafe fn byond_runtime<S: Into<Vec<u8>>>(message: S) -> ! {
    let mut bytes = message.into();
    bytes.retain(|&b| b != 0);
    let message = CString::new(bytes).unwrap_or_default();
    // The borrow must end before Byond_CRASH, it never returns to drop it
    let ptr = LAST_MESSAGE.with(|last| {
        *last.borrow_mut() = message;
        last.borrow().as_ptr()
    });
    unsafe { byond().Byond_CRASH(ptr) };
    unreachable!()
}

/// Turns a panic payload from catch_unwind into a message for a runtime
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        format!("Rust panic: {text}")
    } else if let Some(text) = payload.downcast_ref::<String>() {
        format!("Rust panic: {text}")
    } else {
        "Rust panic".to_owned()
    }
}
