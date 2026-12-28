//! Whether values are the same, and which one goes before, as Rust derives it or as the code
//! writes it.

use std::{cmp::Ordering, path::Path, rc::Rc};

use super::{
    eval::{Machine, Result, each_length},
    native::{measure, order_of, path_text},
    ty::ANY,
    value::{Kind, Map, Shared, Value, Values, Variant},
};
use crate::Length;

impl<'a> Machine<'a> {
    /// Nothing when it can't be known, or when there is no order.
    pub fn compare(&mut self, one: &Value<'a>, other: &Value<'a>) -> Result<'a, Option<Ordering>> {
        if let Some(order) = paths_order(one, other) {
            return Ok(Some(order));
        }
        let (one, other) = (one.open(), other.open());
        if one.ty().is_some() {
            for name in ["cmp", "partial_cmp"] {
                if let Some(function) = self.own_function(&one, name) {
                    let given = vec![one.clone(), other.clone()];
                    let order = self.function(&function, given, &ANY)?;
                    return Ok(order_of(&order.read()));
                }
            }
        }
        Ok(match (&one, &other) {
            (Value::Integer(a, one), Value::Integer(b, other)) => {
                Some(one.with(*other).order(*a, *b))
            }
            (Value::Pointer(a, _), Value::Pointer(b, _)) => Some(a.cmp(b)),
            (Value::Unit, Value::Unit) => Some(Ordering::Equal),
            (Value::Text(a), Value::Text(b)) => Some((**a).cmp(&**b)),
            (Value::Char(a), Value::Char(b)) => Some(a.cmp(b)),
            (Value::Bool(a), Value::Bool(b)) => Some(a.cmp(b)),
            (Value::Duration(a), Value::Duration(b)) => Some(a.cmp(b)),
            (Value::Length(a), Value::Length(b)) if a.unit() == b.unit() => {
                match (measure(&one), measure(&other)) {
                    (Some(a), Some(b)) => a.partial_cmp(&b),
                    _ => None,
                }
            }
            // Zero is the same in all the units.
            (Value::Length(a), Value::Default) => {
                let zero = Value::Length(each_length(*a, |_| 0.));
                return self.compare(&one, &zero);
            }
            (Value::Length(_), Value::Length(Length::Px(it))) if *it == 0. => {
                measure(&one).and_then(|it| it.partial_cmp(&0.))
            }
            (Value::Tuple(a), Value::Tuple(b)) => return self.compare_all(a, b),
            (Value::List(a), Value::List(b)) => {
                let (a, b) = (a.all(), b.all());
                return self.compare_all(&a, &b);
            }
            (Value::Struct(a), Value::Struct(b)) => {
                let (a, b) = (a.values(), b.values());
                return self.compare_all(&a, &b);
            }
            (Value::Variant(a), Value::Variant(b)) if a.ty.is("Reverse") => {
                return self.compare(&b.fields[0].1, &a.fields[0].1);
            }
            (Value::Variant(a), Value::Variant(b)) if a.index != b.index => {
                match (self.number_of(a), self.number_of(b)) {
                    (Some(a), Some(b)) => Some(a.cmp(&b)),
                    _ => Some(a.index.cmp(&b.index)),
                }
            }
            (Value::Variant(a), Value::Variant(b)) => match a.index.cmp(&b.index) {
                Ordering::Equal => {
                    let (a, b) = (values_of(a), values_of(b));
                    return self.compare_all(&a, &b);
                }
                order => Some(order),
            },
            (Value::Option(a), Value::Option(b)) => match (a, b) {
                (Some(a), Some(b)) => return self.compare(a, b),
                _ => Some(a.is_some().cmp(&b.is_some())),
            },
            (Value::Good(a), Value::Good(b)) | (Value::Error(a), Value::Error(b)) => {
                return self.compare(a, b);
            }
            (Value::Good(_), Value::Error(_)) => Some(Ordering::Less),
            (Value::Error(_), Value::Good(_)) => Some(Ordering::Greater),
            _ => match (one.number(), other.number()) {
                (Some(a), Some(b)) => a.partial_cmp(&b),
                _ => None,
            },
        })
    }

    fn compare_all(
        &mut self,
        one: &[Value<'a>],
        other: &[Value<'a>],
    ) -> Result<'a, Option<Ordering>> {
        for (one, other) in one.iter().zip(other) {
            match self.compare(one, other)? {
                Some(Ordering::Equal) => {}
                order => return Ok(order),
            }
        }
        Ok(Some(one.len().cmp(&other.len())))
    }

    /// Nothing when it can't be known.
    pub fn equals(&mut self, one: &Value<'a>, other: &Value<'a>) -> Result<'a, Option<bool>> {
        if let Some(order) = paths_order(one, other) {
            return Ok(Some(order == Ordering::Equal));
        }
        let (one, other) = (one.open(), other.open());
        for (one, other) in [(&one, &other), (&other, &one)] {
            if one.ty().is_some()
                && let Some(function) = self.own_function(one, "eq")
            {
                let given = [one.clone(), other.clone()];
                let function = self.choose(function, &given)?;
                return Ok(self.function(&function, given.into(), &ANY)?.truth());
            }
        }
        Ok(match (&one, &other) {
            (Value::Unknown, _) | (_, Value::Unknown) => None,
            (Value::Pointer(a, _), Value::Pointer(b, _)) => Some(a == b),
            (Value::Unit, Value::Unit) => Some(true),
            (Value::Integer(a, _), Value::Integer(b, _)) => Some(a == b),
            (Value::Text(a), Value::Text(b)) => Some(**a == **b),
            (Value::Text(a), Value::Default) | (Value::Default, Value::Text(a)) => {
                Some(a.is_empty())
            }
            (Value::Char(a), Value::Char(b)) => Some(a == b),
            (Value::Length(a), Value::Length(b)) => Some(a == b),
            (Value::Color(a), Value::Color(b)) => Some(a == b),
            (Value::Duration(a), Value::Duration(b)) => Some(a == b),
            (Value::Good(a), Value::Good(b)) | (Value::Error(a), Value::Error(b)) => {
                return self.equals(a, b);
            }
            (Value::Good(_), Value::Error(_)) | (Value::Error(_), Value::Good(_)) => Some(false),
            (Value::Option(a), Value::Option(b)) => match (a, b) {
                (Some(a), Some(b)) => return self.equals(a, b),
                (a, b) => Some(a.is_none() && b.is_none()),
            },
            (Value::Option(it), Value::Default) | (Value::Default, Value::Option(it)) => {
                Some(it.is_none())
            }
            (Value::List(a), Value::List(b)) if a.kind == Kind::Set => {
                let mut same = a.len() == b.len();
                for value in a.all() {
                    same = same && self.position(&b.all(), &value)?.is_some();
                }
                Some(same)
            }
            (Value::List(a), Value::List(b)) => {
                let (a, b) = (a.all(), b.all());
                return self.all_equal(&a, &b);
            }
            (Value::Map(a), Value::Map(b)) => {
                let entries = a.borrow().entries.clone();
                let mut same = entries.len() == b.borrow().entries.len();
                for (key, value) in entries {
                    let found = self.find_key(b, &key)?;
                    let found = found.map(|index| b.borrow().entries[index].1.clone());
                    same = same
                        && match found {
                            Some(found) => self.equals(&found, &value)? == Some(true),
                            None => false,
                        };
                }
                Some(same)
            }
            (Value::Range(a), Value::Range(b)) => {
                let ends = |it: &super::value::Range<'a>| {
                    [&it.start, &it.end].map(|it| Value::option(it.clone()))
                };
                return self.all_equal(&ends(a), &ends(b));
            }
            (Value::Tuple(a), Value::Tuple(b)) => return self.all_equal(a, b),
            (Value::Variant(a), Value::Variant(b)) => {
                if a.name != b.name {
                    return Ok(Some(false));
                }
                let (a, b) = (values_of(a), values_of(b));
                return self.all_equal(&a, &b);
            }
            (Value::Struct(a), Value::Struct(b)) if a.ty.name == b.ty.name => {
                let (a, b) = (a.values(), b.values());
                return self.all_equal(&a, &b);
            }
            (Value::Cell(a), Value::Cell(b)) if a.ty == b.ty => {
                let (a, b) = (self.made(a)?, self.made(b)?);
                return self.equals(&a, &b);
            }
            (Value::Function(a), Value::Function(b)) => Some(std::ptr::eq(a.body, b.body)),
            _ => match (one.number(), other.number()) {
                (Some(a), Some(b)) => Some(a == b),
                _ => match (one.truth(), other.truth()) {
                    (Some(a), Some(b)) => Some(a == b),
                    _ => None,
                },
            },
        })
    }

    fn all_equal(&mut self, one: &[Value<'a>], other: &[Value<'a>]) -> Result<'a, Option<bool>> {
        if one.len() != other.len() {
            return Ok(Some(false));
        }
        let mut same = Some(true);
        for (one, other) in one.iter().zip(other) {
            match self.equals(one, other)? {
                Some(true) => {}
                Some(false) => return Ok(Some(false)),
                None => same = None,
            }
        }
        Ok(same)
    }

    pub fn position(
        &mut self,
        values: &[Value<'a>],
        value: &Value<'a>,
    ) -> Result<'a, Option<usize>> {
        for (index, it) in values.iter().enumerate() {
            if self.equals(it, value)? == Some(true) {
                return Ok(Some(index));
            }
        }
        Ok(None)
    }

    pub fn find_key(
        &mut self,
        map: &Shared<Map<'a>>,
        key: &Value<'a>,
    ) -> Result<'a, Option<usize>> {
        if map.borrow().is_sorted {
            return Ok(self.place_of_key(map, key)?.ok());
        }
        let count = map.borrow().entries.len();
        for index in 0..count {
            let other = map.borrow().entries[index].0.clone();
            if self.equals(&other, key)? == Some(true) {
                return Ok(Some(index));
            }
        }
        Ok(None)
    }

    /// Where a key is in a map with its keys in order, or where it would be.
    fn place_of_key(
        &mut self,
        map: &Shared<Map<'a>>,
        key: &Value<'a>,
    ) -> Result<'a, std::result::Result<usize, usize>> {
        let (mut start, mut end) = (0, map.borrow().entries.len());
        while start < end {
            let middle = (start + end) / 2;
            let other = map.borrow().entries[middle].0.clone();
            match self.compare(&other, key)? {
                Some(Ordering::Less) => start = middle + 1,
                Some(Ordering::Equal) => return Ok(Ok(middle)),
                _ => end = middle,
            }
        }
        Ok(Err(start))
    }

    /// Gives back what there was.
    pub fn put_key(
        &mut self,
        map: &Shared<Map<'a>>,
        key: Value<'a>,
        value: Value<'a>,
    ) -> Result<'a, Option<Value<'a>>> {
        if let Some(index) = self.find_key(map, &key)? {
            let mut map = map.borrow_mut();
            return Ok(Some(std::mem::replace(&mut map.entries[index].1, value)));
        }
        let mut index = map.borrow().entries.len();
        if map.borrow().is_sorted {
            index = self.place_of_key(map, &key)?.unwrap_or_else(|index| index);
        }
        map.borrow_mut().entries.insert(index, (key, value));
        Ok(None)
    }

    /// Nothing when two of them can't be compared.
    pub fn sorted(
        &mut self,
        values: Values<'a>,
        is_key: bool,
        by: Option<&Value<'a>>,
    ) -> Result<'a, Option<Values<'a>>> {
        let mut all = Vec::new();
        for value in values {
            let key = match by {
                Some(by) if is_key => self.call(by, vec![value.clone()], &ANY)?,
                _ => value.clone(),
            };
            all.push((key, value));
        }
        let by = by.filter(|_| !is_key);
        let sorted = self.merge(all, by)?;
        Ok(sorted.map(|it| it.into_iter().map(|it| it.1).collect()))
    }

    fn merge(
        &mut self,
        mut one: Vec<(Value<'a>, Value<'a>)>,
        by: Option<&Value<'a>>,
    ) -> Result<'a, Option<Vec<(Value<'a>, Value<'a>)>>> {
        if one.len() < 2 {
            return Ok(Some(one));
        }
        let other = one.split_off(one.len() / 2);
        let (Some(one), Some(other)) = (self.merge(one, by)?, self.merge(other, by)?) else {
            return Ok(None);
        };
        let mut all = Vec::with_capacity(one.len() + other.len());
        let (mut one, mut other) = (one.into_iter().peekable(), other.into_iter().peekable());
        while let (Some(a), Some(b)) = (one.peek(), other.peek()) {
            let order = match by {
                Some(by) => {
                    let given = vec![a.0.clone(), b.0.clone()];
                    order_of(&self.call(by, given, &ANY)?.read())
                }
                None => self.compare(&a.0, &b.0)?,
            };
            match order {
                Some(Ordering::Greater) => all.extend(other.next()),
                Some(_) => all.extend(one.next()),
                None => return Ok(None),
            }
        }
        all.extend(one.chain(other));
        Ok(Some(all))
    }
}

fn values_of<'a>(it: &Rc<Variant<'a>>) -> Values<'a> {
    it.fields.iter().map(|field| field.1.clone()).collect()
}

/// Paths go by their parts, and not by how they are written.
fn paths_order(one: &Value, other: &Value) -> Option<Ordering> {
    let is_path = |it: &Value| matches!(it.shell(), Value::Variant(it) if it.ty.is("PathBuf"));
    if !is_path(one) && !is_path(other) {
        return None;
    }
    let (one, other) = (path_text(one), path_text(other));
    Some(Path::new(&one).cmp(Path::new(&other)))
}
