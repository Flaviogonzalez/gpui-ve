//! What has the name of something else.

use std::{
    backtrace::{Backtrace, BacktraceStatus},
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    ffi::{CString, c_int, c_uchar},
    fmt::Write as _,
    hint,
    net::{IpAddr, Ipv4Addr},
};

type Small = u8;
type Counts = HashMap<String, Small>;

/// Own ones for types of others.
trait Made {
    const START: Self;
    fn made(from: i32) -> Self;
    fn twice(&self) -> Self;
}

impl Made for String {
    const START: Self = String::new();

    fn made(from: i32) -> Self {
        format!("made {from}")
    }

    fn twice(&self) -> Self {
        self.repeat(2)
    }
}

impl Made for u8 {
    const START: Self = 7;

    fn made(from: i32) -> Self {
        from as u8
    }

    fn twice(&self) -> Self {
        self.wrapping_mul(2)
    }
}

type Bits = u128;
type Row = [u8; 2];
type Pairs = Vec<(u8, u8)>;

/// Done for the names of types of others.
trait Stamp: Sized {
    const SIDE: u32;
    fn stamp(text: &str) -> Self;
    fn row(&self, index: u32) -> u8;
}

impl Stamp for Bits {
    const SIDE: u32 = 16;

    fn stamp(text: &str) -> Self {
        text.bytes().fold(1, |all, it| all.wrapping_mul(0x13b) ^ Bits::from(it))
    }

    fn row(&self, index: u32) -> u8 {
        self.rotate_right(index * u8::BITS) as u8
    }
}

impl Stamp for Row {
    const SIDE: u32 = 2;

    fn stamp(text: &str) -> Self {
        [text.len() as u8, 7]
    }

    fn row(&self, index: u32) -> u8 {
        self[index as usize]
    }
}

impl Stamp for Pairs {
    const SIDE: u32 = 0;

    fn stamp(text: &str) -> Self {
        text.bytes().zip(1..).collect()
    }

    fn row(&self, index: u32) -> u8 {
        self[index as usize].1
    }
}

fn row_of<T: Stamp>(text: &str) -> (u8, u32) {
    (T::stamp(text).row(1), T::SIDE)
}

/// It is called as a macro of the library is.
fn format(it: i32) -> i32 {
    it + 1
}

fn print() -> &'static str {
    "print"
}

pub fn lines() -> Vec<String> {
    let mut lines = Vec::new();

    let vec = vec![1, 2, 3];
    let write = vec![vec.len(), vec.len() * 2];
    lines.push(format!("{vec:?} {write:?} {} {}", format(1), print()));
    let mut text = String::new();
    write!(text, "{}", write[1]).unwrap();
    println!("{text}");
    lines.push(text);

    lines.push(format!("{} {} {:?}", Small::MAX, Small::BITS, Small::from_str_radix("ff", 16)));
    let mut counts = Counts::new();
    *counts.entry("a".into()).or_default() += Small::MAX;
    lines.push(format!("{counts:?} {:?}", counts["a"].checked_add(1)));

    lines.push(format!("{} {:?}", String::made(3), String::START));
    lines.push(format!("{} {} {}", u8::made(300), u8::START, u8::made(200).twice()));
    lines.push(<String as Made>::made(4).twice());

    let (one, other): (c_int, c_uchar) = (c_int::MIN, 250);
    lines.push(format!("{one} {:?} {}", other.checked_add(9), size_of::<std::os::raw::c_short>()));

    let nobody = Backtrace::disabled();
    let is_there = nobody.status() == BacktraceStatus::Captured;
    lines.push(format!("{nobody} {nobody:?} {:?} {is_there}", nobody.status()));
    lines.push(format!("{} {}", hint::black_box(3), hint::select_unpredictable(true, "one", "other")));

    let mine = CString::new("mine").unwrap();
    lines.push(format!("{} {} {:?}", mine.as_c_str() == c"mine", mine == mine.clone(), &mine.as_c_str()[1..]));
    let ip = IpAddr::from([10, 0, 0, 1]);
    lines.push(format!("{} {}", ip == Ipv4Addr::new(10, 0, 0, 1), IpAddr::from([0u8; 16])));
    lines.push(format!("{}", Ipv4Addr::new(10, 1, 2, 3) & Ipv4Addr::new(255, 255, 0, 0)));

    let none: Option<i32> = None;
    lines.push(format!("{} {}", none.map_or_default(|it| it as u8), std::cmp::max_by_key(-3, 2, |it: &i32| it.abs())));

    let bits = Bits::stamp("seal");
    let rows = (0..Bits::SIDE).map(|it| bits.row(it).count_ones()).collect::<Vec<_>>();
    lines.push(format!("{bits} {rows:?} {} {}", Bits::row(&bits, 1), u128::SIDE));
    lines.push(format!("{:?} {:?}", Row::stamp("one"), Row::stamp("one").row(1)));
    lines.push(format!("{:?} {}", Pairs::stamp("ab"), Pairs::stamp("ab").row(1)));
    lines.push(format!("{:?} {:?}", row_of::<Bits>("a"), row_of::<Row>("a")));

    let mut last = Reverse((1, 2));
    last.0.0 += 1;
    let inside = &mut last;
    inside.0.1 = 7;
    lines.push(format!("{last:?}"));
    std::mem::swap(&mut last.0.0, &mut 30);
    lines.push(format!("{last:?}"));
    last.0 = (5, 6);
    let mut heap = BinaryHeap::from([last, Reverse((3, 1))]);
    if let Some(mut least) = heap.peek_mut() {
        least.0.0 += 10;
    }
    lines.push(format!("{:?}", heap.into_sorted_vec()));
    lines
}
