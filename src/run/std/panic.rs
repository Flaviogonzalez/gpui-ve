use std::{any::Any, fmt};

pub struct PanicHookInfo<'a> {
    payload: &'a (dyn Any + Send),
    location: Option<Location<'a>>,
}

/// The runner makes the ones of `Location::caller()`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Location<'a> {
    file: &'a str,
    line: u32,
    col: u32,
}

impl Location<'_> {
    pub fn file(&self) -> &str {
        self.file
    }

    pub fn line(&self) -> u32 {
        self.line
    }

    pub fn column(&self) -> u32 {
        self.col
    }
}

impl fmt::Display for Location<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.col)
    }
}

impl PanicHookInfo<'_> {
    pub fn payload(&self) -> &(dyn Any + Send) {
        self.payload
    }

    /// Only the macros say it.
    pub fn location(&self) -> Option<&Location<'_>> {
        self.location.as_ref()
    }

    pub fn payload_as_str(&self) -> Option<&str> {
        if let Some(it) = self.payload.downcast_ref::<&str>() {
            Some(it)
        } else if let Some(it) = self.payload.downcast_ref::<String>() {
            Some(it)
        } else {
            None
        }
    }
}

impl fmt::Display for PanicHookInfo<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("panicked at ")?;
        if let Some(it) = &self.location {
            write!(f, "{it}:")?;
        }
        if let Some(it) = self.payload_as_str() {
            write!(f, "\n{it}")?;
        }
        Ok(())
    }
}
