use std::convert::{identity, Infallible};
use std::num::ParseIntError;
use std::ops::ControlFlow;
use std::pin::Pin;

enum ParseFail {
    Parse(ParseIntError),
    Zero,
    Negative,
}

impl From<ParseIntError> for ParseFail {
    fn from(error: ParseIntError) -> Self {
        Self::Parse(error)
    }
}

struct Label {
    text: String,
}

impl AsRef<str> for Label {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

impl AsMut<str> for Label {
    fn as_mut(&mut self) -> &mut str {
        &mut self.text
    }
}

struct Bytes(Vec<u8>);

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl AsMut<[u8]> for Bytes {
    fn as_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}

struct Even(u32);

impl TryFrom<u32> for Even {
    type Error = &'static str;
    fn try_from(value: u32) -> Result<Self, Self::Error> {
        if value % 2 == 0 {
            Ok(Self(value))
        } else {
            Err("odd")
        }
    }
}

fn show_fail(fail: ParseFail) -> String {
    match fail {
        ParseFail::Parse(error) => error.to_string(),
        ParseFail::Zero => "zero".into(),
        ParseFail::Negative => "negative".into(),
    }
}

fn half_even(value: Option<i32>) -> Option<i32> {
    let value = value?;
    (value % 2 == 0).then_some(value / 2)
}

fn parse_then_add(text: &str, add: i32) -> Option<i32> {
    let n: i32 = text.parse().ok()?;
    half_even(Some(n + add))
}

fn parse_nonzero(text: &str) -> Result<u8, ParseFail> {
    let n: u8 = text.parse()?;
    if n == 0 {
        return Err(ParseFail::Zero);
    }
    Ok(n)
}

fn parse_positive(text: &str) -> Result<i32, ParseFail> {
    let n: i32 = text.parse()?;
    if n < 0 {
        Err(ParseFail::Negative)
    } else {
        Ok(n)
    }
}

fn option_as_result(value: Option<i32>) -> Result<i32, &'static str> {
    let n = value.ok_or("missing")?;
    if n == 0 {
        Err("zero")
    } else {
        Ok(n * 2)
    }
}

fn keep_going(n: i32) -> ControlFlow<&'static str, i32> {
    if n < 0 {
        ControlFlow::Break("neg")
    } else {
        ControlFlow::Continue(n * 2)
    }
}

fn chain_flow(n: i32) -> ControlFlow<&'static str, i32> {
    let doubled = keep_going(n)?;
    keep_going(doubled)
}

fn first_break(values: &[i32]) -> ControlFlow<i32, i32> {
    let mut sum = 0;
    for &value in values {
        if value < 0 {
            ControlFlow::Break(value)?;
        }
        sum += value;
    }
    ControlFlow::Continue(sum)
}

fn len_of(text: impl AsRef<str>) -> usize {
    text.as_ref().len()
}

fn bump_bytes(data: &mut impl AsMut<[u8]>) {
    for byte in data.as_mut() {
        *byte = byte.wrapping_add(1);
    }
}

fn t_option_is() -> Vec<String> {
    let some = Some(4);
    let none: Option<i32> = None;
    let word = Some(String::from("café"));
    vec![
        format!("{} {} {} {}", some.is_some(), some.is_none(), none.is_some(), none.is_none()),
        format!("{} {} {}", some.is_some_and(|n| n > 3), some.is_some_and(|n| n < 0), none.is_some_and(|n| n == 0)),
        format!("{} {} {}", some.is_none_or(|n| n > 3), some.is_none_or(|n| n < 0), none.is_none_or(|n| n == 0)),
        format!("{} {}", word.as_ref().is_some_and(|it| it.len() > 3), word.as_ref().is_none_or(|it| it.is_ascii())),
        format!("{} {}", None::<i32>.is_none_or(|_| false), Some(-1).is_some_and(|n| n < 0)),
    ]
}

fn t_option_as_ref() -> Vec<String> {
    let some = Some(String::from("ab"));
    let none: Option<String> = None;
    let mut slot = Some(3);
    if let Some(n) = slot.as_mut() {
        *n *= 4;
    }
    let mut empty: Option<i32> = None;
    let mutated = empty.as_mut().map(|n| {
        *n += 1;
        *n
    });
    vec![
        format!("{:?} {:?}", some.as_ref().map(String::len), none.as_ref()),
        format!("{:?} {:?}", slot, mutated),
        format!("{:?}", some.as_ref().and(none.as_ref())),
        format!("{:?}", Some(&7).as_ref().copied()),
    ]
}

fn t_option_as_slice() -> Vec<String> {
    let some = Some(9);
    let none: Option<i32> = None;
    let unit = Some(());
    let mut slot = Some(2);
    slot.as_mut_slice()[0] += 5;
    let mut missing: Option<i32> = None;
    let empty_mut = missing.as_mut_slice().len();
    vec![
        format!("{:?} {:?}", some.as_slice(), none.as_slice()),
        format!("{:?} {:?}", unit.as_slice(), None::<()>.as_slice()),
        format!("{:?} {}", slot, empty_mut),
        format!("{:?}", Some(String::from("xy")).as_slice()),
        format!("{} {}", some.as_slice().first() == some.as_ref(), none.as_slice().is_empty()),
    ]
}

fn t_option_pin() -> Vec<String> {
    let slot = Some(3);
    let pinned = Pin::new(&slot).as_pin_ref().map(|p| *p.get_ref());
    let empty: Option<i32> = None;
    let none_pin = Pin::new(&empty).as_pin_ref().is_none();
    let mut live = Some(4);
    if let Some(p) = Pin::new(&mut live).as_pin_mut() {
        *Pin::get_mut(p) += 6;
    }
    let mut gone: Option<i32> = None;
    let skipped = Pin::new(&mut gone).as_pin_mut().is_none();
    vec![
        format!("{:?} {}", pinned, none_pin),
        format!("{:?} {}", live, skipped),
        format!("{:?}", Pin::new(&Some(String::from("p"))).as_pin_ref().map(|p| p.get_ref().len())),
        format!("{:?}", Pin::new(&None::<u8>).as_pin_ref()),
    ]
}

fn t_option_unwrap() -> Vec<String> {
    let some = Some(6);
    let none: Option<i32> = None;
    vec![
        format!("{} {}", some.unwrap(), some.expect("present")),
        format!("{} {} {}", some.unwrap_or(0), none.unwrap_or(7), none.unwrap_or_default()),
        format!("{} {}", some.unwrap_or_else(|| -1), none.unwrap_or_else(|| 11)),
        format!("{} {}", Some(String::from("ok")).unwrap_or_else(|| "no".into()), None::<String>.unwrap_or_default()),
        format!("{} {}", Some(-3).unwrap_or(0), None::<i32>.unwrap_or_default()),
    ]
}

fn t_option_map() -> Vec<String> {
    let some = Some(5);
    let none: Option<i32> = None;
    let mut seen = Vec::new();
    let kept = some.inspect(|n| seen.push(*n)).map(|n| n + 1);
    let skipped = none.inspect(|n| seen.push(*n));
    vec![
        format!("{:?} {:?} {:?}", some.map(|n| n * 2), none.map(|n| n * 2), kept),
        format!("{:?} {:?}", skipped, seen),
        format!("{} {} {}", some.map_or(0, |n| n * 3), none.map_or(9, |n| n * 3), some.map_or_else(|| 0, |n| n - 1)),
        format!("{} {}", none.map_or_else(|| -4, |n| n), some.map_or_default(|n| n as usize)),
        format!("{} {}", none.map_or_default(|n: i32| n as usize), Some("hi").map_or_default(str::len)),
        format!("{:?}", Some(String::from("ab")).map(|it| it.len())),
    ]
}

fn t_option_deref_copy() -> Vec<String> {
    let text = Some(String::from("café"));
    let none: Option<String> = None;
    let boxed = Some(Box::new(12));
    let n = 5;
    let mut m = 6;
    let mut word = Some(String::from("ab"));
    if let Some(it) = word.as_deref_mut() {
        it.make_ascii_uppercase();
    }
    vec![
        format!("{:?} {:?}", text.as_deref(), none.as_deref()),
        format!("{:?} {:?}", boxed.as_deref(), Some(&n).copied()),
        format!("{:?} {:?}", Some(&n).cloned(), None::<&i32>.copied()),
        format!("{:?} {:?}", Some(&mut m).copied(), Some(&mut m).cloned()),
        format!("{:?} {:?}", word, None::<String>.as_deref_mut()),
        format!("{:?}", Some(Vec::<i32>::new()).as_deref()),
    ]
}

fn t_option_iter() -> Vec<String> {
    let some = Some(4);
    let none: Option<i32> = None;
    let mut slot = Some(10);
    for n in slot.iter_mut() {
        *n += 5;
    }
    let mut owned = Some(7).into_iter();
    let back = owned.next_back();
    vec![
        format!("{:?} {} {}", some.iter().copied().collect::<Vec<_>>(), none.iter().len(), some.iter().len()),
        format!("{:?} {:?}", back, owned.next()),
        format!("{:?} {}", slot, none.into_iter().count()),
        format!("{:?}", (&some).into_iter().chain(none.iter()).copied().collect::<Vec<_>>()),
        format!("{:?}", Some(3).iter().cloned().rev().collect::<Vec<_>>()),
        format!("{:?}", {
            let mut empty = None::<i32>;
            empty.iter_mut().count()
        }),
    ]
}

fn t_option_insert() -> Vec<String> {
    let mut slot = Some(1);
    let inserted = *slot.insert(9);
    let mut empty: Option<i32> = None;
    let filled = *empty.get_or_insert(5);
    let kept = *empty.get_or_insert(8);
    let mut other: Option<i32> = None;
    let made = *other.get_or_insert_with(|| 6);
    let again = *other.get_or_insert_with(|| 99);
    let mut blank: Option<String> = None;
    blank.get_or_insert_default().push_str("z");
    let mut present = Some(String::from("a"));
    present.get_or_insert_default().push('b');
    vec![
        format!("{} {:?}", inserted, slot),
        format!("{} {} {:?}", filled, kept, empty),
        format!("{} {} {:?}", made, again, other),
        format!("{:?} {:?}", blank, present),
        format!("{:?}", {
            let mut n: Option<i32> = None;
            *n.get_or_insert_default()
        }),
    ]
}

fn t_option_take_replace() -> Vec<String> {
    let mut slot = Some(4);
    let took = slot.take();
    let mut even = Some(4);
    let taken_even = even.take_if(|n| *n % 2 == 0);
    let mut odd = Some(5);
    let taken_odd = odd.take_if(|n| *n % 2 == 0);
    let mut none: Option<i32> = None;
    let taken_none = none.take_if(|_| true);
    let mut live = Some(1);
    let old = live.replace(8);
    let mut vacant: Option<i32> = None;
    let vacant_old = vacant.replace(2);
    vec![
        format!("{:?} {:?}", took, slot),
        format!("{:?} {:?} {:?} {:?}", taken_even, even, taken_odd, odd),
        format!("{:?} {:?}", taken_none, none),
        format!("{:?} {:?} {:?} {:?}", old, live, vacant_old, vacant),
        format!("{:?}", {
            let mut n = Some(-1);
            n.take_if(|v| *v < 0)
        }),
    ]
}

fn t_option_zip_flatten() -> Vec<String> {
    let pair = Some((2, 'b'));
    vec![
        format!("{:?} {:?}", Some(1).zip(Some('a')), Some(1).zip(None::<char>)),
        format!("{:?} {:?}", None::<i32>.zip(Some('a')), Some(()).zip(Some(()))),
        format!("{:?} {:?}", pair.unzip(), None::<(i32, char)>.unzip()),
        format!("{:?} {:?}", Some(Some(3)).flatten(), Some(None::<i32>).flatten()),
        format!("{:?} {:?}", None::<Option<i32>>.flatten(), Some(Some(String::from("q"))).flatten()),
        format!("{:?}", Some(1).zip(Some(-1))),
    ]
}

fn t_option_transpose() -> Vec<String> {
    let ok: Option<Result<i32, &str>> = Some(Ok(4));
    let err: Option<Result<i32, &str>> = Some(Err("no"));
    let none: Option<Result<i32, &str>> = None;
    let nested_ok: Result<Option<i32>, &str> = Ok(Some(4));
    let nested_none: Result<Option<i32>, &str> = Ok(None);
    let nested_err: Result<Option<i32>, &str> = Err("no");
    vec![
        format!("{:?} {:?} {:?}", ok.transpose(), err.transpose(), none.transpose()),
        format!("{:?} {:?} {:?}", nested_ok.transpose(), nested_none.transpose(), nested_err.transpose()),
        format!("{:?}", Some(Ok::<_, i32>(String::from("t"))).transpose().map(|it| it.map(|s| s.len()))),
        format!("{:?}", None::<Result<u8, u8>>.transpose()),
    ]
}

fn t_option_traits() -> Vec<String> {
    let some = Some(2);
    let copy = some;
    let mut cloned = Some(String::from("a"));
    cloned.clone_from(&Some(String::from("bb")));
    let nan = Some(f64::NAN);
    vec![
        format!("{:?} {:?} {:?}", Option::<i32>::default(), copy, some),
        format!("{:?} {}", cloned, Some(1) == Some(1)),
        format!("{} {} {}", None::<i32> < Some(-1), Some(1) < Some(2), None::<i32> == None),
        format!("{:?} {:?}", some.cmp(&Some(3)), None::<i32>.cmp(&Some(0))),
        format!("{:?} {} {}", nan.partial_cmp(&Some(0.0)), Some(f64::NAN) == Some(f64::NAN), Some(0.0) > None),
        format!("{:?}", [None, Some(2), Some(1)].iter().min()),
    ]
}

fn t_option_sum_product() -> Vec<String> {
    let sum: Option<i32> = [Some(1), Some(2), Some(3)].into_iter().sum();
    let missing: Option<i32> = [Some(1), None, Some(3)].into_iter().sum();
    let empty_sum: Option<i32> = std::iter::empty::<Option<i32>>().sum();
    let product: Option<i32> = [Some(2), Some(3), Some(4)].into_iter().product();
    let missing_prod: Option<i32> = [Some(2), None].into_iter().product();
    let empty_prod: Option<i32> = std::iter::empty::<Option<i32>>().product();
    vec![
        format!("{:?} {:?} {:?}", sum, missing, empty_sum),
        format!("{:?} {:?} {:?}", product, missing_prod, empty_prod),
        format!("{:?}", ["ab", "c"].iter().map(|w| w.find('a')).sum::<Option<usize>>()),
        format!("{:?}", [Some(-2), Some(5)].into_iter().sum::<Option<i32>>()),
        format!("{:?}", Some(4).into_iter().sum::<i32>()),
    ]
}

fn t_option_question() -> Vec<String> {
    vec![
        format!("{:?} {:?}", half_even(Some(8)), half_even(Some(7))),
        format!("{:?} {:?}", half_even(None), parse_then_add("3", 1)),
        format!("{:?} {:?}", parse_then_add("x", 1), parse_then_add("", 0)),
        format!("{:?}", parse_then_add("-4", 0)),
        format!("{:?}", parse_then_add("10", 2)),
    ]
}

fn t_result_ok_err() -> Vec<String> {
    let good: Result<i32, &str> = Ok(4);
    let bad: Result<i32, &str> = Err("no");
    let mut live = Ok::<_, &str>(2);
    if let Ok(n) = live.as_mut() {
        *n *= 5;
    }
    let mut fail = Err::<i32, _>("e");
    if let Err(e) = fail.as_mut() {
        *e = "z";
    }
    vec![
        format!("{:?} {:?} {:?} {:?}", good.ok(), good.err(), bad.ok(), bad.err()),
        format!("{:?} {:?}", good.as_ref().ok(), bad.as_ref().err()),
        format!("{:?} {:?}", live, fail),
        format!("{:?}", Ok::<_, String>(String::from("ab")).as_ref().map(String::len)),
        format!("{:?}", Err::<u8, _>("").ok()),
    ]
}

fn t_result_inspect() -> Vec<String> {
    let mut seen = Vec::new();
    let mut errs = Vec::new();
    let good = Ok::<_, &str>(5).inspect(|n| seen.push(*n)).map(|n| n + 1);
    let bad = Err::<i32, _>("no").inspect(|n| seen.push(*n)).inspect_err(|e| errs.push(e.len()));
    let quiet = Ok::<_, &str>(1).inspect_err(|_| errs.push(0));
    vec![
        format!("{:?} {:?}", good, seen),
        format!("{:?} {:?}", bad, errs),
        format!("{:?}", quiet),
        format!("{:?}", Ok::<_, String>(String::from("ab")).inspect(|s| seen.push(s.len() as i32))),
        format!("{:?}", seen),
    ]
}

fn t_result_deref_copy() -> Vec<String> {
    let text: Result<String, i32> = Ok(String::from("café"));
    let fail: Result<String, i32> = Err(-1);
    let n = 5;
    let mut m = 6;
    let mut word: Result<String, &str> = Ok(String::from("ab"));
    if let Ok(it) = word.as_deref_mut() {
        it.make_ascii_uppercase();
    }
    vec![
        format!("{:?} {:?}", text.as_deref(), fail.as_deref()),
        format!("{:?} {:?}", Ok::<_, &str>(&n).copied(), Err::<&i32, _>("e").copied()),
        format!("{:?} {:?}", Ok::<_, i32>(&n).cloned(), Err::<&i32, _>(3).cloned()),
        format!("{:?} {:?}", Ok::<_, &str>(&mut m).copied(), Ok::<_, i32>(&mut m).cloned()),
        format!("{:?} {:?}", word, Err::<String, _>("no").as_deref_mut()),
        format!("{:?}", Ok::<_, ()>(Vec::<i32>::new()).as_deref()),
    ]
}

fn t_result_iter() -> Vec<String> {
    let good: Result<i32, &str> = Ok(4);
    let bad: Result<i32, &str> = Err("no");
    let mut slot: Result<i32, &str> = Ok(10);
    for n in slot.iter_mut() {
        *n += 5;
    }
    let mut owned = Ok::<_, &str>(7).into_iter();
    vec![
        format!("{:?} {} {}", good.iter().copied().collect::<Vec<_>>(), bad.iter().len(), good.iter().len()),
        format!("{:?} {:?}", owned.next_back(), owned.next()),
        format!("{:?} {}", slot, bad.into_iter().count()),
        format!("{:?}", (&good).into_iter().chain(bad.iter()).copied().collect::<Vec<_>>()),
        format!("{:?}", Ok::<_, ()>(3).iter().cloned().rev().collect::<Vec<_>>()),
        format!("{:?}", {
            let mut empty: Result<i32, &str> = Err("e");
            empty.iter_mut().count()
        }),
    ]
}

fn t_result_unwrap() -> Vec<String> {
    let good: Result<i32, &str> = Ok(6);
    let bad: Result<i32, &str> = Err("no");
    vec![
        format!("{} {}", good.unwrap(), good.expect("ok")),
        format!("{} {}", bad.unwrap_err(), bad.expect_err("err")),
        format!("{} {} {}", good.unwrap_or(0), bad.unwrap_or(7), bad.unwrap_or_default()),
        format!("{} {}", good.unwrap_or_else(|_| -1), bad.unwrap_or_else(|e| e.len() as i32)),
        format!("{} {}", Ok::<_, &str>(String::from("ok")).unwrap_or_default(), Err::<String, _>("x").unwrap_or_default()),
        format!("{} {}", Ok::<_, &str>(-3).unwrap_or(0), Err::<i32, _>("z").unwrap_or_default()),
    ]
}

fn t_result_transpose_flatten() -> Vec<String> {
    let some: Result<Option<i32>, &str> = Ok(Some(4));
    let none: Result<Option<i32>, &str> = Ok(None);
    let err: Result<Option<i32>, &str> = Err("no");
    let nested_ok: Result<Result<&str, i32>, i32> = Ok(Ok("hi"));
    let nested_inner: Result<Result<&str, i32>, i32> = Ok(Err(6));
    let nested_err: Result<Result<&str, i32>, i32> = Err(6);
    let triple: Result<Result<Result<&str, i32>, i32>, i32> = Ok(Ok(Ok("go")));
    vec![
        format!("{:?} {:?} {:?}", some.transpose(), none.transpose(), err.transpose()),
        format!("{:?} {:?} {:?}", nested_ok.flatten(), nested_inner.flatten(), nested_err.flatten()),
        format!("{:?} {:?}", triple.flatten(), triple.flatten().flatten()),
        format!("{:?}", Ok::<_, ()>(None::<u8>).transpose()),
    ]
}

fn t_result_traits() -> Vec<String> {
    let good: Result<i32, i32> = Ok(2);
    let copy = good;
    let mut cloned: Result<String, String> = Ok(String::from("a"));
    cloned.clone_from(&Ok(String::from("bb")));
    let mut swapped: Result<String, String> = Ok(String::from("x"));
    swapped.clone_from(&Err(String::from("e")));
    vec![
        format!("{:?} {:?}", copy, good),
        format!("{:?} {:?}", cloned, swapped),
        format!("{} {} {}", Ok::<i32, i32>(1) == Ok(1), Ok::<i32, i32>(1) == Err(1), Err::<i32, i32>(2) == Err(2)),
        format!("{} {} {}", Ok::<i32, i32>(1) < Err(0), Ok::<i32, i32>(1) < Ok(2), Err::<i32, i32>(1) < Err(2)),
        format!("{:?} {:?}", good.cmp(&Ok(3)), Err::<i32, i32>(0).cmp(&Ok(9))),
        format!("{:?}", [Ok::<i32, i32>(2), Err(0), Ok(1)].iter().min()),
    ]
}

fn t_result_sum_product() -> Vec<String> {
    let sum: Result<i32, &str> = [Ok(1), Ok(2), Ok(3)].into_iter().sum();
    let missing: Result<i32, &str> = [Ok(1), Err("no"), Ok(3)].into_iter().sum();
    let empty_sum: Result<i32, &str> = std::iter::empty::<Result<i32, &str>>().sum();
    let product: Result<i32, &str> = [Ok(2), Ok(3), Ok(4)].into_iter().product();
    let missing_prod: Result<i32, &str> = [Ok(2), Err("no")].into_iter().product();
    let empty_prod: Result<i32, &str> = std::iter::empty::<Result<i32, &str>>().product();
    vec![
        format!("{:?} {:?} {:?}", sum, missing, empty_sum),
        format!("{:?} {:?} {:?}", product, missing_prod, empty_prod),
        format!("{:?}", ["5", "10", "2"].into_iter().map(|w| w.parse::<usize>()).product::<Result<usize, _>>()),
        format!("{:?}", [Ok::<_, &str>(-2), Ok(5)].into_iter().sum::<Result<i32, _>>()),
        format!("{:?}", Ok::<_, &str>(4).into_iter().sum::<i32>()),
    ]
}

fn t_control_flow_query() -> Vec<String> {
    let br = ControlFlow::<&str, i32>::Break("stop");
    let go = ControlFlow::<&str, i32>::Continue(3);
    vec![
        format!("{} {} {} {}", br.is_break(), br.is_continue(), go.is_break(), go.is_continue()),
        format!("{:?} {:?}", br.break_value(), go.break_value()),
        format!("{:?} {:?}", br.continue_value(), go.continue_value()),
        format!("{:?} {:?}", ControlFlow::<i32>::Break(-1).break_value(), ControlFlow::<i32>::Continue(()).continue_value()),
        format!("{} {}", ControlFlow::Continue::<&str, _>(()).is_continue(), ControlFlow::<(), i32>::Break(()).is_break()),
    ]
}

fn t_control_flow_map() -> Vec<String> {
    let br = ControlFlow::<&str, i32>::Break("stop");
    let go = ControlFlow::<&str, i32>::Continue(3);
    vec![
        format!("{:?} {:?}", br.map_break(str::len), go.map_break(str::len)),
        format!("{:?} {:?}", br.map_continue(|n| n * 2), go.map_continue(|n| n * 2)),
        format!("{:?} {:?}", br.break_ok(), go.break_ok()),
        format!("{:?} {:?}", br.continue_ok(), go.continue_ok()),
        format!("{:?} {:?}", ControlFlow::<i32, i32>::Break(-4).break_ok(), ControlFlow::<i32, i32>::Continue(5).continue_ok()),
    ]
}

fn t_control_flow_question() -> Vec<String> {
    let stop = [1, 2, 9, 3].iter().try_for_each(|&n| {
        if n > 5 {
            ControlFlow::Break(n)
        } else {
            ControlFlow::Continue(())
        }
    });
    let fold = (1..5).try_fold(0, |acc, n| {
        if n == 3 {
            ControlFlow::Break(acc)
        } else {
            ControlFlow::Continue(acc + n)
        }
    });
    vec![
        format!("{:?} {:?}", chain_flow(2), chain_flow(-1)),
        format!("{:?} {:?}", first_break(&[1, 2, 3]), first_break(&[1, -4, 3])),
        format!("{:?} {:?}", stop, fold),
        format!("{:?}", chain_flow(0)),
        format!("{:?}", first_break(&[])),
    ]
}

fn t_convert_from_into() -> Vec<String> {
    let wide: u64 = 7u32.into();
    let half: f64 = 3i32.into();
    let flag: i32 = true.into();
    let letter = u32::from('A');
    let text = String::from("hi");
    let boxed: Box<str> = "b".into();
    let same = <i32 as From<i32>>::from(4);
    vec![
        format!("{wide} {half} {flag} {letter}"),
        format!("{text} {boxed} {same}"),
        format!("{} {}", u16::from(9u8), i64::from(-3i16)),
        format!("{:?}", Vec::<u8>::from(*b"ab")),
        format!("{:?}", Option::from(identity(5))),
        format!("{} {}", f32::from(2i16), usize::from(4u16)),
    ]
}

fn t_convert_identity_infallible() -> Vec<String> {
    let kept: Vec<i32> = [Some(1), None, Some(3)].into_iter().filter_map(identity).collect();
    let mapped: Vec<i32> = [1, 2, 3].into_iter().map(identity).collect();
    let never: Result<u16, Infallible> = Ok(4);
    let lifted: Result<u32, !> = 9u16.try_into();
    vec![
        format!("{:?} {:?}", kept, mapped),
        format!("{} {}", identity(7), identity("id")),
        format!("{:?}", never),
        format!("{:?}", lifted),
        format!("{:?}", [None, Some("a"), None].into_iter().filter_map(identity).collect::<Vec<_>>()),
        format!("{}", identity(true)),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_option_is(),
        t_option_as_ref(),
        t_option_as_slice(),
        t_option_pin(),
        t_option_unwrap(),
        t_option_map(),
        t_option_deref_copy(),
        t_option_iter(),
        t_option_insert(),
        t_option_take_replace(),
        t_option_zip_flatten(),
        t_option_transpose(),
        t_option_traits(),
        t_option_sum_product(),
        t_option_question(),
        t_result_ok_err(),
        t_result_inspect(),
        t_result_deref_copy(),
        t_result_iter(),
        t_result_unwrap(),
        t_result_transpose_flatten(),
        t_result_traits(),
        t_result_sum_product(),
        t_control_flow_query(),
        t_control_flow_map(),
        t_control_flow_question(),
        t_convert_from_into(),
        t_convert_identity_infallible(),
    ]
    .concat()
}
