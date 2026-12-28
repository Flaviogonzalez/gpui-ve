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
