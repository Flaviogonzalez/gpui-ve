//! What fits in a pattern.

use syn::{Expr, Pat, RangeLimits};

use super::{
    call::Target,
    eval::{Machine, Result, literal, member},
    ty::ANY,
    value::{At, Kind, Value, item},
};
use crate::read::source::segments;

impl<'a> Machine<'a> {
    /// Whether a value fits in a pattern, and gives their values to its names. When the value is
    /// a place, what is inside of it is given by its place too, as Rust does.
    pub fn fits(
        &mut self,
        pattern: &'a Pat,
        value: &Value<'a>,
        at: &At<'a>,
    ) -> Result<'a, Option<bool>> {
        Ok(match pattern {
            Pat::Wild(_) | Pat::Rest(_) => Some(true),
            Pat::Paren(it) => return self.fits(&it.pat, value, at),
            Pat::Reference(it) => {
                let value = self.moved(&value.read());
                return self.fits(&it.pat, &value, at);
            }
            Pat::Type(it) => {
                let ty = self.ty(&it.ty, at);
                let value = self.typed(value.clone(), &ty)?;
                let fits = self.fits(&it.pat, &value, at);
                if let Pat::Ident(it) = &*it.pat {
                    at.say(&it.ident.to_string(), &ty);
                }
                return fits;
            }
            Pat::Ident(it) => {
                let name = it.ident.to_string();
                if it.subpat.is_none() && name.starts_with(char::is_uppercase) {
                    return self.is(std::slice::from_ref(&name), value, at);
                }
                let fits = match &it.subpat {
                    Some((_, inside)) => self.fits(inside, value, at)?,
                    None => Some(true),
                };
                let value = match (&it.by_ref, &it.mutability) {
                    // What it is a copy of can go on without it.
                    (None, Some(_)) => self.moved(value),
                    (Some(_), None) => value.read(),
                    _ => value.clone(),
                };
                at.bind(name, value);
                fits
            }
            Pat::Lit(it) => {
                let literal = literal(&it.lit, &ANY);
                self.equals(&literal, value)?
            }
            Pat::Const(_) => None,
            Pat::Path(it) => return self.is(&segments(&it.path), value, at),
            Pat::Or(it) => {
                let mut fits = Some(false);
                for case in &it.cases {
                    match self.fits(case, value, at)? {
                        Some(true) => return Ok(Some(true)),
                        None => fits = None,
                        Some(false) => {}
                    }
                }
                fits
            }
            Pat::Tuple(it) => {
                let count = match value.open() {
                    Value::Tuple(values) => Some(values.len()),
                    _ => None,
                };
                let values = match count {
                    Some(count) => parts(value, count),
                    None => vec![Value::Unknown; it.elems.len()],
                };
                self.fit_all(&it.elems, &values, at)?
            }
            Pat::Slice(it) => match value.open() {
                Value::List(list) => {
                    let values = match value {
                        Value::Place(_) => (0..list.len()).map(|it| item(&list, it)).collect(),
                        _ => list.all(),
                    };
                    self.fit_all(&it.elems, &values, at)?
                }
                Value::Default => {
                    let is_empty = it.elems.iter().all(|it| matches!(it, Pat::Rest(_)));
                    Some(is_empty)
                }
                _ => None,
            },
            Pat::TupleStruct(it) => {
                let is = self.is(&segments(&it.path), value, at)?;
                if is == Some(false) {
                    return Ok(is);
                }
                let count = match value.shell() {
                    Value::Option(Some(_)) | Value::Good(_) | Value::Error(_) => 1,
                    Value::Variant(value) => value.fields.len(),
                    Value::Struct(value) => value.fields.borrow().len(),
                    _ => 0,
                };
                let values = match is {
                    Some(_) => parts(value, count),
                    None => vec![Value::Unknown; it.elems.len()],
                };
                let inside = self.fit_all(&it.elems, &values, at)?;
                is.and(inside)
            }
            Pat::Struct(it) => {
                let read = value.shell();
                let is = match &read {
                    Value::Struct(_) => Some(true),
                    _ => self.is(&segments(&it.path), value, at)?,
                };
                if is == Some(false) {
                    return Ok(is);
                }
                let mut fits = is;
                for field in &it.fields {
                    let name = member(&field.member);
                    let index = match &read {
                        Value::Struct(it) => {
                            let fields = it.fields.borrow();
                            fields.iter().position(|field| field.0 == name)
                        }
                        Value::Variant(it) => it.fields.iter().position(|it| it.0 == name),
                        _ => None,
                    };
                    let inside = match index {
                        Some(index) => part(value, index),
                        None => self.field(&read, &name)?,
                    };
                    match self.fits(&field.pat, &inside, at)? {
                        Some(true) => {}
                        Some(false) => return Ok(Some(false)),
                        None => fits = None,
                    }
                }
                fits
            }
            Pat::Range(it) => {
                let mut end = |it: &'a Option<Box<Expr>>| match it {
                    Some(it) => self.eval(it, at).map(Some),
                    None => Ok(None),
                };
                let (start, last) = (end(&it.start)?, end(&it.end)?);
                let is_closed = matches!(it.limits, RangeLimits::Closed(_));
                self.within(start.as_ref(), last.as_ref(), is_closed, value)?
            }
            _ => None,
        })
    }

    /// Whether a value is in a range.
    pub fn within(
        &mut self,
        start: Option<&Value<'a>>,
        end: Option<&Value<'a>>,
        is_closed: bool,
        value: &Value<'a>,
    ) -> Result<'a, Option<bool>> {
        let after = match start {
            Some(start) => self.compare(start, value)?.map(|it| it.is_le()),
            None => Some(true),
        };
        let before = match end {
            Some(end) => {
                let order = self.compare(value, end)?;
                order.map(|it| it.is_lt() || is_closed && it.is_eq())
            }
            None => Some(true),
        };
        let is_known = |it: &Value<'a>| !matches!(it.open(), Value::Unknown);
        Ok(match (after, before) {
            (Some(after), Some(before)) => Some(after && before),
            // It is known, but it is not a number.
            _ => is_known(value)
                .then_some(false)
                .filter(|_| start.is_none_or(is_known) && end.is_none_or(is_known)),
        })
    }

    /// The patterns of a tuple or a list, where `..` is the ones that are not said.
    fn fit_all(
        &mut self,
        patterns: impl IntoIterator<Item = &'a Pat>,
        values: &[Value<'a>],
        at: &At<'a>,
    ) -> Result<'a, Option<bool>> {
        let patterns: Vec<_> = patterns.into_iter().collect();
        let is_rest = |pattern: &&Pat| match pattern {
            Pat::Rest(_) => true,
            Pat::Ident(it) => matches!(&it.subpat, Some((_, it)) if matches!(**it, Pat::Rest(_))),
            _ => false,
        };
        let rest = patterns.iter().position(is_rest);
        let others = patterns.len() - usize::from(rest.is_some());
        if values.len() < others || rest.is_none() && values.len() > others {
            return Ok(Some(false));
        }
        let mut fits = Some(true);
        let mut values = values.iter();
        for (index, pattern) in patterns.into_iter().enumerate() {
            let value = if rest == Some(index) {
                let left = values.len() - (others - index);
                let left: Vec<_> = values.by_ref().take(left).cloned().collect();
                let is_view = left.first().is_some_and(|it| matches!(it, Value::Place(_)));
                Value::of_kind(if is_view { Kind::View } else { Kind::Vec }, left)
            } else {
                values.next().expect("they were counted").clone()
            };
            match self.fits(pattern, &value, at)? {
                Some(true) => {}
                Some(false) => return Ok(Some(false)),
                None => fits = None,
            }
        }
        Ok(fits)
    }

    /// Whether a value is the variant or the constant of a path.
    fn is(&mut self, path: &[String], value: &Value<'a>, at: &At<'a>) -> Result<'a, Option<bool>> {
        let last = path.last().map(String::as_str);
        let value = &value.shell();
        let is_std = path.len() == 1 || matches!(path[0].as_str(), "Option" | "Result");
        if is_std && let Some(name @ ("Some" | "None" | "Ok" | "Err")) = last {
            let is = match value {
                Value::Option(Some(_)) => "Some",
                Value::Option(None) | Value::Default => "None",
                Value::Good(_) => "Ok",
                Value::Error(_) => "Err",
                _ => return Ok(None),
            };
            return Ok(Some(is == name));
        }
        let target = self.target(path, at);
        if let Target::Constant(constant) = target {
            let constant = self.constant(constant)?;
            return self.equals(&constant, value);
        }
        Ok(match value {
            Value::Variant(variant) => Some(Some(&variant.name[..]) == last),
            Value::Struct(_) if matches!(target, Target::Maker(..)) => Some(true),
            _ => match self.native_path(path.to_vec()) {
                Value::Unknown | Value::Native(_) => None,
                constant => self.equals(&constant, value)?,
            },
        })
    }
}

/// One of the values inside, by its place when the whole is one.
fn part<'a>(value: &Value<'a>, index: usize) -> Value<'a> {
    let inside = value.shell().part(index).unwrap_or(Value::Unknown);
    match (&inside, value) {
        (Value::Place(_), _) => inside,
        (_, Value::Place(place)) => match place.read() {
            // Its place is in what is behind.
            read @ (Value::Counted(_) | Value::Cell(_)) => {
                read.shell().part(index).unwrap_or(Value::Unknown)
            }
            _ => value.place_of(index).unwrap_or(inside),
        },
        _ => inside,
    }
}

fn parts<'a>(value: &Value<'a>, count: usize) -> Vec<Value<'a>> {
    (0..count).map(|index| part(value, index)).collect()
}

/// Whether some of its names are a `&mut` to what is there.
pub fn has_ref(pattern: &Pat) -> bool {
    match pattern {
        Pat::Ident(it) => {
            it.by_ref.is_some() && it.mutability.is_some()
                || it.subpat.as_ref().is_some_and(|it| has_ref(&it.1))
        }
        Pat::Paren(it) => has_ref(&it.pat),
        Pat::Type(it) => has_ref(&it.pat),
        Pat::Reference(it) => has_ref(&it.pat),
        Pat::Or(it) => it.cases.iter().any(has_ref),
        Pat::Tuple(it) => it.elems.iter().any(has_ref),
        Pat::Slice(it) => it.elems.iter().any(has_ref),
        Pat::TupleStruct(it) => it.elems.iter().any(has_ref),
        Pat::Struct(it) => it.fields.iter().any(|it| has_ref(&it.pat)),
        _ => false,
    }
}
