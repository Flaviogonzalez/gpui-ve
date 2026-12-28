//! Pointers: to a name, to one of a list, and to memory that the code asks for.

use std::{
    alloc::{self, Layout},
    cell::{Cell, UnsafeCell},
    fmt::Debug,
    marker::PhantomData,
    mem::{self, ManuallyDrop, MaybeUninit},
    ops::{Deref, DerefMut},
    ptr::{self, NonNull},
    slice,
};

/// A list with two ends, with a pointer to the last one.
struct Queue<T> {
    head: Option<Box<Link<T>>>,
    tail: *mut Link<T>,
}

struct Link<T> {
    value: T,
    next: Option<Box<Link<T>>>,
}

impl<T> Queue<T> {
    fn new() -> Self {
        Self { head: None, tail: ptr::null_mut() }
    }

    fn push(&mut self, value: T) {
        let mut link = Box::new(Link { value, next: None });
        let raw: *mut Link<T> = &mut *link;
        if self.tail.is_null() {
            self.head = Some(link);
        } else {
            unsafe { (*self.tail).next = Some(link) };
        }
        self.tail = raw;
    }

    fn pop(&mut self) -> Option<T> {
        self.head.take().map(|link| {
            let link = *link;
            self.head = link.next;
            if self.head.is_none() {
                self.tail = ptr::null_mut();
            }
            link.value
        })
    }

    fn last_mut(&mut self) -> Option<&mut T> {
        unsafe { self.tail.as_mut() }.map(|it| &mut it.value)
    }
}

/// A `Vec` written by hand.
struct Row<T> {
    at: NonNull<T>,
    room: usize,
    len: usize,
    _of: PhantomData<T>,
}

impl<T> Row<T> {
    fn new() -> Self {
        Row { at: NonNull::dangling(), room: 0, len: 0, _of: PhantomData }
    }

    fn grow(&mut self) {
        let room = if self.room == 0 { 1 } else { self.room * 2 };
        let layout = Layout::array::<T>(room).unwrap();
        let new = if self.room == 0 {
            unsafe { alloc::alloc(layout) }
        } else {
            let old = Layout::array::<T>(self.room).unwrap();
            unsafe { alloc::realloc(self.at.as_ptr() as *mut u8, old, layout.size()) }
        };
        self.at = match NonNull::new(new as *mut T) {
            Some(at) => at,
            None => alloc::handle_alloc_error(layout),
        };
        self.room = room;
    }

    fn push(&mut self, value: T) {
        if self.len == self.room {
            self.grow();
        }
        unsafe { ptr::write(self.at.as_ptr().add(self.len), value) };
        self.len += 1;
    }

    fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        Some(unsafe { ptr::read(self.at.as_ptr().add(self.len)) })
    }

    fn insert(&mut self, index: usize, value: T) {
        assert!(index <= self.len);
        if self.len == self.room {
            self.grow();
        }
        unsafe {
            let at = self.at.as_ptr().add(index);
            ptr::copy(at, at.add(1), self.len - index);
            ptr::write(at, value);
        }
        self.len += 1;
    }

    fn remove(&mut self, index: usize) -> T {
        assert!(index < self.len);
        unsafe {
            self.len -= 1;
            let at = self.at.as_ptr().add(index);
            let old = ptr::read(at);
            ptr::copy(at.add(1), at, self.len - index);
            old
        }
    }
}

impl<T> Deref for Row<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        unsafe { slice::from_raw_parts(self.at.as_ptr(), self.len) }
    }
}

impl<T> DerefMut for Row<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        unsafe { slice::from_raw_parts_mut(self.at.as_ptr(), self.len) }
    }
}

impl<T> Drop for Row<T> {
    fn drop(&mut self) {
        if self.room != 0 {
            while self.pop().is_some() {}
            unsafe {
                let layout = Layout::array::<T>(self.room).unwrap();
                alloc::dealloc(self.at.as_ptr() as *mut u8, layout);
            }
        }
    }
}

/// A ring where each one knows the one before and the one after.
struct Ring<T> {
    first: Option<NonNull<Bead<T>>>,
    len: usize,
}

struct Bead<T> {
    value: T,
    before: NonNull<Bead<T>>,
    after: NonNull<Bead<T>>,
}

impl<T: Debug> Ring<T> {
    fn push(&mut self, value: T) -> NonNull<Bead<T>> {
        let bead = Box::new(Bead { value, before: NonNull::dangling(), after: NonNull::dangling() });
        let bead = NonNull::from(Box::leak(bead));
        unsafe {
            match self.first {
                None => {
                    (*bead.as_ptr()).before = bead;
                    (*bead.as_ptr()).after = bead;
                    self.first = Some(bead);
                }
                Some(first) => {
                    let last = first.as_ref().before;
                    (*last.as_ptr()).after = bead;
                    (*bead.as_ptr()).before = last;
                    (*bead.as_ptr()).after = first;
                    (*first.as_ptr()).before = bead;
                }
            }
        }
        self.len += 1;
        bead
    }

    fn take(&mut self, bead: NonNull<Bead<T>>) -> T {
        let bead = unsafe { Box::from_raw(bead.as_ptr()) };
        self.len -= 1;
        let this = NonNull::from(&*bead);
        if bead.after == this {
            self.first = None;
        } else {
            unsafe {
                (*bead.before.as_ptr()).after = bead.after;
                (*bead.after.as_ptr()).before = bead.before;
            }
            if self.first == Some(this) {
                self.first = Some(bead.after);
            }
        }
        bead.value
    }

    fn told(&self, back: bool) -> String {
        let mut text = String::new();
        let mut now = self.first;
        for _ in 0..self.len {
            let bead = unsafe { now.unwrap().as_ref() };
            text += &format!("{:?} ", bead.value);
            now = Some(if back { bead.before } else { bead.after });
        }
        text
    }
}

impl<T> Drop for Ring<T> {
    fn drop(&mut self) {
        let mut now = self.first;
        for _ in 0..self.len {
            let bead = unsafe { Box::from_raw(now.unwrap().as_ptr()) };
            now = Some(bead.after);
        }
    }
}

/// Only one field for the two sides: each address with the other one.
struct Xor {
    value: u32,
    both: usize,
}

fn xor_list(values: &[u32]) -> (*mut Xor, *mut Xor) {
    let mut last: *mut Xor = ptr::null_mut();
    let mut first = ptr::null_mut();
    for &value in values {
        let new = Box::into_raw(Box::new(Xor { value, both: last as usize }));
        if last.is_null() {
            first = new;
        } else {
            unsafe { (*last).both ^= new as usize };
        }
        last = new;
    }
    (first, last)
}

unsafe fn xor_walk(from: *mut Xor) -> Vec<u32> {
    let (mut before, mut now) = (0usize, from);
    let mut all = Vec::new();
    while let Some(it) = unsafe { now.as_ref() } {
        all.push(it.value);
        let next = it.both ^ before;
        before = now as usize;
        now = next as *mut Xor;
    }
    all
}

/// Fixed room, without giving a value to what is empty.
struct Few<T, const N: usize> {
    all: [MaybeUninit<T>; N],
    len: usize,
}

impl<T, const N: usize> Few<T, N> {
    fn new() -> Self {
        Few { all: [const { MaybeUninit::uninit() }; N], len: 0 }
    }

    fn push(&mut self, value: T) -> Result<&mut T, T> {
        if self.len == N {
            return Err(value);
        }
        let it = self.all[self.len].write(value);
        self.len += 1;
        Ok(it)
    }

    fn all(&self) -> &[T] {
        unsafe { slice::from_raw_parts(self.all.as_ptr() as *const T, self.len) }
    }
}

impl<T, const N: usize> Drop for Few<T, N> {
    fn drop(&mut self) {
        for it in &mut self.all[..self.len] {
            unsafe { it.assume_init_drop() };
        }
    }
}

struct Loud<'a>(&'a Cell<u32>, u32);

impl Drop for Loud<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get() * 10 + self.1);
    }
}

/// A cell of its own.
struct Mine<T>(UnsafeCell<T>);

impl<T: Copy> Mine<T> {
    fn get(&self) -> T {
        unsafe { *self.0.get() }
    }

    fn set(&self, value: T) {
        unsafe { *self.0.get() = value }
    }
}

fn split<T>(all: &mut [T], at: usize) -> (&mut [T], &mut [T]) {
    let (len, start) = (all.len(), all.as_mut_ptr());
    unsafe { (slice::from_raw_parts_mut(start, at), slice::from_raw_parts_mut(start.add(at), len - at)) }
}

#[derive(Debug, Clone, PartialEq)]
struct Spot {
    x: i32,
    name: String,
}

pub fn lines() -> Vec<String> {
    let mut lines = Vec::new();

    let mut number = 5;
    let to = &mut number as *mut i32;
    unsafe { *to += 1 };
    unsafe { to.write(to.read() * 7) };
    lines.push(format!("{number} {}", unsafe { *to }));
    let same: *const i32 = &number;
    lines.push(format!("{} {}", ptr::eq(same, to), same.is_null()));

    let mut spot = Spot { x: 1, name: "a".into() };
    let at = &raw mut spot;
    unsafe { (*at).x = 9 };
    unsafe { (*at).name.push('b') };
    lines.push(format!("{spot:?}"));
    let x = &raw mut spot.x;
    unsafe { *x += 1 };
    lines.push(format!("{} {:?}", spot.x, unsafe { at.as_ref() }));
    let old = unsafe { ptr::replace(at, Spot { x: 0, name: "new".into() }) };
    lines.push(format!("{old:?} {spot:?}"));

    let mut list = [10, 20, 30, 40, 50];
    let start = list.as_mut_ptr();
    unsafe {
        *start.add(1) = 21;
        *start.offset(4) += 5;
        ptr::swap(start, start.add(3));
    }
    lines.push(format!("{list:?}"));
    let end = unsafe { start.add(list.len()) };
    lines.push(format!("{}", unsafe { end.offset_from(start) }));
    let (mut now, mut sum) = (start, 0);
    while now != end {
        unsafe {
            sum = sum * 2 + *now;
            now = now.add(1);
        }
    }
    lines.push(format!("{sum}"));
    lines.push(format!("{}", unsafe { end.sub(1) } > start));
    let third = &list[2] as *const i32;
    lines.push(format!("{}", (third as usize - start as usize) / size_of::<i32>()));
    lines.push(format!("{:?}", unsafe { *(third as *const [i32; 2]) }));

    let words = vec!["one".to_string(), "two".to_string(), "three".to_string()];
    let first = words.as_ptr();
    lines.push(unsafe { format!("{} {}", *first.add(2), (&*first.add(1)).len()) });
    lines.push(format!("{:?}", unsafe { slice::from_raw_parts(first.add(1), 2) }));

    let mut queue = Queue::new();
    for it in ["a", "b", "c"] {
        queue.push(it.to_string());
    }
    queue.last_mut().unwrap().push('!');
    let one = queue.pop();
    queue.push("d".into());
    let mut rest = Vec::new();
    while let Some(it) = queue.pop() {
        rest.push(it);
    }
    lines.push(format!("{one:?} {rest:?} {}", queue.last_mut().is_none()));
    queue.push("again".into());
    lines.push(format!("{:?}", queue.pop()));

    let mut row = Row::new();
    for it in 1..=5 {
        row.push(it * it);
    }
    lines.push(format!("{:?} {} {}", &*row, row.len, row.room));
    row.insert(1, 100);
    let gone = row.remove(3);
    lines.push(format!("{gone} {:?} {:?}", row.iter().rev().collect::<Vec<_>>(), row.first()));
    row.sort();
    row[0] = -1;
    lines.push(format!("{:?}", &row[..]));
    lines.push(format!("{:?}", row.pop()));
    lines.push(format!("{}", row.iter().sum::<i32>()));

    let log = Cell::new(0);
    {
        let mut row = Row::new();
        (1..=3).for_each(|it| row.push(Loud(&log, it)));
        let one = row.remove(0);
        lines.push(format!("{} {}", log.get(), one.1));
    }
    lines.push(format!("{}", log.get()));

    let mut ring = Ring { first: None, len: 0 };
    let beads: Vec<_> = "abcd".chars().map(|it| ring.push(it)).collect();
    lines.push(format!("{}| {}", ring.told(false), ring.told(true)));
    let (c, a) = (ring.take(beads[2]), ring.take(beads[0]));
    lines.push(format!("{c}{a} {}| {}", ring.told(false), ring.told(true)));

    let (first, last) = xor_list(&[3, 1, 4, 1, 5]);
    unsafe {
        lines.push(format!("{:?} {:?}", xor_walk(first), xor_walk(last)));
        (*first).value = 33;
        let one = Box::from_raw(first);
        lines.push(format!("{} {}", one.value, xor_walk(last)[4]));
    }

    let log = Cell::new(0);
    {
        let mut few: Few<Loud, 2> = Few::new();
        let _ = few.push(Loud(&log, 1));
        if let Ok(it) = few.push(Loud(&log, 2)) {
            it.1 = 7;
        }
        let back = few.push(Loud(&log, 3)).err().map(|it| it.1);
        lines.push(format!("{back:?} {:?} {}", few.all().iter().map(|it| it.1).collect::<Vec<_>>(), log.get()));
    }
    lines.push(format!("{}", log.get()));

    let mine = Mine(UnsafeCell::new(4u8));
    mine.set(mine.get() + 1);
    lines.push(format!("{}", mine.get()));
    let cell = Cell::new(3);
    unsafe { *cell.as_ptr() += 4 };
    lines.push(format!("{}", cell.get()));

    let mut all = [1, 2, 3, 4, 5];
    let (left, right) = split(&mut all, 2);
    left[0] = right[2];
    right.reverse();
    lines.push(format!("{all:?}"));

    let boxed = Box::new(Spot { x: 3, name: "box".into() });
    let raw = Box::into_raw(boxed);
    let boxed = unsafe {
        (*raw).x *= 2;
        Box::from_raw(raw)
    };
    lines.push(format!("{boxed:?}"));

    // The bits under the address, where nothing is.
    let raw = Box::into_raw(Box::new(77u64));
    let marked = (raw as usize | 1) as *mut u64;
    let is_marked = marked as usize & 1 == 1;
    let clean = (marked as usize & !1) as *mut u64;
    lines.push(format!("{is_marked} {} {}", clean == raw, unsafe { *Box::from_raw(clean) }));
    lines.push(format!("{}", (raw as usize) % align_of::<u64>()));

    let log = Cell::new(0);
    {
        let mut held = ManuallyDrop::new(Loud(&log, 4));
        held.1 += 1;
        lines.push(format!("{} {}", held.1, log.get()));
        unsafe { ManuallyDrop::drop(&mut held) };
        lines.push(format!("{}", log.get()));
        let back = ManuallyDrop::into_inner(ManuallyDrop::new(Loud(&log, 6)));
        mem::forget(Loud(&log, 8));
        drop(back);
        unsafe {
            let raw = Box::into_raw(Box::new(Loud(&log, 9)));
            ptr::drop_in_place(raw);
            alloc::dealloc(raw.cast(), Layout::new::<Loud>());
        }
    }
    lines.push(format!("{}", log.get()));

    let mut late = MaybeUninit::<Spot>::uninit();
    unsafe {
        let to = late.as_mut_ptr();
        (&raw mut (*to).x).write(8);
        (&raw mut (*to).name).write("late".into());
        lines.push(format!("{:?}", late.assume_init()));
    }
    let squares: [u16; 5] = unsafe {
        let mut all = MaybeUninit::<[u16; 5]>::uninit();
        let to = all.as_mut_ptr() as *mut u16;
        for it in 0..5 {
            to.add(it).write((it * it) as u16);
        }
        all.assume_init()
    };
    lines.push(format!("{squares:?}"));

    unsafe {
        let layout = Layout::from_size_align(16, 4).unwrap();
        let room = alloc::alloc_zeroed(layout).cast::<u32>();
        *room.add(2) = 6;
        room.add(1).copy_from_nonoverlapping([8u32, 9].as_ptr(), 1);
        lines.push(format!("{:?}", slice::from_raw_parts(room, 4)));
        // A head and what goes after it, in the same memory.
        let (whole, after) = Layout::new::<u16>().extend(Layout::array::<u64>(3).unwrap()).unwrap();
        let both = alloc::alloc(whole);
        both.cast::<u16>().write(3);
        let tail = both.add(after).cast::<u64>();
        for it in 0..3 {
            tail.add(it).write(it as u64 * 11);
        }
        let count = usize::from(both.cast::<u16>().read());
        lines.push(format!("{after} {} {} {:?}", whole.size(), whole.align(), slice::from_raw_parts(tail, count)));
        alloc::dealloc(both, whole);
        alloc::dealloc(room.cast(), layout);
    }

    let nothing: *const Spot = ptr::null();
    lines.push(format!("{:?} {}", unsafe { nothing.as_ref() }, NonNull::new(nothing.cast_mut()).is_none()));
    let mut pair = (1u8, 'z');
    let second = NonNull::from(&mut pair.1);
    unsafe { *second.as_ptr() = 'y' };
    lines.push(format!("{pair:?} {}", unsafe { *second.as_ref() }));
    let action: fn(i32) -> i32 = |it| it + 1;
    let raw = &action as *const fn(i32) -> i32;
    lines.push(format!("{}", unsafe { (*raw)(4) }));
    let some: Option<NonNull<u8>> = None;
    lines.push(format!("{some:?} {}", some.map_or(ptr::null_mut(), NonNull::as_ptr).is_null()));

    lines
}
