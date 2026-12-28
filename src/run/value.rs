//! What the code that is followed works with.
//!
//! What can change is shared, as a `&mut` would be, and only `clone` makes another one.

use std::{
    cell::RefCell,
    cmp::Ordering,
    collections::BTreeMap,
    rc::{Rc, Weak},
};

use syn::{Expr, Signature};

use crate::{Color, Content, Length, StyleRule, read::source::Name};

pub type Shared<T> = Rc<RefCell<T>>;

#[derive(Clone)]
pub enum Value<'a> {
    /// It is only known when the program runs, or nothing here says how to get it.
    Unknown,
    /// `Default::default()`, until something says its type.
    Default,
    Unit,
    Bool(bool),
    Integer(i64),
    Number(f64),
    Text(Rc<str>),
    Char(char),
    Length(Length),
    Color(Hsla),
    /// Also an `Ok`, which is like a `Some`.
    Option(Option<Rc<Value<'a>>>),
    /// An `Err`.
    Error(Rc<Value<'a>>),
    /// Also what goes through one.
    List(Shared<Vec<Value<'a>>>),
    Map(Shared<Map<'a>>),
    Tuple(Rc<Vec<Value<'a>>>),
    Struct(Rc<Struct<'a>>),
    Variant(Rc<Variant<'a>>),
    Closure(Rc<Closure<'a>>),
    Function(Rc<Function<'a>>),
    /// A function that is not in the code, by its path.
    Native(Rc<Vec<String>>),
    /// The one that makes a variant, or a `struct` without names.
    Maker(Rc<(Name, Option<String>)>),
    Element(Shared<Element>),
    Style(Shared<Vec<StyleRule>>),
    /// What GPUI keeps between renders.
    Entity(Rc<Value<'a>>),
    /// `window` and `cx`.
    Context,
    /// Whatever the user put in a slot.
    Slot(Rc<str>),
    /// A `&mut` to something that is not shared by itself, such as a number.
    Place(Rc<Place<'a>>),
}

#[derive(Default)]
pub struct Map<'a> {
    pub entries: Vec<(Value<'a>, Value<'a>)>,
    /// Goes through its keys in their order. The others go in the one they were added.
    pub is_sorted: bool,
}

/// Where a value is, to change it from somewhere else.
pub enum Place<'a> {
    Name(Weak<Scope<'a>>, String),
    Field(Rc<Struct<'a>>, String),
    Item(Shared<Vec<Value<'a>>>, usize),
    /// Maybe there is nothing there yet.
    Entry(Shared<Map<'a>>, Value<'a>),
}

pub struct Struct<'a> {
    pub ty: Name,
    pub fields: RefCell<BTreeMap<String, Value<'a>>>,
}

pub struct Variant<'a> {
    pub ty: Name,
    pub name: String,
    pub fields: Vec<(String, Value<'a>)>,
}

pub struct Closure<'a> {
    pub code: &'a syn::ExprClosure,
    pub at: At<'a>,
}

#[derive(Clone)]
pub struct Function<'a> {
    pub module: &'a Name,
    /// Its `Self`. A method of a trait takes it from what it is called on.
    pub this: Option<Rc<Name>>,
    /// The trait it is of.
    pub of: Option<String>,
    pub sig: &'a Signature,
    pub block: &'a syn::Block,
    pub generics: Generics,
}

/// The types that the generic ones stand for.
pub type Generics = Rc<BTreeMap<String, Name>>;

/// A `div`, or whatever takes styles and children like it.
#[derive(Default)]
pub struct Element {
    pub style: Shared<Vec<StyleRule>>,
    pub children: Vec<Content>,
}

/// From 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hsla {
    pub h: f64,
    pub s: f64,
    pub l: f64,
    pub a: f64,
}

/// Where some code is: what its names mean.
#[derive(Clone)]
pub struct At<'a> {
    pub module: &'a Name,
    pub this: Option<Rc<Name>>,
    pub generics: Generics,
    scope: Rc<Scope<'a>>,
}

#[derive(Default)]
pub struct Scope<'a> {
    names: RefCell<BTreeMap<String, Value<'a>>>,
    parent: Option<Rc<Scope<'a>>>,
}

impl<'a> At<'a> {
    pub fn new(module: &'a Name, this: Option<Rc<Name>>) -> Self {
        Self {
            module,
            this,
            generics: Generics::default(),
            scope: Rc::default(),
        }
    }

    /// A block inside of it.
    pub fn inside(&self) -> Self {
        Self {
            module: self.module,
            this: self.this.clone(),
            generics: self.generics.clone(),
            scope: Rc::new(Scope {
                names: RefCell::default(),
                parent: Some(self.scope.clone()),
            }),
        }
    }

    pub fn bind(&self, name: String, value: Value<'a>) {
        self.scope.names.borrow_mut().insert(name, value);
    }

    pub fn get(&self, name: &str) -> Option<Value<'a>> {
        let mut scope = Some(&self.scope);
        while let Some(here) = scope {
            if let Some(value) = here.names.borrow().get(name) {
                return Some(value.clone());
            }
            scope = here.parent.as_ref();
        }
        None
    }

    /// A `&mut` to a name.
    pub fn place(&self, name: &str) -> Option<Place<'a>> {
        let mut scope = Some(&self.scope);
        while let Some(here) = scope {
            if here.names.borrow().contains_key(name) {
                return Some(Place::Name(Rc::downgrade(here), name.to_owned()));
            }
            scope = here.parent.as_ref();
        }
        None
    }

    pub fn set(&self, name: &str, value: Value<'a>) {
        let mut scope = Some(&self.scope);
        while let Some(here) = scope {
            if let Some(old) = here.names.borrow_mut().get_mut(name) {
                *old = value;
                return;
            }
            scope = here.parent.as_ref();
        }
    }
}

impl<'a> Map<'a> {
    pub fn get(&self, key: &Value<'a>) -> Option<&Value<'a>> {
        let mut entries = self.entries.iter();
        let found = entries.find(|entry| entry.0.equals(key) == Some(true));
        found.map(|entry| &entry.1)
    }

    pub fn insert(&mut self, key: Value<'a>, value: Value<'a>) -> Option<Value<'a>> {
        let mut entries = self.entries.iter_mut();
        if let Some(entry) = entries.find(|entry| entry.0.equals(&key) == Some(true)) {
            return Some(std::mem::replace(&mut entry.1, value));
        }
        let index = if self.is_sorted {
            let is_after =
                |entry: &(Value<'a>, _)| entry.0.compare(&key) == Some(Ordering::Greater);
            self.entries.iter().position(is_after)
        } else {
            None
        };
        let index = index.unwrap_or(self.entries.len());
        self.entries.insert(index, (key, value));
        None
    }

    pub fn remove(&mut self, key: &Value<'a>) -> Option<Value<'a>> {
        let mut entries = self.entries.iter();
        let index = entries.position(|entry| entry.0.equals(key) == Some(true))?;
        Some(self.entries.remove(index).1)
    }
}

impl<'a> Place<'a> {
    pub fn read(&self) -> Value<'a> {
        let found = match self {
            Self::Name(scope, name) => {
                let scope = scope.upgrade();
                scope.and_then(|scope| scope.names.borrow().get(name).cloned())
            }
            Self::Field(value, name) => value.fields.borrow().get(name).cloned(),
            Self::Item(list, index) => list.borrow().get(*index).cloned(),
            Self::Entry(map, key) => map.borrow().get(key).cloned(),
        };
        // It can be another place.
        found.map_or(Value::Unknown, |found| found.read())
    }

    pub fn write(&self, value: Value<'a>) {
        match self {
            Self::Name(scope, name) => {
                if let Some(scope) = scope.upgrade() {
                    scope.names.borrow_mut().insert(name.clone(), value);
                }
            }
            Self::Field(it, name) => {
                it.fields.borrow_mut().insert(name.clone(), value);
            }
            Self::Item(list, index) => {
                if let Some(old) = list.borrow_mut().get_mut(*index) {
                    *old = value;
                }
            }
            Self::Entry(map, key) => {
                map.borrow_mut().insert(key.clone(), value);
            }
        }
    }
}

impl<'a> Value<'a> {
    /// The value itself, when this is where it is.
    pub fn read(&self) -> Self {
        match self {
            Self::Place(place) => place.read(),
            _ => self.clone(),
        }
    }

    /// Whether what is changed in one of its clones is changed in all.
    pub fn is_shared(&self) -> bool {
        !matches!(
            self,
            Self::Default
                | Self::Unit
                | Self::Bool(_)
                | Self::Integer(_)
                | Self::Number(_)
                | Self::Text(_)
                | Self::Char(_)
                | Self::Length(_)
                | Self::Color(_)
                | Self::Option(_)
                | Self::Error(_)
                | Self::Tuple(_)
                | Self::Variant(_)
        )
    }

    /// A `&mut` to this value, which is in `place`.
    pub fn at(self, place: impl FnOnce() -> Place<'a>) -> Self {
        if self.is_shared() {
            return self;
        }
        Self::Place(Rc::new(place()))
    }

    pub fn map(entries: impl IntoIterator<Item = Self>, is_sorted: bool) -> Self {
        let mut map = Map {
            is_sorted,
            ..Map::default()
        };
        for entry in entries {
            if let Self::Tuple(entry) = entry
                && let [key, value] = &entry[..]
            {
                map.insert(key.clone(), value.clone());
            }
        }
        Self::Map(Rc::new(RefCell::new(map)))
    }

    /// As Rust derives it. Nothing when it can't be known.
    pub fn compare(&self, other: &Self) -> Option<Ordering> {
        let all = |one: &[Self], other: &[Self]| {
            for (one, other) in one.iter().zip(other) {
                match one.compare(other)? {
                    Ordering::Equal => {}
                    order => return Some(order),
                }
            }
            Some(one.len().cmp(&other.len()))
        };
        match (self, other) {
            (Self::Place(_), _) | (_, Self::Place(_)) => self.read().compare(&other.read()),
            (Self::Text(one), Self::Text(other)) => Some(one.cmp(other)),
            (Self::Char(one), Self::Char(other)) => Some(one.cmp(other)),
            (Self::Bool(one), Self::Bool(other)) => Some(one.cmp(other)),
            (Self::Length(one), Self::Length(other)) if one.unit() == other.unit() => {
                super::eval::measure(self)?
                    .partial_cmp(&super::eval::measure(&Self::Length(*other))?)
            }
            (Self::Tuple(one), Self::Tuple(other)) => all(one, other),
            (Self::List(one), Self::List(other)) => all(&one.borrow(), &other.borrow()),
            (Self::Option(one), Self::Option(other)) => match (one, other) {
                (Some(one), Some(other)) => one.compare(other),
                _ => Some(one.is_some().cmp(&other.is_some())),
            },
            _ => self.number()?.partial_cmp(&other.number()?),
        }
    }

    pub fn text(text: impl Into<Rc<str>>) -> Self {
        Self::Text(text.into())
    }

    pub fn list(values: impl IntoIterator<Item = Self>) -> Self {
        Self::List(Rc::new(RefCell::new(values.into_iter().collect())))
    }

    pub fn some(value: Self) -> Self {
        Self::Option(Some(Rc::new(value)))
    }

    pub fn option(value: Option<Self>) -> Self {
        Self::Option(value.map(Rc::new))
    }

    pub fn style() -> Self {
        Self::Style(Rc::default())
    }

    pub fn element() -> Self {
        Self::Element(Rc::default())
    }

    pub fn structure(ty: Name, fields: impl IntoIterator<Item = (String, Self)>) -> Self {
        Self::Struct(Rc::new(Struct {
            ty,
            fields: RefCell::new(fields.into_iter().collect()),
        }))
    }

    pub fn truth(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            Self::Default => Some(false),
            Self::Place(place) => place.read().truth(),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Integer(value) => Some(*value as f64),
            Self::Number(value) => Some(*value),
            Self::Default => Some(0.),
            Self::Place(place) => place.read().number(),
            _ => None,
        }
    }

    /// The type its methods are of.
    pub fn ty(&self) -> Option<&Name> {
        match self {
            Self::Struct(value) => Some(&value.ty),
            Self::Variant(value) => Some(&value.ty),
            _ => None,
        }
    }

    /// Another one like it, that changes on its own.
    pub fn copy(&self) -> Self {
        match self {
            Self::List(values) => Self::list(values.borrow().iter().map(Self::copy)),
            Self::Option(Some(value)) => Self::some(value.copy()),
            Self::Error(value) => Self::Error(Rc::new(value.copy())),
            Self::Place(place) => place.read().copy(),
            Self::Map(map) => {
                let map = map.borrow();
                let entries = map.entries.iter();
                let entries = entries.map(|(key, value)| (key.copy(), value.copy()));
                Self::Map(Rc::new(RefCell::new(Map {
                    entries: entries.collect(),
                    is_sorted: map.is_sorted,
                })))
            }
            Self::Tuple(values) => Self::Tuple(Rc::new(values.iter().map(Self::copy).collect())),
            Self::Struct(value) => {
                let fields = value.fields.borrow();
                let fields = fields.iter().map(|(name, it)| (name.clone(), it.copy()));
                Self::structure(value.ty.clone(), fields.collect::<Vec<_>>())
            }
            Self::Variant(value) => Self::Variant(Rc::new(Variant {
                ty: value.ty.clone(),
                name: value.name.clone(),
                fields: value
                    .fields
                    .iter()
                    .map(|(name, it)| (name.clone(), it.copy()))
                    .collect(),
            })),
            Self::Style(rules) => Self::Style(Rc::new(RefCell::new(rules.borrow().clone()))),
            _ => self.clone(),
        }
    }

    /// Nothing when it can't be known.
    pub fn equals(&self, other: &Self) -> Option<bool> {
        if let (Some(one), Some(other)) = (self.number(), other.number()) {
            return Some(one == other);
        }
        let all = |one: &[Self], other: &[Self]| {
            if one.len() != other.len() {
                return Some(false);
            }
            let mut same = Some(true);
            for (one, other) in one.iter().zip(other) {
                match one.equals(other) {
                    Some(true) => {}
                    Some(false) => return Some(false),
                    None => same = None,
                }
            }
            same
        };
        match (self, other) {
            (Self::Unit, Self::Unit) => Some(true),
            (Self::Place(_), _) | (_, Self::Place(_)) => self.read().equals(&other.read()),
            (Self::Text(one), Self::Text(other)) => Some(one == other),
            (Self::Char(one), Self::Char(other)) => Some(one == other),
            (Self::Error(one), Self::Error(other)) => one.equals(other),
            (Self::Error(_), Self::Option(_)) | (Self::Option(_), Self::Error(_)) => Some(false),
            (Self::Length(one), Self::Length(other)) => Some(one == other),
            (Self::Color(one), Self::Color(other)) => Some(one == other),
            (Self::Option(one), Self::Option(other)) => match (one, other) {
                (Some(one), Some(other)) => one.equals(other),
                (None, None) => Some(true),
                _ => Some(false),
            },
            (Self::List(one), Self::List(other)) => all(&one.borrow(), &other.borrow()),
            (Self::Tuple(one), Self::Tuple(other)) => all(one, other),
            (Self::Variant(one), Self::Variant(other)) => {
                if one.name != other.name {
                    return Some(false);
                }
                let values = |it: &Variant<'a>| -> Vec<_> {
                    it.fields.iter().map(|field| field.1.clone()).collect()
                };
                all(&values(one), &values(other))
            }
            (Self::Struct(one), Self::Struct(other)) if one.ty == other.ty => {
                let values =
                    |it: &Struct<'a>| -> Vec<_> { it.fields.borrow().values().cloned().collect() };
                all(&values(one), &values(other))
            }
            _ => match (self.truth(), other.truth()) {
                (Some(one), Some(other)) => Some(one == other),
                _ => None,
            },
        }
    }
}

impl Hsla {
    pub fn new(h: f64, s: f64, l: f64, a: f64) -> Self {
        let [h, s, l, a] = [h, s, l, a].map(|it| it.clamp(0., 1.));
        Self { h, s, l, a }
    }

    pub fn of(color: Color) -> Self {
        let [r, g, b, a] = color.0.to_be_bytes().map(|it| f64::from(it) / 255.);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let (l, range) = ((most + least) / 2., most - least);
        if range == 0. {
            return Self { h: 0., s: 0., l, a };
        }
        let h = if most == r {
            ((g - b) / range).rem_euclid(6.)
        } else if most == g {
            (b - r) / range + 2.
        } else {
            (r - g) / range + 4.
        };
        let s = range / (1. - (2. * l - 1.).abs());
        Self { h: h / 6., s, l, a }
    }

    pub fn color(self) -> Color {
        let chroma = (1. - (2. * self.l - 1.).abs()) * self.s;
        let channel = |shift: f64| {
            let k = (shift + self.h * 12.).rem_euclid(12.);
            let value = self.l - chroma / 2. * (k - 3.).min(9. - k).clamp(-1., 1.);
            (value * 255.).round() as u8
        };
        let a = (self.a * 255.).round() as u8;
        Color(u32::from_be_bytes([
            channel(0.),
            channel(8.),
            channel(4.),
            a,
        ]))
    }
}

/// Without the parentheses and references around it.
pub fn bare(mut expression: &Expr) -> &Expr {
    loop {
        expression = match expression {
            Expr::Paren(it) => &it.expr,
            Expr::Group(it) => &it.expr,
            Expr::Reference(it) => &it.expr,
            _ => return expression,
        };
    }
}

#[test]
fn colors_go_and_come_back() {
    for color in [
        0x3366ff80, 0xffffffff, 0, 0x10a37fff, 0xff0000ff, 0x7f7f7fff,
    ] {
        assert_eq!(Hsla::of(Color(color)).color(), Color(color));
    }
}
