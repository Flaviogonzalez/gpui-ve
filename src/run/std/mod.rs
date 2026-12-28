//! What the standard library has that is only Rust: it is written here as anybody would, and it is
//! followed with the code that uses it. It is never compiled.
//!
//! What is not here is something that the runner knows by itself.

mod ascii;
mod backtrace;
mod cell;
mod cmp;
mod collections;
mod env;
mod ffi;
mod fmt;
mod fs;
mod hint;
mod io;
mod mem;
/// It goes in `sync`.
mod mpsc;
mod net;
mod num;
mod ops;
mod panic;
mod path;
mod process;
/// It goes in `os` and in `ffi`.
mod raw;
mod slice;
mod str;
mod sync;
mod thread;
/// It goes in `os`.
mod windows;
