use std::fmt::{self, Display, Write as _};

struct Money { cents: i64 }
impl Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "${}.{:02}", self.cents / 100, self.cents % 100)
    }
}
#[derive(Debug, Clone, PartialEq)]
struct Point { x: i32, y: f32, name: Option<String> }
#[derive(Debug)]
struct Pair(u8, char);
#[derive(Debug)]
enum Shape { Dot, Circle(f64), Rect { w: u32, h: u32 } }
struct Secret;
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("***") }
}
struct Table(Vec<u32>);
impl fmt::Display for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, it) in self.0.iter().enumerate() {
            if index > 0 { f.write_char('|')?; }
            write!(f, "{it:>3}")?;
        }
        Ok(())
    }
}
struct Padded(&'static str);
impl fmt::Display for Padded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.pad(self.0) }
}

pub fn lines() -> Vec<String> {
    let (width, places, name) = (8, 2, "ana");
    let mut out = String::new();
    write!(out, "{}-{}", 1, 2).unwrap();
    writeln!(&mut out, "!").unwrap();
    let point = Point { x: 1, y: 2.0, name: Some("p".into()) };
    vec![
        format!("[{:5}] [{:<5}] [{:>5}] [{:^5}]", 42, 42, 42, 42),
        format!("[{:5}] [{:<5}] [{:>5}] [{:^5}]", "ab", "ab", "ab", "ab"),
        format!("[{:*^9}] [{:->6}] [{:#<4}]", "mid", 7, 'c'),
        format!("{:05} {:+} {:+.1} {:08.3} {:+05}", 42, 7, 1.25, -3.14159, 9),
        format!("{:x} {:X} {:#x} {:b} {:#b} {:o} {:#010b} {:02X}", 255, 255, 255, 5, 5, 8, 5, 10),
        format!("{:e} {:E}", 1500.0, 0.00025),
        format!("{name:>width$} {:.*} {:.places$} {:w$.p$}", 3, 1.23456, 9.8765, 2.5, w = 7, p = 2),
        format!("{0} {1} {0} {last}", "a", "b", last = "z"),
        format!("{{}} {{{}}}", 1),
        format!("{:.3} {:5.1}|", "abcdef", 2.25),
        format!("{}", Money { cents: 1234 }),
        format!("{:?}", point),
        format!("{:#?}", point),
        format!("{:?} {:?} {:?} {:?}", Pair(1, 'x'), Shape::Dot, Shape::Circle(1.5), Shape::Rect { w: 1, h: 2 }),
        format!("{:#?}", vec![Shape::Dot, Shape::Circle(1.0)]),
        format!("{:?} {:?}", Secret, Some(Secret)),
        format!("{} {}", Table(vec![1, 20, 300]), Table(Vec::new())),
        format!("[{:>6}] [{:-<6}]", Padded("ab"), Padded("abc")),
        out,
        format!("{:?} {:?} {:?}", 1.0, 0.1 + 0.2, 1e21),
        format!("{} {} {}", 1.0, f64::NAN, -f64::INFINITY),
        format!("{:?} {:?}", "a\"b\n", '\''),
        format!("{:?} {:?} {:?}", (1, "a"), [1, 2], ()),
        format!("{:02}:{:02}", 5, 9) + " h",
        format!("{:>4}", true),
        format!("{:?} {:?}", Some("x"), None::<i32>),
        format!("{:02x?}", [10, 200]),
        format!("{:5}|{:<5}|{:?}", 'x', false, Ok::<i32, String>(3)),
        [1, 2, 3].map(|it| it.to_string()).concat(),
        format_args!("{}{}", 1, 'b').to_string(),
        Money { cents: 5 }.to_string(),
    ]
}
