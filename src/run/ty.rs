//! The types, as far as they change what the code does: which number it is, what `collect` makes,
//! or which `from` is called.

use crate::read::source::Name;

/// A type without its references. The ones of the code have their whole path, and the others only
/// their name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ty {
    pub name: Name,
    pub args: Vec<Ty>,
}

pub const TUPLE: &str = "()";
pub const ARRAY: &str = "[]";
/// `[T]`, that is a part of a list.
pub const SLICE: &str = "[..]";
/// `*const T` and `*mut T`.
pub const POINTER: &str = "*";
/// `&T`, only where it matters how much something takes.
pub const REFERENCE: &str = "&";
/// `impl Fn() -> T`, with what it returns.
pub const CALL: &str = "fn";
/// `impl Iterator<Item = T>`.
pub const EACH: &str = "Iterator";

/// Nobody said it.
pub static ANY: Ty = Ty {
    name: Vec::new(),
    args: Vec::new(),
};

impl Ty {
    pub fn new(name: &str, args: Vec<Ty>) -> Self {
        Self {
            name: vec![name.to_owned()],
            args,
        }
    }

    /// One of the part of the standard library that is written in `run/std`.
    pub fn of_std(module: &str, name: &str) -> Self {
        Self {
            name: ["std", module, name].map(str::to_owned).to_vec(),
            args: Vec::new(),
        }
    }

    pub fn is_any(&self) -> bool {
        self.name.is_empty()
    }

    /// With what another place says of the same thing.
    pub fn with(self, other: Self) -> Self {
        if self.is_any() {
            return other;
        }
        if self.name != other.name {
            return self;
        }
        let count = self.args.len().max(other.args.len());
        let args = (0..count).map(|it| self.arg(it).clone().with(other.arg(it).clone()));
        Self {
            args: args.collect(),
            name: self.name,
        }
    }

    /// Its name, when it is not of the code.
    pub fn foreign(&self) -> Option<&str> {
        match &self.name[..] {
            [name] => Some(name),
            _ => None,
        }
    }

    pub fn is(&self, name: &str) -> bool {
        self.foreign() == Some(name)
    }

    pub fn arg(&self, index: usize) -> &Ty {
        self.args.get(index).unwrap_or(&ANY)
    }

    /// What is inside of the ones that only hold something.
    pub fn held(&self) -> &Ty {
        match self.foreign() {
            Some("Box" | "Pin" | "Into" | "AsRef" | "Borrow" | "Cow") => self.arg(0).held(),
            _ => self,
        }
    }

    /// The same, also out of what is here as if it was not there.
    pub fn held_all(&self) -> &Ty {
        match self.foreign() {
            Some("ManuallyDrop") => self.arg(0).held_all(),
            _ if !std::ptr::eq(self.held(), self) => self.held().held_all(),
            _ => self,
        }
    }

    /// What going through it gives.
    pub fn item(&self) -> Ty {
        match self.foreign() {
            Some("HashMap" | "BTreeMap") => Self::new(TUPLE, self.args.clone()),
            Some("String") => Self::new("char", Vec::new()),
            Some("Result" | "Option") => self.arg(0).item(),
            Some(TUPLE) => ANY.clone(),
            _ => self.arg(0).clone(),
        }
    }
}

macro_rules! wholes {
    ($($name:ident $ty:ident $text:literal,)+) => {
        /// Which integer it is. `Any` is one that nobody said yet, as a `1` alone.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum Whole { #[default] Any, $($name),+ }

        impl Whole {
            pub fn of(name: &str) -> Option<Self> {
                match name { $($text => Some(Self::$name),)+ _ => None }
            }

            pub fn name(self) -> &'static str {
                match self { Self::Any => "i32", $(Self::$name => $text),+ }
            }

            pub fn bits(self) -> u32 {
                match self { Self::Any => 32, $(Self::$name => $ty::BITS),+ }
            }

            /// What is left of a number that may not fit, as `as` does.
            pub fn wrap(self, number: i128) -> i128 {
                match self { Self::Any => number, $(Self::$name => number as $ty as i128),+ }
            }

            pub fn least(self) -> i128 {
                match self { Self::Any => i32::MIN.into(), $(Self::$name => $ty::MIN as i128),+ }
            }

            pub fn most(self) -> i128 {
                match self { Self::Any => i32::MAX.into(), $(Self::$name => $ty::MAX as i128),+ }
            }

            /// From a number with decimals, which stops at its ends.
            pub fn cut(self, number: f64) -> i128 {
                match self { Self::Any => number as i128, $(Self::$name => number as $ty as i128),+ }
            }

            pub fn write(self, number: i128) -> String {
                match self { Self::U128 => (number as u128).to_string(), _ => number.to_string() }
            }
        }
    };
}

wholes! {
    U8 u8 "u8", U16 u16 "u16", U32 u32 "u32", U64 u64 "u64", U128 u128 "u128", Usize usize "usize",
    I8 i8 "i8", I16 i16 "i16", I32 i32 "i32", I64 i64 "i64", I128 i128 "i128", Isize isize "isize",
}

impl Whole {
    /// The number that is kept. A `u128` is kept by its bits, so half of them are under zero.
    pub fn fits(self, number: i128) -> bool {
        match self {
            Self::Any => true,
            Self::U128 => number >= 0,
            _ => (self.least()..=self.most()).contains(&number),
        }
    }

    /// Whether a number of another type is in this one.
    pub fn fits_from(self, from: Self, number: i128) -> bool {
        match from {
            Self::U128 if number < 0 => matches!(self, Self::U128 | Self::Any),
            _ => self.fits(number),
        }
    }

    pub fn order(self, one: i128, other: i128) -> std::cmp::Ordering {
        match self {
            Self::U128 => (one as u128).cmp(&(other as u128)),
            _ => one.cmp(&other),
        }
    }

    /// The type of what two numbers make, where one can be without its own.
    pub fn with(self, other: Self) -> Self {
        if self == Self::Any { other } else { self }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Float {
    #[default]
    Any,
    F32,
    F64,
}

impl Float {
    pub fn of(name: &str) -> Option<Self> {
        match name {
            "f32" => Some(Self::F32),
            "f64" => Some(Self::F64),
            _ => None,
        }
    }

    pub fn with(self, other: Self) -> Self {
        if self == Self::Any { other } else { self }
    }

    /// With only what fits in it.
    pub fn round(self, number: f64) -> f64 {
        match self {
            Self::F32 => f64::from(number as f32),
            _ => number,
        }
    }
}
