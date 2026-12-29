//! What the numbers with decimals do. It is done by the type each one has in Rust, because an
//! `f32` doesn't give the same as an `f64` that is made shorter at the end.

use crate::run::{
    ty::{Float, Whole},
    value::{Kind, Value},
};

use super::ordering;

/// The method of a number, by its real type.
pub fn method<'a>(it: f64, float: Float, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    match float {
        Float::F32 => of_f32::method(it as f32, float, name, given),
        _ => of_f64::method(it, float, name, given),
    }
}

/// `f32::EPSILON`, or `f32::consts::PI` when `is_const`.
pub fn constant<'a>(float: Float, name: &str, is_const: bool) -> Option<Value<'a>> {
    match (float, is_const) {
        (Float::F32, true) => of_f32::of_consts(name, float),
        (_, true) => of_f64::of_consts(name, float),
        (Float::F32, false) => of_f32::constant(name, float),
        (_, false) => of_f64::constant(name, float),
    }
}

/// From the bytes in the order of the biggest first.
pub fn from_bytes<'a>(float: Float, bytes: &[u8]) -> Option<Value<'a>> {
    let number = match float {
        Float::F32 => f32::from_be_bytes(bytes.try_into().ok()?).into(),
        _ => f64::from_be_bytes(bytes.try_into().ok()?),
    };
    Some(Value::Number(number, float))
}

macro_rules! floats {
    ($($module:ident $float:ident $bits:ident;)+) => {
        $(
            mod $module {
                use super::*;

                pub fn method<'a>(
                    it: $float,
                    float: Float,
                    name: &str,
                    given: &[Value<'a>],
                ) -> Option<Value<'a>> {
                    let like = |it: $float| Some(Value::Number(it.into(), float));
                    let is = |it: bool| Some(Value::Bool(it));
                    if let ("powi", [by]) = (name, given) {
                        return like(it.powi(by.whole()?.try_into().ok()?));
                    }
                    let others = given.iter().map(|it| Some(it.number()? as $float));
                    let others: Vec<$float> = others.collect::<Option<_>>()?;
                    floats! {
                        name, &others[..], it, like;
                        abs round round_ties_even floor ceil trunc fract sqrt cbrt signum recip
                        exp exp2 exp_m1 ln ln_1p log2 log10 to_radians to_degrees next_up next_down
                        sin cos tan asin acos atan sinh cosh tanh asinh acosh atanh;
                        max min copysign powf log hypot atan2 rem_euclid div_euclid midpoint;
                        algebraic_add + algebraic_sub - algebraic_mul * algebraic_div /
                        algebraic_rem %
                    }
                    match (name, &others[..]) {
                        ("clamp", [least, most]) if least <= most => like(it.clamp(*least, *most)),
                        ("mul_add", [by, more]) => like(it.mul_add(*by, *more)),
                        ("sin_cos", []) => {
                            Some(Value::tuple([like(it.sin())?, like(it.cos())?]))
                        }
                        ("is_nan", []) => is(it.is_nan()),
                        ("is_finite", []) => is(it.is_finite()),
                        ("is_infinite", []) => is(it.is_infinite()),
                        ("is_normal", []) => is(it.is_normal()),
                        ("is_subnormal", []) => is(it.is_subnormal()),
                        ("is_sign_negative", []) => is(it.is_sign_negative()),
                        ("is_sign_positive", []) => is(it.is_sign_positive()),
                        ("total_cmp", [other]) => Some(ordering(it.total_cmp(other))),
                        ("to_bits", []) => {
                            Some(Value::Integer(it.to_bits().into(), Whole::$bits))
                        }
                        ("to_be_bytes", []) => bytes(it.to_be_bytes()),
                        ("to_le_bytes", []) => bytes(it.to_le_bytes()),
                        ("to_ne_bytes", []) => bytes(it.to_ne_bytes()),
                        _ => None,
                    }
                }

                pub fn constant<'a>(name: &str, float: Float) -> Option<Value<'a>> {
                    let whole = |it: i128, whole| Some(Value::Integer(it, whole));
                    let number = match name {
                        "MAX" => $float::MAX,
                        "MIN" => $float::MIN,
                        "EPSILON" => $float::EPSILON,
                        "MIN_POSITIVE" => $float::MIN_POSITIVE,
                        "INFINITY" => $float::INFINITY,
                        "NEG_INFINITY" => $float::NEG_INFINITY,
                        "NAN" => $float::NAN,
                        "RADIX" => return whole($float::RADIX.into(), Whole::U32),
                        "DIGITS" => return whole($float::DIGITS.into(), Whole::U32),
                        "MANTISSA_DIGITS" => {
                            return whole($float::MANTISSA_DIGITS.into(), Whole::U32);
                        }
                        "MIN_EXP" => return whole($float::MIN_EXP.into(), Whole::I32),
                        "MAX_EXP" => return whole($float::MAX_EXP.into(), Whole::I32),
                        "MIN_10_EXP" => return whole($float::MIN_10_EXP.into(), Whole::I32),
                        "MAX_10_EXP" => return whole($float::MAX_10_EXP.into(), Whole::I32),
                        _ => return None,
                    };
                    Some(Value::Number(number.into(), float))
                }

                pub fn of_consts<'a>(name: &str, float: Float) -> Option<Value<'a>> {
                    floats! {
                        $float, name, float;
                        PI TAU E SQRT_2 LN_2 LN_10 LOG2_10 LOG2_E LOG10_2 LOG10_E FRAC_PI_2
                        FRAC_PI_3 FRAC_PI_4 FRAC_PI_6 FRAC_PI_8 FRAC_1_PI FRAC_2_PI FRAC_2_SQRT_PI
                        FRAC_1_SQRT_2 GOLDEN_RATIO EULER_GAMMA
                    }
                }
            }
        )+
    };
    (
        $name:ident, $others:expr, $it:ident, $like:ident;
        $($alone:ident)+;
        $($two:ident)+;
        $($sign:ident $by:tt)+
    ) => {
        match ($name, $others) {
            $((stringify!($alone), []) => return $like($it.$alone()),)+
            $((stringify!($two), [other]) => return $like($it.$two(*other)),)+
            $((stringify!($sign), [other]) => return $like($it $by *other),)+
            _ => {}
        }
    };
    ($type:ident, $name:ident, $float:ident; $($constant:ident)+) => {
        match $name {
            $(
                stringify!($constant) => {
                    Some(Value::Number(std::$type::consts::$constant.into(), $float))
                }
            )+
            _ => None,
        }
    };
}

fn bytes<'a, const N: usize>(all: [u8; N]) -> Option<Value<'a>> {
    let all = all.map(|it| Value::Integer(it.into(), Whole::U8));
    Some(Value::of_kind(Kind::Array, all))
}

floats! {
    of_f32 f32 U32;
    of_f64 f64 U64;
}
