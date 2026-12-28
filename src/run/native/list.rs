//! Lists, sets, heaps and maps.

use std::{cmp::Ordering, rc::Rc};

use crate::run::{
    eval::{Exit, Machine, Result, settle},
    threads::{out_of, out_of_range},
    ty::{ANY, Ty, Whole},
    value::{Kind, List, Map, Place, Value, Values, item},
};

use super::{ENDLESS, Shared, bounds, made, order_of, range_of, text::reserved, whole};

/// A part of a list, that changes with it when `is_place`.
fn part<'a>(list: &Rc<List<'a>>, start: usize, end: usize, is_place: bool) -> Value<'a> {
    match is_place {
        true => Value::of_kind(Kind::View, (start..end).map(|index| item(list, index))),
        false => Value::list(list.all().drain(start..end)),
    }
}

impl<'a> Machine<'a> {
    pub fn put_in_set(&mut self, set: &Rc<List<'a>>, value: Value<'a>) -> Result<'a, bool> {
        if set.kind == Kind::Sorted {
            return Ok(
                match self.search(&set.all(), |machine, it| machine.compare(it, &value))? {
                    Ok(_) => false,
                    Err(index) => {
                        set.change(|all| all.insert(index, value));
                        true
                    }
                },
            );
        }
        let is_new = self.position(&set.all(), &value)?.is_none();
        if is_new {
            set.change(|all| all.push(value));
        }
        Ok(is_new)
    }

    /// Where something is in a list in order, or where it would be.
    fn search(
        &mut self,
        values: &[Value<'a>],
        mut order: impl FnMut(&mut Self, &Value<'a>) -> Result<'a, Option<Ordering>>,
    ) -> Result<'a, std::result::Result<usize, usize>> {
        // The same steps as Rust, so it finds the same one of those that are equal.
        let (mut base, mut size) = (0, values.len());
        if size == 0 {
            return Ok(Err(0));
        }
        while size > 1 {
            let middle = base + size / 2;
            if order(self, &values[middle])? != Some(Ordering::Greater) {
                base = middle;
            }
            size -= size / 2;
        }
        Ok(match order(self, &values[base])? {
            Some(Ordering::Equal) => Ok(base),
            Some(Ordering::Less) => Err(base + 1),
            _ => Err(base),
        })
    }

    fn set_method(
        &mut self,
        list: &Rc<List<'a>>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let there = list.all();
        Ok(Some(match (name, given) {
            ("insert", [value]) => Value::Bool(self.put_in_set(list, value.clone())?),
            ("extend", [more]) => {
                for value in self.values(more)?.unwrap_or_default() {
                    self.put_in_set(list, value)?;
                }
                Value::Unit
            }
            ("remove" | "take", [value]) => {
                let index = self.position(&there, value)?;
                let old = index.map(|index| list.change(|all| all.remove(index)));
                match name {
                    "take" => Value::option(old),
                    _ => Value::Bool(old.is_some()),
                }
            }
            ("get", [value]) => {
                let index = self.position(&there, value)?;
                Value::option(index.map(|index| there[index].clone()))
            }
            ("pop_first", []) if !there.is_empty() => Value::some(list.change(|all| all.remove(0))),
            ("pop_last", []) => Value::option(list.change(Vec::pop)),
            ("pop_first", []) => Value::Option(None),
            ("range", [range]) => {
                let mut inside = Vec::new();
                for value in there {
                    if self.contains(range, &value)? {
                        inside.push(value);
                    }
                }
                Value::items(inside)
            }
            (
                "intersection"
                | "difference"
                | "union"
                | "symmetric_difference"
                | "is_subset"
                | "is_superset"
                | "is_disjoint",
                [other],
            ) => {
                let others = self.values(other)?.unwrap_or_default();
                let (mut both, mut mine) = (Vec::new(), Vec::new());
                for value in there {
                    match self.position(&others, &value)? {
                        Some(_) => both.push(value),
                        None => mine.push(value),
                    }
                }
                let mut theirs = Vec::new();
                for value in others {
                    if self.position(&both, &value)?.is_none() {
                        theirs.push(value);
                    }
                }
                let all = match name {
                    "is_subset" => return Ok(Some(Value::Bool(mine.is_empty()))),
                    "is_superset" => return Ok(Some(Value::Bool(theirs.is_empty()))),
                    "is_disjoint" => return Ok(Some(Value::Bool(both.is_empty()))),
                    "intersection" => both,
                    "difference" => mine,
                    "union" => [list.all(), theirs].concat(),
                    _ => [mine, theirs].concat(),
                };
                match list.kind {
                    Kind::Sorted => {
                        Value::items(self.sorted(all, false, None)?.unwrap_or_default())
                    }
                    _ => Value::items(all),
                }
            }
            _ => return Ok(None),
        }))
    }

    pub fn contains(&mut self, range: &Value<'a>, value: &Value<'a>) -> Result<'a, bool> {
        let range = match range.open() {
            Value::Range(range) => range,
            // `(Bound, Bound)`.
            Value::Tuple(ends) if ends.len() == 2 => {
                let bound = |end: &Value<'a>| match end.read() {
                    Value::Variant(it) if it.ty.is("Bound") => Some((
                        it.name == "Excluded",
                        it.fields.first().map(|it| it.1.clone()),
                    )),
                    _ => None,
                };
                let (Some(start), Some(end)) = (bound(&ends[0]), bound(&ends[1])) else {
                    return Ok(false);
                };
                if let (true, Some(start)) = &start
                    && self.compare(start, value)? == Some(Ordering::Equal)
                {
                    return Ok(false);
                }
                let is_in = self.within(start.1.as_ref(), end.1.as_ref(), !end.0, value)?;
                return Ok(is_in == Some(true));
            }
            _ => return Ok(false),
        };
        let (start, end) = (range.start.as_ref(), range.end.as_ref());
        Ok(self.within(start, end, range.is_closed, value)? == Some(true))
    }

    /// `is_place` when who asks can change what it is given.
    pub fn list_method(
        &mut self,
        list: &Rc<List<'a>>,
        name: &str,
        given: &[Value<'a>],
        is_place: bool,
        generic: &Ty,
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let of_kind = match list.kind {
            Kind::Set | Kind::Sorted => self.set_method(list, name, given)?,
            Kind::Heap => self.heap_method(list, name, given)?,
            _ => None,
        };
        if of_kind.is_some() {
            return Ok(of_kind);
        }
        let size = list.len();
        let count = given.first().and_then(Value::count);
        let out = || {
            let index = count.unwrap_or_default();
            let text = match name {
                "remove" => format!("removal index (is {index}) should be < len (is {size})"),
                "insert" => format!("insertion index (is {index}) should be <= len (is {size})"),
                "swap_remove" => {
                    format!("swap_remove index (is {index}) should be < len (is {size})")
                }
                "split_off" => {
                    format!("`at` split index (is {index}) should be <= len (is {size})")
                }
                _ => return out_of(size, index),
            };
            Exit::Panic(Value::text(text))
        };
        let like = |value: &Value<'a>| match list.get(0) {
            Some(first) => settle(value.clone(), &first),
            None => value.clone(),
        };
        // The places of its values, or its values.
        let one = |index: usize| match is_place || name.ends_with("_mut") {
            true => item(list, index),
            false => list.get(index).unwrap_or(Value::Unknown),
        };
        let changes = is_place || name.ends_with("_mut");
        Ok(Some(match (name, given) {
            ("iter_mut", []) => Value::items((0..size).map(|index| item(list, index))),
            ("iter" | "into_iter", []) => Value::items(list.all()),
            ("to_vec" | "into_vec" | "into_boxed_slice", []) => {
                let values = list.all();
                Value::list(values.iter().map(|it| self.cloned(it)))
            }
            ("make_contiguous" | "as_slice" | "as_mut_slice" | "as_mut" | "as_ref", []) => {
                Value::List(list.clone())
            }
            ("len", []) => Value::size(size),
            ("capacity", []) => Value::size(size),
            ("reserve" | "shrink_to" | "shrink_to_fit" | "reserve_exact", _) => Value::Unit,
            ("try_reserve" | "try_reserve_exact", [more]) => reserved(size, more),
            ("extend_from_within", [range]) => {
                let (start, end) = self.bounds_of(range, size)?;
                for value in &list.all()[start..end] {
                    let value = self.cloned(value);
                    list.change(|all| all.push(value));
                }
                Value::Unit
            }
            ("is_empty", []) => Value::Bool(size == 0),
            ("push" | "push_back", [value]) => {
                let value = like(value);
                list.change(|all| all.push(value));
                Value::Unit
            }
            ("push_front", [value]) => {
                let value = like(value);
                list.change(|all| all.insert(0, value));
                Value::Unit
            }
            ("extend" | "extend_from_slice", [more]) => {
                let more = self.values(more)?.unwrap_or_default();
                for value in more {
                    let value = like(&self.cloned(&value));
                    list.change(|all| all.push(value));
                }
                Value::Unit
            }
            ("append", [other]) => {
                if let Value::List(other) = other.read() {
                    let more = other.change(std::mem::take);
                    list.change(|all| all.extend(more));
                }
                Value::Unit
            }
            ("clear", []) => {
                list.change(Vec::clear);
                Value::Unit
            }
            ("pop" | "pop_back", []) => Value::option(list.change(Vec::pop)),
            ("pop_front", []) => {
                Value::option((size > 0).then(|| list.change(|all| all.remove(0))))
            }
            ("insert", [_, value]) => {
                let index = count.filter(|it| *it <= size).ok_or_else(out)?;
                let value = like(value);
                list.change(|all| all.insert(index, value));
                Value::Unit
            }
            // A `VecDeque` doesn't stop.
            ("remove", [_]) if list.kind == Kind::Ring => Value::option(
                count
                    .filter(|it| *it < size)
                    .map(|index| list.change(|all| all.remove(index))),
            ),
            ("swap_remove_back" | "swap_remove_front", [_]) => {
                let index = count.filter(|it| *it < size);
                Value::option(index.map(|index| {
                    list.change(|all| {
                        let end = if name.ends_with("back") { size - 1 } else { 0 };
                        all.swap(index, end);
                        all.remove(end)
                    })
                }))
            }
            ("range" | "range_mut", [range]) => {
                let (start, end) = self.bounds_of(range, size)?;
                Value::items((start..end).map(one))
            }
            ("drain", []) => Value::items(list.change(std::mem::take)),
            ("remove", [_]) => {
                let index = count.filter(|it| *it < size).ok_or_else(out)?;
                list.change(|all| all.remove(index))
            }
            ("swap_remove", [_]) => {
                let index = count.filter(|it| *it < size).ok_or_else(out)?;
                list.change(|all| all.swap_remove(index))
            }
            ("truncate", [_]) => {
                list.change(|all| all.truncate(count.unwrap_or(0)));
                Value::Unit
            }
            ("resize", [_, value]) => {
                let value = like(value);
                let count = count.unwrap_or(0).min(ENDLESS);
                list.change(|all| all.resize_with(count, || value.copy()));
                Value::Unit
            }
            ("resize_with", [_, by]) => {
                while list.len() < count.unwrap_or(0) {
                    let value = self.call(by, Vec::new(), &ANY)?;
                    list.change(|all| all.push(value));
                }
                list.change(|all| all.truncate(count.unwrap_or(0)));
                Value::Unit
            }
            ("fill", [value]) => {
                let value = like(value);
                list.put_all((0..size).map(|_| value.copy()).collect());
                Value::Unit
            }
            ("fill_with", [by]) => {
                for index in 0..size {
                    let value = self.call(by, Vec::new(), &ANY)?;
                    list.put(index, value);
                }
                Value::Unit
            }
            ("copy_from_slice" | "clone_from_slice", [other]) => {
                let other = self.values(other)?.unwrap_or_default();
                list.put_all(other.iter().map(Value::copy).collect());
                Value::Unit
            }
            ("retain" | "retain_mut", [by]) => {
                let mut kept = Vec::new();
                for index in 0..size {
                    let value = match name {
                        "retain" => list.get(index).unwrap_or(Value::Unknown),
                        _ => item(list, index),
                    };
                    if self.call(by, vec![value], &ANY)?.truth() == Some(true) {
                        kept.push(list.get(index).unwrap_or(Value::Unknown));
                    }
                }
                list.put_all(kept);
                Value::Unit
            }
            ("dedup" | "dedup_by_key" | "dedup_by", _) => {
                // The function can change them while it looks.
                let all = List::new(Kind::Vec, list.all());
                let mut kept: Vec<usize> = Vec::new();
                for index in 0..size {
                    let Some(last) = kept.last().map(|last| item(&all, *last)) else {
                        kept.push(index);
                        continue;
                    };
                    let value = item(&all, index);
                    let same = match given.first() {
                        None => self.equals(&last.read(), &value.read())?,
                        Some(by) if name == "dedup_by" => {
                            self.call(by, vec![value, last], &ANY)?.truth()
                        }
                        Some(by) => {
                            let key = self.call(by, vec![value], &ANY)?;
                            let last = self.call(by, vec![last], &ANY)?;
                            self.equals(&last, &key)?
                        }
                    };
                    if same != Some(true) {
                        kept.push(index);
                    }
                }
                list.put_all(kept.iter().filter_map(|index| all.get(*index)).collect());
                Value::Unit
            }
            ("drain" | "splice", [range, more @ ..]) => {
                let (start, end) = self.bounds_of(range, size)?;
                let taken = list.change(|all| all.drain(start..end).collect::<Vec<_>>());
                if let Some(more) = more.first() {
                    let more = self.values(more)?.unwrap_or_default();
                    list.change(|all| all.splice(start..start, more).for_each(drop));
                }
                Value::items(taken)
            }
            ("split_off", [_]) => {
                let index = count.filter(|it| *it <= size).ok_or_else(out)?;
                Value::of_kind(list.kind, list.change(|all| all.split_off(index)))
            }
            ("swap", [_, other]) => {
                let other = other.count().filter(|it| *it < size).ok_or_else(out)?;
                let index = count.filter(|it| *it < size).ok_or_else(out)?;
                let mut all = list.all();
                all.swap(index, other);
                list.put_all(all);
                Value::Unit
            }
            ("swap_with_slice", [other]) => {
                if let Value::List(other) = other.read() {
                    let all = list.all();
                    list.put_all(other.all());
                    other.put_all(all);
                }
                Value::Unit
            }
            ("reverse", []) => {
                list.put_all(list.all().into_iter().rev().collect());
                Value::Unit
            }
            ("rotate_left" | "rotate_right", [_]) => {
                let count = count.filter(|it| *it <= size).ok_or_else(out)?;
                let mut all = list.all();
                match name {
                    "rotate_left" => all.rotate_left(count),
                    _ => all.rotate_right(count),
                }
                list.put_all(all);
                Value::Unit
            }
            (
                "sort"
                | "sort_unstable"
                | "sort_by"
                | "sort_unstable_by"
                | "sort_by_key"
                | "sort_unstable_by_key"
                | "sort_by_cached_key",
                _,
            ) => {
                match self.sorted(list.all(), name.ends_with("key"), given.first())? {
                    Some(sorted) => list.put_all(sorted),
                    None => self.note("the order of a list is not known"),
                }
                Value::Unit
            }
            ("first" | "first_mut" | "front" | "front_mut", []) => {
                Value::option((size > 0).then(|| match name.ends_with("_mut") {
                    true => item(list, 0),
                    false => list.get(0).unwrap_or(Value::Unknown),
                }))
            }
            ("last" | "last_mut" | "back" | "back_mut", []) => Value::option(
                size.checked_sub(1)
                    .map(|index| match name.ends_with("_mut") {
                        true => item(list, index),
                        false => list.get(index).unwrap_or(Value::Unknown),
                    }),
            ),
            ("get" | "get_mut", [index]) => match index.open() {
                Value::Range(range) => {
                    let bounds = bounds(&range, size);
                    let is_place = name == "get_mut";
                    Value::option(bounds.map(|(start, end)| part(list, start, end, is_place)))
                }
                _ => match count {
                    Some(index) if index < size => Value::some(match name {
                        "get_mut" => item(list, index),
                        _ => list.get(index).unwrap_or(Value::Unknown),
                    }),
                    Some(_) => Value::Option(None),
                    None => return Ok(None),
                },
            },
            ("windows", [_]) => {
                let (all, count) = (list.all(), count.unwrap_or(1).max(1));
                Value::items(all.windows(count).map(|it| Value::list(it.to_vec())))
            }
            ("chunks" | "chunks_mut" | "rchunks" | "rchunks_mut", [_]) => {
                let count = count.unwrap_or(1).max(1);
                let ends = (0..size.div_ceil(count)).map(|it| it * count);
                Value::items(ends.map(|it| match name.starts_with('r') {
                    true => part(list, (size - it).saturating_sub(count), size - it, changes),
                    false => part(list, it, (it + count).min(size), changes),
                }))
            }
            ("chunk_by" | "chunk_by_mut", [by]) => {
                let (all, mut start, mut parts) = (list.all(), 0, Vec::new());
                for (index, pair) in all.windows(2).enumerate() {
                    if self.call(by, pair.to_vec(), &ANY)?.truth() != Some(true) {
                        parts.push(part(list, start, index + 1, changes));
                        start = index + 1;
                    }
                }
                if size > 0 {
                    parts.push(part(list, start, size, changes));
                }
                Value::items(parts)
            }
            ("split_at" | "split_at_mut", [_]) => {
                let index = count.filter(|it| *it <= size).ok_or_else(out)?;
                let one = part(list, 0, index, changes);
                Value::tuple([one, part(list, index, size, changes)])
            }
            ("split_first" | "split_first_mut", []) => Value::option(
                (size > 0)
                    .then(|| Value::tuple([one(0), part(list, 1, size, name.ends_with("_mut"))])),
            ),
            ("split_last" | "split_last_mut", []) => Value::option((size > 0).then(|| {
                Value::tuple([
                    one(size - 1),
                    part(list, 0, size - 1, name.ends_with("_mut")),
                ])
            })),
            ("first_chunk" | "last_chunk", []) => {
                let count = generic.foreign().and_then(|it| it.parse::<usize>().ok());
                let count = count.or(want.arg(0).arg(1).foreign().and_then(|it| it.parse().ok()));
                let Some(count) = count else { return Ok(None) };
                let start = if name == "first_chunk" {
                    0
                } else {
                    size.saturating_sub(count)
                };
                Value::option(
                    (count <= size).then(|| {
                        Value::of_kind(Kind::Array, list.all().drain(start..start + count))
                    }),
                )
            }
            (
                "split"
                | "split_mut"
                | "rsplit"
                | "rsplit_mut"
                | "splitn"
                | "splitn_mut"
                | "rsplitn"
                | "rsplitn_mut"
                | "split_inclusive"
                | "split_inclusive_mut",
                [.., by],
            ) => {
                let mut ends = Vec::new();
                for (index, value) in list.all().into_iter().enumerate() {
                    if self.call(by, vec![value], &ANY)?.truth() == Some(true) {
                        ends.push(index);
                    }
                }
                let (is_whole, is_back) = (name.contains("inclusive"), name.starts_with('r'));
                if name.contains("splitn") {
                    let Some(most) = count.unwrap_or(0).checked_sub(1) else {
                        return Ok(Some(Value::items([])));
                    };
                    let less = ends.len().saturating_sub(most);
                    match is_back {
                        true => drop(ends.drain(..less)),
                        false => ends.truncate(most),
                    }
                }
                let (mut start, mut parts) = (0, Vec::new());
                for end in ends {
                    parts.push((start, end + usize::from(is_whole)));
                    start = end + 1;
                }
                if !is_whole || start < size {
                    parts.push((start, size));
                }
                if is_back {
                    parts.reverse();
                }
                let parts = parts.into_iter();
                Value::items(parts.map(|(start, end)| part(list, start, end, changes)))
            }
            ("starts_with" | "ends_with", [other]) => {
                let (all, other) = (list.all(), self.values(other)?.unwrap_or_default());
                let start = if name == "starts_with" {
                    Some(0)
                } else {
                    size.checked_sub(other.len())
                };
                let there = start.and_then(|start| all.get(start..start + other.len()));
                match there {
                    Some(there) => {
                        let there = Value::list(there.to_vec());
                        Value::known(self.equals(&there, &Value::list(other))?)
                    }
                    None => Value::Bool(false),
                }
            }
            ("contains", [value]) => Value::Bool(self.position(&list.all(), value)?.is_some()),
            ("binary_search" | "binary_search_by" | "binary_search_by_key", [by, ..]) => {
                let found = self.search(&list.all(), |machine, it| match given {
                    [key, function] => {
                        let it = machine.call(function, vec![it.clone()], &ANY)?;
                        machine.compare(&it, key)
                    }
                    _ if name == "binary_search" => machine.compare(it, by),
                    _ => {
                        let order = machine.call(by, vec![it.clone()], &ANY)?;
                        Ok(order_of(&order.read()))
                    }
                })?;
                match found {
                    Ok(index) => Value::good(Value::size(index)),
                    Err(index) => Value::error(Value::size(index)),
                }
            }
            ("partition_point", [by]) => {
                let found = self.search(&list.all(), |machine, it| {
                    let is_before = machine.call(by, vec![it.clone()], &ANY)?.truth();
                    Ok(Some(match is_before {
                        Some(true) => Ordering::Less,
                        _ => Ordering::Greater,
                    }))
                })?;
                Value::size(found.unwrap_or_else(|index| index))
            }
            ("repeat", [_]) => {
                let all = list.all();
                Value::list((0..count.unwrap_or(0)).flat_map(|_| all.iter().map(Value::copy)))
            }
            ("concat", []) => self.joined(list.all(), None)?,
            ("join", [between]) => self.joined(list.all(), Some(between))?,
            ("map", [by]) if list.kind == Kind::Array => {
                let mut mapped = Vec::new();
                for value in list.all() {
                    mapped.push(self.call(by, vec![value], want.arg(0))?);
                }
                Value::of_kind(Kind::Array, mapped)
            }
            // The parts that are a text, each with what is not one after it.
            ("utf8_chunks", []) => {
                let Some(all) = super::bytes(&list.all()) else {
                    return Ok(None);
                };
                let chunks = all.utf8_chunks().map(|it| {
                    let rest = it.invalid().iter();
                    let rest = rest.map(|it| Value::Integer((*it).into(), Whole::U8));
                    Value::structure(
                        Ty::of_std("str", "Utf8Chunk"),
                        vec![
                            ("valid".to_owned(), Value::str(it.valid())),
                            ("invalid".to_owned(), Value::list(rest)),
                        ],
                    )
                });
                Value::items(chunks)
            }
            ("each_ref", []) => Value::List(list.clone()),
            ("each_mut", []) => part(list, 0, size, true),
            ("make_ascii_uppercase" | "make_ascii_lowercase", []) => {
                let name = name.replace("make", "to");
                let changed = self.list_method(list, &name, &[], false, &ANY, &ANY)?;
                if let Some(Value::List(changed)) = changed {
                    list.put_all(changed.all());
                }
                Value::Unit
            }
            ("to_ascii_uppercase" | "to_ascii_lowercase", []) => {
                let Some(mut all) = super::bytes(&list.all()) else {
                    return Ok(None);
                };
                match name {
                    "to_ascii_uppercase" => all.make_ascii_uppercase(),
                    _ => all.make_ascii_lowercase(),
                }
                Value::list(
                    all.into_iter()
                        .map(|it| Value::Integer(it.into(), Whole::U8)),
                )
            }
            // What is not of a list is of going through it.
            _ => {
                let from = Value::items(match changes {
                    true => (0..size).map(|index| item(list, index)).collect(),
                    false => list.all(),
                });
                return self.iter_method(from, name, given, generic, want);
            }
        }))
    }

    fn bounds_of(&mut self, range: &Value<'a>, size: usize) -> Result<'a, (usize, usize)> {
        if let Some(range) = range_of(range) {
            return bounds(&range, size).ok_or_else(|| out_of_range(&range, size));
        }
        // Any other type that says from where to where, such as `(Bound, Bound)`.
        let mut there = Vec::new();
        for index in 0..size {
            if self.contains(range, &Value::size(index))? {
                there.push(index);
            }
        }
        Ok(match there[..] {
            [start, ..] => (start, start + there.len()),
            [] => (0, 0),
        })
    }

    fn joined(&mut self, values: Values<'a>, between: Option<&Value<'a>>) -> Result<'a> {
        if values.iter().all(|it| matches!(it.open(), Value::Text(_))) {
            let texts: Vec<_> = values.iter().map(super::text_of).collect();
            let between = between.map(super::text_of).unwrap_or_default();
            return Ok(Value::text(texts.join(&between)));
        }
        let mut all = Vec::new();
        for (index, value) in values.iter().enumerate() {
            if let Some(between) = between.filter(|_| index > 0) {
                match between.open() {
                    Value::List(it) => all.extend(it.all()),
                    it => all.push(it),
                }
            }
            match self.values(value)? {
                Some(inside) => all.extend(inside.iter().map(Value::copy)),
                None => return Ok(whole(&values)),
            }
        }
        Ok(Value::list(all))
    }

    pub fn map_method(
        &mut self,
        map: &Shared<Map<'a>>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let place = |key: &Value<'a>| Value::Place(Rc::new(Place::Entry(map.clone(), key.clone())));
        let entries = || map.borrow().entries.clone();
        let pair = |(key, value): (Value<'a>, Value<'a>)| Value::tuple([key, value]);
        let at = |index: Option<usize>| index.map(|index| map.borrow().entries[index].clone());
        let end = |is_first: bool| match is_first {
            true => (!map.borrow().entries.is_empty()).then_some(0),
            false => map.borrow().entries.len().checked_sub(1),
        };
        Ok(Some(match (name, given) {
            ("hasher", []) => match &map.borrow().hasher {
                Some(it) => it.clone(),
                None => Value::structure(Ty::new("RandomState", Vec::new()), Vec::new()),
            },
            ("get", [key]) => Value::option(at(self.find_key(map, key)?).map(|it| it.1)),
            ("get_key_value", [key]) => Value::option(at(self.find_key(map, key)?).map(pair)),
            ("get_mut", [key]) => {
                Value::option(at(self.find_key(map, key)?).map(|it| place(&it.0)))
            }
            ("contains_key", [key]) => Value::Bool(self.find_key(map, key)?.is_some()),
            ("insert", [key, value]) => {
                let like = map.borrow().entries.first().cloned();
                let (key, value) = match like {
                    Some(like) => (settle(key.clone(), &like.0), settle(value.clone(), &like.1)),
                    None => (key.clone(), value.clone()),
                };
                Value::option(self.put_key(map, key, value)?)
            }
            ("remove" | "remove_entry" | "pop_first" | "pop_last", _) => {
                let index = match given.first() {
                    Some(key) => self.find_key(map, key)?,
                    None => end(name == "pop_first"),
                };
                let old = index.map(|index| map.borrow_mut().entries.remove(index));
                match name {
                    "remove" => Value::option(old.map(|it| it.1)),
                    _ => Value::option(old.map(pair)),
                }
            }
            ("first_key_value" | "last_key_value", []) => {
                Value::option(at(end(name.starts_with("first"))).map(pair))
            }
            ("split_off", [key]) => {
                let mut index = 0;
                for (one, _) in entries() {
                    if self.compare(&one, key)? != Some(Ordering::Less) {
                        break;
                    }
                    index += 1;
                }
                let more = map.borrow_mut().entries.split_off(index);
                let is_sorted = map.borrow().is_sorted;
                let other = super::map(is_sorted);
                if let Value::Map(other) = &other {
                    other.borrow_mut().entries = more;
                }
                other
            }
            ("first_entry" | "last_entry", []) => {
                let key = at(end(name.starts_with("first")));
                match key {
                    Some((key, _)) => {
                        let entry = self.map_method(map, "entry", &[key])?;
                        Value::option(entry.map(|it| match it {
                            Value::Variant(it) => it.fields[0].1.clone(),
                            it => it,
                        }))
                    }
                    None => Value::Option(None),
                }
            }
            ("entry", [key]) => {
                let is_there = self.find_key(map, key)?.is_some();
                let kind = if is_there { "Occupied" } else { "Vacant" };
                let entry = Value::structure(
                    Ty::new("Entry", Vec::new()),
                    vec![
                        ("map".into(), Value::Map(map.clone())),
                        ("key".into(), key.clone()),
                    ],
                );
                made("Entry", kind, vec![("0".into(), entry)])
            }
            ("clear", []) => {
                map.borrow_mut().entries.clear();
                Value::Unit
            }
            ("retain", [by]) => {
                for (key, _) in entries() {
                    let both = vec![key.clone(), place(&key)];
                    if self.call(by, both, &ANY)?.truth() != Some(true)
                        && let Some(index) = self.find_key(map, &key)?
                    {
                        map.borrow_mut().entries.remove(index);
                    }
                }
                Value::Unit
            }
            ("extend" | "append", [more]) => {
                for value in self.values(more)?.unwrap_or_default() {
                    if let Value::Tuple(value) = value.read()
                        && let [key, value] = &value[..]
                    {
                        self.put_key(map, key.clone(), value.clone())?;
                    }
                }
                if let ("append", Value::Map(more)) = (name, more.read()) {
                    more.borrow_mut().entries.clear();
                }
                Value::Unit
            }
            ("len", []) => Value::size(entries().len()),
            ("is_empty", []) => Value::Bool(entries().is_empty()),
            ("keys" | "into_keys", []) => Value::items(entries().into_iter().map(|it| it.0)),
            ("values" | "into_values", []) => Value::items(entries().into_iter().map(|it| it.1)),
            ("values_mut", []) => Value::items(entries().iter().map(|it| place(&it.0))),
            ("iter_mut", []) => {
                let entries = entries().into_iter();
                Value::items(entries.map(|(key, _)| {
                    let value = place(&key);
                    Value::tuple([key, value])
                }))
            }
            ("iter" | "into_iter", []) => Value::items(entries().into_iter().map(pair)),
            ("drain", []) => {
                let entries = std::mem::take(&mut map.borrow_mut().entries);
                Value::items(entries.into_iter().map(pair))
            }
            ("range" | "range_mut", [range]) => {
                let mut inside = Vec::new();
                for (key, value) in entries() {
                    if self.contains(range, &key)? {
                        let value = if name == "range" { value } else { place(&key) };
                        inside.push(Value::tuple([key, value]));
                    }
                }
                Value::items(inside)
            }
            _ => return Ok(None),
        }))
    }

    /// `map.entry(key)`, which already has something or not.
    pub fn entry_method(
        &mut self,
        entry: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let inside = match entry {
            Value::Variant(it) => it.fields.first().map(|it| it.1.read()),
            _ => Some(entry.clone()),
        };
        let Some(Value::Struct(it)) = inside else {
            return Ok(None);
        };
        let (Some(Value::Map(map)), Some(key)) = (it.get("map"), it.get("key")) else {
            return Ok(None);
        };
        let index = self.find_key(&map, &key)?;
        // The one that was there stays, even if this one is not written the same.
        let key = match index {
            Some(index) => map.borrow().entries[index].0.clone(),
            None => key,
        };
        let place = Value::Place(Rc::new(Place::Entry(map.clone(), key.clone())));
        let new = match (name, given) {
            ("key" | "into_key", []) => return Ok(Some(key)),
            ("or_insert" | "or_insert_with" | "or_default" | "or_insert_with_key", _)
                if index.is_some() =>
            {
                return Ok(Some(place));
            }
            ("or_insert" | "insert" | "insert_entry", [value]) => value.read(),
            ("or_insert_with", [by]) => self.call(by, Vec::new(), &ANY)?,
            ("or_insert_with_key", [by]) => self.call(by, vec![key.clone()], &ANY)?,
            // The ones that were already there say what it is.
            ("or_default", []) => match map.borrow().entries.first() {
                Some((_, other)) => settle(Value::Default, other),
                None => Value::Default,
            },
            ("and_modify", [by]) => {
                if index.is_some() {
                    self.call(by, vec![place], &ANY)?;
                }
                return Ok(Some(entry.clone()));
            }
            ("get" | "get_mut" | "into_mut", []) => return Ok(Some(place)),
            ("remove" | "remove_entry", []) => {
                return self.map_method(&map, name, &[key]).map(|it| match it {
                    Some(Value::Option(Some(it))) => Some((*it).clone()),
                    it => it,
                });
            }
            _ => return Ok(None),
        };
        let old = self.put_key(&map, key, new)?;
        Ok(Some(match (name, old) {
            ("insert", Some(old)) => old,
            ("insert_entry", _) => Value::Struct(it.clone()),
            _ => place,
        }))
    }
}
