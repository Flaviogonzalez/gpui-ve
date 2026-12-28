use std::{any::Any, fmt};

/// Where it was is not known.
pub struct PanicHookInfo<'a> {
    payload: &'a (dyn Any + Send),
}

impl PanicHookInfo<'_> {
    pub fn payload(&self) -> &(dyn Any + Send) {
        self.payload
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
