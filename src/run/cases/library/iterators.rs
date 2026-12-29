use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, LinkedList, VecDeque};
use std::iter::{self, DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, FusedIterator, Product, Sum};
use std::num::{Saturating, Wrapping};
use std::ops::ControlFlow;
use std::time::Duration;

struct Odds {
    next: u32,
    end: u32,
}

impl Odds {
    fn left(&self) -> usize {
        if self.next >= self.end {
            0
        } else {
            ((self.end - self.next + 1) / 2) as usize
        }
    }
}

impl Iterator for Odds {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        if self.next >= self.end {
            None
        } else {
            let value = self.next;
            self.next += 2;
            Some(value)
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.left();
        (left, Some(left))
    }

    fn nth(&mut self, n: usize) -> Option<u32> {
        if n >= self.left() {
            self.next = self.end;
            None
        } else {
            self.next += 2 * n as u32;
            self.next()
        }
    }

    fn fold<B, F>(mut self, init: B, mut f: F) -> B
    where
        F: FnMut(B, u32) -> B,
    {
        let mut acc = init;
        while let Some(value) = self.next() {
            acc = f(acc, value);
        }
        acc
    }
}

impl ExactSizeIterator for Odds {
    fn len(&self) -> usize {
        self.left()
    }
}

impl FusedIterator for Odds {}

struct Span {
    lo: i32,
    hi: i32,
}

impl Span {
    fn left(&self) -> usize {
        if self.lo >= self.hi {
            0
        } else {
            (self.hi - self.lo) as usize
        }
    }
}

impl Iterator for Span {
    type Item = i32;

    fn next(&mut self) -> Option<i32> {
        if self.lo >= self.hi {
            None
        } else {
            let value = self.lo;
            self.lo += 1;
            Some(value)
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.left();
        (left, Some(left))
    }
}

impl DoubleEndedIterator for Span {
    fn next_back(&mut self) -> Option<i32> {
        if self.lo >= self.hi {
            None
        } else {
            self.hi -= 1;
            Some(self.hi)
        }
    }
}

impl ExactSizeIterator for Span {
    fn len(&self) -> usize {
        self.left()
    }
}

impl FusedIterator for Span {}

struct Blink {
    step: u8,
}

impl Iterator for Blink {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        self.step += 1;
        match self.step {
            1 => Some(1),
            2 => None,
            3 => Some(3),
            _ => None,
        }
    }
}

struct Bag {
    items: Vec<i32>,
}

impl Bag {
    fn sorted(mut items: Vec<i32>) -> Self {
        items.sort();
        Self { items }
    }
}

impl FromIterator<i32> for Bag {
    fn from_iter<I: IntoIterator<Item = i32>>(it: I) -> Self {
        Self::sorted(it.into_iter().collect())
    }
}

impl Extend<i32> for Bag {
    fn extend<I: IntoIterator<Item = i32>>(&mut self, it: I) {
        self.items.extend(it);
        self.items.sort();
    }
}

impl IntoIterator for Bag {
    type Item = i32;
    type IntoIter = std::vec::IntoIter<i32>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl<'a> IntoIterator for &'a Bag {
    type Item = &'a i32;
    type IntoIter = std::slice::Iter<'a, i32>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

struct Acc(i32);

impl Sum for Acc {
    fn sum<I: Iterator<Item = Acc>>(it: I) -> Acc {
        Acc(it.fold(0, |all, item| all + item.0))
    }
}

impl<'a> Sum<&'a Acc> for Acc {
    fn sum<I: Iterator<Item = &'a Acc>>(it: I) -> Acc {
        Acc(it.fold(0, |all, item| all + item.0))
    }
}

impl Product for Acc {
    fn product<I: Iterator<Item = Acc>>(it: I) -> Acc {
        Acc(it.fold(1, |all, item| all * item.0))
    }
}

impl<'a> Product<&'a Acc> for Acc {
    fn product<I: Iterator<Item = &'a Acc>>(it: I) -> Acc {
        Acc(it.fold(1, |all, item| all * item.0))
    }
}

fn join_all<I>(it: I) -> String
where
    I: IntoIterator,
    I::Item: AsRef<str>,
{
    it.into_iter().map(|item| item.as_ref().to_owned()).collect::<Vec<_>>().join(",")
}

fn take_two<I: Iterator>(it: &mut I) -> (Option<I::Item>, Option<I::Item>) {
    (it.next(), it.next())
}

fn fused_left<I: FusedIterator>(mut it: I) -> usize {
    let _ = it.next();
    it.size_hint().0
}

fn t_repeat() -> Vec<String> {
    let mut same = iter::repeat(7);
    let taken: Vec<_> = iter::repeat('z').take(3).collect();
    vec![
        format!("{:?} {:?}", same.next(), same.nth(50)),
        format!("{:?} {:?}", same.next_back(), same.nth_back(9)),
        format!("{:?}", same.size_hint()),
        format!("{taken:?} {}", iter::repeat(7).take(4).len()),
        format!("{:?}", iter::repeat("ab").take(2).collect::<Vec<_>>()),
    ]
}

fn t_repeat_n() -> Vec<String> {
    let mut three = iter::repeat_n(5, 3);
    let empty: iter::RepeatN<i32> = Default::default();
    let zero = iter::repeat_n("x", 0);
    vec![
        format!("{:?} {} {:?}", three.next(), three.len(), three.next_back()),
        format!("{:?} {:?}", three.next(), three.next()),
        format!("{} {} {:?}", empty.len(), zero.len(), iter::repeat_n(1, 0).next()),
        format!("{:?} {:?}", iter::repeat_n('q', 2).collect::<String>(), iter::repeat_n(8, 1).last()),
        format!("{} {:?}", iter::repeat_n(4, 4).sum::<i32>(), iter::repeat_n(2, 3).size_hint()),
    ]
}

fn t_repeat_with() -> Vec<String> {
    let mut n = 1;
    let mut grow = iter::repeat_with(|| {
        n *= 2;
        n
    });
    vec![
        format!("{:?} {:?}", grow.next(), grow.next()),
        format!("{:?}", grow.size_hint()),
        format!("{:?}", iter::repeat_with(|| 0).take(0).collect::<Vec<i32>>()),
        format!("{}", iter::repeat_with(|| 3).take(4).sum::<i32>()),
        format!("{}", iter::repeat_with(|| 1).take(5).len()),
    ]
}

fn t_from_fn() -> Vec<String> {
    let mut left = 3;
    let mut down = iter::from_fn(move || {
        if left == 0 {
            None
        } else {
            left -= 1;
            Some(left)
        }
    });
    let mut blink = {
        let mut step = 0;
        iter::from_fn(move || {
            step += 1;
            match step {
                1 => Some('a'),
                2 => None,
                3 => Some('c'),
                _ => None,
            }
        })
    };
    vec![
        format!("{:?} {:?}", down.next(), down.collect::<Vec<_>>()),
        format!("{:?}", iter::from_fn(|| None::<i32>).size_hint()),
        format!("{:?} {:?} {:?}", blink.next(), blink.next(), blink.next()),
        format!("{:?}", iter::from_fn({
            let mut n = 0;
            move || {
                n += 1;
                (n < 3).then_some(n)
            }
        }).collect::<Vec<_>>()),
    ]
}

fn t_free_zip_chain() -> Vec<String> {
    let zipped: Vec<_> = iter::zip([1, 2, 3], "ab".chars()).collect();
    let chained: Vec<_> = iter::chain([1, 2], [3]).collect();
    let mut both = iter::zip(1..4, 10..20);
    vec![
        format!("{zipped:?} {chained:?}"),
        format!("{:?}", iter::zip(iter::empty::<i32>(), 0..3).collect::<Vec<_>>()),
        format!("{:?}", both.next_back()),
        format!("{} {:?}", both.len(), both.collect::<Vec<_>>()),
        format!("{:?}", iter::chain("ñ".chars(), "a".chars()).collect::<String>()),
        format!("{:?}", iter::chain(iter::once(0), iter::empty()).collect::<Vec<_>>()),
    ]
}

fn t_map_filter() -> Vec<String> {
    let mapped: Vec<_> = (-2..3).map(|n| n * n).collect();
    let kept: Vec<_> = mapped.iter().copied().filter(|n| *n > 1).collect();
    let parsed: Vec<_> = ["1", "x", "3"].iter().filter_map(|s| s.parse::<i32>().ok()).collect();
    let mut evens = (1..7).filter(|n| n % 2 == 0);
    vec![
        format!("{mapped:?} {kept:?} {parsed:?}"),
        format!("{:?}", (0..0).map(|n: i32| n + 1).collect::<Vec<_>>()),
        format!("{:?}", evens.next_back()),
        format!("{:?}", evens.collect::<Vec<_>>()),
        format!("{:?}", "a1b2".chars().filter_map(|c| c.to_digit(10)).collect::<Vec<_>>()),
        format!("{:?}", ["", "ok", ""].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>()),
    ]
}

fn t_for_each_inspect() -> Vec<String> {
    let mut seen = Vec::new();
    (1..4).for_each(|n| seen.push(n * 2));
    let mut log = Vec::new();
    let out: Vec<_> = ["a", "b"].iter().inspect(|s| log.push((*s).to_string())).map(|s| s.len()).collect();
    let mut once = 0;
    iter::once(9).inspect(|_| once += 1).for_each(|_| {});
    vec![
        format!("{seen:?}"),
        format!("{out:?} {log:?}"),
        format!("{once}"),
        format!("{:?}", {
            let mut n = 0;
            (0..0).inspect(|_| n += 1).for_each(|_| {});
            n
        }),
        format!("{:?}", {
            let mut acc = 0;
            (-2..2).for_each(|n| acc += n);
            acc
        }),
    ]
}

fn t_skip_take() -> Vec<String> {
    let mut skipped = (0..6).skip(2);
    let back = skipped.next_back();
    vec![
        format!("{:?}", (0..5).skip(0).collect::<Vec<_>>()),
        format!("{:?}", (0..3).skip(10).collect::<Vec<_>>()),
        format!("{back:?} {:?}", skipped.collect::<Vec<_>>()),
        format!("{:?}", (0..5).take(0).collect::<Vec<_>>()),
        format!("{:?}", (0..3).take(10).collect::<Vec<_>>()),
        format!("{:?} {}", (1..6).take(3).next_back(), (1..6).take(3).len()),
        format!("{:?}", iter::repeat(1).take(2).collect::<Vec<_>>()),
    ]
}

fn t_while_scan() -> Vec<String> {
    let taken: Vec<_> = (1..8).take_while(|n| *n < 4).collect();
    let skipped: Vec<_> = (1..6).skip_while(|n| *n < 3).collect();
    let mapped: Vec<_> = ["1", "2", "x", "3"].iter().map_while(|s| s.parse::<i32>().ok()).collect();
    let scanned: Vec<_> = (1..4).scan(1, |all, n| {
        *all *= n;
        Some(*all)
    }).collect();
    let stopped: Vec<_> = (1..5).scan(0, |all, n| {
        *all += n;
        (*all < 4).then_some(*all)
    }).collect();
    vec![
        format!("{taken:?} {skipped:?}"),
        format!("{mapped:?} {scanned:?} {stopped:?}"),
        format!("{:?}", (1..4).take_while(|_| false).collect::<Vec<_>>()),
        format!("{:?}", (1..4).skip_while(|_| false).collect::<Vec<_>>()),
        format!("{:?}", (1..3).scan(0, |_, _| None::<i32>).collect::<Vec<_>>()),
        format!("{:?}", (1..4).scan(0, |all, n| {
            *all += n;
            Some(*all)
        }).size_hint()),
    ]
}

fn t_by_ref() -> Vec<String> {
    let mut walk = 0..6;
    let head: Vec<_> = walk.by_ref().take(2).collect();
    let rest: Vec<_> = walk.by_ref().collect();
    let mut chars = "abcd".chars();
    let pair = take_two(&mut chars);
    vec![
        format!("{head:?} {rest:?}"),
        format!("{pair:?} {:?}", chars.collect::<String>()),
        format!("{:?}", {
            let mut it = iter::empty::<i32>();
            take_two(&mut it)
        }),
        format!("{:?}", {
            let mut it = 1..4;
            let first = it.by_ref().next();
            (first, it.sum::<i32>())
        }),
    ]
}

fn t_cloned_copied() -> Vec<String> {
    let nums = [1, 2, 3];
    let words = [String::from("a"), String::from("ñ")];
    let copied: Vec<_> = nums.iter().copied().collect();
    let cloned: Vec<_> = words.iter().cloned().collect();
    let mut back = nums.iter().copied();
    let empty_c: iter::Copied<std::slice::Iter<'_, i32>> = Default::default();
    let empty_l: iter::Cloned<std::slice::Iter<'_, String>> = Default::default();
    vec![
        format!("{copied:?} {cloned:?}"),
        format!("{:?}", back.next_back()),
        format!("{:?}", back.collect::<Vec<_>>()),
        format!("{:?} {:?}", empty_c.collect::<Vec<_>>(), empty_l.collect::<Vec<_>>()),
        format!("{} {}", nums.iter().copied().len(), words.iter().cloned().count()),
        format!("{:?}", [true, false].iter().cloned().collect::<Vec<_>>()),
    ]
}

fn t_cycle_step() -> Vec<String> {
    let mut cycle = [1, 2].iter().copied().cycle();
    let first: Vec<_> = cycle.by_ref().take(5).collect();
    let empty: Vec<i32> = iter::empty::<i32>().cycle().take(3).collect();
    let stepped: Vec<_> = (0..10).step_by(3).collect();
    let mut rev_step = (0..6).step_by(2);
    vec![
        format!("{first:?} {empty:?}"),
        format!("{:?}", [9].iter().cycle().size_hint()),
        format!("{:?}", iter::empty::<i32>().cycle().size_hint()),
        format!("{stepped:?} {:?}", (1..2).step_by(5).collect::<Vec<_>>()),
        format!("{:?} {}", rev_step.next_back(), rev_step.len()),
        format!("{:?}", (0..5).step_by(1).collect::<Vec<_>>()),
        format!("{:?}", cycle.next()),
    ]
}

fn t_rev() -> Vec<String> {
    let back: Vec<_> = (-2..2).rev().collect();
    let mut rev = [1, 2, 3].iter().rev();
    let empty: iter::Rev<std::slice::Iter<'_, i32>> = Default::default();
    vec![
        format!("{back:?}"),
        format!("{:?} {:?}", rev.next(), rev.next_back()),
        format!("{:?}", rev.collect::<Vec<_>>()),
        format!("{:?}", empty.collect::<Vec<_>>()),
        format!("{:?}", "ábaco".chars().rev().collect::<String>()),
        format!("{:?}", (0..0).rev().next()),
        format!("{:?}", iter::once(4).rev().collect::<Vec<_>>()),
    ]
}

fn t_peek() -> Vec<String> {
    let mut peek = [1, 2, 3].iter().peekable();
    let first = peek.peek().copied().copied();
    let again = peek.peek().copied().copied();
    if let Some(slot) = peek.peek_mut() {
        *slot = &9;
    }
    let after: Vec<_> = peek.copied().collect();
    let mut chars = "ab".chars().peekable();
    if let Some(c) = chars.peek_mut() {
        *c = 'z';
    }
    vec![
        format!("{first:?} {again:?} {after:?}"),
        format!("{:?}", chars.collect::<String>()),
        format!("{:?}", iter::empty::<i32>().peekable().peek()),
        format!("{:?}", {
            let mut one = iter::once(4).peekable();
            let seen = one.peek().copied();
            (seen, one.next(), one.peek().copied())
        }),
        format!("{:?}", "xy".chars().peekable().peek()),
    ]
}

fn t_peek_if_map() -> Vec<String> {
    let mut digits = "12a3".chars().peekable();
    let a = digits.next_if(|c| c.is_ascii_digit());
    let b = digits.next_if_eq(&'2');
    let c = digits.next_if_eq(&'2');
    let d = digits.next_if_map(|ch| ch.to_digit(10).ok_or(ch));
    let e = digits.next_if_map(|ch| ch.to_digit(10).ok_or(ch));
    let f = digits.next_if_map_mut(|ch| ch.to_digit(10));
    let mut nums = (0..4).peekable();
    let mapped = nums.next_if_map_mut(|n| if *n == 0 { *n = 8; Some(*n) } else { None });
    vec![
        format!("{a:?} {b:?} {c:?}"),
        format!("{d:?} {e:?} {f:?} {:?}", digits.collect::<String>()),
        format!("{mapped:?} {:?}", nums.collect::<Vec<_>>()),
        format!("{:?}", iter::empty::<i32>().peekable().next_if(|_| true)),
        format!("{:?}", {
            let mut p = iter::once('q').peekable();
            (p.next_if_map_mut(|_| None::<()>), p.next())
        }),
    ]
}

fn t_fold_reduce() -> Vec<String> {
    let folded = (1..4).fold(String::from("0"), |all, n| format!("({n}+{all})"));
    let empty_fold = iter::empty::<i32>().fold(7, |all, n| all + n);
    vec![
        format!("{folded}"),
        format!("{empty_fold} {:?}", (1..5).reduce(|a, b| a * b)),
        format!("{:?}", iter::empty::<i32>().reduce(|a, b| a + b)),
        format!("{:?}", iter::once(9).reduce(|a, b| a + b)),
        format!("{}", (-3..0).fold(0, |all, n| all + n)),
        format!("{:?}", ["a", "b", "c"].iter().copied().reduce(|a, b| if a.len() >= b.len() { a } else { b })),
    ]
}

fn t_find_pos() -> Vec<String> {
    let mut walk = [3, 1, 4, 1, 5].iter();
    let found = walk.find(|n| **n == 1);
    let pos = [3, 1, 4, 1, 5].iter().position(|n| *n == 4);
    let rpos = [3, 1, 4, 1, 5].iter().rposition(|n| *n == 1);
    let mapped = ["a", "12", "b"].iter().find_map(|s| s.parse::<i32>().ok());
    let mut back = [3, 1, 4, 1, 5].iter();
    let rfound = back.rfind(|n| **n == 1);
    vec![
        format!("{found:?} {:?}", walk.collect::<Vec<_>>()),
        format!("{pos:?} {rpos:?} {mapped:?}"),
        format!("{rfound:?} {:?}", back.collect::<Vec<_>>()),
        format!("{:?}", iter::empty::<i32>().find(|n| *n == 0)),
        format!("{:?}", [1, 2, 3].iter().position(|n| *n == 9)),
        format!("{:?}", "ñandú".chars().position(|c| c == 'ú')),
        format!("{:?}", (1..5).rfind(|n| n % 2 == 0)),
    ]
}

fn t_all_any() -> Vec<String> {
    vec![
        format!("{} {}", (1..4).all(|n| n > 0), (1..4).all(|n| n > 2)),
        format!("{} {}", (1..4).any(|n| n == 2), (1..4).any(|n| n == 9)),
        format!("{} {}", iter::empty::<i32>().all(|_| false), iter::empty::<i32>().any(|_| true)),
        format!("{} {}", iter::once(0).all(|n| n == 0), iter::once(0).any(|n| n == 1)),
        format!("{}", "ñandú".chars().any(|c| !c.is_ascii())),
        format!("{}", (-2..2).all(|n| n < 2)),
    ]
}

fn t_order() -> Vec<String> {
    vec![
        format!("{:?} {:?}", [1, 2].iter().cmp([1, 2].iter()), [1, 2].iter().cmp([1, 3].iter())),
        format!("{:?} {:?}", [1].iter().cmp([1, 0].iter()), [1, 0].iter().cmp([1].iter())),
        format!("{:?} {:?}", [1.0, 2.0].iter().partial_cmp([1.0, 2.0].iter()), [1.0].iter().partial_cmp([f64::NAN].iter())),
        format!("{} {} {}", [1, 2].iter().eq([1, 2].iter()), [1].iter().ne([1, 2].iter()), iter::empty::<i32>().eq(iter::empty::<i32>())),
        format!("{} {} {} {}", [1, 2].iter().lt([1, 3].iter()), [1, 2].iter().le([1, 2].iter()), [2].iter().gt([1, 9].iter()), [2].iter().ge([2].iter())),
        format!("{} {}", "ábaco".chars().lt("ábaco!".chars()), "z".chars().gt("a".chars())),
    ]
}

fn t_sorted() -> Vec<String> {
    vec![
        format!("{} {}", [1, 2, 2, 3].into_iter().is_sorted(), [1, 3, 2].into_iter().is_sorted()),
        format!("{} {}", iter::empty::<i32>().is_sorted(), iter::once(1).is_sorted()),
        format!("{} {}", [1.0, 2.0].into_iter().is_sorted(), [1.0, f64::NAN].into_iter().is_sorted()),
        format!("{} {}", [3, 2, 1].into_iter().is_sorted_by(|a, b| a >= b), [1, 2, 2].into_iter().is_sorted_by(|a, b| a < b)),
        format!("{} {}", ["a", "bb", "ccc"].into_iter().is_sorted_by_key(|s| s.len()), ["bb", "a"].into_iter().is_sorted_by_key(|s| s.len())),
        format!("{} {}", [0].into_iter().is_sorted_by(|_, _| false), iter::empty::<i32>().is_sorted_by(|_, _| false)),
    ]
}

fn t_sum_product() -> Vec<String> {
    let nums = [1, 2, 3, 4];
    let floats = [0.5, 1.5, -1.0];
    vec![
        format!("{} {} {}", nums.iter().sum::<i32>(), nums.iter().product::<i32>(), iter::empty::<i32>().sum::<i32>()),
        format!("{} {}", iter::empty::<i32>().product::<i32>(), (-2..2).sum::<i32>()),
        format!("{:?} {:?}", floats.iter().sum::<f64>(), floats.iter().product::<f64>()),
        format!("{:?} {:?}", iter::empty::<f64>().sum::<f64>(), iter::empty::<f32>().product::<f32>()),
        format!("{:?} {:?}", [1.0, f64::NAN].iter().sum::<f64>(), [1.0, f64::INFINITY].iter().product::<f64>()),
        format!("{} {}", [1u128, 2, 3].into_iter().sum::<u128>(), [2i128, 3].into_iter().product::<i128>()),
        format!("{:?}", [Duration::from_millis(400), Duration::from_millis(700)].iter().sum::<Duration>()),
    ]
}

fn t_sum_option() -> Vec<String> {
    let wrap: Wrapping<u8> = [Wrapping(250), Wrapping(10)].into_iter().sum();
    let sat: Saturating<u8> = [Saturating(250), Saturating(10)].into_iter().sum();
    let opt_sum: Option<i32> = [Some(1), Some(2), Some(3)].into_iter().sum();
    let opt_none: Option<i32> = [Some(1), None, Some(3)].into_iter().sum();
    let opt_prod: Option<i32> = [Some(2), Some(3)].into_iter().product();
    let res_sum: Result<i32, &str> = [Ok(1), Ok(2)].into_iter().sum();
    let res_err: Result<i32, &str> = [Ok(1), Err("no"), Ok(3)].into_iter().sum();
    let res_prod: Result<i32, &str> = [Ok(2), Ok(4)].into_iter().product();
    vec![
        format!("{wrap:?} {sat:?}"),
        format!("{opt_sum:?} {opt_none:?} {opt_prod:?}"),
        format!("{res_sum:?} {res_err:?} {res_prod:?}"),
        format!("{:?} {:?}", iter::empty::<Option<i32>>().sum::<Option<i32>>(), iter::empty::<Result<i32, &str>>().product::<Result<i32, &str>>()),
        format!("{:?}", [Some(2), Some(0)].into_iter().product::<Option<i32>>()),
        format!("{:?}", [Ok::<i32, &str>(2), Err("x")].into_iter().product::<Result<i32, _>>()),
    ]
}

fn t_collect() -> Vec<String> {
    let deque: VecDeque<_> = (1..4).collect();
    let list: LinkedList<_> = "ab".chars().collect();
    let heap: BinaryHeap<_> = [3, 1, 2].into_iter().collect();
    let boxed: Box<[i32]> = (1..4).collect();
    let text: Box<str> = "ñandú".chars().collect();
    let cow: Cow<str> = ["ca", "fé"].into_iter().collect();
    let set: BTreeSet<_> = [3, 1, 3, 2].into_iter().collect();
    let map: BTreeMap<_, _> = [("b", 2), ("a", 1)].into_iter().collect();
    let hash_set: HashSet<_> = [3, 1, 2].into_iter().collect();
    let mut hash_vals: Vec<_> = hash_set.into_iter().collect();
    hash_vals.sort();
    let hash_map: HashMap<_, _> = [("k", 7)].into_iter().collect();
    vec![
        format!("{deque:?} {list:?} {:?}", heap.into_sorted_vec()),
        format!("{boxed:?} {text} {cow}"),
        format!("{set:?} {map:?}"),
        format!("{hash_vals:?} {:?} {}", hash_map.get("k"), hash_map.len()),
        format!("{:?}", "ab".chars().rev().collect::<String>()),
        format!("{:?}", [(), ()].into_iter().collect::<()>()),
    ]
}

fn t_from_extend() -> Vec<String> {
    let made = Vec::from_iter(1..4);
    let text = String::from_iter(['ñ', 'a']);
    let mut grown = String::from("go");
    grown.extend([' ', '!']);
    grown.extend(["ok"]);
    let mut nums = vec![1];
    nums.extend(2..4);
    nums.extend([4, 5]);
    let some: Option<Vec<i32>> = [Some(1), Some(2)].into_iter().collect();
    let none: Option<Vec<i32>> = [Some(1), None].into_iter().collect();
    let good: Result<Vec<i32>, _> = ["1", "2"].iter().map(|s| s.parse::<i32>()).collect();
    let bad: Result<Vec<i32>, _> = ["1", "x"].iter().map(|s| s.parse::<i32>()).collect();
    vec![
        format!("{made:?} {text} {grown} {nums:?}"),
        format!("{some:?} {none:?}"),
        format!("{:?} {}", good, bad.is_err()),
        format!("{:?}", VecDeque::from_iter(["a", "b"])),
        format!("{:?}", BTreeSet::from_iter([2, 1, 2])),
        format!("{:?}", String::from_iter(["x", "y"])),
    ]
}

fn t_double_ended() -> Vec<String> {
    let mut walk = [1, 2, 3, 4].iter();
    let ends = (walk.next(), walk.next_back(), walk.next_back());
    let nth = [10, 20, 30, 40].iter().nth_back(1);
    let folded = [1, 2, 3].iter().rfold(String::from("0"), |all, n| format!("({n}+{all})"));
    let mut parsed = ["1", "x", "3"].iter();
    let tried = parsed.by_ref().map(|s| s.parse::<i32>()).try_rfold(0, |all, n| n.map(|v| all + v));
    vec![
        format!("{ends:?} {:?}", walk.collect::<Vec<_>>()),
        format!("{nth:?} {:?}", [1, 2, 3].iter().nth_back(10)),
        format!("{folded}"),
        format!("{:?} {:?}", tried.map_err(|e| e.to_string()), parsed.next_back()),
        format!("{:?}", iter::empty::<i32>().nth_back(0)),
        format!("{}", (1..4).rfold(0, |all, n| all * 10 + n)),
        format!("{:?}", "ábaco".chars().nth_back(1)),
    ]
}

fn t_hand_iter() -> Vec<String> {
    let mut odds = Odds { next: 1, end: 8 };
    let hint = odds.size_hint();
    let nth = odds.nth(1);
    let rest: Vec<_> = odds.collect();
    let mut span = Span { lo: -2, hi: 2 };
    let ends = (span.next(), span.next_back(), span.len());
    let boxed: Box<dyn Iterator<Item = i32>> = Box::new(Span { lo: 1, hi: 4 });
    let mut raw = Blink { step: 0 };
    vec![
        format!("{hint:?} {nth:?} {rest:?}"),
        format!("{ends:?} {:?}", span.collect::<Vec<_>>()),
        format!("{:?}", boxed.collect::<Vec<_>>()),
        format!("{:?} {:?} {:?}", raw.next(), raw.next(), raw.next()),
        format!("{} {}", Odds { next: 1, end: 1 }.len(), Span { lo: 3, hi: 3 }.len()),
        format!("{}", Odds { next: 1, end: 10 }.fold(0, |all, n| all + n)),
        format!("{:?}", join_all(["a", "ñ"])),
    ]
}

fn t_hand_collect() -> Vec<String> {
    let bag: Bag = [3, 1, 2, 1].into_iter().collect();
    let mut grown = Bag::sorted(vec![2]);
    grown.extend([4, 0]);
    let from_ref: Vec<_> = (&grown).into_iter().copied().collect();
    let owned: Vec<_> = grown.into_iter().collect();
    let summed: Acc = [Acc(2), Acc(3), Acc(4)].into_iter().sum();
    let summed_ref: Acc = [Acc(1), Acc(5)].iter().sum();
    let prod: Acc = [Acc(2), Acc(3)].into_iter().product();
    let prod_ref: Acc = [Acc(2), Acc(4)].iter().product();
    vec![
        format!("{:?}", bag.items),
        format!("{from_ref:?} {owned:?}"),
        format!("{} {} {} {}", summed.0, summed_ref.0, prod.0, prod_ref.0),
        format!("{} {}", iter::empty::<Acc>().sum::<Acc>().0, iter::empty::<Acc>().product::<Acc>().0),
        format!("{:?}", Bag::from_iter(iter::empty()).items),
        format!("{}", join_all(vec![String::from("q"), String::from("w")])),
    ]
}

fn t_adapters_back() -> Vec<String> {
    let mut chain = iter::chain(1..3, 8..10);
    let chain_back = (chain.next_back(), chain.next(), chain.next_back());
    let mut filter = (1..6).filter(|n| n % 2 == 1);
    let mut mapped = (1..4).map(|n| n * 10);
    let mut flat = [[1, 2], [3, 4]].into_iter().flat_map(|row| row.into_iter());
    let mut peeked = [1, 2, 3, 4].iter().copied().peekable();
    let _ = peeked.peek();
    vec![
        format!("{chain_back:?} {:?}", chain.collect::<Vec<_>>()),
        format!("{:?} {:?}", filter.next_back(), filter.collect::<Vec<_>>()),
        format!("{:?} {:?}", mapped.next_back(), mapped.collect::<Vec<_>>()),
        format!("{:?} {:?}", flat.next_back(), flat.collect::<Vec<_>>()),
        format!("{:?} {:?}", peeked.next_back(), peeked.collect::<Vec<_>>()),
        format!("{:?}", (1..5).rev().filter(|n| n % 2 == 0).collect::<Vec<_>>()),
        format!("{:?}", iter::zip(1..4, 7..10).rfold(0, |all, (a, b)| all + a * b)),
    ]
}

fn t_edges() -> Vec<String> {
    let none: [i32; 0] = [];
    vec![
        format!("{:?} {:?}", none.iter().sum::<i32>(), none.iter().max()),
        format!("{:?} {:?}", iter::once(-1).collect::<Vec<_>>(), (-3..-1).collect::<Vec<_>>()),
        format!("{:?}", (0..3).nth(99)),
        format!("{:?}", "日本語".chars().rev().collect::<String>()),
        format!("{:?} {:?}", (0..4).take(0).count(), (0..4).skip(9).count()),
        format!("{:?} {}", iter::repeat_n('z', 0).collect::<Vec<_>>(), iter::zip(1..1, 5..9).count()),
        format!("{} {}", [f64::NAN].into_iter().is_sorted(), [1.0, 0.0, -0.0].into_iter().partial_cmp([1.0, 0.0, 0.0]).is_some()),
        format!("{:?}", {
            let mut it = (0..3).peekable();
            let _ = it.next_back();
            it.collect::<Vec<_>>()
        }),
        format!("{:?}", iter::successors(Some(-2), |n| (*n < 2).then_some(n + 1)).collect::<Vec<_>>()),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_repeat(),
        t_repeat_n(),
        t_repeat_with(),
        t_from_fn(),
        t_free_zip_chain(),
        t_map_filter(),
        t_for_each_inspect(),
        t_skip_take(),
        t_while_scan(),
        t_by_ref(),
        t_cloned_copied(),
        t_cycle_step(),
        t_rev(),
        t_peek(),
        t_peek_if_map(),
        t_fold_reduce(),
        t_find_pos(),
        t_all_any(),
        t_order(),
        t_sorted(),
        t_sum_product(),
        t_sum_option(),
        t_collect(),
        t_from_extend(),
        t_double_ended(),
        t_hand_iter(),
        t_hand_collect(),
        t_adapters_back(),
        t_edges(),
    ]
    .concat()
}
