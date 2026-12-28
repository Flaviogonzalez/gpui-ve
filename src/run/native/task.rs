//! `std::future`, `std::task` and `std::pin`.

use std::rc::Rc;

use crate::run::{
    eval::{Machine, Result},
    ty::{ANY, Ty},
    value::{Place, Value, Variant, shared},
    wait::{Code, Task},
};

use super::made;

/// With a place, so that who gets it can change it.
pub fn source<'a>(value: &Value<'a>) -> Value<'a> {
    match value {
        Value::Place(_) | Value::Task(_) => value.clone(),
        _ => Value::Place(Rc::new(Place::Slot(shared(value.clone())))),
    }
}

fn ready<'a>(value: Value<'a>) -> Value<'a> {
    made("Poll", "Ready", vec![("0".into(), value)])
}

fn poll<'a>(value: Option<Value<'a>>) -> Value<'a> {
    value.map_or_else(|| made("Poll", "Pending", Vec::new()), ready)
}

/// What a `Poll` has inside.
pub fn polled<'a>(value: &Value<'a>) -> Option<Value<'a>> {
    match value.read() {
        Value::Variant(it) if it.name == "Ready" => it.fields.first().map(|it| it.1.clone()),
        Value::Variant(_) => None,
        _ => Some(Value::Unknown),
    }
}

/// `?` with a `Poll`: what goes on, or what is returned.
pub fn tried<'a>(value: &Variant<'a>) -> std::result::Result<Value<'a>, (Value<'a>, bool)> {
    let Some((_, inside)) = value.fields.first() else {
        return Ok(poll(None));
    };
    match inside.read() {
        Value::Good(it) => Ok(ready((*it).clone())),
        Value::Error(it) => Err(((*it).clone(), false)),
        Value::Option(Some(it)) => match it.read() {
            Value::Good(it) => Ok(ready(Value::some((*it).clone()))),
            Value::Error(it) => Err(((*it).clone(), true)),
            _ => Ok(ready(inside.clone())),
        },
        _ => Ok(ready(inside.clone())),
    }
}

/// How that error goes out.
pub fn failed<'a>(error: Value<'a>, is_some: bool) -> Value<'a> {
    let error = Value::error(error);
    ready(if is_some { Value::some(error) } else { error })
}

pub fn waker<'a>(of: &Value<'a>) -> Value<'a> {
    made("Waker", "Waker", vec![("0".into(), of.clone())])
}

/// The functions of a `RawWaker` and what they are given.
fn raw<'a>(of: &Value<'a>) -> Option<(Value<'a>, Vec<Value<'a>>)> {
    let part = |of: &Value<'a>, ty: &str| match of.read() {
        Value::Variant(it) if it.ty.is(ty) => {
            Some(it.fields.iter().map(|it| it.1.clone()).collect::<Vec<_>>())
        }
        _ => None,
    };
    let [data, table] = <[_; 2]>::try_from(part(of, "RawWaker")?).ok()?;
    Some((data, part(&table, "RawWakerVTable")?))
}

impl<'a> Machine<'a> {
    pub fn task_function(
        &mut self,
        before: Option<&str>,
        of: &str,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let fields = || {
            let fields = given.iter().enumerate();
            fields
                .map(|(index, it)| (index.to_string(), it.read()))
                .collect()
        };
        Ok(Some(match (of, name, given) {
            ("future", "ready", [value]) => Task::value(Code::Ready(value.clone()), ANY.clone()),
            ("future", "pending", []) => Task::value(Code::Never, ANY.clone()),
            ("future", "poll_fn", [by]) => Task::value(Code::Asks(by.read()), ANY.clone()),
            ("Pin", "set", [to, value]) => {
                if let Value::Place(place) = to {
                    place.write(value.clone());
                }
                Value::Unit
            }
            ("Pin", "map_unchecked_mut" | "map_unchecked", [it, by]) => {
                self.call(by, vec![it.clone()], &ANY)?
            }
            ("Pin", _, [it]) => it.clone(),
            // What `pin!` stands for.
            (_, "pin", [it]) if matches!(before, None | Some("pin")) => source(it),
            ("Waker", "noop", []) => waker(&Value::Unit),
            ("Waker", "from" | "from_raw", [of]) => waker(&of.read()),
            ("RawWaker" | "RawWakerVTable", "new", _) => made(of, of, fields()),
            ("Context", "from_waker", [_]) => made("Context", "Context", fields()),
            ("thread", "park" | "park_timeout", _) => Value::Unit,
            _ => return Ok(None),
        }))
    }

    pub fn task_method(
        &mut self,
        receiver: &Value<'a>,
        read: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let of = match read {
            Value::Task(_) => "",
            Value::Variant(it) => it.ty.foreign().unwrap_or_default(),
            Value::Struct(it) if it.ty.foreign().is_none() => "",
            Value::Option(_) => "Option",
            _ => return Ok(None),
        };
        let inside = match read {
            Value::Variant(it) => it.fields.first().map(|it| it.1.clone()),
            _ => None,
        };
        Ok(Some(match (of, name, given) {
            ("", "poll", [context]) if matches!(read, Value::Task(_)) => {
                poll(self.poll(receiver, context)?)
            }
            ("", "into_future", []) => receiver.clone(),
            // A `Pin` is only what it has.
            (
                "",
                "as_mut" | "as_ref" | "get_mut" | "get_ref" | "into_ref" | "get_unchecked_mut",
                [],
            ) => receiver.clone(),
            ("" | "Option", "set", [value]) => {
                let Value::Place(place) = receiver else {
                    return Ok(None);
                };
                place.write(value.clone());
                Value::Unit
            }
            ("Option", "as_pin_mut" | "as_pin_ref", []) => match read {
                Value::Option(Some(it)) if matches!(**it, Value::Place(_)) => read.clone(),
                _ => self.method(receiver.clone(), "as_mut", Vec::new(), &ANY, &ANY)?,
            },
            ("" | "Option", "map_unchecked_mut" | "map_unchecked", [by]) => {
                self.call(by, vec![receiver.clone()], &ANY)?
            }
            ("Poll", "is_ready", []) => Value::Bool(inside.is_some()),
            ("Poll", "is_pending", []) => Value::Bool(inside.is_none()),
            ("Poll", "map", [by]) => match inside {
                Some(it) => ready(self.call(by, vec![it], &ANY)?),
                None => read.clone(),
            },
            ("Poll", "map_ok" | "map_err", [by]) => {
                let Some(it) = inside else {
                    return Ok(Some(read.clone()));
                };
                let how = if name == "map_ok" { "map" } else { name };
                ready(match it.read() {
                    Value::Option(Some(it)) => {
                        let it = (*it).clone();
                        Value::some(self.method(it, how, vec![by.clone()], &ANY, &ANY)?)
                    }
                    Value::Option(None) => it,
                    _ => self.method(it, how, vec![by.clone()], &ANY, &ANY)?,
                })
            }
            ("Context", "waker", []) => inside.unwrap_or(Value::Unknown),
            ("Waker", "will_wake", [other]) => {
                let other = match other.read() {
                    Value::Variant(it) => it.fields.first().map(|it| it.1.clone()),
                    _ => None,
                };
                Value::Bool(match (inside, other) {
                    (Some(Value::Counted(one)), Some(Value::Counted(other))) => {
                        Rc::ptr_eq(&one, &other)
                    }
                    (Some(Value::Unit), Some(Value::Unit)) => true,
                    _ => false,
                })
            }
            ("Waker", _, []) => {
                let inside = inside.unwrap_or(Value::Unknown);
                if let Some((data, table)) = raw(&inside) {
                    let index = match name {
                        "clone" => 0,
                        "wake" => 1,
                        "wake_by_ref" => 2,
                        _ => return Ok(None),
                    };
                    let given = self.call(&table[index], vec![data], &ANY)?;
                    return Ok(Some(match name {
                        "clone" => waker(&given),
                        _ => Value::Unit,
                    }));
                }
                match name {
                    // One more that has it.
                    "clone" => waker(&inside),
                    "wake" | "wake_by_ref" => {
                        let Value::Counted(it) = &inside else {
                            return Ok(Some(Value::Unit));
                        };
                        let by_ref = self.own_function(it, "wake_by_ref");
                        let function = match by_ref.filter(|_| name == "wake_by_ref") {
                            Some(function) => Some(function),
                            None => self.own_function(it, "wake"),
                        };
                        if let Some(function) = function {
                            self.function(&function, vec![inside], &Ty::default())?;
                        }
                        Value::Unit
                    }
                    _ => return Ok(None),
                }
            }
            _ => return Ok(None),
        }))
    }
}
