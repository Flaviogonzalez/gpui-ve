use std::{
    any::{Any, TypeId, type_name, type_name_of_val},
    collections::{BTreeMap, HashMap},
    error::Error,
    fmt::{self, Debug, Display},
    rc::Rc,
};

#[derive(Debug, Clone, PartialEq)]
struct Point { x: i32, y: i32 }

#[derive(Debug, Default)]
struct Name(String);

trait Part: Any + Debug {
    fn name(&self) -> String;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn into_any(self: Box<Self>) -> Box<dyn Any>;
}

impl<T: Any + Debug> Part for T {
    fn name(&self) -> String { format!("<{self:?}>") }
    fn as_any(&self) -> &dyn Any { self }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }
    fn into_any(self: Box<Self>) -> Box<dyn Any> { self }
}

/// One of each type.
#[derive(Default)]
struct Bag { all: HashMap<TypeId, Box<dyn Any>> }

impl Bag {
    fn put<T: 'static>(&mut self, it: T) -> Option<T> {
        let old = self.all.insert(TypeId::of::<T>(), Box::new(it))?;
        old.downcast::<T>().ok().map(|it| *it)
    }
    fn get<T: 'static>(&self) -> Option<&T> { self.all.get(&TypeId::of::<T>())?.downcast_ref() }
    fn or_default<T: Default + 'static>(&mut self) -> &mut T {
        self.all.entry(TypeId::of::<T>()).or_insert_with(|| Box::new(T::default())).downcast_mut().unwrap()
    }
}

fn what(it: &dyn Any) -> String {
    if let Some(it) = it.downcast_ref::<i32>() { return format!("i32 {it}"); }
    if let Some(it) = it.downcast_ref::<u8>() { return format!("u8 {it}"); }
    if let Some(it) = it.downcast_ref::<&'static str>() { return format!("str {it}"); }
    if let Some(it) = it.downcast_ref::<String>() { return format!("String {it}"); }
    if let Some(it) = it.downcast_ref::<Vec<u8>>() { return format!("bytes {it:?}"); }
    if let Some(it) = it.downcast_ref::<Vec<String>>() { return format!("words {it:?}"); }
    if let Some(it) = it.downcast_ref::<Option<char>>() { return format!("maybe {it:?}"); }
    if let Some(Point { x, y }) = it.downcast_ref() { return format!("point {x} {y}"); }
    if it.is::<()>() { return "nothing".into(); }
    "?".into()
}

fn same<A: 'static, B: 'static>(_: &A, _: &B) -> bool { TypeId::of::<A>() == TypeId::of::<B>() }

#[derive(Debug)]
enum Load { Number(std::num::ParseIntError), Deep { path: &'static str, by: Box<dyn Error> }, Empty }

impl Display for Load {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Load::Number(_) => f.write_str("not a number"),
            Load::Deep { path, .. } => write!(f, "in {path}"),
            Load::Empty => f.pad("empty"),
        }
    }
}

impl Error for Load {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Load::Number(it) => Some(it),
            Load::Deep { by, .. } => Some(&**by),
            Load::Empty => None,
        }
    }
}

impl From<std::num::ParseIntError> for Load {
    fn from(it: std::num::ParseIntError) -> Self { Load::Number(it) }
}

fn number(text: &str) -> Result<i32, Load> {
    if text.is_empty() { return Err(Load::Empty); }
    Ok(text.trim().parse::<i32>()?)
}

fn load(text: &str) -> Result<i32, Box<dyn Error>> {
    if text == "no" { return Err("it is no".into()); }
    if text == "never" { Err(format!("it is {text}"))?; }
    if text == "float" { let it: f32 = "1.x".parse()?; return Ok(it as i32); }
    let it = number(text).map_err(|by| Load::Deep { path: "text", by: by.into() })?;
    Ok(it + 1)
}

fn chain(error: &(dyn Error + 'static)) -> String {
    let mut text = error.to_string();
    let mut next = error.source();
    while let Some(it) = next {
        text += &format!(" < {it}");
        next = it.source();
    }
    text
}

fn kind(error: Box<dyn Error>) -> String {
    match error.downcast::<Load>() {
        Ok(it) => match *it {
            Load::Deep { by, .. } if by.is::<Load>() => format!("deep {:?}", by.downcast_ref::<Load>().unwrap()),
            it => format!("load {it}"),
        },
        Err(it) if it.is::<std::num::ParseFloatError>() => "float".into(),
        Err(it) => format!("other {it:?}"),
    }
}

fn main_like() -> Result<(), impl Error> {
    number("7").and_then(|it| number(&"x".repeat(it as usize))).map(drop)
}

pub fn lines() -> Vec<String> {
    let mut lines = Vec::new();
    let all: Vec<Box<dyn Any>> = vec![Box::new(5), Box::new(5u8), Box::new("a"), Box::new("b".to_owned()),
        Box::new(vec![1u8]), Box::new(vec!["w".to_string()]), Box::new(Some('c')), Box::new(Point { x: 1, y: 2 }), Box::new(()), Box::new(1.5)];
    lines.push(all.iter().map(|it| what(it.as_ref())).collect::<Vec<_>>().join("; "));

    let mut bag = Bag::default();
    let one = bag.put(1);
    let two = bag.put(2);
    bag.put("text");
    bag.or_default::<Name>().0.push_str("na");
    bag.or_default::<Name>().0 += "me";
    *bag.or_default::<u64>() += 3;
    lines.push(format!("{one:?} {two:?} {:?} {:?} {:?} {:?} {}", bag.get::<i32>(), bag.get::<&str>(), bag.get::<Name>(), bag.get::<u8>(), bag.all.len()));
    lines.push(format!("{:?} {:?}", bag.get::<u64>(), bag.get::<String>()));

    let mut parts: Vec<Box<dyn Part>> = vec![Box::new(Point { x: 1, y: 2 }), Box::new(3u8), Box::new('z')];
    for it in &mut parts {
        if let Some(it) = (**it).as_any_mut().downcast_mut::<Point>() { it.x += 10; }
        if let Some(it) = (**it).as_any_mut().downcast_mut::<u8>() { *it *= 2; }
    }
    lines.push(parts.iter().map(|it| (**it).name()).collect());
    let found = parts.iter().filter(|it| (***it).as_any().is::<char>()).count();
    let owned: Vec<_> = parts.into_iter().filter_map(|it| it.into_any().downcast::<Point>().ok()).map(|it| *it).collect();
    lines.push(format!("{found} {owned:?}"));

    lines.push(format!("{} {} {}", same(&1, &2), same(&1, &2u8), same(&vec![1u8], &vec!['a'])));
    lines.push(format!("{} {} {}", TypeId::of::<String>() == TypeId::of::<&str>(), TypeId::of::<Rc<u8>>() == TypeId::of::<Rc<u8>>(), 5i32.type_id() == TypeId::of::<i32>()));
    lines.push(format!("{} {} {}", type_name::<i32>(), type_name::<bool>(), type_name_of_val(&1.5f32)));
    lines.push(format!("{} {}", type_name::<Point>().rsplit("::").next().unwrap(), type_name::<Option<String>>()));
    lines.push(format!("{} {}", type_name::<Vec<(u8, &str)>>(), type_name::<[u8; 4]>()));
    let shared: Rc<dyn Any> = Rc::new(String::from("rc"));
    lines.push(format!("{:?} {}", shared.clone().downcast::<String>(), shared.downcast::<u8>().is_err()));

    for text in ["4", " 8 ", "x", "", "no", "never", "float", "99999999999"] {
        lines.push(match load(text) {
            Ok(it) => format!("ok {it}"),
            Err(error) => { let text = format!("{} | {error:?}", chain(&*error)); text + " | " + &kind(error) }
        });
    }
    lines.push(format!("{:?}", main_like().map_err(|it| it.to_string())));
    lines.push(format!("[{:>7}] [{:-<7}]", Load::Empty, Load::Empty));
    let boxed: Box<dyn Error + Send + Sync> = "sync".into();
    let plain: Box<dyn Error> = boxed;
    lines.push(format!("{plain} {plain:?} {}", plain.source().is_none()));
    let from: Box<dyn Error> = Box::from("from");
    let other: Box<dyn Error> = From::from(Load::Empty);
    lines.push(format!("{from} {other} {:?}", other.downcast_ref::<Load>()));
    let texts = ["1", "x", "3"].map(|it| it.parse::<u8>());
    let good: Result<Vec<u8>, _> = texts.iter().cloned().collect();
    lines.push(format!("{good:?} {:?}", texts.into_iter().flatten().collect::<Vec<_>>()));
    let errors = ["", "300", "-1", "1a"].map(|it| it.parse::<u8>().unwrap_err());
    lines.push(errors.iter().map(|it| format!("{it} {:?}", it.kind())).collect::<Vec<_>>().join("; "));
    lines.push(format!("{} | {} | {}", "x".parse::<bool>().unwrap_err(), "ab".parse::<char>().unwrap_err(), "".parse::<char>().unwrap_err()));
    lines.push(format!("{} | {}", u8::try_from(300).unwrap_err(), char::try_from(0xD800u32).unwrap_err()));
    lines.push(format!("{} | {:?}", fmt::Error, std::str::from_utf8(&vec![65, 0xff]).map_err(|it| (it.valid_up_to(), it.error_len()))));
    let caught = std::panic::catch_unwind(|| 5);
    lines.push(format!("{:?}", caught.ok()));
    lines
}
