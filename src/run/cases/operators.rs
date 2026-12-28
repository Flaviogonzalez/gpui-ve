use std::{
    cmp::{Ordering, Reverse},
    ops::*,
};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct V2 { x: f32, y: f32 }
impl Add for V2 { type Output = Self; fn add(self, o: Self) -> Self { V2 { x: self.x + o.x, y: self.y + o.y } } }
impl Sub for V2 { type Output = Self; fn sub(self, o: Self) -> Self { V2 { x: self.x - o.x, y: self.y - o.y } } }
impl Mul<f32> for V2 { type Output = Self; fn mul(self, k: f32) -> Self { V2 { x: self.x * k, y: self.y * k } } }
impl Mul<V2> for V2 { type Output = f32; fn mul(self, o: V2) -> f32 { self.x * o.x + self.y * o.y } }
impl Mul<V2> for f32 { type Output = V2; fn mul(self, o: V2) -> V2 { o * self } }
impl Neg for V2 { type Output = Self; fn neg(self) -> Self { V2 { x: -self.x, y: -self.y } } }
impl AddAssign for V2 { fn add_assign(&mut self, o: Self) { self.x += o.x; self.y += o.y; } }
impl MulAssign<f32> for V2 { fn mul_assign(&mut self, k: f32) { self.x *= k; self.y *= k; } }
impl std::iter::Sum for V2 { fn sum<I: Iterator<Item = V2>>(it: I) -> V2 { it.fold(V2::default(), |a, b| a + b) } }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Flags(u8);
impl Flags { const A: Self = Self(1); const B: Self = Self(2); const C: Self = Self(4); fn has(self, o: Self) -> bool { self & o == o } }
impl BitOr for Flags { type Output = Self; fn bitor(self, o: Self) -> Self { Self(self.0 | o.0) } }
impl BitAnd for Flags { type Output = Self; fn bitand(self, o: Self) -> Self { Self(self.0 & o.0) } }
impl BitOrAssign for Flags { fn bitor_assign(&mut self, o: Self) { self.0 |= o.0; } }
impl Not for Flags { type Output = Self; fn not(self) -> Self { Self(!self.0 & 7) } }
impl Shl<u32> for Flags { type Output = Self; fn shl(self, n: u32) -> Self { Self(self.0 << n) } }

struct Grid<const W: usize, const H: usize> { cells: [[u8; W]; H] }
impl<const W: usize, const H: usize> Grid<W, H> {
    fn new() -> Self { Self { cells: [[0; W]; H] } }
    fn size(&self) -> usize { W * H }
}
impl<const W: usize, const H: usize> Index<(usize, usize)> for Grid<W, H> {
    type Output = u8;
    fn index(&self, (x, y): (usize, usize)) -> &u8 { &self.cells[y][x] }
}
impl<const W: usize, const H: usize> IndexMut<(usize, usize)> for Grid<W, H> {
    fn index_mut(&mut self, (x, y): (usize, usize)) -> &mut u8 { &mut self.cells[y][x] }
}

struct Stack { items: Vec<i32>, reads: usize }
impl Deref for Stack { type Target = Vec<i32>; fn deref(&self) -> &Vec<i32> { &self.items } }
impl DerefMut for Stack { fn deref_mut(&mut self) -> &mut Vec<i32> { self.reads += 1; &mut self.items } }

#[derive(Debug, Clone, PartialEq, Eq)]
struct Card { rank: u8, suit: char }
impl PartialOrd for Card { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for Card { fn cmp(&self, o: &Self) -> Ordering { o.rank.cmp(&self.rank).then_with(|| self.suit.cmp(&o.suit)) } }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level { Low = 1, Mid = 5, High }
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Version(u32, u32);
struct Loose(&'static str);
impl PartialEq for Loose { fn eq(&self, o: &Self) -> bool { self.0.eq_ignore_ascii_case(o.0) } }
impl PartialEq<str> for Loose { fn eq(&self, o: &str) -> bool { self.0 == o } }

/// What is written once happens once.
fn once() -> String {
    let count = std::cell::Cell::new(0);
    let next = || {
        count.set(count.get() + 1);
        count.get() - 1
    };
    let mut list = vec![10, 20, 30, 40];
    let mut lists = vec![Vec::new(), Vec::new(), vec![0; 2]];
    list[next()] += 1;
    list[next()] *= 2;
    lists[next() - 1].push(next());
    lists[next() - 4].extend([1, 2]);
    let slot = &mut list[next() - 2];
    *slot -= 1;
    if let Some(it) = &mut lists[next() - 4].first_mut() {
        **it = 9;
    }
    match (&mut lists)[next() - 7][0] {
        ref mut it => *it += 5,
    }
    let ref mut last = lists[next() - 6][0];
    *last += 1;
    let mut total = 1;
    total += {
        total = 10;
        2
    };
    let shared = std::cell::RefCell::new(1);
    let more = || {
        *shared.borrow_mut() += 1;
        5
    };
    let other = more();
    *shared.borrow_mut() += other;
    format!("{list:?} {lists:?} {} {total} {shared:?}", count.get())
}

pub fn lines() -> Vec<String> {
    let (a, b) = (V2 { x: 1., y: 2. }, V2 { x: 3., y: 5. });
    let mut c = a;
    c += b;
    c *= 2.;
    let mut flags = Flags::A | Flags::C;
    let before = flags;
    flags |= Flags::B;
    let mut grid = Grid::<3, 2>::new();
    grid[(1, 1)] = 7;
    grid[(2, 0)] += 3;
    let mut stack = Stack { items: vec![3, 1, 2], reads: 0 };
    stack.push(9);
    stack.sort();
    let mut cards = vec![Card { rank: 2, suit: 'b' }, Card { rank: 9, suit: 'z' }, Card { rank: 2, suit: 'a' }];
    cards.sort();
    let mut numbers = vec![3, 1, 2];
    numbers.sort_by_key(|it| Reverse(*it));
    vec![
        format!("{:?} {:?} {:?}", a + b, b - a, a * 2.),
        format!("{} {:?} {:?}", a * b, 2. * a, -a),
        format!("{:?} {:?}", c, a),
        format!("{:?}", [a, b, a].into_iter().sum::<V2>()),
        format!("{:?} {:?} {:?} {}", flags, before, !before, flags.has(Flags::B)),
        format!("{:?} {}", Flags::A << 2, before == Flags(5)),
        format!("{:?} {} {} {}", grid.cells, grid[(1, 1)], grid[(2, 0)], grid.size()),
        format!("{} {:?} {} {:?}", stack.len(), stack.first(), stack.reads, stack.iter().max()),
        format!("{:?}", cards),
        format!("{:?} {}", cards.iter().max().map(|it| it.suit), cards[0] < cards[1]),
        format!("{:?}", numbers),
        format!("{} {} {:?}", Level::Low < Level::High, Level::High as i32, Level::Mid.max(Level::Low)),
        format!("{} {}", Version(1, 9) < Version(2, 0), Version(1, 9) >= Version(1, 10)),
        format!("{} {}", Loose("Ab") == Loose("aB"), Loose("Ab") == *"aB"),
        format!("{:?} {:?}", 1.cmp(&2), "b".cmp("a").reverse()),
        format!("{:?}", (1, "z").cmp(&(1, "a"))),
        format!("{} {}", (0..10).contains(&3), (1..=5).contains(&6)),
        format!("{} {} {}", 7 & 3, 6 ^ 3, !0u8),
        once(),
        format!("{} {}", -7 / 2, -7 % 2),
        format!("{}", true ^ false | false & true),
        format!("{:?} {:?}", 1.0_f64.partial_cmp(&f64::NAN), 2.0_f64.total_cmp(&1.0)),
        format!("{}", a.add(b).x + V2::add(a, a).y),
    ]
}
