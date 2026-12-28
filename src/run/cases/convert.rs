use std::{any::Any, borrow::Borrow, collections::*, convert::Infallible, str::FromStr};

#[derive(Debug, Clone, Copy, PartialEq)] struct Celsius(f64);
#[derive(Debug, Clone, Copy, PartialEq)] struct Fahrenheit(f64);
impl From<Celsius> for Fahrenheit { fn from(c: Celsius) -> Self { Fahrenheit(c.0 * 9. / 5. + 32.) } }
#[derive(Debug, PartialEq)] enum Token { Num(f64), Op(char), Word(String) }
impl From<f64> for Token { fn from(it: f64) -> Self { Self::Num(it) } }
impl From<char> for Token { fn from(it: char) -> Self { Self::Op(it) } }
impl From<&str> for Token { fn from(it: &str) -> Self { Self::Word(it.to_string()) } }
#[derive(Debug)] struct Even(u32);
impl TryFrom<u32> for Even { type Error = String; fn try_from(it: u32) -> Result<Self, String> { if it % 2 == 0 { Ok(Even(it)) } else { Err(format!("{it} is odd")) } } }
struct Name { first: String, last: String }
impl AsRef<str> for Name { fn as_ref(&self) -> &str { &self.last } }
impl From<(&str, &str)> for Name { fn from((first, last): (&str, &str)) -> Self { Name { first: first.into(), last: last.into() } } }
impl From<Name> for String { fn from(it: Name) -> String { format!("{} {}", it.first, it.last) } }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] enum Dir { N, E, S, W }
impl Dir { const ALL: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W]; fn turn(self) -> Self { Self::ALL[(self as usize + 1) % 4] } }
impl FromStr for Dir { type Err = (); fn from_str(it: &str) -> Result<Self, ()> { Ok(match it { "n" => Self::N, "e" => Self::E, "s" => Self::S, "w" => Self::W, _ => return Err(()) }) } }
fn length(it: impl AsRef<str>) -> usize { it.as_ref().len() }
fn tokens(it: impl IntoIterator<Item = impl Into<Token>>) -> Vec<Token> { it.into_iter().map(Into::into).collect() }
fn kind(it: &dyn Any) -> String { if let Some(n) = it.downcast_ref::<i32>() { format!("i32 {n}") } else if it.is::<String>() { "string".into() } else { "?".into() } }

pub fn lines() -> Vec<String> {
    let hot: Fahrenheit = Celsius(100.).into(); let word: Token = "hi".into(); let op = Token::from('+');
    let dirs: Result<Vec<Dir>, ()> = "n e w".split(' ').map(str::parse).collect(); let south: Dir = "s".parse().unwrap(); let even: Result<Even, _> = 3u32.try_into();
    let name = Name::from(("Ada", "Lovelace")); let size = length(&name); let whole: String = name.into(); let big: u64 = 7u32.into(); let half: f64 = 3i32.into();
    let set: BTreeSet<i32> = [3, 1, 3].into(); let arr: [i32; 3] = vec![1, 2, 3].try_into().unwrap(); let boxed: Box<str> = "b".into(); let list: Vec<char> = "ab".chars().collect(); let made = String::from_iter(&list);
    vec![
        format!("{hot:?} {word:?} {op:?} {:?}", Token::from(2.)),
        format!("{:?} {:?}", tokens(['a', 'b']), tokens(vec![1.5])),
        format!("{dirs:?} {south:?} {:?} {even:?} {:?}", Dir::W.turn(), Even::try_from(4)),
        format!("{size} {whole} {big} {half} {set:?} {arr:?} {boxed} {made}"),
        format!("{} {} {}", kind(&3), kind(&String::new()), kind(&'a')),
        format!("{:?} {:?}", Vec::from([1, 2]), Vec::<u8>::from("ab")),
        format!("{:?} {:?}", u32::from('a'), u8::try_from('b').unwrap()),
        format!("{:?} {:?}", i32::from(true), f64::from(1.5f32)),
        format!("{:?}", <Dir as FromStr>::from_str("e")),
        format!("{:?}", "1,2;3,4".split(';').map(|row| row.split(',').map(|it| it.parse().unwrap()).collect()).collect::<Vec<Vec<i32>>>()),
    ]
}
