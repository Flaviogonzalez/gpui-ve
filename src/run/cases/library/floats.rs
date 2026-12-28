use std::cmp::Ordering;
use std::num::FpCategory;
use std::str::FromStr;

fn t_f32_limits() -> Vec<String> {
    vec![
        format!("{} {} {}", f32::RADIX, f32::MANTISSA_DIGITS, f32::DIGITS),
        format!("{} {} {}", f32::EPSILON, f32::MIN_POSITIVE, f32::MAX),
        format!("{} {} {}", f32::MIN, f32::MIN_EXP, f32::MAX_EXP),
        format!("{} {}", f32::MIN_10_EXP, f32::MAX_10_EXP),
        format!("{} {} {}", f32::INFINITY, f32::NEG_INFINITY, f32::NAN.is_nan()),
        format!("{} {}", f32::MIN_POSITIVE.is_normal(), f32::from_bits(1).is_subnormal()),
    ]
}

fn t_f64_limits() -> Vec<String> {
    vec![
        format!("{} {} {}", f64::RADIX, f64::MANTISSA_DIGITS, f64::DIGITS),
        format!("{} {} {}", f64::EPSILON, f64::MIN_POSITIVE, f64::MAX),
        format!("{} {} {}", f64::MIN, f64::MIN_EXP, f64::MAX_EXP),
        format!("{} {}", f64::MIN_10_EXP, f64::MAX_10_EXP),
        format!("{} {} {}", f64::INFINITY, f64::NEG_INFINITY, f64::NAN.is_nan()),
        format!("{} {}", f64::MIN_POSITIVE.is_normal(), f64::from_bits(1).is_subnormal()),
    ]
}

fn t_f32_consts() -> Vec<String> {
    vec![
        format!("{} {}", std::f32::consts::PI, std::f32::consts::TAU),
        format!("{} {}", std::f32::consts::GOLDEN_RATIO, std::f32::consts::EULER_GAMMA),
        format!("{} {} {}", std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_3, std::f32::consts::FRAC_PI_4),
        format!("{} {} {}", std::f32::consts::FRAC_PI_6, std::f32::consts::FRAC_PI_8, std::f32::consts::FRAC_1_PI),
        format!("{} {} {}", std::f32::consts::FRAC_2_PI, std::f32::consts::FRAC_2_SQRT_PI, std::f32::consts::SQRT_2),
        format!("{} {} {}", std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::E, std::f32::consts::LOG2_E),
        format!("{} {} {}", std::f32::consts::LOG2_10, std::f32::consts::LOG10_E, std::f32::consts::LOG10_2),
        format!("{} {}", std::f32::consts::LN_2, std::f32::consts::LN_10),
    ]
}

fn t_f64_consts() -> Vec<String> {
    vec![
        format!("{} {}", std::f64::consts::PI, std::f64::consts::TAU),
        format!("{} {}", std::f64::consts::GOLDEN_RATIO, std::f64::consts::EULER_GAMMA),
        format!("{} {} {}", std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_3, std::f64::consts::FRAC_PI_4),
        format!("{} {} {}", std::f64::consts::FRAC_PI_6, std::f64::consts::FRAC_PI_8, std::f64::consts::FRAC_1_PI),
        format!("{} {} {}", std::f64::consts::FRAC_2_PI, std::f64::consts::FRAC_2_SQRT_PI, std::f64::consts::SQRT_2),
        format!("{} {} {}", std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::E, std::f64::consts::LOG2_E),
        format!("{} {} {}", std::f64::consts::LOG2_10, std::f64::consts::LOG10_E, std::f64::consts::LOG10_2),
        format!("{} {}", std::f64::consts::LN_2, std::f64::consts::LN_10),
    ]
}

fn t_classify_f32() -> Vec<String> {
    let tiny = f32::from_bits(1);
    let samples = [0.0f32, -0.0, 1.5, tiny, f32::INFINITY, f32::NEG_INFINITY, f32::NAN];
    vec![
        format!("{:?}", samples.map(f32::classify)),
        format!("{:?}", samples.map(f32::is_nan)),
        format!("{:?}", samples.map(f32::is_infinite)),
        format!("{:?}", samples.map(f32::is_finite)),
        format!("{:?}", samples.map(f32::is_normal)),
        format!("{:?}", samples.map(f32::is_subnormal)),
        format!("{:?}", 1.5f32.classify() == FpCategory::Normal),
        format!("{:?}", [tiny.classify(), (-tiny).classify(), 0.0f32.classify()]),
    ]
}

fn t_classify_f64() -> Vec<String> {
    let tiny = f64::from_bits(1);
    let samples = [0.0f64, -0.0, 2.5, tiny, f64::INFINITY, f64::NEG_INFINITY, f64::NAN];
    vec![
        format!("{:?}", samples.map(f64::classify)),
        format!("{:?}", samples.map(f64::is_nan)),
        format!("{:?}", samples.map(f64::is_infinite)),
        format!("{:?}", samples.map(f64::is_finite)),
        format!("{:?}", samples.map(f64::is_normal)),
        format!("{:?}", samples.map(f64::is_subnormal)),
        format!("{:?}", f64::MIN_POSITIVE.classify()),
        format!("{:?}", [tiny.classify(), f64::MAX.classify()]),
    ]
}

fn t_signs() -> Vec<String> {
    let pos_nan = f32::from_bits(0x7fc0_0000);
    let neg_nan = f32::from_bits(0xffc0_0000);
    vec![
        format!("{} {}", 1.0f32.is_sign_positive(), (-1.0f32).is_sign_negative()),
        format!("{} {}", 0.0f32.is_sign_positive(), (-0.0f32).is_sign_negative()),
        format!("{} {}", f32::INFINITY.is_sign_positive(), f32::NEG_INFINITY.is_sign_negative()),
        format!("{} {}", pos_nan.is_sign_positive(), neg_nan.is_sign_negative()),
        format!("{} {} {}", 3.5f32.signum(), (-3.5f32).signum(), 0.0f32.signum()),
        format!("{} {}", (-0.0f32).signum(), f32::INFINITY.signum()),
        format!("{}", f32::NAN.signum().is_nan()),
        format!("{} {}", 2.0f64.signum(), (-0.0f64).signum()),
    ]
}

fn t_next_f32() -> Vec<String> {
    let nan = f32::from_bits(0x7fc0_0000);
    vec![
        format!("{:#x} {:#x}", 1.0f32.next_up().to_bits(), 1.0f32.next_down().to_bits()),
        format!("{:#x} {:#x}", 0.0f32.next_up().to_bits(), 0.0f32.next_down().to_bits()),
        format!("{:#x} {:#x}", (-0.0f32).next_up().to_bits(), (-0.0f32).next_down().to_bits()),
        format!("{} {}", f32::INFINITY.next_up(), f32::INFINITY.next_down() == f32::MAX),
        format!("{} {}", f32::NEG_INFINITY.next_down(), f32::NEG_INFINITY.next_up() == f32::MIN),
        format!("{} {}", f32::MAX.next_up(), f32::MIN.next_down()),
        format!("{} {}", nan.next_up().is_nan(), nan.next_down().is_nan()),
        format!("{}", 1.0f32.next_down().next_up() == 1.0),
    ]
}

fn t_next_f64() -> Vec<String> {
    vec![
        format!("{:#x} {:#x}", 1.0f64.next_up().to_bits(), 1.0f64.next_down().to_bits()),
        format!("{:#x} {:#x}", 0.0f64.next_up().to_bits(), (-0.0f64).next_down().to_bits()),
        format!("{} {}", f64::INFINITY.next_down() == f64::MAX, f64::NEG_INFINITY.next_up() == f64::MIN),
        format!("{} {}", f64::MAX.next_up(), f64::MIN.next_down()),
        format!("{}", f64::from_bits(1).next_down() == 0.0),
        format!("{}", 2.5f64.next_up() > 2.5 && 2.5f64.next_down() < 2.5),
    ]
}

fn t_bits() -> Vec<String> {
    vec![
        format!("{:#x} {:#x}", 1.0f32.to_bits(), 1.5f32.to_bits()),
        format!("{:#x} {:#x}", 0.0f32.to_bits(), (-0.0f32).to_bits()),
        format!("{:#x} {:#x}", f32::INFINITY.to_bits(), f32::NEG_INFINITY.to_bits()),
        format!("{}", f32::from_bits(0x40490fdb)),
        format!("{:#x} {:#x}", 1.0f64.to_bits(), 1.5f64.to_bits()),
        format!("{:#x} {:#x}", 0.0f64.to_bits(), (-0.0f64).to_bits()),
        format!("{}", f64::from_bits(0x400921fb54442d18)),
        format!("{}", f32::from_bits(1.5f32.to_bits()) == 1.5),
    ]
}

fn t_bytes() -> Vec<String> {
    let a = 1.5f32;
    let b = -2.25f64;
    vec![
        format!("{:?}", a.to_be_bytes()),
        format!("{:?}", a.to_le_bytes()),
        format!("{:?}", b.to_be_bytes()),
        format!("{:?}", b.to_le_bytes()),
        format!("{}", f32::from_be_bytes(a.to_be_bytes()) == a),
        format!("{}", f32::from_le_bytes(a.to_le_bytes()) == a),
        format!("{}", f64::from_be_bytes(b.to_be_bytes()) == b),
        format!("{}", f32::from_ne_bytes(a.to_ne_bytes()) == a),
        format!("{}", f64::from_ne_bytes(b.to_ne_bytes()) == b),
        format!("{:?}", f32::from_le_bytes([0, 0, 0xc0, 0x3f])),
    ]
}

fn t_round() -> Vec<String> {
    let xs = [2.5f32, -2.5, 2.1, -2.1, 2.0, -0.0, 0.0];
    vec![
        format!("{:?}", xs.map(f32::floor)),
        format!("{:?}", xs.map(f32::ceil)),
        format!("{:?}", xs.map(f32::round)),
        format!("{:?}", xs.map(f32::trunc)),
        format!("{} {} {}", 2.5f64.floor(), 2.5f64.ceil(), 2.5f64.round()),
        format!("{} {} {}", (-2.5f64).floor(), (-2.5f64).ceil(), (-2.5f64).round()),
        format!("{} {}", f32::INFINITY.floor(), f32::NAN.round().is_nan()),
        format!("{} {}", 1.5f32.round(), (-1.5f32).round()),
    ]
}

fn t_round_ties_even() -> Vec<String> {
    vec![
        format!("{} {} {}", 0.5f32.round_ties_even(), 1.5f32.round_ties_even(), 2.5f32.round_ties_even()),
        format!("{} {} {}", 3.5f32.round_ties_even(), (-0.5f32).round_ties_even(), (-1.5f32).round_ties_even()),
        format!("{} {} {}", 0.5f64.round_ties_even(), 1.5f64.round_ties_even(), 2.5f64.round_ties_even()),
        format!("{} {}", 2.3f32.round_ties_even(), (-2.7f32).round_ties_even()),
        format!("{} {}", f32::INFINITY.round_ties_even(), f32::NAN.round_ties_even().is_nan()),
        format!("{:?}", [0.5f32, 1.5, 2.5, 3.5, 4.5].map(f32::round_ties_even)),
    ]
}

fn t_fract() -> Vec<String> {
    vec![
        format!("{} {} {}", 1.5f32.fract(), (-1.5f32).fract(), 2.0f32.fract()),
        format!("{} {}", 0.0f32.fract(), (-0.0f32).fract().is_sign_negative()),
        format!("{} {} {}", 3.25f64.fract(), (-3.25f64).fract(), 8.0f64.trunc()),
        format!("{} {}", f32::INFINITY.fract().is_nan(), f32::NAN.fract().is_nan()),
        format!("{:?}", [1.1f32, -1.1, 0.9, -0.9].map(|x| (x.trunc(), x.fract()))),
        format!("{}", (2.7f32.trunc() + 2.7f32.fract() - 2.7).abs() < f32::EPSILON),
    ]
}

fn t_abs_copy() -> Vec<String> {
    vec![
        format!("{} {} {}", (-3.5f32).abs(), 3.5f32.abs(), (-0.0f32).abs()),
        format!("{} {}", f32::NEG_INFINITY.abs(), f32::NAN.abs().is_nan()),
        format!("{} {} {}", 3.5f32.copysign(1.0), 3.5f32.copysign(-1.0), (-3.5f32).copysign(0.0)),
        format!("{} {}", (-3.5f32).copysign(-2.0), 1.0f32.copysign(-0.0).is_sign_negative()),
        format!("{} {}", (-8.0f64).abs(), 4.0f64.copysign(-1.0)),
        format!("{}", f32::from_bits(0x7fc0_0000).copysign(-1.0).is_sign_negative()),
    ]
}

fn t_min_max() -> Vec<String> {
    vec![
        format!("{} {} {}", 1.0f32.min(2.0), 1.0f32.max(2.0), f32::min(-3.0, 4.0)),
        format!("{} {}", 1.0f32.max(f32::NAN), f32::NAN.min(2.0)),
        format!("{} {}", f32::NAN.max(f32::NAN).is_nan(), f32::NAN.min(f32::NAN).is_nan()),
        format!("{} {}", 1.0f64.min(-4.0), 1.0f64.max(-4.0)),
        format!("{} {}", f64::INFINITY.min(1.0), f64::NEG_INFINITY.max(-2.0)),
        format!("{} {}", 0.0f32.max(1.0), (-5.0f32).min(-1.0)),
        format!("{:?}", [3.0f32, 1.0, 2.0].into_iter().fold(f32::INFINITY, f32::min)),
    ]
}

fn t_clamp() -> Vec<String> {
    vec![
        format!("{} {} {}", (-3.0f32).clamp(-2.0, 1.0), 0.0f32.clamp(-2.0, 1.0), 2.0f32.clamp(-2.0, 1.0)),
        format!("{}", f32::NAN.clamp(-2.0, 1.0).is_nan()),
        format!("{} {}", (-1.0f32).clamp(-0.0, 1.0).is_sign_negative(), 9.0f64.clamp(0.0, 1.0)),
        format!("{} {} {}", (-8.0f64).clamp(-3.0, 3.0), 0.5f64.clamp(-3.0, 3.0), 8.0f64.clamp(-3.0, 3.0)),
        format!("{} {}", 1.0f32.clamp(1.0, 1.0), (-2.0f32).clamp(-2.0, -2.0)),
        format!("{}", f64::INFINITY.clamp(-10.0, 10.0)),
    ]
}

fn t_midpoint() -> Vec<String> {
    vec![
        format!("{} {}", 1.0f32.midpoint(4.0), (-5.5f32).midpoint(8.0)),
        format!("{} {}", 1.0f64.midpoint(3.0), f64::MAX.midpoint(f64::MAX)),
        format!("{}", f32::NAN.midpoint(1.0).is_nan()),
        format!("{}", 1.0f32.midpoint(f32::NAN).is_nan()),
        format!("{}", f32::INFINITY.midpoint(f32::NEG_INFINITY).is_nan()),
        format!("{} {}", f32::INFINITY.midpoint(1.0), f32::NEG_INFINITY.midpoint(-1.0)),
        format!("{}", 0.0f32.midpoint(-0.0) == 0.0),
    ]
}

fn t_total_cmp() -> Vec<String> {
    let neg_nan = f32::from_bits(0xffc0_0000);
    let pos_nan = f32::from_bits(0x7fc0_0000);
    let mut xs = [1.0f32, -0.0, 0.0, -5.0, f32::INFINITY, f32::NEG_INFINITY, pos_nan, neg_nan];
    xs.sort_by(f32::total_cmp);
    vec![
        format!("{:?}", 2.0f32.total_cmp(&1.0)),
        format!("{:?}", 1.0f32.total_cmp(&1.0)),
        format!("{:?}", (-0.0f32).total_cmp(&0.0)),
        format!("{:?}", neg_nan.total_cmp(&f32::NEG_INFINITY)),
        format!("{:?}", pos_nan.total_cmp(&f32::INFINITY)),
        format!("{:?}", 1.0f64.total_cmp(&f64::NAN)),
        format!("{:?}", xs.map(|x| (x.is_nan(), x.is_sign_negative(), x.classify()))),
        format!("{:?}", [3.0f64, -1.0, 2.0].map(|x| x.total_cmp(&0.0))),
    ]
}

fn t_partial() -> Vec<String> {
    vec![
        format!("{:?}", 1.0f32.partial_cmp(&2.0)),
        format!("{:?}", 2.0f32.partial_cmp(&2.0)),
        format!("{:?}", 1.0f64.partial_cmp(&f64::NAN)),
        format!("{:?}", f64::NAN.partial_cmp(&f64::NAN)),
        format!("{} {} {}", 0.0f32 == -0.0, 1.0f32 < 2.0, f32::NAN != f32::NAN),
        format!("{} {}", !(f32::NAN < 1.0), !(f32::NAN > 1.0)),
        format!("{:?}", [1.0f32, 2.0, 0.5].iter().max_by(|a, b| a.total_cmp(b))),
    ]
}

fn t_recip_deg() -> Vec<String> {
    vec![
        format!("{} {} {}", 2.0f32.recip(), 0.5f32.recip(), 4.0f64.recip()),
        format!("{} {}", 0.0f32.recip(), f32::INFINITY.recip()),
        format!("{} {}", (-0.0f32).recip(), f32::NEG_INFINITY.recip()),
        format!("{:.4} {:.4}", 180.0f32.to_radians(), std::f32::consts::PI.to_degrees()),
        format!("{:.4} {:.4}", 90.0f64.to_radians(), std::f64::consts::FRAC_PI_2.to_degrees()),
        format!("{:.4} {:.4}", 0.0f32.to_degrees(), 0.0f32.to_radians()),
        format!("{}", f32::NAN.recip().is_nan()),
    ]
}

fn t_mul_euclid() -> Vec<String> {
    vec![
        format!("{} {}", 2.0f32.mul_add(3.0, 1.0), 2.0f64.mul_add(3.0, 1.0)),
        format!("{} {}", 7.0f32.div_euclid(4.0), (-7.0f32).div_euclid(4.0)),
        format!("{} {}", 7.0f32.div_euclid(-4.0), (-7.0f32).div_euclid(-4.0)),
        format!("{} {}", 7.0f32.rem_euclid(4.0), (-7.0f32).rem_euclid(4.0)),
        format!("{} {}", 7.0f64.rem_euclid(-4.0), (-7.0f64).rem_euclid(-4.0)),
        format!("{} {}", 1.0f32.mul_add(0.0, 5.0), f32::NAN.mul_add(1.0, 1.0).is_nan()),
        format!("{} {}", 8.5f64.div_euclid(2.0), 8.5f64.rem_euclid(2.0)),
    ]
}

fn t_pow_root() -> Vec<String> {
    vec![
        format!("{} {} {}", 2.0f32.powi(10), 2.0f32.powi(0), 2.0f32.powi(-2)),
        format!("{} {} {}", 9.0f32.sqrt(), 0.0f32.sqrt(), 4.0f64.sqrt()),
        format!("{} {}", (-1.0f32).sqrt().is_nan(), f32::INFINITY.sqrt()),
        format!("{} {} {}", 8.0f32.cbrt(), (-8.0f32).cbrt(), 27.0f64.cbrt()),
        format!("{} {} {}", 3.0f32.hypot(4.0), 5.0f64.hypot(12.0), 0.0f32.hypot(0.0)),
        format!("{} {}", 2.0f32.powf(3.0), 9.0f64.powf(0.5)),
        format!("{} {}", 4.0f32.powf(-1.0), 1.0f32.powi(i32::MIN)),
    ]
}

fn t_exp_log() -> Vec<String> {
    vec![
        format!("{} {} {}", 0.0f32.exp(), 1.0f32.ln(), 0.0f64.exp2()),
        format!("{} {} {}", 3.0f32.exp2(), 8.0f32.log2(), 1000.0f32.log10()),
        format!("{} {} {}", 8.0f32.log(2.0), 1.0f64.ln(), 2.0f64.log2()),
        format!("{} {}", 0.0f32.ln(), (-1.0f32).ln().is_nan()),
        format!("{} {}", 0.0f32.exp_m1(), 0.0f32.ln_1p()),
        format!("{} {}", 1.0f64.exp_m1() > 1.7, 0.0f64.ln_1p()),
        format!("{} {}", f32::INFINITY.exp(), f32::NEG_INFINITY.exp()),
        format!("{} {}", 1.0f32.log2(), 10.0f32.log10()),
    ]
}

fn t_trig() -> Vec<String> {
    let (s, c) = 0.0f32.sin_cos();
    let (s64, c64) = 0.0f64.sin_cos();
    vec![
        format!("{} {} {}", 0.0f32.sin(), 0.0f32.cos(), 0.0f32.tan()),
        format!("{} {} {}", 0.0f32.asin(), 1.0f32.acos(), 0.0f32.atan()),
        format!("{:.4} {:.4}", 1.0f32.atan2(0.0), 0.0f32.atan2(-1.0)),
        format!("{} {}", s, c),
        format!("{} {}", s64, c64),
        format!("{} {}", 2.0f32.asin().is_nan(), 2.0f32.acos().is_nan()),
        format!("{} {} {}", 0.0f64.sin(), 0.0f64.cos(), 1.0f64.atan()),
        format!("{}", f32::INFINITY.sin().is_nan()),
    ]
}

fn t_hyper() -> Vec<String> {
    vec![
        format!("{} {} {}", 0.0f32.sinh(), 0.0f32.cosh(), 0.0f32.tanh()),
        format!("{} {} {}", 0.0f32.asinh(), 1.0f32.acosh(), 0.0f32.atanh()),
        format!("{} {}", 1.0f32.atanh(), (-1.0f32).atanh()),
        format!("{} {}", 0.5f32.acosh().is_nan(), 2.0f32.atanh().is_nan()),
        format!("{} {} {}", 0.0f64.sinh(), 0.0f64.cosh(), 0.0f64.tanh()),
        format!("{} {}", 0.0f64.asinh(), 1.0f64.acosh()),
        format!("{} {}", f32::INFINITY.tanh(), f32::NEG_INFINITY.tanh()),
    ]
}

fn t_algebraic() -> Vec<String> {
    vec![
        format!("{} {}", 2.0f32.algebraic_add(3.0), 5.0f32.algebraic_sub(1.5)),
        format!("{} {}", 4.0f32.algebraic_mul(2.5), 9.0f32.algebraic_div(3.0)),
        format!("{}", 7.0f32.algebraic_rem(4.0)),
        format!("{} {}", 2.0f64.algebraic_add(3.0), 8.0f64.algebraic_div(2.0)),
        format!("{} {}", 1.5f64.algebraic_mul(2.0), 5.0f64.algebraic_sub(2.0)),
        format!("{}", (-7.0f32).algebraic_rem(4.0)),
        format!("{}", 0.0f32.algebraic_add(-0.0) == 0.0),
    ]
}

fn t_from_nums() -> Vec<String> {
    vec![
        format!("{} {}", f32::from(-3i8), f32::from(200u8)),
        format!("{} {}", f32::from(i16::MIN), f32::from(u16::MAX)),
        format!("{} {}", f64::from(-3i8), f64::from(200u8)),
        format!("{} {}", f64::from(i16::MIN), f64::from(u16::MAX)),
        format!("{} {}", f64::from(i32::MIN), f64::from(u32::MAX)),
        format!("{} {}", f64::from(1.5f32), f64::from(-0.0f32).is_sign_negative()),
        format!("{} {}", f32::from(false), f32::from(true)),
        format!("{} {}", f64::from(false), f64::from(true)),
        format!("{} {}", f32::default(), f64::default()),
    ]
}

fn t_parse_ok() -> Vec<String> {
    let texts = ["0", "-0", "1.5", "+2.25", "1e3", "1.2E-2", "inf", "-inf", "NaN", "  3.5  "];
    vec![
        format!("{:?}", "1.5".parse::<f32>()),
        format!("{:?}", "-2.25".parse::<f64>()),
        format!("{:?}", f32::from_str("inf")),
        format!("{:?}", f64::from_str("-infinity")),
        format!("{:?}", "NaN".parse::<f32>().map(f32::is_nan)),
        format!("{:?}", texts.map(|t| t.trim().parse::<f32>().ok())),
        format!("{:?}", "0x1".parse::<f32>().ok()),
        format!("{:?}", ".5".parse::<f64>()),
        format!("{:?}", "5.".parse::<f32>()),
    ]
}

fn t_parse_err() -> Vec<String> {
    vec![
        format!("{}", "".parse::<f32>().unwrap_err()),
        format!("{}", "z".parse::<f64>().unwrap_err()),
        format!("{}", "1.2.3".parse::<f32>().unwrap_err()),
        format!("{:?}", "".parse::<f64>().err().map(|e| e.to_string())),
        format!("{:?}", "++1".parse::<f32>().is_err()),
        format!("{:?}", "1e".parse::<f64>().is_err()),
        format!("{:?}", "nan".parse::<f32>().map(f32::is_nan)),
        format!("{}", "  ".parse::<f32>().unwrap_err()),
    ]
}

fn t_fmt_plain() -> Vec<String> {
    vec![
        format!("{} {} {}", 1.0f32, 1.0f64, 1.5),
        format!("{} {}", -0.0f32, -0.0f64),
        format!("{} {} {}", f32::NAN, f32::INFINITY, f32::NEG_INFINITY),
        format!("{} {}", 0.1f32 + 0.2f32, 0.1f64 + 0.2f64),
        format!("{:.0} {:.2} {:.5}", 1.5f32, 1.235, 1.2f64),
        format!("{:+} {:+.1} {:08.2}", 1.25f32, -3.0, 1.5),
        format!("{:>8}|{:<8}|{:^8}|", 1.5f32, 1.5f32, 1.5f32),
        format!("{:.3} {:.3}", 1.0f32 / 3.0, 1.0f64 / 3.0),
    ]
}

fn t_fmt_debug_exp() -> Vec<String> {
    vec![
        format!("{:?}", 1.0f32),
        format!("{:?}", 1.0f64),
        format!("{:?}", 0.1f64 + 0.2f64),
        format!("{:?}", [1.0f32, -0.0, f32::NAN, f32::INFINITY]),
        format!("{:e} {:E}", 1500.0f32, 0.00025f64),
        format!("{:.2e} {:.3E}", 1500.0f64, 0.00025f32),
        format!("{:e} {:e}", f64::NAN, f64::NEG_INFINITY),
        format!("{:?} {:?}", -0.0f32, 1e21f64),
    ]
}

fn t_sum_product() -> Vec<String> {
    vec![
        format!("{}", [1.5f32, 2.5, 3.0].into_iter().sum::<f32>()),
        format!("{}", [1.5f64, 2.5, 3.0].into_iter().sum::<f64>()),
        format!("{}", std::iter::empty::<f32>().sum::<f32>()),
        format!("{}", [2.0f32, 3.0, 4.0].into_iter().product::<f32>()),
        format!("{}", [2.0f64, 0.5, 4.0].into_iter().product::<f64>()),
        format!("{}", std::iter::empty::<f64>().product::<f64>()),
        format!("{}", [1.0f32].into_iter().sum::<f32>()),
        format!("{}", [-1.0f32, 1.0, 2.0].into_iter().product::<f32>()),
    ]
}

fn t_bool_then() -> Vec<String> {
    let mut seen = 0;
    let a = true.then_some({
        seen += 1;
        7
    });
    let b = false.then_some({
        seen += 1;
        8
    });
    let mut lazy = 0;
    let c = true.then(|| {
        lazy += 1;
        9
    });
    let d = false.then(|| {
        lazy += 1;
        10
    });
    vec![
        format!("{:?} {:?}", false.then_some(0), true.then_some(0)),
        format!("{:?} {:?}", false.then(|| 0), true.then(|| 0)),
        format!("{a:?} {b:?} {seen}"),
        format!("{c:?} {d:?} {lazy}"),
        format!("{:?}", true.then_some("yes")),
        format!("{:?}", false.then(|| String::from("no"))),
        format!("{:?}", (3 > 2).then_some(3 > 2)),
    ]
}

fn t_bool_result() -> Vec<String> {
    let mut seen = 0;
    let a = true.ok_or({
        seen += 1;
        "eager"
    });
    let b = false.ok_or({
        seen += 1;
        "eager"
    });
    let mut lazy = 0;
    let c = true.ok_or_else(|| {
        lazy += 1;
        "lazy"
    });
    let d = false.ok_or_else(|| {
        lazy += 1;
        "lazy"
    });
    vec![
        format!("{:?} {:?}", false.ok_or(0), true.ok_or(0)),
        format!("{:?} {:?}", false.ok_or_else(|| 0), true.ok_or_else(|| 0)),
        format!("{a:?} {b:?} {seen}"),
        format!("{c:?} {d:?} {lazy}"),
        format!("{:?}", (1 == 1).ok_or("no")),
        format!("{:?}", "".is_empty().ok_or_else(|| "empty")),
    ]
}

fn t_bool_toggle() -> Vec<String> {
    let mut flag = false;
    flag.toggle();
    let after_one = flag;
    flag.toggle();
    let mut other = true;
    other.toggle();
    vec![
        format!("{after_one} {flag}"),
        format!("{other}"),
        format!("{}", {
            let mut bit = false;
            bit.toggle();
            bit.toggle();
            bit.toggle();
            bit
        }),
        format!("{}", {
            let mut bit = true;
            (0..4).for_each(|_| bit.toggle());
            bit
        }),
        format!("{} {}", false, true),
    ]
}

fn t_bool_ord() -> Vec<String> {
    vec![
        format!("{} {} {}", false < true, true > false, false == false),
        format!("{:?}", false.cmp(&true)),
        format!("{:?}", true.cmp(&true)),
        format!("{:?}", true.cmp(&false)),
        format!("{:?}", false.partial_cmp(&true)),
        format!("{} {}", bool::default(), bool::from(false)),
        format!("{:?}", [true, false, true].into_iter().min()),
        format!("{:?}", [true, false, true].into_iter().max()),
        format!("{}", [false, true, false].into_iter().filter(|b| *b).count()),
    ]
}

fn t_bool_parse() -> Vec<String> {
    vec![
        format!("{:?}", "true".parse::<bool>()),
        format!("{:?}", "false".parse::<bool>()),
        format!("{:?}", bool::from_str("true")),
        format!("{:?}", bool::from_str("false")),
        format!("{}", "yes".parse::<bool>().unwrap_err()),
        format!("{}", "True".parse::<bool>().unwrap_err()),
        format!("{}", "".parse::<bool>().unwrap_err()),
        format!("{:?}", " true".parse::<bool>().is_err()),
        format!("{} {} {:?} {:?}", true, false, true, false),
        format!("{:>6}|{:<6}|", true, false),
    ]
}

fn t_cast_narrow() -> Vec<String> {
    vec![
        format!("{} {} {}", 300u16 as u8, 65537i32 as u16, 200u8 as i8),
        format!("{} {} {}", (-1i8) as u8, (-1i16) as u16, (-1i32) as u32),
        format!("{} {} {}", 128u8 as i8, 32768u16 as i16, 2147483648u32 as i32),
        format!("{} {} {}", u64::MAX as i32, i32::MIN as u32, u32::MAX as i32),
        format!("{} {} {}", 1000u32 as u8, (-200i16) as u8, 255u8 as i8),
        format!("{} {} {}", i64::MAX as i32, u128::MAX as u8, i128::MIN as i8),
        format!("{} {} {}", 7u8 as u16, -7i8 as i16, 7u8 as i32),
        format!("{} {}", 1usize as u8, (-1i8) as i32),
    ]
}

fn t_cast_float_int() -> Vec<String> {
    vec![
        format!("{} {} {}", 3.99f32 as i32, (-1.5f32) as i32, 3.99f64 as i32),
        format!("{} {} {}", (-1.5f32) as u8, (-1.5f64) as u8, 1.9f32 as u8),
        format!("{} {} {}", f32::NAN as i32, f64::NAN as u8, f32::NAN as i64),
        format!("{} {} {}", f32::INFINITY as i32, f32::NEG_INFINITY as i32, f32::INFINITY as u8),
        format!("{} {} {}", 1e10f32 as i32, 1e20f64 as i32, (-1e20f64) as i32),
        format!("{} {} {}", 255.9f32 as u8, 256.0f32 as u8, (-0.9f32) as i8),
        format!("{} {} {}", 127.9f32 as i8, 128.0f32 as i8, (-129.0f32) as i8),
        format!("{} {}", 1.0f32 as usize, 0.0f64 as u64),
    ]
}

fn t_cast_int_float() -> Vec<String> {
    vec![
        format!("{} {} {}", 3i32 as f32, -7i8 as f64, 200u8 as f32),
        format!("{} {}", u64::MAX as f32, u64::MAX as f64),
        format!("{} {}", i32::MAX as f32, i32::MAX as f64),
        format!("{} {}", 16_777_217i32 as f32, 16_777_217i32 as f64),
        format!("{} {}", 1u128 as f32, 0u8 as f64),
        format!("{} {}", i64::MIN as f64, u32::MAX as f32),
        format!("{} {}", 42usize as f32, (-5isize) as f64),
    ]
}

fn t_cast_floats() -> Vec<String> {
    vec![
        format!("{} {}", 0.1f32 as f64, (0.1f64 + 0.7) as f32),
        format!("{} {}", 1.5f32 as f64, 1.5f64 as f32),
        format!("{} {}", f32::MAX as f64, f64::MAX as f32),
        format!("{} {}", f32::INFINITY as f64, f64::NEG_INFINITY as f32),
        format!("{}", (f32::NAN as f64).is_nan()),
        format!("{}", (f64::NAN as f32).is_nan()),
        format!("{} {}", 1.0f32 as f32, 2.25f64 as f64),
        format!("{}", (f32::MIN_POSITIVE as f64) == f64::from(f32::MIN_POSITIVE)),
    ]
}

fn t_cast_bool() -> Vec<String> {
    vec![
        format!("{} {} {}", true as i32, false as i32, true as u8),
        format!("{} {} {}", true as i8, false as u16, true as i16),
        format!("{} {} {}", true as u32, false as i64, true as u64),
        format!("{} {} {}", true as i128, false as u128, true as usize),
        format!("{} {}", true as isize, false as isize),
        format!("{} {}", i32::from(true), u8::from(false)),
        format!("{} {}", f32::from(true) as i32, f64::from(false) as i32),
        format!("{} {}", (true as u8) + (false as u8), [true, false, true].map(|b| b as i32).iter().sum::<i32>()),
    ]
}

fn t_cast_mix() -> Vec<String> {
    vec![
        format!("{} {}", 'A' as u8, 65u8 as char),
        format!("{} {}", 0xFFu8 as char as u32, -1i8 as u8 as i16),
        format!("{} {}", (300u16 as u8) as i8, (1.9f32 as i32) as f64),
        format!("{} {}", ((-3.7f64) as i32) as f32, (true as u8) as f32),
        format!("{} {}", u16::MAX as u8 as u32, i8::MIN as u8),
        format!("{} {}", 1.0f32 as i32 as f32, 9.9f64 as u8),
        format!("{} {}", (usize::from(true)) as f64, (isize::from(false)) as f32),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_f32_limits(),
        t_f64_limits(),
        t_f32_consts(),
        t_f64_consts(),
        t_classify_f32(),
        t_classify_f64(),
        t_signs(),
        t_next_f32(),
        t_next_f64(),
        t_bits(),
        t_bytes(),
        t_round(),
        t_round_ties_even(),
        t_fract(),
        t_abs_copy(),
        t_min_max(),
        t_clamp(),
        t_midpoint(),
        t_total_cmp(),
        t_partial(),
        t_recip_deg(),
        t_mul_euclid(),
        t_pow_root(),
        t_exp_log(),
        t_trig(),
        t_hyper(),
        t_algebraic(),
        t_from_nums(),
        t_parse_ok(),
        t_parse_err(),
        t_fmt_plain(),
        t_fmt_debug_exp(),
        t_sum_product(),
        t_bool_then(),
        t_bool_result(),
        t_bool_toggle(),
        t_bool_ord(),
        t_bool_parse(),
        t_cast_narrow(),
        t_cast_float_int(),
        t_cast_int_float(),
        t_cast_floats(),
        t_cast_bool(),
        t_cast_mix(),
    ]
    .concat()
}
