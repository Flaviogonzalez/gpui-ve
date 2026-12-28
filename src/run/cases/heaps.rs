//! An allocator written by hand: what is in its memory is of more than one type.

use std::{
    alloc::{self, Layout},
    cell::Cell,
    collections::BTreeMap,
    marker::PhantomData,
    mem::{self, MaybeUninit, offset_of},
    ops::{Deref, DerefMut},
    ptr::{self, NonNull},
    slice,
};


/// Before each piece of memory. The lowest bit of its size says if someone has it.
#[repr(C)]
struct Head {
    size: Cell<u32>,
    /// The one of the piece before, to join them.
    before: Cell<u32>,
    body: Body,
}

/// What is empty has where the next empty one is, in the same place.
#[repr(C)]
union Body {
    next: *mut Head,
    _room: [u8; 8],
}

const USED: u32 = 1;
const START: usize = offset_of!(Head, body);

impl Head {
    fn size(&self) -> usize {
        (self.size.get() & !USED) as usize
    }

    fn is_used(&self) -> bool {
        self.size.get() & USED != 0
    }
}

/// Some memory, and who has each part of it.
struct Heap {
    start: NonNull<Head>,
    empty: *mut Head,
    layout: Layout,
    freed: usize,
}

impl Heap {
    fn new(size: usize) -> Self {
        let layout = Layout::from_size_align(size, align_of::<Head>()).expect("it is right");
        let start = unsafe { alloc::alloc_zeroed(layout) }.cast::<Head>();
        let Some(start) = NonNull::new(start) else {
            alloc::handle_alloc_error(layout)
        };
        unsafe {
            (*start.as_ptr()).size.set(size as u32);
            (*start.as_ptr()).body.next = ptr::null_mut();
        }
        Self { start, empty: start.as_ptr(), layout, freed: 0 }
    }

    unsafe fn after(&self, head: *mut Head) -> Option<*mut Head> {
        unsafe {
            let next = head.byte_add((*head).size());
            let end = self.start.as_ptr().byte_add(self.layout.size());
            (next < end).then_some(next)
        }
    }

    /// The first one where it fits, and what is left of it goes on being empty.
    fn take(&mut self, layout: Layout) -> Option<NonNull<u8>> {
        let need = (START + layout.size().max(size_of::<Body>())).next_multiple_of(align_of::<Head>());
        let mut link: *mut *mut Head = &mut self.empty;
        unsafe {
            while let Some(head) = (*link).as_mut() {
                if head.size() < need {
                    link = &raw mut head.body.next;
                    continue;
                }
                let next = head.body.next;
                let left = head.size() - need;
                let head: *mut Head = head;
                *link = if left >= size_of::<Head>() {
                    let rest = head.byte_add(need);
                    (*rest).size.set(left as u32);
                    (*rest).before.set(need as u32);
                    (*rest).body.next = next;
                    (*head).size.set(need as u32);
                    if let Some(far) = self.after(rest) {
                        (*far).before.set(left as u32);
                    }
                    rest
                } else {
                    next
                };
                (*head).size.set((*head).size.get() | USED);
                return NonNull::new(head.byte_add(START).cast());
            }
        }
        None
    }

    unsafe fn unlink(&mut self, head: *mut Head) {
        let mut link: *mut *mut Head = &mut self.empty;
        unsafe {
            while *link != head {
                link = &raw mut (**link).body.next;
            }
            *link = (*head).body.next;
        }
    }

    unsafe fn give(&mut self, at: NonNull<u8>) {
        unsafe {
            let mut head = at.as_ptr().byte_sub(START).cast::<Head>();
            (*head).size.set((*head).size.get() & !USED);
            if let Some(next) = self.after(head)
                && !(*next).is_used()
            {
                self.unlink(next);
                (*head).size.set(((*head).size() + (*next).size()) as u32);
            }
            if head != self.start.as_ptr() {
                let before = head.byte_sub((*head).before.get() as usize);
                if !(*before).is_used() {
                    self.unlink(before);
                    (*before).size.set(((*before).size() + (*head).size()) as u32);
                    head = before;
                }
            }
            if let Some(next) = self.after(head) {
                (*next).before.set((*head).size() as u32);
            }
            (*head).body.next = mem::replace(&mut self.empty, head);
        }
        self.freed += 1;
    }

    fn put<T>(&mut self, value: T) -> Result<Held<T>, T> {
        match self.take(Layout::new::<T>()) {
            Some(at) => {
                let at = at.cast::<T>();
                unsafe { at.as_ptr().write(value) };
                Ok(Held { at, _of: PhantomData })
            }
            None => Err(value),
        }
    }

    fn text(&mut self, text: &str) -> Option<Held<Line>> {
        let bytes = self.take(Layout::array::<u8>(text.len()).ok()?)?;
        unsafe { ptr::copy_nonoverlapping([text.as_bytes()].concat().as_ptr(), bytes.as_ptr(), text.len()) };
        self.put(Line { bytes, len: text.len() }).ok()
    }

    fn free<T: Parts>(&mut self, held: Held<T>) {
        unsafe {
            let value = held.at.as_ptr().read();
            self.give(held.at.cast());
            value.parts().into_iter().flatten().for_each(|it| self.give(it));
        }
    }

    fn pieces(&self) -> impl Iterator<Item = (usize, usize, bool)> {
        let mut now = Some(self.start.as_ptr());
        std::iter::from_fn(move || {
            let head = now?;
            unsafe {
                now = self.after(head);
                let at = head.byte_offset_from(self.start.as_ptr()) as usize;
                Some((at, (*head).size(), (*head).is_used()))
            }
        })
    }
}

impl Drop for Heap {
    fn drop(&mut self) {
        unsafe { alloc::dealloc(self.start.as_ptr().cast(), self.layout) }
    }
}

/// What it has of its own in the same memory.
trait Parts {
    fn parts(&self) -> [Option<NonNull<u8>>; 2] {
        [None; 2]
    }
}

struct Line {
    bytes: NonNull<u8>,
    len: usize,
}

impl Parts for Line {
    fn parts(&self) -> [Option<NonNull<u8>>; 2] {
        [Some(self.bytes), None]
    }
}

impl Line {
    fn bytes(&self) -> &[u8] {
        unsafe { slice::from_raw_parts(self.bytes.as_ptr(), self.len) }
    }
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
struct Spot {
    x: f32,
    y: f32,
    mark: u16,
}

impl Parts for Spot {}

struct Held<T> {
    at: NonNull<T>,
    _of: PhantomData<T>,
}

impl<T> Deref for Held<T> {
    type Target = T;

    fn deref(&self) -> &T {
        unsafe { self.at.as_ref() }
    }
}

impl<T> DerefMut for Held<T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { self.at.as_mut() }
    }
}

enum Thing {
    Line(Held<Line>),
    Spot(Held<Spot>),
}

/// The last ones that happened, with room only for some.
struct Last<T, const N: usize> {
    all: [MaybeUninit<T>; N],
    count: usize,
}

impl<T, const N: usize> Last<T, N> {
    fn new() -> Self {
        Self { all: [const { MaybeUninit::uninit() }; N], count: 0 }
    }

    fn push(&mut self, it: T) {
        let slot = &mut self.all[self.count % N];
        if self.count >= N {
            unsafe { slot.assume_init_drop() };
        }
        slot.write(it);
        self.count += 1;
    }

    fn iter(&self) -> impl Iterator<Item = &T> {
        let first = self.count.saturating_sub(N);
        (first..self.count).map(|it| unsafe { self.all[it % N].assume_init_ref() })
    }
}

impl<T, const N: usize> Drop for Last<T, N> {
    fn drop(&mut self) {
        for it in 0..self.count.min(N) {
            unsafe { self.all[it].assume_init_drop() };
        }
    }
}

fn step(heap: &mut Heap, things: &mut BTreeMap<String, Thing>, text: &str) -> Result<(), String> {
    if let Some(name) = text.strip_prefix('-') {
        match things.remove(name).ok_or(format!("nobody is {name}"))? {
            Thing::Line(it) => heap.free(it),
            Thing::Spot(it) => heap.free(it),
        }
    } else if let Some((name, inside)) = text.split_once('=') {
        let line = heap.text(inside).ok_or_else(|| format!("no room for {name}"))?;
        things.insert(name.into(), Thing::Line(line));
    } else if let Some((name, at)) = text.split_once('@') {
        let (x, y) = at.split_once(',').ok_or("where?")?;
        let [x, y] = [x, y].map(|it| it.parse::<f32>().unwrap_or(f32::NAN));
        let mut spot = heap
            .put(Spot { x, y, mark: 0 })
            .map_err(|it| format!("no room for {it:?}"))?;
        spot.mark = (spot.x * spot.y) as u16;
        things.insert(name.into(), Thing::Spot(spot));
    } else {
        Err(format!("what is {text}?"))?;
    }
    Ok(())
}


fn told(steps: &[&str], size: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut heap = Heap::new(size);
    let mut things = BTreeMap::new();
    let mut last = Last::<String, 3>::new();
    for text in steps {
        if let Err(wrong) = step(&mut heap, &mut things, text) {
            last.push(wrong);
        }
        lines.push(format!("{text} {:?}", heap.pieces().collect::<Vec<_>>()));
    }
    for (name, thing) in &things {
        lines.push(match thing {
            Thing::Line(it) => {
                let sum = it.bytes().iter().fold(0u8, |sum, it| sum.rotate_left(1) ^ it);
                format!("{name}: {} {sum:02x}", String::from_utf8_lossy(it.bytes()))
            }
            Thing::Spot(it) => {
                let bits = unsafe { mem::transmute::<Spot, [u32; 3]>(***&it) };
                format!("{name}: {:?} {:08x}", ***&it, bits[0])
            }
        });
    }
    lines.extend(last.iter().cloned());
    lines.push(format!("{} {START} {}", size_of::<Head>(), heap.freed));
    lines
}

/// What was of a type, seen as another one that takes only a part of it.
fn over() -> Vec<String> {
    let mut lines = Vec::new();
    unsafe {
        let layout = Layout::new::<Head>();
        let at = alloc::alloc(layout);
        *at.cast::<u64>() = 0;
        at.add(1).write(7);
        lines.push(format!("{:?}", *at.cast::<[u8; 8]>()));
        (*at.cast::<Head>()).size.set(0x01020304);
        lines.push(format!("{:?}", slice::from_raw_parts(at, 6)));
        (*at.cast::<Head>()).body.next = ptr::null_mut();
        lines.push(format!("{:?}", *at.add(START).cast::<u64>()));
        let bytes = "hello".as_bytes().as_ptr();
        ptr::copy_nonoverlapping(bytes, at.add(3), 5);
        lines.push(format!("{:?} {:#x}", slice::from_raw_parts(at, 8), (*at.cast::<Head>()).size.get()));
        alloc::dealloc(at, layout);
    }
    lines
}

pub fn lines() -> Vec<String> {
    let mut lines = over();
    lines.extend(told(&["a=hello", "b=memory of mine", "p@1.5,2", "-a", "c=hi"], 256));
    lines.extend(told(&["a=one", "b=two", "c=three", "-b", "-a", "d=a longer one here", "-c"], 256));
    lines.extend(told(&["a=0123456789", "p@3,4", "q@-1,0.5", "b=does not fit in what is left of it", "-p", "-p", "r@x,1", "#", "z@8"], 160));
    lines.extend(told(&[], 64));
    lines
}
