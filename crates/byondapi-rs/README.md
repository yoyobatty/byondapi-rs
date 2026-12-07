# BYONDAPI-rs - Safe rust bindings for BYONDAPI

This crate implements a rusty safe API for using BYONDAPI. It needs BYOND 516.1674 or newer, the version of the
bundled `byondapi.h`. Older versions are missing functions the library looks up, so it won't load on them.

# WARNING

This library automatically initializes on the first function call, using OnceCell. This initialization can fail
in one circumstance: where the symbols needed by the BYONDAPI are not found in the current executable.

The only sane way to handle this is to panic, which will inevitably unwind across the FFI barrier, which is **undefined
behavior**.

There's two ways to fix this and I've chosen the second:
1. Make the library API substantially worse by forcing every function to take an argument to a library struct.
2. Wait for bindgen to [stabilize the C-unwind abi](https://github.com/rust-lang/rust-bindgen/issues/2581)

## Reference counting

Since 516.1674 every reference Byondapi hands out is a normal one that has to be given back.

- Every `ByondValue` holds one reference and gives it back when dropped. `clone()` adds one for the copy.
- Values that come back from byondapi calls (`read_var`, `call`, `get_list`, `new_str`...) already hold their
  reference, so there's nothing to add.
- Returning a value from a `#[bind]` function hands its reference to BYOND, so it isn't dropped on our side.
- Null, numbers and turfs aren't refcounted. Building and dropping them doesn't call into BYOND at all.
- `get_refcount()` always reads 0 for strings. Use DM's `refcount()` to check a string's references.

## Testing

In order to successfully run cargo test, you must have the following files from the most recent BYOND version
in your library search path. For Windows, I recommend copying

For Windows, I recommend copying the following files to the crate root, `crates/byondapi-rs/`:
 - `byond/bin/byondcore.dll`
 - `byond/bin/byondext.dll`
 - `byond/bin/byondwin.dll`

For Linux, ensure these are in your `LD_LIBRARY_PATH`:
 - `byond/bin/libbyond.so`
 - `byond/bin/libext.so`

Failure to do this will result in an error when trying to run tests.