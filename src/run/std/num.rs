use std::{
    fmt,
    iter::{Product, Sum},
    ops::*,
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Wrapping<T>(pub T);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Saturating<T>(pub T);

macro_rules! all_of {
    ($($type:ident $trait:ident $name:ident $method:ident $start:literal,)+) => {
        $(
            impl<T> $trait for $type<T> {
                fn $name<I: Iterator>(all: I) -> $type<T> {
                    let start: $type<T> = $type($start as T);
                    all.fold(start, |whole, it| $type(whole.0.$method(it.0)))
                }
            }
        )+
    };
}

/// The methods of a number, that give another one, and those that say something of it.
macro_rules! of_a_number {
    ($type:ident: $($same:ident)+; $($says:ident -> $gives:ty,)+) => {
        impl<T> $type<T> {
            $(
                pub fn $same(self) -> $type<T> {
                    $type(self.0.$same())
                }
            )+

            $(
                pub fn $says(self) -> $gives {
                    self.0.$says()
                }
            )+

            pub fn rotate_left(self, by: u32) -> $type<T> {
                $type(self.0.rotate_left(by))
            }

            pub fn rotate_right(self, by: u32) -> $type<T> {
                $type(self.0.rotate_right(by))
            }

            pub fn is_power_of_two(self) -> bool {
                self.0.is_power_of_two()
            }
        }
    };
    ($($type:ident)+) => {
        $(
            of_a_number! {
                $type:
                signum swap_bytes reverse_bits to_be to_le;
                count_ones -> u32,
                count_zeros -> u32,
                leading_zeros -> u32,
                trailing_zeros -> u32,
                is_positive -> bool,
                is_negative -> bool,
            }
        )+
    };
}

of_a_number! { Wrapping Saturating }

impl<T> Wrapping<T> {
    pub const MIN: Self = Self(T::MIN);
    pub const MAX: Self = Self(T::MAX);
    pub const BITS: u32 = T::BITS;

    pub fn abs(self) -> Self {
        Self(self.0.wrapping_abs())
    }

    pub fn pow(self, by: u32) -> Self {
        Self(self.0.wrapping_pow(by))
    }
}

impl<T> Saturating<T> {
    pub const MIN: Self = Self(T::MIN);
    pub const MAX: Self = Self(T::MAX);
    pub const BITS: u32 = T::BITS;

    pub fn abs(self) -> Self {
        Self(self.0.saturating_abs())
    }

    pub fn pow(self, by: u32) -> Self {
        Self(self.0.saturating_pow(by))
    }
}

all_of! {
    Wrapping Sum sum wrapping_add 0,
    Wrapping Product product wrapping_mul 1,
    Saturating Sum sum saturating_add 0,
    Saturating Product product saturating_mul 1,
}

macro_rules! operators {
    ($type:ident: $($trait:ident $name:ident $assigns:ident $set:ident $method:ident,)+) => {
        $(
            impl<T> $trait for $type<T> {
                type Output = $type<T>;

                fn $name(self, other: $type<T>) -> $type<T> {
                    $type(self.0.$method(other.0))
                }
            }

            impl<T> $assigns for $type<T> {
                fn $set(&mut self, other: $type<T>) {
                    self.0 = self.0.$method(other.0);
                }
            }

            impl<T> $assigns<T> for $type<T> {
                fn $set(&mut self, other: T) {
                    self.0 = self.0.$method(other);
                }
            }
        )+
    };
}

macro_rules! same_for_both {
    ($($type:ident)+) => {
        $(
            operators! {
                $type:
                BitXor bitxor BitXorAssign bitxor_assign bitxor,
                BitOr bitor BitOrAssign bitor_assign bitor,
                BitAnd bitand BitAndAssign bitand_assign bitand,
            }

            impl<T> Not for $type<T> {
                type Output = $type<T>;

                fn not(self) -> $type<T> {
                    $type(!self.0)
                }
            }

            impl<T> From<T> for $type<T> {
                fn from(it: T) -> Self {
                    $type(it)
                }
            }

            same_for_both! { $type: Debug Display LowerHex UpperHex Binary Octal }
        )+
    };
    ($type:ident: $($trait:ident)+) => {
        $(
            impl<T> fmt::$trait for $type<T> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    fmt::$trait::fmt(&self.0, f)
                }
            }
        )+
    };
}

same_for_both! { Wrapping Saturating }

operators! {
    Wrapping:
    Add add AddAssign add_assign wrapping_add,
    Sub sub SubAssign sub_assign wrapping_sub,
    Mul mul MulAssign mul_assign wrapping_mul,
    Div div DivAssign div_assign wrapping_div,
    Rem rem RemAssign rem_assign wrapping_rem,
}

operators! {
    Saturating:
    Add add AddAssign add_assign saturating_add,
    Sub sub SubAssign sub_assign saturating_sub,
    Mul mul MulAssign mul_assign saturating_mul,
    Div div DivAssign div_assign saturating_div,
    Rem rem RemAssign rem_assign rem,
}

impl<T> Neg for Wrapping<T> {
    type Output = Wrapping<T>;

    fn neg(self) -> Wrapping<T> {
        Wrapping(self.0.wrapping_neg())
    }
}

impl<T> Neg for Saturating<T> {
    type Output = Saturating<T>;

    fn neg(self) -> Saturating<T> {
        Saturating(self.0.saturating_neg())
    }
}

impl<T> Shl<usize> for Wrapping<T> {
    type Output = Wrapping<T>;

    fn shl(self, by: usize) -> Wrapping<T> {
        Wrapping(self.0.wrapping_shl(by as u32))
    }
}

impl<T> Shr<usize> for Wrapping<T> {
    type Output = Wrapping<T>;

    fn shr(self, by: usize) -> Wrapping<T> {
        Wrapping(self.0.wrapping_shr(by as u32))
    }
}

impl<T> ShlAssign<usize> for Wrapping<T> {
    fn shl_assign(&mut self, by: usize) {
        self.0 = self.0.wrapping_shl(by as u32);
    }
}

impl<T> ShrAssign<usize> for Wrapping<T> {
    fn shr_assign(&mut self, by: usize) {
        self.0 = self.0.wrapping_shr(by as u32);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FpCategory {
    Nan,
    Infinite,
    Zero,
    Subnormal,
    Normal,
}

macro_rules! floats {
    ($($float:ident)+) => {
        $(
            impl $float {
                pub fn classify(self) -> FpCategory {
                    match self {
                        _ if self.is_nan() => FpCategory::Nan,
                        _ if self.is_infinite() => FpCategory::Infinite,
                        _ if self == 0. => FpCategory::Zero,
                        _ if self.is_subnormal() => FpCategory::Subnormal,
                        _ => FpCategory::Normal,
                    }
                }
            }
        )+
    };
}

floats! { f32 f64 }
