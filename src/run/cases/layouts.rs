//! How much things take, and the same bytes seen as another type.

#![allow(unnecessary_transmutes)]

use std::{
    alloc::Layout,
    cell::{Cell, RefCell},
    mem::{self, MaybeUninit, align_of_val, needs_drop, offset_of, size_of_val},
    num::NonZeroU32,
    rc::Rc,
    slice,
};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Head {
    kind: u8,
    size: u32,
    flags: u16,
}

#[allow(dead_code)]
struct Loose {
    kind: u8,
    size: u32,
    flags: u16,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct Tight {
    kind: u8,
    size: u32,
}

#[repr(align(32))]
struct Wide(#[allow(dead_code)] u8);

#[repr(transparent)]
#[derive(Clone, Copy, Debug)]
struct Meters(f32);

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Suit {
    Cups = 1,
    Coins,
    Swords = 7,
}

#[allow(dead_code)]
enum Shape {
    Dot,
    Line(u32),
    Box { w: u16, h: u16, deep: u64 },
}

#[allow(dead_code)]
enum Only {
    One(Rc<u8>),
    None,
}

union Bits {
    float: f32,
    whole: u32,
    bytes: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
union Pixel {
    all: u32,
    each: (u8, u8, u8, u8),
}

trait Sized2 {
    const SIZE: usize;
}

impl<T> Sized2 for T {
    const SIZE: usize = size_of::<T>();
}

fn bytes_of<T>(it: &T) -> &[u8] {
    unsafe { slice::from_raw_parts(it as *const T as *const u8, size_of::<T>()) }
}

pub fn lines() -> Vec<String> {
    let mut lines = Vec::new();

    lines.push(format!("{} {} {}", size_of::<u8>(), size_of::<u128>(), align_of::<u64>()));
    lines.push(format!("{} {} {}", size_of::<Head>(), align_of::<Head>(), size_of::<Loose>()));
    lines.push(format!("{} {}", size_of::<Tight>(), align_of::<Tight>()));
    lines.push(format!("{} {}", size_of::<Wide>(), align_of::<Wide>()));
    lines.push(format!("{} {}", size_of::<Suit>(), size_of::<Option<Suit>>()));
    lines.push(format!("{} {}", size_of::<Shape>(), align_of::<Shape>()));
    lines.push(format!("{} {}", size_of::<Only>(), size_of::<Option<Only>>()));
    lines.push(format!("{} {} {}", size_of::<String>(), size_of::<Vec<u8>>(), size_of::<Option<String>>()));
    lines.push(format!("{} {} {}", size_of::<&u8>(), size_of::<&str>(), size_of::<&[u8]>()));
    lines.push(format!("{} {} {}", size_of::<Box<u8>>(), size_of::<Option<Box<u8>>>(), size_of::<Rc<Shape>>()));
    lines.push(format!("{} {}", size_of::<Box<dyn Fn()>>(), size_of::<*const u8>()));
    lines.push(format!("{} {} {}", size_of::<Option<u32>>(), size_of::<Option<NonZeroU32>>(), size_of::<Option<bool>>()));
    lines.push(format!("{} {}", size_of::<Option<char>>(), size_of::<Option<Option<bool>>>()));
    lines.push(format!("{} {} {}", size_of::<(u8, u32, u8)>(), size_of::<[u16; 5]>(), size_of::<()>()));
    lines.push(format!("{} {}", size_of::<Cell<u8>>(), size_of::<RefCell<u8>>()));
    lines.push(format!("{} {}", size_of::<Result<u8, u8>>(), size_of::<Result<(), String>>()));
    lines.push(format!("{} {}", size_of_val(&5u16), size_of_val(&[1u32, 2, 3])));
    lines.push(format!("{} {}", size_of_val("hello"), size_of_val(&[1u16, 2, 3][..2])));
    lines.push(format!("{} {}", align_of_val(&1.5f64), <[u8; 3]>::SIZE + Head::SIZE));
    lines.push(format!("{} {} {}", offset_of!(Head, kind), offset_of!(Head, size), offset_of!(Head, flags)));
    lines.push(format!("{} {} {}", needs_drop::<u8>(), needs_drop::<String>(), needs_drop::<Head>()));
    lines.push(format!("{} {}", needs_drop::<Option<Vec<u8>>>(), needs_drop::<&String>()));

    let layout = Layout::new::<Head>();
    lines.push(format!("{} {} {:?}", layout.size(), layout.align(), Layout::from_size_align(8, 3).is_err()));
    let (both, at) = layout.extend(Layout::new::<u64>()).unwrap();
    lines.push(format!("{} {} {at}", both.size(), both.align()));
    lines.push(format!("{} {}", Layout::from_size_align(9, 4).unwrap().pad_to_align().size(), Layout::array::<Head>(3).unwrap().size()));
    lines.push(format!("{}", Layout::new::<u64>() == Layout::from_size_align(8, 8).unwrap()));

    unsafe {
        lines.push(format!("{:#x}", mem::transmute::<f32, u32>(1.5)));
        lines.push(format!("{}", mem::transmute::<u32, f32>(0x40490fdb)));
        lines.push(format!("{:?}", mem::transmute::<u32, [u8; 4]>(0x01020304)));
        let halves: [u16; 2] = mem::transmute([1u8, 2, 3, 4]);
        lines.push(format!("{halves:?}"));
        let suit: Suit = mem::transmute(7u8);
        lines.push(format!("{suit:?} {:?}", mem::transmute::<u8, Suit>(2)));
        let far: Meters = mem::transmute(2.5f32);
        lines.push(format!("{far:?} {}", mem::transmute::<Meters, f32>(Meters(0.5))));
        let all: [Meters; 2] = mem::transmute([1f32, 2.]);
        lines.push(format!("{all:?}"));
        let head: Head = mem::zeroed();
        lines.push(format!("{head:?}"));
        lines.push(format!("{}", mem::transmute::<i8, u8>(-2)));
        lines.push(format!("{:?}", mem::transmute::<u32, char>(0x41)));
    }

    let mut bits = Bits { float: 1. };
    unsafe {
        lines.push(format!("{:#x} {:?}", bits.whole, bits.bytes));
        bits.whole |= 1 << 31;
        lines.push(format!("{}", bits.float));
        bits.bytes[3] = 0x40;
        lines.push(format!("{} {}", bits.float, size_of::<Bits>()));
    }
    let pixel = Pixel { all: 0x11223344 };
    let (a, _, _, d) = unsafe { pixel.each };
    lines.push(format!("{a:x} {d:x}"));

    lines.push(format!("{:?} {:?}", bytes_of(&0x0102u16), bytes_of(&1.0f32)));
    lines.push(format!("{:?}", bytes_of(&[1u16, 258])));
    let tight = Tight { kind: 1, size: 0x0a0b0c0d };
    lines.push(format!("{:?} {}", bytes_of(&tight), { tight.size }));

    let list = [1u32, 2, 3];
    let (before, middle, after) = unsafe { list.align_to::<u8>() };
    lines.push(format!("{} {:?} {}", before.len(), middle, after.len()));
    let words = unsafe { slice::from_raw_parts([1u8, 0, 2, 0].as_ptr().cast::<u16>(), 2) };
    lines.push(format!("{words:?}"));

    // From bytes, as one that reads a file does.
    let bytes = [7u8, 0, 0, 0, 1, 1, 0, 0, 5, 0, 0, 0];
    let head = unsafe { bytes.as_ptr().cast::<Head>().read_unaligned() };
    lines.push(format!("{head:?}"));
    let mut room = MaybeUninit::<u64>::zeroed();
    unsafe { room.as_mut_ptr().cast::<u8>().add(1).write(1) };
    lines.push(format!("{}", unsafe { room.assume_init() }));

    lines
}
