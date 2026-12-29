use std::num::{
    IntErrorKind, NonZero, NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI128, NonZeroU8, NonZeroU16,
    NonZeroU32, NonZeroU64, NonZeroU128, NonZeroUsize, ParseIntError, Saturating, TryFromIntError,
    Wrapping,
};
use std::str::FromStr;

fn t_signed_limits() -> Vec<String> {
    vec![
        format!("{} {} {}", i8::MIN, i8::MAX, i8::BITS),
        format!("{} {} {}", i16::MIN, i16::MAX, i16::BITS),
        format!("{} {} {}", i32::MIN, i32::MAX, i32::BITS),
        format!("{} {} {}", i64::MIN, i64::MAX, i64::BITS),
        format!("{} {} {}", i128::MIN, i128::MAX, i128::BITS),
        format!("{} {}", isize::from(i8::MIN), isize::from(i16::MAX)),
    ]
}

fn t_unsigned_limits() -> Vec<String> {
    vec![
        format!("{} {} {}", u8::MIN, u8::MAX, u8::BITS),
        format!("{} {} {}", u16::MIN, u16::MAX, u16::BITS),
        format!("{} {} {}", u32::MIN, u32::MAX, u32::BITS),
        format!("{} {} {}", u64::MIN, u64::MAX, u64::BITS),
        format!("{} {} {}", u128::MIN, u128::MAX, u128::BITS),
        format!("{} {}", usize::from(u8::MAX), usize::MIN),
    ]
}

fn t_count_bits() -> Vec<String> {
    let samples = [0u8, 1, 0b1011, 0b1111_0000, 255];
    vec![
        format!("{:?}", samples.map(u8::count_ones)),
        format!("{:?}", samples.map(u8::count_zeros)),
        format!("{:?}", samples.map(u8::leading_zeros)),
        format!("{:?}", samples.map(u8::trailing_zeros)),
        format!("{:?}", samples.map(u8::leading_ones)),
        format!("{:?}", samples.map(u8::trailing_ones)),
        format!("{} {} {}", (-1i8).count_ones(), (-1i8).leading_ones(), i16::MIN.leading_ones()),
        format!("{} {} {}", 0i32.trailing_ones(), (-2i16).trailing_zeros(), 0x7fffu16.leading_ones()),
    ]
}

fn t_ones_index() -> Vec<String> {
    let n = 0b0110_0100u8;
    vec![
        format!("{:08b} {:08b}", n.isolate_highest_one(), n.isolate_lowest_one()),
        format!("{:?} {:?} {:?}", n.highest_one(), n.lowest_one(), 0u8.highest_one()),
        format!("{:?} {:?}", 0u8.lowest_one(), 0b1_0000u16.highest_one()),
        format!("{} {} {} {}", 0u32.bit_width(), 0b111u32.bit_width(), 0b1110u32.bit_width(), u8::MAX.bit_width()),
        format!("{:08b} {:?}", (-8i8).isolate_highest_one(), (-8i8).highest_one()),
        format!("{:08b} {:?}", i8::MIN.isolate_lowest_one(), i8::MIN.lowest_one()),
        format!("{:?} {:?}", 0i16.isolate_highest_one(), 0i16.highest_one()),
    ]
}

fn t_rotate_bits() -> Vec<String> {
    vec![
        format!("{:08b} {:08b}", 0b1001_0110u8.rotate_left(3), 0b1001_0110u8.rotate_right(3)),
        format!("{} {}", 1u8.rotate_left(9), 0x8000u16.rotate_right(1)),
        format!("{:#06x} {:#06x}", 0x1234u16.swap_bytes(), 0x1234u16.reverse_bits()),
        format!("{:#010x} {}", 0x0102_0304u32.swap_bytes(), 0x00ff_u16.reverse_bits()),
        format!("{} {}", (-2i8).rotate_left(1), i16::MIN.swap_bytes()),
        format!("{:032b}", 1u32.reverse_bits()),
        format!("{} {}", 0x0123_4567_89ab_cdefu64.swap_bytes(), 1u128.rotate_left(127)),
    ]
}

fn t_endian_words() -> Vec<String> {
    let be = 0x0102_0304u32.to_be();
    let le = 0x0102_0304u32.to_le();
    vec![
        format!("{:#010x} {:#010x}", be, le),
        format!("{:#010x} {:#010x}", u32::from_be(be), u32::from_le(le)),
        format!("{:#06x} {:#06x}", 0x00ffu16.to_be(), 0x00ffu16.to_le()),
        format!("{} {}", i16::from_be((-2i16).to_be()), i32::from_le(0x0102_0304i32.to_le())),
        format!("{:#018x}", 0x0102_0304_0506_0708u64.to_be()),
        format!("{}", u8::from_be(0xabu8.to_be())),
    ]
}

fn t_endian_bytes() -> Vec<String> {
    let n = 0x0102_0304u32;
    let back = u32::from_ne_bytes(n.to_ne_bytes());
    let signed = i32::from_le_bytes((-2i32).to_le_bytes());
    vec![
        format!("{:?}", n.to_be_bytes()),
        format!("{:?}", n.to_le_bytes()),
        format!("{}", u32::from_be_bytes([1, 2, 3, 4])),
        format!("{}", u32::from_le_bytes([4, 3, 2, 1])),
        format!("{:?}", (-2i16).to_be_bytes()),
        format!("{back} {signed}"),
        format!("{:?}", 0x0102_0304_0506_0708u64.to_le_bytes()),
        format!("{}", u128::from_be_bytes(1u128.to_be_bytes())),
        format!("{}", usize::from_le_bytes(0x0102usize.to_le_bytes())),
    ]
}

fn t_checked_add_sub() -> Vec<String> {
    vec![
        format!("{:?} {:?}", 5u8.checked_add(10), 250u8.checked_add(10)),
        format!("{:?} {:?}", 5u8.checked_sub(3), 5u8.checked_sub(6)),
        format!("{:?} {:?}", i8::MAX.checked_add(1), i8::MIN.checked_sub(1)),
        format!("{:?} {:?}", (-3i16).checked_add(10), 0i32.checked_sub(0)),
        format!("{:?} {:?}", u64::MAX.checked_add(1), u128::MAX.checked_sub(u128::MAX)),
        format!("{:?} {:?}", 7usize.checked_add(2), 0usize.checked_sub(1)),
    ]
}

fn t_checked_mul_div() -> Vec<String> {
    vec![
        format!("{:?} {:?}", 20u8.checked_mul(3), 20u8.checked_mul(20)),
        format!("{:?} {:?} {:?}", 10i32.checked_div(3), 10i32.checked_div(0), i8::MIN.checked_div(-1)),
        format!("{:?} {:?} {:?}", 10i32.checked_rem(3), 10i32.checked_rem(0), i8::MIN.checked_rem(-1)),
        format!("{:?} {:?}", (-7i16).checked_div(2), (-7i16).checked_rem(2)),
        format!("{:?} {:?}", u128::MAX.checked_mul(2), 9u64.checked_div(3)),
        format!("{:?} {:?}", 0u8.checked_mul(9), 1usize.checked_rem(1)),
    ]
}

fn t_checked_euclid_shift() -> Vec<String> {
    vec![
        format!("{:?} {:?}", (-7i32).checked_div_euclid(3), (-7i32).checked_rem_euclid(3)),
        format!("{:?} {:?}", i8::MIN.checked_div_euclid(-1), 8u8.checked_div_euclid(0)),
        format!("{:?} {:?}", 7u16.checked_rem_euclid(0), 7u16.checked_div_euclid(3)),
        format!("{:?} {:?} {:?}", 1u8.checked_shl(3), 1u8.checked_shl(8), 0x80u8.checked_shr(3)),
        format!("{:?} {:?}", (-16i8).checked_shr(2), (-16i8).checked_shl(8)),
        format!("{:?} {:?}", 1i32.checked_shl(31), 1i32.checked_shr(32)),
    ]
}

fn t_checked_signed_edges() -> Vec<String> {
    vec![
        format!("{:?} {:?} {:?}", 5i8.checked_neg(), i8::MIN.checked_neg(), 0i8.checked_neg()),
        format!("{:?} {:?} {:?}", (-5i8).checked_abs(), i8::MIN.checked_abs(), 0i16.checked_abs()),
        format!("{:?} {:?} {:?}", 2i32.checked_pow(10), 2i32.checked_pow(40), (-2i8).checked_pow(7)),
        format!("{:?} {:?} {:?}", 0u8.checked_neg(), 1u8.checked_neg(), u8::MAX.checked_neg()),
        format!("{:?} {:?}", 10i32.checked_isqrt(), (-1i32).checked_isqrt()),
        format!("{:?} {:?}", 0i8.checked_isqrt(), i16::MAX.checked_isqrt()),
    ]
}

fn t_checked_mixed() -> Vec<String> {
    vec![
        format!("{:?} {:?}", 5i8.checked_add_unsigned(10), i8::MAX.checked_add_unsigned(1)),
        format!("{:?} {:?}", 5i8.checked_sub_unsigned(10), i8::MIN.checked_sub_unsigned(1)),
        format!("{:?} {:?}", 5u8.checked_add_signed(3), 5u8.checked_add_signed(-10)),
        format!("{:?} {:?}", 5u8.checked_sub_signed(-3), 5u8.checked_sub_signed(10)),
        format!("{:?} {:?} {:?}", 9u8.checked_signed_diff(3), 3u8.checked_signed_diff(9), 0u8.checked_signed_diff(200)),
        format!("{:?} {:?}", u16::MAX.checked_signed_diff(0), 100u32.checked_add_signed(-40)),
        format!("{:?} {:?}", (-8i16).checked_add_unsigned(20), 8i16.checked_sub_unsigned(20)),
    ]
}

fn t_strict_arith() -> Vec<String> {
    vec![
        format!("{} {} {}", 5u8.strict_add(10), 20u8.strict_sub(3), 6u8.strict_mul(7)),
        format!("{} {} {}", 20i16.strict_div(3), 20i16.strict_rem(3), (-9i16).strict_div_euclid(4)),
        format!("{} {}", (-9i16).strict_rem_euclid(4), 5i8.strict_neg()),
        format!("{} {} {}", (-12i8).strict_abs(), 3i8.strict_pow(3), 4u8.strict_shl(2)),
        format!("{} {}", 0x80u8.strict_shr(3), 10i8.strict_add_unsigned(5)),
        format!("{} {}", 10i8.strict_sub_unsigned(3), 10u8.strict_add_signed(-4)),
        format!("{} {}", 10u8.strict_sub_signed(4), 10u8.strict_sub_signed(-2)),
    ]
}

fn t_wrapping_arith() -> Vec<String> {
    vec![
        format!("{} {} {}", 250u8.wrapping_add(10), 5u8.wrapping_sub(10), 20u8.wrapping_mul(20)),
        format!("{} {} {}", i8::MAX.wrapping_add(1), i8::MIN.wrapping_sub(1), i8::MIN.wrapping_neg()),
        format!("{} {} {}", 0u8.wrapping_neg(), 1u8.wrapping_neg(), i8::MIN.wrapping_abs()),
        format!("{} {} {}", (-3i8).wrapping_pow(3), 2u8.wrapping_pow(8), 3u16.wrapping_mul(u16::MAX)),
        format!("{} {}", i128::MAX.wrapping_add(1), u128::MAX.wrapping_add(2)),
        format!("{} {}", 7usize.wrapping_mul(3), 0isize.wrapping_neg()),
    ]
}

fn t_wrapping_div_shift() -> Vec<String> {
    vec![
        format!("{} {} {}", 100u8.wrapping_div(10), i8::MIN.wrapping_div(-1), (-7i32).wrapping_div(3)),
        format!("{} {} {}", i8::MIN.wrapping_rem(-1), (-7i32).wrapping_rem(3), 17u16.wrapping_rem(5)),
        format!("{} {} {}", i8::MIN.wrapping_div_euclid(-1), (-7i32).wrapping_div_euclid(3), (-7i32).wrapping_rem_euclid(3)),
        format!("{:08b} {:08b}", 0b1000_0001u8.wrapping_shl(1), 0b1000_0001u8.wrapping_shr(1)),
        format!("{} {}", 1u8.wrapping_shl(8), (-1i8).wrapping_shr(9)),
        format!("{} {}", 1i32.wrapping_shl(33), 0x10u16.wrapping_shr(20)),
    ]
}

fn t_wrapping_mixed() -> Vec<String> {
    vec![
        format!("{} {}", i8::MAX.wrapping_add_unsigned(1), i8::MIN.wrapping_sub_unsigned(1)),
        format!("{} {}", 0u8.wrapping_add_signed(-1), 0u8.wrapping_sub_signed(-1)),
        format!("{} {}", 5u8.wrapping_add_signed(10), 5u8.wrapping_sub_signed(10)),
        format!("{} {}", (-8i16).wrapping_add_unsigned(3), 8i16.wrapping_sub_unsigned(20)),
        format!("{} {}", u32::MAX.wrapping_add_signed(-1), 0u64.wrapping_sub_signed(1)),
    ]
}

fn t_saturating_unsigned() -> Vec<String> {
    vec![
        format!("{} {} {}", 250u8.saturating_add(10), 5u8.saturating_sub(10), 20u8.saturating_mul(20)),
        format!("{} {} {}", 5u8.saturating_add_signed(3), 5u8.saturating_add_signed(-10), 0u8.saturating_add_signed(-1)),
        format!("{} {} {}", 5u8.saturating_sub_signed(10), 5u8.saturating_sub_signed(-3), u8::MAX.saturating_sub_signed(-1)),
        format!("{} {}", 7u8.saturating_div(2), 7u8.saturating_div(1)),
        format!("{} {} {}", 2u8.saturating_pow(8), 3u8.saturating_pow(6), u16::MAX.saturating_mul(2)),
        format!("{} {}", 0usize.saturating_sub(1), 9u32.saturating_add(u32::MAX)),
    ]
}

fn t_saturating_signed() -> Vec<String> {
    vec![
        format!("{} {} {}", i8::MAX.saturating_add(1), i8::MIN.saturating_sub(1), i8::MIN.saturating_neg()),
        format!("{} {} {}", i8::MIN.saturating_abs(), (-5i8).saturating_abs(), 5i8.saturating_abs()),
        format!("{} {} {}", i8::MAX.saturating_add_unsigned(1), i8::MIN.saturating_sub_unsigned(1), 10i8.saturating_sub_unsigned(3)),
        format!("{} {} {}", i8::MIN.saturating_div(-1), i8::MAX.saturating_div(-1), (-7i16).saturating_div(2)),
        format!("{} {} {}", 2i8.saturating_pow(8), (-2i8).saturating_pow(8), (-3i8).saturating_mul(50)),
        format!("{} {}", i16::MIN.saturating_neg(), i32::MAX.saturating_add(5)),
    ]
}

fn t_overflowing_arith() -> Vec<String> {
    vec![
        format!("{:?} {:?}", 250u8.overflowing_add(10), 5u8.overflowing_add(10)),
        format!("{:?} {:?}", 5u8.overflowing_sub(10), i8::MIN.overflowing_neg()),
        format!("{:?} {:?}", 20u8.overflowing_mul(20), 20u8.overflowing_mul(3)),
        format!("{:?} {:?}", i8::MAX.overflowing_add_unsigned(1), (-8i8).overflowing_sub_unsigned(200)),
        format!("{:?} {:?}", 5u8.overflowing_add_signed(-10), 5u8.overflowing_sub_signed(10)),
        format!("{:?} {:?}", 0u8.overflowing_neg(), 1u8.overflowing_neg()),
        format!("{:?} {:?}", i8::MIN.overflowing_abs(), (-4i8).overflowing_abs()),
        format!("{:?} {:?}", 2u8.overflowing_pow(8), 2i8.overflowing_pow(7)),
    ]
}

fn t_overflowing_div_shift() -> Vec<String> {
    vec![
        format!("{:?} {:?}", 10i32.overflowing_div(3), i8::MIN.overflowing_div(-1)),
        format!("{:?} {:?}", 10i32.overflowing_rem(3), i8::MIN.overflowing_rem(-1)),
        format!("{:?} {:?}", i8::MIN.overflowing_div_euclid(-1), (-7i32).overflowing_div_euclid(3)),
        format!("{:?} {:?}", (-7i32).overflowing_rem_euclid(3), 8u8.overflowing_div_euclid(3)),
        format!("{:?} {:?}", 1u8.overflowing_shl(3), 1u8.overflowing_shl(8)),
        format!("{:?} {:?}", 0x80u8.overflowing_shr(2), 0x80u8.overflowing_shr(8)),
        format!("{:?} {:?}", (-16i8).overflowing_shr(2), 1i32.overflowing_shl(32)),
    ]
}

fn t_carrying_add_borrow() -> Vec<String> {
    vec![
        format!("{:?}", 255u8.carrying_add(1, false)),
        format!("{:?}", 255u8.carrying_add(0, true)),
        format!("{:?}", 200u8.carrying_add(50, true)),
        format!("{:?}", 0u8.borrowing_sub(1, false)),
        format!("{:?}", 10u8.borrowing_sub(3, true)),
        format!("{:?}", u16::MAX.carrying_add(u16::MAX, true)),
        format!("{:?}", 0u32.borrowing_sub(0, true)),
        format!("{:?}", 1u64.carrying_add(2, false)),
    ]
}

fn t_carrying_mul() -> Vec<String> {
    vec![
        format!("{:?}", 200u8.carrying_mul(3, 0)),
        format!("{:?}", 200u8.carrying_mul(3, 5)),
        format!("{:?}", 200u8.carrying_mul_add(3, 0, 10)),
        format!("{:?}", u8::MAX.carrying_mul(u8::MAX, u8::MAX)),
        format!("{:?}", 0u16.carrying_mul(9, 4)),
        format!("{:?}", 1000u16.carrying_mul_add(1000, 7, 9)),
        format!("{:?}", u32::MAX.carrying_mul_add(u32::MAX, u32::MAX, u32::MAX)),
    ]
}

fn t_unbounded_shift() -> Vec<String> {
    vec![
        format!("{} {} {}", 1u8.unbounded_shl(3), 1u8.unbounded_shl(8), 0xffu8.unbounded_shl(4)),
        format!("{} {} {}", 0x80u8.unbounded_shr(3), 0x80u8.unbounded_shr(8), 1u16.unbounded_shl(16)),
        format!("{} {} {}", (-13i8).unbounded_shl(8), (-13i8).unbounded_shr(8), (-13i8).unbounded_shr(1)),
        format!("{} {}", 42i16.unbounded_shr(20), 1i32.unbounded_shl(40)),
        format!("{} {}", 7usize.unbounded_shl(1), 7usize.unbounded_shr(100)),
    ]
}

fn t_funnel_shift() -> Vec<String> {
    let a = 0b1111_0000u8;
    let b = 0b0000_1111u8;
    vec![
        format!("{:08b}", a.funnel_shl(b, 4)),
        format!("{:08b}", a.funnel_shr(b, 4)),
        format!("{:08b} {:08b}", a.funnel_shl(0, 2), 0u8.funnel_shr(a, 2)),
        format!("{:08b}", a.funnel_shl(b, 0)),
        format!("{:08b} {:08b}", a.funnel_shl(a, 3), a.rotate_left(3)),
        format!("{:08b} {:08b}", b.funnel_shr(b, 2), b.rotate_right(2)),
        format!("{:#06x} {:#06x}", 0x1234u16.funnel_shl(0xabcd, 8), 0x1234u16.funnel_shr(0xabcd, 8)),
        format!("{:#010x}", 0x8000_0001u32.funnel_shl(0x7fff_fffe, 1)),
    ]
}

fn t_sign_cast() -> Vec<String> {
    vec![
        format!("{} {} {}", (-1i8).cast_unsigned(), i8::MIN.cast_unsigned(), 127i8.cast_unsigned()),
        format!("{} {} {}", 255u8.cast_signed(), 128u8.cast_signed(), 0u8.cast_signed()),
        format!("{} {}", (-1i16).cast_unsigned(), 0x8000u16.cast_signed()),
        format!("{} {}", i32::MIN.cast_unsigned(), u32::MAX.cast_signed()),
        format!("{} {}", (-1i64).cast_unsigned(), u128::MAX.cast_signed()),
        format!("{}", usize::MAX.cast_signed() == -1),
    ]
}

fn t_isqrt() -> Vec<String> {
    vec![
        format!("{} {} {} {}", 0u8.isqrt(), 1u8.isqrt(), 10u8.isqrt(), 255u8.isqrt()),
        format!("{} {} {}", 0i32.isqrt(), 10i32.isqrt(), 99i32.isqrt()),
        format!("{} {}", u32::MAX.isqrt(), u64::MAX.isqrt()),
        format!("{} {}", 15u16.isqrt(), 16u16.isqrt()),
        format!("{:?}", [0i8, 1, 8, 9, 24].map(i8::checked_isqrt)),
        format!("{} {}", 1u128.isqrt(), (u128::from(u64::MAX)).isqrt()),
    ]
}

fn t_ilog() -> Vec<String> {
    vec![
        format!("{} {} {}", 8u32.ilog2(), 10u32.ilog2(), 1u32.ilog2()),
        format!("{} {} {}", 1000u32.ilog10(), 999u32.ilog10(), 1u32.ilog10()),
        format!("{} {} {}", 27u32.ilog(3), 28u32.ilog(3), 5i32.ilog(5)),
        format!("{:?} {:?} {:?}", 0u32.checked_ilog2(), 0u32.checked_ilog10(), 0i32.checked_ilog(2)),
        format!("{:?} {:?}", 8u32.checked_ilog(1), 8u32.checked_ilog(2)),
        format!("{:?} {:?}", (-3i8).checked_ilog2(), 16i8.checked_ilog10()),
        format!("{} {}", 2u128.pow(100).ilog2(), u64::MAX.ilog10()),
    ]
}

fn t_midpoint() -> Vec<String> {
    vec![
        format!("{} {} {}", 0u8.midpoint(4), 1u8.midpoint(4), u8::MAX.midpoint(u8::MAX)),
        format!("{} {}", u8::MAX.midpoint(0), 3u16.midpoint(10)),
        format!("{} {} {}", 0i8.midpoint(4), (-1i8).midpoint(2), (-7i8).midpoint(0)),
        format!("{} {}", 0i8.midpoint(-7), 0i8.midpoint(7)),
        format!("{} {}", i8::MIN.midpoint(i8::MAX), i32::MIN.midpoint(i32::MAX)),
        format!("{} {}", 1usize.midpoint(4), (-5isize).midpoint(6)),
    ]
}

fn t_euclid() -> Vec<String> {
    vec![
        format!("{} {} {} {}", 7i32.div_euclid(4), 7i32.div_euclid(-4), (-7i32).div_euclid(4), (-7i32).div_euclid(-4)),
        format!("{} {} {} {}", 7i32.rem_euclid(4), (-7i32).rem_euclid(4), 7i32.rem_euclid(-4), (-7i32).rem_euclid(-4)),
        format!("{} {}", 7u8.div_euclid(4), 7u8.rem_euclid(4)),
        format!("{} {}", (-1i16).div_euclid(5), (-1i16).rem_euclid(5)),
        format!("{} {}", 0i8.div_euclid(-3), 0i8.rem_euclid(-3)),
    ]
}

fn t_unsigned_round() -> Vec<String> {
    vec![
        format!("{} {} {} {}", 7u8.div_ceil(2), 8u8.div_ceil(2), 0u8.div_ceil(3), 1u8.div_ceil(1)),
        format!("{} {} {}", 16u8.next_multiple_of(8), 23u8.next_multiple_of(8), 0u8.next_multiple_of(5)),
        format!("{:?} {:?}", 23u8.checked_next_multiple_of(8), 250u8.checked_next_multiple_of(10)),
        format!("{:?} {:?}", 5u8.checked_next_multiple_of(0), 9u16.checked_next_multiple_of(4)),
        format!("{} {} {} {}", 6u8.is_multiple_of(2), 5u8.is_multiple_of(2), 0u8.is_multiple_of(0), 6u8.is_multiple_of(0)),
        format!("{} {} {:?}", 1u8.is_power_of_two(), 17u8.is_power_of_two(), 17u8.checked_next_power_of_two()),
        format!("{:?} {:?} {}", 0u8.checked_next_power_of_two(), 200u8.checked_next_power_of_two(), 16u8.next_power_of_two()),
        format!("{} {:?}", 0u32.next_power_of_two(), u32::MAX.checked_next_power_of_two()),
    ]
}

fn t_unsigned_abs() -> Vec<String> {
    vec![
        format!("{} {} {}", (-10i8).unsigned_abs(), 10i8.unsigned_abs(), 0i8.unsigned_abs()),
        format!("{} {}", i8::MIN.unsigned_abs(), i16::MIN.unsigned_abs()),
        format!("{} {}", i32::MIN.unsigned_abs(), i64::MIN.unsigned_abs()),
        format!("{}", i128::MIN.unsigned_abs()),
        format!("{}", isize::MIN.unsigned_abs() == (isize::MAX as usize) + 1),
    ]
}

fn t_pow_methods() -> Vec<String> {
    vec![
        format!("{} {} {}", 2u8.pow(3), 3i16.pow(4), 0u32.pow(0)),
        format!("{} {}", 0i8.pow(0), 10u64.pow(6)),
        format!("{} {}", 2u128.pow(10), (-2i8).pow(3)),
        format!("{} {}", 5usize.pow(3), 1isize.pow(20)),
        format!("{:?}", 2i32.checked_pow(0)),
    ]
}

fn t_from_str_radix() -> Vec<String> {
    vec![
        format!("{:?}", u32::from_str_radix("ff", 16)),
        format!("{:?}", i8::from_str_radix("-80", 16)),
        format!("{:?}", i16::from_str_radix("+7f", 16)),
        format!("{:?}", u8::from_str_radix("1011", 2)),
        format!("{:?}", i32::from_str_radix("z", 36)),
        format!("{:?}", u64::from_str_radix("0", 10)),
        format!("{:?}", i128::from_str_radix("-170141183460469231731687303715884105728", 10)),
        format!("{:?}", u128::from_str_radix("ffffffffffffffffffffffffffffffff", 16)),
        format!("{:?}", usize::from_str_radix("77", 8)),
        format!("{:?}", i8::from_str_radix("128", 10)),
    ]
}

fn t_nonzero_make() -> Vec<String> {
    let it = NonZero::new(12u32).unwrap();
    vec![
        format!("{:?} {:?}", NonZeroU8::new(0), NonZeroU8::new(7)),
        format!("{:?} {:?}", NonZeroI8::new(0), NonZeroI8::new(-3)),
        format!("{it} {} {}", it.get(), u32::from(it)),
        format!("{:?} {:?}", NonZeroU16::MIN, NonZeroU16::MAX),
        format!("{:?} {:?}", NonZeroI16::MIN, NonZeroI16::MAX),
        format!("{} {}", NonZeroU8::BITS, NonZeroI32::BITS),
        format!("{:?} {:?}", NonZeroU128::new(u128::MAX), NonZeroI128::new(i128::MIN)),
        format!("{:?}", NonZeroUsize::new(0)),
    ]
}

fn t_nonzero_unsigned_ops() -> Vec<String> {
    let one = NonZeroU8::new(1).unwrap();
    let four = NonZeroU8::new(4).unwrap();
    let max = NonZeroU8::MAX;
    vec![
        format!("{:?} {:?}", one.checked_add(3), max.checked_add(1)),
        format!("{} {:?}", max.saturating_add(1), one.checked_mul(four)),
        format!("{:?} {}", max.checked_mul(four), one.saturating_mul(four)),
        format!("{:?} {:?}", four.checked_pow(3), max.checked_pow(2)),
        format!("{} {}", four.saturating_pow(2), max.saturating_pow(2)),
        format!("{} {} {}", four.div_ceil(one), four.div_ceil(NonZeroU8::new(3).unwrap()), 100u32 / NonZeroU32::new(4).unwrap()),
        format!("{:?} {} {}", four.checked_next_power_of_two(), four.is_power_of_two(), four.isqrt()),
        format!("{} {} {}", four.ilog2(), NonZeroU32::new(1000).unwrap().ilog10(), one.midpoint(four)),
        format!("{} {:?}", (one | four).get(), one.cast_signed()),
    ]
}

fn t_nonzero_signed_ops() -> Vec<String> {
    let pos = NonZeroI8::new(5).unwrap();
    let neg = NonZeroI8::new(-5).unwrap();
    let min = NonZeroI8::MIN;
    vec![
        format!("{} {} {}", pos.is_positive(), neg.is_negative(), neg.abs()),
        format!("{:?} {:?} {:?}", neg.checked_abs(), min.checked_abs(), min.overflowing_abs()),
        format!("{} {}", min.saturating_abs(), min.wrapping_abs()),
        format!("{} {}", min.unsigned_abs(), neg.unsigned_abs()),
        format!("{:?} {:?}", pos.checked_neg(), min.checked_neg()),
        format!("{:?} {} {}", min.overflowing_neg(), min.saturating_neg(), min.wrapping_neg()),
        format!("{} {}", -pos, neg.wrapping_neg()),
        format!("{:?} {:?}", pos.cast_unsigned(), min.cast_unsigned()),
        format!("{:?} {:?}", min.checked_mul(NonZeroI8::new(-1).unwrap()), pos.saturating_pow(3)),
    ]
}

fn t_nonzero_from_2024() -> Vec<String> {
    let pair = [NonZeroU8::new(3).unwrap(), NonZeroU8::new(4).unwrap()];
    let raw: [u8; 2] = pair.into();
    let ok: Result<[NonZeroU8; 2], TryFromIntError> = [1u8, 2].try_into();
    let bad: Result<[NonZeroU8; 2], TryFromIntError> = [1u8, 0].try_into();
    let slice = [1u8, 2, 3];
    let nz_slice: Result<&[NonZeroU8], _> = (&slice[..]).try_into();
    let with_zero: Result<&[NonZeroU8], _> = (&[1u8, 0][..]).try_into();
    let n = 5u8;
    let as_nz: Result<&NonZeroU8, _> = (&n).try_into();
    let z = 0u8;
    let as_zero: Result<&NonZeroU8, _> = (&z).try_into();
    let nz = NonZeroU16::new(9).unwrap();
    let back: &u16 = (&nz).into();
    vec![
        format!("{raw:?}"),
        format!("{:?}", ok.map(|all| all.map(NonZero::get))),
        format!("{}", bad.unwrap_err()),
        format!("{:?}", nz_slice.map(|all| all.iter().map(|it| it.get()).collect::<Vec<_>>())),
        format!("{}", with_zero.unwrap_err()),
        format!("{:?}", as_nz.map(|it| it.get())),
        format!("{}", as_zero.unwrap_err()),
        format!("{back}"),
    ]
}

fn t_wrapping_struct() -> Vec<String> {
    let mut all = Wrapping(250u8);
    all += Wrapping(10);
    let mut bits = Wrapping(0b0000_1111u8);
    bits <<= 2;
    vec![
        format!("{all} {all:?} {}", all.0),
        format!("{}", Wrapping(100i8) + Wrapping(50)),
        format!("{}", Wrapping(5u8) - Wrapping(10)),
        format!("{}", Wrapping(20u8) * Wrapping(20)),
        format!("{}", Wrapping(i8::MIN) / Wrapping(-1)),
        format!("{}", -Wrapping(1i8)),
        format!("{}", !Wrapping(0u8)),
        format!("{:b} {:o} {:x} {:X}", Wrapping(10u8), Wrapping(10u8), Wrapping(255u8), Wrapping(255u8)),
        format!("{:?}", bits.reverse_bits()),
        format!("{}", [Wrapping(200u8), Wrapping(100)].into_iter().sum::<Wrapping<u8>>()),
    ]
}

fn t_saturating_struct() -> Vec<String> {
    let mut sound = Saturating(100i8);
    sound += Saturating(100);
    let mut low = Saturating(5u8);
    low -= Saturating(10);
    vec![
        format!("{sound} {sound:?} {}", sound.0),
        format!("{low}"),
        format!("{}", Saturating(i8::MAX) + Saturating(1)),
        format!("{}", Saturating(i8::MIN) - Saturating(1)),
        format!("{}", Saturating(20u8) * Saturating(20)),
        format!("{}", Saturating(i8::MIN) / Saturating(-1)),
        format!("{}", -Saturating(i8::MIN)),
        format!("{} {} {}", Saturating(i8::MIN).abs(), Saturating(-3i8).signum(), Saturating(4i8).is_positive()),
        format!("{} {}", Saturating(-3i8).is_negative(), Saturating::<u8>::MAX),
        format!("{:b} {:x} {}", Saturating(10u8), Saturating(255u8), Saturating(0b1011u8).count_ones()),
    ]
}

fn t_wide_and_size() -> Vec<String> {
    vec![
        format!("{} {}", i128::MAX.wrapping_mul(2), u128::MAX.rotate_left(1)),
        format!("{:?}", i128::MIN.checked_neg()),
        format!("{} {}", u128::MAX.ilog2(), i128::MAX.isqrt()),
        format!("{:?}", u128::MAX.to_le_bytes()),
        format!("{} {}", 9usize.isqrt(), 8usize.ilog2()),
        format!("{:?} {:?}", 3usize.checked_add_signed(-5), 3usize.checked_sub_signed(-2)),
        format!("{} {}", 0usize.wrapping_sub(1) == usize::MAX, (-1isize).cast_unsigned() == usize::MAX),
        format!("{} {}", 1isize.unbounded_shr(200), 7usize.midpoint(10)),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_signed_limits(),
        t_unsigned_limits(),
        t_count_bits(),
        t_ones_index(),
        t_rotate_bits(),
        t_endian_words(),
        t_endian_bytes(),
        t_checked_add_sub(),
        t_checked_mul_div(),
        t_checked_euclid_shift(),
        t_checked_signed_edges(),
        t_checked_mixed(),
        t_strict_arith(),
        t_wrapping_arith(),
        t_wrapping_div_shift(),
        t_wrapping_mixed(),
        t_saturating_unsigned(),
        t_saturating_signed(),
        t_overflowing_arith(),
        t_overflowing_div_shift(),
        t_carrying_add_borrow(),
        t_carrying_mul(),
        t_unbounded_shift(),
        t_funnel_shift(),
        t_sign_cast(),
        t_isqrt(),
        t_ilog(),
        t_midpoint(),
        t_euclid(),
        t_unsigned_round(),
        t_unsigned_abs(),
        t_pow_methods(),
        t_from_str_radix(),
        t_nonzero_make(),
        t_nonzero_unsigned_ops(),
        t_nonzero_signed_ops(),
        t_nonzero_from_2024(),
        t_wrapping_struct(),
        t_saturating_struct(),
        t_wide_and_size(),
    ]
    .concat()
}
