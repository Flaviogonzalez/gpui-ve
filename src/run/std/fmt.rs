use std::{fmt, marker::PhantomData};

pub struct FromFn<F>(F);

pub fn from_fn<F>(by: F) -> FromFn<F> {
    FromFn(by)
}

impl<F> fmt::Display for FromFn<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (self.0)(f)
    }
}

impl<F> fmt::Debug for FromFn<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (self.0)(f)
    }
}

/// Where a number is written, one digit after the other. The runner writes it at once.
pub struct NumBuffer<T>(PhantomData<T>);

impl<T> NumBuffer<T> {
    pub const fn new() -> Self {
        NumBuffer(PhantomData)
    }
}

impl<T> Default for NumBuffer<T> {
    fn default() -> Self {
        NumBuffer::new()
    }
}

impl<T> fmt::Debug for NumBuffer<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NumBuffer")
    }
}
