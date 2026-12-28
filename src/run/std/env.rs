use std::{
    cell::RefCell,
    collections::BTreeMap,
    error::Error,
    ffi::{OsStr, OsString},
    fmt, io,
    path::{Path, PathBuf},
};

/// Only the ones that the code sets.
static SET: RefCell<BTreeMap<String, String>> = RefCell::new(BTreeMap::new());

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum VarError {
    NotPresent,
    NotUnicode(OsString),
}

impl fmt::Display for VarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VarError::NotPresent => f.write_str("environment variable not found"),
            VarError::NotUnicode(it) => {
                write!(f, "environment variable was not valid unicode: {it:?}")
            }
        }
    }
}

impl Error for VarError {}

fn name_of(name: impl AsRef<OsStr>) -> String {
    name.as_ref().to_string_lossy().into_owned()
}

pub fn var(name: impl AsRef<OsStr>) -> Result<String, VarError> {
    SET.borrow().get(&name_of(name)).cloned().ok_or(VarError::NotPresent)
}

pub fn var_os(name: impl AsRef<OsStr>) -> Option<OsString> {
    var(name).ok().map(OsString::from)
}

pub fn set_var(name: impl AsRef<OsStr>, value: impl AsRef<OsStr>) {
    SET.borrow_mut().insert(name_of(name), name_of(value));
}

pub fn remove_var(name: impl AsRef<OsStr>) {
    SET.borrow_mut().remove(&name_of(name));
}

pub fn vars() -> std::vec::IntoIter<(String, String)> {
    let all: Vec<(String, String)> = SET.borrow().clone().into_iter().collect();
    all.into_iter()
}

pub fn args() -> std::vec::IntoIter<String> {
    vec!["app".to_string()].into_iter()
}

pub fn args_os() -> std::vec::IntoIter<OsString> {
    vec![OsString::from("app")].into_iter()
}

/// The folder of the project.
pub fn current_dir() -> io::Result<PathBuf> {
    Ok(PathBuf::from(__place(".")))
}

pub fn set_current_dir(path: impl AsRef<Path>) -> io::Result<()> {
    if !std::fs::metadata(&path)?.is_dir() {
        return Err(io::Error::from(io::ErrorKind::NotADirectory));
    }
    __go(path);
    Ok(())
}

pub fn current_exe() -> io::Result<PathBuf> {
    Ok(PathBuf::from(__place("app")))
}

pub fn temp_dir() -> PathBuf {
    let path = PathBuf::from("/tmp");
    std::fs::create_dir_all(&path).ok();
    path
}

pub fn home_dir() -> Option<PathBuf> {
    None
}

pub mod consts {
    pub const OS: &str = __machine("os");
    pub const ARCH: &str = __machine("arch");
    pub const FAMILY: &str = __machine("family");
    pub const EXE_SUFFIX: &str = __machine("exe_suffix");
    pub const EXE_EXTENSION: &str = __machine("exe_extension");
}
