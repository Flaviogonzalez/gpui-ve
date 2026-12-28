use std::{
    ffi::OsStr,
    fmt,
    io::{self, ErrorKind},
    path::Path,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ExitCode(u8);

impl ExitCode {
    pub const SUCCESS: ExitCode = ExitCode(0);
    pub const FAILURE: ExitCode = ExitCode(1);
}

impl From<u8> for ExitCode {
    fn from(it: u8) -> Self {
        ExitCode(it)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ExitStatus(i32);

impl ExitStatus {
    pub fn success(&self) -> bool {
        self.0 == 0
    }

    pub fn code(&self) -> Option<i32> {
        Some(self.0)
    }
}

impl fmt::Display for ExitStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "exit code: {}", self.0)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Output {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
pub struct Stdio(u8);

impl Stdio {
    pub fn piped() -> Self {
        Stdio(0)
    }

    pub fn inherit() -> Self {
        Stdio(1)
    }

    pub fn null() -> Self {
        Stdio(2)
    }
}

/// Nothing is run: it is as if no program was there.
pub struct Command {
    program: String,
    args: Vec<String>,
}

pub struct Child {
    status: ExitStatus,
}

impl Child {
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        Ok(self.status)
    }
}

fn text(it: impl AsRef<OsStr>) -> String {
    it.as_ref().to_string_lossy().into_owned()
}

impl Command {
    pub fn new(program: impl AsRef<OsStr>) -> Self {
        Self {
            program: text(program),
            args: Vec::new(),
        }
    }

    pub fn arg(&mut self, it: impl AsRef<OsStr>) -> &mut Self {
        self.args.push(text(it));
        self
    }

    pub fn args(&mut self, all: impl IntoIterator) -> &mut Self {
        for it in all {
            self.args.push(text(it));
        }
        self
    }

    pub fn env(&mut self, _: impl AsRef<OsStr>, _: impl AsRef<OsStr>) -> &mut Self {
        self
    }

    pub fn current_dir(&mut self, _: impl AsRef<Path>) -> &mut Self {
        self
    }

    pub fn stdin(&mut self, _: Stdio) -> &mut Self {
        self
    }

    pub fn stdout(&mut self, _: Stdio) -> &mut Self {
        self
    }

    pub fn stderr(&mut self, _: Stdio) -> &mut Self {
        self
    }

    pub fn spawn(&mut self) -> io::Result<Child> {
        Err(io::Error::from(ErrorKind::NotFound))
    }

    pub fn output(&mut self) -> io::Result<Output> {
        Err(io::Error::from(ErrorKind::NotFound))
    }

    pub fn status(&mut self) -> io::Result<ExitStatus> {
        Err(io::Error::from(ErrorKind::NotFound))
    }
}

impl fmt::Debug for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.program)?;
        for it in &self.args {
            write!(f, " {it:?}")?;
        }
        Ok(())
    }
}

pub fn id() -> u32 {
    1
}

pub fn exit(code: i32) -> ! {
    __ends(code)
}

pub fn abort() -> ! {
    __ends(134)
}
