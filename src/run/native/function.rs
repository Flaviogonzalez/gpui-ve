//! The functions and constants of the standard library, by their path.

use std::{rc::Rc, time::Duration};

use crate::{
    Length,
    run::{
        eval::{Machine, Result},
        ty::{ANY, ARRAY, POINTER, SLICE, Ty, Whole},
        value::{Hsla, Iter, Kind, Place, Range, Value, Values, item, shared},
    },
};

use super::{cell_of, emptied, format::fault, hold, made, map, number, written};

/// By how Rust writes them: `Axis`, and not `axis` nor `AXIS`.
fn is_type(name: &str) -> bool {
    let has_lower = name.len() == 1 || name.contains(char::is_lowercase);
    name.starts_with(char::is_uppercase) && has_lower
}

/// The default value of a type that is not in the code.
pub fn default_of<'a>(ty: &str) -> Option<Value<'a>> {
    if let Some(zero) = number::widened(&Value::int(0), ty) {
        return Some(zero);
    }
    Some(match ty {
        "bool" => Value::Bool(false),
        "PathBuf" => written::path(""),
        "String" | "SharedString" | "str" => Value::text(""),
        "OsString" => Value::text_as("", "OsString"),
        "Option" => Value::Option(None),
        ty if let Some(kind) = Kind::of(ty) => Value::of_kind(kind, []),
        "HashMap" | "BTreeMap" => map(ty == "BTreeMap"),
        SLICE => Value::list([]),
        "Iter" | "IntoIter" => Value::items([]),
        "char" => Value::Char('\0'),
        "Duration" => Value::Duration(Duration::ZERO),
        "Pixels" => Value::Length(Length::Px(0.)),
        "Hsla" | "Rgba" => Value::Color(Hsla::default()),
        "StyleRefinement" => Value::style(),
        "Weak" => Value::Weak(std::rc::Weak::new()),
        _ => return None,
    })
}

impl<'a> Machine<'a> {
    /// A path that is not in the code, when it is not called.
    pub fn native_path(&mut self, path: Vec<String>) -> Value<'a> {
        let last = path[path.len() - 1].as_str();
        let before = path.len().checked_sub(2).map(|index| path[index].as_str());
        if let Some(value) = super::gpui::constant(before, last) {
            return value;
        }
        if let Some(value) = number::constant(&path) {
            return value;
        }
        match (before, last) {
            // By their own name, when someone uses all of them.
            (None, "Less" | "Equal" | "Greater") => made("Ordering", last, Vec::new()),
            (_, "RangeFull") => Value::Range(Rc::default()),
            (None, "None") | (Some("Option"), "None") => Value::Option(None),
            (Some("Duration"), "ZERO") | (_, "UNIX_EPOCH") => Value::Duration(Duration::ZERO),
            (Some("Duration"), "MAX") => Value::Duration(Duration::MAX),
            (Some("char"), "MIN") => Value::Char(char::MIN),
            (Some("char"), "MAX_LEN_UTF8") => Value::size(char::MAX_LEN_UTF8),
            (Some("char"), "MAX_LEN_UTF16") => Value::size(char::MAX_LEN_UTF16),
            (Some("char"), "UNICODE_VERSION") => {
                let (a, b, c) = char::UNICODE_VERSION;
                Value::tuple([a, b, c].map(|it| Value::Integer(it.into(), Whole::U8)))
            }
            (Some("char"), "MAX") => Value::Char(char::MAX),
            (Some("char"), "REPLACEMENT_CHARACTER") => Value::Char(char::REPLACEMENT_CHARACTER),
            (_, "MAIN_SEPARATOR") => Value::Char(std::path::MAIN_SEPARATOR),
            (None, "Empty") => Value::list([]),
            (_, "Some" | "Ok" | "Err" | "Reverse") => Value::Native(Rc::new(path)),
            // The ones that have something are functions.
            (Some("Cow"), "Borrowed" | "Owned")
            | (Some("Bound"), "Included" | "Excluded")
            | (Some("ControlFlow"), "Break" | "Continue")
            | (Some("Poll"), "Ready") => Value::Native(Rc::new(path)),
            (Some(ty), _) if is_type(ty) && is_type(last) => made(ty, last, Vec::new()),
            (Some("fmt"), "Error") => {
                let text = Value::text(std::fmt::Error.to_string());
                let debug = ("debug".into(), Value::text("Error"));
                made("Error", "", vec![("text".into(), text), debug])
            }
            _ if last.starts_with(char::is_lowercase) => Value::Native(Rc::new(path)),
            _ => Value::Unknown,
        }
    }

    /// `of` is the type that is written before its name, `generic` the first one that is written
    /// after it, and `want` what it should give.
    pub fn native_function(
        &mut self,
        path: &[String],
        mut given: Values<'a>,
        of: &Ty,
        generic: &Ty,
        want: &Ty,
    ) -> Result<'a> {
        let last = path[path.len() - 1].as_str();
        let before = path.len().checked_sub(2).map(|index| path[index].as_str());
        let of_name = of.foreign().or(before).unwrap_or_default();
        // What it makes can be said by who waits for it.
        let made_of = match want.held().is(of_name) && of.args.is_empty() {
            true => want.held().clone(),
            false => of.clone(),
        };
        let pointed = match last {
            "dangling" | "uninit" | "zeroed" => &made_of,
            _ => of,
        };
        if let Some(value) = self.pointer_function(pointed, before, last, &given, generic, want)? {
            return Ok(value);
        }
        if let Some(value) = self.memory(before, last, &given, want)? {
            return Ok(value);
        }
        let places = given.clone();
        // Without the first ones, so that nothing is counted twice.
        given = given.iter().map(Value::read).collect();
        if let Some(value) = self.any_function(of_name, last, &places, generic)? {
            return Ok(value);
        }
        if let Some(value) = self.thread_function(last, &places)? {
            return Ok(value);
        }
        if last.starts_with("__")
            && let Some(value) = self.disk_function(last, &given)?
        {
            return Ok(value);
        }
        if let Some(value) = self.panic_function(last, &given, want)? {
            return Ok(value);
        }
        if let Some(value) = self.task_function(before, of_name, last, &places)? {
            return Ok(value);
        }
        if let Some(value) = self.io_function(of_name, last, &places)? {
            return Ok(value);
        }
        if let Some(value) = self.counted(of_name, last, &places, &given)? {
            return Ok(value);
        }
        if let Some(value) = self.gpui_function(before, last, &given)? {
            return Ok(value);
        }
        if let Some(value) = self.sequence(before, last, &given, generic, want)? {
            return Ok(value);
        }
        if let Some(cell) = cell_of(of_name)
            && matches!(last, "new" | "const_new" | "default" | "from")
        {
            return Ok(match (cell, given.pop()) {
                ("LazyCell" | "LazyLock", Some(make)) if last != "from" => {
                    hold::lazy(cell, make, made_of.arg(0))
                }
                ("OnceCell" | "OnceLock", None) => Value::cell(cell, Value::Option(None)),
                (_, None) => {
                    let inside = made_of.arg(0).clone();
                    Value::cell(cell, self.default_of(&inside)?)
                }
                (_, Some(value)) => {
                    let ty = match hold::atomic(cell) {
                        Some(number) => Ty::new(&number, Vec::new()),
                        None => made_of.arg(0).clone(),
                    };
                    let value = match cell {
                        "AtomicPtr" => self.pointer_to(&value, &Ty::new(POINTER, vec![ty])),
                        _ => self.typed(value, &ty)?,
                    };
                    let is_once = cell.starts_with("Once");
                    Value::cell(cell, if is_once { Value::some(value) } else { value })
                }
            });
        }
        if let (Some(cell), [_]) = (cell_of(of_name), &given[..]) {
            match (last, &places[0], &given[0]) {
                ("from_mut", place, _) => return Ok(hold::over(cell, place)),
                ("from_mut_slice", _, Value::List(list)) => {
                    let all = (0..list.len()).map(|index| hold::over(cell, &item(list, index)));
                    return Ok(Value::of_kind(Kind::View, all));
                }
                ("get_mut_slice", _, Value::List(list)) => {
                    let all = list.all().into_iter().map(|it| match it {
                        Value::Cell(it) => Value::Place(Rc::new(Place::Slot(it.value.clone()))),
                        it => it,
                    });
                    return Ok(Value::of_kind(Kind::View, all));
                }
                ("get" | "get_mut" | "force" | "force_mut", _, Value::Cell(it))
                    if cell.starts_with("Lazy") =>
                {
                    let is_made = it.make.borrow().is_none();
                    if last.starts_with("get") && !is_made {
                        return Ok(Value::Option(None));
                    }
                    let value = match (self.made(it)?, last.ends_with("mut")) {
                        (_, true) => Value::Place(Rc::new(Place::Slot(it.value.clone()))),
                        (value, _) => value,
                    };
                    return Ok(match last.starts_with("get") {
                        true => Value::some(value),
                        false => value,
                    });
                }
                _ => {}
            }
        }
        if let Some(value) = number::function(of_name, last, &given) {
            return Ok(value);
        }
        if let (Some(of), "fmt", [value, Value::Formatter(it)]) = (before, last, &given[..]) {
            return self.told_to(&value.read(), it, Some(of));
        }
        Ok(match (before, last, &given[..]) {
            (Some("ManuallyDrop"), "new", [value]) => {
                self.kept.push(value.clone());
                value.clone()
            }
            (_, "forget", [value]) => {
                self.kept.push(value.clone());
                Value::Unit
            }
            // An array says that it is a `Vec`.
            (None, "vec", [Value::List(list)]) => Value::list(list.all()),
            (None, "arguments", [text]) => Value::text_as(super::text_of(text), "Arguments"),
            (None, "literal_arguments", [text]) => {
                Value::text_as(super::text_of(text), "LiteralArguments")
            }
            (None, "print", _) => Value::Unit,
            (_, "spin_loop", _) => {
                self.glance()?;
                Value::Unit
            }
            (_, "drop", _) => Value::Unit,
            (_, "black_box" | "identity", [value]) => value.clone(),
            (None | Some("Option"), "Some", [value]) => {
                Value::some(self.typed(value.clone(), generic)?)
            }
            (None | Some("Result"), "Ok", [value]) => {
                Value::good(self.typed(value.clone(), generic)?)
            }
            (None | Some("Result"), "Err", [value]) => Value::error(value.clone()),
            (_, "Reverse", [value]) => made(last, last, vec![("0".into(), value.clone())]),
            // Its text can be anything that has a `write_str`.
            (None | Some("fmt"), "write", [_, text]) => {
                let to = places[0].clone();
                let written = match to.read() {
                    read @ (Value::Struct(_) | Value::Variant(_))
                        if self.own_function(&read, "write_str").is_some() =>
                    {
                        "write_str"
                    }
                    _ => "write_fmt",
                };
                match self.method(to, written, vec![text.clone()], &ANY, &ANY)? {
                    Value::Unknown => Value::good(Value::Unit),
                    done => done,
                }
            }
            (Some("fmt"), "format", [text]) => {
                let text = self.shown(text, &Default::default())?;
                text.map_or(Value::Unknown, Value::text)
            }
            (Some("RangeInclusive"), "new", [start, end]) => Value::Range(Rc::new(Range {
                start: Some(start.clone()),
                end: Some(end.clone()),
                is_closed: true,
            })),
            (_, "max" | "min", [one, other]) if before == Some("cmp") || before.is_none() => {
                self.method(one.clone(), last, vec![other.clone()], &ANY, want)?
            }
            (Some("Default") | None, "default", []) => match want.is_any() {
                true => Value::Default,
                false => self.default_of(want)?,
            },
            (Some(of), "default", []) if want.is(of) && !want.args.is_empty() => {
                self.default_of(want)?
            }
            (Some("Error"), "default", []) => self.native_path(vec!["fmt".into(), "Error".into()]),
            (Some("Duration"), "default", []) => Value::Duration(Duration::ZERO),
            (Some("Duration"), _, [_, ..])
                if last.trim_start_matches("try_").starts_with("from") || last == "new" =>
            {
                number::duration(last, &given).unwrap_or(Value::Unknown)
            }
            // Nothing takes any time in a picture.
            (Some("Instant" | "SystemTime"), "now", []) => Value::Duration(self.threads.clock),
            (Some(_), "with_hasher" | "with_capacity_and_hasher", [.., hasher]) => {
                let made = self.default_of(&made_of)?;
                if let Value::Map(map) = &made {
                    map.borrow_mut().hasher = Some(hasher.clone());
                }
                made
            }
            (Some(_), "default" | "new" | "with_capacity", _)
                if given.is_empty() || last == "with_capacity" =>
            {
                match (self.default_of(&made_of)?, last) {
                    (Value::Default, "new") => Value::Unknown,
                    (value, _) => value,
                }
            }
            (Some("char"), "from_u32", [it]) => {
                let char = it
                    .whole()
                    .and_then(|it| char::from_u32(it.try_into().ok()?));
                Value::option(char.map(Value::Char))
            }
            (Some("char"), "from_digit", [digit, base]) => {
                let char = digit.count().zip(base.count());
                let char = char.and_then(|(it, base)| char::from_digit(it as u32, base as u32));
                Value::option(char.map(Value::Char))
            }
            (Some("String" | "str"), "from_utf8" | "from_utf8_lossy", [given]) => {
                let bytes = self.values(given)?.unwrap_or_default();
                let Some(bytes) = super::bytes(&bytes) else {
                    return Ok(Value::Unknown);
                };
                let is_own = before == Some("String");
                match String::from_utf8(bytes) {
                    Ok(text) if last == "from_utf8" => Value::good(match is_own {
                        true => Value::text(text),
                        false => Value::str(text),
                    }),
                    Ok(text) => made("Cow", "Borrowed", vec![("0".into(), Value::str(text))]),
                    Err(error) if last == "from_utf8" => {
                        let short = error.utf8_error().error_len();
                        let short = short.map(|it| Value::Integer(it as i128, Whole::U8));
                        let at = Value::size(error.utf8_error().valid_up_to());
                        let mut fields = vec![
                            ("text".to_owned(), Value::text(error.to_string())),
                            ("valid_up_to".to_owned(), at),
                            ("error_len".to_owned(), Value::option(short)),
                        ];
                        if is_own {
                            fields.push(("bytes".to_owned(), given.clone()));
                        }
                        let ty = if is_own { "FromUtf8Error" } else { "Utf8Error" };
                        Value::error(made(ty, "", fields))
                    }
                    Err(error) => {
                        let text = String::from_utf8_lossy(error.as_bytes()).into_owned();
                        made("Cow", "Owned", vec![("0".into(), Value::text(text))])
                    }
                }
            }
            (Some("String"), "from_utf8_lossy_owned", [given]) => {
                let bytes = self.values(given)?.unwrap_or_default();
                match super::bytes(&bytes) {
                    Some(bytes) => Value::text(String::from_utf8_lossy(&bytes)),
                    None => Value::Unknown,
                }
            }
            (Some("String"), _, [units]) if last.starts_with("from_utf16") => {
                let units = self.values(units)?.unwrap_or_default();
                let units = units.iter().map(|it| it.whole()?.try_into().ok());
                let Some(mut units) = units.collect::<Option<Vec<u16>>>() else {
                    return Ok(Value::Unknown);
                };
                // By their bytes, that can be one too many.
                let mut is_odd = false;
                if last.contains("le") || last.contains("be") {
                    is_odd = units.len() % 2 == 1;
                    let pairs = units.as_chunks::<2>().0.iter();
                    let pairs = pairs.map(|it| match last.contains("le") {
                        true => it[1] << 8 | it[0],
                        false => it[0] << 8 | it[1],
                    });
                    units = pairs.collect();
                }
                if last.ends_with("lossy") {
                    let end = if is_odd { "\u{fffd}" } else { "" };
                    return Ok(Value::text(String::from_utf16_lossy(&units) + end));
                }
                match String::from_utf16(&units) {
                    _ if is_odd => {
                        let text = "invalid utf-16: odd number of bytes";
                        Value::error(fault("FromUtf16Error", "OddBytes", text))
                    }
                    Ok(text) => Value::good(Value::text(text)),
                    Err(error) => {
                        let text = error.to_string();
                        Value::error(fault("FromUtf16Error", "LoneSurrogate", &text))
                    }
                }
            }
            (Some("char"), "decode_utf16", [units]) => {
                let units = self.values(units)?.unwrap_or_default();
                let units = units.iter().map(|it| it.whole()?.try_into().ok());
                let units: Vec<u16> = units.map(|it| it.unwrap_or(0xfffd)).collect();
                Value::items(char::decode_utf16(units).map(|it| match it {
                    Ok(it) => Value::good(Value::Char(it)),
                    Err(error) => {
                        let unit = Value::Integer(error.unpaired_surrogate().into(), Whole::U16);
                        let text = Value::text(error.to_string());
                        let fields = vec![("text".into(), text), ("code".into(), unit)];
                        Value::error(made("DecodeUtf16Error", "", fields))
                    }
                }))
            }
            // Only a part of what is borrowed.
            (Some(of), "map" | "map_split" | "filter_map", [_, by])
                if of.starts_with("Ref") || of.ends_with("Guard") =>
            {
                let whole = places[0].clone();
                match (last, self.call(by, vec![whole.clone()], want)?) {
                    ("filter_map", Value::Option(Some(it))) => Value::Good(it),
                    ("filter_map", Value::Option(None)) => Value::error(whole),
                    (_, it) => it,
                }
            }
            (
                Some("Pin"),
                "get_ref" | "get_mut" | "get_unchecked_mut" | "into_ref" | "into_inner" | "as_ref"
                | "as_mut" | "new_unchecked",
                [_],
            ) => places[0].clone(),
            (Some("Ref"), "clone", [it]) => it.clone(),
            (Some("slice" | "array"), "from_mut", [_]) => {
                Value::of_kind(Kind::View, [places[0].clone()])
            }
            (Some("Box"), "from", [value]) => {
                let to = if made_of.arg(0).is_any() {
                    want
                } else {
                    &made_of
                };
                match to.held().foreign() {
                    Some(SLICE | "str") => self.convert(value.clone(), to)?,
                    _ => value.clone(),
                }
            }
            (Some("Box" | "Pin"), "new" | "pin" | "from" | "leak", [value]) => value.clone(),
            (Some("PeekMut"), "pop", [_]) => match &places[0] {
                Value::Place(place) if let Place::Item(heap, _) = &**place => {
                    let first = self.heap_method(heap, "pop", &[])?;
                    first.and_then(|it| it.part(0)).unwrap_or(Value::Unknown)
                }
                _ => Value::Unknown,
            },
            (Some(ty), "new", [value]) if ty.starts_with("NonZero") => {
                let whole = number::not_zero_in(of);
                let value = match (value, whole) {
                    (Value::Integer(it, _), Some(whole)) => Value::Integer(*it, whole),
                    _ => value.clone(),
                };
                Value::option(Some(value).filter(|it| it.whole() != Some(0)))
            }
            (Some("Path" | "PathBuf"), "new" | "from", [value]) => {
                written::path(super::text_of(value))
            }
            (Some(ty @ ("OsStr" | "OsString")), "new" | "from", [value]) => Value::text_as(
                written::path_text(value),
                if ty == "OsStr" { "OsStr" } else { "OsString" },
            ),
            (Some("SharedString"), "new" | "new_static", [value]) => value.clone(),
            (Some(_), "from" | "from_iter", [value]) => {
                let is_known = !matches!(of_name, "" | "From");
                let ty = if is_known { &made_of } else { want };
                match last {
                    "from" => self.convert(value.clone(), ty)?,
                    _ => {
                        let values = self.values(value)?.unwrap_or_default();
                        self.collect(values, ty)?
                    }
                }
            }
            (Some(_), "try_from", [value]) => self.tried(value.clone(), &made_of)?,
            (Some("str"), "from_str", _) | (Some(_), "from_str", _) => {
                let asked = Ty::new(super::TRY, vec![of.clone()]);
                self.method(given.remove(0), "parse", Vec::new(), of, &asked)?
            }
            (Some(ty), ..) if is_type(ty) && is_type(last) => {
                let fields = given.into_iter().enumerate();
                let fields = fields.map(|(index, value)| (index.to_string(), value));
                made(ty, last, fields.collect())
            }
            // A method, called as a function.
            (Some(_), _, [_, ..]) if last != "new" => {
                let mut given = places;
                let receiver = given.remove(0);
                self.method(receiver, last, given, generic, want)?
            }
            _ => Value::Unknown,
        })
    }

    /// `std::mem`, that takes things out of their place.
    fn memory(
        &mut self,
        before: Option<&str>,
        name: &str,
        given: &[Value<'a>],
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        if !matches!(before, None | Some("mem" | "ptr")) {
            return Ok(None);
        }
        Ok(Some(match (name, given) {
            ("take", [it]) => {
                let old = it.read();
                let new = match (&old, emptied(&old)) {
                    (Value::Struct(it), _) => self.default_of(&it.ty)?,
                    (Value::Variant(it), _) => self.default_of(&it.ty)?,
                    (_, new) => new,
                };
                match it {
                    Value::Place(place) => place.write(new),
                    Value::List(list) => {
                        let old = Value::of_kind(list.kind, list.all());
                        list.put_all(Vec::new());
                        return Ok(Some(old));
                    }
                    Value::Style(rules) => {
                        return Ok(Some(Value::Style(shared(rules.take()))));
                    }
                    _ => {}
                }
                match old {
                    Value::Default => self.default_of(want)?,
                    old => old,
                }
            }
            ("replace", [Value::Place(place), new]) => {
                let old = place.read();
                place.write(crate::run::eval::settle(new.read(), &old));
                old
            }
            ("swap", [Value::Place(one), Value::Place(other)]) => {
                let (a, b) = (one.read(), other.read());
                one.write(b);
                other.write(a);
                Value::Unit
            }
            ("discriminant", [value]) => match value.read() {
                Value::Variant(it) => made(
                    "Discriminant",
                    "Discriminant",
                    vec![("0".into(), Value::size(it.index))],
                ),
                Value::Option(it) => Value::Bool(it.is_some()),
                _ => Value::Unknown,
            },
            _ => return Ok(None),
        }))
    }

    /// `Rc` and `Arc`, whose methods are functions.
    fn counted(
        &mut self,
        of: &str,
        name: &str,
        places: &[Value<'a>],
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        if of == "Weak" {
            return Ok(match (name, given) {
                ("new", _) => Some(Value::Weak(std::rc::Weak::new())),
                ("ptr_eq", [Value::Weak(one), Value::Weak(other)]) => {
                    Some(Value::Bool(one.ptr_eq(other)))
                }
                _ => None,
            });
        }
        if !matches!(of, "Rc" | "Arc") {
            return Ok(None);
        }
        // Besides the value, the two lists have it too.
        let count = |it: &Rc<Value<'a>>| {
            let here = [places, given].concat();
            let own = here.iter().filter(|other| match other {
                Value::Counted(other) => Rc::ptr_eq(it, other),
                _ => false,
            });
            // The ones of `here`, that are also in the lists.
            Rc::strong_count(it).saturating_sub(own.count() * 2)
        };
        let there = |place: &Rc<Place<'a>>| Value::Place(Rc::new(Place::Part(place.clone(), 0)));
        Ok(Some(match (name, given) {
            ("new", [value]) => Value::Counted(Rc::new(value.clone())),
            ("new_cyclic", [function]) => {
                let mut failed = None;
                let made = Rc::new_cyclic(|weak| {
                    let made = self.call(function, vec![Value::Weak(weak.clone())], &ANY);
                    made.unwrap_or_else(|exit| {
                        failed = Some(exit);
                        Value::Unknown
                    })
                });
                match failed {
                    Some(exit) => return Err(exit),
                    None => Value::Counted(made),
                }
            }
            ("clone", [value]) => value.clone(),
            ("downgrade", [Value::Counted(it)]) => Value::Weak(Rc::downgrade(it)),
            ("strong_count", [Value::Counted(it)]) => Value::size(count(it)),
            ("weak_count", [Value::Counted(it)]) => Value::size(Rc::weak_count(it)),
            ("ptr_eq", [Value::Counted(one), Value::Counted(other)]) => {
                Value::Bool(Rc::ptr_eq(one, other))
            }
            // The one that is given is of nobody else by now.
            ("try_unwrap", [Value::Counted(it)]) => match count(it) == 0 {
                true => Value::good((**it).clone()),
                false => Value::error(given[0].clone()),
            },
            ("into_inner", [Value::Counted(it)]) => {
                Value::option((count(it) == 0).then(|| (**it).clone()))
            }
            ("unwrap_or_clone", [Value::Counted(it)]) => match count(it) == 0 {
                true => (**it).clone(),
                false => self.cloned(it),
            },
            ("get_mut", [Value::Counted(it)]) => match &places[0] {
                Value::Place(place) if count(it) <= 1 => Value::some(there(place)),
                _ => Value::Option(None),
            },
            ("make_mut", [Value::Counted(it)]) => match &places[0] {
                Value::Place(place) => {
                    if count(it) > 1 {
                        let own = self.cloned(it);
                        place.write(Value::Counted(Rc::new(own)));
                    }
                    there(place)
                }
                _ => Value::Unknown,
            },
            _ => return Ok(None),
        }))
    }

    /// `std::iter` and `std::array`.
    fn sequence(
        &mut self,
        before: Option<&str>,
        name: &str,
        given: &[Value<'a>],
        generic: &Ty,
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        if !matches!(before, None | Some("iter" | "array" | "slice" | "zip")) {
            return Ok(None);
        }
        Ok(Some(match (name, given) {
            ("from_fn" | "repeat", [function]) if before == Some("array") => {
                let size = want
                    .arg(1)
                    .foreign()
                    .and_then(|it| it.parse::<usize>().ok());
                let Some(size) = size.filter(|_| want.is(ARRAY)) else {
                    self.note("the size of an array is not known");
                    return Ok(Some(Value::Unknown));
                };
                let mut values = Vec::new();
                for index in 0..size {
                    if name == "repeat" {
                        values.push(self.cloned(function));
                        continue;
                    }
                    let index = vec![Value::size(index)];
                    values.push(self.call(function, index, want.arg(0))?);
                }
                Value::of_kind(Kind::Array, values)
            }
            ("once", [value]) => Value::items([value.clone()]),
            ("once_with", [function]) => {
                Value::items([self.call(function, Vec::new(), generic)?])
            }
            ("empty", []) if before == Some("iter") => Value::items([]),
            ("repeat", [value]) => Value::iter(Iter::Repeat(value.clone())),
            ("repeat_n", [value, times]) => {
                let value = Value::iter(Iter::Repeat(value.clone()));
                Value::iter(Iter::Take(value, times.count().unwrap_or(0)))
            }
            ("repeat_with", [function]) => Value::iter(Iter::Calls(function.clone())),
            ("from_fn", [function]) => Value::iter(Iter::Asks(function.clone())),
            ("successors", [first, function]) => {
                let first = match first {
                    Value::Option(Some(first)) => Some((**first).clone()),
                    _ => None,
                };
                Value::iter(Iter::Successors(first, function.clone()))
            }
            ("zip", [one, other]) => {
                let one = self.iter(one.clone())?;
                Value::iter(Iter::Zip(one, self.iter(other.clone())?))
            }
            ("from_ref", [value]) => Value::list([value.clone()]),
            _ => return Ok(None),
        }))
    }
}
