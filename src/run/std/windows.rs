//! `std::os::windows::ffi`.

use std::ffi::{OsStr, OsString};

pub trait OsStrExt {
    fn encode_wide(&self) -> std::vec::IntoIter<u16>;
}

impl OsStrExt for OsStr {
    fn encode_wide(&self) -> std::vec::IntoIter<u16> {
        let wide: Vec<u16> = self.to_str().unwrap().encode_utf16().collect();
        wide.into_iter()
    }
}

pub trait OsStringExt {
    fn from_wide(wide: &[u16]) -> OsString;
}

impl OsStringExt for OsString {
    fn from_wide(wide: &[u16]) -> OsString {
        OsString::from(String::from_utf16_lossy(wide))
    }
}
