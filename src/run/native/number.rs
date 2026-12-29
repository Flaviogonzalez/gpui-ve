//! Numbers, lengths and times.

use std::time::Duration;

use crate::{
    Length,
    run::{
        eval::each_length,
        ty::{Float, Ty, Whole},
        value::Value,
    },
};

use super::{REM, float, format::fault, ordering, whole};

/// What two values are compared by. Lengths have to be of the same unit, which Rust checks.
pub fn measure(value: &Value) -> Option<f64> {
    match value {
        Value::Length(Length::Px(it) | Length::Rem(it) | Length::Relative(it)) => Some(*it),
        _ => value.number(),
    }
}

/// An operator of two whole numbers, or why it can't be done.
pub fn whole_result<'a>(name: &str, a: i128, b: &Value<'a>, one: Whole) -> whole::Found<'a> {
    let whole = match (name, b) {
        ("shl" | "shr", _) => one,
        (_, Value::Integer(_, other)) => one.with(*other),
        _ => one,
    };
    whole::method(a, whole, name, std::slice::from_ref(b))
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
        (Value::Bool(a), Value::Bool(b)) => known(match name {
            "bitand" => Some(Value::Bool(a & b)),
            "bitor" => Some(Value::Bool(a | b)),
            "bitxor" => Some(Value::Bool(a ^ b)),
            _ => None,
        }),
        (Value::Default, Value::Integer(_, whole)) => {
            arithmetic(name, &Value::Integer(0, *whole), right)
        }
        (Value::Default, Value::Length(length)) => {
            arithmetic(name, &Value::Length(each_length(*length, |_| 0.)), right)
        }
        (Value::Integer(a, one), Value::Integer(..)) => {
            known(whole_result(name, *a, right, *one).and_then(|it| it.ok()))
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
        return Some(whole::read(text, 10, whole));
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
        Value::Char(char) => {
            let number = u32::from(*char).into();
            if !whole.fits(number) {
                let error = u8::try_from(char::MAX).err()?;
                return Some(Value::error(fault(
                    "TryFromCharError",
                    "",
                    &error.to_string(),
                )));
            }
            number
        }
        value => value.whole()?,
    };
    let from = match value.open() {
        Value::Integer(_, from) => from,
        _ => Whole::Any,
    };
    Some(match whole.fits_from(from, number) {
        true => Value::good(Value::Integer(number, whole)),
        false => {
            let is_under = number < 0 && from != Whole::U128;
            unfitted(u8::try_from(if is_under { -1i32 } else { 300 }).err())
        }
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
            Value::Bool(it) => Some(f64::from(*it)),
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
pub fn constant<'a>(path: &[String]) -> Option<Value<'a>> {
    let (name, before) = path.split_last()?;
    let of = before.last().map(String::as_str);
    if of == Some("consts") {
        let float = before.iter().rev().find_map(|it| Float::of(it));
        return float::constant(float.unwrap_or_default(), name, true);
    }
    if let Some(float) = of.and_then(Float::of) {
        return float::constant(float, name, false);
    }
    let name = name.as_str();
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
            "BITS" => Value::Integer(whole.bits().into(), Whole::U32),
            "MIN" if whole.least() < 0 => Value::Integer(whole.least(), whole),
            "MIN" => Value::Integer(1, whole),
            _ => return None,
        });
    }
    None
}

/// The associated functions of the numbers.
pub fn function<'a>(of: &str, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let whole = Whole::of(of);
    match (name, given) {
        ("from_str_radix", [Value::Text(text), base]) => {
            Some(whole::read(text, base.whole()?.try_into().ok()?, whole?))
        }
        ("from_be_bytes" | "from_le_bytes" | "from_ne_bytes", [Value::List(list)]) => {
            let mut bytes = super::bytes(&list.all())?;
            if name != "from_be_bytes" {
                bytes.reverse();
            }
            if let Some(float) = Float::of(of) {
                return float::from_bytes(float, &bytes);
            }
            let number = bytes.iter().fold(0, |all, it| all << 8 | i128::from(*it));
            Some(Value::Integer(whole?.wrap(number), whole?))
        }
        ("from_be" | "from_le", [it]) => whole::function(whole?, name, it.whole()?),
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
        && let Some(found) = small_method(*it, *whole, name, given)
    {
        return Some(found);
    }
    if let Value::Number(it, float) = value {
        let float = given.iter().fold(*float, |float, it| match it {
            Value::Number(_, other) => float.with(*other),
            _ => float,
        });
        if let Some(found) = float::method(*it, float, name, given) {
            return Some(found);
        }
    }
    // The lengths, and the numbers that nobody says if they have decimals.
    let number = measure(value)?;
    let like = |it: f64| {
        Some(match value {
            Value::Integer(_, whole) => Value::Integer(it as i128, *whole),
            Value::Length(length) => Value::Length(each_length(*length, |_| it)),
            Value::Number(_, float) => Value::Number(float.round(it), *float),
            _ => return None,
        })
    };
    let others: Option<Vec<_>> = given.iter().map(measure).collect();
    match (name, &others?[..]) {
        ("max", [other]) => like(number.max(*other)),
        ("min", [other]) => like(number.min(*other)),
        ("clamp", [least, most]) if least <= most => like(number.clamp(*least, *most)),
        ("abs", []) => like(number.abs()),
        ("round", []) => like(number.round()),
        ("floor", []) => like(number.floor()),
        ("ceil", []) => like(number.ceil()),
        ("trunc", []) => like(number.trunc()),
        ("half", []) => like(number / 2.),
        ("signum", []) => like(number.signum()),
        ("powf" | "pow", [by]) => like(number.powf(*by)),
        ("is_zero", []) => Some(Value::Bool(number == 0.)),
        ("total_cmp", [other]) => Some(ordering(number.total_cmp(other))),
        ("as_f32", []) => Some(Value::Number(Float::F32.round(number), Float::F32)),
        ("to_f64" | "as_f64", []) => Some(Value::Number(number, Float::F64)),
        ("to_pixels", [_]) => match value {
            Value::Length(Length::Rem(it)) => Some(Value::Length(Length::Px(it * REM))),
            _ => Some(value.clone()),
        },
        _ => None,
    }
}

/// The method of a whole number, or why it panics.
pub fn whole_method<'a>(value: &Value<'a>, name: &str, given: &[Value<'a>]) -> whole::Found<'a> {
    let Value::Integer(it, whole) = value else {
        return None;
    };
    let takes = given_to(&Value::Integer(0, Whole::U8), name);
    let is_same = takes.first().is_some_and(|it| it.is("u8"));
    let whole = given.iter().fold(*whole, |whole, it| match it {
        Value::Integer(_, other) if is_same => whole.with(*other),
        _ => whole,
    });
    whole::method(*it, whole, name, given)
}

/// Those of a byte, and of a `NonZero`, which is only its number.
fn small_method<'a>(it: i128, whole: Whole, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    if name == "get" && given.is_empty() {
        return Some(Value::Integer(it, whole));
    }
    if !matches!(whole, Whole::U8 | Whole::Any) || !name.contains("ascii") {
        return None;
    }
    let byte = u8::try_from(it).ok()?;
    let char = char::from(byte);
    let same = |it: char| Value::Integer(u32::from(it).into(), whole);
    match name {
        "escape_ascii" => {
            let text = byte.escape_ascii().to_string();
            Some(Value::items(text.chars().map(Value::Char)))
        }
        "to_ascii_uppercase" => Some(same(char.to_ascii_uppercase())),
        "to_ascii_lowercase" => Some(same(char.to_ascii_lowercase())),
        "eq_ignore_ascii_case" => {
            let other = u8::try_from(given.first()?.whole()?).ok()?;
            Some(Value::Bool(byte.eq_ignore_ascii_case(&other)))
        }
        _ => super::text::char_method(char, name, given),
    }
}

pub fn duration<'a>(name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let number = given.first()?.number()?;
    if let ("try_from_secs_f32" | "try_from_secs_f64", Value::Number(_, float)) = (name, &given[0])
    {
        let made = match float {
            Float::F32 => Duration::try_from_secs_f32(number as f32),
            _ => Duration::try_from_secs_f64(number),
        };
        return Some(match made {
            Ok(it) => Value::good(Value::Duration(it)),
            Err(error) => {
                let text = error.to_string();
                Value::error(super::format::fault("TryFromFloatSecsError", "", &text))
            }
        });
    }
    let whole = given.first()?.whole().and_then(|it| u64::try_from(it).ok());
    Some(Value::Duration(match (name, whole) {
        ("from_secs", Some(it)) => Duration::from_secs(it),
        ("from_millis", Some(it)) => Duration::from_millis(it),
        ("from_micros", Some(it)) => Duration::from_micros(it),
        ("from_nanos_u128", Some(it)) => Duration::from_nanos_u128(it.into()),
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
    let count = given.first().and_then(Value::whole);
    let count = count.and_then(|it| u32::try_from(it).ok());
    match (name, other) {
        ("checked_mul", _) => Some(Value::option(it.checked_mul(count?).map(Value::Duration))),
        ("checked_div", _) => Some(Value::option(it.checked_div(count?).map(Value::Duration))),
        ("saturating_mul", _) => Some(Value::Duration(it.saturating_mul(count?))),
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
        ("div_duration_f64", Some(other)) => {
            Some(Value::Number(it.div_duration_f64(other), Float::F64))
        }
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
    let ty = |name| Ty::new(name, Vec::new());
    let first = match name.rsplit('_').next() {
        Some("pow" | "shl" | "shr" | "left" | "right") if !name.starts_with("funnel") => "u32",
        Some("powi") => "i32",
        // Those of the same size with sign, or without it.
        Some("signed") if name != "cast_signed" => &same.replace('u', "i"),
        Some("unsigned") if name != "cast_unsigned" => &same.replacen('i', "u", 1),
        _ => same,
    };
    let second = if name.starts_with("funnel") {
        "u32"
    } else {
        same
    };
    vec![ty(first), ty(second), ty(same)]
}
