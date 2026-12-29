use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{
    self, Alignment, Binary, Debug, Display, LowerExp, LowerHex, Octal, Pointer, UpperExp, UpperHex,
    Write,
};

struct Word(&'static str);
impl Display for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.0)
    }
}

struct Count(i32);
impl Display for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = self.0;
        f.pad_integral(n >= 0, "N", &n.unsigned_abs().to_string())
    }
}

struct Probe;
impl Display for Probe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let align = match f.align() {
            Some(Alignment::Left) => "L",
            Some(Alignment::Right) => "R",
            Some(Alignment::Center) => "C",
            None => "-",
        };
        write!(
            f,
            "fill={} align={} width={:?} prec={:?} plus={} minus={} alt={} zero={}",
            f.fill(),
            align,
            f.width(),
            f.precision(),
            f.sign_plus(),
            f.sign_minus(),
            f.alternate(),
            f.sign_aware_zero_pad(),
        )
    }
}

struct HexByte(u8);
impl LowerHex for HexByte {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(true, "0x", &format!("{:x}", self.0))
    }
}
impl UpperHex for HexByte {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(true, "0x", &format!("{:X}", self.0))
    }
}
impl Binary for HexByte {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(true, "0b", &format!("{:b}", self.0))
    }
}
impl Octal for HexByte {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad_integral(true, "0o", &format!("{:o}", self.0))
    }
}

struct Sci(f64);
impl LowerExp for Sci {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        LowerExp::fmt(&self.0, f)
    }
}
impl UpperExp for Sci {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        UpperExp::fmt(&self.0, f)
    }
}

struct Slot(u16);
impl Pointer for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            write!(f, "slot:{:04x}", self.0)
        } else {
            write!(f, "{:x}", self.0)
        }
    }
}

struct Person {
    name: &'static str,
    age: u8,
}
impl Debug for Person {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Person")
            .field("name", &self.name)
            .field("age", &self.age)
            .finish()
    }
}

struct Hidden {
    shown: i32,
    secret: i32,
}
impl Debug for Hidden {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = self.secret;
        f.debug_struct("Hidden").field("shown", &self.shown).finish_non_exhaustive()
    }
}

struct Pair(u8, char);
impl Debug for Pair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Pair").field(&self.0).field(&self.1).finish()
    }
}

enum Token {
    End,
    Num(i32),
    Pair(i32, i32),
    Named { key: &'static str, val: i32 },
}
impl Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::End => f.write_str("End"),
            Self::Num(n) => f.debug_tuple("Num").field(n).finish(),
            Self::Pair(a, b) => f.debug_tuple("Pair").field(a).field(b).finish(),
            Self::Named { key, val } => {
                f.debug_struct("Named").field("key", key).field("val", val).finish()
            }
        }
    }
}

struct Bag(Vec<i32>);
impl Debug for Bag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.0.iter()).finish()
    }
}

struct Tags(BTreeSet<&'static str>);
impl Debug for Tags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.0.iter()).finish()
    }
}

struct Table(BTreeMap<&'static str, i32>);
impl Debug for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.0.iter()).finish()
    }
}

struct Sink {
    text: String,
    writes: usize,
}
impl Write for Sink {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.writes += 1;
        self.text.push_str(s);
        Ok(())
    }
    fn write_char(&mut self, c: char) -> fmt::Result {
        self.writes += 1;
        self.text.push(c);
        Ok(())
    }
}

struct Fail;
impl Write for Fail {
    fn write_str(&mut self, _: &str) -> fmt::Result {
        Err(fmt::Error)
    }
}

fn render(args: fmt::Arguments<'_>) -> String {
    fmt::format(args)
}

fn t_width() -> Vec<String> {
    vec![
        format!("[{:5}] [{:5}] [{:1}] [{:0}]", 42, "ab", 42, "xy"),
        format!("[{:5}] [{:5}] [{:8}]", "", "a", "longer"),
        format!("[{:4}] [{:4}] [{:4}]", true, 'z', 3.5),
        format!("[{:6}] [{:6}]", Count(7), Count(-7)),
        format!("[{:3}] [{:3}]", Word("hi"), Word("hello")),
        format!("{:4 }", 9),
    ]
}

fn t_fill_align() -> Vec<String> {
    vec![
        format!("[{:<5}] [{:>5}] [{:^5}] [{:^6}]", 42, 42, 42, "ab"),
        format!("[{:-<5}] [{:->5}] [{:-^5}] [{:*^9}]", "ab", "ab", "ab", "mid"),
        format!("[{:★^5}] [{:ñ<4}] [{:0>4}]", "a", "xy", 7),
        format!("[{:<5}] [{:>5}] [{:^5}]", "ab", "ab", "ab"),
        format!("[{:^5}] [{:^4}] [{:^1}]", "x", "xy", "z"),
        format!("[{:#<4}] [{:.>4}] [{:_^7}]", 'c', true, "rs"),
    ]
}

fn t_precision_float() -> Vec<String> {
    vec![
        format!("{:.0} {:.1} {:.2} {:.5}", 1.5, 1.25, 1.25, 1.0 / 3.0),
        format!("{:.1} {:.1} {:.0} {:.0}", 1.25, 1.35, 1.5, 2.5),
        format!("{:+.2} {:8.3} {:08.3} {:#}", 0.0, -3.14159, 1.2, 4.0),
        format!("{:.4} {:.4} {:.2}", f64::NAN, f64::INFINITY, -0.0),
        format!("{:.0} {:.3} {:.6}", 0.1f32, 0.1f64, 1e-9),
        format!("{0:.1$} {0:.1$e}", 12345.0, 3),
        format!("{:.2} {:.2}", 1.225, 1.235),
    ]
}

fn t_sign() -> Vec<String> {
    vec![
        format!("{:+} {:+} {:+} {:+}", 7, -7, 0, 7u32),
        format!("{:+.1} {:+.1} {:+e}", 1.25, -1.25, 1500.0),
        format!("{:-} {:-} {:-}", 5, -5, Probe),
        format!("{:+05} {:+05} {:+#08x}", 9, -9, 255),
        format!("{:+} {:+} {:+}", Count(3), Count(-3), Count(0)),
        format!("{:+} {:+}", f64::INFINITY, -0.0),
    ]
}

fn t_zero_pad() -> Vec<String> {
    vec![
        format!("{:05} {:05} {:08} {:01}", 42, -42, 0, 7),
        format!("{:08.3} {:+08} {:#010x} {:#010b}", -3.14159, 9, 27, 5),
        format!("{:06} {:06} {:#06x}", Count(12), Count(-12), HexByte(10)),
        format!("{:04} {:04} {:04x}", 1i8, -1i8, -1i8),
        format!("{:0>5} {:<05}", 3, 3),
        format!("{:010} {:010}", i32::MIN, u32::MAX),
    ]
}

fn t_alternate_radix() -> Vec<String> {
    vec![
        format!("{:#x} {:#X} {:#b} {:#o} {:#}", 27, 27, 5, 8, 4.0),
        format!("{:#x} {:#X} {:#b} {:#o}", 0, 0, 0, 0),
        format!("{:#010x} {:#010X} {:#010b} {:#010o}", 255, 255, 5, 8),
        format!("{:#x} {:#b} {:#o}", -1i8, -1i8, -1i8),
        format!("{:#} {:#} {:#}", Count(-1), Word("ab"), Probe),
        format!("{:#?} {:#x}", vec![1, 2], 255u128),
    ]
}

fn t_dollar_named() -> Vec<String> {
    let who = "kai";
    vec![
        format!("{argument}", argument = "test"),
        format!("{name} {}", 1, name = 2),
        format!("{a} {c} {b}", a = "a", b = 'b', c = 3),
        format!("{who} {who:>6}"),
        format!("{n:0w$x} {n:#w$x}", n = 42, w = 4),
        format!("{v:.p$} {v:+.p$}", v = 1.5, p = 3),
        format!("{0} {named} {0}", "z", named = "q"),
    ]
}

fn t_positional_mix() -> Vec<String> {
    vec![
        format!("{2} {1} {0}", "a", "b", "c"),
        format!("{1} {} {0} {}", 1, 2),
        format!("{0} {1} {0} {1}", "x", "y"),
        format!("{2} {} {0} {} {1}", "a", "b", "c"),
        format!("{0:?} {0} {0:#x}", 15),
        format!("{last} {0} {last}", "head", last = "tail"),
    ]
}

fn t_braces() -> Vec<String> {
    vec![
        format!("{{}}"),
        format!("{{{}}}", 1),
        format!("{{ Hello }}"),
        format!("}}{{"),
        format!("{{{0}}} {1}", "in", "out"),
        format!("prefix {{}} suffix {}", 9),
    ]
}

fn t_pretty_list() -> Vec<String> {
    let empty: [i32; 0] = [];
    vec![
        format!("{:#?}", vec![1, 2, 3]),
        format!("{:#?}", Vec::<i32>::new()),
        format!("{:#?}", vec!["a", "b"]),
        format!("{:#?}", empty),
        format!("{:#?}", [10, 20]),
        format!("{:#?}", Bag(vec![])),
        format!("{:#?}", Bag(vec![7])),
        format!("{:#?}", &[true, false][..]),
    ]
}

fn t_pretty_tuple() -> Vec<String> {
    vec![
        format!("{:#?}", (1, "a")),
        format!("{:#?}", (1,)),
        format!("{:#?}", ()),
        format!("{:#?}", (1, 2, 3, 4)),
        format!("{:#?}", Pair(9, 'q')),
        format!("{:#?}", ((1, 2), (3, 4))),
        format!("{:?}", (1,)),
        format!("{:#?}", (Some(1), None::<i32>)),
    ]
}

fn t_pretty_map_set() -> Vec<String> {
    let map = BTreeMap::from([("b", 2), ("a", 1)]);
    let set = BTreeSet::from([3, 1, 2]);
    vec![
        format!("{:#?}", map),
        format!("{:#?}", BTreeMap::<u8, u8>::new()),
        format!("{:#?}", set),
        format!("{:#?}", BTreeSet::<i32>::new()),
        format!("{:#?}", Table(map.clone())),
        format!("{:#?}", Tags(BTreeSet::from(["z", "a"]))),
        format!("{:?}", map),
        format!("{:#?}", BTreeMap::from([(1, BTreeSet::from([2, 3]))])),
    ]
}

fn t_pretty_enum() -> Vec<String> {
    vec![
        format!("{:?}", Token::End),
        format!("{:?}", Token::Num(-4)),
        format!("{:?}", Token::Pair(1, 2)),
        format!("{:?}", Token::Named { key: "k", val: 8 }),
        format!("{:#?}", Token::Num(4)),
        format!("{:#?}", Token::Pair(1, 2)),
        format!("{:#?}", Token::Named { key: "id", val: 0 }),
        format!("{:#?}", vec![Token::End, Token::Num(1)]),
    ]
}

fn t_pretty_nested() -> Vec<String> {
    let person = Person { name: "Ña", age: 4 };
    vec![
        format!("{:#?}", person),
        format!("{:#?}", vec![Person { name: "a", age: 1 }, Person { name: "b", age: 2 }]),
        format!("{:#?}", (person, Some(vec![1, 2]))),
        format!("{:#?}", BTreeMap::from([("p", Person { name: "z", age: 9 })])),
        format!("{:#?}", Ok::<_, &str>(vec![(1, 2), (3, 4)])),
        format!("{:#?}", Err::<i32, _>("no")),
        format!("{:#?}", Hidden { shown: 1, secret: 2 }),
        format!("{:#?}", [Token::Named { key: "n", val: 3 }, Token::End]),
    ]
}

fn t_debug_as_hex() -> Vec<String> {
    vec![
        format!("{:x?} {:X?} {:x?} {:X?}", 255u8, 255u8, -1i8, -1i8),
        format!("{:x?} {:X?}", [10u8, 200], [10u8, 200]),
        format!("{:#x?} {:02x?}", 10, [1u8, 2, 255]),
        format!("{:x?} {:X?}", vec![0u16, 15, 16], (1u8, 255u8)),
        format!("{:x}", 255),
        format!("{:X?} {:?}", 0u32, 0u32),
    ]
}

fn t_lower_hex() -> Vec<String> {
    vec![
        format!("{:x} {:x} {:x} {:x}", 0, 10, 255, 255u128),
        format!("{:x} {:x} {:#x} {:#x}", -1i8, -1i16, 10, 0),
        format!("{:4x} {:04x} {:#06x} {:*^8x}", 10, 10, 10, 10),
        format!("{:x} {:#x} {:#06x} {:+x}", HexByte(0), HexByte(10), HexByte(255), HexByte(15)),
        format!("{:x} {:x}", &10u8, &mut 11u8),
        format!("{:x} {:x}", usize::MAX, isize::MIN),
    ]
}

fn t_upper_hex_octal() -> Vec<String> {
    vec![
        format!("{:X} {:X} {:#X} {:08X}", 255, 10, 255, 10),
        format!("{:X} {:#X} {:#06X}", HexByte(10), HexByte(255), HexByte(1)),
        format!("{:o} {:o} {:#o} {:#010o}", 8, 0, 8, 8),
        format!("{:o} {:#o} {:o}", -1i8, 9, HexByte(8)),
        format!("{:X} {:o}", i128::MIN, u128::MAX),
        format!("{:>6X} {:<6o}", 42, 42),
    ]
}

fn t_binary() -> Vec<String> {
    vec![
        format!("{:b} {:b} {:b} {:#b}", 0, 1, 5, 5),
        format!("{:b} {:#b} {:08b} {:#010b}", -1i8, 5, 5, 5),
        format!("{:b} {:#b} {:#06b} {:*^10b}", HexByte(1), HexByte(5), HexByte(5), HexByte(2)),
        format!("{:b} {:b}", u16::MAX, i16::MIN),
        format!("{:>8b} {:<8b}", 3, 3),
        format!("{:b} {:#b}", &9u8, &mut 9u8),
    ]
}

fn t_lower_exp() -> Vec<String> {
    vec![
        format!("{:e} {:e} {:e} {:e}", 1500.0, 0.00025, 0.0, -12.5),
        format!("{:e} {:e} {:e}", f64::NAN, f64::INFINITY, -0.0),
        format!("{:.0e} {:.3e} {:.6e}", 12345.0, 12345.0, 1.0),
        format!("{:+e} {:12.2e} {:e}", 2.5, -2.5, 1500),
        format!("{:e} {:.2e} {:#e}", Sci(0.00025), Sci(1500.0), Sci(1.0)),
        format!("{:e} {:e}", 1u8, -20i32),
        format!("{:.1e} {:.1e}", 12345.0, 12355.0),
    ]
}

fn t_upper_exp() -> Vec<String> {
    vec![
        format!("{:E} {:E} {:E}", 1500.0, 0.00025, -12.5),
        format!("{:.2E} {:+E} {:#E}", 1.0, 2.5, 4.0),
        format!("{:E} {:.3E}", Sci(9.0), Sci(0.5)),
        format!("{:E} {:E} {:E}", 0, -3i16, 1000u64),
        format!("{:E} {:E}", f32::NAN, f64::NEG_INFINITY),
        format!("{:>12E}", 0.125),
    ]
}

fn t_formatter_flags() -> Vec<String> {
    vec![
        format!("{}", Probe),
        format!("{:<}", Probe),
        format!("{:>8}", Probe),
        format!("{:★^10.3}", Probe),
        format!("{:+#}", Probe),
        format!("{:-}", Probe),
        format!("{:08}", Probe),
        format!("{:#>+6.1}", Probe),
        format!("{:?}", Alignment::Left),
        format!("{:?} {:?} {}", Alignment::Right, Alignment::Center, Alignment::Left == Alignment::Left),
    ]
}

fn t_pad() -> Vec<String> {
    vec![
        format!("{}", Word("Foo")),
        format!("{:<4}", Word("Foo")),
        format!("{:0>4}", Word("Foo")),
        format!("{:*^7}", Word("ab")),
        format!("{:.2}", Word("abcd")),
        format!("{:6.2}", Word("abcd")),
        format!("{:>5.3}", Word("Ñandú")),
        format!("{:3}", Word("")),
        format!("{:.0}", Word("xyz")),
    ]
}

fn t_pad_integral() -> Vec<String> {
    vec![
        format!("{}", Count(2)),
        format!("{}", Count(-1)),
        format!("{}", Count(0)),
        format!("{:#}", Count(-1)),
        format!("{:0>#8}", Count(-1)),
        format!("{:+}", Count(4)),
        format!("{:>6}", Count(-4)),
        format!("{:#08}", Count(12)),
        format!("{:#}", Count(0)),
    ]
}

fn t_debug_struct() -> Vec<String> {
    struct Empty;
    impl Debug for Empty {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Empty").finish()
        }
    }
    struct Named;
    impl Debug for Named {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Named").field("n", &1).field("s", &"hi").finish()
        }
    }
    vec![
        format!("{:?}", Person { name: "ana", age: 3 }),
        format!("{:#?}", Person { name: "ana", age: 3 }),
        format!("{:?}", Empty),
        format!("{:#?}", Empty),
        format!("{:?}", Named),
        format!("{:#?}", Named),
        format!("{:?}", fmt::NumBuffer::<u8>::new()),
        format!("{:?}", Person { name: "", age: 0 }),
    ]
}

fn t_debug_tuple() -> Vec<String> {
    struct One(i32);
    impl Debug for One {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("One").field(&self.0).finish()
        }
    }
    struct Bare(i32);
    impl Debug for Bare {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("").field(&self.0).finish()
        }
    }
    struct Unit;
    impl Debug for Unit {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Unit").finish()
        }
    }
    vec![
        format!("{:?}", Pair(1, 'x')),
        format!("{:#?}", Pair(1, 'x')),
        format!("{:?}", One(10)),
        format!("{:#?}", One(10)),
        format!("{:?}", Bare(10)),
        format!("{:?}", Unit),
        format!("{:#?}", Unit),
        format!("{:?}", (1, 2, 3)),
    ]
}

fn t_debug_list() -> Vec<String> {
    struct Rows(Vec<Vec<i32>>);
    impl Debug for Rows {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut list = f.debug_list();
            for row in &self.0 {
                list.entry(row);
            }
            list.finish()
        }
    }
    vec![
        format!("{:?}", Bag(vec![10, 11])),
        format!("{:?}", Bag(vec![])),
        format!("{:?}", Bag(vec![1])),
        format!("{:#?}", Bag(vec![10, 11])),
        format!("{:?}", Rows(vec![vec![1, 2], vec![3]])),
        format!("{:#?}", Rows(vec![vec![], vec![9]])),
        format!("{:?}", [1, 2, 3]),
        format!("{:?}", Vec::<u8>::new()),
    ]
}

fn t_debug_set_map() -> Vec<String> {
    struct Pairs(Vec<(&'static str, i32)>);
    impl Debug for Pairs {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut map = f.debug_map();
            for (k, v) in &self.0 {
                map.key(k).value(v);
            }
            map.finish()
        }
    }
    vec![
        format!("{:?}", Tags(BTreeSet::from(["b", "a"]))),
        format!("{:?}", Tags(BTreeSet::new())),
        format!("{:#?}", Tags(BTreeSet::from(["x"]))),
        format!("{:?}", Table(BTreeMap::from([("A", 10), ("B", 11)]))),
        format!("{:?}", Table(BTreeMap::new())),
        format!("{:#?}", Table(BTreeMap::from([("k", 1)]))),
        format!("{:?}", Pairs(vec![("A", 10), ("B", 11)])),
        format!("{:#?}", Pairs(vec![])),
    ]
}

fn t_non_exhaustive() -> Vec<String> {
    struct CutList(Vec<i32>);
    impl Debug for CutList {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut list = f.debug_list();
            for it in self.0.iter().take(2) {
                list.entry(it);
            }
            if self.0.len() > 2 { list.finish_non_exhaustive() } else { list.finish() }
        }
    }
    struct CutSet;
    impl Debug for CutSet {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_set().entry(&1).entry(&2).finish_non_exhaustive()
        }
    }
    struct CutMap;
    impl Debug for CutMap {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_map().entry(&"A", &10).finish_non_exhaustive()
        }
    }
    struct CutTuple;
    impl Debug for CutTuple {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Cut").field(&1).finish_non_exhaustive()
        }
    }
    struct EmptyCut;
    impl Debug for EmptyCut {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("EmptyCut").finish_non_exhaustive()
        }
    }
    vec![
        format!("{:?}", Hidden { shown: 10, secret: 1 }),
        format!("{:#?}", Hidden { shown: 10, secret: 1 }),
        format!("{:?}", CutList(vec![1, 2, 3, 4])),
        format!("{:?}", CutList(vec![1])),
        format!("{:?}", CutSet),
        format!("{:?}", CutMap),
        format!("{:?}", CutTuple),
        format!("{:?}", EmptyCut),
        format!("{:#?}", CutList(vec![1, 2, 3])),
        format!("{:?}", f_empty_list()),
    ]
}

fn f_empty_list() -> impl Debug {
    struct EmptyList;
    impl Debug for EmptyList {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_list().finish_non_exhaustive()
        }
    }
    EmptyList
}

fn t_with_closures() -> Vec<String> {
    struct Bar {
        bar: i32,
        another: &'static str,
    }
    impl Debug for Bar {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Bar")
                .field_with("bar", |fmt| write!(fmt, "{:#010x}", self.bar))
                .field("another", &self.another)
                .finish()
        }
    }
    struct HexPair(i32, &'static str);
    impl Debug for HexPair {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("HexPair")
                .field_with(|fmt| write!(fmt, "{:#010x}", self.0))
                .field(&self.1)
                .finish()
        }
    }
    struct Mix;
    impl Debug for Mix {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_list()
                .entry(&vec![10, 11])
                .entry_with(|fmt| fmt.debug_set().entries([12, 13]).finish())
                .finish()
        }
    }
    struct NamedMap;
    impl Debug for NamedMap {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut map = f.debug_map();
            map.key_with(|fmt| write!(fmt, "entry A")).value_with(|fmt| write!(fmt, "{:#010x}", 10));
            map.key(&"B").value(&11);
            map.finish()
        }
    }
    vec![
        format!("{:?}", Bar { bar: 10, another: "Hello" }),
        format!("{:#?}", Bar { bar: 10, another: "Hello" }),
        format!("{:?}", HexPair(10, "Hello")),
        format!("{:?}", Mix),
        format!("{:?}", NamedMap),
        format!("{:#?}", NamedMap),
        format!("{:?}", {
            struct One;
            impl Debug for One {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_set().entry_with(|fmt| write!(fmt, "z")).finish()
                }
            }
            One
        }),
    ]
}

fn t_write() -> Vec<String> {
    let mut out = String::new();
    write!(out, "{}-{}", 1, 2).unwrap();
    writeln!(out, "!").unwrap();
    write!(out, "{:>4}", "z").unwrap();
    let mut more = String::from("pre:");
    writeln!(&mut more, "{:+}", 3).unwrap();
    fmt::write(&mut out, format_args!("|{}", 9)).unwrap();
    vec![
        format!("{out}"),
        format!("{more}"),
        format!("{}", {
            let mut s = String::new();
            write!(s, "{:#?}", (1, 2)).unwrap();
            s.replace('\n', "\\n")
        }),
        format!("{}", {
            let mut s = String::new();
            write!(s, "{:.2} {:x}", 1.5, 255).unwrap();
            s
        }),
        format!("{}", render(format_args!("via {}", "fmt::format"))),
        format!("{}", {
            let mut s = String::new();
            s.write_fmt(format_args!("{}{}", 'a', 'b')).unwrap();
            s
        }),
    ]
}

fn t_fmt_write() -> Vec<String> {
    let mut sink = Sink { text: String::new(), writes: 0 };
    sink.write_str("ho").unwrap();
    sink.write_char('l').unwrap();
    sink.write_char('a').unwrap();
    sink.write_fmt(format_args!(" {}", 7)).unwrap();
    let mut through = String::new();
    {
        let mut w = &mut through;
        w.write_str("xy").unwrap();
        Write::write_char(&mut w, 'z').unwrap();
    }
    let failed = fmt::write(&mut Fail, format_args!("nope"));
    vec![
        format!("{} {}", sink.text, sink.writes),
        format!("{through}"),
        format!("{:?}", failed),
        format!("{}", failed.unwrap_err()),
        format!("{}", {
            let mut s = String::new();
            Write::write_char(&mut s, 'ñ').unwrap();
            s.write_str("✓").unwrap();
            s
        }),
        format!("{}", {
            let mut s = String::new();
            let r = write!(&mut s, "");
            format!("{} {:?}", s, r.is_ok())
        }),
    ]
}

fn t_from_fn() -> Vec<String> {
    let value = 'a';
    let wrapped = fmt::from_fn(|f| write!(f, "{value:?}"));
    let padded = fmt::from_fn(|f| f.pad("xy"));
    let alt = fmt::from_fn(|f| {
        if f.alternate() { f.write_str("alt") } else { f.write_str("plain") }
    });
    vec![
        format!("{}", wrapped),
        format!("{:?}", wrapped),
        format!("{}", fmt::from_fn(|f| write!(f, "{}", 1 + 1))),
        format!("{:*>6}", padded),
        format!("{:#}", alt),
        format!("{}", alt),
        format!("{:?}", fmt::from_fn(|f| f.debug_tuple("T").field(&3).finish())),
        format!("{}", fmt::from_fn(|f| write!(f, "{:?}", f.width()))),
    ]
}

fn t_format_args() -> Vec<String> {
    let args = format_args!("{}{}", 1, 'b');
    vec![
        format!("{}", format_args!("{}{}", 1, 'b')),
        format!("{:?}", format_args!("hi {}", 2)),
        format!("{}", args),
        format!("{:?}", format_args!("hello").as_str()),
        format!("{:?}", format_args!("").as_str()),
        format!("{:?}", format_args!("{}", 1).as_str()),
        format!("{}", fmt::format(format_args!("{:+}", 4))),
        format!("{}", render(format_args!("{:.1}", 2.25))),
        format!("{}", format_args!("{{}}").as_str().unwrap_or("dyn")),
    ]
}

fn t_error() -> Vec<String> {
    let err = fmt::Error;
    vec![
        format!("{}", err),
        format!("{:?}", err),
        format!("{:?}", fmt::Error::default()),
        format!("{}", err == fmt::Error),
        format!("{:?}", err.cmp(&fmt::Error)),
        format!("{}", {
            match fmt::write(&mut Fail, format_args!("x")) {
                Ok(()) => "ok".into(),
                Err(e) => e.to_string(),
            }
        }),
        format!("{:?}", fmt::write(&mut String::new(), format_args!("ok"))),
    ]
}

fn t_num_buffer() -> Vec<String> {
    let mut buf_u32 = fmt::NumBuffer::<u32>::new();
    let a = 0u32.format_into(&mut buf_u32).to_owned();
    let b = 1972u32.format_into(&mut buf_u32).to_owned();
    let c = u32::MAX.format_into(&mut buf_u32).to_owned();
    let mut buf_i32 = fmt::NumBuffer::<i32>::default();
    let d = (-1972i32).format_into(&mut buf_i32).to_owned();
    let e = i32::MIN.format_into(&mut buf_i32).to_owned();
    let mut buf_i8 = fmt::NumBuffer::<i8>::new();
    let f = i8::MIN.format_into(&mut buf_i8).to_owned();
    let mut buf_u128 = fmt::NumBuffer::<u128>::new();
    let g = u128::MAX.format_into(&mut buf_u128).to_owned();
    let mut buf_i128 = fmt::NumBuffer::<i128>::new();
    let h = i128::MIN.format_into(&mut buf_i128).to_owned();
    vec![
        format!("{a} {b} {c}"),
        format!("{d} {e} {f}"),
        format!("{g}"),
        format!("{h}"),
        format!("{:?}", fmt::NumBuffer::<u64>::default()),
        format!("{}", {
            let mut buf = fmt::NumBuffer::<usize>::new();
            usize::MAX.format_into(&mut buf).to_owned()
        }),
        format!("{}", {
            let mut buf = fmt::NumBuffer::<i16>::new();
            0i16.format_into(&mut buf).to_owned()
        }),
    ]
}

fn t_primitives() -> Vec<String> {
    vec![
        format!("{} {:?} {} {:?}", true, false, 'ñ', "a\"b\n"),
        format!("{} {} {} {}", 1.0, f64::NAN, f64::INFINITY, -0.0f64),
        format!("{:?} {:?} {:?}", 1.0, 0.1 + 0.2, 1e21),
        format!("{} {} {:?}", "hi", &"hi", &&42),
        format!("{:?}", (Ok::<i32, &str>(3), Err::<i32, _>("e"))),
        format!("{:?} {:?}", Some("x"), None::<i32>),
        format!("{} {}", ' ', '\t'),
        format!("{:?}", "Ñandú \"q\""),
        format!("{} {}", i128::MIN, u128::MAX),
        format!("{:?} {:?}", [(); 0], [1; 1]),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_width(),
        t_fill_align(),
        t_precision_float(),
        t_sign(),
        t_zero_pad(),
        t_alternate_radix(),
        t_dollar_named(),
        t_positional_mix(),
        t_braces(),
        t_pretty_list(),
        t_pretty_tuple(),
        t_pretty_map_set(),
        t_pretty_enum(),
        t_pretty_nested(),
        t_debug_as_hex(),
        t_lower_hex(),
        t_upper_hex_octal(),
        t_binary(),
        t_lower_exp(),
        t_upper_exp(),
        t_formatter_flags(),
        t_pad(),
        t_pad_integral(),
        t_debug_struct(),
        t_debug_tuple(),
        t_debug_list(),
        t_debug_set_map(),
        t_non_exhaustive(),
        t_with_closures(),
        t_write(),
        t_fmt_write(),
        t_from_fn(),
        t_format_args(),
        t_error(),
        t_num_buffer(),
        t_primitives(),
    ]
    .concat()
}
