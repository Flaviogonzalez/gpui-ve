//! Lengths and durations, which are numbers that mean nothing without their unit.

use serde::{Deserialize, Serialize};

/// `{"px": 200}`, `{"rem": 1.5}`, `{"relative": 0.5}` or `"auto"`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Length {
    Px(f64),
    /// Times the size of the root font.
    Rem(f64),
    /// A fraction of the parent: `0.5` is half of it.
    Relative(f64),
    /// Decided by the layout.
    Auto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Px,
    Rem,
    Relative,
    Auto,
}

/// `{"ms": 300}`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Duration {
    Ms(u64),
}

impl Unit {
    /// What fits in GPUI's `Pixels`, `Rems`, `AbsoluteLength`, `DefiniteLength` and `Length`.
    pub const PIXELS: &[Unit] = &[Unit::Px];
    pub const REMS: &[Unit] = &[Unit::Rem];
    pub const ABSOLUTE: &[Unit] = &[Unit::Px, Unit::Rem];
    pub const DEFINITE: &[Unit] = &[Unit::Px, Unit::Rem, Unit::Relative];
    pub const ALL: &[Unit] = &[Unit::Px, Unit::Rem, Unit::Relative, Unit::Auto];
}

impl Length {
    pub fn unit(self) -> Unit {
        match self {
            Length::Px(_) => Unit::Px,
            Length::Rem(_) => Unit::Rem,
            Length::Relative(_) => Unit::Relative,
            Length::Auto => Unit::Auto,
        }
    }

    /// The Rust expression for it, with the functions of GPUI.
    pub fn code(self) -> String {
        match self {
            Length::Px(value) => format!("px({value:?})"),
            Length::Rem(value) => format!("rems({value:?})"),
            Length::Relative(value) => format!("relative({value:?})"),
            Length::Auto => "auto()".into(),
        }
    }
}

impl Duration {
    /// The Rust expression for it. The whole path, because GPUI doesn't bring the type.
    pub fn code(self) -> String {
        let Duration::Ms(value) = self;
        format!("std::time::Duration::from_millis({value})")
    }
}

/// The style methods of GPUI that take a length, by the units they accept.
pub const LENGTH_METHODS: &[(&[Unit], &[&str])] = &[
    (
        Unit::ALL,
        &[
            "w",
            "h",
            "size",
            "min_w",
            "min_h",
            "min_size",
            "max_w",
            "max_h",
            "max_size",
            "m",
            "mt",
            "mr",
            "mb",
            "ml",
            "mx",
            "my",
            "top",
            "right",
            "bottom",
            "left",
            "inset",
            "flex_basis",
        ],
    ),
    (
        Unit::DEFINITE,
        &[
            "p",
            "pt",
            "pr",
            "pb",
            "pl",
            "px",
            "py",
            "gap",
            "gap_x",
            "gap_y",
            "line_height",
        ],
    ),
    (
        Unit::ABSOLUTE,
        &[
            "text_size",
            "border",
            "border_t",
            "border_r",
            "border_b",
            "border_l",
            "border_x",
            "border_y",
            "rounded",
            "rounded_t",
            "rounded_r",
            "rounded_b",
            "rounded_l",
            "rounded_tl",
            "rounded_tr",
            "rounded_bl",
            "rounded_br",
        ],
    ),
];

/// The units a style method accepts, or `None` when it doesn't take a length.
pub fn units_of(method: &str) -> Option<&'static [Unit]> {
    LENGTH_METHODS
        .iter()
        .find(|(_, methods)| methods.contains(&method))
        .map(|(units, _)| *units)
}
