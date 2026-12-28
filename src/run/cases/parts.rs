//! Things whose parts are of any type, and what goes wrong with them.

use std::{
    any::{Any, TypeId, type_name},
    borrow::Cow,
    collections::BTreeMap,
    error::Error,
    fmt::{self, Debug, Display},
    marker::PhantomData,
    num::ParseFloatError,
    str::FromStr,
};


type Failure = Box<dyn Error>;

/// Whatever something of the world can have.
trait Part: Any + Debug {
    fn name(&self) -> &'static str;
    fn any(&self) -> &dyn Any;
    fn any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Any + Debug> Part for T {
    fn name(&self) -> &'static str {
        type_name::<T>().rsplit("::").next().unwrap_or_default()
    }

    fn any(&self) -> &dyn Any {
        self
    }

    fn any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct At(f32, f32);

#[derive(Clone, Copy, Debug)]
struct Speed(f32, f32);

#[derive(Debug)]
struct Face(char);

#[derive(Debug, Default)]
struct Hits(u32);

/// It has two numbers.
trait Pair: Part + Sized {
    fn pair(x: f32, y: f32) -> Self;
}

impl Pair for At {
    fn pair(x: f32, y: f32) -> Self {
        At(x, y)
    }
}

impl Pair for Speed {
    fn pair(x: f32, y: f32) -> Self {
        Speed(x, y)
    }
}

#[derive(Debug)]
enum Wrong {
    Number { text: String, by: ParseFloatError },
    Missing(&'static str),
    Face(String),
    Part(char),
}

impl Display for Wrong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number { text, .. } => write!(f, "{text:?} is not a number"),
            Self::Missing(what) => write!(f, "it has no {what}"),
            Self::Face(text) => write!(f, "{} letters for a face", text.chars().count()),
            Self::Part(it) => write!(f, "nobody knows {} ({})", it.escape_unicode(), it),
        }
    }
}

impl Error for Wrong {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Number { by, .. } => Some(by),
            _ => None,
        }
    }
}

#[derive(Debug)]
struct InThing {
    index: usize,
    by: Failure,
}

impl Display for InThing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "thing {}", self.index + 1)
    }
}

impl Error for InThing {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&*self.by)
    }
}

fn number(text: &str) -> Result<f32, Wrong> {
    let plain: Cow<str> = match text.contains(',') {
        true => text.replace(',', ".").into(),
        false => text.into(),
    };
    f32::from_str(&plain).map_err(|by| Wrong::Number { text: plain.into_owned(), by })
}

fn pair<T: Pair>(text: &str) -> Result<Box<dyn Part>, Failure> {
    let (x, y) = text.split_once(':').ok_or("a pair is as 1:2")?;
    Ok(Box::new(T::pair(number(x)?, number(y)?)))
}

/// Its parts, one of each type.
#[derive(Debug, Default)]
struct Thing(Vec<Box<dyn Part>>);

impl Thing {
    fn get<T: Any>(&self) -> Option<&T> {
        self.0.iter().find_map(|it| (**it).any().downcast_ref())
    }

    fn get_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.0.iter_mut().find_map(|it| (**it).any_mut().downcast_mut())
    }

    fn need<T: Any>(&self) -> Result<&T, Wrong> {
        let name = type_name::<T>().rsplit("::").next().unwrap_or_default();
        self.get().ok_or(Wrong::Missing(name))
    }

    fn put<T: Part>(&mut self, part: T) {
        match self.get_mut::<T>() {
            Some(old) => *old = part,
            None => self.0.push(Box::new(part)),
        }
    }
}

impl FromStr for Thing {
    type Err = Failure;

    /// `@1:2 >0,5:0 ☺`
    fn from_str(text: &str) -> Result<Self, Failure> {
        let mut parts = Vec::new();
        for piece in text.split_whitespace() {
            let mut letters = piece.chars();
            let part = match letters.next() {
                Some('@') => pair::<At>(letters.as_str())?,
                Some('>') => pair::<Speed>(letters.as_str())?,
                Some(it) if it.is_alphabetic() || !it.is_ascii() => match letters.next() {
                    None => Box::new(Face(it)),
                    Some(_) => return Err(Wrong::Face(piece.to_owned()).into()),
                },
                Some(it) => Err(Wrong::Part(it))?,
                None => continue,
            };
            parts.push(part);
        }
        Ok(Thing(parts))
    }
}

/// What is only one for all, by its type.
#[derive(Default)]
struct World {
    things: Vec<Thing>,
    only: BTreeMap<TypeId, Box<dyn Any>>,
}

struct Ticks<T>(u32, PhantomData<T>);

impl World {
    fn only<T: Default + 'static>(&mut self) -> &mut T {
        let slot = self.only.entry(TypeId::of::<T>()).or_insert_with(|| Box::<T>::default());
        slot.downcast_mut().expect("it is by its type")
    }

    fn run(&mut self, name: &str, system: &dyn Fn(&mut World) -> Result<(), Failure>) {
        if let Err(by) = system(self) {
            let text = match by.downcast::<Wrong>() {
                Ok(wrong) => format!("{name}: {wrong}"),
                Err(other) => format!("{name}: {}", chain(&*other)),
            };
            let log = self.only::<Vec<String>>();
            if log.last() != Some(&text) {
                log.push(text);
            }
        }
    }
}

fn moves(world: &mut World) -> Result<(), Failure> {
    for thing in &mut world.things {
        let Some(&Speed(x, y)) = thing.get() else { continue };
        let at = *thing.need::<At>()?;
        thing.put(At(at.0 + x, at.1 + y));
    }
    *world.only::<u32>() += 1;
    Ok(())
}

fn walls(world: &mut World) -> Result<(), Failure> {
    let mut hits = 0;
    for (index, thing) in world.things.iter_mut().enumerate() {
        let at = *thing.need::<At>().map_err(|by| InThing { index, by: by.into() })?;
        let inside = At(at.0.clamp(0., 11.), at.1.clamp(0., 5.));
        if inside == at {
            continue;
        }
        if let Some(speed) = thing.get_mut::<Speed>() {
            *speed = Speed(
                if inside.0 == at.0 { speed.0 } else { -speed.0 },
                if inside.1 == at.1 { speed.1 } else { -speed.1 },
            );
        }
        thing.put(inside);
        let times = thing.get::<Hits>().map_or(0, |it| it.0);
        thing.put(Hits(times + 1));
        hits += 1;
    }
    if hits > 1 {
        Err(format!("{hits} hits at once"))?;
    }
    Ok(())
}

fn chain(error: &(dyn Error + 'static)) -> String {
    std::iter::successors(Some(error), |it| (*it).source())
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ← ")
}


pub fn lines() -> Vec<String> {
    let mut lines = Vec::new();
    let mut t: Thing = "@1:2 >1:0,5 z".parse().unwrap();
    lines.push(format!("{:?} {:?} {:?}", t.get::<At>(), t.get::<Speed>(), t.get::<Hits>()));
    lines.push(format!("{:?}", t.get_mut::<Speed>()));
    lines.push(format!("{:?} {}", t.need::<Speed>(), t.need::<Hits>().unwrap_err()));
    t.put(At(5., 6.));
    lines.push(format!("{t:?}"));
    t.put(Hits(1));
    lines.push(format!("{t:?}"));
    if let Some(&Speed(x, y)) = t.get() { lines.push(format!("{x} {y}")); }
    let times = t.get::<Hits>().map_or(0, |it| it.0);
    t.put(Hits(times + 1));
    lines.push(format!("{t:?}"));
    let mut w = World::default();
    w.things.push(t);
    *w.only::<u32>() += 1;
    w.only::<Vec<String>>().push("a".into());
    lines.push(format!("{}", w.only::<u32>())); lines.push(format!("{:?}", w.only::<Vec<String>>())); lines.push(format!("{}", w.only.len()));
    w.only.insert(TypeId::of::<Ticks<At>>(), Box::new(Ticks::<At>(7, PhantomData)));
    lines.push(format!("{:?} {}", w.only.values().find_map(|it| it.downcast_ref::<Ticks<At>>()).map(|it| it.0), w.only.len()));
    w.run("moves", &moves);
    w.run("walls", &walls);
    lines.push(format!("{:?}", w.things)); lines.push(format!("{:?}", w.only::<Vec<String>>()));
    w.things.push(">1:1".parse().unwrap());
    w.run("moves", &moves);
    w.run("walls", &walls);
    lines.push(format!("{:?}", w.things)); lines.push(format!("{:?}", w.only::<Vec<String>>()));
    lines
}
