//! Texts and letters.

use crate::run::{
    eval::{Exit, Machine, Result},
    ty::{ANY, Ty, Whole},
    value::{Place, Value},
};

use super::{ENDLESS, Rc, bounds, format::fault, number::parsed, whole};

pub fn bytes<'a>(text: &str) -> impl Iterator<Item = Value<'a>> {
    let bytes = text.as_bytes().to_vec().into_iter();
    bytes.map(|it| Value::Integer(it.into(), Whole::U8))
}

/// `try_reserve`, that only fails with more than what there can be.
pub fn reserved<'a>(size: usize, more: &Value<'a>) -> Value<'a> {
    let most = isize::MAX as usize;
    let whole = more.count().and_then(|more| size.checked_add(more));
    if whole.is_some_and(|it| it <= most) {
        return Value::good(Value::Unit);
    }
    let text = "memory allocation failed because the computed capacity exceeded the \
                collection's maximum";
    Value::error(super::format::fault(
        "TryReserveError",
        "CapacityOverflow",
        text,
    ))
}

pub fn char_method<'a>(char: char, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let base = given.first().and_then(Value::whole).unwrap_or(10);
    let base = u32::try_from(base).ok().filter(|it| (2..=36).contains(it));
    let is = match name {
        "is_alphabetic" => char.is_alphabetic(),
        "is_alphanumeric" => char.is_alphanumeric(),
        "is_numeric" => char.is_numeric(),
        "is_whitespace" => char.is_whitespace(),
        "is_uppercase" => char.is_uppercase(),
        "is_lowercase" => char.is_lowercase(),
        "is_control" => char.is_control(),
        "is_digit" => char.is_digit(base?),
        "is_ascii" => char.is_ascii(),
        "is_ascii_digit" => char.is_ascii_digit(),
        "is_ascii_hexdigit" => char.is_ascii_hexdigit(),
        "is_ascii_alphabetic" => char.is_ascii_alphabetic(),
        "is_ascii_alphanumeric" => char.is_ascii_alphanumeric(),
        "is_ascii_uppercase" => char.is_ascii_uppercase(),
        "is_ascii_lowercase" => char.is_ascii_lowercase(),
        "is_ascii_whitespace" => char.is_ascii_whitespace(),
        "is_ascii_punctuation" => char.is_ascii_punctuation(),
        "is_ascii_graphic" => char.is_ascii_graphic(),
        "is_ascii_control" => char.is_ascii_control(),
        "eq_ignore_ascii_case" => match given.first()? {
            Value::Char(other) => char.eq_ignore_ascii_case(other),
            _ => return None,
        },
        _ => {
            return Some(match name {
                "to_digit" => {
                    let digit = char.to_digit(base?);
                    Value::option(digit.map(|it| Value::Integer(it.into(), Whole::U32)))
                }
                "len_utf8" => Value::size(char.len_utf8()),
                "len_utf16" => Value::size(char.len_utf16()),
                "to_uppercase" => Value::items(char.to_uppercase().map(Value::Char)),
                "to_lowercase" => Value::items(char.to_lowercase().map(Value::Char)),
                "to_ascii_uppercase" => Value::Char(char.to_ascii_uppercase()),
                "to_ascii_lowercase" => Value::Char(char.to_ascii_lowercase()),
                "encode_utf8" => {
                    let mut room = [0; 4];
                    let text = char.encode_utf8(&mut room);
                    if let Value::List(to) = given.first()? {
                        for (index, byte) in bytes(text).enumerate() {
                            to.put(index, byte);
                        }
                    }
                    Value::str(&*text)
                }
                "encode_utf16" => {
                    let mut room = [0; 2];
                    let units = char.encode_utf16(&mut room).iter();
                    let units = units.map(|it| Value::Integer((*it).into(), Whole::U16));
                    Value::list(units)
                }
                "escape_default" => Value::items(char.escape_default().map(Value::Char)),
                "escape_debug" => Value::items(char.escape_debug().map(Value::Char)),
                "escape_unicode" => Value::items(char.escape_unicode().map(Value::Char)),
                _ => return None,
            });
        }
    };
    Some(Value::Bool(is))
}

impl<'a> Machine<'a> {
    /// Where something is in a text: a text, a letter, some letters, or what a function says.
    fn matches(&mut self, text: &str, what: &Value<'a>) -> Result<'a, Vec<(usize, usize)>> {
        let what = what.open();
        if let Value::Text(what) = &what {
            let found = text.match_indices(&**what);
            return Ok(found.map(|(start, it)| (start, start + it.len())).collect());
        }
        let mut all = Vec::new();
        for (start, char) in text.char_indices() {
            let is_it = match &what {
                Value::Char(it) => *it == char,
                Value::List(list) => self.position(&list.all(), &Value::Char(char))?.is_some(),
                _ => self.call(&what, vec![Value::Char(char)], &ANY)?.truth() == Some(true),
            };
            if is_it {
                all.push((start, start + char.len_utf8()));
            }
        }
        Ok(all)
    }

    pub fn text_method(
        &mut self,
        text: &str,
        name: &str,
        given: &[Value<'a>],
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let list = |texts: Vec<&str>| Value::items(texts.into_iter().map(Value::str));
        let chars = || Value::items(text.chars().map(Value::Char));
        Ok(Some(match (name, given) {
            ("len", []) => Value::size(text.len()),
            ("is_empty", []) => Value::Bool(text.is_empty()),
            (
                "to_string" | "into_string" | "into_boxed_str" | "to_string_lossy" | "into_owned"
                | "display",
                [],
            ) => Value::text(text),
            ("as_str" | "as_mut_str" | "as_os_str", []) => Value::str(text),
            // The part of a path.
            ("to_str", []) => Value::some(Value::str(text)),
            ("as_bytes" | "into_bytes" | "to_vec", []) => Value::list(bytes(text)),
            ("bytes", []) => Value::items(bytes(text)),
            ("chars", []) => chars(),
            ("trim", []) => Value::str(text.trim()),
            ("trim_start", []) => Value::str(text.trim_start()),
            ("trim_end", []) => Value::str(text.trim_end()),
            ("trim_ascii", []) => Value::str(text.trim_ascii()),
            ("trim_ascii_start", []) => Value::str(text.trim_ascii_start()),
            ("trim_ascii_end", []) => Value::str(text.trim_ascii_end()),
            ("floor_char_boundary", [at]) => {
                Value::size(text.floor_char_boundary(at.count().unwrap_or(0)))
            }
            ("ceil_char_boundary", [at]) => {
                Value::size(text.ceil_char_boundary(at.count().unwrap_or(0)))
            }
            ("to_uppercase", []) => Value::text(text.to_uppercase()),
            ("to_lowercase", []) => Value::text(text.to_lowercase()),
            ("to_ascii_uppercase", []) => Value::text(text.to_ascii_uppercase()),
            ("to_ascii_lowercase", []) => Value::text(text.to_ascii_lowercase()),
            ("is_ascii", []) => Value::Bool(text.is_ascii()),
            ("eq_ignore_ascii_case", [other]) => {
                Value::Bool(text.eq_ignore_ascii_case(&super::text_of(other)))
            }
            ("escape_debug", []) => Value::items(text.escape_debug().map(Value::Char)),
            ("escape_default", []) => Value::items(text.escape_default().map(Value::Char)),
            ("escape_unicode", []) => Value::items(text.escape_unicode().map(Value::Char)),
            ("encode_utf16", []) => {
                let units = text.encode_utf16();
                Value::items(units.map(|it| Value::Integer(it.into(), Whole::U16)))
            }
            ("lines", []) => list(text.lines().collect()),
            ("split_whitespace", []) => list(text.split_whitespace().collect()),
            ("split_ascii_whitespace", []) => list(text.split_ascii_whitespace().collect()),
            ("repeat", [times]) => {
                Value::text(text.repeat(times.count().unwrap_or(0).min(ENDLESS)))
            }
            ("is_char_boundary", [at]) => {
                Value::Bool(at.count().is_some_and(|at| text.is_char_boundary(at)))
            }
            ("get", [range]) => {
                let Some(range) = super::range_of(range) else {
                    return Ok(None);
                };
                let bounds = bounds(&range, text.len());
                let part = bounds.and_then(|(start, end)| text.get(start..end));
                Value::option(part.map(Value::str))
            }
            ("split_at", [at]) => match at.count().and_then(|at| text.split_at_checked(at)) {
                Some((one, other)) => Value::tuple([Value::str(one), Value::str(other)]),
                None => return Err(Exit::Stop("it goes out of a text".into())),
            },
            ("split_at_checked", [at]) => {
                let parts = at.count().and_then(|at| text.split_at_checked(at));
                Value::option(
                    parts.map(|(one, other)| Value::tuple([Value::str(one), Value::str(other)])),
                )
            }
            ("concat", []) => Value::text(text),
            ("leak", []) => Value::text(text),
            ("into_boxed_bytes", []) => Value::list(bytes(text)),
            ("get_mut" | "split_at_mut" | "split_at_mut_checked", _) => {
                return self.text_method(text, &name.replace("_mut", ""), given, want);
            }
            ("reserve" | "reserve_exact" | "shrink_to" | "shrink_to_fit", _) => Value::Unit,
            ("try_reserve" | "try_reserve_exact", [more]) => reserved(text.len(), more),
            ("strip_prefix" | "trim_start_matches" | "starts_with", [what]) => {
                let mut end = 0;
                let mut is_there = false;
                for (start, last) in self.matches(text, what)? {
                    if start != end || is_there && name != "trim_start_matches" {
                        break;
                    }
                    (end, is_there) = (last, true);
                }
                match name {
                    "starts_with" => Value::Bool(is_there || is_nothing(what)),
                    "strip_prefix" if is_there || is_nothing(what) => {
                        Value::some(Value::str(&text[end..]))
                    }
                    "strip_prefix" => Value::Option(None),
                    _ => Value::str(&text[end..]),
                }
            }
            ("strip_suffix" | "trim_end_matches" | "ends_with", [what]) => {
                let mut found = self.matches(text, what)?;
                // The ones of a text can be on top of the last.
                if let Value::Text(what) = what.open()
                    && text.ends_with(&*what)
                    && !what.is_empty()
                {
                    let mut end = text.len();
                    found.clear();
                    while text[..end].ends_with(&*what) {
                        found.insert(0, (end - what.len(), end));
                        end -= what.len();
                    }
                }
                let (mut start, mut is_there) = (text.len(), false);
                for (first, end) in found.into_iter().rev() {
                    if end != start || is_there && name != "trim_end_matches" {
                        break;
                    }
                    (start, is_there) = (first, true);
                }
                match name {
                    "ends_with" => Value::Bool(is_there || is_nothing(what)),
                    "strip_suffix" if is_there || is_nothing(what) => {
                        Value::some(Value::str(&text[..start]))
                    }
                    "strip_suffix" => Value::Option(None),
                    _ => Value::str(&text[..start]),
                }
            }
            ("trim_matches", [what]) => {
                let start = self.text_method(text, "trim_start_matches", given, want)?;
                let start = start.as_ref().map(super::text_of).unwrap_or_default();
                return self.text_method(
                    &start,
                    "trim_end_matches",
                    std::slice::from_ref(what),
                    want,
                );
            }
            ("contains", [what]) => Value::Bool(!self.matches(text, what)?.is_empty()),
            ("find", [what]) => {
                let found = self.matches(text, what)?;
                Value::option(found.first().map(|it| Value::size(it.0)))
            }
            ("rfind", [Value::Text(what)]) => Value::option(text.rfind(&**what).map(Value::size)),
            ("rfind", [what]) => {
                let found = self.matches(text, what)?;
                Value::option(found.last().map(|it| Value::size(it.0)))
            }
            ("matches" | "rmatches", [what]) => {
                let mut found = self.matches(text, what)?;
                if name.starts_with('r') {
                    found.reverse();
                }
                let found = found.into_iter();
                Value::items(found.map(|(start, end)| Value::str(&text[start..end])))
            }
            ("match_indices" | "rmatch_indices", [what]) => {
                let mut found = self.matches(text, what)?;
                if name.starts_with('r') {
                    found.reverse();
                }
                let found = found.into_iter();
                Value::items(found.map(|(start, end)| {
                    Value::tuple([Value::size(start), Value::str(&text[start..end])])
                }))
            }
            ("split_once" | "rsplit_once", [what]) => {
                let found = self.matches(text, what)?;
                let found = if name == "split_once" {
                    found.first()
                } else {
                    found.last()
                };
                Value::option(found.map(|(start, end)| {
                    Value::tuple([Value::str(&text[..*start]), Value::str(&text[*end..])])
                }))
            }
            (
                "split" | "rsplit" | "split_terminator" | "rsplit_terminator" | "split_inclusive"
                | "splitn" | "rsplitn",
                [.., what],
            ) => {
                let mut found = self.matches(text, what)?;
                let most = match name {
                    "splitn" | "rsplitn" => given[0].count().unwrap_or(0),
                    _ => usize::MAX,
                };
                if most == 0 {
                    return Ok(Some(Value::items([])));
                }
                if name == "rsplitn" {
                    let extra = found.len().saturating_sub(most - 1);
                    found.drain(..extra);
                }
                found.truncate(most - 1);
                let (mut parts, mut start) = (Vec::new(), 0);
                for (end, next) in found {
                    let end = if name == "split_inclusive" { next } else { end };
                    parts.push(&text[start..end]);
                    start = next;
                }
                let ends_there = name.ends_with("terminator") || name == "split_inclusive";
                if !ends_there || start < text.len() {
                    parts.push(&text[start..]);
                }
                if name.starts_with('r') {
                    parts.reverse();
                }
                list(parts)
            }
            ("replace" | "replacen", [what, with, ..]) => {
                let most = given
                    .get(2)
                    .map_or(usize::MAX, |it| it.count().unwrap_or(0));
                let with = super::text_of(with);
                let (mut whole, mut start) = (String::new(), 0);
                for (end, next) in self.matches(text, what)?.into_iter().take(most) {
                    whole += &text[start..end];
                    whole += &with;
                    start = next;
                }
                Value::text(whole + &text[start..])
            }
            ("parse", []) => return self.parse(text, want).map(Some),
            _ => return Ok(None),
        }))
    }

    /// The parts of a text that can be changed.
    fn places_in(
        &mut self,
        place: &Rc<Place<'a>>,
        text: &str,
        name: &str,
        at: &Value<'a>,
    ) -> Result<'a, Option<Value<'a>>> {
        let part = |start, end| Value::Place(Rc::new(Place::Text(place.clone(), start, end)));
        if let Some(range) = super::range_of(at) {
            let bounds = bounds(&range, text.len());
            let bounds = bounds.filter(|(start, end)| text.get(*start..*end).is_some());
            return Ok(Some(Value::option(
                bounds.map(|(start, end)| part(start, end)),
            )));
        }
        let at = at.count().filter(|at| text.is_char_boundary(*at));
        let parts = at.map(|at| Value::tuple([part(0, at), part(at, text.len())]));
        match (name, parts) {
            ("split_at_mut", None) => Err(Exit::Stop("it goes out of a text".into())),
            ("split_at_mut", parts) => Ok(parts),
            (_, parts) => Ok(Some(Value::option(parts))),
        }
    }

    /// What changes a text where it is.
    pub fn change_text(
        &mut self,
        place: &Rc<Place<'a>>,
        text: &str,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let name = match (name, given.is_empty()) {
            ("get_mut" | "split_at_mut" | "split_at_mut_checked", false) => {
                return self.places_in(place, text, name, &given[0]);
            }
            ("as_mut_str" | "as_mut", true) => return Ok(Some(Value::Place(place.clone()))),
            (name, _) => name,
        };
        let mut text = text.to_owned();
        let out = || Exit::Stop("it goes out of a text".into());
        let at = given.first().and_then(Value::count);
        let gives = match (name, given) {
            ("push" | "push_str" | "write_str" | "write_char" | "write_fmt", [more]) => {
                match more.open() {
                    Value::Text(more) => text += &more,
                    Value::Char(more) => text.push(more),
                    _ => {
                        place.write(Value::Unknown);
                        return Ok(Some(Value::Unit));
                    }
                }
                match name.starts_with("write") {
                    true => Value::good(Value::Unit),
                    false => Value::Unit,
                }
            }
            ("extend", [more]) => {
                let more = self.values(more)?.unwrap_or_default();
                let more: Vec<_> = more.iter().map(Value::open).collect();
                match whole(&more) {
                    Value::Text(more) => text += &more,
                    _ => {
                        place.write(Value::Unknown);
                        return Ok(Some(Value::Unit));
                    }
                }
                Value::Unit
            }
            ("pop", []) => Value::option(text.pop().map(Value::Char)),
            ("clear", []) => {
                text.clear();
                Value::Unit
            }
            ("truncate", [_]) => {
                let at = at.unwrap_or(0).min(text.len());
                if !text.is_char_boundary(at) {
                    return Err(out());
                }
                text.truncate(at);
                Value::Unit
            }
            ("insert" | "insert_str", [_, more]) => {
                let at = at.filter(|it| text.is_char_boundary(*it)).ok_or_else(out)?;
                match more.open() {
                    Value::Char(more) => text.insert(at, more),
                    more => text.insert_str(at, &super::text_of(&more)),
                }
                Value::Unit
            }
            ("remove", [_]) => {
                let is_there = |it: &usize| *it < text.len() && text.is_char_boundary(*it);
                Value::Char(text.remove(at.filter(is_there).ok_or_else(out)?))
            }
            ("split_off", [_]) => {
                let at = at.filter(|it| text.is_char_boundary(*it)).ok_or_else(out)?;
                Value::text(text.split_off(at))
            }
            ("retain", [by]) => {
                let mut kept = String::new();
                for char in text.chars() {
                    if self.call(by, vec![Value::Char(char)], &ANY)?.truth() == Some(true) {
                        kept.push(char);
                    }
                }
                text = kept;
                Value::Unit
            }
            ("drain" | "replace_range", [range, ..]) => {
                let Some(range) = super::range_of(range) else {
                    return Ok(None);
                };
                let bounds = bounds(&range, text.len());
                let bounds = bounds.filter(|(start, end)| text.get(*start..*end).is_some());
                let (start, end) = bounds.ok_or_else(out)?;
                let old = text[start..end].to_owned();
                let with = given.get(1).map(super::text_of).unwrap_or_default();
                text.replace_range(start..end, &with);
                match name {
                    "drain" => Value::items(old.chars().map(Value::Char)),
                    _ => Value::Unit,
                }
            }
            ("make_ascii_uppercase", []) => {
                text.make_ascii_uppercase();
                Value::Unit
            }
            ("make_ascii_lowercase", []) => {
                text.make_ascii_lowercase();
                Value::Unit
            }
            ("extend_from_within", [range]) => {
                let Some(range) = super::range_of(range) else {
                    return Ok(None);
                };
                let bounds = bounds(&range, text.len());
                let more = bounds.and_then(|(start, end)| text.get(start..end));
                let more = more.ok_or_else(out)?.to_owned();
                text += &more;
                Value::Unit
            }
            _ => return Ok(None),
        };
        place.write(Value::text(text));
        Ok(Some(gives))
    }

    /// Without a type, only a number can be told from a mistake.
    fn parse(&mut self, text: &str, want: &Ty) -> Result<'a> {
        let ty = want.arg(0);
        let functions = self.index.functions(&ty.name, "from_str");
        if let Some(function) = functions.first() {
            let function = (*function).clone();
            return self.function(&function, vec![Value::text(text)], want);
        }
        if let Some(whole) = super::number::not_zero_in(ty) {
            let read = super::whole::read(text, 10, whole);
            return Ok(super::number::never_zero(read, true));
        }
        let name = ty.foreign().unwrap_or_default();
        if let Some(found) = parsed(text, name) {
            return Ok(found);
        }
        let or = |value: Option<Value<'a>>, ty: &str, error: &str| match value {
            Some(value) => Value::good(value),
            None => Value::error(fault(ty, "", error)),
        };
        Ok(match name {
            "String" | "SharedString" => Value::good(Value::text(text)),
            "OsString" => Value::good(Value::text_as(text, "OsString")),
            "PathBuf" => Value::good(super::written::path(text)),
            "bool" => or(
                text.parse().ok().map(Value::Bool),
                "ParseBoolError",
                "provided string was not `true` or `false`",
            ),
            "char" => match text.parse() {
                Ok(it) => Value::good(Value::Char(it)),
                Err(error) => {
                    let kind = if text.is_empty() {
                        "EmptyString"
                    } else {
                        "TooManyChars"
                    };
                    Value::error(fault("ParseCharError", kind, &error.to_string()))
                }
            },
            "" => {
                let whole = text.parse().ok().map(|it| Value::Integer(it, Whole::Any));
                let number = || text.parse().ok().map(Value::float);
                match whole.or_else(number) {
                    Some(number) => Value::good(number),
                    None => parsed(text, "i32").unwrap_or(Value::Unknown),
                }
            }
            _ => Value::Unknown,
        })
    }
}

/// An empty text is at the start and at the end of any.
fn is_nothing(what: &Value) -> bool {
    matches!(what.open(), Value::Text(it) if it.is_empty())
}
