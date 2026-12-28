//! `ptr`, `alloc`, `NonNull` and `MaybeUninit`: what goes through a pointer.

use std::rc::Rc;

use crate::run::{
    call::type_of,
    eval::{Exit, Machine, Result, settle},
    gone::is_only,
    layout::up_to,
    memory::{length, pointee},
    ty::{ANY, ARRAY, POINTER, SLICE, Ty},
    value::{Kind, Place, Value},
};

fn raw(ty: &Ty) -> Ty {
    Ty::new(POINTER, vec![ty.clone()])
}

/// One that keeps being of what it was.
fn any_pointer() -> Ty {
    Ty::new(POINTER, Vec::new())
}

fn not_null(ty: &Ty) -> Ty {
    Ty::new("NonNull", vec![ty.clone()])
}

fn layout<'a>(size: i128, align: i128) -> Value<'a> {
    let fields = [("size", size), ("align", align)];
    let fields = fields.map(|(name, it)| (name.to_owned(), Value::size(it as usize)));
    Value::structure(Ty::new("Layout", Vec::new()), fields.into())
}

fn layout_of(value: &Value) -> Option<(i128, i128)> {
    match value.read() {
        Value::Struct(it) if it.ty.is("Layout") => {
            Some((it.get("size")?.whole()?, it.get("align")?.whole()?))
        }
        _ => None,
    }
}

fn layout_error<'a>() -> Value<'a> {
    let text = "invalid parameters to Layout::from_size_align";
    Value::error(super::format::fault("LayoutError", "", text))
}

fn stop<'a, T>() -> Result<'a, T> {
    Err(Exit::Stop("it goes where nothing is".into()))
}

/// The types that a function of these waits for, when a `&mut` has to become a pointer.
pub fn asks_pointer(path: &[String]) -> bool {
    let mut names = path.iter().rev().map(String::as_str);
    let last = names.next();
    match names.next() {
        Some("ptr") => !matches!(
            last,
            Some("null" | "null_mut" | "dangling" | "dangling_mut")
        ),
        Some("NonNull") => last != Some("dangling"),
        _ => false,
    }
}

impl<'a> Machine<'a> {
    /// The pointer that a value is, or the one to it.
    pub fn pointer_to(&mut self, value: &Value<'a>, ty: &Ty) -> Value<'a> {
        // `&mut self.next` leads to where the pointer is, and not to where that one leads.
        let is_where = matches!(value, Value::Place(_))
            && (pointee(ty).is_any() || pointee(ty).is(POINTER) || pointee(ty).is("NonNull"));
        if !is_where && let Value::Pointer(at, own) = value.read() {
            // One that knows more than the type that is asked keeps it.
            let is_open = pointee(ty).is_any() || pointee(ty).is("dyn");
            // The bytes that `alloc` gives become of a type that nobody said.
            let is_open = is_open && !(ty.args.len() == 1 && pointee(&own).is("u8"));
            let inside = match is_open {
                true => pointee(&own).clone(),
                false => pointee(ty).clone(),
            };
            let name = ty.foreign().unwrap_or(POINTER);
            return Value::pointer(at, Ty::new(name, vec![inside]));
        }
        let read = value.read();
        if matches!(read, Value::Default) {
            return Value::pointer(0, ty.clone());
        }
        let own = type_of(&read);
        let mut inside = match pointee(ty) {
            it if it.is_any() || it.is("dyn") => own,
            it => it.clone(),
        };
        // How many there are goes with it.
        if let Value::List(list) = &read
            && inside.is(SLICE)
        {
            inside = Ty::new(ARRAY, vec![inside.arg(0).clone(), length(list.len())]);
        }
        let at = self.address_of(value);
        let name = ty.foreign().unwrap_or(POINTER);
        Value::pointer(at, Ty::new(name, vec![inside]))
    }

    /// What `*pointer` is, or where.
    pub fn pointed(&mut self, value: &Value<'a>) -> Option<Value<'a>> {
        match value.read() {
            Value::Pointer(at, ty) => Some(self.load(at, pointee(&ty))),
            _ => None,
        }
    }

    pub fn pointer_function(
        &mut self,
        of: &Ty,
        before: Option<&str>,
        name: &str,
        given: &[Value<'a>],
        generic: &Ty,
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let asked = match generic.is_any() {
            true => pointee(want.held()),
            false => generic,
        };
        let of_name = of.foreign().or(before).unwrap_or_default();
        let whole = |index: usize| given.get(index).and_then(|it| it.read().whole());
        Ok(Some(match (of_name, name, given) {
            ("ptr", "null" | "null_mut", []) => Value::pointer(0, raw(asked)),
            ("ptr", "dangling" | "dangling_mut", []) => {
                let align = self.layout(asked).map_or(8, |it| it.align);
                Value::pointer(align, raw(asked))
            }
            (
                "ptr",
                "without_provenance"
                | "with_exposed_provenance"
                | "without_provenance_mut"
                | "with_exposed_provenance_mut",
                [_],
            ) => Value::pointer(whole(0).unwrap_or(0), raw(asked)),
            ("ptr", "eq" | "addr_eq", [one, other]) => {
                let one = self.pointer_to(one, &any_pointer());
                let other = self.pointer_to(other, &any_pointer());
                match (one, other) {
                    (Value::Pointer(one, _), Value::Pointer(other, _)) => Value::Bool(one == other),
                    _ => Value::Unknown,
                }
            }
            ("ptr", "from_ref" | "from_mut", [it]) => self.pointer_to(it, &raw(generic)),
            ("ptr", "slice_from_raw_parts" | "slice_from_raw_parts_mut", [it, _]) => {
                let (Value::Pointer(at, ty), Some(count)) = (it.read(), whole(1)) else {
                    return Ok(None);
                };
                let args = vec![pointee(&ty).clone(), length(count as usize)];
                Value::pointer(at, raw(&Ty::new(ARRAY, args)))
            }
            ("ptr", "swap" | "copy" | "copy_nonoverlapping" | "swap_nonoverlapping", _) => {
                let count = whole(2).unwrap_or(1);
                let [one, other, ..] = given else {
                    return Ok(None);
                };
                let one = self.pointer_to(one, &any_pointer());
                let other = self.pointer_to(other, &any_pointer());
                let (Value::Pointer(one, ty), Value::Pointer(other, _)) = (one, other) else {
                    return Ok(None);
                };
                match name.starts_with("swap") {
                    true => self.swap_at(one, other, pointee(&ty), count),
                    false => self.copy_at(one, other, pointee(&ty), count),
                }
                Value::Unit
            }
            ("ptr", _, [it, rest @ ..]) => {
                let it = self.pointer_to(it, &any_pointer());
                return self.pointer_method(&it, name, rest, generic, want);
            }
            ("slice", "from_raw_parts" | "from_raw_parts_mut", [it, _]) => {
                let (Value::Pointer(at, ty), Some(count)) = (it.read(), whole(1)) else {
                    return Ok(None);
                };
                self.slice_at(at, count as usize, pointee(&ty))
            }
            ("NonNull", "dangling", []) => {
                let of = match (of.arg(0), pointee(want.held())) {
                    (it, other) if it.is_any() => other.clone(),
                    (it, _) => it.clone(),
                };
                let align = self.layout(&of).map_or(8, |it| it.align);
                Value::pointer(align, not_null(&of))
            }
            ("NonNull", "new", [it]) => {
                let Value::Pointer(at, ty) = self.pointer_to(it, &Ty::new("NonNull", Vec::new()))
                else {
                    return Ok(None);
                };
                let value = Value::Pointer(at, ty);
                Value::option((at != 0).then_some(value))
            }
            ("NonNull", "new_unchecked" | "from" | "from_ref" | "from_mut", [it]) => {
                self.pointer_to(it, &Ty::new("NonNull", Vec::new()))
            }
            ("AtomicPtr", "new", [it]) => {
                let it = self.pointer_to(it, &raw(of.arg(0)));
                Value::cell("AtomicPtr", it)
            }
            ("Box", "into_raw" | "into_non_null", [it]) => {
                let value = it.read();
                let ty = type_of(&value);
                let at = self.put_away(value);
                match name {
                    "into_raw" => Value::pointer(at, raw(&ty)),
                    _ => Value::pointer(at, not_null(&ty)),
                }
            }
            ("Box", "leak", [it]) => match it.read() {
                value @ (Value::Struct(_)
                | Value::Variant(_)
                | Value::Integer(..)
                | Value::Number(..)
                | Value::Option(_)
                | Value::Tuple(_)) => {
                    let ty = type_of(&value);
                    let at = self.put_away(value);
                    self.load(at, &ty)
                }
                value => {
                    self.kept.push(value.clone());
                    value
                }
            },
            ("Box", "from_raw" | "from_non_null", [it]) => {
                let Value::Pointer(at, ty) = it.read() else {
                    return Ok(None);
                };
                match self.release(at) {
                    Some(Value::Place(place)) => {
                        let value = place.read();
                        place.write(Value::Unknown);
                        value
                    }
                    Some(value) => value,
                    // It is of the memory that the code asked for.
                    None => {
                        let value = self.take_at(at, pointee(&ty));
                        self.give_back(at);
                        value
                    }
                }
            }
            ("Rc" | "Arc", "as_ptr" | "into_raw", [it]) => {
                let it = it.read();
                let Value::Counted(inside) = &it else {
                    return Ok(None);
                };
                let (ty, at) = (type_of(inside), self.address_of(&it));
                if name == "into_raw" {
                    self.keep_room(at, it.clone());
                }
                Value::pointer(at, raw(&ty))
            }
            ("Rc" | "Arc", "from_raw" | "increment_strong_count", [it]) => {
                let Value::Pointer(at, _) = it.read() else {
                    return Ok(None);
                };
                let Some(value) = self.counted_at(at) else {
                    return stop();
                };
                if name != "from_raw" {
                    self.kept.push(value);
                    return Ok(Some(Value::Unit));
                }
                self.release(at);
                value
            }
            ("Rc" | "Arc", "decrement_strong_count", [it]) => {
                let Value::Pointer(at, _) = it.read() else {
                    return Ok(None);
                };
                if let Some(Value::Counted(one)) = self.counted_at(at) {
                    let is_it =
                        |it: &Value<'a>| matches!(it, Value::Counted(it) if Rc::ptr_eq(it, &one));
                    match self.kept.iter().position(is_it) {
                        Some(index) => drop(self.kept.remove(index)),
                        None => drop(self.release(at)),
                    }
                }
                Value::Unit
            }
            ("Vec", "from_raw_parts", [it, _, _]) => {
                let (Value::Pointer(at, ty), Some(count)) = (it.read(), whole(1)) else {
                    return Ok(None);
                };
                let mut all = Vec::new();
                let step = self.step_of(at, pointee(&ty));
                for index in 0..count {
                    all.push(self.take_at(at + step * index, pointee(&ty)));
                }
                self.release(at);
                Value::list(all)
            }
            ("ManuallyDrop", "drop" | "take" | "into_inner", [it]) => {
                let value = it.read();
                let is_it = |other: &Value<'a>| is_the_same(&value, other);
                if let Some(index) = self.kept.iter().position(is_it) {
                    self.kept.remove(index);
                }
                if let Value::Place(place) = it {
                    place.write(Value::Unknown);
                }
                match name {
                    "drop" => Value::Unit,
                    _ => value,
                }
            }
            ("MaybeUninit", "uninit" | "zeroed", []) => {
                let ty = match (of.arg(0), want.held()) {
                    (it, want) if it.is_any() && want.is("MaybeUninit") => want.arg(0).clone(),
                    (it, _) => it.clone(),
                };
                let zero = (name == "zeroed").then(|| self.zeroed(&ty)).flatten();
                let inside = zero.unwrap_or_else(|| self.blank(&ty));
                let ty = Ty::new("MaybeUninit", vec![ty]);
                Value::structure(ty, vec![("0".into(), inside)])
            }
            ("MaybeUninit", "new", [it]) => {
                let ty = Ty::new("MaybeUninit", vec![type_of(it)]);
                Value::structure(ty, vec![("0".into(), it.read())])
            }
            ("alloc", "alloc", [it]) | (_, "alloc" | "alloc_zeroed", [it])
                if layout_of(it).is_some() =>
            {
                let at = self.ask_memory(name == "alloc_zeroed");
                Value::pointer(at, raw(&Ty::new("u8", Vec::new())))
            }
            (_, "realloc", [it, _, _]) => {
                let (Value::Pointer(at, ty), Some(size)) = (it.read(), whole(2)) else {
                    return Ok(None);
                };
                Value::Pointer(self.ask_more(at, size), ty)
            }
            (_, "dealloc", [it, _]) => {
                if let Value::Pointer(at, _) = it.read() {
                    self.give_back(at);
                }
                Value::Unit
            }
            (_, "handle_alloc_error", _) => return stop(),
            ("Layout", _, _) => return self.layout_function(name, given, generic),
            (_, "__offset_of", [path]) => known(self.offset_of(generic, &super::text_of(path))),
            (_, "size_of", []) => known(self.size_of(generic)),
            (_, "align_of", []) => known(self.layout(generic).map(|it| it.align)),
            (_, "needs_drop", []) => Value::known(self.needs_drop(generic)),
            (_, "size_of_val", [it]) => known(self.takes(it).map(|it| it.0)),
            (_, "align_of_val", [it]) => known(self.takes(it).map(|it| it.1)),
            ("mem", "zeroed", []) | (_, "zeroed", []) => {
                let ty = if generic.is_any() { want } else { generic };
                self.zeroed(ty).unwrap_or(Value::Unknown)
            }
            (_, "transmute" | "transmute_copy", [it]) => {
                let read = self.typed(it.read(), generic)?;
                // To the same type, for another lifetime.
                if want.is_any() || type_of(&read) == *want.held() {
                    return Ok(Some(it.clone()));
                }
                let bytes = self.raw_bytes(&read);
                let made = bytes.and_then(|bytes| self.of_raw_bytes(&bytes, want.held()));
                made.unwrap_or_else(|| it.clone())
            }
            _ => return Ok(None),
        }))
    }

    fn zeroed(&mut self, ty: &Ty) -> Option<Value<'a>> {
        let size = self.size_of(ty)?;
        self.of_raw_bytes(&vec![0; size as usize], ty)
    }

    /// The size and the align of a value.
    fn takes(&mut self, value: &Value<'a>) -> Option<(i128, i128)> {
        let value = value.read();
        match &value {
            Value::Text(it) if it.ty == "str" => Some((it.len() as i128, 1)),
            Value::List(list) if list.kind != Kind::Vec => {
                let one = self.layout(&type_of(&list.get(0)?))?;
                Some((one.size * list.len() as i128, one.align))
            }
            _ => self.layout(&type_of(&value)).map(|it| (it.size, it.align)),
        }
    }

    fn layout_function(
        &mut self,
        name: &str,
        given: &[Value<'a>],
        generic: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let whole = |index: usize| given.get(index).and_then(|it| it.read().whole());
        // One of a type that nobody said is one of what a pointer to it adds.
        let one = |machine: &mut Self| {
            machine
                .layout(generic)
                .map_or((8, 8), |it| (it.size, it.align))
        };
        Ok(Some(match name {
            "new" => {
                let (size, align) = one(self);
                layout(size, align)
            }
            "array" => {
                let (size, align) = one(self);
                match whole(0).and_then(|it| it.checked_mul(size)) {
                    Some(size) if size <= i128::from(i64::MAX) => Value::good(layout(size, align)),
                    _ => layout_error(),
                }
            }
            "for_value" => match self.takes(&given[0]) {
                Some((size, align)) => layout(size, align),
                None => Value::Unknown,
            },
            "from_size_align" | "from_size_align_unchecked" => {
                let (Some(size), Some(align)) = (whole(0), whole(1)) else {
                    return Ok(Some(Value::Unknown));
                };
                let is_right = align > 0 && align.count_ones() == 1;
                match (name, is_right) {
                    ("from_size_align", true) => Value::good(layout(size, align)),
                    ("from_size_align", false) => layout_error(),
                    _ => layout(size, align),
                }
            }
            _ => return Ok(None),
        }))
    }

    pub fn layout_method(this: &Value<'a>, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
        let (size, align) = layout_of(this)?;
        Some(match (name, given) {
            ("size", []) => Value::size(size as usize),
            ("align", []) => Value::size(align as usize),
            ("pad_to_align", []) => layout(up_to(size, align), align),
            ("align_to", [it]) => Value::good(layout(size, align.max(it.whole()?))),
            ("extend", [other]) => {
                let (more, other) = layout_of(other)?;
                let at = up_to(size, other);
                let whole = layout(at + more, align.max(other));
                Value::good(Value::tuple([whole, Value::size(at as usize)]))
            }
            _ => return None,
        })
    }

    fn copy_at(&mut self, from: i128, to: i128, ty: &Ty, count: i128) {
        let step = self.step_of(from, ty);
        let all: Vec<_> = (0..count)
            .map(|index| self.take_at(from + step * index, ty))
            .collect();
        for (index, value) in all.into_iter().enumerate() {
            let old = self.store(to + step * index as i128, ty, value);
            self.never_drop(old);
        }
    }

    fn swap_at(&mut self, one: i128, other: i128, ty: &Ty, count: i128) {
        let step = self.step_of(one, ty);
        for index in 0..count {
            let (one, other) = (one + step * index, other + step * index);
            let (a, b) = (self.take_at(one, ty), self.take_at(other, ty));
            self.store(one, ty, b);
            self.store(other, ty, a);
        }
    }

    /// What was where something is written is not let go.
    fn never_drop(&mut self, old: Value<'a>) {
        if self.index.counts && !matches!(old, Value::Unknown) {
            self.kept.push(old);
        }
    }

    pub fn pointer_method(
        &mut self,
        this: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
        turbofish: &Ty,
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let Value::Pointer(at, own) = this.read() else {
            return Ok(None);
        };
        let ty = pointee(&own).clone();
        let is_raw = !own.is("NonNull");
        let whole = |index: usize| given.get(index).and_then(|it| it.read().whole());
        let same = |at: i128| Value::Pointer(at, own.clone());
        let moved = name.trim_start_matches("wrapping_");
        Ok(Some(match (moved, given) {
            ("is_null", []) => Value::Bool(at == 0),
            ("add" | "sub" | "offset", [_]) => {
                let Some(count) = whole(0) else {
                    return Ok(Some(Value::Unknown));
                };
                let by = self.step_of(at, &ty) * count;
                same(if moved == "sub" { at - by } else { at + by })
            }
            ("byte_add" | "byte_offset", [_]) => same(at + whole(0).unwrap_or(0)),
            ("byte_sub", [_]) => same(at - whole(0).unwrap_or(0)),
            ("offset_from" | "offset_from_unsigned" | "byte_offset_from", [other]) => {
                let Value::Pointer(other, _) = self.pointer_to(other, &own) else {
                    return Ok(Some(Value::Unknown));
                };
                let step = match name.starts_with("byte") {
                    true => 1,
                    false => self.step_of(at, &ty),
                };
                let count = (at - other).div_euclid(step);
                match name {
                    "offset_from_unsigned" => Value::size(count as usize),
                    _ => Value::Integer(count, crate::run::ty::Whole::Isize),
                }
            }
            ("cast", []) => {
                let to = match turbofish.is_any() {
                    true => pointee(want.held()),
                    false => turbofish,
                };
                let name = own.foreign().unwrap_or(POINTER);
                Value::pointer(at, Ty::new(name, vec![to.clone()]))
            }
            ("cast_mut" | "cast_const" | "clone" | "to_owned", []) => same(at),
            ("as_ptr", []) if ty.is(ARRAY) => Value::pointer(at, raw(ty.arg(0))),
            ("as_mut_ptr", []) => Value::pointer(at, raw(ty.arg(0))),
            ("as_ptr", []) => Value::pointer(at, raw(&ty)),
            ("addr" | "expose_provenance", []) => Value::size(at as usize),
            ("with_addr", [_]) => same(whole(0).unwrap_or(0)),
            ("map_addr", [by]) => {
                let at = self.call(by, vec![Value::size(at as usize)], &ANY)?;
                same(at.whole().unwrap_or(0))
            }
            ("is_aligned", []) => {
                let align = self.layout(&ty).map_or(1, |it| it.align);
                Value::Bool(at % align == 0)
            }
            ("len", []) if ty.is(ARRAY) => {
                let count = ty.arg(1).foreign().and_then(|it| it.parse().ok());
                Value::size(count.unwrap_or(0))
            }
            ("as_ref" | "as_mut" | "as_uninit_ref", []) if is_raw => {
                let there = (at != 0).then(|| self.load(at, &ty));
                Value::option(there)
            }
            ("as_ref" | "as_mut", []) => self.load(at, &ty),
            ("read" | "read_volatile" | "read_unaligned", []) => {
                if at == 0 {
                    return stop();
                }
                self.take_at(at, &ty)
            }
            ("write" | "write_volatile" | "write_unaligned", [value]) => {
                if at == 0 {
                    return stop();
                }
                let value = value.read();
                let old = self.store(at, &ty, value);
                self.never_drop(old);
                Value::Unit
            }
            ("write_bytes", [_, _]) => {
                let (byte, count) = (whole(0).unwrap_or(0), whole(1).unwrap_or(0));
                let step = self.step_of(at, &ty);
                for index in 0..count {
                    let bytes = vec![byte as u8; step as usize];
                    let value = self.of_raw_bytes(&bytes, &ty).unwrap_or(Value::Unknown);
                    self.store(at + step * index, &ty, value);
                }
                Value::Unit
            }
            ("replace", [value]) => {
                let old = self.load(at, &ty).read();
                let new = settle(value.read(), &old);
                self.store(at, &ty, new)
            }
            ("swap", [other]) => {
                if let Value::Pointer(other, _) = self.pointer_to(other, &own) {
                    self.swap_at(at, other, &ty, 1);
                }
                Value::Unit
            }
            ("copy_to" | "copy_to_nonoverlapping", [other, _]) => {
                if let Value::Pointer(other, _) = other.read() {
                    self.copy_at(at, other, &ty, whole(1).unwrap_or(0));
                }
                Value::Unit
            }
            ("copy_from" | "copy_from_nonoverlapping", [other, _]) => {
                if let Value::Pointer(other, _) = other.read() {
                    self.copy_at(other, at, &ty, whole(1).unwrap_or(0));
                }
                Value::Unit
            }
            ("drop_in_place", []) => {
                drop(self.take_at(at, &ty));
                Value::Unit
            }
            _ => return Ok(None),
        }))
    }

    /// The pointer that something gives to what it has.
    pub fn gives_pointer(
        &mut self,
        this: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Option<Value<'a>> {
        let read = this.read();
        match (&read, name, given) {
            (Value::List(list), "as_ptr" | "as_mut_ptr", []) => {
                let ty = list.get(0).map_or(ANY.clone(), |it| type_of(&it));
                let at = self.address_of(&read);
                // One without a name is still there until its statement ends.
                if !self.index.counts || !is_only(&read, usize::MAX) {
                    self.keep_room(at, read.clone());
                }
                Some(Value::pointer(at, raw(&ty)))
            }
            (Value::List(list), "as_ptr_range" | "as_mut_ptr_range", []) => {
                let ty = list.get(0).map_or(ANY.clone(), |it| type_of(&it));
                let at = self.address_of(&read);
                let end = at + self.step_of(at, &ty) * list.len() as i128;
                Some(Value::Range(Rc::new(crate::run::value::Range {
                    start: Some(Value::pointer(at, raw(&ty))),
                    end: Some(Value::pointer(end, raw(&ty))),
                    is_closed: false,
                })))
            }
            (Value::List(list), "set_len", [count]) => {
                let count = count.count()?;
                list.change(|all| all.resize_with(count, || Value::Unknown));
                Some(Value::Unit)
            }
            (Value::Cell(cell), "as_ptr" | "get_mut_ptr", []) | (Value::Cell(cell), "get", [])
                if name != "get" || cell.ty == "UnsafeCell" =>
            {
                let ty = type_of(&cell.value.borrow());
                let at = self.address_of(&Value::Place(Rc::new(Place::Slot(cell.value.clone()))));
                Some(Value::pointer(at, raw(&ty)))
            }
            (Value::Struct(it), _, _) if it.ty.is("MaybeUninit") => {
                let place = Value::Place(Rc::new(Place::Field(it.clone(), "0".into())));
                Some(match (name, given) {
                    ("write", [value]) => {
                        if let Some(old) = it.get("0") {
                            self.never_drop(old);
                        }
                        it.put("0", value.read());
                        place
                    }
                    ("assume_init_ref" | "assume_init_mut", []) => place,
                    ("assume_init", []) => it.get("0")?,
                    ("assume_init_read", []) => {
                        let at = self.address_of(&place);
                        self.take_at(at, it.ty.arg(0))
                    }
                    ("assume_init_drop", []) => {
                        it.put("0", Value::Unknown);
                        Value::Unit
                    }
                    ("as_ptr" | "as_mut_ptr", []) => {
                        let at = self.address_of(&read);
                        Value::pointer(at, raw(it.ty.arg(0)))
                    }
                    _ => return None,
                })
            }
            _ => None,
        }
    }

    /// `list.align_to::<T>()`: the same bytes, as many as fit of another type.
    pub fn seen_as(&mut self, list: &Value<'a>, count: usize, ty: &Ty) -> Option<Value<'a>> {
        let at = self.address_of(list);
        let own = self.step_of(at, &ANY);
        let size = self.size_of(ty)?.max(1);
        let whole = own * count as i128;
        let middle = self.slice_at(at, (whole / size) as usize, ty);
        let none = || Value::of_kind(Kind::View, []);
        (whole % size == 0).then(|| Value::tuple([none(), middle, none()]))
    }
}

fn known<'a>(size: Option<i128>) -> Value<'a> {
    size.map_or(Value::Unknown, |it| Value::size(it as usize))
}

fn is_the_same<'a>(one: &Value<'a>, other: &Value<'a>) -> bool {
    match (one, other) {
        (Value::Struct(a), Value::Struct(b)) => Rc::ptr_eq(a, b),
        (Value::Variant(a), Value::Variant(b)) => Rc::ptr_eq(a, b),
        (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b),
        (Value::Counted(a), Value::Counted(b)) => Rc::ptr_eq(a, b),
        (Value::Text(a), Value::Text(b)) => Rc::ptr_eq(&a.text, &b.text),
        _ => false,
    }
}
