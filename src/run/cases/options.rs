use std::{error::Error, fmt, num::ParseIntError};

#[derive(Debug)]
enum Fault { Parse(ParseIntError), Small(i32), Other(Box<dyn Error>) }
impl fmt::Display for Fault { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { match self { Self::Parse(e) => write!(f, "parse: {e}"), Self::Small(n) => write!(f, "{n} is small"), Self::Other(e) => write!(f, "other: {e}") } } }
impl Error for Fault { fn source(&self) -> Option<&(dyn Error + 'static)> { match self { Self::Parse(e) => Some(e), _ => None } } }
impl From<ParseIntError> for Fault { fn from(e: ParseIntError) -> Self { Self::Parse(e) } }
impl From<Box<dyn Error>> for Fault { fn from(e: Box<dyn Error>) -> Self { Self::Other(e) } }
fn read(text: &str) -> Result<i32, Fault> { let n = text.trim().parse::<i32>()?; if n < 10 { return Err(Fault::Small(n)); } Ok(n) }
fn any(text: &str) -> Result<i32, Box<dyn Error>> { if text.is_empty() { return Err("empty".into()); } let n: i32 = text.parse()?; Ok(n * 2) }

pub fn lines() -> Vec<String> {
    let some: Option<i32> = Some(3); let none: Option<i32> = None; let good: Result<i32, String> = Ok(1); let bad: Result<i32, String> = Err("no".into());
    let mut slot = Some(1); let took = slot.take(); let first = *slot.get_or_insert(5); let had = slot.replace(6); let mut only = Some(4); let even = only.take_if(|it| *it % 2 == 0);
    vec![
        format!("{:?} {:?} {:?}", some.map(|it| it + 1), none.map(|it| it + 1), some.and_then(|it| it.checked_sub(9))),
        format!("{} {} {}", some.unwrap_or(0), none.unwrap_or(7), none.unwrap_or_default()),
        format!("{:?} {:?} {:?}", some.or(Some(1)), none.or(Some(1)), some.xor(none)),
        format!("{:?} {:?} {:?}", some.filter(|it| *it > 5), some.zip(Some('a')), some.and(Some("x"))),
        format!("{:?} {:?}", some.ok_or("e"), none.ok_or("e")),
        format!("{:?} {:?} {:?}", good.as_ref().ok(), bad.as_ref().err(), bad.clone().or_else(|it| if it == "no" { Ok::<i32, String>(0) } else { Err(it) })),
        format!("{:?} {:?}", good.clone().map(|it| it * 2), bad.clone().map_err(|it| it.len())),
        format!("{} {}", good.clone().is_ok_and(|it| it == 1), bad.clone().unwrap_or_else(|it| it.len() as i32)),
        format!("{:?} {:?} {:?}", Some(good.clone()).transpose(), Ok::<Option<i32>, ()>(None).transpose(), Some(Some(1)).flatten()),
        format!("{:?} {:?} {:?} {:?} {:?} {:?}", slot, took, first, had, only, even),
        format!("{} | {}", read("x").unwrap_err(), read(" 5").unwrap_err()),
        format!("{:?} {}", read("50").unwrap(), read("x").unwrap_err().source().is_some()),
        format!("{} | {} | {:?}", any("").unwrap_err(), any("q").unwrap_err(), any("4").ok()),
        format!("{} {}", some.is_some_and(|it| it > 2), none.is_none()),
        format!("{:?} {:?}", some.iter().chain(none.iter()).collect::<Vec<_>>(), Some(1) < Some(2)),
        format!("{:?} {:?}", None < Some(0), Ok::<i32, i32>(5) == Err(5)),
        format!("{:?} {:?}", some.map_or(0, |it| it * 2), none.map_or_else(|| -1, |it| it)),
        format!("{:?}", [Some(1), None].iter().map(|it| it.map_or("-".to_string(), |it| it.to_string())).collect::<Vec<_>>()),
        format!("{:?} {:?}", Some("a").map(str::len), Some(4).into_iter().sum::<i32>()),
        format!("{:?} {:?}", Some(5).unzip_it(), good.iter().count()),
        format!("{}", match (some, none) { (Some(a), None) if a > 1 => "left", (None, Some(_)) => "right", _ => "both" }),
        format!("{:?} {:?}", Some(String::from("ab")).as_deref(), Some(&3).copied()),
    ]
}
trait It { fn unzip_it(self) -> (Option<i32>, Option<i32>); }
impl It for Option<i32> { fn unzip_it(self) -> (Option<i32>, Option<i32>) { self.map(|it| (it, it + 1)).unzip() } }
