use std::any::{Any, TypeId};
use std::cell::Cell;
use std::cmp::{self, Eq, Ord, Ordering, PartialEq, PartialOrd, Reverse};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::default::Default;
use std::fmt::{self, Debug};
use std::hint::{black_box, cold_path, select_unpredictable, spin_loop};
use std::marker::PhantomData;
use std::ops::{
    Add, AddAssign, BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Bound,
    ControlFlow, Deref, DerefMut, Div, DivAssign, Index, IndexMut, Mul, MulAssign, Neg, Not,
    Range, RangeBounds, RangeFrom, RangeFull, RangeInclusive, RangeTo, RangeToInclusive, Rem,
    RemAssign, Shl, ShlAssign, Shr, ShrAssign, Sub, SubAssign,
};
use std::rc::Rc;

struct Num(i32);

impl Copy for Num {}
impl Clone for Num {
    fn clone(&self) -> Self {
        *self
    }
}
impl Debug for Num {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Num({})", self.0)
    }
}
impl PartialEq for Num {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl Eq for Num {}
impl Add for Num {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Num(self.0 + other.0)
    }
}
impl Add<i32> for Num {
    type Output = Self;
    fn add(self, other: i32) -> Self {
        Num(self.0 + other)
    }
}
impl Add for &Num {
    type Output = Num;
    fn add(self, other: Self) -> Num {
        Num(self.0 + other.0)
    }
}
impl Sub for Num {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Num(self.0 - other.0)
    }
}
impl Mul for Num {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        Num(self.0 * other.0)
    }
}
impl Mul<i32> for Num {
    type Output = Self;
    fn mul(self, k: i32) -> Self {
        Num(self.0 * k)
    }
}
impl Div for Num {
    type Output = Self;
    fn div(self, other: Self) -> Self {
        Num(self.0 / other.0)
    }
}
impl Rem for Num {
    type Output = Self;
    fn rem(self, other: Self) -> Self {
        Num(self.0 % other.0)
    }
}
impl Neg for Num {
    type Output = Self;
    fn neg(self) -> Self {
        Num(-self.0)
    }
}
impl AddAssign for Num {
    fn add_assign(&mut self, other: Self) {
        self.0 += other.0;
    }
}
impl SubAssign for Num {
    fn sub_assign(&mut self, other: Self) {
        self.0 -= other.0;
    }
}
impl MulAssign for Num {
    fn mul_assign(&mut self, other: Self) {
        self.0 *= other.0;
    }
}
impl DivAssign for Num {
    fn div_assign(&mut self, other: Self) {
        self.0 /= other.0;
    }
}
impl RemAssign for Num {
    fn rem_assign(&mut self, other: Self) {
        self.0 %= other.0;
    }
}

struct Flags(u8);

impl Copy for Flags {}
impl Clone for Flags {
    fn clone(&self) -> Self {
        *self
    }
}
impl Debug for Flags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Flags({})", self.0)
    }
}
impl PartialEq for Flags {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl BitAnd for Flags {
    type Output = Self;
    fn bitand(self, other: Self) -> Self {
        Flags(self.0 & other.0)
    }
}
impl BitOr for Flags {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Flags(self.0 | other.0)
    }
}
impl BitXor for Flags {
    type Output = Self;
    fn bitxor(self, other: Self) -> Self {
        Flags(self.0 ^ other.0)
    }
}
impl Not for Flags {
    type Output = Self;
    fn not(self) -> Self {
        Flags(!self.0)
    }
}
impl Shl<u32> for Flags {
    type Output = Self;
    fn shl(self, n: u32) -> Self {
        Flags(self.0 << n)
    }
}
impl Shr<u32> for Flags {
    type Output = Self;
    fn shr(self, n: u32) -> Self {
        Flags(self.0 >> n)
    }
}
impl BitAndAssign for Flags {
    fn bitand_assign(&mut self, other: Self) {
        self.0 &= other.0;
    }
}
impl BitOrAssign for Flags {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}
impl BitXorAssign for Flags {
    fn bitxor_assign(&mut self, other: Self) {
        self.0 ^= other.0;
    }
}
impl ShlAssign<u32> for Flags {
    fn shl_assign(&mut self, n: u32) {
        self.0 <<= n;
    }
}
impl ShrAssign<u32> for Flags {
    fn shr_assign(&mut self, n: u32) {
        self.0 >>= n;
    }
}

enum Slot {
    First,
    Last,
}

impl Copy for Slot {}
impl Clone for Slot {
    fn clone(&self) -> Self {
        *self
    }
}

struct Shelf {
    slots: Vec<i32>,
}

impl Index<usize> for Shelf {
    type Output = i32;
    fn index(&self, i: usize) -> &i32 {
        &self.slots[i]
    }
}
impl IndexMut<usize> for Shelf {
    fn index_mut(&mut self, i: usize) -> &mut i32 {
        &mut self.slots[i]
    }
}
impl Index<Slot> for Shelf {
    type Output = i32;
    fn index(&self, slot: Slot) -> &i32 {
        match slot {
            Slot::First => &self.slots[0],
            Slot::Last => self.slots.last().unwrap(),
        }
    }
}
impl IndexMut<Slot> for Shelf {
    fn index_mut(&mut self, slot: Slot) -> &mut i32 {
        match slot {
            Slot::First => &mut self.slots[0],
            Slot::Last => self.slots.last_mut().unwrap(),
        }
    }
}
impl Index<Range<usize>> for Shelf {
    type Output = [i32];
    fn index(&self, range: Range<usize>) -> &[i32] {
        &self.slots[range]
    }
}
impl IndexMut<Range<usize>> for Shelf {
    fn index_mut(&mut self, range: Range<usize>) -> &mut [i32] {
        &mut self.slots[range]
    }
}
impl Index<RangeInclusive<usize>> for Shelf {
    type Output = [i32];
    fn index(&self, range: RangeInclusive<usize>) -> &[i32] {
        &self.slots[range]
    }
}
impl Index<RangeFrom<usize>> for Shelf {
    type Output = [i32];
    fn index(&self, range: RangeFrom<usize>) -> &[i32] {
        &self.slots[range]
    }
}
impl Index<RangeTo<usize>> for Shelf {
    type Output = [i32];
    fn index(&self, range: RangeTo<usize>) -> &[i32] {
        &self.slots[range]
    }
}
impl Index<RangeToInclusive<usize>> for Shelf {
    type Output = [i32];
    fn index(&self, range: RangeToInclusive<usize>) -> &[i32] {
        &self.slots[range]
    }
}
impl Index<RangeFull> for Shelf {
    type Output = [i32];
    fn index(&self, _: RangeFull) -> &[i32] {
        &self.slots[..]
    }
}

struct Wrap {
    inner: String,
    hits: Cell<u32>,
}

impl Deref for Wrap {
    type Target = String;
    fn deref(&self) -> &String {
        self.hits.set(self.hits.get() + 1);
        &self.inner
    }
}
impl DerefMut for Wrap {
    fn deref_mut(&mut self) -> &mut String {
        self.hits.set(self.hits.get() + 1);
        &mut self.inner
    }
}

struct Guard {
    dropped: Rc<Cell<bool>>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.dropped.set(true);
    }
}

struct Ver {
    major: u32,
    minor: u32,
}

impl Copy for Ver {}
impl Clone for Ver {
    fn clone(&self) -> Self {
        *self
    }
}
impl Debug for Ver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}
impl PartialEq for Ver {
    fn eq(&self, other: &Self) -> bool {
        self.major == other.major && self.minor == other.minor
    }
}
impl Eq for Ver {}
impl PartialOrd for Ver {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Ver {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
    }
}

struct Maybe(Option<i32>);

impl Debug for Maybe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Maybe({:?})", self.0)
    }
}
impl PartialEq for Maybe {
    fn eq(&self, other: &Self) -> bool {
        matches!((self.0, other.0), (Some(a), Some(b)) if a == b)
    }
}
impl PartialOrd for Maybe {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        match (self.0, other.0) {
            (Some(a), Some(b)) => a.partial_cmp(&b),
            _ => None,
        }
    }
}

struct Point {
    x: i32,
    y: i32,
}

impl Debug for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}
impl Default for Point {
    fn default() -> Self {
        Point { x: 0, y: 0 }
    }
}

enum Kind {
    Idle,
    Busy,
}

impl Debug for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Kind::Idle => write!(f, "Idle"),
            Kind::Busy => write!(f, "Busy"),
        }
    }
}
impl Default for Kind {
    fn default() -> Self {
        Kind::Idle
    }
}

struct Holder<T> {
    value: i32,
    mark: PhantomData<T>,
}

impl<T> Holder<T> {
    fn new(value: i32) -> Self {
        Holder {
            value,
            mark: PhantomData,
        }
    }
}

fn take_short(_: PhantomData<&'static str>) -> &'static str {
    "short"
}

fn same_eq<T: Eq>(a: &T, b: &T) -> bool {
    a == b
}

fn apply_fn<F: Fn(i32) -> i32>(f: F, x: i32) -> i32 {
    f(x)
}

fn apply_fn_mut<F: FnMut() -> i32>(mut f: F) -> (i32, i32) {
    (f(), f())
}

fn apply_fn_once<F: FnOnce() -> String>(f: F) -> String {
    f()
}

fn walk_until(limit: i32) -> ControlFlow<i32, i32> {
    let mut sum = 0;
    for n in 1..=10 {
        if n > limit {
            ControlFlow::Break(n)?;
        }
        sum += n;
    }
    ControlFlow::Continue(sum)
}

fn len_of(text: &str) -> usize {
    text.len()
}

fn t_add() -> Vec<String> {
    let a = Num(4);
    let b = Num(-7);
    let zero = Num(0);
    vec![
        format!("{:?}", a + b),
        format!("{:?}", a.add(b)),
        format!("{:?}", a + 3),
        format!("{:?}", &a + &b),
        format!("{:?}", zero + a),
        format!("{:?}", Num(-1) + Num(1)),
    ]
}

fn t_sub() -> Vec<String> {
    let a = Num(4);
    let b = Num(-7);
    vec![
        format!("{:?}", a - b),
        format!("{:?}", b - a),
        format!("{:?}", a.sub(Num(4))),
        format!("{:?}", Num(0) - a),
        format!("{:?}", Num(-3) - Num(-8)),
    ]
}

fn t_mul() -> Vec<String> {
    let a = Num(4);
    let b = Num(-7);
    vec![
        format!("{:?}", a * b),
        format!("{:?}", a.mul(b)),
        format!("{:?}", a * 0),
        format!("{:?}", a * 1),
        format!("{:?}", Num(-3) * Num(-2)),
        format!("{:?}", b * 2),
    ]
}

fn t_div() -> Vec<String> {
    vec![
        format!("{:?}", Num(20) / Num(6)),
        format!("{:?}", Num(-20).div(Num(6))),
        format!("{:?}", Num(-20) / Num(-6)),
        format!("{:?}", Num(7) / Num(1)),
        format!("{:?}", Num(0) / Num(5)),
        format!("{:?}", Num(-7) / Num(2)),
    ]
}

fn t_rem() -> Vec<String> {
    vec![
        format!("{:?}", Num(20) % Num(6)),
        format!("{:?}", Num(-20).rem(Num(6))),
        format!("{:?}", Num(-20) % Num(-6)),
        format!("{:?}", Num(7) % Num(1)),
        format!("{:?}", Num(0) % Num(5)),
        format!("{:?}", Num(-7) % Num(2)),
    ]
}

fn t_neg() -> Vec<String> {
    vec![
        format!("{:?}", -Num(9)),
        format!("{:?}", Num(-4).neg()),
        format!("{:?}", -Num(0)),
        format!("{:?}", -(-Num(3))),
        format!("{}", (-Num(5)).0),
    ]
}

fn t_arith_assign() -> Vec<String> {
    let mut n = Num(10);
    n += Num(5);
    let after_add = n;
    n -= Num(3);
    let after_sub = n;
    n *= Num(4);
    let after_mul = n;
    n /= Num(6);
    let after_div = n;
    n %= Num(5);
    vec![
        format!("{:?}", after_add),
        format!("{:?}", after_sub),
        format!("{:?}", after_mul),
        format!("{:?}", after_div),
        format!("{:?}", n),
        format!("{:?}", {
            let mut z = Num(-9);
            z += Num(2);
            z
        }),
    ]
}

fn t_bitand() -> Vec<String> {
    let a = Flags(0b1101);
    let b = Flags(0b1011);
    vec![
        format!("{:?}", a & b),
        format!("{:?}", a.bitand(b)),
        format!("{:?}", a & Flags(0)),
        format!("{:?}", a & Flags(0b1111)),
        format!("{:?}", Flags(0) & b),
    ]
}

fn t_bitor_bitxor() -> Vec<String> {
    let a = Flags(0b1100);
    let b = Flags(0b1010);
    vec![
        format!("{:?}", a | b),
        format!("{:?}", a.bitor(Flags(0))),
        format!("{:?}", a ^ b),
        format!("{:?}", a.bitxor(a)),
        format!("{:?}", Flags(0) | Flags(0)),
        format!("{:?}", Flags(0b1111) ^ Flags(0b0101)),
    ]
}

fn t_shl_shr() -> Vec<String> {
    let a = Flags(0b0011);
    vec![
        format!("{:?}", a << 2),
        format!("{:?}", a.shl(0)),
        format!("{:?}", a << 4),
        format!("{:?}", Flags(0b1100) >> 2),
        format!("{:?}", Flags(0b1100).shr(1)),
        format!("{:?}", Flags(1) << 7),
    ]
}

fn t_not() -> Vec<String> {
    vec![
        format!("{:?}", !Flags(0)),
        format!("{:?}", !Flags(0b1010)),
        format!("{:?}", Flags(0b1111).not()),
        format!("{:?}", !!Flags(7)),
        format!("{}", (!Flags(0)).0),
    ]
}

fn t_bit_assign() -> Vec<String> {
    let mut f = Flags(0b1111);
    f &= Flags(0b1010);
    let after_and = f;
    f |= Flags(0b0100);
    let after_or = f;
    f ^= Flags(0b0011);
    let after_xor = f;
    f <<= 1;
    let after_shl = f;
    f >>= 2;
    vec![
        format!("{:?}", after_and),
        format!("{:?}", after_or),
        format!("{:?}", after_xor),
        format!("{:?}", after_shl),
        format!("{:?}", f),
    ]
}

fn t_index() -> Vec<String> {
    let shelf = Shelf {
        slots: vec![4, 8, 15, 16],
    };
    let one = Shelf { slots: vec![9] };
    vec![
        format!("{}", shelf[0]),
        format!("{}", shelf[3]),
        format!("{}", shelf[Slot::First]),
        format!("{}", shelf[Slot::Last]),
        format!("{}", one[Slot::First] + one[Slot::Last]),
        format!("{}", *shelf.index(2)),
    ]
}

fn t_index_mut() -> Vec<String> {
    let mut shelf = Shelf {
        slots: vec![1, 2, 3, 4],
    };
    shelf[1] = 20;
    *shelf.index_mut(2) += 5;
    shelf[Slot::First] *= 3;
    shelf[Slot::Last] -= 1;
    let mut one = Shelf { slots: vec![7] };
    one[0] = 11;
    vec![
        format!("{:?}", shelf.slots),
        format!("{}", shelf[1]),
        format!("{}", shelf[Slot::First]),
        format!("{}", shelf[Slot::Last]),
        format!("{:?}", one.slots),
    ]
}

fn t_index_range() -> Vec<String> {
    let mut shelf = Shelf {
        slots: vec![10, 20, 30, 40, 50],
    };
    let mid = shelf[1..4].to_vec();
    let incl = shelf[1..=2].to_vec();
    let from = shelf[3..].to_vec();
    let to = shelf[..2].to_vec();
    let to_incl = shelf[..=1].to_vec();
    let full = shelf[..].to_vec();
    shelf[1..3].copy_from_slice(&[7, 8]);
    let empty = shelf[2..2].to_vec();
    vec![
        format!("{:?}", mid),
        format!("{:?}", incl),
        format!("{:?} {:?}", from, to),
        format!("{:?} {:?}", to_incl, full),
        format!("{:?}", shelf.slots),
        format!("{:?}", empty),
    ]
}

fn t_deref() -> Vec<String> {
    let wrap = Wrap {
        inner: String::from("Ñandú"),
        hits: Cell::new(0),
    };
    let empty = Wrap {
        inner: String::new(),
        hits: Cell::new(0),
    };
    let star = (*wrap).clone();
    vec![
        format!("{}", wrap.len()),
        format!("{}", wrap.chars().next().unwrap()),
        format!("{}", len_of(&wrap)),
        format!("{}", star),
        format!("{}", empty.is_empty()),
        format!("{}", wrap.hits.get() >= 1),
    ]
}

fn t_deref_mut() -> Vec<String> {
    let mut wrap = Wrap {
        inner: String::from("ab"),
        hits: Cell::new(0),
    };
    wrap.push('c');
    wrap.push_str("d");
    *wrap.deref_mut() += "!";
    let mut empty = Wrap {
        inner: String::new(),
        hits: Cell::new(0),
    };
    empty.push('z');
    vec![
        format!("{}", wrap.inner),
        format!("{}", wrap.len()),
        format!("{}", empty.inner),
        format!("{}", wrap.hits.get() >= 1),
        format!("{}", wrap.starts_with("abc")),
    ]
}

fn t_range() -> Vec<String> {
    let r = 3..7;
    let empty = 5..5;
    let backwards = 8..2;
    let floats = 0.0..1.0;
    vec![
        format!("{:?} {} {}", r, r.start, r.end),
        format!(
            "{} {} {} {}",
            r.contains(&3),
            r.contains(&6),
            r.contains(&7),
            r.contains(&2)
        ),
        format!("{} {} {}", empty.is_empty(), backwards.is_empty(), r.is_empty()),
        format!("{:?}", (3..7).collect::<Vec<_>>()),
        format!(
            "{} {} {}",
            floats.contains(&0.5),
            floats.contains(&f64::NAN),
            (f64::NAN..1.0).is_empty()
        ),
        format!("{:?}", Range::<i32>::default()),
        format!("{} {}", ('a'..'d').contains(&'c'), ('a'..'a').is_empty()),
    ]
}

fn t_range_from() -> Vec<String> {
    let r = RangeFrom { start: 4 };
    let from_neg = -2..;
    vec![
        format!("{:?}", r),
        format!("{}", r.start),
        format!("{} {} {}", r.contains(&4), r.contains(&3), r.contains(&100)),
        format!("{:?}", (4..).take(3).collect::<Vec<_>>()),
        format!("{} {}", from_neg.contains(&-2), from_neg.contains(&-3)),
        format!("{} {}", (0.0..).contains(&0.0), (f32::NAN..).contains(&1.0)),
    ]
}

fn t_range_to() -> Vec<String> {
    let r = RangeTo { end: 5 };
    vec![
        format!("{:?}", r),
        format!("{}", r.end),
        format!("{} {} {}", r.contains(&4), r.contains(&5), r.contains(&-1)),
        format!("{} {}", (..0).contains(&-1), (..0).contains(&0)),
        format!("{} {}", (..1.0).contains(&0.9), (..1.0).contains(&f64::NAN)),
        format!("{:?}", &['a', 'b', 'c', 'd'][..2]),
    ]
}

fn t_range_inclusive() -> Vec<String> {
    let r = RangeInclusive::new(2, 5);
    let empty = RangeInclusive::new(4, 3);
    let one = 7..=7;
    let mut walk = 1..=3;
    let collected: Vec<_> = walk.by_ref().collect();
    vec![
        format!("{:?} {} {}", r, r.start(), r.end()),
        format!("{:?}", r.into_inner()),
        format!(
            "{} {} {} {}",
            (2..=5).contains(&2),
            (2..=5).contains(&5),
            (2..=5).contains(&6),
            (2..=5).contains(&1)
        ),
        format!("{} {} {}", empty.is_empty(), one.is_empty(), (2..=5).is_empty()),
        format!("{:?}", collected),
        format!("{}", walk.is_empty()),
        format!("{} {}", (0.0..=1.0).contains(&1.0), (1.0..=f64::NAN).is_empty()),
    ]
}

fn t_range_to_inclusive() -> Vec<String> {
    let r = RangeToInclusive { end: 3 };
    vec![
        format!("{:?}", r),
        format!("{}", r.end),
        format!("{} {} {}", r.contains(&3), r.contains(&4), r.contains(&-8)),
        format!("{} {}", (..=0).contains(&0), (..=0).contains(&1)),
        format!("{:?}", &[9, 8, 7, 6][..=2]),
        format!("{}", (..=1.0).contains(&1.0)),
    ]
}

fn t_range_full() -> Vec<String> {
    let full = RangeFull;
    let dots = ..;
    let arr = [10, 20, 30];
    vec![
        format!("{:?}", full),
        format!("{:?}", dots),
        format!("{}", full == dots),
        format!("{:?}", &arr[..]),
        format!("{:?}", RangeFull::default()),
        format!("{:?}", &arr[2..2]),
    ]
}

fn t_bound() -> Vec<String> {
    let included = Bound::Included(String::from("hola"));
    let excluded = Bound::Excluded(4);
    let unbounded: Bound<i32> = Bound::Unbounded;
    vec![
        format!("{:?}", included.as_ref()),
        format!("{:?}", included.as_ref().cloned()),
        format!("{:?}", excluded.map(|n| n * 2)),
        format!("{:?}", unbounded.map(|n: i32| n + 1)),
        format!("{:?}", Bound::Included("Ñ").map(|s| s.len())),
        format!(
            "{} {}",
            Bound::Included(1) == Bound::Included(1),
            Bound::<u8>::Unbounded == Bound::Unbounded
        ),
        format!("{:?}", Bound::Excluded(0).as_ref().cloned()),
    ]
}

fn t_range_bounds() -> Vec<String> {
    fn show<R: RangeBounds<i32>>(range: R) -> String {
        format!("{:?} {:?}", range.start_bound(), range.end_bound())
    }
    let pair = (Bound::Excluded(2), Bound::Included(6));
    let refs = (Bound::Included(&1), Bound::Unbounded);
    vec![
        format!("{}", show(3..8)),
        format!("{}", show(3..=8)),
        format!("{}", show(3..)),
        format!("{}", show(..8)),
        format!("{}", show(..=8)),
        format!("{}", show(..)),
        format!("{} {}", show(pair), RangeBounds::contains(&pair, &2)),
        format!(
            "{} {} {}",
            RangeBounds::contains(&pair, &3),
            RangeBounds::contains(&pair, &6),
            RangeBounds::contains(&refs, &1)
        ),
        format!("{} {}", show(refs), RangeBounds::contains(&(Bound::Unbounded, Bound::Excluded(0)), &-1)),
    ]
}

fn t_control_flow() -> Vec<String> {
    let go: ControlFlow<&str, i32> = ControlFlow::Continue(4);
    let stop: ControlFlow<&str, i32> = ControlFlow::Break("alto");
    let found = (2..20).try_for_each(|n| {
        if 91 % n == 0 {
            ControlFlow::Break(n)
        } else {
            ControlFlow::Continue(())
        }
    });
    vec![
        format!("{:?} {:?}", go, stop),
        format!("{} {} {} {}", go.is_break(), go.is_continue(), stop.is_break(), stop.is_continue()),
        format!("{:?}", found),
        format!("{:?}", walk_until(3)),
        format!("{:?}", walk_until(20)),
        format!("{:?}", ControlFlow::<(), ()>::Continue(())),
    ]
}

fn t_control_flow_map() -> Vec<String> {
    let go: ControlFlow<i32, i32> = ControlFlow::Continue(5);
    let stop: ControlFlow<i32, i32> = ControlFlow::Break(9);
    vec![
        format!("{:?} {:?}", go.break_value(), stop.break_value()),
        format!("{:?} {:?}", go.continue_value(), stop.continue_value()),
        format!("{:?} {:?}", go.break_ok(), stop.break_ok()),
        format!("{:?} {:?}", go.continue_ok(), stop.continue_ok()),
        format!("{:?}", go.map_break(|n| n * 2)),
        format!("{:?}", stop.map_break(|n| n * 2)),
        format!("{:?}", go.map_continue(|n| n + 1)),
        format!("{:?}", stop.map_continue(|n| n + 1)),
    ]
}

fn t_fn_drop() -> Vec<String> {
    let add = |x| x + 1;
    let mut n = 0;
    let mut bump = || {
        n += 1;
        n
    };
    let owned = String::from("once");
    let once = move || owned;
    let flag = Rc::new(Cell::new(false));
    {
        let _guard = Guard {
            dropped: Rc::clone(&flag),
        };
        let _inside = flag.get();
    }
    vec![
        format!("{}", apply_fn(add, 6)),
        format!("{:?}", apply_fn_mut(bump)),
        format!("{}", apply_fn_once(once)),
        format!("{}", flag.get()),
        format!("{}", apply_fn(|x| x * 2, -3)),
    ]
}

fn t_ordering() -> Vec<String> {
    vec![
        format!("{:?} {:?} {:?}", Ordering::Less, Ordering::Equal, Ordering::Greater),
        format!(
            "{} {} {}",
            Ordering::Less.is_eq(),
            Ordering::Equal.is_eq(),
            Ordering::Greater.is_ne()
        ),
        format!(
            "{} {} {}",
            Ordering::Less.is_lt(),
            Ordering::Equal.is_gt(),
            Ordering::Greater.is_gt()
        ),
        format!(
            "{} {} {} {}",
            Ordering::Less.is_le(),
            Ordering::Greater.is_le(),
            Ordering::Equal.is_ge(),
            Ordering::Less.is_ge()
        ),
        format!(
            "{:?} {:?} {:?}",
            Ordering::Less.reverse(),
            Ordering::Equal.reverse(),
            Ordering::Greater.reverse()
        ),
        format!(
            "{:?} {:?}",
            Ordering::Equal.then(Ordering::Less),
            Ordering::Greater.then(Ordering::Less)
        ),
        format!(
            "{:?} {:?}",
            Ordering::Equal.then_with(|| Ordering::Greater),
            Ordering::Less.then_with(|| Ordering::Greater)
        ),
    ]
}

fn t_reverse() -> Vec<String> {
    let mut nums = vec![3, 1, 4, 1, 5];
    nums.sort_by_key(|n| Reverse(*n));
    let mut words = vec!["bb", "a", "ccc"];
    words.sort_by_key(|w| (w.len(), Reverse(*w)));
    vec![
        format!("{:?}", Reverse(3)),
        format!("{}", Reverse(1) < Reverse(2)),
        format!("{:?}", Reverse(2).cmp(&Reverse(5))),
        format!("{:?}", nums),
        format!("{:?}", words),
        format!("{:?}", Reverse::<i32>::default()),
        format!("{}", Reverse("ñ") > Reverse("z")),
    ]
}

fn t_min_max() -> Vec<String> {
    vec![
        format!("{} {}", cmp::min(3, 8), cmp::max(3, 8)),
        format!("{} {}", cmp::min(-4, -9), cmp::max(-4, -9)),
        format!("{} {}", cmp::min(5, 5), cmp::max(5, 5)),
        format!("{} {}", 2.min(9), 2.max(9)),
        format!("{} {}", "a".min("b"), "ñ".max("z")),
        format!("{:?}", cmp::min(Ver { major: 1, minor: 9 }, Ver { major: 2, minor: 0 })),
    ]
}

fn t_min_max_by() -> Vec<String> {
    let abs = |a: &i32, b: &i32| a.abs().cmp(&b.abs());
    vec![
        format!("{}", cmp::min_by(2, -1, abs)),
        format!("{}", cmp::min_by(2, -3, abs)),
        format!("{}", cmp::min_by(1, -1, abs)),
        format!("{}", cmp::max_by(3, -2, abs)),
        format!("{}", cmp::max_by(1, -2, abs)),
        format!("{}", cmp::max_by(1, -1, abs)),
        format!("{}", cmp::min_by("aa", "b", |a, b| a.len().cmp(&b.len()))),
    ]
}

fn t_by_key() -> Vec<String> {
    vec![
        format!("{}", cmp::min_by_key(2, -1, |n: &i32| n.abs())),
        format!("{}", cmp::min_by_key(2, -3, |n: &i32| n.abs())),
        format!("{}", cmp::min_by_key(1, -1, |n: &i32| n.abs())),
        format!("{}", cmp::max_by_key(3, -2, |n: &i32| n.abs())),
        format!("{}", cmp::max_by_key(1, -2, |n: &i32| n.abs())),
        format!("{}", cmp::max_by_key(1, -1, |n: &i32| n.abs())),
        format!("{}", cmp::max_by_key("hola", "no", |s: &&str| s.len())),
    ]
}

fn t_partial_ord() -> Vec<String> {
    let a = Ver { major: 1, minor: 9 };
    let b = Ver { major: 2, minor: 0 };
    let c = Ver { major: 1, minor: 9 };
    vec![
        format!("{} {} {} {}", a < b, a <= c, b > a, c >= a),
        format!("{:?} {:?}", a.partial_cmp(&b), a.partial_cmp(&c)),
        format!("{} {} {}", a.lt(&b), a.eq(&c), b.gt(&a)),
        format!(
            "{:?} {:?} {}",
            1.0f64.partial_cmp(&f64::NAN),
            f64::NAN.partial_cmp(&f64::NAN),
            f64::NAN < 1.0
        ),
        format!(
            "{} {} {}",
            Maybe(Some(1)) < Maybe(Some(2)),
            Maybe(None) < Maybe(Some(1)),
            Maybe(None) == Maybe(None)
        ),
        format!("{:?}", Maybe(Some(-3)).partial_cmp(&Maybe(None))),
        format!("{} {}", (1, "b") < (1, "c"), [1, 2] < [1, 3]),
        format!("{} {}", None::<i32> < Some(0), Some(1) <= Some(1)),
    ]
}

fn t_partial_eq() -> Vec<String> {
    vec![
        format!("{} {}", Num(3) == Num(3), Num(3) != Num(4)),
        format!("{} {}", Num(3).eq(&Num(3)), Num(3).ne(&Num(0))),
        format!("{} {}", same_eq(&Ver { major: 1, minor: 0 }, &Ver { major: 1, minor: 0 }), same_eq(&1, &2)),
        format!("{} {}", 1.0f64 == f64::NAN, f64::NAN != f64::NAN),
        format!("{} {}", "café" == "cafe", "café" != "café"),
        format!("{} {}", [1, 2] == [1, 2], (None::<u8>, 3) != (None, 4)),
    ]
}

fn t_default() -> Vec<String> {
    let point = Point::default();
    let custom = Point { x: 4, ..Default::default() };
    let kind = Kind::default();
    let nums: (i32, bool, char, f64) = Default::default();
    let empty: (String, Vec<i32>, Option<u8>) = Default::default();
    let arr: [u8; 3] = Default::default();
    let boxed: Box<i32> = Default::default();
    let maps: (BTreeMap<i32, i32>, BTreeSet<i32>, VecDeque<i32>) = Default::default();
    vec![
        format!("{} {} {} {}", i8::default(), u64::default(), bool::default(), char::default() as u32),
        format!("{:?}", nums),
        format!("{:?} {:?} {}", empty.0, empty.1, empty.2.is_none()),
        format!("{:?}", arr),
        format!("{}", boxed),
        format!("{} {} {}", maps.0.len(), maps.1.len(), maps.2.len()),
        format!("{:?} {:?}", point, custom),
        format!("{:?}", kind),
        format!("{:?}", <()>::default()),
        format!("{}", Rc::<str>::default().len()),
    ]
}

fn t_phantom() -> Vec<String> {
    let a = PhantomData::<i32>;
    let b = PhantomData::<i32>::default();
    let c = a.clone();
    let holder = Holder::<String>::new(7);
    let owned = PhantomData::<&'static str>;
    vec![
        format!("{}", std::mem::size_of::<PhantomData<i32>>()),
        format!("{}", std::mem::align_of::<PhantomData<[u8; 9]>>()),
        format!("{} {}", a == b, a == c),
        format!("{:?}", a.partial_cmp(&b)),
        format!("{:?}", a.cmp(&c)),
        format!("{}", holder.value),
        format!("{}", take_short(owned)),
        format!("{}", PhantomData::<fn(&str)>.eq(&PhantomData)),
    ]
}

fn t_hint() -> Vec<String> {
    let n = black_box(12);
    let text = black_box(String::from("caja"));
    spin_loop();
    spin_loop();
    let pick_true = select_unpredictable(true, 3, 8);
    let pick_false = select_unpredictable(false, 3, 8);
    let mut path = "hot";
    if n < 0 {
        cold_path();
        path = "cold";
    }
    let empty = black_box(Vec::<u8>::new());
    vec![
        format!("{}", n),
        format!("{}", text),
        format!("{} {}", pick_true, pick_false),
        format!("{}", path),
        format!("{}", empty.len()),
        format!("{}", black_box(0u8).wrapping_add(1)),
        format!("{}", select_unpredictable(n == 12, "yes", "no")),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_add(),
        t_sub(),
        t_mul(),
        t_div(),
        t_rem(),
        t_neg(),
        t_arith_assign(),
        t_bitand(),
        t_bitor_bitxor(),
        t_shl_shr(),
        t_not(),
        t_bit_assign(),
        t_index(),
        t_index_mut(),
        t_index_range(),
        t_deref(),
        t_deref_mut(),
        t_range(),
        t_range_from(),
        t_range_to(),
        t_range_inclusive(),
        t_range_to_inclusive(),
        t_range_full(),
        t_bound(),
        t_range_bounds(),
        t_control_flow(),
        t_control_flow_map(),
        t_fn_drop(),
        t_ordering(),
        t_reverse(),
        t_min_max(),
        t_min_max_by(),
        t_by_key(),
        t_partial_ord(),
        t_partial_eq(),
        t_default(),
        t_phantom(),
        t_hint(),
    ]
    .concat()
}
