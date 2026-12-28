//! Numbers, lengths and times.

use std::time::Duration;

use crate::{
    Length,
    run::{
        eval::each_length,
        ty::{Float, Ty, Whole},
        value::{Kind, Value},
    },
};

use super::{REM, format::fault, ordering};

/// What two values are compared by. Lengths have to be of the same unit, which Rust checks.
pub fn measure(value: &Value) -> Option<f64> {
    match value {
        Value::Length(Length::Px(it) | Length::Rem(it) | Length::Relative(it)) => Some(*it),
        _ => value.number(),
    }
}

fn whole_result(name: &str, a: i128, b: i128, whole: Whole) -> Option<i128> {
    let shift = |b: i128| {
        u32::try_from(b).ok().filter(|it| match whole {
            Whole::Any => *it < 64,
            _ => *it < whole.bits(),
        })
    };
    let result = match name {
        "add" => a.checked_add(b),
        "sub" => a.checked_sub(b),
        "mul" => a.checked_mul(b),
        "div" => a.checked_div(b),
        "rem" => a.checked_rem(b),
        "bitand" => Some(a & b),
        "bitor" => Some(a | b),
        "bitxor" => Some(a ^ b),
        // What goes out of it is lost.
        "shl" => return Some(whole.wrap(a.checked_shl(shift(b)?)?)),
        "shr" => a.checked_shr(shift(b)?),
        "pow" => a.checked_pow(b.try_into().ok()?),
        _ => None,
    };
    result.filter(|it| whole.fits(*it))
}

fn float_result(name: &str, a: f64, b: f64) -> Option<f64> {
    Some(match name {
        "add" => a + b,
        "sub" => a - b,
        "mul" => a * b,
        "div" => a / b,
        "rem" => a % b,
        _ => return None,
    })
}

/// An operator between values that are not of the code.
pub fn arithmetic<'a>(name: &str, left: &Value<'a>, right: &Value<'a>) -> Value<'a> {
    let known = |it: Option<Value<'a>>| it.unwrap_or(Value::Unknown);
    match (left, right) {
        (Value::Bool(a), Value::Bool(b)) => {
            let bits = whole_result(name, (*a).into(), (*b).into(), Whole::Any);
            known(bits.map(|it| Value::Bool(it != 0)))
        }
        (Value::Default, Value::Integer(_, whole)) => {
            arithmetic(name, &Value::Integer(0, *whole), right)
        }
        (Value::Default, Value::Length(length)) => {
            arithmetic(name, &Value::Length(each_length(*length, |_| 0.)), right)
        }
        (Value::Integer(a, one), Value::Integer(b, other)) => {
            let whole = match name {
                "shl" | "shr" => *one,
                _ => one.with(*other),
            };
            known(whole_result(name, *a, *b, whole).map(|it| Value::Integer(it, whole)))
        }
        (Value::Length(a), Value::Length(b)) => {
            let (Some(first), Some(second)) = (measure(left), measure(right)) else {
                return Value::Unknown;
            };
            if a.unit() != b.unit() {
                return Value::Unknown;
            }
            known(float_result(name, first, second).map(|it| match name {
                "div" => Value::Number(it, Float::F32),
                _ => Value::Length(each_length(*a, |_| it)),
            }))
        }
        (Value::Length(length), other) | (other, Value::Length(length)) => {
            let is_first = matches!(left, Value::Length(_));
            let Some(other) = other.number() else {
                return Value::Unknown;
            };
            Value::Length(each_length(*length, |it| {
                let (a, b) = if is_first { (it, other) } else { (other, it) };
                float_result(name, a, b).unwrap_or(it)
            }))
        }
        (Value::Duration(a), Value::Duration(b)) => known(match name {
            "add" => a.checked_add(*b).map(Value::Duration),
            "sub" => a.checked_sub(*b).map(Value::Duration),
            _ => None,
        }),
        (Value::Duration(it), by) | (by, Value::Duration(it)) => {
            let by = by.whole().and_then(|it| u32::try_from(it).ok());
            known(by.and_then(|by| match name {
                "mul" => it.checked_mul(by).map(Value::Duration),
                "div" => it.checked_div(by).map(Value::Duration),
                _ => None,
            }))
        }
        (Value::Text(a), Value::Text(b)) if name == "add" => Value::text(format!("{a}{b}")),
        _ => {
            let float = |it: &Value| match it {
                Value::Number(_, float) => *float,
                _ => Float::Any,
            };
            let float = float(left).with(float(right));
            match (left.number(), right.number()) {
                (Some(a), Some(b)) => {
                    known(float_result(name, a, b).map(|it| Value::Number(float.round(it), float)))
                }
                _ => Value::Unknown,
            }
        }
    }
}

/// A number from a text, or the error that Rust gives.
pub fn parsed<'a>(text: &str, name: &str) -> Option<Value<'a>> {
    if let Some(whole) = Whole::of(name) {
        return Some(from_radix(text, 10, whole));
    }
    let float = Float::of(name)?;
    let number = match float {
        Float::F32 => text.parse::<f32>().map(f64::from),
        _ => text.parse::<f64>(),
    };
    Some(match number {
        Ok(number) => Value::good(Value::Number(number, float)),
        Err(error) => {
            let kind = if text.is_empty() { "Empty" } else { "Invalid" };
            Value::error(fault("ParseFloatError", kind, &error.to_string()))
        }
    })
}

pub fn from_radix<'a>(text: &str, base: u32, whole: Whole) -> Value<'a> {
    let error = |kind: &str, text: &str| Value::error(fault("ParseIntError", kind, text));
    if text.is_empty() {
        return error("Empty", "cannot parse integer from empty string");
    }
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let is_right = !digits.is_empty()
        && digits.chars().all(|it| it.is_digit(base))
        && (whole.is_signed() || !text.starts_with('-'));
    if !is_right {
        return error("InvalidDigit", "invalid digit found in string");
    }
    match i128::from_str_radix(text, base)
        .ok()
        .filter(|it| whole.fits(*it))
    {
        Some(number) => Value::good(Value::Integer(number, whole)),
        None if text.starts_with('-') => {
            error("NegOverflow", "number too small to fit in target type")
        }
        None => error("PosOverflow", "number too large to fit in target type"),
    }
}

/// `u8::try_from(number)`.
pub fn fitted<'a>(value: &Value<'a>, name: &str) -> Option<Value<'a>> {
    if name == "char" {
        let char = value
            .whole()
            .and_then(|it| char::from_u32(it.try_into().ok()?));
        return Some(match char {
            Some(char) => Value::good(Value::Char(char)),
            None => Value::error(fault(
                "CharTryFromError",
                "",
                "converted integer out of range for `char`",
            )),
        });
    }
    let whole = Whole::of(name)?;
    let number = match value {
        Value::Char(char) => u32::from(*char).into(),
        value => value.whole()?,
    };
    Some(match whole.fits(number) {
        true => Value::good(Value::Integer(number, whole)),
        false => unfitted(u8::try_from(if number < 0 { -1i32 } else { 300 }).err()),
    })
}

/// The mistake that Rust gives, that is not the same in all its versions.
fn unfitted<'a>(error: Option<std::num::TryFromIntError>) -> Value<'a> {
    let (text, debug) = match error {
        Some(error) => (error.to_string(), format!("{error:?}")),
        None => Default::default(),
    };
    let debug = ("debug".to_owned(), Value::text(debug));
    let fields = vec![("text".to_owned(), Value::text(text)), debug];
    Value::error(super::made("TryFromIntError", "", fields))
}

/// What was read or changed to a number, for a `NonZero`.
pub fn never_zero<'a>(number: Value<'a>, is_read: bool) -> Value<'a> {
    match &number {
        Value::Good(it) if it.whole() == Some(0) => match is_read {
            true => {
                let text = "number would be zero for non-zero type";
                Value::error(fault("ParseIntError", "Zero", text))
            }
            false => unfitted(std::num::NonZeroU8::try_from(0u8).err()),
        },
        _ => number,
    }
}

/// `f32::from(number)`, which always fits.
pub fn widened<'a>(value: &Value<'a>, name: &str) -> Option<Value<'a>> {
    if let Some(float) = Float::of(name) {
        let number = match value {
            Value::Length(Length::Px(it)) => Some(*it),
            value => value.number(),
        };
        return number.map(|it| Value::Number(it, float));
    }
    if name == "Pixels" {
        return value.number().map(|it| Value::Length(Length::Px(it)));
    }
    let whole = Whole::of(name)?;
    let number = match value {
        Value::Char(char) => u32::from(*char).into(),
        Value::Bool(it) => (*it).into(),
        value => value.whole()?,
    };
    Some(Value::Integer(number, whole))
}

/// The number that a `NonZeroU8` has.
pub fn not_zero(ty: &str) -> Option<Whole> {
    Whole::of(&ty.strip_prefix("NonZero")?.to_lowercase())
}

/// The number that a `NonZeroU8` or a `NonZero<u8>` has.
pub fn not_zero_in(ty: &Ty) -> Option<Whole> {
    let name = ty.foreign()?;
    not_zero(name).or_else(|| Whole::of(ty.arg(0).foreign().filter(|_| name == "NonZero")?))
}

/// `u8::MAX`, `f64::consts::PI` and the others.
pub fn constant<'a>(of: Option<&str>, name: &str) -> Option<Value<'a>> {
    use std::f64::consts;
    if let Some(whole) = of.and_then(Whole::of) {
        return Some(match name {
            "MAX" => Value::Integer(whole.most(), whole),
            "MIN" => Value::Integer(whole.least(), whole),
            "BITS" => Value::Integer(whole.bits().into(), Whole::U32),
            _ => return None,
        });
    }
    if let Some(whole) = of.and_then(not_zero) {
        return Some(match name {
            "MAX" => Value::Integer(whole.most(), whole),
            "MIN" if whole.is_signed() => Value::Integer(whole.least(), whole),
            "MIN" => Value::Integer(1, whole),
            _ => return None,
        });
    }
    let float = of.and_then(Float::of);
    let number = match (name, float) {
        ("MAX", Some(Float::F32)) => f32::MAX.into(),
        ("MIN", Some(Float::F32)) => f32::MIN.into(),
        ("EPSILON", Some(Float::F32)) => f32::EPSILON.into(),
        ("MIN_POSITIVE", Some(Float::F32)) => f32::MIN_POSITIVE.into(),
        ("MAX", Some(_)) => f64::MAX,
        ("MIN", Some(_)) => f64::MIN,
        ("EPSILON", Some(_)) => f64::EPSILON,
        ("MIN_POSITIVE", Some(_)) => f64::MIN_POSITIVE,
        ("INFINITY", Some(_)) => f64::INFINITY,
        ("NEG_INFINITY", Some(_)) => f64::NEG_INFINITY,
        ("NAN", Some(_)) => f64::NAN,
        ("PI", _) => consts::PI,
        ("TAU", _) => consts::TAU,
        ("E", _) if of == Some("consts") => consts::E,
        ("SQRT_2", _) => consts::SQRT_2,
        ("LN_2", _) => consts::LN_2,
        ("LN_10", _) => consts::LN_10,
        ("FRAC_PI_2", _) => consts::FRAC_PI_2,
        ("FRAC_PI_3", _) => consts::FRAC_PI_3,
        ("FRAC_PI_4", _) => consts::FRAC_PI_4,
        ("FRAC_PI_6", _) => consts::FRAC_PI_6,
        ("FRAC_PI_8", _) => consts::FRAC_PI_8,
        ("FRAC_1_SQRT_2", _) => consts::FRAC_1_SQRT_2,
        ("FRAC_1_PI", _) => consts::FRAC_1_PI,
        ("FRAC_2_PI", _) => consts::FRAC_2_PI,
        _ => return None,
    };
    Some(Value::Number(number, float.unwrap_or_default()))
}

/// The associated functions of the numbers.
pub fn function<'a>(of: &str, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let whole = Whole::of(of);
    match (name, given) {
        ("from_str_radix", [Value::Text(text), base]) => {
            Some(from_radix(text, base.whole()?.try_into().ok()?, whole?))
        }
        ("from_be_bytes" | "from_le_bytes" | "from_ne_bytes", [Value::List(list)]) => {
            let mut bytes = super::bytes(&list.all())?;
            if name != "from_be_bytes" {
                bytes.reverse();
            }
            let number = bytes.iter().fold(0, |all, it| all << 8 | i128::from(*it));
            Some(Value::Integer(whole?.wrap(number), whole?))
        }
        ("from_bits", [bits]) => match Float::of(of)? {
            Float::F32 => {
                let number = f32::from_bits(bits.whole()?.try_into().ok()?);
                Some(Value::Number(number.into(), Float::F32))
            }
            _ => {
                let number = f64::from_bits(bits.whole()?.try_into().ok()?);
                Some(Value::Number(number, Float::F64))
            }
        },
        _ => None,
    }
}

pub fn number_method<'a>(value: &Value<'a>, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    if let Value::Integer(it, whole) = value
        && let Some(found) = whole_method(*it, *whole, name, given)
    {
        return Some(found);
    }
    let number = measure(value)?;
    let float = match value {
        Value::Number(_, float) => given.iter().fold(*float, |float, it| match it {
            Value::Number(_, other) => float.with(*other),
            _ => float,
        }),
        _ => Float::Any,
    };
    let like = |it: f64| {
        Some(match value {
            Value::Integer(_, whole) => Value::Integer(it as i128, *whole),
            Value::Length(length) => Value::Length(each_length(*length, |_| it)),
            _ => Value::Number(float.round(it), float),
        })
    };
    let is = |it: bool| Some(Value::Bool(it));
    let others: Option<Vec<_>> = given.iter().map(measure).collect();

    match (name, &others?[..]) {
        ("max", [other]) => like(number.max(*other)),
        ("min", [other]) => like(number.min(*other)),
        ("clamp", [least, most]) if least <= most => like(number.clamp(*least, *most)),
        ("abs", []) => like(number.abs()),
        ("round", []) => like(number.round()),
        ("round_ties_even", []) => like(number.round_ties_even()),
        ("floor", []) => like(number.floor()),
        ("ceil", []) => like(number.ceil()),
        ("trunc", []) => like(number.trunc()),
        ("half", []) => like(number / 2.),
        ("sqrt", []) => like(number.sqrt()),
        ("cbrt", []) => like(number.cbrt()),
        ("signum", []) => like(number.signum()),
        ("copysign", [other]) => like(number.copysign(*other)),
        ("fract", []) => like(number.fract()),
        ("recip", []) => like(number.recip()),
        ("powi", [by]) => like(match float {
            Float::F32 => (number as f32).powi(*by as i32).into(),
            _ => number.powi(*by as i32),
        }),
        ("powf" | "pow", [by]) => like(number.powf(*by)),
        ("mul_add", [by, more]) => like(number.mul_add(*by, *more)),
        ("exp", []) => like(number.exp()),
        ("exp2", []) => like(number.exp2()),
        ("ln", []) => like(number.ln()),
        ("ln_1p", []) => like(number.ln_1p()),
        ("exp_m1", []) => like(number.exp_m1()),
        ("log", [base]) => like(number.log(*base)),
        ("log2", []) => like(number.log2()),
        ("log10", []) => like(number.log10()),
        ("hypot", [other]) => like(number.hypot(*other)),
        ("sin", []) => like(number.sin()),
        ("cos", []) => like(number.cos()),
        ("tan", []) => like(number.tan()),
        ("asin", []) => like(number.asin()),
        ("acos", []) => like(number.acos()),
        ("atan", []) => like(number.atan()),
        ("atan2", [other]) => like(number.atan2(*other)),
        ("sinh", []) => like(number.sinh()),
        ("cosh", []) => like(number.cosh()),
        ("tanh", []) => like(number.tanh()),
        ("sin_cos", []) => Some(Value::tuple([like(number.sin())?, like(number.cos())?])),
        ("to_radians", []) => like(number.to_radians()),
        ("to_degrees", []) => like(number.to_degrees()),
        ("rem_euclid", [by]) => like(number.rem_euclid(*by)),
        ("div_euclid", [by]) => like(number.div_euclid(*by)),
        ("is_nan", []) => is(number.is_nan()),
        ("is_finite", []) => is(number.is_finite()),
        ("is_infinite", []) => is(number.is_infinite()),
        ("is_sign_negative", []) => is(number.is_sign_negative()),
        ("is_sign_positive", []) => is(number.is_sign_positive()),
        ("is_zero", []) => is(number == 0.),
        ("total_cmp", [other]) => Some(ordering(number.total_cmp(other))),
        ("to_bits", []) => Some(match float {
            Float::F32 => Value::Integer((number as f32).to_bits().into(), Whole::U32),
            _ => Value::Integer(number.to_bits().into(), Whole::U64),
        }),
        ("as_f32", []) => Some(Value::Number(Float::F32.round(number), Float::F32)),
        ("to_f64" | "as_f64", []) => Some(Value::Number(number, Float::F64)),
        ("to_pixels", [_]) => match value {
            Value::Length(Length::Rem(it)) => Some(Value::Length(Length::Px(it * REM))),
            _ => Some(value.clone()),
        },
        _ => None,
    }
}

fn whole_method<'a>(it: i128, whole: Whole, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let whole = given.iter().fold(whole, |whole, it| match it {
        Value::Integer(_, other) if name != "pow" && !name.ends_with("shl") => whole.with(*other),
        _ => whole,
    });
    let same = |it: i128| Some(Value::Integer(it, whole));
    let count = |it: u32| Some(Value::Integer(it.into(), Whole::U32));
    let is = |it: bool| Some(Value::Bool(it));
    let bits = whole.bits();
    let mask = if bits == 128 {
        u128::MAX
    } else {
        (1 << bits) - 1
    };
    let raw = it as u128 & mask;
    let other = given.first().and_then(Value::whole);

    // The same operation can say in four ways that its result doesn't fit.
    if let Some((how, operation)) = name.split_once('_')
        && matches!(how, "wrapping" | "saturating" | "checked" | "overflowing")
    {
        let narrow = |it: i128| (it as u128 & mask) as i128;
        let (exact, wrapped) = match (operation, other) {
            ("add", Some(b)) => (it.checked_add(b), it.wrapping_add(b)),
            ("sub", Some(b)) => (it.checked_sub(b), it.wrapping_sub(b)),
            ("mul", Some(b)) => (it.checked_mul(b), it.wrapping_mul(b)),
            ("div" | "div_euclid", Some(0)) => (None, 0),
            ("rem" | "rem_euclid", Some(0)) => (None, 0),
            ("div", Some(b)) => (it.checked_div(b), it.wrapping_div(b)),
            ("rem", Some(b)) => (it.checked_rem(b), it.wrapping_rem(b)),
            ("div_euclid", Some(b)) => (Some(it.div_euclid(b)), 0),
            ("rem_euclid", Some(b)) => (Some(it.rem_euclid(b)), 0),
            ("neg", None) => (it.checked_neg(), it.wrapping_neg()),
            ("abs", None) => (it.checked_abs(), it.wrapping_abs()),
            ("pow", Some(b)) => {
                let b = b.try_into().ok()?;
                (it.checked_pow(b), it.wrapping_pow(b))
            }
            ("add_signed" | "add_unsigned", Some(b)) => (it.checked_add(b), it.wrapping_add(b)),
            ("sub_unsigned", Some(b)) => (it.checked_sub(b), it.wrapping_sub(b)),
            ("shl" | "shr", Some(b)) => {
                let is_there = (0..i128::from(bits)).contains(&b);
                let by = u32::try_from(b.rem_euclid(bits.into())).ok()?;
                let moved = match operation {
                    "shl" => narrow(it).wrapping_shl(by),
                    _ => it.wrapping_shr(by),
                };
                let moved = whole.wrap(moved);
                (is_there.then_some(moved), moved)
            }
            ("next_power_of_two", None) => {
                let next = u128::try_from(it).ok()?.checked_next_power_of_two();
                (next.and_then(|it| it.try_into().ok()), 0)
            }
            ("ilog2" | "ilog10" | "ilog", _) => {
                let log = match operation {
                    "ilog2" => it.checked_ilog2(),
                    "ilog10" => it.checked_ilog10(),
                    _ => it.checked_ilog(other?),
                };
                let log = log.map(|it| Value::Integer(it.into(), Whole::U32));
                return Some(Value::option(log));
            }
            _ => return None,
        };
        let fits = exact.filter(|it| whole.fits(*it));
        let wrapped = fits.unwrap_or_else(|| whole.wrap(wrapped));
        return match how {
            "wrapping" => same(wrapped),
            "checked" => Some(Value::option(fits.map(|it| Value::Integer(it, whole)))),
            "overflowing" => Some(Value::tuple([same(wrapped)?, is(fits.is_none())?])),
            _ => same(fits.unwrap_or_else(|| {
                // Which end it went out by.
                let goes_down = match operation {
                    "add" | "add_signed" => other.is_some_and(|b| b < 0),
                    "sub" => other.is_some_and(|b| b > 0),
                    "mul" => (it < 0) != other.is_some_and(|b| b < 0),
                    "pow" => it < 0 && other.is_some_and(|b| b % 2 != 0),
                    _ => false,
                };
                if goes_down {
                    whole.least()
                } else {
                    whole.most()
                }
            })),
        };
    }

    match (name, other) {
        ("max", Some(other)) => same(it.max(other)),
        ("min", Some(other)) => same(it.min(other)),
        ("clamp", Some(least)) => {
            let most = given.get(1)?.whole()?;
            (least <= most).then(|| Value::Integer(it.clamp(least, most), whole))
        }
        ("abs", None) => same(it.abs()),
        ("signum", None) => same(it.signum()),
        ("unsigned_abs", None) => {
            let to = Whole::of(&whole.name().replace('i', "u")).unwrap_or_default();
            Some(Value::Integer(it.abs(), to))
        }
        ("cast_signed" | "cast_unsigned", None) => {
            let (from, to) = if name == "cast_signed" {
                ('u', "i")
            } else {
                ('i', "u")
            };
            let to = Whole::of(&whole.name().replacen(from, to, 1))?;
            Some(Value::Integer(to.wrap(it), to))
        }
        ("pow", Some(by)) => whole_result("pow", it, by, whole).map(|it| Value::Integer(it, whole)),
        ("isqrt", None) => same(it.isqrt()),
        ("rem_euclid", Some(by)) if by != 0 => same(it.rem_euclid(by)),
        ("div_euclid", Some(by)) if by != 0 => same(it.div_euclid(by)),
        ("div_ceil", Some(by)) if by > 0 => same((it + by - 1).div_euclid(by)),
        ("next_multiple_of", Some(by)) if by > 0 => same((it + by - 1).div_euclid(by) * by),
        ("is_multiple_of", Some(by)) => is(if by == 0 { it == 0 } else { it % by == 0 }),
        ("abs_diff", Some(other)) => {
            let to = Whole::of(&whole.name().replace('i', "u")).unwrap_or_default();
            let to = if whole.is_signed() { to } else { whole };
            Some(Value::Integer((it - other).abs(), to))
        }
        ("midpoint", Some(other)) => same((it + other).div_euclid(2)),
        ("is_positive", None) => is(it > 0),
        ("is_negative", None) => is(it < 0),
        ("is_power_of_two", None) => is(raw.is_power_of_two()),
        ("next_power_of_two", None) => same(raw.next_power_of_two() as i128),
        ("count_ones", None) => count(raw.count_ones()),
        ("count_zeros", None) => count(bits - raw.count_ones()),
        ("leading_zeros", None) => count(raw.leading_zeros() - (128 - bits)),
        ("trailing_zeros", None) => count(raw.trailing_zeros().min(bits)),
        ("trailing_ones", None) => count(raw.trailing_ones()),
        ("leading_ones", None) => count((raw << (128 - bits)).leading_ones()),
        ("rotate_left" | "rotate_right", Some(by)) => {
            let by = u32::try_from(by).ok()? % bits;
            let left = if name == "rotate_left" {
                by
            } else {
                (bits - by) % bits
            };
            let turned = match left {
                0 => raw,
                left => (raw << left | raw >> (bits - left)) & mask,
            };
            same(whole.wrap(turned as i128))
        }
        ("swap_bytes", None) => same(whole.wrap((raw.swap_bytes() >> (128 - bits)) as i128)),
        ("reverse_bits", None) => same(whole.wrap((raw.reverse_bits() >> (128 - bits)) as i128)),
        ("to_be_bytes" | "to_le_bytes" | "to_ne_bytes", None) => {
            let mut bytes = raw.to_be_bytes()[16 - bits as usize / 8..].to_vec();
            if name != "to_be_bytes" {
                bytes.reverse();
            }
            let bytes = bytes
                .into_iter()
                .map(|it| Value::Integer(it.into(), Whole::U8));
            Some(Value::of_kind(Kind::Array, bytes))
        }
        ("escape_ascii", None) => {
            let text = u8::try_from(it).ok()?.escape_ascii().to_string();
            Some(Value::items(text.chars().map(Value::Char)))
        }
        ("ilog2", None) => it.checked_ilog2().and_then(count),
        ("ilog10", None) => it.checked_ilog10().and_then(count),
        ("ilog", Some(base)) => it.checked_ilog(base).and_then(count),
        // A `NonZero` is only its number.
        ("get", None) => same(it),
        (name, None) if whole == Whole::U8 || whole == Whole::Any => {
            let char = char::from(u8::try_from(it).ok()?);
            match name {
                "to_ascii_uppercase" => same(u32::from(char.to_ascii_uppercase()).into()),
                "to_ascii_lowercase" => same(u32::from(char.to_ascii_lowercase()).into()),
                name if name.starts_with("is_ascii") => super::text::char_method(char, name, given),
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn duration<'a>(name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let number = given.first()?.number()?;
    let whole = given.first()?.whole().and_then(|it| u64::try_from(it).ok());
    Some(Value::Duration(match (name, whole) {
        ("from_secs", Some(it)) => Duration::from_secs(it),
        ("from_millis", Some(it)) => Duration::from_millis(it),
        ("from_micros", Some(it)) => Duration::from_micros(it),
        ("from_nanos", Some(it)) => Duration::from_nanos(it),
        ("from_mins", Some(it)) => Duration::from_secs(it * 60),
        ("from_hours", Some(it)) => Duration::from_secs(it * 3600),
        ("from_secs_f32" | "from_secs_f64", _) => Duration::try_from_secs_f64(number).ok()?,
        ("new", Some(it)) => Duration::new(it, given.get(1)?.whole()?.try_into().ok()?),
        _ => return None,
    }))
}

pub fn duration_method<'a>(it: Duration, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let whole = |it: i128, whole| Some(Value::Integer(it, whole));
    let other = match given.first() {
        Some(Value::Duration(other)) => Some(*other),
        _ => None,
    };
    let by = given.first().and_then(Value::number);
    match (name, other) {
        ("as_secs", _) => whole(it.as_secs().into(), Whole::U64),
        ("as_millis", _) => whole(it.as_millis() as i128, Whole::U128),
        ("as_micros", _) => whole(it.as_micros() as i128, Whole::U128),
        ("as_nanos", _) => whole(it.as_nanos() as i128, Whole::U128),
        ("subsec_millis", _) => whole(it.subsec_millis().into(), Whole::U32),
        ("subsec_micros", _) => whole(it.subsec_micros().into(), Whole::U32),
        ("subsec_nanos", _) => whole(it.subsec_nanos().into(), Whole::U32),
        ("as_secs_f32", _) => Some(Value::Number(it.as_secs_f32().into(), Float::F32)),
        ("as_secs_f64", _) => Some(Value::Number(it.as_secs_f64(), Float::F64)),
        ("is_zero", _) => Some(Value::Bool(it.is_zero())),
        ("checked_add", Some(other)) => {
            Some(Value::option(it.checked_add(other).map(Value::Duration)))
        }
        ("checked_sub", Some(other)) => {
            Some(Value::option(it.checked_sub(other).map(Value::Duration)))
        }
        ("saturating_sub", Some(other)) => Some(Value::Duration(it.saturating_sub(other))),
        ("saturating_add", Some(other)) => Some(Value::Duration(it.saturating_add(other))),
        ("abs_diff", Some(other)) => Some(Value::Duration(it.abs_diff(other))),
        ("max", Some(other)) => Some(Value::Duration(it.max(other))),
        ("min", Some(other)) => Some(Value::Duration(it.min(other))),
        ("div_duration_f32", Some(other)) => {
            let ratio = it.as_secs_f64() / other.as_secs_f64();
            Some(Value::Number(Float::F32.round(ratio), Float::F32))
        }
        ("mul_f32" | "mul_f64", _) => Duration::try_from_secs_f64(it.as_secs_f64() * by?)
            .ok()
            .map(Value::Duration),
        ("div_f32" | "div_f64", _) => Duration::try_from_secs_f64(it.as_secs_f64() / by?)
            .ok()
            .map(Value::Duration),
        _ => None,
    }
}

/// The types of what the method of a number takes.
pub fn given_to(value: &Value, name: &str) -> Vec<Ty> {
    let same = match value {
        Value::Integer(_, whole) if *whole != Whole::Any => whole.name(),
        Value::Number(_, Float::F32) => "f32",
        Value::Number(_, Float::F64) => "f64",
        _ => return Vec::new(),
    };
    let ty = match name.rsplit('_').next() {
        Some("pow" | "shl" | "shr" | "left" | "right") => "u32",
        Some("powi") => "i32",
        _ => same,
    };
    vec![Ty::new(ty, Vec::new()); 2]
}
