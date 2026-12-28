struct Rng(u64);
impl Rng { fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } fn unit(&mut self) -> f64 { (self.next() >> 11) as f64 / (1u64 << 53) as f64 } }
fn hash(text: &str) -> u32 { let mut h: u32 = 2166136261; for b in text.bytes() { h ^= b as u32; h = h.wrapping_mul(16777619); } h }
fn djb(text: &str) -> u64 { text.bytes().fold(5381, |h: u64, b| h.wrapping_shl(5).wrapping_add(h) ^ u64::from(b)) }
fn gcd(a: u32, b: u32) -> u32 { if b == 0 { a } else { gcd(b, a % b) } }
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

pub fn lines() -> Vec<String> {
    let mut rng = Rng(42); let x: u8 = 250; let y: i32 = -17; let z = 200u8; let list: Vec<u8> = vec![255, 1];
    vec![
        format!("{} {} {}", rng.next(), rng.next(), rng.unit()),
        format!("{} {}", hash("hello"), djb("hello")),
        format!("{} {} {:?} {:?}", x.wrapping_add(10), x.saturating_add(10), x.checked_add(10), x.overflowing_add(10)),
        format!("{} {} {}", list[0].wrapping_add(list[1]), 300i32 as u8, -1i32 as u32),
        format!("{} {} {} {}", 3.99 as i32, -1.5 as u8, 1e10 as i32, f32::NAN as i32),
        format!("{} {} {}", z as i8, 65537i32 as u16, u64::MAX as f32),
        format!("{} {} {} {}", y / 5, y % 5, y.rem_euclid(5), y.div_euclid(5)),
        format!("{} {} {} {}", y.abs(), y.signum(), y.pow(2), 10_i32.isqrt()),
        format!("{} {} {}", 40u32.leading_zeros(), 40u32.trailing_zeros(), 0b1011u8.count_ones()),
        format!("{} {} {}", 1u8.rotate_right(1), 0x1234u16.swap_bytes(), 6u8.reverse_bits()),
        format!("{} {} {}", u8::MAX, i16::MIN, u64::MAX),
        format!("{} {} {}", gcd(48, 18), 17u32.is_power_of_two(), 17u32.next_power_of_two()),
        format!("{} {} {}", 5u32.abs_diff(9), 7u32.div_ceil(2), 13u32.next_multiple_of(5)),
        format!("{:?} {:?} {:?}", 5u32.checked_sub(6), 10i32.checked_div(0), 2i32.checked_pow(40)),
        format!("{} {}", 0.1f32 + 0.2f32, 0.1f64 + 0.2f64),
        format!("{} {} {}", lerp(0.1, 0.9, 0.3), 1.0f32 / 3.0, 1.0 / 3.0),
        format!("{} {}", 0.1f32 as f64, (0.1f64 + 0.7) as f32),
        format!("{:.4} {:.4} {:.4} {:.4}", 1f64.sin(), 1f64.cos(), 1f64.tan(), 1f64.atan2(2.)),
        format!("{:.4} {:.4} {:.4} {:.4}", 2f64.sqrt(), 2f64.powi(10), 2f64.powf(0.5), 2f64.exp()),
        format!("{:.4} {:.4} {:.4} {:.4}", 2f64.ln(), 8f64.log2(), 1000f64.log10(), 8f64.log(2.)),
        format!("{:.4} {:.4} {:.4} {:.4}", 3f64.hypot(4.), 27f64.cbrt(), 180f64.to_radians(), std::f64::consts::PI.to_degrees()),
        format!("{} {} {} {}", 2.5f64.round(), -2.5f64.round(), 2.7f64.trunc(), 2.5f64.round_ties_even()),
        format!("{} {} {}", 2f64.mul_add(3., 1.), (-3f64).copysign(1.), 1.5f64.fract()),
        format!("{} {} {}", f64::NAN.max(1.), 0.0f64 == -0.0, f64::NAN == f64::NAN),
        format!("{:?} {:?}", u8::try_from(300i32).is_err(), i8::try_from(5u64)),
        format!("{} {}", u32::from_str_radix("ff", 16).unwrap(), i64::from(3i32) + 1),
        format!("{:?} {}", 258u16.to_be_bytes(), u32::from_le_bytes([1, 1, 0, 0])),
        format!("{} {}", 1.5f32.to_bits(), f32::from_bits(0x40490fdb)),
        format!("{} {}", usize::MAX, 1_000_000_007u64 * 1_000_000),
        format!("{} {:?} {}", true as i32 + 1, 9.0f64.clamp(0., 1.), 5.clamp(1, 3)),
        format!("{} {}", i32::MAX.wrapping_add(1), i8::MIN.wrapping_neg()),
        format!("{:?} {:?}", z.checked_mul(2), 5i32.overflowing_sub(6)),
        format!("{} {} {}", 1e3, 1_f32, 0xFFu8 as char),
        format!("{}", (1..=20u64).product::<u64>()),
        format!("{} {}", 1u32 << 31, -8 >> 1),
        format!("{:?}", 1.0f64.sin_cos().0 > 0.8),
        format!("{:?} {}", 10u32.checked_ilog2(), 1000u32.ilog10()),
        format!("{} {}", f32::EPSILON, f32::MAX),
    ]
}
