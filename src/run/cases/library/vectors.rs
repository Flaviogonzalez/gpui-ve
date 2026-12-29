use std::alloc::Global;
use std::any::Any;
use std::ascii;
use std::borrow::{Borrow, Cow};
use std::collections::{BTreeSet, BinaryHeap, VecDeque};
use std::error::Error;
use std::ffi::{CStr, CString, OsStr};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::vec::IntoIter;

fn t_drain() -> Vec<String> {
    let mut mid = vec![1, 2, 3, 4, 5];
    let cut: Vec<_> = mid.drain(1..4).collect();
    let mut all = vec!['a', 'ñ', '火'];
    let gone: Vec<_> = all.drain(..).collect();
    let mut one = vec![9];
    let only: Vec<_> = one.drain(0..1).collect();
    let mut empty: Vec<i32> = Vec::new();
    let none: Vec<_> = empty.drain(..).collect();
    let mut zst = vec![(), (), ()];
    let zs: Vec<_> = zst.drain(1..2).collect();
    vec![
        format!("{cut:?} {mid:?}"),
        format!("{gone:?} {all:?}"),
        format!("{only:?} {one:?}"),
        format!("{none:?} {empty:?}"),
        format!("{zs:?} {}", zst.len()),
        format!("{:?}", {
            let mut v = vec![10, 20, 30, 40];
            v.drain(2..);
            v
        }),
    ]
}

fn t_drain_drop() -> Vec<String> {
    let mut a = vec![1, 2, 3, 4, 5];
    let taken = {
        let mut d = a.drain(1..4);
        (d.next(), d.next_back(), d.as_slice().to_vec())
    };
    let mut b = vec!["x", "y", "z"];
    {
        b.drain(..);
    }
    let mut c = vec![8, 9];
    {
        let mut d = c.drain(1..1);
        let _ = d.next();
    }
    vec![
        format!("{taken:?} {a:?}"),
        format!("{b:?}"),
        format!("{c:?}"),
        format!("{:?}", {
            let mut v = vec![1, 2, 3];
            drop(v.drain(0..0));
            v
        }),
        format!("{:?}", {
            let mut v = vec![4, 5, 6];
            drop(v.drain(3..));
            v
        }),
    ]
}

fn t_splice() -> Vec<String> {
    let mut a = vec![1, 2, 3, 4];
    let old: Vec<_> = a.splice(1..3, [9, 8, 7]).collect();
    let mut b = vec![1, 5];
    b.splice(1..1, [2, 3, 4]);
    let mut c = vec![1, 2, 3];
    let drained: Vec<_> = c.splice(.., []).collect();
    let mut d = vec!['a', 'b', 'c'];
    let ends: Vec<_> = d.splice(0..0, ['ñ']).collect();
    vec![
        format!("{old:?} {a:?}"),
        format!("{b:?}"),
        format!("{drained:?} {c:?}"),
        format!("{ends:?} {d:?}"),
        format!("{:?}", {
            let mut v = vec![1, 2, 3, 4];
            let got: Vec<_> = v.splice(2.., [8, 9]).collect();
            (got, v)
        }),
        format!("{:?}", {
            let mut v = vec![1];
            let got: Vec<_> = v.splice(.., [2, 3]).collect();
            (got, v)
        }),
    ]
}

fn t_dedup() -> Vec<String> {
    let mut a = vec![1, 2, 2, 3, 2];
    a.dedup();
    let mut b: Vec<i32> = Vec::new();
    b.dedup();
    let mut c = vec![7];
    c.dedup();
    let mut d = vec![1, 1, 1, 1];
    d.dedup();
    let mut e = vec![f64::NAN, f64::NAN, 1.0, 1.0, f64::NAN];
    e.dedup();
    let mut f = vec!["ñ", "ñ", "火", "火", "ñ"];
    f.dedup();
    vec![
        format!("{a:?}"),
        format!("{b:?} {c:?} {d:?}"),
        format!("{e:?}"),
        format!("{f:?}"),
        format!("{:?}", {
            let mut v = vec![1, 2, 3];
            v.dedup();
            v
        }),
        format!("{:?}", {
            let mut v = vec![(), (), ()];
            v.dedup();
            v.len()
        }),
    ]
}

fn t_dedup_by() -> Vec<String> {
    let mut a = vec![10, 20, 21, 30, 20];
    a.dedup_by_key(|i| *i / 10);
    let mut b = vec!["foo", "bar", "Bar", "baz", "bar"];
    b.dedup_by(|x, p| x.eq_ignore_ascii_case(p));
    let mut c = vec![1..2, 2..4, 2..5, 8..9];
    c.sort_unstable_by(|p, x| p.start.cmp(&x.start).then(p.end.cmp(&x.end)));
    c.dedup_by(|x, p| {
        if p.end >= x.start {
            p.end = p.end.max(x.end);
            true
        } else {
            false
        }
    });
    let mut d: Vec<i32> = Vec::new();
    d.dedup_by_key(|i| *i);
    let mut e = vec![-1, -1, 0, 0, -1];
    e.dedup_by(|x, p| x == p);
    vec![
        format!("{a:?}"),
        format!("{b:?}"),
        format!("{c:?}"),
        format!("{d:?} {e:?}"),
        format!("{:?}", {
            let mut v = vec!["aa", "b", "cc", "d"];
            v.dedup_by_key(|s| s.len());
            v
        }),
        format!("{:?}", {
            let mut v = vec![1];
            v.dedup_by(|_, _| true);
            v
        }),
    ]
}

fn t_retain() -> Vec<String> {
    let mut a = vec![1, 2, 3, 4, 5];
    a.retain(|x| x % 2 == 1);
    let mut b: Vec<i32> = Vec::new();
    b.retain(|_| true);
    let mut c = vec![1, 2, 3];
    c.retain(|_| false);
    let mut d = vec!["ñ", "ab", "火", ""];
    d.retain(|s| !s.is_empty() && s.chars().count() == 1);
    let mut e = vec![1, 2, 3, 4, 5];
    let keep = [false, true, true, false, true];
    let mut flags = keep.iter();
    e.retain(|_| *flags.next().unwrap());
    vec![
        format!("{a:?}"),
        format!("{b:?} {c:?}"),
        format!("{d:?}"),
        format!("{e:?}"),
        format!("{:?}", {
            let mut v = vec![9];
            v.retain(|x| *x > 0);
            v
        }),
        format!("{:?}", {
            let mut v = vec![1, 1, 2];
            v.retain(|x| *x != 1);
            v
        }),
    ]
}

fn t_extract_if() -> Vec<String> {
    let mut a = vec![1, 2, 3, 4, 5, 6];
    let evens: Vec<_> = a.extract_if(.., |x| *x % 2 == 0).collect();
    let mut b = vec![0, 0, 0, 0, 0, 0, 0, 1, 2, 1, 2, 1, 2];
    let ones: Vec<_> = b.extract_if(7.., |x| *x == 1).collect();
    let mut c: Vec<i32> = Vec::new();
    let none: Vec<_> = c.extract_if(.., |_| true).collect();
    let mut d = vec![1, 2, 3];
    let kept: Vec<_> = d.extract_if(.., |_| false).collect();
    vec![
        format!("{evens:?} {a:?}"),
        format!("{ones:?} {b:?}"),
        format!("{none:?} {c:?}"),
        format!("{kept:?} {d:?}"),
        format!("{:?}", {
            let mut v = vec![1, 2, 3, 4];
            let got: Vec<_> = v.extract_if(1..3, |x| {
                *x += 10;
                *x > 12
            }).collect();
            (got, v)
        }),
        format!("{:?}", {
            let mut v = vec!["a", "ñ", "bc", "火"];
            let got: Vec<_> = v.extract_if(.., |s| s.chars().count() == 1).collect();
            (got, v)
        }),
    ]
}

fn t_extract_if_drop() -> Vec<String> {
    let mut a = vec![1, 2, 3, 4, 5];
    let first = {
        let mut it = a.extract_if(.., |x| *x % 2 == 0);
        it.next()
    };
    let mut b = vec![1, 2, 3];
    {
        b.extract_if(.., |_| true);
    }
    let mut c = vec![9];
    let one = {
        let mut it = c.extract_if(.., |_| true);
        (it.next(), it.next())
    };
    vec![
        format!("{first:?} {a:?}"),
        format!("{b:?}"),
        format!("{one:?} {c:?}"),
        format!("{:?}", {
            let mut v = vec![1, 2, 3, 4];
            let mut it = v.extract_if(1.., |x| *x == 3);
            let got = it.next();
            drop(it);
            (got, v)
        }),
        format!("{:?}", {
            let mut v = vec![2, 4, 6];
            drop(v.extract_if(.., |x| *x == 4));
            v
        }),
    ]
}

fn t_split_off() -> Vec<String> {
    let mut a = vec!['a', 'b', 'c'];
    let tail = a.split_off(1);
    let mut b = vec![1, 2, 3];
    let all = b.split_off(0);
    let mut c = vec![1, 2, 3];
    let none = c.split_off(3);
    let mut d: Vec<i32> = Vec::new();
    let empty = d.split_off(0);
    let mut e = vec!["ñ", "火", "a"];
    let last = e.split_off(2);
    vec![
        format!("{a:?} {tail:?}"),
        format!("{b:?} {all:?}"),
        format!("{c:?} {none:?}"),
        format!("{d:?} {empty:?}"),
        format!("{e:?} {last:?}"),
        format!("{:?}", {
            let mut v = vec![9];
            let t = v.split_off(1);
            (v, t)
        }),
    ]
}

fn t_into_iter_mut() -> Vec<String> {
    let mut it = vec!['a', 'b', 'c'].into_iter();
    it.as_mut_slice()[2] = 'z';
    let after = it.as_slice().to_vec();
    let taken: Vec<_> = it.collect();
    let mut nums = vec![1, 2, 3, 4].into_iter();
    nums.next();
    for x in nums.as_mut_slice() {
        *x *= 10;
    }
    vec![
        format!("{after:?} {taken:?}"),
        format!("{:?}", nums.collect::<Vec<_>>()),
        format!("{:?}", {
            let mut it = vec![5].into_iter();
            it.as_mut_slice()[0] = 9;
            it.as_slice().to_vec()
        }),
        format!("{:?}", {
            let mut it: IntoIter<i32> = Default::default();
            it.as_mut_slice().to_vec()
        }),
        format!("{:?}", {
            let v = vec![1, 2];
            let r: Vec<_> = (&v).into_iter().copied().collect();
            r
        }),
        format!("{:?}", {
            let mut v = vec![1, 2, 3];
            for x in &mut v {
                *x += 1;
            }
            v
        }),
    ]
}

fn t_from_iter() -> Vec<String> {
    let a = Vec::from_iter([1, 2, 3]);
    let b: Vec<_> = (0..0).collect();
    let c: Vec<char> = "añ火".chars().collect();
    let d: Vec<_> = std::iter::once(9).chain(std::iter::empty()).collect();
    let ok: Result<Vec<i32>, _> = ["1", "2", "-3"].into_iter().map(str::parse).collect();
    let bad: Result<Vec<i32>, _> = ["1", "x"].into_iter().map(str::parse).collect();
    let some: Option<Vec<u32>> = "12".chars().map(|c| c.to_digit(10)).collect();
    let none: Option<Vec<u32>> = "1a".chars().map(|c| c.to_digit(10)).collect();
    vec![
        format!("{a:?} {b:?} {c:?} {d:?}"),
        format!("{ok:?} {}", bad.is_err()),
        format!("{some:?} {none:?}"),
        format!("{:?}", Vec::<i32>::from_iter(std::iter::empty())),
        format!("{:?}", (1..=1).collect::<Vec<_>>()),
        format!("{:?}", ["ñ", "火"].into_iter().collect::<Vec<_>>()),
    ]
}

fn t_extend() -> Vec<String> {
    let mut a = vec![1];
    a.extend([2, 3]);
    a.extend(std::iter::empty::<i32>());
    let mut b = vec!['a'];
    b.extend(['ñ', '火']);
    let mut c: Vec<i32> = Vec::new();
    c.extend([7]);
    let mut d = vec![1, 2];
    d.extend(&[3, 4]);
    d.extend([5, 6].iter());
    vec![
        format!("{a:?}"),
        format!("{b:?} {c:?}"),
        format!("{d:?}"),
        format!("{:?}", {
            let mut v = vec![()];
            v.extend([(), ()]);
            v.len()
        }),
        format!("{:?}", {
            let mut v = Vec::new();
            v.extend(1..=3);
            v
        }),
        format!("{:?}", {
            let mut v = vec!["a".to_string()];
            v.extend(["ñ".to_string()]);
            v
        }),
    ]
}

fn t_extend_from() -> Vec<String> {
    let mut a = vec![1];
    a.extend_from_slice(&[2, 3, 4]);
    a.extend_from_slice(&[]);
    let mut b = vec!['a', 'b', 'c', 'd', 'e'];
    b.extend_from_within(2..);
    let mut c = vec![0, 1, 2, 3, 4];
    c.extend_from_within(..2);
    let mut d = vec!["hello".to_string(), "world".to_string(), "!".to_string()];
    d.extend_from_within(1..=2);
    vec![
        format!("{a:?}"),
        format!("{b:?}"),
        format!("{c:?}"),
        format!("{d:?}"),
        format!("{:?}", {
            let mut v: Vec<i32> = Vec::new();
            v.extend_from_within(..);
            v.extend_from_slice(&[9]);
            v
        }),
        format!("{:?}", {
            let mut v = vec![1];
            v.extend_from_within(0..0);
            v.extend_from_within(..);
            v
        }),
    ]
}

fn t_vec_from() -> Vec<String> {
    let from_arr = Vec::from([1, 2, 3]);
    let from_slice = Vec::from(&[4, 5][..]);
    let mut raw = [6, 7];
    let from_mut = Vec::from(&mut raw[..]);
    let from_arr_ref = Vec::from(&[8, 9, 10]);
    let mut arr = [11, 12];
    let from_arr_mut = Vec::from(&mut arr);
    let from_box = Vec::from(vec![13, 14].into_boxed_slice());
    let owned: Cow<'_, [i32]> = Cow::Owned(vec![15, 16]);
    let borrowed: Cow<'_, [i32]> = Cow::Borrowed(&[15, 16]);
    vec![
        format!("{from_arr:?} {from_slice:?} {from_mut:?}"),
        format!("{from_arr_ref:?} {from_arr_mut:?} {from_box:?}"),
        format!("{:?} {:?}", Vec::from(owned), Vec::from(borrowed)),
        format!("{:?}", Vec::from("añ")),
        format!("{:?}", Vec::from(String::from("火"))),
        format!("{:?}", Vec::from(CString::new("hi").unwrap())),
        format!("{:?}", Vec::from(VecDeque::from([1, 2, 3]))),
        format!("{:?}", Vec::<i32>::from(&[] as &[i32])),
    ]
}

fn t_vec_into() -> Vec<String> {
    let boxed: Box<[i32]> = vec![1, 2, 3].into();
    let slice = vec![4, 5].into_boxed_slice();
    let deque = VecDeque::from(vec![6, 7, 8]);
    let heap = BinaryHeap::from(vec![3, 1, 2]);
    let rc: Rc<[i32]> = vec![9, 10].into();
    let arc: Arc<[i32]> = vec![11].into();
    let cow: Cow<'_, [i32]> = vec![12, 13].into();
    vec![
        format!("{boxed:?} {:?}", slice.into_vec()),
        format!("{deque:?} {:?}", heap.into_sorted_vec()),
        format!("{rc:?} {arc:?} {cow:?}"),
        format!("{:?}", Box::<[u8]>::from(Vec::from("ab"))),
        format!("{:?}", VecDeque::from(Vec::<i32>::new())),
        format!("{:?}", Rc::<[()]>::from(vec![(), ()])),
    ]
}

fn t_vec_try() -> Vec<String> {
    let ok: Result<[i32; 3], _> = vec![1, 2, 3].try_into();
    let empty: Result<[i32; 0], _> = Vec::<i32>::new().try_into();
    let bad: Result<[i32; 4], _> = (0..3).collect::<Vec<_>>().try_into();
    let boxed_ok: Result<Box<[i32; 2]>, _> = vec![8, 9].try_into();
    let boxed_bad: Result<Box<[i32; 1]>, _> = vec![1, 2].try_into();
    let text = String::try_from(vec![b'h', b'i']);
    let bad_utf = String::try_from(vec![0xff]);
    vec![
        format!("{ok:?} {empty:?}"),
        format!("{:?}", bad),
        format!("{boxed_ok:?} {:?}", boxed_bad.as_ref().err().map(|v| v.len())),
        format!("{text:?} {}", bad_utf.is_err()),
        format!("{:?}", <[char; 2]>::try_from(vec!['ñ', '火'])),
        format!("{:?}", <[i32; 1]>::try_from(vec![1, 2])),
    ]
}

fn t_box_new() -> Vec<String> {
    let five = Box::new(5);
    let text = Box::new(String::from("ñ"));
    let unit = Box::new(());
    let nested = Box::new(Some(Box::new(-3)));
    let from_t = Box::from(7);
    vec![
        format!("{five} {text} {unit:?}"),
        format!("{nested:?} {from_t}"),
        format!("{}", *Box::new(1.5)),
        format!("{:?}", *Box::new([1, 2])),
        format!("{}", Box::new(true)),
        format!("{:?}", Box::new(f64::NAN)),
    ]
}

fn t_box_clone() -> Vec<String> {
    let a = Box::new(4);
    let b = a.clone();
    let mut c = Box::new(1);
    c.clone_from(&Box::new(9));
    let empty_slice: Box<[i32]> = Default::default();
    let empty_str: Box<str> = Default::default();
    let n: Box<i32> = Default::default();
    let slice: Box<[i32]> = vec![1, 2].into_boxed_slice();
    vec![
        format!("{a} {b} {}", a == b),
        format!("{c}"),
        format!("{empty_slice:?} {empty_str:?} {n}"),
        format!("{:?}", slice.clone()),
        format!("{}", Box::<str>::from("火").clone()),
        format!("{:?}", Box::new([1, 2, 3]).clone()),
    ]
}

fn t_box_slice() -> Vec<String> {
    let from_slice: Box<[i32]> = Box::from(&[1, 2, 3][..]);
    let mut raw = [4, 5];
    let from_mut: Box<[i32]> = Box::from(&mut raw[..]);
    let from_arr: Box<[i32]> = Box::from([6, 7, 8]);
    let cow: Cow<'_, [i32]> = Cow::Borrowed(&[9, 10]);
    let from_cow: Box<[i32]> = Box::from(cow);
    let mut boxed: Box<[i32]> = vec![1, 2, 3].into_boxed_slice();
    boxed[1] = 20;
    vec![
        format!("{from_slice:?} {from_mut:?} {from_arr:?}"),
        format!("{from_cow:?} {boxed:?}"),
        format!("{} {}", from_slice.len(), boxed.first().copied().unwrap_or(0)),
        format!("{:?}", Box::<[i32]>::from(&[] as &[i32])),
        format!("{:?}", Box::<[char]>::from(['ñ', '火'].as_slice())),
        format!("{:?}", boxed.into_vec()),
    ]
}

fn t_box_str() -> Vec<String> {
    let from_str: Box<str> = Box::from("ñ火");
    let mut owned = String::from("ab");
    let from_mut: Box<str> = Box::from(owned.as_mut_str());
    let from_string: Box<str> = String::from("hi").into();
    let from_cow: Box<str> = Cow::Borrowed("cow").into();
    let bytes: Box<[u8]> = Box::from(from_str.clone());
    let back = String::from(from_string.clone());
    vec![
        format!("{from_str} {from_mut} {from_string}"),
        format!("{from_cow} {bytes:?} {back}"),
        format!("{}", Box::<str>::default().is_empty()),
        format!("{:?}", Box::<[u8]>::from(Box::<str>::from(""))),
        format!("{}", Box::<str>::from(Cow::<str>::Owned("zz".into()))),
        format!("{}", from_str.len()),
    ]
}

fn t_box_iter() -> Vec<String> {
    let boxed: Box<[i32]> = vec![1, 2, 3].into_boxed_slice();
    let by_ref: Vec<_> = boxed.iter().copied().collect();
    let owned: Vec<_> = IntoIterator::into_iter(boxed).collect();
    let chars: Box<str> = "añ".chars().collect();
    let from_refs: Box<str> = ['x', 'y'].iter().collect();
    let words: Box<str> = ["ñ", "火"].into_iter().collect();
    let strings: Box<str> = [String::from("a"), String::from("b")].into_iter().collect();
    vec![
        format!("{by_ref:?} {owned:?}"),
        format!("{chars} {from_refs} {words} {strings}"),
        format!("{:?}", Box::<[i32]>::from_iter(std::iter::empty())),
        format!("{}", Box::<str>::from_iter(std::iter::empty::<char>()).is_empty()),
        format!("{}", ["a", "b"].into_iter().map(Cow::Borrowed).collect::<Box<str>>()),
        format!("{}", [Box::<str>::from("p"), Box::<str>::from("q")].into_iter().collect::<Box<str>>()),
    ]
}

fn t_box_array() -> Vec<String> {
    let boxed = Box::new([10, 20, 30]);
    let mut it = IntoIterator::into_iter(boxed);
    let first = it.next();
    let rest = it.as_slice().to_vec();
    it.as_mut_slice()[0] = 99;
    let after = it.as_slice().to_vec();
    let collected: Vec<_> = IntoIterator::into_iter(Box::new(['ñ', '火'])).collect();
    vec![
        format!("{first:?} {rest:?}"),
        format!("{after:?} {:?}", it.collect::<Vec<_>>()),
        format!("{collected:?}"),
        format!("{:?}", IntoIterator::into_iter(Box::new([1])).collect::<Vec<_>>()),
        format!("{:?}", IntoIterator::into_iter(Box::new([0; 0])).collect::<Vec<i32>>()),
        format!("{:?}", {
            let b = Box::new([1, 2, 3]);
            let r: Vec<_> = (&b).into_iter().copied().collect();
            r
        }),
    ]
}

fn t_box_fn() -> Vec<String> {
    let f: Box<dyn Fn(i32) -> i32> = Box::new(|x| x * 2);
    let mut n = 0;
    let mut g: Box<dyn FnMut() -> i32> = Box::new(move || {
        n += 1;
        n
    });
    let once: Box<dyn FnOnce(i32) -> i32> = Box::new(|x| x + 10);
    vec![
        format!("{} {}", f(3), f(-1)),
        format!("{} {}", g(), g()),
        format!("{}", once(5)),
        format!("{}", {
            let h: Box<dyn Fn() -> &'static str> = Box::new(|| "ñ");
            h()
        }),
        format!("{}", {
            let k: Box<dyn Fn(i32) -> i32> = Box::new(|x| x.abs());
            k(-8)
        }),
    ]
}

fn t_cow_new() -> Vec<String> {
    let borrowed: Cow<'_, str> = Cow::Borrowed("ñ");
    let owned: Cow<'_, str> = Cow::Owned(String::from("火"));
    let empty: Cow<'_, str> = Cow::default();
    let slice: Cow<'_, [i32]> = Cow::Borrowed(&[1, 2]);
    let owned_slice: Cow<'_, [i32]> = Cow::Owned(vec![3]);
    vec![
        format!("{borrowed:?} {owned:?} {empty:?}"),
        format!("{slice:?} {owned_slice:?}"),
        format!("{} {}", borrowed, owned),
        format!("{:?}", Cow::<[i32]>::default()),
        format!("{}", matches!(borrowed, Cow::Borrowed(_))),
        format!("{}", matches!(owned, Cow::Owned(_))),
        format!("{:?}", borrowed.clone()),
    ]
}

fn t_cow_from() -> Vec<String> {
    let from_str: Cow<'_, str> = "ñ".into();
    let from_string: Cow<'_, str> = String::from("火").into();
    let owned = String::from("ab");
    let from_ref: Cow<'_, str> = (&owned).into();
    let from_slice: Cow<'_, [i32]> = [1, 2].as_slice().into();
    let from_arr: Cow<'_, [i32]> = (&[3, 4, 5]).into();
    let vec = vec![6, 7];
    let from_vec: Cow<'_, [i32]> = vec.clone().into();
    let from_vec_ref: Cow<'_, [i32]> = (&vec).into();
    vec![
        format!("{from_str:?} {from_string:?} {from_ref:?}"),
        format!("{from_slice:?} {from_arr:?}"),
        format!("{from_vec:?} {from_vec_ref:?}"),
        format!("{:?}", Cow::<str>::from("")),
        format!("{:?}", Cow::<[char]>::from(['ñ', '火'].as_slice())),
        format!("{}", String::from(Cow::Borrowed("zz"))),
    ]
}

fn t_cow_add() -> Vec<String> {
    let a = Cow::Borrowed("hi") + "!";
    let b = Cow::Owned(String::from("ñ")) + Cow::Borrowed("火");
    let c = Cow::Borrowed("") + "x";
    let mut d: Cow<'_, str> = Cow::Borrowed("a");
    d += "b";
    d += Cow::Borrowed("c");
    let mut e: Cow<'_, str> = Cow::Borrowed("");
    e += "ñ";
    vec![
        format!("{a:?} {b:?} {c:?}"),
        format!("{d:?} {e:?}"),
        format!("{:?}", Cow::Borrowed("z") + ""),
        format!("{:?}", {
            let mut x: Cow<'_, str> = Cow::Owned(String::new());
            x += Cow::Borrowed("");
            x
        }),
        format!("{}", Cow::Borrowed("火") + "!"),
    ]
}

fn t_cow_other() -> Vec<String> {
    let path = Path::new("a/ñ");
    let from_path: Cow<'_, Path> = path.into();
    let buf = PathBuf::from("火");
    let from_buf: Cow<'_, Path> = buf.clone().into();
    let from_buf_ref: Cow<'_, Path> = (&buf).into();
    let c = CString::new("hi").unwrap();
    let from_cstr: Cow<'_, CStr> = c.as_c_str().into();
    let from_cstring: Cow<'_, CStr> = c.clone().into();
    let from_cstring_ref: Cow<'_, CStr> = (&c).into();
    let os = OsStr::new("ñ");
    let from_os: Cow<'_, OsStr> = os.into();
    vec![
        format!("{} {} {}", from_path.display(), from_buf.display(), from_buf_ref.display()),
        format!("{from_cstr:?} {from_cstring:?} {from_cstring_ref:?}"),
        format!("{from_os:?} {}", from_cstr == c.as_c_str()),
        format!("{:?}", Cow::<CStr>::from(CString::new("").unwrap())),
        format!("{}", from_path.as_ref() == path),
        format!("{:?}", OsStr::new("").to_os_string()),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_drain(),
        t_drain_drop(),
        t_splice(),
        t_dedup(),
        t_dedup_by(),
        t_retain(),
        t_extract_if(),
        t_extract_if_drop(),
        t_split_off(),
        t_into_iter_mut(),
        t_from_iter(),
        t_extend(),
        t_extend_from(),
        t_vec_from(),
        t_vec_into(),
        t_vec_try(),
        t_box_new(),
        t_box_clone(),
        t_box_slice(),
        t_box_str(),
        t_box_iter(),
        t_box_array(),
        t_box_fn(),
        t_cow_new(),
        t_cow_from(),
        t_cow_add(),
        t_cow_other(),
    ]
    .concat()
}
