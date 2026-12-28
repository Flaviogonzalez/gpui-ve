//! A color, as it is written in a description: `#rrggbb`, or `#rrggbbaa` with its opacity.

/// `0xrrggbbaa`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u32);

impl Color {
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let number = u32::from_str_radix(digits, 16).ok()?;
        match digits.len() {
            6 => Some(Self(number << 8 | 0xff)),
            8 => Some(Self(number)),
            _ => None,
        }
    }

    /// The Rust expression for it. It is an `Rgba`, which GPUI turns into its other colors.
    pub fn code(self) -> String {
        format!("rgba(0x{:08x})", self.0)
    }
}
