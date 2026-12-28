//! What is only known by how it is used further on.

use std::collections::{BTreeMap, HashSet};
use std::num::ParseIntError;
use std::str::FromStr;

#[derive(Debug, Default, Clone, PartialEq)]
struct Size {
    wide: u8,
    tall: f32,
}

impl FromStr for Size {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let (wide, tall) = text.split_once('x').ok_or("no x")?;
        let wide = wide.parse().map_err(|it: ParseIntError| it.to_string())?;
        let tall = tall.parse().map_err(|_| "tall".to_string())?;
        Ok(Self { wide, tall })
    }
}

#[derive(Debug)]
struct Pair<T> {
    first: T,
    all: Vec<(usize, Option<char>)>,
}

#[derive(Debug, PartialEq)]
enum Turn {
    Left(i64),
    Right { by: u16 },
}

fn half(it: f32) -> f32 {
    it / 2.
}

fn field(text: &str) -> Result<Pair<Size>, String> {
    let first = text.parse()?;
    let mut all = Vec::new();
    for (index, it) in text.chars().enumerate() {
        let index = index.into();
        all.push((index, Some(it).filter(|it| *it != 'x')));
    }
    Ok(Pair { first, all })
}

fn returned(text: &str) -> Result<u8, ParseIntError> {
    let it = text.parse()?;
    if text.len() > 9 {
        return Ok(0);
    }
    Ok(it)
}

fn early(text: &str) -> Option<i8> {
    let it = text.parse().ok()?;
    if text.starts_with('-') {
        return Some(it);
    }
    None
}

fn turn(text: &str) -> Result<Turn, ParseIntError> {
    let (side, by) = text.split_at(1);
    if side == "l" {
        let by = by.parse()?;
        Ok(Turn::Left(by))
    } else {
        let by = by.parse()?;
        Ok(Turn::Right { by })
    }
}

fn argument(text: &str) -> f32 {
    let Ok(it) = text.parse() else { return -1. };
    half(it)
}

fn through(text: &str) -> Result<u8, ParseIntError> {
    let one = text.parse()?;
    let two = one;
    let three = { two };
    Ok(three)
}

fn compared(text: &str, limit: u8) -> bool {
    let it = text.parse().unwrap_or_default();
    limit < it
}

fn index(text: &str) -> char {
    let at = text.parse().unwrap_or_default();
    let mut all = vec!['a', 'b', 'c'];
    all.remove(at)
}

fn unique(text: &str) -> usize {
    let all = text.chars().collect();
    count(&all)
}

fn count(all: &HashSet<char>) -> usize {
    all.len()
}

fn pushed(text: &str) -> Vec<u8> {
    let mut all: Vec<u8> = Vec::new();
    for it in text.split(',') {
        let Ok(it) = it.parse() else { continue };
        all.push(it);
    }
    all
}

fn keyed(text: &str) -> BTreeMap<String, u8> {
    let mut all = BTreeMap::new();
    for it in text.split(',') {
        if let Some((name, count)) = it.split_once('=') {
            let name = name.trim().into();
            let count = count.parse().unwrap_or(9);
            all.insert(name, count);
        }
    }
    all
}

fn both(text: &str) -> (u8, f64) {
    let (a, b) = (text.parse().unwrap_or(1), text.parse().unwrap_or(0.5));
    (a, b)
}

fn summed(all: &[u8]) -> u32 {
    let total = all.iter().map(|it| u32::from(*it)).sum();
    let most: u32 = 300;
    most.min(total)
}

fn defaulted() -> Pair<Size> {
    let first = Default::default();
    let all = Default::default();
    Pair { first, all }
}

fn assigned(text: &str) -> u8 {
    let mut it = 7u8;
    let other = text.parse().unwrap_or_default();
    it = other;
    it
}

fn hidden(text: &str) -> String {
    let it = text.parse().unwrap_or(0u8);
    let shown = format!("{it}");
    let it = 1.5f32;
    format!("{shown} {}", half(it))
}

fn arms(text: &str) -> Result<u8, String> {
    match text.parse() {
        Ok(it) => Ok(it),
        Err(_) if text.is_empty() => Err("empty".into()),
        Err(it) => Err(shown(it)),
    }
}

fn shown(it: ParseIntError) -> String {
    format!("wrong: {it}")
}

fn inside(text: &str) -> i64 {
    let mut total = 0;
    if let Ok(it) = text.parse()
        && !text.starts_with('+')
    {
        total += twice(it);
    }
    total
}

fn twice(it: i16) -> i64 {
    i64::from(it) * 2
}

fn untyped(text: &str) -> u8 {
    let it = text.parse().unwrap_or(0);
    if it > 100 {
        return 100;
    }
    it
}

pub fn lines() -> Vec<String> {
    vec![
        format!("{:?}", field("3x2")),
        format!("{:?} {:?}", field("300x2").map(|it| it.first), field("3x").map(|it| it.first)),
        format!("{:?} {:?}", returned("200"), returned("256")),
        format!("{:?} {:?} {:?}", early("-3"), early("3"), early("-300")),
        format!("{:?} {:?} {:?}", turn("l-70000"), turn("r9"), turn("r-1")),
        format!("{:?} {}", argument("3"), argument("x")),
        format!("{:?} {:?}", through("12"), through("1200")),
        format!("{} {}", compared("200", 100), compared("300", 100)),
        format!("{} {}", index("2"), index("-1")),
        format!("{}", unique("banana")),
        format!("{:?}", pushed("1,2,x,300,4")),
        format!("{:?}", keyed("a=1, b=700,c")),
        format!("{:?} {:?}", both("2"), both("2.5")),
        format!("{} {}", summed(&[200, 90]), summed(&[200, 200])),
        format!("{:?}", defaulted()),
        format!("{} {}", assigned("5"), assigned("500")),
        hidden("250"),
        format!("{:?} {:?} {:?}", arms("7"), arms(""), arms("256")),
        format!("{} {} {}", inside("4"), inside("+4"), inside("40000")),
        format!("{} {} {}", untyped("12"), untyped("200"), untyped("300")),
    ]
}
