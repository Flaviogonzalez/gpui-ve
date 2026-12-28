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
    ($($trait:ident $name:ident $method:ident $start:literal,)+) => {
        $(
            impl<T> $trait for Wrapping<T> {
                fn $name<I: Iterator>(all: I) -> Wrapping<T> {
                    let start: Wrapping<T> = Wrapping($start as T);
                    all.fold(start, |whole, it| Wrapping(whole.0.$method(it.0)))
                }
            }
        )+
    };
}

all_of! {
    Sum sum wrapping_add 0,
    Product product wrapping_mul 1,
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
