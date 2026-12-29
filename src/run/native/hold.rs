//! What holds something else: `Option` and `Result`, and what can change without being `mut`.

use std::rc::Rc;

use crate::run::{
    call::type_of,
    eval::{Machine, Result, negated, settle},
    ty::{ANY, Ty},
    value::{Cell, Kind, Lock, Place, Value, item, shared},
};

/// The types that are known as a [`Cell`].
pub fn cell_of(name: &str) -> Option<&'static str> {
    const CELLS: [&str; 21] = [
        "Cell",
        "RefCell",
        "UnsafeCell",
        "OnceCell",
        "LazyCell",
        "Mutex",
        "RwLock",
        "OnceLock",
        "LazyLock",
        "AtomicBool",
        "AtomicU8",
        "AtomicU16",
        "AtomicU32",
        "AtomicU64",
        "AtomicUsize",
        "AtomicI8",
        "AtomicI16",
        "AtomicI32",
        "AtomicI64",
        "AtomicIsize",
        "AtomicPtr",
    ];
    CELLS.into_iter().find(|it| *it == name)
}

/// The types whose `new` takes what they have inside.
pub fn is_around(name: &str) -> bool {
    matches!(name, "Rc" | "Arc") || cell_of(name).is_some_and(|it| !it.starts_with("Lazy"))
}

/// The type of the number of an atomic, such as `u32`.
pub fn atomic(ty: &str) -> Option<String> {
    let number = ty.strip_prefix("Atomic").filter(|it| *it != "Ptr");
    number.map(str::to_lowercase)
}

impl<'a> Machine<'a> {
    pub fn option_method(
        &mut self,
        this: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let (value, error, is_result) = match this {
            Value::Option(value) => (value.as_deref().cloned(), None, false),
            Value::Good(value) => (Some((**value).clone()), None, true),
            Value::Error(error) => (None, Some((**error).clone()), true),
            _ => (None, None, false),
        };
        let nothing = || Value::Option(None);
        let like = |value: Value<'a>| match is_result {
            true => Value::good(value),
            false => Value::some(value),
        };
        let inside = match want.foreign() {
            Some("Option" | "Result" | super::TRY) => want.arg(0),
            _ => &ANY,
        };
        let said = given.first().map(super::text_of).unwrap_or_default();
        Ok(Some(match (name, given, value) {
            ("is_some" | "is_ok", [], value) => Value::Bool(value.is_some()),
            ("is_none" | "is_err", [], value) => Value::Bool(value.is_none()),
            ("map", [by], Some(value)) => like(self.call(by, vec![value], inside)?),
            ("and_then", [by], Some(value)) => self.call(by, vec![value], want)?,
            ("map" | "and_then" | "and" | "copied" | "cloned", _, None) => this.clone(),
            ("map_err", [by], None) => {
                let error = error.unwrap_or(Value::Unknown);
                Value::error(self.call(by, vec![error], want.arg(1))?)
            }
            ("or_else" | "unwrap_or_else", [by], None) => {
                self.call(by, Vec::from_iter(error), want)?
            }
            ("map_or_else", [by, _], None) => self.call(by, Vec::from_iter(error), want)?,
            ("err", [], None) if is_result => Value::option(error),
            ("err", [], _) => nothing(),
            ("unwrap_err" | "expect_err", _, None) => error.unwrap_or(Value::Unknown),
            ("unwrap_err" | "expect_err", _, Some(value)) => {
                let what = match name {
                    "expect_err" => said,
                    _ => "called `Result::unwrap_err()` on an `Ok` value".into(),
                };
                return self.fails(what, Some(&value)).map(Some);
            }
            ("is_err_and", [by], None) => self.call(by, Vec::from_iter(error), &ANY)?,
            ("is_err_and", _, Some(_)) => Value::Bool(false),
            ("inspect_err", [by], None) => {
                self.call(by, Vec::from_iter(error), &ANY)?;
                this.clone()
            }
            ("filter", [by], Some(value)) => match self.call(by, vec![value], &ANY)?.truth() {
                Some(true) => this.clone(),
                Some(false) => nothing(),
                None => Value::Unknown,
            },
            ("filter" | "zip", _, None) => nothing(),
            ("flatten", [], Some(value)) => value,
            ("flatten", [], None) => this.clone(),
            ("zip", [other], Some(value)) => match other.open() {
                Value::Option(Some(other)) => Value::some(Value::tuple([value, (*other).clone()])),
                Value::Option(None) => nothing(),
                _ => Value::Unknown,
            },
            ("unzip", [], value) => {
                let parts = |index: usize| {
                    Value::option(value.as_ref().and_then(|it| it.open().part(index)))
                };
                Value::tuple([parts(0), parts(1)])
            }
            ("transpose", [], value) => match (value, is_result) {
                (None, true) => Value::some(this.clone()),
                (None, false) => Value::good(nothing()),
                (Some(value), true) => match value.open() {
                    Value::Option(Some(value)) => Value::some(Value::Good(value)),
                    _ => nothing(),
                },
                (Some(value), false) => match value.open() {
                    Value::Good(value) => Value::good(Value::Option(Some(value))),
                    value => value,
                },
            },
            ("and", [other], Some(_)) => other.clone(),
            ("xor", [other], Some(_)) => match other.open() {
                Value::Option(Some(_)) => nothing(),
                _ => this.clone(),
            },
            ("or" | "or_else", _, Some(_)) => this.clone(),
            ("or" | "xor", [other], None) => other.clone(),
            (
                "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
                | "unwrap_unchecked",
                _,
                Some(value),
            ) => value,
            ("unwrap_or", [other], None) => other.clone(),
            ("map_or_default", [by], None) => {
                let ty = match by {
                    _ if !want.is_any() => want.clone(),
                    Value::Closure(it) => {
                        let code: &'a syn::ExprClosure = it.code;
                        match &code.output {
                            syn::ReturnType::Type(_, ty) => self.ty(ty, &it.at),
                            syn::ReturnType::Default => self.known(&code.body, &it.at),
                        }
                    }
                    _ => ANY.clone(),
                };
                self.default_of(&ty)?
            }
            ("unwrap_or_default", [], None) => match want.is_any() {
                true => Value::Default,
                false => self.default_of(want)?,
            },
            ("unwrap" | "expect", _, None) => {
                let what = match (name, is_result) {
                    ("expect", _) => said,
                    (_, true) => "called `Result::unwrap()` on an `Err` value".into(),
                    (_, false) => "called `Option::unwrap()` on a `None` value".into(),
                };
                return self.fails(what, error.as_ref()).map(Some);
            }
            ("map_or", [other, by], Some(value)) => {
                let value = self.call(by, vec![value], want)?;
                settle(value, other)
            }
            ("map_or", [other, _], None) => other.clone(),
            ("map_or_default", [by], Some(value)) | ("map_or_else", [_, by], Some(value)) => {
                self.call(by, vec![value], want)?
            }
            ("is_some_and" | "is_ok_and" | "is_none_or", [by], Some(value)) => {
                self.call(by, vec![value], &ANY)?
            }
            ("is_some_and" | "is_ok_and", _, None) => Value::Bool(false),
            ("is_none_or", _, None) => Value::Bool(true),
            ("ok", [], value) => Value::option(value),
            ("ok_or" | "ok_or_else", _, Some(value)) => Value::good(value),
            ("ok_or", [error], None) => Value::error(error.clone()),
            ("ok_or_else", [by], None) => Value::error(self.call(by, Vec::new(), want.arg(1))?),
            ("log_err", [], value) => Value::option(value),
            ("inspect", [by], Some(value)) => {
                self.call(by, vec![value], &ANY)?;
                this.clone()
            }
            ("map_err" | "inspect" | "inspect_err", ..) => this.clone(),
            ("copied" | "cloned", [], Some(value)) => like(self.cloned(&value)),
            ("iter" | "into_iter" | "iter_mut", [], value) => Value::items(value),
            ("as_slice" | "as_mut_slice", [], value) => Value::list(value),
            ("as_pin_ref" | "as_pin_mut", [], _) => this.clone(),
            _ => return Ok(None),
        }))
    }

    fn fails(&mut self, what: String, with: Option<&Value<'a>>) -> Result<'a> {
        let Some(with) = with else {
            return self.panics(Value::text(what));
        };
        let shown = self.shown(with, &super::format::debug())?;
        let shown = shown.unwrap_or_else(|| "?".into());
        self.panics(Value::text(format!("{what}: {shown}")))
    }

    /// What changes an `Option` where it is, or gives the place of what it has.
    pub fn change_option(
        &mut self,
        place: &Rc<Place<'a>>,
        this: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let there = || {
            Value::Place(place.clone())
                .place_of(0)
                .unwrap_or(Value::Unknown)
        };
        let is_some = matches!(this, Value::Option(Some(_)) | Value::Good(_));
        Ok(Some(match (name, given) {
            ("as_mut" | "as_deref_mut" | "as_pin_mut", []) => match this {
                Value::Error(_) => Value::error(there()),
                Value::Good(_) => Value::good(there()),
                _ if is_some => Value::some(there()),
                _ => Value::Option(None),
            },
            ("iter_mut", []) => Value::items(is_some.then(there)),
            ("as_mut_slice", []) => Value::of_kind(Kind::View, is_some.then(there)),
            ("take", []) => {
                place.write(Value::Option(None));
                match this {
                    Value::Default => Value::Option(None),
                    _ => this.clone(),
                }
            }
            ("take_if", [by]) if is_some => match self.call(by, vec![there()], &ANY)?.truth() {
                Some(true) => {
                    let old = place.read();
                    place.write(Value::Option(None));
                    old
                }
                _ => Value::Option(None),
            },
            ("take_if", _) => Value::Option(None),
            ("replace", [value]) => {
                place.write(Value::some(value.clone()));
                match this {
                    Value::Default => Value::Option(None),
                    _ => this.clone(),
                }
            }
            ("insert", [value]) => {
                place.write(Value::some(value.clone()));
                there()
            }
            ("get_or_insert" | "get_or_insert_with" | "get_or_insert_default", _) => {
                if !is_some {
                    let value = match (name, given) {
                        ("get_or_insert", [value]) => value.clone(),
                        ("get_or_insert_with", [by]) => self.call(by, Vec::new(), &ANY)?,
                        _ => self.default_of(want)?,
                    };
                    place.write(Value::some(value));
                }
                there()
            }
            _ => return Ok(None),
        }))
    }

    /// Makes what a lazy one has, if nobody had asked for it.
    pub fn made(&mut self, cell: &Rc<Cell<'a>>) -> Result<'a> {
        let make = cell.make.borrow_mut().take();
        if let Some((make, ty)) = make {
            let value = self.call(&make, Vec::new(), &ty)?;
            let value = self.typed(value, &ty)?;
            *cell.value.borrow_mut() = value;
        }
        let value = cell.value.borrow().clone();
        Ok(value)
    }

    pub fn cell_method(
        &mut self,
        cell: &Rc<Cell<'a>>,
        name: &str,
        given: &[Value<'a>],
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let now = self.made(cell)?;
        let now = if cell.is_over { now.read() } else { now };
        // A lazy one has nothing of its own.
        if cell.ty.starts_with("Lazy") {
            return Ok(None);
        }
        let place = || Value::Place(Rc::new(Place::Slot(cell.value.clone())));
        let is_lock = matches!(cell.ty, "Mutex" | "RwLock");
        let is_once = matches!(cell.ty, "OnceCell" | "OnceLock");
        let is_atomic = cell.ty.starts_with("Atomic");
        if self.index.borrows && cell.ty == "RefCell" {
            let given = match name {
                "borrow" => self.borrow(cell, false, false)?,
                "borrow_mut" => self.borrow(cell, true, false)?,
                "try_borrow" => self.borrow(cell, false, true)?,
                "try_borrow_mut" => self.borrow(cell, true, true)?,
                _ => Value::Unknown,
            };
            if !matches!(given, Value::Unknown) {
                return Ok(Some(given));
            }
        }
        // Who has it only matters if someone else can want it.
        if is_lock && self.index.counts {
            let given = match name {
                "lock" | "write" => Some(self.lock(cell, true, false)?),
                "read" => Some(self.lock(cell, false, false)?),
                "try_lock" | "try_write" => Some(self.lock(cell, true, true)?),
                "try_read" => Some(self.lock(cell, false, true)?),
                "is_poisoned" => Some(Value::Bool(cell.lock.is_poisoned.get())),
                "clear_poison" => {
                    cell.lock.is_poisoned.set(false);
                    Some(Value::Unit)
                }
                _ => None,
            };
            if given.is_some() {
                return Ok(given);
            }
        }
        let guard = |value: Value<'a>| if is_lock { Value::good(value) } else { value };
        let put = |value: Value<'a>| {
            let value = settle(value, &now);
            match cell.is_over {
                true => Place::Slot(cell.value.clone()).write(value),
                false => *cell.value.borrow_mut() = value,
            }
        };
        if is_atomic {
            self.glance()?;
            // What it has is a pointer, also when a `&mut` is given.
            let is_pointer = cell.ty == "AtomicPtr";
            let mut given = given.to_vec();
            if is_pointer && let Some(count) = given.len().checked_sub(1) {
                let ty = type_of(&now);
                for it in &mut given[..count] {
                    if let Value::Place(_) = it {
                        *it = self.pointer_to(it, &ty);
                    }
                }
                if let Some(name @ ("wrapping_add" | "wrapping_sub")) = match name {
                    "fetch_ptr_add" => Some("wrapping_add"),
                    "fetch_ptr_sub" => Some("wrapping_sub"),
                    _ => None,
                } {
                    put(self.method(now.clone(), name, given[..1].to_vec(), &ANY, &ANY)?);
                    return Ok(Some(now));
                }
            }
            let given = &given[..];
            let operation = match name {
                "fetch_add" => "wrapping_add",
                "fetch_sub" => "wrapping_sub",
                "fetch_max" => "max",
                "fetch_min" => "min",
                "fetch_and" => "bitand",
                "fetch_or" => "bitor",
                "fetch_xor" => "bitxor",
                "fetch_nand" => "nand",
                _ => "",
            };
            if let ([by, ..], false) = (given, operation.is_empty()) {
                let new = match operation.starts_with("bit") {
                    true => super::number::arithmetic(operation, &now, by),
                    _ if name == "fetch_nand" => {
                        negated("not", super::number::arithmetic("bitand", &now, by))
                    }
                    false => super::number::whole_method(&now, operation, std::slice::from_ref(by))
                        .and_then(|it| it.ok())
                        .unwrap_or(Value::Unknown),
                };
                put(new);
                return Ok(Some(now));
            }
            return Ok(Some(match (name, given) {
                ("load", _) | ("into_inner", []) => now,
                ("get_mut", []) => place(),
                ("store", [value, _]) => {
                    put(value.clone());
                    Value::Unit
                }
                ("swap", [value, _]) => {
                    put(value.clone());
                    now
                }
                ("compare_exchange" | "compare_exchange_weak", [old, new, ..]) => {
                    match self.equals(&now, old)? {
                        Some(true) => {
                            put(new.clone());
                            Value::good(now)
                        }
                        _ => Value::error(now),
                    }
                }
                ("fetch_not", [_]) => {
                    put(negated("not", now.clone()));
                    now
                }
                ("update", [_, _, by]) => {
                    put(self.call(by, vec![now.clone()], &ANY)?.read());
                    now
                }
                ("fetch_update" | "try_update", [_, _, by]) => {
                    match self.call(by, vec![now.clone()], &ANY)?.read() {
                        Value::Option(Some(value)) => {
                            put((*value).clone());
                            Value::good(now)
                        }
                        _ => Value::error(now),
                    }
                }
                _ => return Ok(None),
            }));
        }
        Ok(Some(match (name, given) {
            ("get", []) if is_once => now,
            // Nobody else could give it a value while this one waits.
            ("wait", []) if is_once => return self.option_method(&now, "unwrap", &[], want),
            ("get_mut", []) if is_once => {
                let slot = Rc::new(Place::Slot(cell.value.clone()));
                return self.change_option(&slot, &now, "as_mut", &[], &ANY);
            }
            ("take", []) if is_once => {
                *cell.value.borrow_mut() = Value::Option(None);
                now
            }
            ("set", [value]) if is_once => match now {
                Value::Option(None) | Value::Default => {
                    *cell.value.borrow_mut() = Value::some(value.clone());
                    Value::good(Value::Unit)
                }
                _ => Value::error(value.clone()),
            },
            ("get_or_init", [by]) => match now {
                Value::Option(Some(value)) => (*value).clone(),
                _ => {
                    let value = self.call(by, Vec::new(), &ANY)?;
                    *cell.value.borrow_mut() = Value::some(value.clone());
                    value
                }
            },
            ("get", []) => self.moved(&now),
            ("borrow" | "read", []) => guard(now),
            ("lock" | "write", []) => guard(place()),
            ("borrow_mut", []) => place(),
            ("get_mut", []) => guard(place()),
            ("try_borrow", []) => Value::good(now),
            ("try_borrow_mut" | "try_lock" | "try_read" | "try_write", []) => Value::good(place()),
            ("into_inner", []) => guard(now),
            ("is_poisoned", []) => Value::Bool(false),
            ("set", [value]) => {
                put(value.clone());
                Value::Unit
            }
            ("replace", [value]) => {
                put(value.clone());
                now
            }
            ("take", []) => {
                put(super::emptied(&now));
                now
            }
            ("update", [by]) => {
                put(self.call(by, vec![now.clone()], &ANY)?);
                Value::Unit
            }
            ("replace_with", [by]) => {
                put(self.call(by, vec![place()], &ANY)?);
                now
            }
            ("as_slice_of_cells" | "as_array_of_cells", []) => {
                let Value::List(list) = &now else {
                    return Ok(None);
                };
                let kind = if list.kind == Kind::Array {
                    Kind::Array
                } else {
                    Kind::Vec
                };
                let cells = (0..list.len()).map(|index| over("Cell", &item(list, index)));
                Value::of_kind(kind, cells)
            }
            ("swap", [other]) => {
                if let Value::Cell(other) = other.read() {
                    let theirs = other.value.replace(now);
                    *cell.value.borrow_mut() = theirs;
                }
                Value::Unit
            }
            // The ones of a `thread_local!`, which is the cell itself.
            ("with", [by]) => self.call(by, vec![Value::Cell(cell.clone())], want)?,
            ("with_borrow" | "with_borrow_mut", [by]) => {
                let inside = match name {
                    "with_borrow_mut" => place(),
                    _ => now,
                };
                self.call(by, vec![inside], want)?
            }
            _ => return Ok(None),
        }))
    }
}

/// A cell that is where something already was.
pub fn over<'a>(ty: &'static str, place: &Value<'a>) -> Value<'a> {
    let value = match place {
        Value::Place(it) if let Place::Slot(slot) = &**it => slot.clone(),
        _ => shared(place.clone()),
    };
    Value::Cell(Rc::new(Cell {
        ty,
        value,
        make: Default::default(),
        is_over: true,
        lock: Lock::default(),
    }))
}

/// One that makes its value later.
pub fn lazy<'a>(ty: &'static str, make: Value<'a>, of: &Ty) -> Value<'a> {
    Value::Cell(Rc::new(Cell {
        ty,
        value: shared(Value::Unknown),
        make: std::cell::RefCell::new(Some((make, of.clone()))),
        is_over: false,
        lock: Lock::default(),
    }))
}
