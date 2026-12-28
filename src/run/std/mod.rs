//! What the standard library has that is only Rust: it is written here as anybody would, and it is
//! followed with the code that uses it. It is never compiled.
//!
//! What is not here is something that the runner knows by itself.

mod cell;
mod env;
mod ffi;
mod fmt;
mod fs;
/// It goes in `sync`.
mod mpsc;
mod net;
mod num;
mod panic;
mod path;
mod process;
mod slice;
mod str;
mod sync;
mod thread;
