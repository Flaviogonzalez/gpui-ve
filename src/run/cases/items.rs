use std::{collections::HashMap, fmt::Debug};

const PRIMES: [usize; 4] = [2, 3, 5, 7];
static NAMES: &[&str] = &["uno", "dos"];
const fn square(it: u32) -> u32 { it * it }
const AREA: u32 = square(4) + 1;

trait Animal { fn name(&self) -> String; fn legs(&self) -> u32 { 4 } fn both(&self) -> String { format!("{}:{}", self.name(), self.legs()) } }
struct Dog; struct Bird { wild: bool }
impl Animal for Dog { fn name(&self) -> String { "dog".into() } }
impl Animal for Bird { fn name(&self) -> String { if self.wild { "wild bird" } else { "bird" }.to_string() } fn legs(&self) -> u32 { 2 } }
trait Shout { fn shout(&self) -> String; }
impl Shout for str { fn shout(&self) -> String { self.to_uppercase() + "!" } }
impl Shout for i32 { fn shout(&self) -> String { format!("{self}!") } }
impl<T: Shout> Shout for Vec<T> { fn shout(&self) -> String { self.iter().map(|it| it.shout()).collect::<Vec<_>>().join(" ") } }
impl<T: Shout> Shout for Option<T> { fn shout(&self) -> String { self.as_ref().map_or("...".into(), |it| it.shout()) } }

struct Bag<T> { items: Vec<T> }
impl<T: Clone + Debug + PartialEq> Bag<T> {
    fn new() -> Self { Bag { items: Vec::new() } }
    fn with(mut self, item: T) -> Self { self.items.push(item); self }
    fn count(&self, item: &T) -> usize { self.items.iter().filter(|it| *it == item).count() }
}
trait Kind { const NAME: &'static str; type Out: Default + Debug; fn make() -> Self::Out { Default::default() } }
struct Num; struct Txt;
impl Kind for Num { const NAME: &'static str = "num"; type Out = i32; }
impl Kind for Txt { const NAME: &'static str = "txt"; type Out = String; fn make() -> String { "t".into() } }
fn describe<K: Kind>() -> String { format!("{} {:?}", K::NAME, K::make()) }

enum Tree { Leaf(i32), Node(Box<Tree>, Box<Tree>) }
impl Tree {
    fn sum(&self) -> i32 { match self { Tree::Leaf(it) => *it, Self::Node(a, b) => a.sum() + b.sum() } }
    fn flip(self) -> Self { match self { Self::Node(a, b) => Self::Node(Box::new(b.flip()), Box::new(a.flip())), leaf => leaf } }
    fn first(&self) -> i32 { match self { Self::Leaf(it) => *it, Self::Node(a, _) => a.first() } }
    fn bump(&mut self) { match self { Self::Leaf(it) => *it += 1, Self::Node(a, b) => { a.bump(); b.bump(); } } }
}
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C { move |it| g(f(it)) }
fn counter() -> impl FnMut() -> u32 { let mut count = 0; move || { count += 1; count } }
fn boxed(kind: &str) -> Box<dyn Fn(i32) -> i32> { match kind { "double" => Box::new(|it| it * 2), _ => Box::new(|it| it) } }
fn apply(times: usize, f: &mut dyn FnMut(usize)) { for it in 0..times { f(it) } }
fn find(at: &[i32], it: i32) -> Result<usize, String> { at.iter().position(|x| *x == it).ok_or_else(|| format!("no {it}")) }
fn sum(a: i32, b: i32) -> Result<usize, String> { Ok(find(&[1, 2, 3], a)? + find(&[1, 2, 3], b)?) }

pub fn lines() -> Vec<String> {
    const LOCAL: i32 = 3;
    fn helper(it: i32) -> i32 { it * LOCAL }
    #[derive(Debug, Default)]
    struct Inner { a: i32, b: Vec<u8> }
    impl Inner { fn twice(&self) -> i32 { self.a * 2 } }
    enum Way { In, Out }
    use Way::*;
    let way = |it: Way| match it { In => "in", Out => "out" };
    let zoo: Vec<Box<dyn Animal>> = vec![Box::new(Dog), Box::new(Bird { wild: true })];
    let mut found = (0, 0);
    'outer: for a in 1..20 {
        for b in a..20 {
            if a * a + b * b == 169 { found = (a, b); break 'outer; }
            if b > 15 { continue 'outer; }
        }
    }
    let label = 'done: { if found.0 == 5 { break 'done "five"; } "other" };
    let mut n = 27; let mut steps = 0;
    let top = loop { if n == 1 { break steps; } n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 }; steps += 1; };
    let mut tree = Tree::Node(Box::new(Tree::Leaf(1)), Box::new(Tree::Node(Box::new(Tree::Leaf(2)), Box::new(Tree::Leaf(3)))));
    tree.bump();
    let mut next = counter(); next(); next();
    let mut seen = Vec::new();
    apply(3, &mut |it| seen.push(it * it));
    let late; if top > 100 { late = "long"; } else { late = "short"; }
    let Some(x) = Some(4) else { return Vec::new() };
    let [first, .., last] = [1, 2, 3, 4];
    let Inner { a, .. } = Inner { a: 8, ..Default::default() };
    let kind = |n: i32| match n { i32::MIN..=-1 => "neg", 0 => "zero", x if x % 2 == 0 => "even", 1 | 3 | 5 => "small odd", _ => "odd" };
    let part = |it: &[i32]| match it { [] => 0, [one] => *one, [a, rest @ ..] => *a * 10 + rest.len() as i32 };
    let x = { let x = x + 1; x * 2 };
    let table: HashMap<&str, fn(f64) -> f64> = HashMap::from([("sqrt", f64::sqrt as fn(f64) -> f64), ("neg", |it| -it)]);
    vec![
        format!("{} {} {}", PRIMES[2], NAMES[1], AREA),
        format!("{} {:?} {}", helper(4), Inner::default(), Inner { a: 4, b: vec![] }.twice()),
        format!("{} {}", way(In), way(Way::Out)),
        zoo.iter().map(|it| it.both()).collect::<Vec<_>>().join(","),
        format!("{} {} {} {}", "hey".shout(), 3.shout(), vec![1, 2].shout(), None::<i32>.shout()),
        format!("{}", Bag::new().with("a").with("b").with("a").count(&"a")),
        format!("{} {}", describe::<Num>(), describe::<Txt>()),
        format!("{} {}", tree.sum(), tree.flip().first()),
        format!("{} {}", compose(|it: i32| it + 1, |it| it * 10)(4), next()),
        format!("{} {}", boxed("double")(4), boxed("")(4)),
        format!("{:?} {:?} {} {} {}", seen, found, label, top, late),
        format!("{} {} {} {}", x, first, last, a),
        [-3, 0, 4, 5, 9].map(kind).join(" "),
        format!("{} {} {}", part(&[]), part(&[7]), part(&[7, 8, 9])),
        format!("{} {}", table["sqrt"](9.), table["neg"](1.)),
        format!("{:?} {:?}", sum(1, 3), sum(1, 9)),
        format!("{}", if let Some(it) = PRIMES.iter().find(|it| **it > 3) && *it < 6 { "yes" } else { "no" }),
        std::any::type_name::<i32>().to_string(),
        format!("{}", (|| -> Option<i32> { { let it: i32 = Some(1)?; let other: i32 = None?; Some(it + other) } })().is_none()),
    ]
}
