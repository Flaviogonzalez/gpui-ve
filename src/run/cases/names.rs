//! What has the name of something else.

use std::{
    backtrace::{Backtrace, BacktraceStatus},
    collections::HashMap,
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
    lines
}
