use std::{collections::HashMap, iter};

struct Fib { a: u64, b: u64 }
impl Iterator for Fib { type Item = u64; fn next(&mut self) -> Option<u64> { let it = self.a; self.a = self.b; self.b += it; Some(it) } }
struct Deck { cards: Vec<u8> }
impl IntoIterator for Deck { type Item = u8; type IntoIter = std::vec::IntoIter<u8>; fn into_iter(self) -> Self::IntoIter { self.cards.into_iter() } }
impl<'a> IntoIterator for &'a Deck { type Item = &'a u8; type IntoIter = std::slice::Iter<'a, u8>; fn into_iter(self) -> Self::IntoIter { self.cards.iter() } }
impl FromIterator<u8> for Deck { fn from_iter<I: IntoIterator<Item = u8>>(it: I) -> Self { let mut cards: Vec<u8> = it.into_iter().collect(); cards.sort(); Deck { cards } } }
struct Down(u32);
impl Iterator for Down { type Item = u32; fn next(&mut self) -> Option<u32> { if self.0 == 0 { None } else { self.0 -= 1; Some(self.0) } } }
trait Twice: Iterator + Sized { fn twice(self) -> impl Iterator<Item = Self::Item> where Self::Item: Clone { self.flat_map(|it| [it.clone(), it]) } }
impl<I: Iterator> Twice for I {}

pub fn lines() -> Vec<String> {
    let mut order = Vec::new();
    let kept: Vec<i32> = (1..4).map(|it| { order.push(format!("m{it}")); it * 2 }).filter(|it| *it != 4).collect();
    let log = std::cell::RefCell::new(String::new());
    let firsts: Vec<i32> = [1, 2, 3].iter().inspect(|it| log.borrow_mut().push_str(&format!("<{it}"))).map(|it| it * 10).inspect(|it| log.borrow_mut().push_str(&format!(">{it}"))).take(2).collect();
    let deck: Deck = [3, 1, 2].into_iter().collect(); let mut seen = 0; for card in &deck { seen += *card; }
    let mut peek = "12+3".chars().peekable(); let mut number = 0;
    while let Some(digit) = peek.next_if(|it| it.is_ascii_digit()) { number = number * 10 + digit.to_digit(10).unwrap(); }
    let left: String = peek.collect();
    let mut walk = (0..10).into_iter(); let three: Vec<_> = walk.by_ref().take(3).collect(); let sum: i32 = walk.sum();
    let (even, odd): (Vec<i32>, Vec<i32>) = (1..8).partition(|it| it % 2 == 0);
    let (xs, ys): (Vec<i32>, Vec<char>) = vec![(1, 'a'), (2, 'b')].into_iter().unzip();
    let mut ends = [1, 2, 3, 4, 5].iter(); let pair = (ends.next(), ends.next_back(), ends.len());
    let all: Result<Vec<i32>, _> = "1 2 3".split(' ').map(|it| it.parse::<i32>()).collect();
    let bad: Result<Vec<i32>, String> = "1 x 3".split(' ').map(|it| it.parse::<i32>().map_err(|_| it.to_string())).collect();
    let some: Option<Vec<u32>> = "12a".chars().map(|it| it.to_digit(10)).collect();
    let groups = ["ab", "c", "de"].iter().fold(HashMap::<usize, Vec<&str>>::new(), |mut all, it| { all.entry(it.len()).or_default().push(it); all });
    let mut cycle = [1, 2].iter().cycle().skip(1); let mut state = 7u32;
    let noise: Vec<u32> = iter::repeat_with(|| { state = state * 5 % 23; state }).take(4).collect();
    vec![
        format!("{kept:?} {}", order.join(" ")),
        format!("{firsts:?} {}", log.borrow()),
        format!("{:?}", Fib { a: 0, b: 1 }.skip(5).step_by(2).take(4).collect::<Vec<_>>()),
        format!("{:?}", Fib { a: 0, b: 1 }.take_while(|it| *it < 30).filter(|it| it % 2 == 0).sum::<u64>()),
        format!("{:?} {seen} {:?}", deck.cards.clone(), deck.into_iter().rev().collect::<Vec<_>>()),
        format!("{number} {left}"),
        format!("{three:?} {sum} {even:?} {odd:?} {xs:?} {ys:?}"),
        format!("{pair:?} {all:?} {bad:?} {some:?} {:?} {:?}", groups[&2], groups.get(&1)),
        format!("{:?} {:?} {:?} {noise:?}", cycle.next(), cycle.next(), cycle.next()),
        format!("{:?}", (0..).map(|it| it * it).find(|it| *it > 50)),
        format!("{:?}", (1..=3).flat_map(|a| (a..=3).map(move |b| (a, b))).collect::<Vec<_>>()),
        format!("{:?}", (1..=5).scan(1, |all, it| { *all *= it; Some(*all) }).collect::<Vec<_>>()),
        format!("{:?} {:?}", (1..=4).reduce(|a, b| a * b), (1..=4).product::<i32>()),
        format!("{:?} {:?}", (1..=4).rev().last(), (0..10).step_by(3).rev().collect::<Vec<_>>()),
        format!("{:?} {:?}", ["b", "a"].iter().min(), [1.5, 0.5].iter().cloned().fold(f64::INFINITY, f64::min)),
        format!("{:?}", iter::zip([1, 2], "ab".chars()).map(|(a, b)| format!("{a}{b}")).collect::<Vec<_>>()),
        format!("{:?} {:?}", (1..5).max_by_key(|it| it % 4), (1..5).min_by(|a, b| b.cmp(a))),
        format!("{:?} {}", (1..5).rposition(|it| it < 3), [1, 2].iter().eq([1, 2].iter())),
        format!("{:?} {:?}", (1..4).try_fold(0i8, |a, it| a.checked_add(it * 40)), [1, 2, 3].iter().map_while(|it| (*it < 3).then_some(it * 2)).collect::<Vec<_>>()),
        format!("{:?} {:?}", Down(4).collect::<Vec<_>>(), Down(3).zip(Down(5).skip(1)).last()),
        format!("{:?}", "ab".chars().twice().collect::<String>()),
        format!("{:?} {:?}", [3, 1].iter().chain(&[2]).copied().max(), (0..5).nth(2)),
        format!("{:?}", iter::once(1).chain(iter::empty()).chain([5, 6]).enumerate().last()),
        format!("{} {}", (1..4).any(|it| it == 2), [0; 0].iter().all(|_| false)),
        format!("{:?} {:?}", [[1, 2], [3, 4]].concat(), vec![Some(1), None, Some(3)].into_iter().flatten().count()),
        format!("{:?}", [1, 5, 2].iter().is_sorted()),
        format!("{:?} {:?}", (0..6).size_hint(), "a,b".split(',').map(str::to_owned).collect::<Vec<String>>()),
        {
            let none: [u8; 0] = [];
            let stop = none.iter().try_fold(0, |all, it| {
                if *it > 3 { std::ops::ControlFlow::Break(*it) } else { std::ops::ControlFlow::Continue(all + 1) }
            });
            let checked = none.iter().try_fold(7u8, |all, it| all.checked_add(*it));
            let each = none.iter().try_for_each(|it| if *it == 0 { Err("zero") } else { Ok(()) });
            format!("{stop:?} {checked:?} {each:?}")
        },
    ]
}
