use std::fmt;

/// Nobody asks for one in a picture, as when `RUST_BACKTRACE` is not there.
pub struct Backtrace {
    status: BacktraceStatus,
}

#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BacktraceStatus {
    Unsupported,
    Disabled,
    Captured,
}

impl Backtrace {
    pub fn capture() -> Backtrace {
        Backtrace::disabled()
    }

    pub fn force_capture() -> Backtrace {
        Backtrace {
            status: BacktraceStatus::Unsupported,
        }
    }

    pub const fn disabled() -> Backtrace {
        Backtrace {
            status: BacktraceStatus::Disabled,
        }
    }

    pub fn status(&self) -> BacktraceStatus {
        match self.status {
            BacktraceStatus::Disabled => BacktraceStatus::Disabled,
            _ => BacktraceStatus::Unsupported,
        }
    }
}

impl fmt::Debug for Backtrace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.status {
            BacktraceStatus::Disabled => "<disabled>",
            _ => "<unsupported>",
        })
    }
}

impl fmt::Display for Backtrace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.status {
            BacktraceStatus::Disabled => "disabled backtrace",
            _ => "unsupported backtrace",
        })
    }
}
