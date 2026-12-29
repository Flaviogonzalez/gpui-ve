//! What the code that is followed works with.
//!
//! What a `&mut` leads to is a [`Place`]. The rest of the references are the value itself, because
//! nothing can change while they are there.

use std::{
    cell::{OnceCell, RefCell},
    collections::VecDeque,
    hash::DefaultHasher,
    rc::{Rc, Weak},
    time::Duration,
};

use syn::Signature;

use super::{
    ty::{Float, Ty, Whole},
    wait::Task,
};
use crate::{Color, Content, Length, StyleRule, read::source::Name};

pub type Shared<T> = Rc<RefCell<T>>;

pub fn shared<T>(value: T) -> Shared<T> {
    Rc::new(RefCell::new(value))
}

/// The letters of a `&str`, a `String` or a `SharedString`. Only who asks for the type can tell.
#[derive(Clone)]
pub struct Text {
    pub text: Rc<str>,
    pub ty: &'static str,
}

impl std::ops::Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

#[derive(Clone)]
pub enum Value<'a> {
    /// It is only known when the program runs, or nothing here says how to get it.
    Unknown,
    /// `Default::default()`, until something says its type.
    Default,
    Unit,
    Bool(bool),
    Integer(i128, Whole),
    Number(f64, Float),
    Text(Text),
    Char(char),
    Length(Length),
    Color(Hsla),
    Duration(Duration),
    Option(Option<Rc<Value<'a>>>),
    /// An `Ok`.
    Good(Rc<Value<'a>>),
    /// An `Err`.
    Error(Rc<Value<'a>>),
    List(Rc<List<'a>>),
    Map(Shared<Map<'a>>),
    /// What gives values one at a time, when they are asked.
    Iter(Shared<Iter<'a>>),
    Range(Rc<Range<'a>>),
    Tuple(Rc<Vec<Value<'a>>>),
    Struct(Rc<Struct<'a>>),
    Variant(Rc<Variant<'a>>),
    Closure(Rc<Closure<'a>>),
    Function(Rc<Function<'a>>),
    /// A function that is not in the code, by its path.
    Native(Rc<Vec<String>>),
    /// The one that makes a variant, or a `struct` without names.
    Maker(Rc<(Ty, Option<String>)>),
    /// `Rc` and `Arc`.
    Counted(Rc<Value<'a>>),
    Weak(Weak<Value<'a>>),
    /// What an `async` gives, that is followed when someone waits for it.
    Task(Rc<Task<'a>>),
    /// What can change even when it is not `mut`.
    Cell(Rc<Cell<'a>>),
    /// A `DefaultHasher`, while all that it was given is known.
    Hasher(Shared<Option<DefaultHasher>>),
    /// Where `Display` writes.
    Formatter(Shared<Formatter>),
    Element(Shared<Element>),
    Style(Shared<Vec<StyleRule>>),
    /// What GPUI keeps between renders.
    Entity(Rc<Value<'a>>),
    /// `window` and `cx`.
    Context,
    /// Whatever the user put in a slot.
    Slot(Rc<str>),
    /// Which place of the memory it leads to, and the type it is of.
    Pointer(i128, Rc<Ty>),
    /// A `&mut`.
    Place(Rc<Place<'a>>),
}

pub type Values<'a> = Vec<Value<'a>>;

impl Kind {
    /// The ones that are only one after the other, and grow.
    pub fn grows(self) -> bool {
        matches!(self, Self::Vec | Self::Ring | Self::Linked)
    }

    /// The one of a type.
    pub fn of(name: &str) -> Option<Self> {
        Some(match name {
            "Vec" | "SmallVec" => Self::Vec,
            "VecDeque" => Self::Ring,
            "LinkedList" => Self::Linked,
            "HashSet" => Self::Set,
            "BTreeSet" => Self::Sorted,
            "BinaryHeap" => Self::Heap,
            _ => return None,
        })
    }
}

/// Which list it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Vec,
    /// A `VecDeque`.
    Ring,
    /// A `LinkedList`.
    Linked,
    /// It is copied, and not moved.
    Array,
    /// `&mut list[1..3]`: what it has are the places of the other.
    View,
    Set,
    /// A `BTreeSet`.
    Sorted,
    /// The last one is the greatest.
    Heap,
    /// `collect()`, until something says what it makes.
    Loose,
}

pub struct List<'a> {
    pub kind: Kind,
    values: RefCell<Values<'a>>,
}

#[derive(Default)]
pub struct Map<'a> {
    pub entries: Vec<(Value<'a>, Value<'a>)>,
    /// Goes through its keys in their order. The others go in the one they were added.
    pub is_sorted: bool,
    /// What makes its hashers, if the code says it.
    pub hasher: Option<Value<'a>>,
}

#[derive(Default)]
pub struct Range<'a> {
    pub start: Option<Value<'a>>,
    pub end: Option<Value<'a>>,
    pub is_closed: bool,
}

pub struct Cell<'a> {
    pub ty: &'static str,
    pub value: Shared<Value<'a>>,
    /// Who makes its value, the first time that someone asks for it, and of what type it is.
    pub make: RefCell<Option<(Value<'a>, Ty)>>,
    /// It is where something of another already was, as with `Cell::from_mut`.
    pub is_over: bool,
    pub lock: Lock,
}

#[derive(Default)]
pub struct Formatter {
    pub text: String,
    pub spec: Spec,
}

/// What `{:>8.2}` asks for.
#[derive(Clone, Debug, Default)]
pub struct Spec {
    pub fill: Option<char>,
    pub align: Option<char>,
    pub plus: bool,
    pub minus: bool,
    pub alternate: bool,
    pub zeros: bool,
    pub width: Option<usize>,
    pub places: Option<usize>,
    /// `x`, `b`, `?` and the others.
    pub how: String,
}

/// How values are given. What they are taken from is in the first value.
#[derive(Clone)]
pub enum Iter<'a> {
    /// While one is being asked for, so it can't be asked for another.
    Busy,
    Items(VecDeque<Value<'a>>),
    Numbers {
        next: i128,
        /// The one after the last.
        end: Option<i128>,
        by: i128,
        like: Like,
    },
    Map(Value<'a>, Value<'a>, Ty),
    Filter(Value<'a>, Value<'a>),
    FilterMap(Value<'a>, Value<'a>),
    Flat {
        from: Value<'a>,
        by: Option<Value<'a>>,
        front: Option<Value<'a>>,
        back: Option<Value<'a>>,
    },
    TakeWhile(Value<'a>, Value<'a>),
    SkipWhile(Value<'a>, Option<Value<'a>>),
    MapWhile(Value<'a>, Value<'a>),
    Inspect(Value<'a>, Value<'a>),
    Scan(Value<'a>, Shared<Value<'a>>, Value<'a>),
    Take(Value<'a>, usize),
    Skip(Value<'a>, usize),
    StepBy(Value<'a>, usize, bool),
    Enumerate(Value<'a>, usize),
    Zip(Value<'a>, Value<'a>),
    Chain(Value<'a>, Value<'a>),
    Rev(Value<'a>),
    /// With another reference taken out of each one.
    Copied(Value<'a>),
    Peek(Value<'a>, Option<Option<Value<'a>>>),
    Cycle(Value<'a>, Value<'a>),
    Repeat(Value<'a>),
    Calls(Value<'a>),
    /// `from_fn`, that ends with a `None`.
    Asks(Value<'a>),
    Successors(Option<Value<'a>>, Value<'a>),
    /// Something of the code, that has its own `next`.
    Own(Value<'a>),
    /// What a reader of `std::io` has.
    Read(Value<'a>, Part),
}

/// What is taken each time from a reader.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Byte,
    Line,
    Until(u8),
}

#[derive(Clone, Copy)]
pub enum Like {
    Whole(Whole),
    Char,
}

/// Where a value is, to change it from somewhere else.
pub enum Place<'a> {
    Slot(Shared<Value<'a>>),
    Field(Rc<Struct<'a>>, String),
    Item(Rc<List<'a>>, usize),
    /// Maybe there is nothing there yet.
    Entry(Shared<Map<'a>>, Value<'a>),
    /// What a lock has, while someone has it.
    Guard(Shared<Value<'a>>, Guard<'a>),
    /// From one byte to another of a text. What is put there takes the same.
    Text(Rc<Place<'a>>, usize, usize),
    /// Inside of a value that is not shared: a field, or what a `Some` has.
    Part(Rc<Place<'a>>, usize),
}

/// Who has a lock. It goes back when nobody has this.
pub struct Guard<'a> {
    pub cell: Rc<Cell<'a>>,
    pub is_write: bool,
    pub is_gone: std::cell::Cell<bool>,
    pub is_panicking: Rc<std::cell::Cell<bool>>,
    /// It already was when this was taken.
    pub was_panicking: bool,
}

impl Guard<'_> {
    pub fn leave(&self) {
        if self.is_gone.replace(true) {
            return;
        }
        let lock = &self.cell.lock;
        match self.is_write {
            true => lock.writer.set(None),
            false => lock.readers.update(|it| it.saturating_sub(1)),
        }
    }
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        if self.is_write && !self.is_gone.get() && !self.was_panicking && self.is_panicking.get() {
            self.cell.lock.is_poisoned.set(true);
        }
        self.leave();
    }
}

/// Who has a `Mutex` or a `RwLock`, by the number of the thread.
#[derive(Default)]
pub struct Lock {
    pub writer: std::cell::Cell<Option<usize>>,
    pub readers: std::cell::Cell<usize>,
    pub is_poisoned: std::cell::Cell<bool>,
}

pub struct Struct<'a> {
    pub ty: Ty,
    /// In the order they are declared.
    pub fields: RefCell<Fields<'a>>,
    /// Where it goes when nobody has it any more, if it has something to do then.
    pub gone: Gone<'a>,
}

/// The ones that nobody has any more, and whose `drop` has not been followed yet.
pub type Gone<'a> = OnceCell<Shared<Values<'a>>>;

impl Drop for Struct<'_> {
    fn drop(&mut self) {
        if let Some(gone) = self.gone.take() {
            let it = Value::structure(std::mem::take(&mut self.ty), self.fields.take());
            gone.borrow_mut().push(it);
        }
    }
}

pub type Fields<'a> = Vec<(String, Value<'a>)>;

pub struct Variant<'a> {
    pub ty: Ty,
    pub name: String,
    /// Which one of the `enum` it is.
    pub index: usize,
    pub fields: Fields<'a>,
    pub gone: Gone<'a>,
}

impl Drop for Variant<'_> {
    fn drop(&mut self) {
        if let Some(gone) = self.gone.take() {
            let it = Value::Variant(Rc::new(Variant {
                ty: std::mem::take(&mut self.ty),
                name: std::mem::take(&mut self.name),
                index: self.index,
                fields: std::mem::take(&mut self.fields),
                gone: Gone::new(),
            }));
            gone.borrow_mut().push(it);
        }
    }
}

pub struct Closure<'a> {
    pub code: &'a syn::ExprClosure,
    pub at: At<'a>,
}

#[derive(Clone)]
pub struct Function<'a> {
    pub module: &'a Name,
    /// Its `Self`. A method of a trait takes it from what it is called on.
    pub this: Option<Rc<Ty>>,
    /// The trait it is of.
    pub of: Option<String>,
    /// The generic types of its `impl`, and what they are in there.
    pub block: Option<&'a syn::ItemImpl>,
    pub sig: &'a Signature,
    pub body: &'a syn::Block,
    pub generics: Generics,
}

/// The types that the generic ones stand for.
pub type Generics = Rc<Vec<(String, Ty)>>;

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
    pub this: Option<Rc<Ty>>,
    pub generics: Generics,
    /// What `return` gives here, for `?`.
    pub returns: Rc<Ty>,
    /// The `impl` it is in.
    pub block: Option<&'a syn::ItemImpl>,
    scope: Rc<Scope<'a>>,
    /// How many names of its scope can be seen from here. The ones that come after a closure
    /// can be called as one that it uses.
    seen: usize,
}

struct Local<'a> {
    name: String,
    value: Shared<Value<'a>>,
    /// If the code says it.
    ty: Rc<Ty>,
    /// An `Rc` that is not a reference to one.
    is_own: bool,
}

#[derive(Default)]
pub struct Scope<'a> {
    names: RefCell<Vec<Local<'a>>>,
    parent: Option<(Rc<Scope<'a>>, usize)>,
}

impl<'a> At<'a> {
    pub fn new(module: &'a Name, this: Option<Rc<Ty>>) -> Self {
        Self {
            module,
            this,
            generics: Generics::default(),
            returns: Rc::default(),
            block: None,
            scope: Rc::default(),
            seen: usize::MAX,
        }
    }

    /// What is seen now, whatever comes after.
    pub fn until_now(&self) -> Self {
        let count = self.scope.names.borrow().len();
        Self {
            seen: self.seen.min(count),
            ..self.clone()
        }
    }

    /// A block inside of it.
    pub fn inside(&self) -> Self {
        Self {
            scope: Rc::new(Scope {
                names: RefCell::default(),
                parent: Some((self.scope.clone(), self.until_now().seen)),
            }),
            seen: usize::MAX,
            ..self.clone()
        }
    }

    /// The same place in the code, without any name.
    pub fn alone(&self) -> Self {
        Self {
            scope: Rc::default(),
            seen: usize::MAX,
            ..self.clone()
        }
    }

    /// The last one with a name is the one that counts, and the others are still where they are.
    pub fn bind(&self, name: String, value: Value<'a>) {
        self.scope.names.borrow_mut().push(Local {
            name,
            value: shared(value),
            ty: Rc::default(),
            is_own: false,
        });
    }

    /// The type of the last name, when it is that one.
    pub fn say(&self, name: &str, ty: &Ty) {
        let mut names = self.scope.names.borrow_mut();
        if let Some(last) = names.last_mut().filter(|it| it.name == name) {
            last.ty = Rc::new(ty.clone());
        }
    }

    /// Whether one of the names of this same scope is like that.
    pub fn any(&self, mut is: impl FnMut(&Value<'a>) -> bool) -> bool {
        let names = self.scope.names.borrow();
        names.iter().any(|it| is(&it.value.borrow()))
    }

    /// The last name is an owner of what it has, and not a reference to it.
    pub fn own(&self, name: &str) {
        let mut names = self.scope.names.borrow_mut();
        if let Some(last) = names.last_mut().filter(|it| it.name == name) {
            last.is_own = true;
        }
    }

    pub fn is_own(&self, name: &str) -> bool {
        self.local(name, |it| it.is_own).unwrap_or(false)
    }

    /// Takes the last name out, unless someone can still ask for it.
    pub fn leave(&self) -> Option<Value<'a>> {
        if Rc::strong_count(&self.scope) > 1 && !self.is_only_of_its_own() {
            return None;
        }
        let last = self.scope.names.borrow_mut().pop()?;
        Some(last.value.replace(Value::Unknown))
    }

    /// Whether the others that have this scope are what its own names have: a closure, or an
    /// `async`, that only looks at them. They end with it.
    fn is_only_of_its_own(&self) -> bool {
        // How many times each scope is had from here.
        let mut seen: Vec<(Rc<Scope<'a>>, usize)> = vec![(self.scope.clone(), 1)];
        let mut see = |at: &At<'a>| {
            let mut scope = at.scope.clone();
            loop {
                if let Some(it) = seen.iter_mut().find(|it| Rc::ptr_eq(&it.0, &scope)) {
                    it.1 += 1;
                    break;
                }
                seen.push((scope.clone(), 1));
                match &scope.parent {
                    Some((parent, _)) => scope = parent.clone(),
                    None => break,
                }
            }
        };
        for local in &*self.scope.names.borrow() {
            local.value.borrow().each_scope(&mut see);
        }
        // What is around it is of others too.
        let mut around = Vec::new();
        let mut parent = self.scope.parent.as_ref();
        while let Some((it, _)) = parent {
            around.push(Rc::as_ptr(it));
            parent = it.parent.as_ref();
        }
        seen.iter().all(|(scope, times)| {
            // The one of this list, and the one of `scope` here.
            around.contains(&Rc::as_ptr(scope)) || Rc::strong_count(scope) == times + 1
        })
    }

    fn local<T>(&self, name: &str, get: impl Fn(&Local<'a>) -> T) -> Option<T> {
        let mut scope = Some((&self.scope, self.seen));
        while let Some((here, seen)) = scope {
            let names = here.names.borrow();
            let mut names = names[..names.len().min(seen)].iter();
            if let Some(local) = names.rfind(|it| it.name == name) {
                return Some(get(local));
            }
            scope = here.parent.as_ref().map(|it| (&it.0, it.1));
        }
        None
    }

    pub fn slot(&self, name: &str) -> Option<Shared<Value<'a>>> {
        self.local(name, |it| it.value.clone())
    }

    pub fn ty(&self, name: &str) -> Option<Rc<Ty>> {
        self.local(name, |it| it.ty.clone())
    }

    pub fn get(&self, name: &str) -> Option<Value<'a>> {
        self.slot(name).map(|slot| slot.borrow().clone())
    }

    pub fn generic(&self, name: &str) -> Option<&Ty> {
        let mut generics = self.generics.iter();
        generics.find(|it| it.0 == name).map(|it| &it.1)
    }
}

impl<'a> List<'a> {
    pub fn any(&self, is: impl FnMut(&Value<'a>) -> bool) -> bool {
        self.values.borrow().iter().any(is)
    }

    pub fn new(kind: Kind, values: Values<'a>) -> Rc<Self> {
        Rc::new(Self {
            kind,
            values: RefCell::new(values),
        })
    }

    pub fn len(&self) -> usize {
        self.values.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn all(&self) -> Values<'a> {
        let values = self.values.borrow();
        match self.kind {
            Kind::View => values.iter().map(Value::read).collect(),
            _ => values.clone(),
        }
    }

    pub fn get(&self, index: usize) -> Option<Value<'a>> {
        let value = self.values.borrow().get(index).cloned()?;
        Some(match self.kind {
            Kind::View => value.read(),
            _ => value,
        })
    }

    pub fn put(&self, index: usize, value: Value<'a>) {
        if self.kind == Kind::View {
            if let Some(Value::Place(place)) = self.values.borrow().get(index) {
                place.write(value);
            }
        } else if let Some(old) = self.values.borrow_mut().get_mut(index) {
            *old = value;
        }
    }

    pub fn put_all(&self, values: Values<'a>) {
        if self.kind == Kind::View {
            let all = values.into_iter().enumerate();
            all.for_each(|(index, value)| self.put(index, value));
        } else {
            *self.values.borrow_mut() = values;
        }
    }

    /// To add or take. A part of another list can't do that.
    pub fn change<T>(&self, change: impl FnOnce(&mut Values<'a>) -> T) -> T {
        change(&mut self.values.borrow_mut())
    }
}

/// A `&mut` to one of a list.
pub fn item<'a>(list: &Rc<List<'a>>, index: usize) -> Value<'a> {
    if list.kind == Kind::View {
        let place = list.values.borrow().get(index).cloned();
        return place.unwrap_or(Value::Unknown);
    }
    Value::Place(Rc::new(Place::Item(list.clone(), index)))
}

impl<'a> Struct<'a> {
    pub fn get(&self, name: &str) -> Option<Value<'a>> {
        let fields = self.fields.borrow();
        let found = fields.iter().find(|field| field.0 == name);
        found.map(|field| field.1.clone())
    }

    pub fn put(&self, name: &str, value: Value<'a>) {
        let mut fields = self.fields.borrow_mut();
        match fields.iter_mut().find(|field| field.0 == name) {
            Some(field) => field.1 = value,
            None => fields.push((name.to_owned(), value)),
        }
    }

    pub fn values(&self) -> Values<'a> {
        let fields = self.fields.borrow();
        fields.iter().map(|field| field.1.clone()).collect()
    }
}

impl<'a> Place<'a> {
    pub fn read(&self) -> Value<'a> {
        let found = match self {
            Self::Slot(slot) | Self::Guard(slot, _) => Some(slot.borrow().clone()),
            Self::Field(value, name) => value.get(name),
            Self::Item(list, index) => list.get(*index),
            Self::Entry(map, key) => map.borrow().at(key),
            Self::Part(whole, index) => whole.read().part(*index),
            Self::Text(whole, start, end) => match whole.read().open() {
                Value::Text(text) => text.get(*start..*end).map(Value::str),
                _ => None,
            },
        };
        // It can be another place.
        found.map_or(Value::Unknown, |found| found.read())
    }

    /// What is there is another reference: writing goes to where that one leads.
    fn next(&self) -> Option<Rc<Place<'a>>> {
        let found = match self {
            Self::Slot(slot) | Self::Guard(slot, _) => slot.borrow().clone(),
            Self::Field(value, name) => value.get(name)?,
            Self::Item(list, index) => list.values.borrow().get(*index).cloned()?,
            _ => return None,
        };
        match found {
            Value::Place(place) => Some(place),
            _ => None,
        }
    }

    pub fn write(&self, value: Value<'a>) {
        if let Some(next) = self.next() {
            return next.write(value);
        }
        match self {
            Self::Slot(slot) | Self::Guard(slot, _) => *slot.borrow_mut() = value,
            Self::Field(it, name) => it.put(name, value),
            Self::Item(list, index) => list.put(*index, value),
            Self::Entry(map, key) => map.borrow_mut().put(key, value),
            Self::Text(whole, start, end) => {
                if let (Value::Text(all), Value::Text(it)) = (whole.read().open(), value) {
                    let mut text = all.to_string();
                    text.replace_range(*start..*end, &it);
                    whole.write(Value::text_as(text, all.ty));
                }
            }
            Self::Part(whole, index) => {
                let old = whole.read();
                if let Value::Struct(it) = &old {
                    let name = it.fields.borrow().get(*index).map(|it| it.0.clone());
                    it.put(&name.unwrap_or_default(), value);
                } else {
                    whole.write(old.with_part(*index, value));
                }
            }
        }
    }
}

impl<'a> Map<'a> {
    /// The value of the same key, that is one of its own.
    fn at(&self, key: &Value<'a>) -> Option<Value<'a>> {
        self.index(key).map(|index| self.entries[index].1.clone())
    }

    fn index(&self, key: &Value<'a>) -> Option<usize> {
        let mut entries = self.entries.iter();
        entries.position(|entry| entry.0.is_same(key))
    }

    fn put(&mut self, key: &Value<'a>, value: Value<'a>) {
        if let Some(index) = self.index(key) {
            self.entries[index].1 = value;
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

    /// Also out of the ones that only count, or that can change.
    pub fn open(&self) -> Self {
        let value = self.shell();
        if let Self::Variant(it) = &value
            && (it.ty.is("Cow") || it.ty.is("PathBuf"))
            && let Some(inside) = it.fields.first()
        {
            return inside.1.open();
        }
        value
    }

    /// The same, but of a `Cow` it says which of the two it is.
    pub fn shell(&self) -> Self {
        match self {
            Self::Place(place) => place.read().shell(),
            Self::Counted(value) => value.shell(),
            Self::Cell(cell) => cell.value.borrow().shell(),
            _ => self.clone(),
        }
    }

    pub fn int(value: impl TryInto<i128>) -> Self {
        Self::Integer(value.try_into().unwrap_or_default(), Whole::Any)
    }

    pub fn pointer(at: i128, ty: Ty) -> Self {
        Self::Pointer(at, Rc::new(ty))
    }

    pub fn size(value: usize) -> Self {
        Self::Integer(value as i128, Whole::Usize)
    }

    pub fn float(value: f64) -> Self {
        Self::Number(value, Float::Any)
    }

    /// A `String`.
    pub fn text(text: impl Into<Rc<str>>) -> Self {
        Self::text_as(text, "String")
    }

    /// A `&str`.
    pub fn str(text: impl Into<Rc<str>>) -> Self {
        Self::text_as(text, "str")
    }

    pub fn text_as(text: impl Into<Rc<str>>, ty: &'static str) -> Self {
        Self::Text(Text {
            text: text.into(),
            ty,
        })
    }

    pub fn known(value: Option<bool>) -> Self {
        value.map_or(Self::Unknown, Self::Bool)
    }

    pub fn list(values: impl IntoIterator<Item = Self>) -> Self {
        Self::of_kind(Kind::Vec, values)
    }

    pub fn of_kind(kind: Kind, values: impl IntoIterator<Item = Self>) -> Self {
        Self::List(List::new(kind, values.into_iter().collect()))
    }

    pub fn iter(iter: Iter<'a>) -> Self {
        Self::Iter(shared(iter))
    }

    pub fn items(values: impl IntoIterator<Item = Self>) -> Self {
        Self::iter(Iter::Items(values.into_iter().collect()))
    }

    pub fn tuple(values: impl IntoIterator<Item = Self>) -> Self {
        Self::Tuple(Rc::new(values.into_iter().collect()))
    }

    pub fn some(value: Self) -> Self {
        Self::Option(Some(Rc::new(value)))
    }

    pub fn option(value: Option<Self>) -> Self {
        Self::Option(value.map(Rc::new))
    }

    pub fn good(value: Self) -> Self {
        Self::Good(Rc::new(value))
    }

    pub fn error(value: Self) -> Self {
        Self::Error(Rc::new(value))
    }

    pub fn style() -> Self {
        Self::Style(Rc::default())
    }

    pub fn element() -> Self {
        Self::Element(Rc::default())
    }

    pub fn cell(ty: &'static str, value: Self) -> Self {
        Self::Cell(Rc::new(Cell {
            ty,
            value: shared(value),
            make: RefCell::default(),
            is_over: false,
            lock: Lock::default(),
        }))
    }

    pub fn structure(ty: Ty, fields: Fields<'a>) -> Self {
        Self::Struct(Rc::new(Struct {
            ty,
            fields: RefCell::new(fields),
            gone: Gone::new(),
        }))
    }

    pub fn truth(&self) -> Option<bool> {
        match self.open() {
            Self::Bool(value) => Some(value),
            Self::Default => Some(false),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Integer(value, Whole::U128) => Some(*value as u128 as f64),
            Self::Integer(value, _) => Some(*value as f64),
            Self::Number(value, _) => Some(*value),
            Self::Default => Some(0.),
            Self::Place(_) | Self::Counted(_) => self.open().number(),
            _ => None,
        }
    }

    pub fn whole(&self) -> Option<i128> {
        match self {
            Self::Integer(value, _) => Some(*value),
            Self::Default => Some(0),
            Self::Place(_) | Self::Counted(_) => self.open().whole(),
            _ => None,
        }
    }

    pub fn count(&self) -> Option<usize> {
        self.whole().and_then(|it| it.try_into().ok())
    }

    /// The type its methods are of.
    pub fn ty(&self) -> Option<&Ty> {
        match self {
            Self::Struct(value) => Some(&value.ty),
            Self::Variant(value) => Some(&value.ty),
            _ => None,
        }
    }

    /// The scopes that it has, when nobody else has it.
    fn each_scope(&self, see: &mut dyn FnMut(&At<'a>)) {
        match self {
            Self::Closure(it) if Rc::strong_count(it) == 1 => see(&it.at),
            Self::Task(it) if Rc::strong_count(it) == 1 => it.each_scope(see),
            Self::Option(Some(it)) | Self::Good(it) | Self::Error(it) | Self::Counted(it)
                if Rc::strong_count(it) == 1 =>
            {
                it.each_scope(see);
            }
            Self::Cell(it) if Rc::strong_count(it) == 1 => it.value.borrow().each_scope(see),
            Self::Tuple(it) if Rc::strong_count(it) == 1 => {
                it.iter().for_each(|it| it.each_scope(see));
            }
            Self::List(it) if Rc::strong_count(it) == 1 => {
                it.values.borrow().iter().for_each(|it| it.each_scope(see));
            }
            Self::Struct(it) if Rc::strong_count(it) == 1 => {
                it.fields
                    .borrow()
                    .iter()
                    .for_each(|it| it.1.each_scope(see));
            }
            Self::Map(it) if Rc::strong_count(it) == 1 => {
                it.borrow()
                    .entries
                    .iter()
                    .for_each(|it| it.1.each_scope(see));
            }
            _ => {}
        }
    }

    /// One of the values it has inside, by the order they have there.
    pub fn part(&self, index: usize) -> Option<Self> {
        match self {
            Self::Option(value) => value.as_deref().cloned(),
            Self::Good(value) | Self::Error(value) => Some((**value).clone()),
            Self::Counted(value) => Some((**value).clone()),
            Self::Tuple(values) => values.get(index).cloned(),
            Self::Variant(value) => value.fields.get(index).map(|it| it.1.clone()),
            Self::Struct(value) => value.fields.borrow().get(index).map(|it| it.1.clone()),
            Self::Range(value) => [&value.start, &value.end].get(index).copied()?.clone(),
            _ => None,
        }
    }

    fn with_part(&self, index: usize, value: Self) -> Self {
        match self {
            Self::Option(_) => Self::some(value),
            Self::Counted(_) => Self::Counted(Rc::new(value)),
            Self::Good(_) => Self::good(value),
            Self::Error(_) => Self::error(value),
            Self::Tuple(values) => {
                let mut values = values.to_vec();
                if let Some(old) = values.get_mut(index) {
                    *old = value;
                }
                Self::tuple(values)
            }
            Self::Range(it) => {
                let (start, end) = match index {
                    0 => (Some(value), it.end.clone()),
                    _ => (it.start.clone(), Some(value)),
                };
                Self::Range(Rc::new(Range {
                    start,
                    end,
                    is_closed: it.is_closed,
                }))
            }
            Self::Variant(it) => {
                let mut fields = it.fields.clone();
                if let Some(old) = fields.get_mut(index) {
                    old.1 = value;
                }
                Self::Variant(Rc::new(Variant {
                    ty: it.ty.clone(),
                    name: it.name.clone(),
                    index: it.index,
                    fields,
                    gone: Gone::new(),
                }))
            }
            _ => self.clone(),
        }
    }

    /// The place of a part, when this is one.
    pub fn place_of(&self, index: usize) -> Option<Self> {
        let Self::Place(place) = self else {
            return None;
        };
        Some(match place.read() {
            Self::Struct(it) => {
                let name = it.fields.borrow().get(index)?.0.clone();
                Self::Place(Rc::new(Place::Field(it, name)))
            }
            Self::List(list) => item(&list, index),
            _ => Self::Place(Rc::new(Place::Part(place.clone(), index))),
        })
    }

    /// Another one like it, that changes on its own. What a `struct` of the code does when it is
    /// cloned by hand is not here.
    pub fn copy(&self) -> Self {
        let fields = |fields: &Fields<'a>| -> Fields<'a> {
            let fields = fields.iter();
            fields.map(|(name, it)| (name.clone(), it.copy())).collect()
        };
        match self {
            Self::List(list) => {
                let kind = match list.kind {
                    Kind::View | Kind::Loose => Kind::Vec,
                    kind => kind,
                };
                Self::of_kind(kind, list.all().iter().map(Self::copy))
            }
            Self::Option(Some(value)) => Self::some(value.copy()),
            Self::Good(value) => Self::good(value.copy()),
            Self::Error(value) => Self::error(value.copy()),
            Self::Place(place) => place.read().copy(),
            Self::Map(map) => {
                let map = map.borrow();
                let entries = map.entries.iter();
                let entries = entries.map(|(key, value)| (key.copy(), value.copy()));
                Self::Map(shared(Map {
                    entries: entries.collect(),
                    is_sorted: map.is_sorted,
                    hasher: map.hasher.clone(),
                }))
            }
            Self::Tuple(values) => Self::tuple(values.iter().map(Self::copy)),
            Self::Struct(it) => Self::structure(it.ty.clone(), fields(&it.fields.borrow())),
            Self::Variant(value) => Self::Variant(Rc::new(Variant {
                ty: value.ty.clone(),
                name: value.name.clone(),
                index: value.index,
                fields: fields(&value.fields),
                gone: Gone::new(),
            })),
            Self::Cell(cell) => Self::cell(cell.ty, cell.value.borrow().copy()),
            Self::Iter(iter) => Self::iter(iter.borrow().copy()),
            Self::Style(rules) => Self::Style(shared(rules.borrow().clone())),
            _ => self.clone(),
        }
    }

    /// Whether it is the same key. The ones of a map were already compared.
    pub fn is_same(&self, other: &Self) -> bool {
        let all = |a: &[Self], b: &[Self]| {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.is_same(b))
        };
        match (self, other) {
            (Self::Unit, Self::Unit) => true,
            (Self::Text(a), Self::Text(b)) => **a == **b,
            (Self::Char(a), Self::Char(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Integer(a, _), Self::Integer(b, _)) => a == b,
            (Self::Pointer(a, _), Self::Pointer(b, _)) => a == b,
            (Self::Option(a), Self::Option(b)) => match (a, b) {
                (Some(a), Some(b)) => a.is_same(b),
                (a, b) => a.is_none() && b.is_none(),
            },
            (Self::Tuple(a), Self::Tuple(b)) => all(a, b),
            (Self::List(a), Self::List(b)) => all(&a.all(), &b.all()),
            (Self::Struct(a), Self::Struct(b)) => Rc::ptr_eq(a, b) || all(&a.values(), &b.values()),
            (Self::Variant(a), Self::Variant(b)) => {
                a.name == b.name
                    && a.fields
                        .iter()
                        .zip(&b.fields)
                        .all(|(a, b)| a.1.is_same(&b.1))
            }
            (Self::Place(_) | Self::Counted(_), _) | (_, Self::Place(_) | Self::Counted(_)) => {
                self.open().is_same(&other.open())
            }
            _ => false,
        }
    }
}

impl<'a> Iter<'a> {
    /// Another one that goes on from the same point.
    fn copy(&self) -> Self {
        let mut other = self.clone();
        match &mut other {
            Self::Flat {
                from, front, back, ..
            } => {
                *from = from.copy_iter();
                for it in [front, back].into_iter().flatten() {
                    *it = it.copy_iter();
                }
            }
            Self::Zip(a, b) | Self::Chain(a, b) | Self::Cycle(a, b) => {
                *a = a.copy_iter();
                *b = b.copy_iter();
            }
            Self::Scan(from, state, _) => {
                *from = from.copy_iter();
                *state = shared(state.clone().borrow().copy());
            }
            Self::Own(from) => *from = from.copy(),
            Self::Map(from, ..)
            | Self::Filter(from, _)
            | Self::FilterMap(from, _)
            | Self::TakeWhile(from, _)
            | Self::SkipWhile(from, _)
            | Self::MapWhile(from, _)
            | Self::Inspect(from, _)
            | Self::Take(from, _)
            | Self::Skip(from, _)
            | Self::StepBy(from, ..)
            | Self::Enumerate(from, _)
            | Self::Rev(from)
            | Self::Copied(from)
            | Self::Peek(from, _) => *from = from.copy_iter(),
            _ => {}
        }
        other
    }
}

impl Value<'_> {
    fn copy_iter(&self) -> Self {
        match self {
            Self::Iter(iter) => Self::iter(iter.borrow().copy()),
            _ => self.clone(),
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

#[test]
fn colors_go_and_come_back() {
    for color in [
        0x3366ff80, 0xffffffff, 0, 0x10a37fff, 0xff0000ff, 0x7f7f7fff,
    ] {
        assert_eq!(Hsla::of(Color(color)).color(), Color(color));
    }
}
