use std::{fmt, vec};

pub struct EscapeDefault(vec::IntoIter<u8>);

pub fn escape_default(byte: u8) -> EscapeDefault {
    EscapeDefault::of(&[byte])
}

impl EscapeDefault {
    pub fn of(bytes: &[u8]) -> Self {
        let text: String = bytes.iter().map(|it| it.escape_ascii().to_string()).collect();
        Self(text.into_bytes().into_iter())
    }

    pub fn as_str(&self) -> &str {
        str::from_utf8(self.0.as_slice()).unwrap()
    }
}

impl Clone for EscapeDefault {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl Iterator for EscapeDefault {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        self.0.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.0.len(), Some(self.0.len()))
    }
}

impl DoubleEndedIterator for EscapeDefault {
    fn next_back(&mut self) -> Option<u8> {
        self.0.next_back()
    }
}

impl ExactSizeIterator for EscapeDefault {}

impl fmt::Display for EscapeDefault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
