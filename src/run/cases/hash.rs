//! What each value gives to a hasher, and what comes out of it.

use std::{
    borrow::Cow,
    cmp::{Ordering, Reverse},
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash, Hasher},
    any::type_name,
    marker::PhantomData,
    net::Ipv4Addr,
    num::{NonZeroU8, NonZeroUsize},
    ops::Bound,
    path::Path,
    rc::Rc,
    time::Duration,
};

/// The one of Fowler, Noll and Vo.
#[derive(Clone)]
struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

type Quick = BuildHasherDefault<Fnv>;

/// It writes down what it is given.
#[derive(Default)]
struct Told(Vec<String>);

impl Hasher for Told {
    fn finish(&self) -> u64 {
        self.0.len() as u64
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0.push(format!("{bytes:?}"));
    }

    fn write_u8(&mut self, it: u8) {
        self.0.push(format!("u8 {it}"));
    }

    fn write_u32(&mut self, it: u32) {
        self.0.push(format!("u32 {it}"));
    }

    fn write_usize(&mut self, it: usize) {
        self.0.push(format!("usize {it}"));
    }
}

fn told(it: impl Hash) -> String {
    let mut to = Told::default();
    it.hash(&mut to);
    format!("{} {}", to.finish(), to.0.join(" "))
}

fn known<T: Hash + ?Sized>(it: &T) -> u64 {
    let mut to = DefaultHasher::new();
    it.hash(&mut to);
    to.finish()
}

#[derive(Hash, PartialEq, Eq, Clone, Copy, Debug)]
struct Spot {
    x: i32,
    y: i32,
}

#[derive(Hash)]
struct Mark;

#[derive(Hash)]
struct Pair<T, U>(T, U);

#[derive(Hash)]
enum Shape {
    Dot,
    Line(u8, u8),
    Box { side: u32 },
}

#[derive(Hash)]
enum Only {
    One(u8),
}

#[derive(Hash, Clone, Copy)]
#[repr(u8)]
enum Level {
    Low = 3,
    High,
}

/// Two are the same whatever their case.
#[derive(Debug, Eq)]
struct Name(String);

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Hash for Name {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for byte in self.0.bytes() {
            state.write_u8(byte.to_ascii_lowercase());
        }
        self.0.len().hash(state);
    }
}

/// The hasher is only said by a type.
struct Kept<S> {
    at: BTreeMap<u64, u16>,
    by: S,
}

impl<S: BuildHasher + Default> Kept<S> {
    fn new(all: &[u16]) -> Self {
        let by = S::default();
        let at = all.iter().map(|it| (by.hash_one(it), *it)).collect();
        Self { at, by }
    }
}

fn kept<S: BuildHasher + Default>(_: PhantomData<S>) -> (Vec<u16>, u64) {
    let kept = Kept::<S>::new(&[1, 2, 3, 4]);
    (kept.at.into_values().collect(), kept.by.hash_one(1u8))
}

struct Seeded(u64);

impl BuildHasher for Seeded {
    type Hasher = Fnv;

    fn build_hasher(&self) -> Fnv {
        let mut to = Fnv::default();
        to.write_u64(self.0);
        to
    }
}

fn slot<H: BuildHasher>(by: &H, it: impl Hash, count: u64) -> u64 {
    by.hash_one(it) % count
}

pub fn lines() -> Vec<String> {
    let mut lines = vec![
        told(7u8),
        told(-7i32),
        told(1i64),
        told(300u16),
        told(1u128),
        told('é'),
        told(true),
        told("añ"),
        told(String::from("ab")),
        told(()),
        told((1u8, "b", 'c')),
        told([1u8, 2]),
        told([1u16, 2]),
        told(["a", "b"]),
        told(vec![Some(1u8), None]),
        told(&[1u8, 2][..1]),
        known(&VecDeque::from([1u8, 2])).to_string(),
        told(BTreeMap::from([(2u8, 'b'), (1, 'a')])),
        told(BTreeSet::from([2u8, 1])),
        told(Ok::<u8, ()>(1)),
        told(Err::<u8, &str>("no")),
        told(Rc::new(5u8)),
        told(Box::new(5u8)),
        told(Cow::Borrowed("cow")),
        told(Reverse(2u8)),
        told(Ordering::Less),
        told(Duration::from_millis(1500)),
        told(1u8..4),
        told(Spot { x: 1, y: -1 }),
        told(Mark),
        told(Pair("p", Pair(1u8, 2u8))),
        told(Shape::Dot),
        told(Shape::Line(1, 2)),
        told(Shape::Box { side: 9 }),
        told(Only::One(4)),
        told(Level::High),
        told(Level::Low as u8),
        told(Name("Ab".into())),
        told(Ipv4Addr::LOCALHOST),
        format!("{} {}", known(""), known("gpui")),
        format!("{} {}", known(&7u8), known(&Spot { x: 3, y: 4 })),
        format!("{:016x}", known(Path::new("a/b.rs"))),
        format!("{}", known(&(1, "two", [3u64, 4]))),
        format!("{}", known(&Name("GPUI".into())) == known(&Name("gpui".into()))),
        format!("{}", known("ab") == known(&"ab".to_string())),
    ];

    let mut fnv = Fnv::default();
    fnv.write(b"hello");
    let mut other = fnv.clone();
    "x".hash(&mut other);
    fnv.write_u32(1);
    Hash::hash(&2u8, &mut fnv);
    Hash::hash_slice(&[1u8, 2], &mut fnv);
    lines.push(format!("{:x} {:x}", fnv.finish(), other.finish()));

    let quick = Quick::default();
    lines.push(format!("{} {}", quick.hash_one("a"), quick.hash_one(Shape::Dot)));
    let mut to = quick.build_hasher();
    to.write_i8(-1);
    lines.push(to.finish().to_string());
    lines.push(format!("{:?}", ["a", "b", "c"].map(|it| slot(&Seeded(1), it, 10))));
    lines.push(format!("{:?}", (0..4u64).map(|seed| slot(&Seeded(seed), "it", 64)).collect::<Vec<_>>()));

    let mut to = DefaultHasher::default();
    to.write(&[1, 2, 3]);
    to.write_u16(4);
    let copy = to.clone();
    5usize.hash(&mut to);
    lines.push(format!("{} {}", to.finish(), copy.finish()));
    let (mut a, mut b) = (DefaultHasher::new(), DefaultHasher::new());
    [Spot { x: 1, y: 2 }].hash(&mut a);
    vec![Spot { x: 1, y: 2 }].hash(&mut b);
    lines.push(format!("{}", a.finish() == b.finish()));

    let mut counts: HashMap<Name, u32, Quick> = HashMap::default();
    for name in ["Ana", "ana", "Leo"] {
        *counts.entry(Name(name.into())).or_default() += 1;
    }
    lines.push(format!("{} {:?}", counts.len(), counts.get(&Name("ANA".into()))));
    let mut seen = HashSet::with_hasher(Seeded(3));
    let fresh = [1, 2, 1].map(|it| seen.insert(it));
    lines.push(format!("{fresh:?} {}", seen.contains(&2)));
    let mut map = HashMap::with_capacity_and_hasher(4, Quick::new());
    map.insert("k", 1);
    lines.push(format!("{map:?} {}", map.hasher().hash_one("k")));
    let state = std::hash::RandomState::new();
    lines.push(format!("{}", state.hash_one(1) == state.hash_one(1)));
    lines.push(format!("{:?}", kept(PhantomData::<Quick>)));
    lines.push(format!("{:?}", kept::<BuildHasherDefault<DefaultHasher>>(PhantomData)));
    let name = type_name::<Spot>().rsplit("::").next();
    lines.push(format!("{name:?} {}", known(&PhantomData::<u8>)));

    let map = BTreeMap::from([(5u64, 'a'), (7, 'b'), (9, 'c')]);
    let seen = |ends: (Bound<u64>, Bound<u64>)| map.range(ends).map(|it| it.1).collect::<String>();
    lines.push(seen((Bound::Excluded(5), Bound::Unbounded)));
    lines.push(seen((Bound::Included(5), Bound::Excluded(9))));
    lines.push(seen((Bound::Unbounded, Bound::Included(7))));
    let three = NonZeroUsize::new(3).unwrap();
    let least = NonZeroU8::MIN.saturating_add(2);
    lines.push(format!("{} {} {}", three.get() / 2, least.get(), NonZeroU8::MAX));
    lines
}
