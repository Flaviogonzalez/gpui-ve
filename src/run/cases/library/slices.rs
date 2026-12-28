use std::array;
use std::borrow::Borrow;
use std::collections::HashSet;
use std::mem::MaybeUninit;
use std::ops::Bound::{Excluded, Included, Unbounded};
use std::slice::{self, GetDisjointMutError};

fn shown<T: std::fmt::Debug>(xs: impl AsRef<[T]>) -> String {
    format!("{:?}", xs.as_ref())
}

fn t_chunks_n() -> Vec<String> {
    let short = [1, 2];
    let many = [1, 2, 3, 4, 5];
    let mut edit = many;
    if let Some(chunk) = edit.first_chunk_mut::<2>() {
        chunk[0] = 10;
    }
    if let Some(chunk) = edit.last_chunk_mut::<2>() {
        chunk[1] = 50;
    }
    let split_first = many.split_first_chunk::<2>();
    let split_last = many.split_last_chunk::<2>();
    let mut again = many;
    if let Some((head, tail)) = again.split_first_chunk_mut::<2>() {
        head[1] = 8;
        tail[0] = 9;
    }
    if let Some((head, tail)) = again.split_last_chunk_mut::<1>() {
        tail[0] = 7;
        head[0] = 6;
    }
    vec![
        format!("{:?} {:?}", short.first_chunk::<3>(), many.first_chunk::<2>()),
        format!("{:?} {:?}", short.last_chunk::<3>(), many.last_chunk::<2>()),
        format!("{split_first:?} {split_last:?}"),
        format!("{:?} {:?}", many.split_first_chunk::<0>(), many.split_last_chunk::<9>()),
        format!("{edit:?} {again:?}"),
    ]
}

fn t_swap_reverse() -> Vec<String> {
    let mut empty: [i32; 0] = [];
    empty.reverse();
    let mut one = [4];
    one.swap(0, 0);
    one.reverse();
    let mut even = [1, 2, 3, 4];
    even.swap(0, 3);
    even.reverse();
    let mut odd = [-1, 0, 5];
    odd.reverse();
    let mut same = [8, 9];
    same.swap(1, 1);
    vec![
        format!("{empty:?} {one:?}"),
        format!("{even:?}"),
        format!("{odd:?} {same:?}"),
        format!("{:?}", {
            let mut part = [1, 2, 3, 4, 5];
            part[1..4].reverse();
            part
        }),
    ]
}

fn t_iters() -> Vec<String> {
    let data = [4, 5, 6, 7];
    let mut it = data.iter();
    let first = it.next().copied();
    let last = it.next_back().copied();
    let rest = it.as_slice().to_vec();
    let left = it.len();
    let mut owned = data;
    let mut mit = owned.iter_mut();
    if let Some(x) = mit.next() {
        *x += 10;
    }
    let mid = mit.as_slice().to_vec();
    let tail = mit.into_slice();
    tail[0] = 50;
    let mut walk = data.iter();
    let n = walk.len();
    let pair = (walk.next_back().copied(), walk.next().copied());
    vec![
        format!("{first:?} {last:?} {rest:?} {left}"),
        format!("{mid:?} {owned:?}"),
        format!("{n} {pair:?} {:?}", walk.as_slice()),
        format!("{:?}", data.iter().rev().copied().collect::<Vec<_>>()),
        format!("{:?}", <[i32]>::iter(&[]).as_slice()),
    ]
}

fn t_windows() -> Vec<String> {
    let data = [1, 2, 3, 4];
    let empty: [i32; 0] = [];
    vec![
        format!("{:?}", data.windows(2).collect::<Vec<_>>()),
        format!("{:?}", data.windows(4).collect::<Vec<_>>()),
        format!("{:?}", data.windows(5).collect::<Vec<_>>()),
        format!("{:?} {}", empty.windows(1).count(), data.windows(1).len()),
        format!("{:?}", data.array_windows::<2>().map(|w| w[1] - w[0]).collect::<Vec<_>>()),
        format!("{:?}", data.array_windows::<3>().collect::<Vec<_>>()),
        format!("{} {}", data.array_windows::<4>().count(), data.array_windows::<5>().count()),
        format!("{:?}", data.windows(2).rev().collect::<Vec<_>>()),
    ]
}

fn t_chunks_exact() -> Vec<String> {
    let data = [1, 2, 3, 4, 5];
    let mut iter = data.chunks_exact(2);
    let first = iter.next().map(|c| c.to_vec());
    let rem = iter.remainder().to_vec();
    let rest: Vec<_> = iter.map(|c| c.to_vec()).collect();
    let mut edit = data;
    let leftover = {
        let mut exact = edit.chunks_exact_mut(2);
        for pair in &mut exact {
            pair.swap(0, 1);
        }
        exact.into_remainder().to_vec()
    };
    vec![
        format!("{first:?} {rem:?} {rest:?}"),
        format!("{:?} {:?}", data.chunks_exact(5).remainder(), data.chunks_exact(6).count()),
        format!("{edit:?} {leftover:?}"),
        format!("{}", data.chunks_exact(2).len()),
    ]
}

fn t_rchunks() -> Vec<String> {
    let data = [1, 2, 3, 4, 5];
    let mut edit = data;
    for chunk in edit.rchunks_mut(2) {
        chunk[chunk.len() - 1] += 100;
    }
    let mut exact = data.rchunks_exact(2);
    let rem = exact.remainder().to_vec();
    let first = exact.next().map(|c| c.to_vec());
    let mut owned = data;
    let tail = {
        let mut it = owned.rchunks_exact_mut(2);
        if let Some(chunk) = it.next() {
            chunk[0] = 0;
        }
        it.into_remainder().to_vec()
    };
    vec![
        format!("{:?}", data.rchunks(2).collect::<Vec<_>>()),
        format!("{:?}", data.rchunks(5).collect::<Vec<_>>()),
        format!("{edit:?}"),
        format!("{rem:?} {first:?} {:?}", exact.collect::<Vec<_>>()),
        format!("{owned:?} {tail:?}"),
        format!("{:?}", data.rchunks_exact(3).remainder()),
    ]
}

fn t_as_chunks() -> Vec<String> {
    let data = [1, 2, 3, 4, 5];
    let (chunks, rem) = data.as_chunks::<2>();
    let (front, rchunks) = data.as_rchunks::<2>();
    let mut edit = data;
    {
        let (parts, rest) = edit.as_chunks_mut::<2>();
        parts[0][0] = 10;
        rest[0] = 50;
    }
    {
        let (head, parts) = edit.as_rchunks_mut::<2>();
        head[0] += 1;
        parts[1][1] = 40;
    }
    let nested = [[1, 2], [3, 4], [5, 6]];
    let mut flat = nested;
    flat.as_flattened_mut()[2] = 30;
    vec![
        format!("{chunks:?} {rem:?}"),
        format!("{front:?} {rchunks:?}"),
        format!("{edit:?}"),
        format!("{:?} {:?}", nested.as_flattened(), flat),
        format!("{:?} {:?}", <[[i32; 0]]>::as_flattened(&[[], []]), <[[i32; 3]]>::as_flattened(&[])),
        format!("{:?}", data.as_chunks::<5>()),
    ]
}

fn t_chunk_by() -> Vec<String> {
    let data = [1, 1, 2, 2, 2, 3, 1];
    let empty: [i32; 0] = [];
    let mut edit = data;
    for group in edit.chunk_by_mut(|a, b| a == b) {
        group[0] *= 10;
    }
    vec![
        format!("{:?}", data.chunk_by(|a, b| a == b).collect::<Vec<_>>()),
        format!("{:?}", data.chunk_by(|a, b| a <= b).map(|g| g.len()).collect::<Vec<_>>()),
        format!("{:?}", empty.chunk_by(|_, _| true).count()),
        format!("{:?}", [9].chunk_by(|a, b| a == b).collect::<Vec<_>>()),
        format!("{edit:?}"),
        format!("{:?}", data.chunk_by(|_, _| false).count()),
    ]
}

fn t_split() -> Vec<String> {
    let data = [1, 0, 2, 0, 0, 3];
    let mut edit = data;
    for part in edit.split_mut(|x| *x == 0) {
        if let Some(first) = part.first_mut() {
            *first += 10;
        }
    }
    let mut incl = [1, 2, 0, 3, 0];
    for part in incl.split_inclusive_mut(|x| *x == 0) {
        if let Some(last) = part.last_mut() {
            *last += 100;
        }
    }
    vec![
        format!("{:?}", data.split(|x| *x == 0).collect::<Vec<_>>()),
        format!("{:?}", [0, 1, 0].split(|x| *x == 0).collect::<Vec<_>>()),
        format!("{:?}", <[i32]>::split(&[], |x| *x == 0).collect::<Vec<_>>()),
        format!("{:?}", data.split_inclusive(|x| *x == 0).collect::<Vec<_>>()),
        format!("{edit:?}"),
        format!("{incl:?}"),
        format!("{:?}", [1, 2, 3].split(|x| *x == 9).collect::<Vec<_>>()),
    ]
}

fn t_rsplit_n() -> Vec<String> {
    let data = [1, 0, 2, 0, 3, 0];
    let mut edit = data;
    for part in edit.rsplit_mut(|x| *x == 0) {
        if let Some(v) = part.first_mut() {
            *v += 5;
        }
    }
    let mut nmut = [4, 0, 5, 0, 6];
    for part in nmut.splitn_mut(2, |x| *x == 0) {
        if !part.is_empty() {
            part[0] *= 2;
        }
    }
    let mut rnmut = [7, 0, 8, 0, 9];
    for part in rnmut.rsplitn_mut(2, |x| *x == 0) {
        if !part.is_empty() {
            part[0] *= 3;
        }
    }
    vec![
        format!("{:?}", data.rsplit(|x| *x == 0).collect::<Vec<_>>()),
        format!("{:?}", data.splitn(3, |x| *x == 0).collect::<Vec<_>>()),
        format!("{:?}", data.rsplitn(3, |x| *x == 0).collect::<Vec<_>>()),
        format!("{:?}", data.splitn(0, |x| *x == 0).collect::<Vec<_>>()),
        format!("{edit:?}"),
        format!("{nmut:?} {rnmut:?}"),
        format!("{:?}", data.splitn(1, |x| *x == 0).collect::<Vec<_>>()),
    ]
}

fn t_split_once() -> Vec<String> {
    let data = [1, 2, 3, 2, 4];
    vec![
        format!("{:?}", data.split_once(|x| *x == 2)),
        format!("{:?}", data.rsplit_once(|x| *x == 2)),
        format!("{:?}", data.split_once(|x| *x == 0)),
        format!("{:?}", data.rsplit_once(|x| *x == 1)),
        format!("{:?}", <[i32]>::split_once(&[], |_| true)),
        format!("{:?}", [5].split_once(|x| *x == 5)),
        format!("{:?}", [1, 2, 2].rsplit_once(|x| *x == 2)),
    ]
}

fn t_contains() -> Vec<String> {
    let data = [1, 2, 3, 2];
    let empty: [i32; 0] = [];
    vec![
        format!("{} {} {}", data.contains(&2), data.contains(&9), empty.contains(&1)),
        format!("{} {} {}", data.starts_with(&[1, 2]), data.starts_with(&[]), data.starts_with(&[1, 2, 3, 2, 0])),
        format!("{} {} {}", data.ends_with(&[3, 2]), data.ends_with(&[]), data.ends_with(&[2, 3])),
        format!("{} {}", empty.starts_with(&[]), empty.ends_with(&[1])),
        format!("{} {}", [7].starts_with(&[7]), [7].ends_with(&[7])),
    ]
}

fn t_strip() -> Vec<String> {
    let data = [1, 2, 3, 4, 5];
    vec![
        format!("{:?} {:?}", data.strip_prefix(&[1, 2]), data.strip_prefix(&[2])),
        format!("{:?} {:?}", data.strip_suffix(&[4, 5]), data.strip_suffix(&[5, 4])),
        format!("{:?} {:?}", data.strip_prefix(&[] as &[i32]), data.strip_suffix(&[1, 2, 3, 4, 5])),
        format!("{:?} {:?}", data.strip_circumfix(&[1], &[5]), data.strip_circumfix(&[1, 2], &[4, 5])),
        format!("{:?} {:?}", data.strip_circumfix(&[9], &[5]), data.strip_circumfix(&[1, 2, 3], &[3, 4, 5])),
        format!("{:?} {:?}", data.trim_prefix(&[1, 2]), data.trim_prefix(&[9])),
        format!("{:?} {:?}", data.trim_suffix(&[4, 5]), data.trim_suffix(&[1, 2, 3, 4, 5])),
        format!("{:?} {:?}", data.strip_prefix(&[1, 2, 3, 4, 5]), data.trim_prefix(&[] as &[i32])),
    ]
}

fn t_search() -> Vec<String> {
    let data = [1, 3, 5, 7, 9];
    let empty: [i32; 0] = [];
    let words = ["ant", "bee", "cat", "dog"];
    vec![
        format!("{:?} {:?} {:?}", data.binary_search(&5), data.binary_search(&4), data.binary_search(&0)),
        format!("{:?} {:?}", data.binary_search(&10), empty.binary_search(&1)),
        format!("{:?} {:?}", data.binary_search_by(|x| x.cmp(&7)), data.binary_search_by(|x| 7.cmp(x))),
        format!("{:?} {:?}", words.binary_search_by_key(&3, |w| w.len()), words.binary_search_by_key(&2, |w| w.len())),
        format!("{}", data.partition_point(|x| *x < 6)),
        format!("{} {} {}", data.partition_point(|_| false), data.partition_point(|_| true), empty.partition_point(|_| true)),
    ]
}

fn t_sort() -> Vec<String> {
    let mut nums = [3, -1, 2, -1, 0];
    nums.sort();
    let mut by = [3.5, -0.5, 1.0, f64::NAN];
    by.sort_by(|a, b| a.total_cmp(b));
    let mut words = ["pear", "a", "fig", "kiwi"];
    words.sort_by_key(|w| w.len());
    let mut cached = ["zz", "a", "mmm", "bb"];
    cached.sort_by_cached_key(|w| w.len());
    let mut stable = [(1, 'b'), (0, 'a'), (1, 'c'), (0, 'd')];
    stable.sort_by_key(|it| it.0);
    vec![
        format!("{nums:?}"),
        format!("{by:?}"),
        format!("{words:?}"),
        format!("{cached:?}"),
        format!("{stable:?}"),
        format!("{:?}", {
            let mut empty: [i32; 0] = [];
            empty.sort();
            empty
        }),
    ]
}

fn t_sort_unstable() -> Vec<String> {
    let mut nums = [4, 1, 3, 2];
    nums.sort_unstable();
    let mut by = [9, -2, 5, 0];
    by.sort_unstable_by(|a, b| b.cmp(a));
    let mut words = ["pear", "a", "fig"];
    words.sort_unstable_by_key(|w| w.len());
    let mut one = [8];
    one.sort_unstable();
    vec![
        format!("{nums:?}"),
        format!("{by:?}"),
        format!("{words:?}"),
        format!("{one:?}"),
        format!("{:?}", {
            let mut empty: [u8; 0] = [];
            empty.sort_unstable();
            empty
        }),
    ]
}

fn t_select() -> Vec<String> {
    let mut a = [9, 1, 8, 2, 7, 3];
    let pivot = {
        let (left, mid, right) = a.select_nth_unstable(2);
        (*mid, left.iter().all(|x| *x <= *mid), right.iter().all(|x| *x >= *mid), left.len(), right.len())
    };
    let mut b = [9, 1, 8, 2, 7];
    let by = {
        let (_, mid, _) = b.select_nth_unstable_by(1, |x, y| y.cmp(x));
        *mid
    };
    let mut words = ["pear", "a", "fig", "kiwi"];
    let key = {
        let (_, mid, _) = words.select_nth_unstable_by_key(2, |w| w.len());
        *mid
    };
    let mut one = [4];
    let only = *one.select_nth_unstable(0).1;
    vec![
        format!("{pivot:?}"),
        format!("{by} {key} {only}"),
        format!("{}", a[2]),
        format!("{}", b.iter().filter(|x| **x > by).count()),
    ]
}

fn t_is_sorted() -> Vec<String> {
    vec![
        format!("{} {} {}", [1, 2, 2, 3].is_sorted(), [1, 3, 2].is_sorted(), <[i32]>::is_sorted(&[])),
        format!("{} {}", [1].is_sorted(), [2, 1].is_sorted()),
        format!("{} {}", [3, 2, 1].is_sorted_by(|a, b| a >= b), [1, 2, 3].is_sorted_by(|a, b| a >= b)),
        format!("{} {}", ["a", "bb", "ccc"].is_sorted_by_key(|w| w.len()), ["aa", "b"].is_sorted_by_key(|w| w.len())),
        format!("{} {}", [1.0, 2.0].is_sorted(), [1.0, f64::NAN].is_sorted()),
        format!("{}", [-3, -1, 0].is_sorted()),
    ]
}

fn t_rotate() -> Vec<String> {
    let mut empty: [i32; 0] = [];
    empty.rotate_left(0);
    empty.rotate_right(0);
    let mut one = [5];
    one.rotate_left(1);
    let mut left = [1, 2, 3, 4, 5];
    left.rotate_left(2);
    let mut right = [1, 2, 3, 4, 5];
    right.rotate_right(2);
    let mut full = [1, 2, 3];
    full.rotate_left(3);
    let mut zero = [1, 2, 3];
    zero.rotate_right(0);
    let mut part = ['a', 'b', 'c', 'd', 'e'];
    part[1..4].rotate_left(1);
    vec![
        format!("{empty:?} {one:?}"),
        format!("{left:?} {right:?}"),
        format!("{full:?} {zero:?}"),
        format!("{part:?}"),
    ]
}

fn t_fill() -> Vec<String> {
    let mut empty: [i32; 0] = [];
    empty.fill(1);
    let mut nums = [0; 4];
    nums.fill(7);
    let mut words = [String::new(), String::new()];
    words.fill("hi".into());
    let mut step = [0; 5];
    let mut n = 0;
    step.fill_with(|| {
        n += 1;
        n * n
    });
    let mut one = [0];
    one.fill_with(|| 3);
    vec![
        format!("{empty:?} {nums:?}"),
        format!("{words:?}"),
        format!("{step:?} {one:?}"),
        format!("{:?}", {
            let mut part = [1, 2, 3, 4];
            part[1..3].fill(9);
            part
        }),
    ]
}

fn t_copy() -> Vec<String> {
    let mut copy = [0; 3];
    copy.copy_from_slice(&[4, 5, 6]);
    let mut clone = [String::from("a"), String::from("b")];
    clone.clone_from_slice(&[String::from("x"), String::from("y")]);
    let mut within = [1, 2, 3, 4, 5];
    within.copy_within(..2, 2);
    let mut back = [1, 2, 3, 4, 5];
    back.copy_within(2.., 0);
    let mut same = [9, 8, 7];
    same.copy_within(0..2, 0);
    vec![
        format!("{copy:?}"),
        format!("{clone:?}"),
        format!("{within:?}"),
        format!("{back:?} {same:?}"),
        format!("{:?}", {
            let mut z = [1, 2, 3];
            z.copy_within(1..1, 0);
            z
        }),
    ]
}

fn t_swap_slices() -> Vec<String> {
    let mut a = [1, 2, 3];
    let mut b = [7, 8, 9];
    a.swap_with_slice(&mut b);
    let mut empty_a: [i32; 0] = [];
    let mut empty_b: [i32; 0] = [];
    empty_a.swap_with_slice(&mut empty_b);
    let mut left = [1, 2, 3, 4];
    {
        let (head, tail) = left.split_at_mut(2);
        head.swap_with_slice(tail);
    }
    vec![
        format!("{a:?} {b:?}"),
        format!("{empty_a:?} {empty_b:?}"),
        format!("{left:?}"),
        format!("{:?}", {
            let mut one_a = [1];
            let mut one_b = [2];
            one_a.swap_with_slice(&mut one_b);
            (one_a, one_b)
        }),
    ]
}

fn t_ptrs() -> Vec<String> {
    let data = [1, 2, 3];
    let empty: [i32; 0] = [];
    let range = data.as_ptr_range();
    let empty_range = empty.as_ptr_range();
    let mut edit = data;
    let mut_range = edit.as_mut_ptr_range();
    vec![
        format!("{} {}", range.start == data.as_ptr(), range.end == data.as_ptr().wrapping_add(data.len())),
        format!("{}", empty_range.start == empty_range.end),
        format!("{} {}", mut_range.start == edit.as_mut_ptr(), mut_range.end == edit.as_mut_ptr().wrapping_add(edit.len())),
        format!("{}", data.as_ptr() == data.as_ptr()),
        format!("{}", edit.as_mut_ptr() as *const i32 == edit.as_ptr()),
    ]
}

fn t_ascii() -> Vec<String> {
    let plain = b"AbC";
    let mixed = b"A\xffb";
    let mut up = *b"aB\xff";
    up.make_ascii_uppercase();
    let mut low = *b"aB\xff";
    low.make_ascii_lowercase();
    let spaced = b" \tHi\n ";
    vec![
        format!("{} {} {}", plain.is_ascii(), mixed.is_ascii(), b"".is_ascii()),
        format!("{} {} {}", plain.eq_ignore_ascii_case(b"abc"), mixed.eq_ignore_ascii_case(b"a\xffb"), b"a".eq_ignore_ascii_case(b"ab")),
        format!("{up:?} {low:?}"),
        format!("{:?} {:?}", plain.to_ascii_uppercase(), mixed.to_ascii_lowercase()),
        format!("{:?}", mixed.escape_ascii().collect::<Vec<_>>()),
        format!("{}", mixed.escape_ascii().rev().map(|b| b as char).collect::<String>()),
        format!("{:?} {:?} {:?}", spaced.trim_ascii_start(), spaced.trim_ascii_end(), spaced.trim_ascii()),
        format!("{:?} {:?}", b"   ".trim_ascii(), b"\xff ".trim_ascii()),
    ]
}

fn t_from() -> Vec<String> {
    let value = 12;
    let mut other = 3;
    let one = slice::from_ref(&value);
    let one_mut = slice::from_mut(&mut other);
    one_mut[0] += 4;
    let array_one = array::from_ref(&value);
    let mut n = 8;
    array::from_mut(&mut n)[0] *= 2;
    vec![
        format!("{one:?} {}", one.len()),
        format!("{other}"),
        format!("{array_one:?} {n}"),
        format!("{:?}", slice::from_ref(&"hola")),
        format!("{:?}", <&[i32]>::default()),
    ]
}

fn t_array_map() -> Vec<String> {
    let nums = [1, 2, 3];
    let mapped = nums.map(|x| x * 10);
    let words = ["Ferris", "♥", "Rust"];
    let lens = words.map(str::len);
    let refs = words.each_ref().map(|w| w.is_ascii());
    let mut floats = [3.1, 2.7, -1.0];
    {
        let slots = floats.each_mut();
        *slots[0] = 0.0;
        *slots[2] = 1.0;
    }
    let mut owned = [1, 2, 3];
    owned.as_mut_slice()[1] = 9;
    vec![
        format!("{mapped:?} {lens:?}"),
        format!("{refs:?} {}", words.len()),
        format!("{floats:?}"),
        format!("{:?} {owned:?}", owned.as_slice()),
        format!("{:?}", <[i32; 0]>::map([], |x| x + 1)),
        format!("{:?}", ["ab", "c"].each_ref()),
    ]
}

fn t_array_new() -> Vec<String> {
    let squares = array::from_fn::<_, 4, _>(|i| i * i);
    let empty = array::from_fn::<i32, 0, _>(|_| 1);
    let repeated = array::repeat::<_, 3>("ha".to_string());
    let zeros: [i32; 3] = Default::default();
    let none: [i32; 0] = Default::default();
    let texts: [String; 2] = Default::default();
    let big: [u8; 32] = Default::default();
    vec![
        format!("{squares:?} {empty:?}"),
        format!("{repeated:?}"),
        format!("{zeros:?} {none:?} {texts:?}"),
        format!("{} {}", big.len(), big[31]),
        format!("{:?}", array::repeat::<i32, 0>(5)),
        format!("{:?}", array::from_fn::<_, 1, _>(|i| i + 7)),
    ]
}

fn t_array_iter() -> Vec<String> {
    let mut it = [1, 2, 3, 4].into_iter();
    let first = it.next();
    let last = it.next_back();
    let rest = it.as_slice().to_vec();
    it.as_mut_slice()[0] = 20;
    let leftover: Vec<_> = it.collect();
    let empty: std::array::IntoIter<i32, 3> = Default::default();
    let by_ref: Vec<_> = (&[8, 9]).into_iter().copied().collect();
    let mut owned = [5, 6];
    for slot in &mut owned {
        *slot += 1;
    }
    vec![
        format!("{first:?} {last:?} {rest:?} {leftover:?}"),
        format!("{} {:?}", empty.len(), empty.as_slice()),
        format!("{by_ref:?} {owned:?}"),
        format!("{:?}", [10, 11, 12].into_iter().rev().collect::<Vec<_>>()),
        format!("{:?}", <[i32; 0]>::into_iter([]).as_slice()),
    ]
}

fn t_array_conv() -> Vec<String> {
    let ok = <[i32; 2]>::try_from(&[1, 2][..]);
    let short = <[i32; 3]>::try_from(&[1, 2][..]);
    let long = <[i32; 1]>::try_from(&[1, 2][..]);
    let as_ref = <&[i32; 2]>::try_from(&[4, 5][..]);
    let mut data = [7, 8, 9];
    if let Ok(array) = <&mut [i32; 2]>::try_from(&mut data[..2]) {
        array[0] = 70;
    }
    let from_array = Vec::from([1, 2, 3]);
    let from_ref = Vec::from(&[4, 5]);
    let boxed: Box<[i32]> = Box::from([6, 7]);
    vec![
        format!("{ok:?}"),
        format!("{:?} {}", short.as_ref().err(), short.unwrap_err()),
        format!("{:?}", long.err()),
        format!("{as_ref:?} {data:?}"),
        format!("{from_array:?} {from_ref:?} {boxed:?}"),
        format!("{:?}", <[i32; 0]>::try_from(&[] as &[i32])),
    ]
}

fn t_uninit() -> Vec<String> {
    let mut copy_buf = [MaybeUninit::<i32>::uninit(); 3];
    let copied = copy_buf.write_copy_of_slice(&[7, 8, 9]).to_vec();
    let mut clone_buf = [MaybeUninit::<String>::uninit(), MaybeUninit::uninit()];
    let cloned = clone_buf.write_clone_of_slice(&[String::from("a"), String::from("ñ")]).to_vec();
    let mut empty = [MaybeUninit::<u8>::uninit(); 0];
    let none = empty.write_copy_of_slice(&[]).len();
    vec![
        format!("{copied:?}"),
        format!("{cloned:?}"),
        format!("{none}"),
        format!("{:?}", copy_buf.write_copy_of_slice(&[1, 1, 1])),
    ]
}

fn t_zst_and_edges() -> Vec<String> {
    let zst = [(), (), ()];
    let mut rev = zst;
    rev.reverse();
    let empty_windows = zst.windows(4).count();
    let neg = [-8, -1, 0, 3];
    vec![
        format!("{} {:?} {}", zst.len(), zst.first(), zst.chunks(2).count()),
        format!("{rev:?} {empty_windows}"),
        format!("{:?} {}", zst.split_at(1).1.len(), zst.contains(&())),
        format!("{:?} {:?}", neg.binary_search(&-1), neg.iter().copied().min()),
        format!("{:?}", {
            let mut xs = neg;
            xs.sort();
            xs
        }),
        format!("{} {}", "αβ".as_bytes().is_ascii(), "αβ".as_bytes().len()),
    ]
}

fn t_iter_clone() -> Vec<String> {
    let data = [1, 2, 3, 4];
    let mut chunks = data.chunks(2);
    let cloned = chunks.clone();
    let first = chunks.next().map(|c| c.to_vec());
    let windows = data.windows(2);
    let split = data.split(|x| *x == 3);
    vec![
        format!("{first:?} {:?}", cloned.map(|c| c.to_vec()).collect::<Vec<_>>()),
        format!("{:?}", windows.clone().collect::<Vec<_>>()),
        format!("{:?}", split.clone().collect::<Vec<_>>()),
        format!("{} {}", data.chunks(2).len(), data.windows(3).len()),
        format!("{:?}", data.iter().cloned().collect::<Vec<_>>()),
        format!("{:?}", data.chunks_exact(2).clone().remainder()),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_chunks_n(),
        t_swap_reverse(),
        t_iters(),
        t_windows(),
        t_chunks_exact(),
        t_rchunks(),
        t_as_chunks(),
        t_chunk_by(),
        t_split(),
        t_rsplit_n(),
        t_split_once(),
        t_contains(),
        t_strip(),
        t_search(),
        t_sort(),
        t_sort_unstable(),
        t_select(),
        t_is_sorted(),
        t_rotate(),
        t_fill(),
        t_copy(),
        t_swap_slices(),
        t_ptrs(),
        t_ascii(),
        t_from(),
        t_array_map(),
        t_array_new(),
        t_array_iter(),
        t_array_conv(),
        t_uninit(),
        t_zst_and_edges(),
        t_iter_clone(),
    ]
    .concat()
}
