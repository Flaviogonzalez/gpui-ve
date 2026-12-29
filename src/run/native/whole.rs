//! What a whole number does. Its type in Rust is the one that does it, so it is the same.

use crate::run::{
    ty::Whole,
    value::{Kind, Value},
};

use super::format::fault;

/// What it gives, or what it panics with.
pub type Found<'a> = Option<Result<Value<'a>, &'static str>>;

const ADD: &str = "attempt to add with overflow";
const SUBTRACT: &str = "attempt to subtract with overflow";
const MULTIPLY: &str = "attempt to multiply with overflow";
const DIVIDE: &str = "attempt to divide with overflow";
const REMAINDER: &str = "attempt to calculate the remainder with overflow";
const NEGATE: &str = "attempt to negate with overflow";
const SHIFT_LEFT: &str = "attempt to shift left with overflow";
const SHIFT_RIGHT: &str = "attempt to shift right with overflow";
const BY_ZERO: &str = "attempt to divide by zero";
const REMAINDER_BY_ZERO: &str = "attempt to calculate the remainder with a divisor of zero";
const LOGARITHM: &str = "argument of integer logarithm must be positive";
const ROOT: &str = "argument of integer square root cannot be negative";

/// How each thing that a method gives is kept.
trait Kept {
    fn kept<'a>(self) -> Value<'a>;
}

impl Kept for bool {
    fn kept<'a>(self) -> Value<'a> {
        Value::Bool(self)
    }
}

impl<T: Kept> Kept for Option<T> {
    fn kept<'a>(self) -> Value<'a> {
        Value::option(self.map(T::kept))
    }
}

impl<A: Kept, B: Kept> Kept for (A, B) {
    fn kept<'a>(self) -> Value<'a> {
        Value::tuple([self.0.kept(), self.1.kept()])
    }
}

impl<const N: usize> Kept for [u8; N] {
    fn kept<'a>(self) -> Value<'a> {
        Value::of_kind(Kind::Array, self.map(u8::kept))
    }
}

/// The methods that only have to be called.
macro_rules! calls {
    ($it:ident $name:ident $given:tt $($method:ident)+) => {
        $(if $name == stringify!($method) {
            return Some(Ok($it.$method $given.kept()));
        })+
    };
}

/// Those that panic when there is no result.
macro_rules! sure {
    ($it:ident $name:ident $given:tt $($method:literal $checked:ident $text:ident,)+) => {
        $(if $name == $method {
            return Some($it.$checked $given.map(Kept::kept).ok_or($text));
        })+
    };
}

macro_rules! signed {
    ($it:ident $name:ident $same:ident $count:ident $unsigned:ident) => {
        calls!($it $name () signum is_positive is_negative unsigned_abs cast_unsigned checked_abs
            wrapping_abs saturating_abs overflowing_abs saturating_neg checked_isqrt);
        sure!($it $name ()
            "abs" checked_abs NEGATE, "strict_abs" checked_abs NEGATE, "isqrt" checked_isqrt ROOT,);
        if let Some(by) = $same.map(|it| it as $unsigned) {
            calls!($it $name (by) checked_add_unsigned checked_sub_unsigned wrapping_add_unsigned
                wrapping_sub_unsigned saturating_add_unsigned saturating_sub_unsigned
                overflowing_add_unsigned overflowing_sub_unsigned);
            sure!($it $name (by) "strict_add_unsigned" checked_add_unsigned ADD,
                "strict_sub_unsigned" checked_sub_unsigned SUBTRACT,);
        }
    };
}

macro_rules! unsigned {
    ($it:ident $name:ident $given:ident $same:ident $count:ident $ty:ident $signed:ident) => {
        calls!($it $name () is_power_of_two checked_next_power_of_two cast_signed isqrt bit_width);
        sure!($it $name () "next_power_of_two" checked_next_power_of_two ADD,);
        if let Some(by) = $same {
            calls!($it $name (by) is_multiple_of checked_next_multiple_of checked_signed_diff);
            if $name == "div_ceil" {
                return Some(Ok($it.div_ceil(by).kept()));
            }
            sure!($it $name (by) "next_multiple_of" checked_next_multiple_of ADD,);
            let next = $given.get(1);
            if let Some(Value::Bool(carry)) = next.map(Value::read) {
                calls!($it $name (by, carry) carrying_add borrowing_sub);
            }
            if let Some(next) = next.and_then(Value::whole) {
                calls!($it $name (by, next as $ty) carrying_mul);
                if let Ok(count) = u32::try_from(next)
                    && count < $ty::BITS
                {
                    calls!($it $name (by, count) funnel_shl funnel_shr);
                }
                if let Some(last) = $given.get(2).and_then(Value::whole) {
                    calls!($it $name (by, next as $ty, last as $ty) carrying_mul_add);
                }
            }
        }
        if let Some(by) = $same.map(|it| it as $signed) {
            calls!($it $name (by) checked_add_signed checked_sub_signed wrapping_add_signed
                wrapping_sub_signed saturating_add_signed saturating_sub_signed
                overflowing_add_signed overflowing_sub_signed);
            sure!($it $name (by) "strict_add_signed" checked_add_signed ADD,
                "strict_sub_signed" checked_sub_signed SUBTRACT,);
        }
    };
}

macro_rules! types {
    ($($module:ident $whole:ident $ty:ident $($signed:ident -> $unsigned:ident)?
        $(: $own:ident -> $with_sign:ident)?;)+) => {
        $(impl Kept for $ty {
            fn kept<'a>(self) -> Value<'a> {
                Value::Integer(self as i128, Whole::$whole)
            }
        }

        mod $module {
            use super::*;

            pub fn method<'a>(it: $ty, name: &str, given: &[Value<'a>]) -> Found<'a> {
                let first = given.first().and_then(Value::whole);
                let same = first.map(|it| it as $ty);
                let count = first.and_then(|it| u32::try_from(it).ok());
                if same == Some(0) {
                    if name.contains("rem") {
                        return match name.starts_with("checked") {
                            true => Some(Ok(Value::option(None))),
                            false => Some(Err(REMAINDER_BY_ZERO)),
                        };
                    }
                    let divides = name.contains("div") || name == "next_multiple_of";
                    if divides && !name.starts_with("checked") {
                        return Some(Err(BY_ZERO));
                    }
                }
                calls!(it name () count_ones count_zeros leading_zeros leading_ones trailing_zeros
                    trailing_ones swap_bytes reverse_bits to_be to_le to_be_bytes to_le_bytes
                    to_ne_bytes checked_neg wrapping_neg overflowing_neg checked_ilog2
                    checked_ilog10 highest_one lowest_one isolate_highest_one isolate_lowest_one);
                sure!(it name () "strict_neg" checked_neg NEGATE, "ilog2" checked_ilog2 LOGARITHM,
                    "ilog10" checked_ilog10 LOGARITHM,);
                if let Some(by) = same {
                    calls!(it name (by) max min checked_add checked_sub checked_mul checked_div
                        checked_rem checked_div_euclid checked_rem_euclid wrapping_add wrapping_sub
                        wrapping_mul wrapping_div wrapping_rem wrapping_div_euclid
                        wrapping_rem_euclid saturating_add saturating_sub saturating_mul
                        saturating_div overflowing_add overflowing_sub overflowing_mul
                        overflowing_div overflowing_rem overflowing_div_euclid
                        overflowing_rem_euclid abs_diff midpoint checked_ilog);
                    sure!(it name (by) "add" checked_add ADD, "sub" checked_sub SUBTRACT,
                        "mul" checked_mul MULTIPLY, "div" checked_div DIVIDE,
                        "rem" checked_rem REMAINDER, "strict_add" checked_add ADD,
                        "strict_sub" checked_sub SUBTRACT, "strict_mul" checked_mul MULTIPLY,
                        "strict_div" checked_div DIVIDE, "strict_rem" checked_rem REMAINDER,
                        "strict_div_euclid" checked_div_euclid DIVIDE,
                        "strict_rem_euclid" checked_rem_euclid REMAINDER,
                        "div_euclid" checked_div_euclid DIVIDE,
                        "rem_euclid" checked_rem_euclid REMAINDER, "ilog" checked_ilog LOGARITHM,);
                    match name {
                        "bitand" => return Some(Ok((it & by).kept())),
                        "bitor" => return Some(Ok((it | by).kept())),
                        "bitxor" => return Some(Ok((it ^ by).kept())),
                        "clamp" => {
                            let most = given.get(1)?.whole()? as $ty;
                            return Some(match by <= most {
                                true => Ok(it.clamp(by, most).kept()),
                                false => Err("assertion failed: min <= max"),
                            });
                        }
                        _ => {}
                    }
                }
                if let Some(by) = count {
                    calls!(it name (by) checked_pow wrapping_pow saturating_pow overflowing_pow
                        checked_shl checked_shr wrapping_shl wrapping_shr overflowing_shl
                        overflowing_shr unbounded_shl unbounded_shr rotate_left rotate_right);
                    sure!(it name (by) "pow" checked_pow MULTIPLY,
                        "strict_pow" checked_pow MULTIPLY, "shl" checked_shl SHIFT_LEFT,
                        "shr" checked_shr SHIFT_RIGHT, "strict_shl" checked_shl SHIFT_LEFT,
                        "strict_shr" checked_shr SHIFT_RIGHT,);
                }
                // A number under zero, or one that is too much for a `u32`.
                match name {
                    "shl" if first.is_some() => return Some(Err(SHIFT_LEFT)),
                    "shr" if first.is_some() => return Some(Err(SHIFT_RIGHT)),
                    _ => {}
                }
                $(let _: $signed = it; signed!(it name same count $unsigned);)?
                $(let _: $own = it; unsigned!(it name given same count $own $with_sign);)?
                None
            }
        })+

        fn method_of<'a>(it: i128, whole: Whole, name: &str, given: &[Value<'a>]) -> Found<'a> {
            match whole {
                $(Whole::$whole => $module::method(it as $ty, name, given),)+
                Whole::Any => None,
            }
        }

        /// A number from a text, or the error of Rust.
        pub fn read<'a>(text: &str, base: u32, whole: Whole) -> Value<'a> {
            let read = match whole {
                $(Whole::$whole => $ty::from_str_radix(text, base).map(|it| it as i128),)+
                Whole::Any => i128::from_str_radix(text, base),
            };
            match read {
                Ok(number) => Value::good(Value::Integer(number, whole)),
                Err(error) => {
                    let kind = format!("{:?}", error.kind());
                    Value::error(fault("ParseIntError", &kind, &error.to_string()))
                }
            }
        }

        /// The associated functions that take only one number.
        pub fn function<'a>(whole: Whole, name: &str, it: i128) -> Option<Value<'a>> {
            Some(match (whole, name) {
                $((Whole::$whole, "from_be") => $ty::from_be(it as $ty).kept(),
                (Whole::$whole, "from_le") => $ty::from_le(it as $ty).kept(),)+
                _ => return None,
            })
        }
    };
}

types! {
    of_u8 U8 u8 : u8 -> i8;
    of_u16 U16 u16 : u16 -> i16;
    of_u32 U32 u32 : u32 -> i32;
    of_u64 U64 u64 : u64 -> i64;
    of_u128 U128 u128 : u128 -> i128;
    of_usize Usize usize : usize -> isize;
    of_i8 I8 i8 i8 -> u8;
    of_i16 I16 i16 i16 -> u16;
    of_i32 I32 i32 i32 -> u32;
    of_i64 I64 i64 i64 -> u64;
    of_i128 I128 i128 i128 -> u128;
    of_isize Isize isize isize -> usize;
}

/// The method of a number, or its operator. One without type is an `i32`, and when what it gives
/// doesn't fit there it is taken for a larger one.
pub fn method<'a>(it: i128, whole: Whole, name: &str, given: &[Value<'a>]) -> Found<'a> {
    if whole != Whole::Any {
        return method_of(it, whole, name, given);
    }
    let mut found = None;
    for whole in [Whole::I32, Whole::I64, Whole::I128] {
        let mut numbers = given.iter().filter_map(Value::whole);
        if !whole.fits(it) || !numbers.all(|it| whole.fits(it)) {
            continue;
        }
        match method_of(it, whole, name, given) {
            Some(Ok(value)) => return Some(Ok(without(value, whole))),
            other => found = other,
        }
    }
    // Of the type that it could have, nothing is known.
    found.filter(|it| matches!(it, Err(BY_ZERO | REMAINDER_BY_ZERO)))
}

/// The same, where the numbers of a type have none.
fn without(value: Value, whole: Whole) -> Value {
    match value {
        Value::Integer(it, own) if own == whole => Value::Integer(it, Whole::Any),
        Value::Option(Some(it)) => Value::option(Some(without((*it).clone(), whole))),
        Value::Tuple(all) => Value::tuple(all.iter().map(|it| without(it.read(), whole))),
        value => value,
    }
}
