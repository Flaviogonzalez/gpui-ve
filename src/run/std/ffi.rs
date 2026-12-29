use std::{
    borrow::Cow,
    error::Error,
    fmt,
    ops::{Deref, Index, RangeFrom},
    str::FromStr,
};

pub use std::os::raw::*;

/// Its bytes, without the last zero.
#[derive(Clone, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CString {
    inside: CStr,
}

#[derive(Clone, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CStr {
    bytes: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NulError(usize, Vec<u8>);

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IntoStringError {
    inner: CString,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FromBytesWithNulError {
    InteriorNul { position: usize },
    NotNulTerminated,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FromVecWithNulError {
    error_kind: FromBytesWithNulError,
    bytes: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FromBytesUntilNulError(());

impl CString {
    pub fn new(text: impl Into<Vec<u8>>) -> Result<CString, NulError> {
        let bytes: Vec<u8> = text.into();
        match bytes.iter().position(|it| *it == 0) {
            Some(at) => Err(NulError(at, bytes)),
            None => Ok(CString {
                inside: CStr { bytes },
            }),
        }
    }

    pub fn as_c_str(&self) -> &CStr {
        &self.inside
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.inside.to_bytes()
    }

    pub fn as_bytes_with_nul(&self) -> Vec<u8> {
        self.inside.to_bytes_with_nul()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.inside.bytes
    }

    pub fn into_bytes_with_nul(self) -> Vec<u8> {
        self.inside.to_bytes_with_nul()
    }

    pub fn from_vec_with_nul(bytes: Vec<u8>) -> Result<CString, FromVecWithNulError> {
        match CStr::from_bytes_with_nul(&bytes) {
            Ok(it) => Ok(it.to_owned()),
            Err(error_kind) => Err(FromVecWithNulError { error_kind, bytes }),
        }
    }

    pub fn into_boxed_c_str(self) -> Box<CStr> {
        self.inside
    }

    pub fn into_string(self) -> Result<String, IntoStringError> {
        match String::from_utf8(self.inside.bytes.clone()) {
            Ok(text) => Ok(text),
            Err(_) => Err(IntoStringError { inner: self }),
        }
    }
}

impl Deref for CString {
    type Target = CStr;

    fn deref(&self) -> &CStr {
        &self.inside
    }
}

impl AsRef<CStr> for CString {
    fn as_ref(&self) -> &CStr {
        &self.inside
    }
}

impl From<&CStr> for CString {
    fn from(it: &CStr) -> Self {
        it.to_owned()
    }
}

impl PartialEq for CString {
    fn eq(&self, other: &CString) -> bool {
        self.to_bytes() == other.to_bytes()
    }
}

/// And each one with the other.
impl PartialEq for CStr {
    fn eq(&self, other: &CStr) -> bool {
        self.bytes.as_slice() == other.to_bytes()
    }
}

impl FromStr for CString {
    type Err = NulError;

    fn from_str(text: &str) -> Result<CString, NulError> {
        CString::new(text)
    }
}

impl Index<RangeFrom<usize>> for CStr {
    type Output = CStr;

    fn index(&self, range: RangeFrom<usize>) -> &CStr {
        &CStr {
            bytes: self.bytes[range].to_vec(),
        }
    }
}

impl fmt::Debug for CString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inside, f)
    }
}

impl CStr {
    pub fn from_bytes_until_nul(bytes: &[u8]) -> Result<&CStr, FromBytesUntilNulError> {
        match bytes.iter().position(|it| *it == 0) {
            Some(at) => Ok(CStr {
                bytes: bytes[..at].to_vec(),
            }),
            None => Err(FromBytesUntilNulError(())),
        }
    }

    pub fn from_bytes_with_nul(bytes: &[u8]) -> Result<&CStr, FromBytesWithNulError> {
        match bytes.iter().position(|it| *it == 0) {
            Some(at) if at + 1 == bytes.len() => Ok(CStr {
                bytes: bytes[..at].to_vec(),
            }),
            Some(position) => Err(FromBytesWithNulError::InteriorNul { position }),
            None => Err(FromBytesWithNulError::NotNulTerminated),
        }
    }

    pub fn to_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn to_bytes_with_nul(&self) -> Vec<u8> {
        let mut bytes = self.bytes.clone();
        bytes.push(0);
        bytes
    }

    pub fn count_bytes(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn to_str(&self) -> Result<&str, std::str::Utf8Error> {
        std::str::from_utf8(&self.bytes)
    }

    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.bytes)
    }

    pub fn into_c_string(self: Box<CStr>) -> CString {
        CString { inside: self }
    }

    pub fn display(&self) -> String {
        self.to_string_lossy().into_owned()
    }

    pub fn to_owned(&self) -> CString {
        CString {
            inside: CStr {
                bytes: self.bytes.clone(),
            },
        }
    }
}

impl fmt::Debug for CStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"")?;
        for chunk in self.bytes.utf8_chunks() {
            for it in chunk.valid().chars() {
                match it {
                    '\0' => write!(f, "\\0")?,
                    '\x01'..='\x7f' => write!(f, "{}", (it as u8).escape_ascii())?,
                    _ => write!(f, "{}", it.escape_debug())?,
                }
            }
            write!(f, "{}", chunk.invalid().escape_ascii())?;
        }
        write!(f, "\"")
    }
}

impl NulError {
    pub fn nul_position(&self) -> usize {
        self.0
    }

    pub fn into_vec(self) -> Vec<u8> {
        self.1
    }
}

impl fmt::Display for NulError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "nul byte found in provided data at position: {}", self.0)
    }
}

impl fmt::Display for IntoStringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("C string contained non-utf8 bytes")
    }
}

impl fmt::Display for FromBytesWithNulError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InteriorNul { position } => {
                write!(
                    f,
                    "data provided contains an interior nul byte at position {position}"
                )
            }
            Self::NotNulTerminated => write!(f, "data provided is not nul terminated"),
        }
    }
}

impl FromVecWithNulError {
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

impl fmt::Display for FromVecWithNulError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.error_kind, f)
    }
}

impl fmt::Display for FromBytesUntilNulError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "data provided does not contain a nul")
    }
}

impl Error for NulError {}
impl Error for FromVecWithNulError {}

impl Error for IntoStringError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.inner.to_str().unwrap_err())
    }
}

impl Error for FromBytesWithNulError {}
impl Error for FromBytesUntilNulError {}
