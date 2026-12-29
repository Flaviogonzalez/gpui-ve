//! What gives values one at a time. Nothing is asked for before it is needed, because what goes
//! through them can have something to say each time, or never end.

use std::{collections::VecDeque, rc::Rc};

use crate::run::{
    eval::{Exit, Machine, Result, each_length},
    ty::{ANY, EACH, Float, Ty, Whole},
    value::{Iter, Kind, Like, List, Place, Value, Values, item, shared},
};

use super::{TRY, made, map, measure, whole, written};

impl<'a> Machine<'a> {
    /// Something to go through a value. Through a place, it gives the places of what it has.
    pub fn iter(&mut self, value: Value<'a>) -> Result<'a> {
        let read = value.read();
        let is_place = matches!(value, Value::Place(_));
        Ok(match &read {
            Value::Iter(_) => read,
            Value::List(list) if is_place && !matches!(list.kind, Kind::Set | Kind::Sorted) => {
                Value::items((0..list.len()).map(|index| item(list, index)))
            }
            // `for it in &mut list[1..]`.
            Value::List(list) if list.kind == Kind::View => {
                Value::items((0..list.len()).map(|index| item(list, index)))
            }
            Value::Map(map) => {
                let entries = map.borrow().entries.clone();
                Value::items(entries.into_iter().map(|(key, value)| {
                    let value = match is_place {
                        true => Value::Place(Rc::new(Place::Entry(map.clone(), key.clone()))),
                        false => value,
                    };
                    Value::tuple([key, value])
                }))
            }
            Value::Option(Some(_)) if is_place => {
                Value::items([value.place_of(0).unwrap_or(Value::Unknown)])
            }
            Value::Range(range) => match range.start.as_ref().map(Value::open) {
                Some(Value::Char(start)) => {
                    let end = match range.end.as_ref().map(Value::open) {
                        Some(Value::Char(end)) => Some(u32::from(end)),
                        _ => None,
                    };
                    let end = end.map(|it| i128::from(it) + i128::from(range.is_closed));
                    Value::iter(Iter::Numbers {
                        next: u32::from(start).into(),
                        end,
                        by: 1,
                        like: Like::Char,
                    })
                }
                Some(Value::Integer(start, whole)) => {
                    let end = match &range.end {
                        Some(end) => match end.whole() {
                            Some(end) => Some(end + i128::from(range.is_closed)),
                            // It would not end.
                            None => Some(start),
                        },
                        None => None,
                    };
                    Value::iter(Iter::Numbers {
                        next: start,
                        end,
                        by: 1,
                        like: Like::Whole(whole),
                    })
                }
                _ => Value::items([]),
            },
            Value::Struct(_) => {
                if self.own_function(&read, "next").is_some() {
                    return Ok(Value::iter(Iter::Own(value)));
                }
                for name in ["into_iter", "iter"] {
                    if let Some(function) = self.own_function(&read, name) {
                        let made = self.function(&function, vec![value], &ANY)?;
                        return self.iter(made);
                    }
                }
                match self.derefs(&read, "deref_mut")? {
                    Some(inside) => self.iter(inside)?,
                    None => Value::items([]),
                }
            }
            Value::Counted(it) => self.iter((**it).clone())?,
            _ => Value::items(self.values(&read)?.unwrap_or_default()),
        })
    }

    /// All the values of whatever can be gone through, until its end.
    pub fn values(&mut self, value: &Value<'a>) -> Result<'a, Option<Values<'a>>> {
        Ok(Some(match value {
            Value::List(values) => values.all(),
            Value::Place(place) => return self.values(&place.read()),
            Value::Counted(value) | Value::Good(value) if self.can_go_through(value) => {
                return self.values(value);
            }
            Value::Option(value) => value.iter().map(|it| (**it).clone()).collect(),
            Value::Good(value) => vec![(**value).clone()],
            Value::Default | Value::Error(_) => Vec::new(),
            Value::Iter(_) | Value::Map(_) | Value::Range(_) => {
                let iter = self.iter(value.clone())?;
                let mut values = Vec::new();
                while let Some(value) = self.next(&iter)? {
                    values.push(value);
                }
                values
            }
            Value::Struct(_) if self.can_go_through(value) => {
                let iter = self.iter(value.clone())?;
                return self.values(&iter);
            }
            _ => return Ok(None),
        }))
    }

    pub fn can_go_through(&self, value: &Value<'a>) -> bool {
        match value {
            Value::List(_) | Value::Iter(_) | Value::Map(_) | Value::Range(_) => true,
            Value::Counted(it) => self.can_go_through(it),
            Value::Struct(_) => {
                let has = |name: &str| self.own_function(value, name).is_some();
                has("next") || has("into_iter")
            }
            _ => false,
        }
    }

    pub fn next(&mut self, iter: &Value<'a>) -> Result<'a, Option<Value<'a>>> {
        self.ask(iter, false)
    }

    fn ask(&mut self, iter: &Value<'a>, back: bool) -> Result<'a, Option<Value<'a>>> {
        self.step()?;
        let Value::Iter(iter) = iter else {
            return Ok(None);
        };
        let mut state = iter.replace(Iter::Busy);
        let found = self.advance(&mut state, back);
        *iter.borrow_mut() = state;
        found
    }

    fn holds(&mut self, function: &Value<'a>, value: &Value<'a>) -> Result<'a, bool> {
        Ok(self.call(function, vec![value.clone()], &ANY)?.truth() == Some(true))
    }

    fn advance(&mut self, state: &mut Iter<'a>, back: bool) -> Result<'a, Option<Value<'a>>> {
        // These can only know what is at the end by going until there.
        let is_forward = matches!(
            state,
            Iter::TakeWhile(..)
                | Iter::SkipWhile(..)
                | Iter::MapWhile(..)
                | Iter::Scan(..)
                | Iter::Take(..)
                | Iter::Skip(..)
                | Iter::StepBy(..)
                | Iter::Enumerate(..)
                | Iter::Zip(..)
                | Iter::Read(..)
        );
        if back && is_forward {
            let mut all = VecDeque::new();
            while let Some(value) = self.advance(state, false)? {
                all.push_back(value);
            }
            *state = Iter::Items(all);
        }
        Ok(match state {
            Iter::Busy => None,
            Iter::Items(items) if back => items.pop_back(),
            Iter::Items(items) => items.pop_front(),
            Iter::Numbers {
                next,
                end,
                by,
                like,
            } => {
                if end.is_some_and(|end| *next >= end) {
                    return Ok(None);
                }
                let number = match (back, end) {
                    (true, Some(end)) => {
                        *end -= 1;
                        if matches!(like, Like::Char) && *end == 0xdfff {
                            *end = 0xd7ff;
                        }
                        *end
                    }
                    _ => {
                        if matches!(like, Like::Char) && *next == 0xd800 {
                            *next = 0xe000;
                        }
                        *next += *by;
                        *next - *by
                    }
                };
                Some(match like {
                    Like::Whole(whole) => Value::Integer(number, *whole),
                    Like::Char => {
                        let char = u32::try_from(number).ok().and_then(char::from_u32);
                        char.map_or(Value::Unknown, Value::Char)
                    }
                })
            }
            Iter::Map(from, by, want) => match self.ask(from, back)? {
                Some(value) => Some(self.call(by, vec![value], want)?),
                None => None,
            },
            Iter::Filter(from, by) => {
                while let Some(value) = self.ask(from, back)? {
                    if self.holds(by, &value)? {
                        return Ok(Some(value));
                    }
                }
                None
            }
            Iter::FilterMap(from, by) => {
                while let Some(value) = self.ask(from, back)? {
                    let found = self.call(by, vec![value], &ANY)?.read();
                    match found {
                        Value::Option(Some(value)) => return Ok(Some((*value).clone())),
                        Value::Option(None) | Value::Default => {}
                        _ => return Ok(Some(Value::Unknown)),
                    }
                }
                None
            }
            Iter::Flat {
                from,
                by,
                front,
                back: last,
            } => loop {
                let here = if back { &mut *last } else { &mut *front };
                if let Some(inside) = here {
                    if let Some(value) = self.ask(inside, back)? {
                        return Ok(Some(value));
                    }
                    *here = None;
                }
                let Some(value) = self.ask(from, back)? else {
                    let other = if back { &mut *front } else { &mut *last };
                    let Some(other) = other else {
                        return Ok(None);
                    };
                    return self.ask(other, back);
                };
                let value = match by {
                    Some(by) => self.call(by, vec![value], &ANY)?,
                    None => value,
                };
                let inside = match value.read() {
                    Value::Unknown => Value::items([value]),
                    // It was already asked for as an element.
                    Value::Element(_) | Value::Text(_) => Value::items([value]),
                    _ => self.iter(value)?,
                };
                *here = Some(inside);
            },
            Iter::TakeWhile(from, by) => {
                let value = self.ask(from, false)?;
                match value {
                    Some(value) if self.holds(by, &value)? => Some(value),
                    _ => {
                        *state = Iter::Items(VecDeque::new());
                        None
                    }
                }
            }
            Iter::SkipWhile(from, by) => {
                if let Some(by) = by.take() {
                    while let Some(value) = self.ask(from, false)? {
                        if !self.holds(&by, &value)? {
                            return Ok(Some(value));
                        }
                    }
                }
                self.ask(from, false)?
            }
            Iter::MapWhile(from, by) => {
                let found = match self.ask(from, false)? {
                    Some(value) => self.call(by, vec![value], &ANY)?.read(),
                    None => Value::Option(None),
                };
                match found {
                    Value::Option(Some(value)) => Some((*value).clone()),
                    _ => {
                        *state = Iter::Items(VecDeque::new());
                        None
                    }
                }
            }
            Iter::Inspect(from, by) => match self.ask(from, back)? {
                Some(value) => {
                    self.call(by, vec![value.clone()], &ANY)?;
                    Some(value)
                }
                None => None,
            },
            Iter::Scan(from, kept, by) => {
                let Some(value) = self.ask(from, false)? else {
                    return Ok(None);
                };
                let place = Value::Place(Rc::new(Place::Slot(kept.clone())));
                match self.call(by, vec![place, value], &ANY)?.read() {
                    Value::Option(Some(value)) => Some((*value).clone()),
                    _ => {
                        *state = Iter::Items(VecDeque::new());
                        None
                    }
                }
            }
            Iter::Take(_, 0) => None,
            Iter::Take(from, left) => {
                *left -= 1;
                self.ask(from, false)?
            }
            Iter::Skip(from, count) => {
                for _ in 0..std::mem::take(count) {
                    if self.ask(from, false)?.is_none() {
                        return Ok(None);
                    }
                }
                self.ask(from, false)?
            }
            Iter::StepBy(from, by, is_first) => {
                let skipped = if std::mem::take(is_first) { 0 } else { *by - 1 };
                for _ in 0..skipped {
                    if self.ask(from, false)?.is_none() {
                        return Ok(None);
                    }
                }
                self.ask(from, false)?
            }
            Iter::Enumerate(from, count) => match self.ask(from, false)? {
                Some(value) => {
                    *count += 1;
                    Some(Value::tuple([Value::size(*count - 1), value]))
                }
                None => None,
            },
            Iter::Zip(one, other) => {
                let Some(one) = self.ask(one, false)? else {
                    return Ok(None);
                };
                let other = self.ask(other, false)?;
                other.map(|other| Value::tuple([one, other]))
            }
            Iter::Chain(one, other) => {
                let (first, second) = if back { (other, one) } else { (one, other) };
                match self.ask(first, back)? {
                    Some(value) => Some(value),
                    None => self.ask(second, back)?,
                }
            }
            Iter::Rev(from) => self.ask(from, !back)?,
            Iter::Copied(from) => self.ask(from, back)?.map(|it| self.cloned(&it.read())),
            Iter::Peek(from, peeked) => match (back, peeked.take()) {
                (false, Some(value)) => value,
                (true, Some(value)) => {
                    let found = self.ask(from, true)?;
                    match found {
                        Some(_) => {
                            *peeked = Some(value);
                            found
                        }
                        None => value,
                    }
                }
                (back, None) => self.ask(from, back)?,
            },
            Iter::Cycle(all, now) => match self.ask(now, false)? {
                Some(value) => Some(value),
                None if self.left(all).1 == Some(0) => None,
                None => {
                    *now = all.copy();
                    self.ask(now, false)?
                }
            },
            Iter::Repeat(value) => Some(self.cloned(value)),
            Iter::Calls(function) => Some(self.call(function, Vec::new(), &ANY)?),
            Iter::Asks(function) => match self.call(function, Vec::new(), &ANY)?.read() {
                Value::Option(Some(value)) => Some((*value).clone()),
                _ => None,
            },
            Iter::Successors(now, by) => {
                let Some(value) = now.take() else {
                    return Ok(None);
                };
                if let Value::Option(Some(next)) = self.call(by, vec![value.clone()], &ANY)?.read()
                {
                    *now = Some((*next).clone());
                }
                Some(value)
            }
            Iter::Read(from, part) => self.next_read(from, *part)?,
            Iter::Own(from) => {
                let next = if back { "next_back" } else { "next" };
                let Some(function) = self.own_function(&from.read(), next) else {
                    return Ok(None);
                };
                match self.function(&function, vec![from.clone()], &ANY)?.read() {
                    Value::Option(Some(value)) => Some((*value).clone()),
                    _ => None,
                }
            }
        })
    }

    /// What a function that can stop gives when it doesn't, before it is called at all.
    fn goes_on(&mut self, by: &Value<'a>, value: Value<'a>, want: &Ty) -> Value<'a> {
        let ends = match by {
            Value::Closure(it) => match &it.code.output {
                syn::ReturnType::Type(_, ty) => self.ty(ty, &it.at).foreign().map(String::from),
                syn::ReturnType::Default => ends_in(&it.code.body),
            },
            _ => None,
        };
        let ends = want
            .foreign()
            .filter(|it| *it != TRY)
            .map(String::from)
            .or(ends);
        match ends.as_deref() {
            Some("Result") => Value::good(value),
            Some("ControlFlow") => made("ControlFlow", "Continue", vec![("0".into(), value)]),
            Some("Option") => Value::some(value),
            _ => Value::Unknown,
        }
    }

    fn says_its_size(&self, iter: &Value<'a>) -> bool {
        let Value::Iter(iter) = iter else {
            return false;
        };
        let iter = iter.borrow();
        matches!(&*iter, Iter::Own(own) if self.own_function(&own.read(), "size_hint").is_some())
    }

    /// How many are left, at least and at most.
    fn left(&self, iter: &Value<'a>) -> (usize, Option<usize>) {
        let Value::Iter(iter) = iter else {
            return (0, None);
        };
        let less = |(least, most): (usize, Option<usize>), by: usize| {
            (
                least.saturating_sub(by),
                most.map(|it| it.saturating_sub(by)),
            )
        };
        match &*iter.borrow() {
            Iter::Items(items) => (items.len(), Some(items.len())),
            Iter::Numbers {
                next, end, like, ..
            } => match end {
                Some(end) => {
                    // The numbers between them are not letters.
                    let gap = matches!(like, Like::Char) && *next < 0xd800 && *end > 0xdfff;
                    let count = end - next - if gap { 0x800 } else { 0 };
                    let count = usize::try_from(count).unwrap_or(0);
                    (count, Some(count))
                }
                None => (usize::MAX, None),
            },
            Iter::Map(from, ..)
            | Iter::Inspect(from, _)
            | Iter::Enumerate(from, _)
            | Iter::Rev(from)
            | Iter::Copied(from) => self.left(from),
            Iter::Peek(from, peeked) => {
                let (least, most) = self.left(from);
                let more = usize::from(matches!(peeked, Some(Some(_))));
                (least + more, most.map(|it| it + more))
            }
            Iter::Take(from, count) => {
                let (least, most) = self.left(from);
                (least.min(*count), Some(most.unwrap_or(*count).min(*count)))
            }
            Iter::Skip(from, count) => less(self.left(from), *count),
            Iter::StepBy(from, by, is_first) => {
                let (least, most) = self.left(from);
                let count = |it: usize| match is_first {
                    true => it.div_ceil(*by),
                    false => it / by,
                };
                (count(least), most.map(count))
            }
            Iter::Zip(one, other) => {
                let (one, other) = (self.left(one), self.left(other));
                let most = match (one.1, other.1) {
                    (Some(one), Some(other)) => Some(one.min(other)),
                    (one, other) => one.or(other),
                };
                (one.0.min(other.0), most)
            }
            Iter::Chain(one, other) => {
                let (one, other) = (self.left(one), self.left(other));
                let most = one.1.zip(other.1).map(|(one, other)| one + other);
                (one.0.saturating_add(other.0), most)
            }
            Iter::Filter(from, _)
            | Iter::FilterMap(from, _)
            | Iter::TakeWhile(from, _)
            | Iter::SkipWhile(from, _)
            | Iter::MapWhile(from, _)
            | Iter::Scan(from, ..) => (0, self.left(from).1),
            Iter::Repeat(_) | Iter::Calls(_) => (usize::MAX, None),
            Iter::Cycle(all, _) => match self.left(all) {
                (0, Some(0)) => (0, Some(0)),
                (0, _) => (0, None),
                _ => (usize::MAX, None),
            },
            _ => (0, None),
        }
    }

    /// What `collect` makes of some values.
    pub fn collect(&mut self, values: Values<'a>, ty: &Ty) -> Result<'a> {
        let from = Value::items(values);
        self.collected(&from, ty)
    }

    fn collected(&mut self, from: &Value<'a>, ty: &Ty) -> Result<'a> {
        let ty = ty.held();
        let name = ty.foreign().unwrap_or_default();
        if matches!(name, "Rc" | "Arc") {
            let inside = self.collected(from, ty.arg(0))?;
            return Ok(Value::Counted(Rc::new(inside)));
        }
        if matches!(name, "Result" | "Option" | TRY) {
            let mut values = Vec::new();
            let mut is_result = name == "Result";
            while let Some(value) = self.next(from)? {
                match value.read() {
                    Value::Good(value) => {
                        is_result = true;
                        values.push((*value).clone());
                    }
                    Value::Option(Some(value)) => values.push((*value).clone()),
                    Value::Default => return Ok(Value::Option(None)),
                    value @ (Value::Error(_) | Value::Option(None)) => return Ok(value),
                    _ => return Ok(Value::Unknown),
                }
            }
            let all = self.collect(values, ty.arg(0))?;
            return Ok(if is_result {
                Value::good(all)
            } else {
                Value::some(all)
            });
        }
        if self.is_own(&ty.name) {
            let functions = self.index.functions(&ty.name, "from_iter");
            return match functions.first() {
                Some(function) => {
                    let function = (*function).clone();
                    self.function(&function, vec![from.clone()], ty)
                }
                None => Ok(Value::Unknown),
            };
        }
        let mut values = Vec::new();
        while let Some(value) = self.next(from)? {
            values.push(value);
        }
        let item = ty.item();
        for value in &mut values {
            *value = self.typed(value.clone(), &item)?;
        }
        let mut set = |machine: &mut Self, kind| -> Result<'a> {
            let set = Value::of_kind(kind, []);
            if let Value::List(list) = &set {
                for value in values.drain(..) {
                    machine.put_in_set(list, value)?;
                }
            }
            Ok(set)
        };
        Ok(match name {
            "" => Value::of_kind(Kind::Loose, values),
            "String" | "SharedString" | "str" => {
                let values: Vec<_> = values.iter().map(Value::open).collect();
                whole(&values)
            }
            "OsString" => {
                let texts = values.iter().map(super::text_of);
                Value::text_as(texts.collect::<String>(), "OsString")
            }
            "PathBuf" => {
                let parts = values.iter().map(written::path_text);
                written::path(parts.collect::<std::path::PathBuf>())
            }
            "HashSet" => set(self, Kind::Set)?,
            "BTreeSet" => set(self, Kind::Sorted)?,
            "BinaryHeap" => self.heap(values)?,
            "VecDeque" | "LinkedList" => {
                Value::of_kind(Kind::of(name).unwrap_or(Kind::Vec), values)
            }
            "HashMap" | "BTreeMap" => {
                let map = map(name == "BTreeMap");
                if let Value::Map(map) = &map {
                    for value in values {
                        if let Value::Tuple(pair) = value.read()
                            && let [key, value] = &pair[..]
                        {
                            self.put_key(map, key.clone(), value.clone())?;
                        }
                    }
                }
                map
            }
            "()" if ty.args.is_empty() => Value::Unit,
            "()" => {
                let mut sides = vec![Vec::new(); ty.args.len()];
                for value in values {
                    for (index, side) in sides.iter_mut().enumerate() {
                        side.push(value.read().part(index).unwrap_or(Value::Unknown));
                    }
                }
                let mut all = Vec::new();
                for (side, ty) in sides.into_iter().zip(&ty.args) {
                    all.push(self.collect(side, ty)?);
                }
                Value::tuple(all)
            }
            _ => Value::list(values),
        })
    }

    pub fn iter_method(
        &mut self,
        from: Value<'a>,
        name: &str,
        given: &[Value<'a>],
        generic: &Ty,
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let count = given.first().and_then(Value::count);
        let lazy = |iter: Iter<'a>| Ok(Some(Value::iter(iter)));
        let one = || given[0].clone();
        match (name, given) {
            ("iter" | "into_iter" | "by_ref" | "fuse" | "iter_mut" | "as_mut", []) => {
                return Ok(Some(from));
            }
            ("map", [_]) => {
                let want = if want.is(EACH) {
                    want.arg(0).clone()
                } else {
                    ANY.clone()
                };
                return lazy(Iter::Map(from, one(), want));
            }
            ("filter", [_]) => return lazy(Iter::Filter(from, one())),
            ("filter_map", [_]) => return lazy(Iter::FilterMap(from, one())),
            ("flat_map" | "flatten", _) => {
                return lazy(Iter::Flat {
                    from,
                    by: given.first().cloned(),
                    front: None,
                    back: None,
                });
            }
            ("take_while", [_]) => return lazy(Iter::TakeWhile(from, one())),
            ("skip_while", [_]) => return lazy(Iter::SkipWhile(from, Some(one()))),
            ("map_while", [_]) => return lazy(Iter::MapWhile(from, one())),
            ("inspect", [_]) => return lazy(Iter::Inspect(from, one())),
            ("scan", [start, by]) => {
                return lazy(Iter::Scan(from, shared(start.clone()), by.clone()));
            }
            ("take", [_]) => return lazy(Iter::Take(from, count.unwrap_or(0))),
            ("skip", [_]) => return lazy(Iter::Skip(from, count.unwrap_or(0))),
            ("step_by", [_]) => return lazy(Iter::StepBy(from, count.unwrap_or(1).max(1), true)),
            ("enumerate", []) => return lazy(Iter::Enumerate(from, 0)),
            ("zip", [other]) => {
                let other = self.iter(other.clone())?;
                return lazy(Iter::Zip(from, other));
            }
            ("chain", [other]) => {
                let other = self.iter(other.clone())?;
                return lazy(Iter::Chain(from, other));
            }
            ("rev", []) => return lazy(Iter::Rev(from)),
            ("copied" | "cloned", []) => return lazy(Iter::Copied(from)),
            ("peekable", []) => return lazy(Iter::Peek(from, None)),
            ("cycle", []) => return lazy(Iter::Cycle(from.copy(), from)),
            _ => {}
        }
        // The rest ask for some values, or for all.
        Ok(Some(match (name, given) {
            ("next", []) => Value::option(self.next(&from)?),
            ("next_back", []) => Value::option(self.ask(&from, true)?),
            ("nth", [_]) | ("nth_back", [_]) => {
                let back = name == "nth_back";
                for _ in 0..count.unwrap_or(0) {
                    if self.ask(&from, back)?.is_none() {
                        break;
                    }
                }
                Value::option(self.ask(&from, back)?)
            }
            ("peek" | "peek_mut", []) => {
                let Value::Iter(state) = &from else {
                    return Ok(None);
                };
                let (inside, peeked) = match &*state.borrow() {
                    Iter::Peek(inside, peeked) => (inside.clone(), peeked.clone()),
                    _ => return Ok(None),
                };
                let found = match peeked {
                    Some(found) => found,
                    None => self.next(&inside)?,
                };
                *state.borrow_mut() = Iter::Peek(inside, Some(found.clone()));
                match found {
                    // What it is can be changed, before it is asked for.
                    Some(found) if name == "peek_mut" => {
                        let slot = shared(found);
                        let place = Value::Place(Rc::new(Place::Slot(slot)));
                        if let Iter::Peek(_, peeked) = &mut *state.borrow_mut() {
                            *peeked = Some(Some(place.clone()));
                        }
                        Value::some(place)
                    }
                    found => Value::option(found),
                }
            }
            ("next_if" | "next_if_eq", [by]) => {
                let peeked = self.iter_method(from.clone(), "peek", &[], &ANY, &ANY)?;
                let Some(Value::Option(Some(peeked))) = peeked else {
                    return Ok(Some(Value::Option(None)));
                };
                let holds = match name {
                    "next_if" => self.holds(by, &peeked)?,
                    _ => self.equals(&peeked, by)? == Some(true),
                };
                match holds {
                    true => Value::option(self.next(&from)?),
                    false => Value::Option(None),
                }
            }
            // It is only taken when what is made of it is right.
            ("next_if_map" | "next_if_map_mut", [by]) => {
                let is_place = name.ends_with("mut");
                let peek = if is_place { "peek_mut" } else { "peek" };
                let peeked = self.iter_method(from.clone(), peek, &[], &ANY, &ANY)?;
                let Some(Value::Option(Some(peeked))) = peeked else {
                    return Ok(Some(Value::Option(None)));
                };
                match self.call(by, vec![(*peeked).clone()], &ANY)?.read() {
                    Value::Good(it) | Value::Option(Some(it)) => {
                        self.next(&from)?;
                        Value::Option(Some(it))
                    }
                    _ => Value::Option(None),
                }
            }
            // From here on it goes through what the slice changes.
            ("as_mut_slice", []) => {
                let values = self.values(&from)?.unwrap_or_default();
                let list = List::new(Kind::Vec, values.iter().map(Value::read).collect());
                let all: Vec<_> = (0..list.len()).map(|index| item(&list, index)).collect();
                if let Value::Iter(iter) = &from {
                    *iter.borrow_mut() = Iter::Items(all.iter().cloned().collect());
                }
                Value::of_kind(Kind::View, all)
            }
            ("as_slice" | "into_slice", []) => {
                let values = self.values(&from.copy())?.unwrap_or_default();
                match name {
                    // Those of an `iter_mut` can still be changed.
                    "into_slice" => Value::of_kind(Kind::View, values),
                    _ => Value::list(values.iter().map(Value::read)),
                }
            }
            ("collect", []) => {
                let ty = if generic.is_any() { want } else { generic };
                self.collected(&from, ty)?
            }
            ("len" | "size_hint", []) if self.says_its_size(&from) => {
                let Value::Iter(state) = &from else {
                    return Ok(None);
                };
                let own = match &*state.borrow() {
                    Iter::Own(own) => own.clone(),
                    _ => return Ok(None),
                };
                let hint = self.own_method(&own, "size_hint", &[])?;
                match name {
                    "len" => hint.and_then(|it| it.part(0)).unwrap_or(Value::Unknown),
                    _ => hint.unwrap_or(Value::Unknown),
                }
            }
            ("len", []) => Value::size(self.left(&from).0),
            ("size_hint", []) => {
                let (least, most) = self.left(&from);
                Value::tuple([Value::size(least), Value::option(most.map(Value::size))])
            }
            ("is_empty", []) => Value::Bool(self.left(&from).0 == 0),
            ("count", []) => {
                let mut count = 0;
                while self.next(&from)?.is_some() {
                    count += 1;
                }
                Value::size(count)
            }
            ("last", []) => {
                let mut last = None;
                while let Some(value) = self.next(&from)? {
                    last = Some(value);
                }
                Value::option(last)
            }
            ("for_each", [by]) => {
                while let Some(value) = self.next(&from)? {
                    self.call(by, vec![value], &ANY)?;
                }
                Value::Unit
            }
            ("find" | "rfind", [by]) => {
                while let Some(value) = self.ask(&from, name == "rfind")? {
                    if self.holds(by, &value)? {
                        return Ok(Some(Value::some(value)));
                    }
                }
                Value::Option(None)
            }
            ("find_map", [by]) => {
                while let Some(value) = self.next(&from)? {
                    let found = self.call(by, vec![value], want)?.read();
                    if matches!(found, Value::Option(Some(_))) {
                        return Ok(Some(found));
                    }
                }
                Value::Option(None)
            }
            ("position", [by]) => {
                let mut index = 0;
                while let Some(value) = self.next(&from)? {
                    if self.holds(by, &value)? {
                        return Ok(Some(Value::some(Value::size(index))));
                    }
                    index += 1;
                }
                Value::Option(None)
            }
            ("rposition", [by]) => {
                let values = self.values(&from)?.unwrap_or_default();
                for (index, value) in values.iter().enumerate().rev() {
                    if self.holds(by, value)? {
                        return Ok(Some(Value::some(Value::size(index))));
                    }
                }
                Value::Option(None)
            }
            ("any", [by]) => {
                while let Some(value) = self.next(&from)? {
                    if self.holds(by, &value)? {
                        return Ok(Some(Value::Bool(true)));
                    }
                }
                Value::Bool(false)
            }
            ("all", [by]) => {
                while let Some(value) = self.next(&from)? {
                    if !self.holds(by, &value)? {
                        return Ok(Some(Value::Bool(false)));
                    }
                }
                Value::Bool(true)
            }
            ("fold" | "rfold", [start, by]) => {
                let mut whole = self.typed(start.clone(), want)?;
                while let Some(value) = self.ask(&from, name == "rfold")? {
                    let ty = crate::run::call::type_of(&whole);
                    whole = self.call(by, vec![whole, value], &ty)?;
                }
                whole
            }
            ("try_fold" | "try_rfold", [start, by]) => {
                let mut whole = start.clone();
                let mut last = self.goes_on(by, whole.clone(), want);
                while let Some(value) = self.ask(&from, name == "try_rfold")? {
                    last = self.call(by, vec![whole, value], &ANY)?.read();
                    match &last {
                        Value::Option(Some(it)) | Value::Good(it) => whole = (**it).clone(),
                        Value::Variant(it) if it.name == "Continue" => {
                            whole = it.fields.first().map_or(Value::Unit, |it| it.1.clone());
                        }
                        _ => return Ok(Some(last)),
                    }
                }
                last
            }
            ("try_for_each", [by]) => {
                let mut last = self.goes_on(by, Value::Unit, want);
                while let Some(value) = self.next(&from)? {
                    last = self.call(by, vec![value], &ANY)?.read();
                    let goes_on = match &last {
                        Value::Option(Some(_)) | Value::Good(_) => true,
                        Value::Variant(it) => it.name == "Continue",
                        _ => false,
                    };
                    if !goes_on {
                        break;
                    }
                }
                last
            }
            ("reduce", [by]) => {
                let Some(mut whole) = self.next(&from)? else {
                    return Ok(Some(Value::Option(None)));
                };
                while let Some(value) = self.next(&from)? {
                    whole = self.call(by, vec![whole, value], &ANY)?;
                }
                Value::some(whole)
            }
            ("sum" | "product", []) => {
                let ty = if generic.is_any() { want } else { generic };
                if self.is_own(&ty.name) {
                    let functions = self.index.functions(&ty.name, name);
                    let Some(function) = functions.first() else {
                        return Ok(Some(Value::Unknown));
                    };
                    let function = (*function).clone();
                    return self.function(&function, vec![from], ty).map(Some);
                }
                if matches!(ty.foreign(), Some("Option" | "Result" | TRY)) {
                    let all = self.collected(&from, ty)?;
                    let (is_result, inside) = match &all {
                        Value::Good(it) => (true, (**it).clone()),
                        Value::Option(Some(it)) => (false, (**it).clone()),
                        _ => return Ok(Some(all)),
                    };
                    let inside = self.iter(inside)?;
                    let sum = self.iter_method(inside, name, &[], ty.arg(0), &ANY)?;
                    let sum = sum.unwrap_or(Value::Unknown);
                    return Ok(Some(if is_result {
                        Value::good(sum)
                    } else {
                        Value::some(sum)
                    }));
                }
                let method = if name == "sum" { "add" } else { "mul" };
                let mut whole = match self.next(&from)? {
                    Some(first) => self.typed(first.open(), ty)?,
                    None => {
                        let start = if name == "sum" { 0 } else { 1 };
                        if let Some(float) = Float::of(ty.foreign().unwrap_or_default()) {
                            // Rust starts from a zero that adds nothing to any other.
                            let start = if name == "sum" { -0. } else { 1. };
                            return Ok(Some(Value::Number(start, float)));
                        }
                        return self.typed(Value::Integer(start, Whole::Any), ty).map(Some);
                    }
                };
                while let Some(value) = self.next(&from)? {
                    whole = self.operate(method, whole, value.open())?;
                }
                whole
            }
            ("max" | "min", []) | ("max_by" | "min_by" | "max_by_key" | "min_by_key", [_]) => {
                let values = self.values(&from)?.unwrap_or_default();
                // The lengths of different units can't be told apart by the order of their type.
                if given.is_empty()
                    && let Some(Value::Length(length)) = values.first()
                {
                    let numbers: Option<Vec<_>> = values.iter().map(measure).collect();
                    let numbers = numbers.unwrap_or_default().into_iter();
                    let end = match name {
                        "max" => numbers.reduce(f64::max),
                        _ => numbers.reduce(f64::min),
                    };
                    let end = end.map(|it| Value::Length(each_length(*length, |_| it)));
                    return Ok(Some(Value::option(end)));
                }
                match self.sorted(values, name.ends_with("key"), given.first())? {
                    // Of the ones that are the same, the last is the greatest.
                    Some(sorted) if name.starts_with("max") => {
                        Value::option(sorted.last().cloned())
                    }
                    Some(sorted) => Value::option(sorted.first().cloned()),
                    None => Value::Unknown,
                }
            }
            ("partition", [by]) => {
                let (mut one, mut other) = (Vec::new(), Vec::new());
                while let Some(value) = self.next(&from)? {
                    match self.holds(by, &value)? {
                        true => one.push(value),
                        false => other.push(value),
                    }
                }
                let ty = if generic.is_any() {
                    want.arg(0)
                } else {
                    generic
                };
                let one = self.collect(one, ty)?;
                Value::tuple([one, self.collect(other, ty)?])
            }
            ("unzip", []) => {
                let any = Ty::new("()", vec![ANY.clone(), ANY.clone()]);
                let ty = if want.is("()") { want } else { &any };
                self.collected(&from, ty)?
            }
            ("eq" | "ne" | "cmp" | "partial_cmp" | "lt" | "le" | "gt" | "ge", [other]) => {
                let one = Value::list(self.values(&from)?.unwrap_or_default());
                let other = Value::list(self.values(other)?.unwrap_or_default());
                return self.any_method(&one, name, &[other], &ANY);
            }
            ("is_sorted", []) | ("is_sorted_by" | "is_sorted_by_key", [_]) => {
                let mut values = self.values(&from)?.unwrap_or_default();
                if name.ends_with("key") {
                    for value in &mut values {
                        *value = self.call(&given[0], vec![value.clone()], &ANY)?;
                    }
                }
                for pair in values.windows(2) {
                    let is_right = match name {
                        "is_sorted_by" => {
                            self.call(&given[0], pair.to_vec(), &ANY)?.truth() == Some(true)
                        }
                        _ => {
                            let order = self.compare(&pair[0], &pair[1])?;
                            order.is_some_and(|it| it.is_le())
                        }
                    };
                    if !is_right {
                        return Ok(Some(Value::Bool(false)));
                    }
                }
                Value::Bool(true)
            }
            ("as_str", []) => {
                let values = self.values(&from.copy())?.unwrap_or_default();
                whole(&values)
            }
            // What a letter turns into can be several.
            ("to_string", []) => {
                let values = self.values(&from)?.unwrap_or_default();
                whole(&values)
            }
            ("contains", [_]) => return Err(Exit::Stop("it is not a list".into())),
            _ => return Ok(None),
        }))
    }
}

/// Which of the types that can stop is given at the end of some code, by how it is written.
fn ends_in(code: &syn::Expr) -> Option<String> {
    use syn::{Expr, Stmt};
    let in_block = |it: &syn::Block| match it.stmts.last() {
        Some(Stmt::Expr(last, None)) => ends_in(last),
        _ => None,
    };
    let path = match code {
        Expr::Block(it) => return in_block(&it.block),
        Expr::Paren(it) => return ends_in(&it.expr),
        Expr::If(it) => {
            let other = || ends_in(&it.else_branch.as_ref()?.1);
            return in_block(&it.then_branch).or_else(other);
        }
        Expr::Match(it) => return it.arms.iter().find_map(|it| ends_in(&it.body)),
        Expr::Call(it) => match &*it.func {
            Expr::Path(it) => &it.path,
            _ => return None,
        },
        Expr::Path(it) => &it.path,
        Expr::MethodCall(it) => {
            let name = it.method.to_string();
            return match name.as_str() {
                "ok_or" | "ok_or_else" | "map_err" => Some("Result".into()),
                "ok" | "then" | "then_some" => Some("Option".into()),
                name if name.starts_with("checked_") => Some("Option".into()),
                "map" | "and_then" | "filter" | "or_else" => ends_in(&it.receiver),
                _ => None,
            };
        }
        _ => return None,
    };
    let last = path.segments.last()?.ident.to_string();
    let ty = match last.as_str() {
        "Some" | "None" => "Option",
        "Ok" | "Err" => "Result",
        "Continue" | "Break" => "ControlFlow",
        _ => return None,
    };
    Some(ty.into())
}
