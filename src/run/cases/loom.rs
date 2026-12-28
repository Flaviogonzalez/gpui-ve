use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, VecDeque},
    fmt,
    iter::{FusedIterator, Sum},
    marker::PhantomData,
    num::ParseIntError,
    ops::{Add, AddAssign, BitXor, Index, IndexMut, Mul, Neg, Not},
    str::FromStr,
};



/// What a crossing is made of.
trait Ring: Copy + Default + Add<Output = Self> + Mul<Output = Self> {
    const ONE: Self;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Over(bool);

impl Add for Over {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl Mul for Over {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}

impl BitXor for Over {
    type Output = Self;
    fn bitxor(self, other: Self) -> Self {
        Self(self.0 != other.0)
    }
}

impl Not for Over {
    type Output = Self;
    fn not(self) -> Self {
        Self(!self.0)
    }
}

impl Ring for Over {
    const ONE: Self = Self(true);
}

impl Ring for i32 {
    const ONE: Self = 1;
}

#[derive(Clone, Copy, PartialEq)]
struct Matrix<T, const W: usize, const H: usize> {
    cells: [[T; W]; H],
}

impl<T: Ring, const W: usize, const H: usize> Default for Matrix<T, W, H> {
    fn default() -> Self {
        Self { cells: [[T::default(); W]; H] }
    }
}

impl<T, const W: usize, const H: usize> Index<(usize, usize)> for Matrix<T, W, H> {
    type Output = T;
    fn index(&self, (x, y): (usize, usize)) -> &T {
        &self.cells[y % H][x % W]
    }
}

impl<T, const W: usize, const H: usize> IndexMut<(usize, usize)> for Matrix<T, W, H> {
    fn index_mut(&mut self, (x, y): (usize, usize)) -> &mut T {
        &mut self.cells[y % H][x % W]
    }
}

impl<T: Ring, const W: usize, const H: usize> Matrix<T, W, H> {
    const AREA: usize = W * H;

    fn transposed(&self) -> Matrix<T, H, W> {
        let mut turned = Matrix::<T, H, W>::default();
        for y in 0..H {
            for x in 0..W {
                turned[(y, x)] = self[(x, y)];
            }
        }
        turned
    }
}

impl<T: Ring, const N: usize, const W: usize, const H: usize> Mul<Matrix<T, W, N>>
    for Matrix<T, N, H>
{
    type Output = Matrix<T, W, H>;
    fn mul(self, other: Matrix<T, W, N>) -> Self::Output {
        let mut made = Self::Output::default();
        for y in 0..H {
            for x in 0..W {
                made[(x, y)] = (0..N)
                    .map(|n| self[(n, y)] * other[(x, n)])
                    .fold(T::default(), |sum, it| sum + it);
            }
        }
        made
    }
}

/// The order of the shafts, up and down for ever.
struct Zigzag<const N: usize> {
    at: usize,
    step: isize,
}

impl<const N: usize> Zigzag<N> {
    fn new() -> Self {
        Self { at: 0, step: 1 }
    }
}

impl<const N: usize> Iterator for Zigzag<N> {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        let now = self.at;
        if now == N - 1 {
            self.step = self.step.neg();
        } else if now == 0 {
            self.step = 1;
        }
        self.at = self.at.checked_add_signed(self.step)?;
        Some(now)
    }
}

impl<const N: usize> FusedIterator for Zigzag<N> {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
enum Dye {
    Raw = b'r',
    Indigo = b'i',
    Madder = b'm',
    Weld = b'w',
}

impl TryFrom<char> for Dye {
    type Error = Fault;
    fn try_from(letter: char) -> Result<Self, Fault> {
        [Self::Raw, Self::Indigo, Self::Madder, Self::Weld]
            .into_iter()
            .find(|dye| *dye as u8 as char == letter)
            .ok_or(Fault::Dye(letter))
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Fault {
    Empty,
    Dye(char),
    Count(ParseIntError),
    Part { name: &'static str, at: usize },
}

impl From<ParseIntError> for Fault {
    fn from(error: ParseIntError) -> Self {
        Self::Count(error)
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("there is no draft"),
            Self::Dye(letter) => write!(f, "{letter:?} is not a dye"),
            Self::Count(error) => write!(f, "a count is wrong: {error}"),
            Self::Part { name, at } => write!(f, "{name} is missing at {at:#04x}"),
        }
    }
}

impl std::error::Error for Fault {}

/// `4r2i1m`: so many threads of each dye.
#[derive(Clone, Debug, Default)]
struct Stripes<'a> {
    runs: Vec<(usize, Option<Dye>)>,
    _from: PhantomData<&'a str>,
}

impl FromStr for Stripes<'_> {
    type Err = Fault;
    fn from_str(text: &str) -> Result<Self, Fault> {
        let mut runs = Vec::new();
        let mut rest = text.trim();
        while let Some(end) = rest.find(|it: char| it.is_ascii_alphabetic()) {
            let (count, tail) = rest.split_at(end);
            let mut tail = tail.chars();
            let dye = tail.next().ok_or(Fault::Empty)?.try_into()?;
            let count = if count.is_empty() { 1 } else { count.parse()? };
            runs.push((count, Some(dye)));
            rest = tail.as_str();
        }
        if runs.is_empty() {
            return Err(Fault::Empty);
        }
        Ok(Self { runs, _from: PhantomData })
    }
}

impl Stripes<'_> {
    fn threads(&self) -> impl Iterator<Item = Dye> + Clone + '_ {
        self.runs
            .iter()
            .flat_map(|&(count, dye)| std::iter::repeat_n(dye, count))
            .flatten()
            .cycle()
    }
}

#[derive(Default, Clone, Copy, Debug)]
struct Yarn {
    meters: f32,
    knots: u32,
}

impl AddAssign for Yarn {
    fn add_assign(&mut self, other: Self) {
        self.meters += other.meters;
        self.knots += other.knots;
    }
}

impl Sum for Yarn {
    fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
        let mut total = Self::default();
        for it in all {
            total += it;
        }
        total
    }
}

struct Draft {
    tie_up: Matrix<Over, 4, 4>,
    warp: Stripes<'static>,
    weft: Stripes<'static>,
}

impl FromStr for Draft {
    type Err = Fault;
    fn from_str(text: &str) -> Result<Self, Fault> {
        let mut parts = text.split('/').map(str::trim);
        let mut part = |name, at| parts.next().filter(|it| !it.is_empty()).ok_or(Fault::Part { name, at });
        let ties = part("tie-up", 0)?;
        let warp = part("warp", 1)?.parse()?;
        let weft = part("weft", 2)?.parse()?;
        let mut tie_up = Matrix::default();
        'rows: for (y, row) in ties.split(' ').enumerate() {
            for (x, digit) in row.char_indices() {
                match digit {
                    '#' => tie_up[(x, y)] = Over::ONE,
                    ';' => break 'rows,
                    '.' => continue,
                    other => return Err(Fault::Dye(other)),
                }
            }
        }
        Ok(Self { tie_up, warp, weft })
    }
}

const SIZE: usize = 24;

impl Draft {
    /// The threading, the tie-up and the treadling, multiplied.
    fn cloth(&self) -> Matrix<Over, SIZE, SIZE> {
        let mut threading = Matrix::<Over, SIZE, 4>::default();
        for (x, shaft) in Zigzag::<4>::new().take(SIZE).enumerate() {
            threading[(x, shaft)] = Over(true);
        }
        let mut treadling = Matrix::<Over, 4, SIZE>::default();
        for (y, treadle) in Zigzag::<4>::new().zip(0..SIZE).map(|(treadle, y)| (y, treadle)) {
            treadling[(treadle, y)] = Over(true);
        }
        treadling * self.tie_up.transposed() * threading
    }
}


pub fn lines() -> Vec<String> {
    let draft: Draft = "##.. .##. ..## #..#/4r4i/4i4r".parse().unwrap();
    let cloth = draft.cloth();
    let mut used: BTreeMap<Dye, Yarn> = BTreeMap::new();
    let mut longest = HashMap::<_, usize>::new();
    let mut floats = VecDeque::with_capacity(3);
    let mut out = Vec::new();
    for (y, weft) in draft.weft.threads().take(SIZE).enumerate() {
        let mut row = String::new();
        for (x, warp) in draft.warp.threads().enumerate().take(SIZE) {
            let over = cloth[(x, y)] ^ Over(false);
            let dye = if over == Over::ONE { warp } else { weft };
            floats.push_back(over);
            if floats.len() > 3 { floats.pop_front(); }
            if floats.iter().all(|it| *it == over) { *longest.entry(over).or_default() += 1; }
            *used.entry(dye).or_default() += Yarn { meters: 8. / 100., knots: u32::from(!over.0) };
            row.push(if over.0 { '#' } else { '.' });
        }
        out.push(row);
    }
    let total: Yarn = used.values().copied().sum();
    out.push(format!("{used:?}"));
    out.push(format!("{:?}", longest.get(&Over(true))));
    out.push(format!("{total:?}"));
    let tag: Cow<'_, str> = match longest.get(&Over(true)) {
        None | Some(0) => "balanced".into(),
        Some(n @ 1..=99) => format!("{n:>3} floats").into(),
        Some(_) => Cow::Borrowed("loose"),
    };
    out.push(tag.trim_start().into());
    out.push(used.iter().rev().map(|(dye, yarn)| format!("{dye:?} {:.1}m", yarn.meters)).collect::<Vec<_>>().join("|"));
    out.push(cloth.cells.iter().flatten().filter(|it| it.0).count().to_string());
    out.push(Matrix::<Over, SIZE, SIZE>::AREA.to_string());
    out.push(format!("{:05.1}m, {} knots", total.meters, total.knots));
    out
}
