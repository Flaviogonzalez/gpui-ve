/// The runner makes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Utf8Chunk {
    valid: &str,
    invalid: &[u8],
}

impl Utf8Chunk {
    pub fn valid(&self) -> &str {
        self.valid
    }

    pub fn invalid(&self) -> &[u8] {
        self.invalid
    }
}

/// It knows where it is, besides what is left.
#[derive(Clone)]
pub struct CharIndices<'a> {
    at: usize,
    chars: Chars<'a>,
}

impl<'a> CharIndices<'a> {
    pub fn offset(&self) -> usize {
        self.at
    }

    pub fn as_str(&self) -> &'a str {
        self.chars.as_str()
    }
}

impl Iterator for CharIndices<'_> {
    type Item = (usize, char);

    fn next(&mut self) -> Option<(usize, char)> {
        let it = self.chars.next()?;
        let at = self.at;
        self.at += it.len_utf8();
        Some((at, it))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.chars.size_hint()
    }
}

impl DoubleEndedIterator for CharIndices<'_> {
    fn next_back(&mut self) -> Option<(usize, char)> {
        let it = self.chars.next_back()?;
        Some((self.at + self.chars.as_str().len(), it))
    }
}

impl str {
    pub fn char_indices(&self) -> CharIndices<'_> {
        CharIndices {
            at: 0,
            chars: self.chars(),
        }
    }

    pub fn strip_circumfix(&self, start: impl Pattern, end: impl Pattern) -> Option<&str> {
        self.strip_prefix(start)?.strip_suffix(end)
    }

    pub fn trim_prefix(&self, start: impl Pattern) -> &str {
        self.strip_prefix(start).unwrap_or(self)
    }

    pub fn trim_suffix(&self, end: impl Pattern) -> &str {
        self.strip_suffix(end).unwrap_or(self)
    }
}

/// Those of a `String` that nobody else has.
#[derive(Clone)]
pub struct IntoChars(String);

impl String {
    pub fn into_chars(self) -> IntoChars {
        IntoChars(self)
    }
}

impl IntoChars {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl Iterator for IntoChars {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        let first = self.0.chars().next()?;
        self.0 = self.0[first.len_utf8()..].to_string();
        Some(first)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.chars().size_hint()
    }
}

impl DoubleEndedIterator for IntoChars {
    fn next_back(&mut self) -> Option<char> {
        self.0.pop()
    }
}
