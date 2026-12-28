//! What the code doesn't say, because it is in GPUI or in the standard library.
//!
//! Nothing here is of a catalog. A theme, for example, is only something that the code keeps in a
//! global, which is of GPUI.

mod any;
mod float;
mod format;
mod function;
pub mod gpui;
pub mod hash;
mod heap;
mod hold;
pub mod io;
mod iter;
mod list;
mod number;
pub mod pointer;
mod task;
mod text;
mod whole;
mod written;

use std::{cmp::Ordering, rc::Rc};

use super::{
    call::type_of,
    eval::{Machine, Result},
    ty::{ANY, ARRAY, EACH, SLICE, TUPLE, Ty, Whole},
    value::{
        Fields, Function, Gone, Iter, Kind, Map, Range, Shared, Struct, Value, Values, Variant,
        shared,
    },
};
use crate::{Length, read::source::Name};

pub use self::{
    function::default_of,
    gpui::structure,
    hold::{atomic, cell_of, is_around},
    io::list as list_of,
    number::{arithmetic, measure, whole_result},
    task::{failed, polled, source, tried},
    written::path_text,
};
pub use super::pattern::has_ref;

/// The pixels in a rem, as GPUI has it when nobody changes it.
const REM: f64 = 16.;

/// How long something that doesn't end is followed, or how long a list can be.
pub const ENDLESS: usize = 1_000_000;

/// The type of what `?` is put on: a `Result` or an `Option`.
pub const TRY: &str = "?";

/// For the functions of nobody.
#[cfg(test)]
pub static NOWHERE: Name = Vec::new();

/// A value of an `enum` that is not in the code.
pub fn made<'a>(ty: &str, name: &str, fields: Vec<(String, Value<'a>)>) -> Value<'a> {
    let order = ["Less", "Equal", "Greater"];
    Value::Variant(Rc::new(Variant {
        ty: Ty::new(ty, Vec::new()),
        name: name.to_owned(),
        index: order.iter().position(|it| *it == name).unwrap_or(0),
        fields,
        gone: Gone::new(),
    }))
}

pub fn map<'a>(is_sorted: bool) -> Value<'a> {
    Value::Map(shared(Map {
        entries: Vec::new(),
        is_sorted,
        hasher: None,
    }))
}

/// Where a part of a list starts and ends, if it is inside of it.
pub fn bounds(range: &Range, size: usize) -> Option<(usize, usize)> {
    let start = match &range.start {
        Some(start) => start.count()?,
        None => 0,
    };
    let end = match &range.end {
        Some(end) => end.count()? + usize::from(range.is_closed),
        None => size,
    };
    (start <= end && end <= size).then_some((start, end))
}

/// What says from where to where, whichever way it is written: `1..3` or `(Bound, Bound)`.
pub fn range_of<'a>(value: &Value<'a>) -> Option<Rc<Range<'a>>> {
    let ends = match value.open() {
        Value::Range(range) => return Some(range),
        Value::Tuple(ends) if ends.len() == 2 => ends,
        _ => return None,
    };
    // How far it is from the first, or from the last, that is in it.
    let end = |index: usize, extra: i128| match ends[index].read() {
        Value::Variant(it) if it.ty.is("Bound") => Some(match it.fields.first() {
            Some((_, at)) => {
                let extra = if it.name == "Excluded" {
                    extra
                } else {
                    1 - extra
                };
                Some(Value::Integer(at.whole()? + extra, Whole::Usize))
            }
            None => None,
        }),
        _ => None,
    };
    Some(Rc::new(Range {
        start: end(0, 1)?,
        end: end(1, 0)?,
        is_closed: false,
    }))
}

pub fn ordering<'a>(order: Ordering) -> Value<'a> {
    made("Ordering", &format!("{order:?}"), Vec::new())
}

pub fn order_of(value: &Value) -> Option<Ordering> {
    match value {
        Value::Variant(it) if it.ty.is("Ordering") => match &it.name[..] {
            "Less" => Some(Ordering::Less),
            "Equal" => Some(Ordering::Equal),
            _ => Some(Ordering::Greater),
        },
        // `partial_cmp` gives it inside of a `Some`.
        Value::Option(Some(it)) => order_of(it),
        _ => None,
    }
}

/// A list of letters and texts, as only one text.
pub fn whole<'a>(values: &[Value<'a>]) -> Value<'a> {
    let mut whole = String::new();
    for value in values {
        match value.open() {
            Value::Text(text) => whole += &text,
            Value::Char(char) => whole.push(char),
            _ => return Value::Unknown,
        }
    }
    Value::text(whole)
}

pub fn text_of(value: &Value) -> String {
    match value.open() {
        Value::Text(text) => text.to_string(),
        Value::Char(char) => char.to_string(),
        _ => String::new(),
    }
}

pub fn bytes(values: &[Value]) -> Option<Vec<u8>> {
    let bytes = values.iter().map(|it| it.whole()?.try_into().ok());
    bytes.collect()
}

/// What a method has to be called on, by what is waited of it.
pub fn wanted_of(name: &str, want: &Ty, turbofish: &Ty) -> Ty {
    let asked = if turbofish.is_any() { want } else { turbofish };
    let around = |name: &str, ty: &Ty| Ty::new(name, vec![ty.clone()]);
    match name {
        "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default" => {
            around(TRY, want)
        }
        "ok" | "ok_or" | "ok_or_else" | "map_err" | "or_else" | "or" => around(TRY, want.arg(0)),
        "collect" => match asked.held().foreign() {
            Some("Result" | "Option" | TRY) => around(EACH, &around(TRY, &asked.arg(0).item())),
            _ => around(EACH, &asked.held().item()),
        },
        "sum" | "product" => match asked.foreign() {
            Some("Result" | "Option" | TRY) => around(EACH, &around(TRY, asked.arg(0))),
            _ => around(EACH, asked),
        },
        "rev" | "take" | "skip" | "clone" | "cloned" | "copied" | "chain" | "filter"
        | "peekable" | "inspect" | "step_by" | "skip_while" | "take_while" | "by_ref" | "fuse"
            if want.is(EACH) =>
        {
            want.clone()
        }
        "pow" | "abs" | "min" | "max" | "clamp" | "sqrt" | "clone" | "to_owned"
        | "wrapping_add" | "wrapping_mul" | "wrapping_sub" | "saturating_sub"
        | "saturating_add" | "rem_euclid" | "powi" | "powf" | "round" | "floor" | "ceil"
        | "rotate_left" | "rotate_right" => want.clone(),
        _ => ANY.clone(),
    }
}

/// What everything has, so it is not looked for behind what someone wrote a `Deref` for.
pub fn is_of_all(name: &str) -> bool {
    matches!(
        name,
        "clone"
            | "into"
            | "try_into"
            | "to_owned"
            | "to_string"
            | "eq"
            | "ne"
            | "cmp"
            | "partial_cmp"
            | "borrow"
            | "borrow_mut"
            | "when"
            | "when_some"
            | "when_none"
            | "when_else"
            | "into_element"
            | "into_any_element"
    )
}

/// Whether it changes what it is called on, when that is not shared between who has it.
pub fn changes(value: &Value, name: &str) -> bool {
    if matches!(name, "downcast_mut" | "clone_from") {
        return true;
    }
    match value {
        Value::Option(_) | Value::Good(_) | Value::Error(_) => matches!(
            name,
            "take"
                | "take_if"
                | "as_pin_mut"
                | "as_mut_slice"
                | "replace"
                | "insert"
                | "get_or_insert"
                | "get_or_insert_with"
                | "get_or_insert_default"
                | "as_mut"
                | "as_deref_mut"
                | "iter_mut"
        ),
        Value::Text(_) => matches!(
            name,
            "push"
                | "push_str"
                | "pop"
                | "clear"
                | "truncate"
                | "insert"
                | "insert_str"
                | "remove"
                | "retain"
                | "extend"
                | "drain"
                | "replace_range"
                | "split_off"
                | "make_ascii_uppercase"
                | "make_ascii_lowercase"
                | "reserve"
                | "shrink_to_fit"
                | "write_str"
                | "write_char"
                | "write_fmt"
                | "extend_from_within"
                | "get_mut"
                | "split_at_mut"
                | "split_at_mut_checked"
                | "as_mut_str"
                | "as_mut"
        ),
        Value::Range(_) => matches!(name, "next" | "next_back" | "nth" | "by_ref"),
        Value::Char(_) | Value::Integer(..) => name.starts_with("make_ascii"),
        Value::Bool(_) => name == "toggle",
        Value::Duration(_) => name.ends_with("_assign"),
        Value::Variant(it) if it.ty.is("Cow") => name == "to_mut",
        Value::Variant(it) if it.ty.is("PathBuf") => {
            matches!(name, "push" | "pop" | "set_extension" | "set_file_name")
        }
        // A part of a list is another one when it is only looked at.
        Value::List(_) => {
            name.ends_with("_mut")
                || name.starts_with("sort")
                || name.starts_with("swap")
                || name.starts_with("rotate")
                || name.starts_with("fill")
                || name.starts_with("dedup")
                || name.starts_with("read")
                || name.starts_with("write")
                || name.starts_with("make_ascii")
                || matches!(
                    name,
                    "push"
                        | "consume"
                        | "by_ref"
                        | "push_back"
                        | "push_front"
                        | "pop"
                        | "pop_back"
                        | "pop_front"
                        | "insert"
                        | "remove"
                        | "clear"
                        | "truncate"
                        | "extend"
                        | "extend_from_slice"
                        | "append"
                        | "retain"
                        | "drain"
                        | "splice"
                        | "split_off"
                        | "resize"
                        | "reverse"
                        | "copy_from_slice"
                        | "clone_from_slice"
                )
        }
        Value::Map(_) => matches!(
            name,
            "insert"
                | "remove"
                | "entry"
                | "clear"
                | "retain"
                | "extend"
                | "append"
                | "get_mut"
                | "values_mut"
                | "iter_mut"
                | "drain"
                | "pop_first"
                | "pop_last"
                | "range_mut"
                | "split_off"
                | "first_entry"
                | "last_entry"
        ),
        // Whatever it is, it is made there the first time.
        Value::Default => !matches!(name, "clone" | "into" | "to_string" | "len" | "is_empty"),
        _ => false,
    }
}

/// The types of what a method takes, when they are known by what it is called on.
pub fn given_to(value: &Value, name: &str) -> Vec<Ty> {
    match value.open() {
        value @ (Value::Integer(..) | Value::Number(..)) => number::given_to(&value, name),
        Value::Option(Some(value)) | Value::Good(value) if name.starts_with("unwrap_or") => {
            vec![type_of(&value.open())]
        }
        _ => Vec::new(),
    }
}

/// The types that the code can have methods for, by the names they have there.
fn types(value: &Value) -> Vec<Name> {
    let foreign: &[&str] = match value {
        Value::Context => &["App", "Window", "Context"],
        Value::Entity(_) => &["Entity"],
        Value::Text(it) => match it.ty {
            "str" => &["str", "SharedString", "String"],
            "String" => &["String", "str", "SharedString"],
            "OsString" => &["OsString", "OsStr"],
            "OsStr" => &["OsStr", "OsString"],
            _ => &["SharedString", "str", "String"],
        },
        Value::Char(_) => &["char"],
        Value::Bool(_) => &["bool"],
        Value::Length(_) => &["Pixels", "Rems", "Length"],
        Value::Color(_) => &["Hsla", "Rgba"],
        Value::Integer(_, Whole::Any) => &["i32", "u32", "usize", "i64", "u64", "u8", "f32", "f64"],
        Value::Integer(_, whole) => &[whole.name()],
        Value::Number(..) => match &type_of(value).name[..] {
            [name] if name == "f32" => &["f32"],
            _ => &["f64", "f32"],
        },
        Value::Element(_) => &["Div", "Stateful"],
        Value::Style(_) => &["StyleRefinement"],
        Value::Duration(_) => &["Duration"],
        Value::Option(_) => &["Option"],
        Value::Good(_) | Value::Error(_) => &["Result"],
        Value::Map(it) if it.borrow().is_sorted => &["BTreeMap"],
        Value::Map(_) => &["HashMap"],
        Value::Tuple(_) | Value::Unit => &[TUPLE],
        Value::List(list) => match list.kind {
            Kind::Array => &[ARRAY, SLICE],
            Kind::Set => &["HashSet"],
            Kind::Sorted => &["BTreeSet"],
            Kind::Heap => &["BinaryHeap"],
            Kind::Ring => &["VecDeque"],
            Kind::Linked => &["LinkedList"],
            _ => &["Vec", SLICE],
        },
        _ => &[],
    };
    let foreign = foreign.iter().map(|name| vec![(*name).to_owned()]);
    let own = value.ty().map(|ty| ty.name.clone());
    own.into_iter().chain(foreign).collect()
}

impl<'a> Machine<'a> {
    pub fn note(&mut self, note: impl Into<String>) {
        self.notes.insert(note.into());
    }

    /// A method that the code has for a value: of its type, or of a trait that is for it.
    pub fn own_function(&self, value: &Value<'a>, name: &str) -> Option<Function<'a>> {
        let types = types(value);
        let found = types.iter().find_map(|ty| {
            let functions = self.index.functions(ty, name).into_iter();
            let mut functions = functions.filter(|it| it.sig.receiver().is_some());
            functions.next().cloned()
        });
        found.or_else(|| {
            let has = |of: &str| self.has(value, of);
            let function = self.index.of_traits(name, &types, has);
            function.filter(|it| it.sig.receiver().is_some()).cloned()
        })
    }

    /// Whether a value has a trait that is not of the code.
    fn has(&self, value: &Value<'a>, of: &str) -> bool {
        if matches!(of, "Any" | "Send" | "Sync" | "Sized" | "Unpin") {
            return true;
        }
        match value {
            Value::Element(_) => !matches!(of, "Render" | "RenderOnce" | "Global"),
            Value::Style(_) => of == "Styled",
            Value::Struct(it) => {
                matches!(of, "IntoElement" | "FluentBuilder") || self.index.has(&it.ty.name, of)
            }
            Value::Variant(it) => self.index.has(&it.ty.name, of),
            Value::Iter(_) => matches!(of, "Iterator" | "IntoIterator"),
            Value::List(_) | Value::Map(_) | Value::Range(_) => {
                matches!(of, "IntoIterator" | "Debug" | "PartialEq" | "Default")
            }
            Value::Text(_) | Value::Char(_) | Value::Bool(_) => matches!(
                of,
                "Display"
                    | "Debug"
                    | "PartialEq"
                    | "Eq"
                    | "PartialOrd"
                    | "Ord"
                    | "Hash"
                    | "ToString"
            ),
            Value::Integer(..) => matches!(
                of,
                "Display"
                    | "Debug"
                    | "PartialEq"
                    | "Eq"
                    | "PartialOrd"
                    | "Ord"
                    | "Hash"
                    | "Copy"
                    | "Add"
                    | "Sub"
                    | "Mul"
                    | "Div"
                    | "Default"
            ),
            Value::Number(..) => matches!(
                of,
                "Display"
                    | "Debug"
                    | "PartialEq"
                    | "PartialOrd"
                    | "Copy"
                    | "Add"
                    | "Sub"
                    | "Mul"
                    | "Div"
                    | "Default"
            ),
            Value::Option(_) | Value::Tuple(_) | Value::Good(_) | Value::Error(_) => {
                matches!(of, "Debug" | "PartialEq")
            }
            Value::Task(_) => matches!(of, "Future" | "IntoFuture"),
            Value::Closure(_) | Value::Function(_) => matches!(of, "Fn" | "FnMut" | "FnOnce"),
            _ => false,
        }
    }

    fn own_method(
        &mut self,
        receiver: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let Some(function) = self.own_function(receiver, name) else {
            return Ok(None);
        };
        let arguments = [std::slice::from_ref(receiver), given].concat();
        let function = self.choose(function, &arguments)?;
        Ok(Some(self.function(&function, arguments, &ANY)?))
    }

    /// Another one like it. Who writes its own `Clone` says how.
    pub fn cloned(&mut self, value: &Value<'a>) -> Value<'a> {
        match value {
            // The two are for the same queue.
            Value::Struct(it) if it.ty.is("Sender") => value.clone(),
            Value::Struct(_) | Value::Variant(_) => match self.own_method(value, "clone", &[]) {
                Ok(Some(value)) => value,
                Ok(None) => {
                    let mut all = |fields: &Fields<'a>| -> Fields<'a> {
                        let fields = fields.iter();
                        fields
                            .map(|(name, it)| (name.clone(), self.cloned(it)))
                            .collect()
                    };
                    let copy = match value {
                        Value::Struct(it) => {
                            let fields = it.fields.borrow().clone();
                            Value::structure(it.ty.clone(), all(&fields))
                        }
                        Value::Variant(it) => Value::Variant(Rc::new(Variant {
                            ty: it.ty.clone(),
                            name: it.name.clone(),
                            index: it.index,
                            fields: all(&it.fields),
                            gone: Gone::new(),
                        })),
                        _ => value.copy(),
                    };
                    self.watched(copy)
                }
                Err(_) => Value::Unknown,
            },
            Value::Place(place) => self.cloned(&place.read()),
            Value::List(list) if !matches!(list.kind, Kind::View | Kind::Loose) => {
                let all = list.all();
                Value::of_kind(list.kind, all.iter().map(|it| self.cloned(it)))
            }
            Value::Option(Some(value)) => Value::some(self.cloned(value)),
            Value::Good(value) => Value::good(self.cloned(value)),
            Value::Error(value) => Value::error(self.cloned(value)),
            Value::Tuple(values) => Value::tuple(values.iter().map(|it| self.cloned(it))),
            _ => value.copy(),
        }
    }

    pub fn method(
        &mut self,
        receiver: Value<'a>,
        name: &str,
        given: Values<'a>,
        turbofish: &Ty,
        want: &Ty,
    ) -> Result<'a> {
        let read = receiver.read();
        if let Some(value) = self.own_method(&read, name, &given)? {
            return Ok(value);
        }
        if let ("fmt", [Value::Formatter(it)]) = (name, &given[..]) {
            return self.told_to(&read, it, None);
        }
        if let Value::Pointer(..) = &read
            && let Some(value) = self.pointer_method(&read, name, &given, turbofish, want)?
        {
            return Ok(value);
        }
        if let Some(value) = self.gives_pointer(&read, name, &given) {
            return Ok(value);
        }
        if let Some(value) = Self::layout_method(&read, name, &given) {
            return Ok(value);
        }
        if let (Value::List(list), "align_to" | "align_to_mut") = (&read, name) {
            let all = self.seen_as(&read, list.len(), turbofish);
            return Ok(all.unwrap_or(Value::Unknown));
        }
        if let Some(value) = self.dyn_method(&receiver, &read, name, &given, turbofish, want) {
            return Ok(value);
        }
        if let Some(value) = self.task_method(&receiver, &read, name, &given)? {
            return Ok(value);
        }
        if let Some(value) = self.io_method(&receiver, &read, name, &given)? {
            return Ok(value);
        }
        if let ("clone_into", [Value::Place(to)]) = (name, &given[..]) {
            let own = match read.open() {
                Value::Text(it) => Value::text(it.text),
                Value::List(it) => Value::list(it.all().iter().map(|it| self.cloned(it))),
                other => self.cloned(&other),
            };
            to.write(own);
            return Ok(Value::Unit);
        }
        // What nobody else has goes to the function whole, and not one more of it.
        let is_place = matches!(receiver, Value::Place(_));
        let receiver = match is_place {
            true => receiver,
            false => {
                drop(receiver);
                Value::Unknown
            }
        };
        let read = match (read, name, &given[..]) {
            (Value::Option(Some(value)), "map" | "and_then" | "is_some_and", [by])
                if self.index.counts && !is_place =>
            {
                match Rc::try_unwrap(value) {
                    Ok(value) => {
                        let inside = if name == "map" { want.arg(0) } else { want };
                        let value = self.call(by, vec![value], inside)?;
                        return Ok(match name {
                            "map" => Value::some(value),
                            _ => value,
                        });
                    }
                    Err(value) => Value::Option(Some(value)),
                }
            }
            (read, ..) => read,
        };
        // What a `&mut` is given to keeps it. The rest are only looked at.
        let given: Values = match name {
            "push" | "insert" | "set" | "send" | "chain" | "zip" | "push_back" | "push_front" => {
                given
            }
            // It keeps where that is.
            _ if matches!(&read, Value::Cell(it) if it.ty == "AtomicPtr") => given,
            _ => given.iter().map(Value::read).collect(),
        };
        if let Value::Place(place) = &receiver {
            let read = match &read {
                Value::Default => {
                    let made = started(name, &given);
                    if let Some(made) = &made {
                        place.write(made.clone());
                    }
                    made.unwrap_or(read)
                }
                // Who goes through it leaves it further on.
                Value::Range(_) => {
                    let iter = self.iter(read.clone())?;
                    if changes(&read, name) {
                        place.write(iter.clone());
                        iter
                    } else {
                        read
                    }
                }
                _ => read,
            };
            let changed = match &read {
                _ if name == "clone_from" => {
                    let other = self.cloned(given.first().unwrap_or(&Value::Unknown));
                    place.write(other);
                    Some(Value::Unit)
                }
                Value::Bool(it) if name == "toggle" => {
                    place.write(Value::Bool(!it));
                    return Ok(Value::Unit);
                }
                Value::Char(_) | Value::Integer(..) if name.starts_with("make_ascii") => {
                    let name = name.replace("make", "to");
                    let made = self.known_method(&read, &name, given, false, &ANY, &ANY)?;
                    place.write(made);
                    return Ok(Value::Unit);
                }
                Value::Text(text) => {
                    let changed = self.change_text(place, text, name, &given)?;
                    if let ("OsString", Value::Text(now)) = (text.ty, place.read()) {
                        place.write(Value::text_as(now.text, text.ty));
                    }
                    changed
                }
                Value::Option(_) | Value::Good(_) | Value::Error(_) | Value::Default => {
                    self.change_option(place, &read, name, &given, want)?
                }
                Value::Variant(it) if it.ty.is("PathBuf") => {
                    written::change_path(place, &text_of(&it.fields[0].1), name, &given)
                }
                Value::Variant(it) if it.ty.is("Cow") && name == "to_mut" => {
                    let inside = it.fields[0].1.read();
                    place.write(inside);
                    Some(receiver.clone())
                }
                _ => None,
            };
            if let Some(value) = changed {
                return Ok(value);
            }
            if let ("into_iter" | "iter_mut", []) = (name, &given[..]) {
                return self.iter(receiver);
            }
            return self.known_method(&read, name, given, true, turbofish, want);
        }
        self.known_method(&read, name, given, false, turbofish, want)
    }

    fn known_method(
        &mut self,
        read: &Value<'a>,
        name: &str,
        given: Values<'a>,
        is_place: bool,
        turbofish: &Ty,
        want: &Ty,
    ) -> Result<'a> {
        let found = match read {
            Value::Counted(inside) => match (name, &given[..]) {
                ("clone", []) => return Ok(read.clone()),
                ("into", []) => return self.convert(read.clone(), want),
                _ => return self.method((**inside).clone(), name, given, turbofish, want),
            },
            Value::Weak(weak) => match name {
                "upgrade" => Some(Value::option(weak.upgrade().map(Value::Counted))),
                "strong_count" => Some(Value::size(weak.strong_count())),
                // Once it is gone, nobody counts them.
                "weak_count" if weak.strong_count() == 0 => Some(Value::size(0)),
                "weak_count" => Some(Value::size(weak.weak_count().saturating_sub(1))),
                "clone" => Some(read.clone()),
                _ => None,
            },
            Value::Cell(cell) => match self.cell_method(cell, name, &given, want)? {
                Some(value) => Some(value),
                None if name != "clone" => {
                    let inside = self.made(cell)?;
                    return self.method(inside, name, given, turbofish, want);
                }
                None => None,
            },
            Value::Variant(it) if it.ty.is("PathBuf") => {
                written::path_method(&text_of(&it.fields[0].1), name, &given)
            }
            Value::Variant(it) if it.ty.is("Component") && name == "as_os_str" => {
                Some(Value::text_as(written::path_text(read), "OsStr"))
            }
            // It is only what it has, except when someone asks which of the two it is.
            Value::Variant(it) if it.ty.is("Cow") && !it.fields.is_empty() => match name {
                "is_borrowed" => Some(Value::Bool(it.name == "Borrowed")),
                "is_owned" => Some(Value::Bool(it.name == "Owned")),
                "clone" => None,
                "into_owned" if it.name == "Borrowed" => {
                    let inside = it.fields[0].1.read();
                    return self.method(inside, "to_owned", given, turbofish, want);
                }
                "into_owned" => Some(it.fields[0].1.read()),
                _ => {
                    let inside = it.fields[0].1.read();
                    return self.method(inside, name, given, turbofish, want);
                }
            },
            _ => None,
        };
        if let Some(value) = found {
            return Ok(value);
        }
        if let Some(value) = self.hash_method(read, name, &given)? {
            return Ok(value);
        }
        if let Some(value) = self.any_method(read, name, &given, want)? {
            return Ok(value);
        }
        let found = match read {
            Value::Element(element) => return self.element_method(element, name, given),
            Value::Style(rules) => return self.style_method(rules, name, given),
            Value::Struct(it) => match it.ty.foreign() {
                Some("Entry") => self.entry_method(read, name, &given)?,
                Some(ty) if ty.starts_with("debug_") => self.builder_method(it, name, &given)?,
                _ if self.can_go_through(read) => {
                    let iter = self.iter(read.clone())?;
                    self.iter_method(iter, name, &given, turbofish, want)?
                }
                _ => return self.struct_method(read.clone(), name, given),
            },
            Value::Variant(it) => match (it.ty.foreign(), name) {
                (Some("Entry"), _) => self.entry_method(read, name, &given)?,
                (Some("ControlFlow"), "is_break") => Some(Value::Bool(it.name == "Break")),
                (Some("ControlFlow"), "is_continue") => Some(Value::Bool(it.name == "Continue")),
                (Some("ControlFlow"), "break_value" | "continue_value") => {
                    let is_it = name.starts_with(&it.name.to_lowercase());
                    let value = it.fields.first().map(|it| it.1.clone());
                    Some(Value::option(value.filter(|_| is_it)))
                }
                (Some("FromUtf8Error"), "into_bytes" | "as_bytes") => it
                    .fields
                    .iter()
                    .find(|it| it.0 == "bytes")
                    .map(|it| it.1.clone()),
                (Some("FromUtf8Error"), "into_utf8_lossy") => {
                    let bytes = it.fields.iter().find(|it| it.0 == "bytes");
                    let bytes = bytes.map(|it| self.values(&it.1)).transpose()?.flatten();
                    let bytes = bytes.as_deref().and_then(self::bytes);
                    bytes.map(|it| Value::text(String::from_utf8_lossy(&it)))
                }
                (Some("FromUtf8Error"), "utf8_error") => {
                    Some(made("Utf8Error", "", it.fields[..3].to_vec()))
                }
                (Some(_), "valid_up_to" | "error_len" | "unpaired_surrogate") => {
                    let name = if name == "unpaired_surrogate" {
                        "code"
                    } else {
                        name
                    };
                    it.fields
                        .iter()
                        .find(|it| it.0 == name)
                        .map(|it| it.1.clone())
                }
                (Some(ty), "kind") if ty.starts_with("Parse") => {
                    Some(made("IntErrorKind", &it.name, Vec::new()))
                }
                _ => None,
            },
            Value::Entity(inner) => self.entity_method(inner, name, &given)?,
            Value::Context => self.context_method(name, &given, turbofish, want)?,
            Value::Formatter(formatter) => self.formatter_method(formatter, name, &given)?,
            Value::Option(_) | Value::Good(_) | Value::Error(_) => {
                self.option_method(read, name, &given, want)?
            }
            Value::Map(map) => match self.map_method(map, name, &given)? {
                Some(value) => Some(value),
                None => {
                    let iter = self.iter(read.clone())?;
                    self.iter_method(iter, name, &given, turbofish, want)?
                }
            },
            Value::List(list) => self.list_method(list, name, &given, is_place, turbofish, want)?,
            Value::Iter(_) => self.iter_method(read.clone(), name, &given, turbofish, want)?,
            Value::Tuple(ends) if name.ends_with("_bound") => ends
                .get(usize::from(name != "start_bound"))
                .map(Value::read),
            Value::Tuple(_) if name == "contains" && given.len() == 1 => {
                Some(Value::Bool(self.contains(read, &given[0])?))
            }
            Value::Range(range) => match (name, &given[..]) {
                ("contains", [value]) => Some(Value::Bool(self.contains(read, value)?)),
                ("start_bound" | "end_bound", []) => {
                    let (end, how) = match (name, range.is_closed) {
                        ("start_bound", _) => (&range.start, "Included"),
                        (_, true) => (&range.end, "Included"),
                        _ => (&range.end, "Excluded"),
                    };
                    Some(match end {
                        Some(end) => made("Bound", how, vec![("0".into(), end.clone())]),
                        None => made("Bound", "Unbounded", Vec::new()),
                    })
                }
                ("start", []) => range.start.clone(),
                ("end", []) => range.end.clone(),
                ("into_inner", []) => {
                    let ends = [&range.start, &range.end];
                    Some(Value::tuple(
                        ends.map(|it| it.clone().unwrap_or(Value::Unknown)),
                    ))
                }
                _ => {
                    let iter = self.iter(read.clone())?;
                    self.iter_method(iter, name, &given, turbofish, want)?
                }
            },
            Value::Default => match self.option_method(&Value::Option(None), name, &given, want)? {
                Some(value) => Some(value),
                None => match started(name, &given) {
                    Some(made) => {
                        return self.known_method(&made, name, given, is_place, turbofish, want);
                    }
                    None => {
                        let list = Value::list([]);
                        let Value::List(list) = &list else {
                            return Ok(Value::Unknown);
                        };
                        self.list_method(list, name, &given, is_place, turbofish, want)?
                    }
                },
            },
            Value::Bool(value) => match (name, given.first()) {
                ("then", Some(function)) if *value => {
                    Some(Value::some(self.call(function, Vec::new(), want.arg(0))?))
                }
                ("then_some", Some(it)) if *value => Some(Value::some(it.clone())),
                ("then" | "then_some", _) => Some(Value::Option(None)),
                ("ok_or" | "ok_or_else", Some(_)) if *value => Some(Value::good(Value::Unit)),
                ("ok_or", Some(it)) => Some(Value::error(it.clone())),
                ("ok_or_else", Some(function)) => Some(Value::error(self.call(
                    function,
                    Vec::new(),
                    want.arg(1),
                )?)),
                _ => None,
            },
            Value::Text(text)
                if text.ty.starts_with("Os") && written::os_method(text, name).is_some() =>
            {
                written::os_method(text, name)
            }
            Value::Text(text) if name == "as_str" && text.ty.ends_with("Arguments") => {
                let is_known = text.ty != "Arguments";
                Some(Value::option(
                    is_known.then(|| Value::str(text.text.clone())),
                ))
            }
            Value::Text(text) => {
                let asked = Ty::new(TRY, vec![turbofish.clone()]);
                let want = if turbofish.is_any() { want } else { &asked };
                match self.text_method(text, name, &given, want)? {
                    // What it gives is of the system too.
                    Some(Value::Text(it)) if text.ty.starts_with("Os") => {
                        Some(Value::text_as(it.text, "OsString"))
                    }
                    given => given,
                }
            }
            Value::Char(char) => text::char_method(*char, name, &given),
            Value::Color(color) => gpui::color_method(*color, name, &given),
            Value::Duration(it) => match name {
                "elapsed" => Some(Value::Duration(self.threads.clock.saturating_sub(*it))),
                "duration_since" => {
                    let less = number::duration_method(*it, "saturating_sub", &given);
                    less.map(|less| {
                        if want.is(TRY) {
                            Value::good(less)
                        } else {
                            less
                        }
                    })
                }
                _ => number::duration_method(*it, name, &given),
            },
            Value::Integer(..) if name == "format_into" => {
                self.shown(read, &Default::default())?.map(Value::str)
            }
            Value::Integer(..) | Value::Number(..) | Value::Length(_) => {
                match number::whole_method(read, name, &given) {
                    Some(Ok(found)) => Some(found),
                    Some(Err(text)) => return self.panics(Value::str(text)),
                    None => number::number_method(read, name, &given),
                }
            }
            _ => None,
        };
        Ok(found.unwrap_or(Value::Unknown))
    }

    /// The methods that everything has, and the ones that only matter to the compiler.
    pub fn any_method(
        &mut self,
        this: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let builder = matches!(
            this,
            Value::Element(_) | Value::Style(_) | Value::Struct(_) | Value::Slot(_)
        );
        let is = |it: bool| Some(Value::Bool(it));
        // An operator by its method.
        match (name, given) {
            ("neg" | "not", []) => return Ok(Some(crate::run::eval::negated(name, this.open()))),
            (
                "add" | "sub" | "mul" | "div" | "rem" | "bitand" | "bitor" | "bitxor" | "shl"
                | "shr",
                [other],
            ) => return self.operate(name, this.clone(), other.clone()).map(Some),
            _ => {}
        }
        if let Value::Variant(it) = this
            && it.ty.is("Ordering")
            && let Some(order) = order_of(this)
        {
            return Ok(match (name, given) {
                ("reverse", []) => Some(ordering(order.reverse())),
                ("is_lt", []) => is(order.is_lt()),
                ("is_le", []) => is(order.is_le()),
                ("is_gt", []) => is(order.is_gt()),
                ("is_ge", []) => is(order.is_ge()),
                ("is_eq", []) => is(order.is_eq()),
                ("is_ne", []) => is(order.is_ne()),
                ("then", [other]) if order.is_eq() => Some(other.clone()),
                ("then_with", [other]) if order.is_eq() => {
                    Some(self.call(other, Vec::new(), &ANY)?)
                }
                ("then" | "then_with" | "clone", _) => Some(this.clone()),
                ("cmp", [other]) => order_of(other).map(|other| ordering(order.cmp(&other))),
                _ => None,
            });
        }
        let is_whole_iter = matches!(this, Value::Iter(_));
        Ok(match (name, given) {
            ("to_owned", []) if matches!(this, Value::Text(_)) => Some(Value::text(text_of(this))),
            ("clone" | "to_owned", []) => Some(self.cloned(this)),
            // What a `thread_local!` has, when it is not a cell.
            ("with", [by @ (Value::Closure(_) | Value::Native(_))]) => {
                Some(self.call(by, vec![this.clone()], want)?)
            }
            // An error that doesn't come from another one.
            ("source", []) => match this {
                Value::Text(_) => Some(Value::Option(None)),
                _ if this
                    .ty()
                    .is_some_and(|ty| self.index.has(&ty.name, "Error")) =>
                {
                    Some(Value::Option(None))
                }
                Value::Variant(it) if it.ty.foreign().is_some() => Some(Value::Option(None)),
                _ => None,
            },
            // Who writes its own `write_str` has the others from it.
            ("write_char" | "write_fmt", [text])
                if self.own_function(this, "write_str").is_some() =>
            {
                let text = self.shown(text, &Default::default())?;
                let text = text.map_or(Value::Unknown, Value::text);
                Some(self.method(this.clone(), "write_str", vec![text], &ANY, want)?)
            }
            ("into", []) => Some(self.convert(this.clone(), want)?),
            ("try_into", []) => Some(self.tried(this.clone(), want.arg(0))?),
            ("to_string", []) => {
                let text = self.shown(this, &Default::default())?;
                Some(text.map_or(Value::Unknown, Value::text))
            }
            (
                "as_ref" | "as_mut" | "as_deref" | "as_deref_mut" | "borrow" | "borrow_mut"
                | "deref" | "deref_mut" | "into_element" | "into_any_element" | "into_any"
                | "as_any" | "into_inner" | "get_ref" | "into_ref",
                [],
            ) if !(name == "into_inner" && matches!(this, Value::Range(_))) => Some(this.clone()),
            ("cmp" | "partial_cmp", [other]) if !is_whole_iter => {
                let order = self.compare(this, other)?.map(ordering);
                match (name, order) {
                    ("partial_cmp", order) => Some(Value::option(order)),
                    (_, order) => Some(order.unwrap_or(Value::Unknown)),
                }
            }
            ("eq" | "ne", [other]) if !is_whole_iter => {
                let same = self.equals(this, other)?;
                Some(Value::known(same.map(|same| same == (name == "eq"))))
            }
            ("lt" | "le" | "gt" | "ge", [other]) if !is_whole_iter => {
                let order = self.compare(this, other)?;
                is(order.is_some_and(|order| match name {
                    "lt" => order.is_lt(),
                    "le" => order.is_le(),
                    "gt" => order.is_gt(),
                    _ => order.is_ge(),
                }))
            }
            ("max" | "min", [other]) if this.number().is_none() => {
                self.compare(this, other)?
                    .map(|order| match (name == "max") == order.is_gt() {
                        true => this.clone(),
                        false => other.clone(),
                    })
            }
            ("clamp", [least, most]) if this.number().is_none() => {
                match (self.compare(this, least)?, self.compare(this, most)?) {
                    (Some(Ordering::Less), _) => Some(least.clone()),
                    (_, Some(Ordering::Greater)) => Some(most.clone()),
                    (Some(_), Some(_)) => Some(this.clone()),
                    _ => None,
                }
            }
            // It is the name of everything that can be built, and also of a list.
            ("map", [function]) if builder && !self.can_go_through(this) => {
                Some(self.call(function, vec![this.clone()], want)?)
            }
            ("when", [holds, function]) => match holds.truth() {
                Some(true) => Some(self.call(function, vec![this.clone()], want)?),
                _ => Some(this.clone()),
            },
            ("when_else", [holds, function, other]) => {
                let is_true = holds.truth() == Some(true);
                let function = if is_true { function } else { other };
                Some(self.call(function, vec![this.clone()], want)?)
            }
            ("when_some", [value, function]) => match value {
                Value::Option(Some(value)) => {
                    let given = vec![this.clone(), (**value).clone()];
                    Some(self.call(function, given, want)?)
                }
                _ => Some(this.clone()),
            },
            ("when_none", [value, function]) => match value {
                Value::Option(None) | Value::Default => {
                    Some(self.call(function, vec![this.clone()], want)?)
                }
                _ => Some(this.clone()),
            },
            _ => None,
        })
    }

    /// `try_into`, that can say it is not possible.
    pub fn tried(&mut self, value: Value<'a>, to: &Ty) -> Result<'a> {
        let to = to.held();
        if let Some(function) = self.index.functions(&to.name, "try_from").first() {
            let function = (*function).clone();
            let given = vec![value];
            let function = self.choose(function, &given)?;
            return self.function(&function, given, &ANY);
        }
        if to.is("String") && matches!(value.open(), Value::List(_)) {
            let path = ["String", "from_utf8"].map(str::to_owned).to_vec();
            return self.native_function(&path, vec![value], &ANY, &ANY, &ANY);
        }
        if let (true, Value::Text(text)) = (to.is("str"), value.open()) {
            return Ok(Value::good(Value::str(text.text)));
        }
        if let Value::List(list) = value.open() {
            let size = to.arg(1).foreign();
            let size = size.and_then(|it| it.parse::<usize>().ok());
            return Ok(match size {
                // Who gave it has it back.
                Some(size) if size != list.len() && list.kind.grows() => Value::error(value),
                Some(size) if size != list.len() => {
                    let text = "could not convert slice to array";
                    Value::error(format::fault("TryFromSliceError", "", text))
                }
                // The same places, that can be changed.
                _ if list.kind == Kind::View => Value::good(Value::List(list.clone())),
                _ if number::not_zero_in(to.arg(0)).is_some() => {
                    let mut all = Vec::new();
                    for value in list.all() {
                        match self.tried(value, to.arg(0))? {
                            Value::Good(it) => all.push((*it).clone()),
                            error => return Ok(error),
                        }
                    }
                    Value::good(Value::of_kind(Kind::Array, all))
                }
                _ => {
                    let all = list.all();
                    let all = Value::of_kind(Kind::Array, all.iter().map(|it| self.cloned(it)));
                    Value::good(self.typed(all, to)?)
                }
            });
        }
        if let Some(whole) = number::not_zero_in(to) {
            let fitted = number::fitted(&value.open(), whole.name());
            return Ok(fitted.map_or(Value::Unknown, |it| number::never_zero(it, false)));
        }
        let fitted = number::fitted(&value.open(), to.foreign().unwrap_or_default());
        Ok(fitted.unwrap_or(Value::Unknown))
    }

    /// `into()` a type that is not in the code.
    pub fn made_from(&mut self, value: Value<'a>, to: &Ty) -> Result<'a> {
        let name = to.foreign().unwrap_or_default();
        let open = value.open();
        if name == "Waker" && !matches!(&open, Value::Variant(it) if it.ty.is("Waker")) {
            return Ok(task::waker(&value.read()));
        }
        if let ("Error", Some(error)) = (name, io::made_error(&open)) {
            return Ok(error);
        }
        Ok(match name {
            "Rc" | "Arc" => match value.read() {
                value @ Value::Counted(_) => value,
                value => Value::Counted(Rc::new(self.made_from(value, to.arg(0))?)),
            },
            "PathBuf" | "Path" => match open {
                Value::Text(text) => written::path(&*text),
                _ => value,
            },
            "String" | "SharedString" | "str" | "OsString" => match open {
                Value::Text(it) => match name {
                    "OsString" => Value::text_as(it.text, "OsString"),
                    "SharedString" => Value::text_as(it.text, "SharedString"),
                    "str" => Value::str(it.text),
                    _ => Value::text(it.text),
                },
                Value::Char(char) => Value::text(char.to_string()),
                _ => value,
            },
            "Vec" | "VecDeque" | "LinkedList" | "BinaryHeap" | "HashSet" | "BTreeSet"
            | "HashMap" | "BTreeMap" | "SmallVec" | SLICE => match &open {
                Value::Text(text) => Value::list(text::bytes(text)),
                Value::Unknown => value,
                Value::Struct(_) if self.own_function(&open, "into_bytes").is_some() => {
                    self.method(open, "into_bytes", Vec::new(), &ANY, &ANY)?
                }
                _ => match self.values(&open)? {
                    Some(values) => self.collect(values, to)?,
                    None => value,
                },
            },
            "char" => match open.whole().and_then(|it| u8::try_from(it).ok()) {
                Some(byte) => Value::Char(char::from(byte)),
                None => value,
            },
            _ => match (cell_of(name), number::widened(&open, name)) {
                (Some(cell), _) if !matches!(open, Value::Cell(_)) => {
                    let inside = match cell {
                        "OnceCell" | "OnceLock" => Value::some(value.read()),
                        _ => value.read(),
                    };
                    Value::cell(cell, inside)
                }
                (_, Some(number)) => number,
                _ => value,
            },
        })
    }
}

/// What a `Default::default()` turns out to be, by what is done with it.
fn started<'a>(name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    Some(match (name, given) {
        ("push_str", _) => Value::text(""),
        ("push", [Value::Char(_)]) => Value::text(""),
        ("push" | "extend_from_slice" | "resize" | "push_back" | "push_front", _) => {
            Value::list([])
        }
        ("insert", [first, _]) if first.count() != Some(0) => map(false),
        ("entry" | "contains_key" | "keys" | "values", _) => map(false),
        ("insert", [_]) => Value::of_kind(Kind::Set, []),
        _ => return None,
    })
}

/// The same type of value, with nothing in it: what `take` leaves.
fn emptied<'a>(value: &Value<'a>) -> Value<'a> {
    match value {
        Value::List(list) => Value::of_kind(list.kind, []),
        Value::Map(it) => map(it.borrow().is_sorted),
        Value::Text(_) => Value::text(""),
        Value::Option(_) => Value::Option(None),
        Value::Integer(_, whole) => Value::Integer(0, *whole),
        Value::Number(_, float) => Value::Number(0., *float),
        Value::Bool(_) => Value::Bool(false),
        Value::Style(_) => Value::style(),
        Value::Duration(_) => Value::Duration(Default::default()),
        Value::Length(Length::Px(_)) => Value::Length(Length::Px(0.)),
        Value::Iter(_) => Value::iter(Iter::Items(Default::default())),
        _ => Value::Default,
    }
}
