//! Where the pointers lead.
//!
//! A pointer is a number, as in Rust: so it can be added to, compared, marked in its lowest bits
//! or mixed with another one. Each thing that someone has a pointer to gets a room of its own,
//! very far from the others, and the number says which room it is and how many bytes into it.

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet, HashMap},
    rc::{Rc, Weak},
};

use super::{
    call::type_of,
    eval::Machine,
    ty::{ANY, ARRAY, POINTER, SLICE, TUPLE, Ty, Whole},
    value::{Kind, List, Place, Shared, Struct, Value, item, shared},
};

/// How far a room is from the next one.
const FAR: u32 = 32;

/// What nobody knows the size of takes as much as a pointer.
const USUAL: i128 = 8;

#[derive(Default)]
pub struct Memory<'a> {
    rooms: Vec<Room<'a>>,
    /// The rooms by what is in them.
    known: HashMap<*const (), usize>,
}

struct Room<'a> {
    what: What<'a>,
    /// What only a pointer has, until someone takes it back.
    kept: Option<Value<'a>>,
}

enum What<'a> {
    /// A name, and the `struct` that was there, which can go somewhere else with its pointers.
    Slot(Weak<RefCell<Value<'a>>>, Weak<Struct<'a>>),
    /// With what each one takes, once it is known.
    List(Weak<List<'a>>, Cell<Option<i128>>),
    Counted(Weak<Value<'a>>),
    Place(Rc<Place<'a>>),
    /// What the code asked for, by how far each thing is.
    Block(Rc<Block<'a>>),
}

pub struct Block<'a> {
    all: RefCell<BTreeMap<i128, Shared<Value<'a>>>>,
    is_zero: bool,
    step: Cell<Option<i128>>,
}

/// What is at a pointer.
pub enum There<'a> {
    Value(Value<'a>),
    /// Only a part of something, or more than one, as bytes.
    Bytes,
    Nothing,
}

/// What a pointer leads to, by its type.
pub fn pointee(ty: &Ty) -> &Ty {
    match ty.foreign() {
        Some(POINTER | "NonNull" | "AtomicPtr") => ty.arg(0),
        _ => &ANY,
    }
}

fn key_of(value: &Value) -> Option<*const ()> {
    Some(match value {
        Value::Struct(it) => Rc::as_ptr(it).cast(),
        Value::List(it) => Rc::as_ptr(it).cast(),
        Value::Counted(it) => Rc::as_ptr(it).cast(),
        _ => return None,
    })
}

impl<'a> Room<'a> {
    /// What is there, or where it is.
    fn whole(&self) -> Option<Value<'a>> {
        match &self.what {
            What::Slot(slot, inside) => {
                let slot = slot.upgrade();
                let slot = slot.filter(|it| !matches!(*it.borrow(), Value::Unknown));
                match (slot, inside.upgrade()) {
                    (Some(slot), _) => Some(Value::Place(Rc::new(Place::Slot(slot)))),
                    (None, Some(inside)) => Some(Value::Struct(inside)),
                    // It has nothing yet.
                    (None, None) => {
                        let Some(Value::Place(place)) = &self.kept else {
                            return None;
                        };
                        Some(Value::Place(place.clone()))
                    }
                }
            }
            What::List(list, _) => list.upgrade().map(Value::List),
            What::Counted(it) => it.upgrade().map(|it| (*it).clone()),
            What::Place(place) => Some(Value::Place(place.clone())),
            What::Block(_) => None,
        }
    }

    fn step(&self) -> Option<&Cell<Option<i128>>> {
        match &self.what {
            What::List(_, step) => Some(step),
            What::Block(block) => Some(&block.step),
            _ => None,
        }
    }
}

impl<'a> Machine<'a> {
    fn room(&self, at: i128) -> Option<(&Room<'a>, i128)> {
        let index = usize::try_from((at >> FAR) - 1).ok()?;
        let room = self.memory.rooms.get(index)?;
        Some((room, at & ((1 << FAR) - 1)))
    }

    fn new_room(&mut self, what: What<'a>, keys: &[Option<*const ()>]) -> i128 {
        self.memory.rooms.push(Room { what, kept: None });
        let index = self.memory.rooms.len();
        for key in keys.iter().flatten() {
            self.memory.known.insert(*key, index);
        }
        (index as i128) << FAR
    }

    /// The room of something that already had one. Its number could be the one of something that
    /// is not there any more.
    fn known_room(&self, key: *const ()) -> Option<i128> {
        let index = *self.memory.known.get(&key)?;
        let is_it = match &self.memory.rooms.get(index - 1)?.what {
            What::Slot(slot, inside) => {
                let slot = slot
                    .upgrade()
                    .is_some_and(|it| Rc::as_ptr(&it).cast() == key);
                slot || inside
                    .upgrade()
                    .is_some_and(|it| Rc::as_ptr(&it).cast() == key)
            }
            What::List(it, _) => it.strong_count() > 0,
            What::Counted(it) => it.strong_count() > 0,
            What::Place(_) | What::Block(_) => false,
        };
        is_it.then_some((index as i128) << FAR)
    }

    fn where_is(&mut self, key: *const ()) -> Option<i128> {
        self.in_block(key).or_else(|| self.known_room(key))
    }

    /// Where something is, when it is in memory that the code asked for: there it has no room of
    /// its own.
    fn in_block(&mut self, key: *const ()) -> Option<i128> {
        let rooms = self.memory.rooms.iter().enumerate();
        let blocks: Vec<_> = rooms
            .filter_map(|(index, room)| match &room.what {
                What::Block(block) => Some((index, block.clone())),
                _ => None,
            })
            .collect();
        for (index, block) in blocks {
            let all = block.all.borrow().clone();
            for (at, slot) in all {
                let inside = slot.borrow().clone();
                let is_it = Rc::as_ptr(&slot).cast() == key;
                let more = match is_it {
                    true => Some(0),
                    false => self.part_at(&inside, key),
                };
                if let Some(more) = more {
                    return Some(((index as i128 + 1) << FAR) + at + more);
                }
            }
        }
        None
    }

    /// How far into a value another of its parts is.
    fn part_at(&mut self, whole: &Value<'a>, key: *const ()) -> Option<i128> {
        if key_of(whole) == Some(key) {
            return Some(0);
        }
        match whole {
            Value::Struct(it) => {
                let holds = |it: &Value| matches!(it, Value::Struct(_) | Value::List(_));
                let parts: Vec<_> = it
                    .fields
                    .borrow()
                    .iter()
                    .filter(|it| holds(&it.1))
                    .cloned()
                    .collect();
                parts.into_iter().find_map(|(name, part)| {
                    let more = self.part_at(&part, key)?;
                    Some(self.field_at(&it.ty, &name)? + more)
                })
            }
            Value::List(list) if list.kind == Kind::Array => {
                let all = list.all();
                let step = self.size_of(&type_of(all.first()?))?;
                let mut all = (0..).zip(all);
                all.find_map(|(index, it)| Some(step * index + self.part_at(&it, key)?))
            }
            _ => None,
        }
    }

    /// Whether a pointer leads to memory that the code asked for.
    pub fn is_asked(&self, at: i128) -> bool {
        self.room(at)
            .is_some_and(|it| matches!(it.0.what, What::Block(_)))
    }

    /// Where a field is, of what is at a pointer, and its type.
    pub fn field_from(&mut self, at: i128, ty: &Ty, name: &str) -> Option<(i128, Ty)> {
        let fields = self.fields_at(ty)?;
        let field = fields.into_iter().find(|it| it.0 == name)?;
        Some((at + field.2, field.1))
    }

    /// Memory that the code asks for.
    pub fn ask_memory(&mut self, is_zero: bool) -> i128 {
        let block = Block {
            all: RefCell::default(),
            is_zero,
            step: Cell::new(None),
        };
        self.new_room(What::Block(Rc::new(block)), &[])
    }

    /// The same, but with what there was in the old one.
    pub fn ask_more(&mut self, old: i128, size: i128) -> i128 {
        let new = self.ask_memory(false);
        if let (
            Some((
                Room {
                    what: What::Block(from),
                    ..
                },
                _,
            )),
            Some((room, _)),
        ) = (self.room(old), self.room(new))
            && let What::Block(to) = &room.what
        {
            let mut all = from.all.take();
            all.retain(|at, _| *at < size);
            to.all.replace(all);
            to.step.set(from.step.get());
        }
        new
    }

    /// Gives the memory back. What was still there is never let go.
    pub fn give_back(&mut self, at: i128) {
        let Some((room, _)) = self.room(at) else {
            return;
        };
        let mut left = Vec::new();
        if let What::Block(block) = &room.what {
            left.extend(block.all.take().into_values().map(|it| it.take_out()));
        }
        self.kept.extend(left);
        self.release(at);
    }

    /// Something that only a pointer has from now on.
    pub fn put_away(&mut self, value: Value<'a>) -> i128 {
        if let Value::List(_) = &value {
            let at = self.address_of(&value);
            self.keep_room(at, value);
            return at;
        }
        let key = key_of(&value).filter(|_| matches!(value, Value::Struct(_)));
        if let Some(at) = key.and_then(|it| self.known_room(it)) {
            let slot = shared(value.clone());
            let index = (at >> FAR) as usize - 1;
            let inside = match &value {
                Value::Struct(it) => Rc::downgrade(it),
                _ => Weak::new(),
            };
            self.memory.rooms[index].what = What::Slot(Rc::downgrade(&slot), inside);
            self.keep_room(at, Value::Place(Rc::new(Place::Slot(slot))));
            return at;
        }
        let place = Value::Place(Rc::new(Place::Slot(shared(value))));
        let at = self.address_of(&place);
        self.keep_room(at, place);
        at
    }

    pub fn keep_room(&mut self, at: i128, value: Value<'a>) {
        if let Some(room) = self.memory.rooms.get_mut((at >> FAR) as usize - 1) {
            room.kept = Some(value);
        }
    }

    pub fn release(&mut self, at: i128) -> Option<Value<'a>> {
        let index = usize::try_from((at >> FAR) - 1).ok()?;
        self.memory.rooms.get_mut(index)?.kept.take()
    }

    /// The number of the pointer to a value, or to where it is.
    pub fn address_of(&mut self, value: &Value<'a>) -> i128 {
        match value {
            Value::Pointer(..) | Value::Unknown => {}
            Value::Place(place) => return self.address_of_place(place),
            Value::Struct(it) => {
                let key = key_of(value);
                if let Some(at) = key.and_then(|it| self.where_is(it)) {
                    return at;
                }
                return self.new_room(What::Slot(Weak::new(), Rc::downgrade(it)), &[key]);
            }
            Value::List(list) => {
                let key = key_of(value);
                if list.kind == Kind::View {
                    if let first @ Value::Place(_) = item(list, 0)
                        && !list.is_empty()
                    {
                        return self.address_of(&first);
                    }
                    return USUAL;
                }
                if let Some(at) = key.and_then(|it| self.where_is(it)) {
                    return at;
                }
                let ty = list.get(0).map_or(ANY.clone(), |it| type_of(&it));
                let step = Cell::new(self.size_of(&ty));
                return self.new_room(What::List(Rc::downgrade(list), step), &[key]);
            }
            Value::Counted(it) => {
                if let inside @ Value::Struct(_) = &**it {
                    return self.address_of(inside);
                }
                let key = key_of(value);
                if let Some(at) = key.and_then(|it| self.known_room(it)) {
                    return at;
                }
                return self.new_room(What::Counted(Rc::downgrade(it)), &[key]);
            }
            _ => {}
        }
        // A copy, that nobody else has.
        let place = Value::Place(Rc::new(Place::Slot(shared(value.clone()))));
        let at = self.address_of(&place);
        self.keep_room(at, place);
        at
    }

    fn address_of_place(&mut self, place: &Rc<Place<'a>>) -> i128 {
        match &**place {
            Place::Slot(slot) | Place::Guard(slot, _) => {
                let inside = slot.borrow().clone();
                match &inside {
                    Value::Place(_) => return self.address_of(&inside),
                    Value::List(list) if matches!(list.kind, Kind::Array | Kind::View) => {
                        return self.address_of(&inside);
                    }
                    _ => {}
                }
                let key: *const () = Rc::as_ptr(slot).cast();
                let mut keys = vec![Some(key)];
                let mut weak = Weak::new();
                if let Value::Struct(it) = &inside {
                    if let Some(at) = key_of(&inside).and_then(|it| self.where_is(it)) {
                        return at;
                    }
                    keys.push(key_of(&inside));
                    weak = Rc::downgrade(it);
                }
                match self.where_is(key) {
                    Some(at) => at,
                    None => self.new_room(What::Slot(Rc::downgrade(slot), weak), &keys),
                }
            }
            Place::Item(list, index) => {
                if let Some(inside @ Value::Place(_)) = list.get(*index) {
                    return self.address_of(&inside);
                }
                let start = self.address_of(&Value::List(list.clone()));
                let step = self.step_of(start, &ANY);
                start + step * *index as i128
            }
            Place::Text(..) => self.other_place(place),
            Place::Field(it, name) => {
                let whole = Value::Struct(it.clone());
                if let Some(at) = self.field_at(&it.ty, name) {
                    return self.address_of(&whole) + at;
                }
                self.other_place(place)
            }
            Place::Part(whole, index) => {
                let ty = type_of(&whole.read());
                if let Some(at) = self.field_at(&ty, &index.to_string()) {
                    return self.address_of_place(whole) + at;
                }
                self.other_place(place)
            }
            Place::Entry(..) => self.other_place(place),
        }
    }

    fn field_at(&mut self, ty: &Ty, name: &str) -> Option<i128> {
        if ty.is("MaybeUninit") {
            return Some(0);
        }
        let fields = self.fields_at(ty)?;
        fields.into_iter().find(|it| it.0 == name).map(|it| it.2)
    }

    fn other_place(&mut self, place: &Rc<Place<'a>>) -> i128 {
        let same = |it: &Room<'a>| match &it.what {
            What::Place(other) => is_same(place, other),
            _ => false,
        };
        match self.memory.rooms.iter().position(same) {
            Some(index) => (index as i128 + 1) << FAR,
            None => self.new_room(What::Place(place.clone()), &[]),
        }
    }

    /// What `add(1)` adds.
    pub fn step_of(&mut self, at: i128, ty: &Ty) -> i128 {
        let known = match layout_is_known(ty) {
            true => self.size_of(ty),
            false => None,
        };
        let Some(step) = self.room(at).and_then(|it| it.0.step()) else {
            return known.unwrap_or(USUAL).max(1);
        };
        // The bytes that `alloc` gives are not of anything yet.
        if step.get().is_none() && !ty.is("u8") && known.is_some() {
            step.set(known);
        }
        known.or(step.get()).unwrap_or(USUAL).max(1)
    }

    /// What is where a pointer leads, when it is one whole thing.
    pub fn there(&mut self, at: i128, ty: &Ty) -> There<'a> {
        let step = self.step_of(at, ty);
        let Some((room, offset)) = self.room(at) else {
            return There::Nothing;
        };
        if let What::Block(block) = &room.what {
            let block = block.clone();
            return self.there_in(&block, offset, ty);
        }
        let Some(whole) = room.whole() else {
            return There::Nothing;
        };
        let list_step = match &room.what {
            What::List(_, it) => Some(it.get().unwrap_or(step).max(1)),
            _ => None,
        };
        self.inside(whole, None, offset, ty, list_step)
            .unwrap_or(There::Bytes)
    }

    fn there_in(&mut self, block: &Rc<Block<'a>>, offset: i128, ty: &Ty) -> There<'a> {
        let place = |slot: &Shared<Value<'a>>| Value::Place(Rc::new(Place::Slot(slot.clone())));
        let before = {
            let all = block.all.borrow();
            let mut all = all.range(..=offset);
            all.next_back().map(|(at, slot)| (*at, slot.clone()))
        };
        if let Some(slot) = self.seen_again(block, offset, ty) {
            return There::Value(place(&slot));
        }
        if let Some((at, slot)) = before {
            let is_blank = matches!(*slot.borrow(), Value::Unknown);
            let inside = slot.borrow().clone();
            let own = type_of(&inside);
            if at == offset && (is_blank || is_seen_as(&own, ty)) {
                return There::Value(place(&slot));
            }
            let size = self.size_of(&own).unwrap_or(USUAL);
            if !is_blank && offset < at + size {
                let whole = place(&slot);
                return self
                    .inside(whole, None, offset - at, ty, None)
                    .unwrap_or(There::Bytes);
            }
        }
        if block.is_zero {
            // More than one of what there is goes as bytes.
            let size = self.size_of(ty).unwrap_or(USUAL);
            if block.all.borrow().range(offset..offset + size).count() > 0 {
                return There::Bytes;
            }
        }
        let blank = match block.is_zero {
            true => {
                let size = self.size_of(ty).unwrap_or(0);
                let zero = self.of_raw_bytes(&vec![0; size as usize], ty);
                zero.unwrap_or(Value::Unknown)
            }
            false => self.blank(ty),
        };
        let slot = shared(blank);
        block.all.borrow_mut().insert(offset, slot.clone());
        There::Value(place(&slot))
    }

    /// What there is in a part of a block, when it is asked as only one thing: from then on it is.
    /// What was there only in part becomes its own parts.
    fn seen_again(
        &mut self,
        block: &Rc<Block<'a>>,
        offset: i128,
        ty: &Ty,
    ) -> Option<Shared<Value<'a>>> {
        let end = offset + self.size_of(ty).filter(|it| *it > 0)?;
        let there = self.over(block, offset, end);
        match &there[..] {
            [] => return None,
            // It is that one, or a part of it.
            [(at, _, to)] if *at <= offset && *to >= end => {
                let is_whole = *at == offset && *to == end;
                let own = block.all.borrow().get(at).map(|it| type_of(&it.borrow()))?;
                if (is_whole && is_seen_as(&own, ty)) || !layout_is_known(ty) {
                    return None;
                }
                // What changes there has to be in the memory, and not in a copy.
                let slot = block.all.borrow().get(at).cloned()?;
                let whole = Value::Place(Rc::new(Place::Slot(slot)));
                let part = self.inside(whole, None, offset - at, ty, None);
                if matches!(part, Some(There::Value(_))) {
                    return None;
                }
            }
            _ => {}
        }
        let is_split = self.split(block, offset, end);
        let mut used = BTreeSet::new();
        let slot = shared(self.gather(block, offset, ty, &mut used));
        // What can't be bytes goes on being what it was, and this is only how it is seen.
        if !is_split {
            return Some(slot);
        }
        self.clear(block, offset, end, &used);
        block.all.borrow_mut().insert(offset, slot.clone());
        Some(slot)
    }

    /// What there is from a place to another, and where each one ends.
    fn over(&mut self, block: &Block<'a>, start: i128, end: i128) -> Vec<(i128, Value<'a>, i128)> {
        let all: Vec<_> = {
            let all = block.all.borrow();
            let all = all.range(..end);
            all.map(|(at, slot)| (*at, slot.borrow().clone()))
                .filter(|it| !matches!(it.1, Value::Unknown))
                .collect()
        };
        let mut over = Vec::new();
        for (at, value) in all {
            let to = at + self.size_of(&type_of(&value)).unwrap_or(USUAL);
            if to > start {
                over.push((at, value, to));
            }
        }
        over
    }

    /// Takes what there is out of a part of a block. It is never let go, but what is now a part of
    /// something else is there.
    fn clear(&mut self, block: &Block<'a>, start: i128, end: i128, used: &BTreeSet<i128>) {
        let mut left = Vec::new();
        block.all.borrow_mut().retain(|at, slot| {
            let is_out = !(start..end).contains(at);
            if !is_out && !used.contains(at) {
                // Who is already looking at it goes on seeing what it was.
                left.push(slot.borrow().clone());
            }
            is_out
        });
        self.kept.extend(left);
    }

    /// Makes nothing be only in part between two places. It says if it could.
    fn split(&mut self, block: &Block<'a>, start: i128, end: i128) -> bool {
        let mut all = Vec::new();
        for (at, value, to) in self.over(block, start, end) {
            let is_inside = at >= start && to <= end;
            if is_inside {
                continue;
            }
            let mut parts = Vec::new();
            if self
                .parts_of(&value, at, (start, end), &mut parts)
                .is_none()
            {
                return false;
            }
            all.push((at, parts));
        }
        for (at, parts) in all {
            let old = block.all.borrow_mut().remove(&at);
            self.kept.extend(old.map(|it| it.borrow().clone()));
            let parts = parts.into_iter().map(|(at, it)| (at, shared(it)));
            block.all.borrow_mut().extend(parts);
        }
        true
    }

    fn parts_of(
        &mut self,
        value: &Value<'a>,
        at: i128,
        (start, end): (i128, i128),
        parts: &mut Vec<(i128, Value<'a>)>,
    ) -> Option<()> {
        let ty = type_of(value);
        let to = at + self.size_of(&ty)?;
        if to <= start || at >= end || (at >= start && to <= end) {
            parts.push((at, value.clone()));
            return Some(());
        }
        let inside: Vec<_> = match value {
            Value::Struct(it) if !it.ty.is("MaybeUninit") && !self.is_union(&it.ty) => {
                let fields = self.fields_at(&it.ty)?.into_iter();
                fields
                    .filter_map(|(name, _, more)| Some((more, it.get(&name)?)))
                    .collect()
            }
            Value::Tuple(all) => {
                let fields = self.fields_at(&ty)?.into_iter().zip(all.iter());
                fields.map(|(field, it)| (field.2, it.clone())).collect()
            }
            Value::List(list) => {
                let all = list.all();
                let step = self.size_of(&type_of(all.first()?))?;
                (0..).map(|it| it * step).zip(all).collect()
            }
            _ => {
                let bytes = self.raw_bytes(value)?.into_iter();
                let bytes = bytes.map(|it| Value::Integer(it.into(), Whole::U8));
                parts.extend((at..).zip(bytes));
                return Some(());
            }
        };
        for (more, value) in inside {
            self.parts_of(&value.read(), at + more, (start, end), parts)?;
        }
        Some(())
    }

    /// What there is in a part of a block, as a type.
    fn gather(
        &mut self,
        block: &Block<'a>,
        offset: i128,
        ty: &Ty,
        used: &mut BTreeSet<i128>,
    ) -> Value<'a> {
        let there = block.all.borrow().get(&offset).cloned();
        if let Some(there) = there {
            let value = there.borrow().clone();
            if !matches!(value, Value::Unknown) && is_seen_as(&type_of(&value), ty) {
                used.insert(offset);
                return value;
            }
        }
        match ty.foreign() {
            Some(ARRAY) => {
                let count = ty.arg(1).foreign().and_then(|it| it.parse().ok());
                if let (Some(count), Some(step)) = (count, self.size_of(ty.arg(0))) {
                    let all = (0..count)
                        .map(|it: i128| self.gather(block, offset + step * it, ty.arg(0), used));
                    let all: Vec<_> = all.collect();
                    return Value::of_kind(Kind::Array, all);
                }
            }
            Some("MaybeUninit") => {
                let inside = self.gather(block, offset, ty.arg(0), used);
                return Value::structure(ty.clone(), vec![("0".into(), inside)]);
            }
            Some(name @ ("Cell" | "UnsafeCell" | "RefCell")) => {
                if let Some(name) = super::native::cell_of(name) {
                    return Value::cell(name, self.gather(block, offset, ty.arg(0), used));
                }
            }
            Some(TUPLE) if !ty.args.is_empty() => {
                if let Some(fields) = self.fields_at(ty) {
                    let all = fields.into_iter();
                    let all = all.map(|(_, ty, at)| self.gather(block, offset + at, &ty, used));
                    let all: Vec<_> = all.collect();
                    return Value::tuple(all);
                }
            }
            None if self.index.structure(&ty.name).is_some() && !self.is_union(ty) => {
                if let Some(fields) = self.fields_at(ty) {
                    let mut all = Vec::new();
                    for (name, ty, at) in fields {
                        all.push((name, self.gather(block, offset + at, &ty, used)));
                    }
                    return self.watched(Value::structure(ty.clone(), all));
                }
            }
            _ => {}
        }
        let Some(size) = self.size_of(ty) else {
            return Value::Unknown;
        };
        if !block.is_zero && self.over(block, offset, offset + size).is_empty() {
            return self.blank(ty);
        }
        let bytes = self.block_bytes(block, offset, size);
        let made = bytes.and_then(|it| self.of_raw_bytes(&it, ty));
        made.unwrap_or(Value::Unknown)
    }

    /// The part of something that is so many bytes into it.
    fn inside(
        &mut self,
        whole: Value<'a>,
        of: Option<&Ty>,
        offset: i128,
        ty: &Ty,
        step: Option<i128>,
    ) -> Option<There<'a>> {
        let mut read = whole.read();
        if let (Value::Unknown, Some(of), Value::Place(place)) = (&read, of, &whole)
            && offset >= 0
            && !is_seen_as(of, ty)
        {
            let blank = self.blank(of);
            place.write(blank);
            read = whole.read();
        }
        if let Value::List(list) = &read
            && (matches!(list.kind, Kind::Array | Kind::View) || step.is_some())
        {
            let own = list.get(0).map_or(ANY.clone(), |it| type_of(&it));
            let step = match step.or_else(|| self.size_of(&own)) {
                Some(step) => step.max(1),
                None => self.size_of(ty).unwrap_or(USUAL).max(1),
            };
            let index = usize::try_from(offset.div_euclid(step)).ok()?;
            let left = offset.rem_euclid(step);
            let is_many = ty.is(ARRAY) || ty.is(SLICE);
            if is_many && left == 0 && is_seen_as(&own, ty.arg(0)) {
                let count = ty.arg(1).foreign().and_then(|it| it.parse().ok());
                let count = count.unwrap_or(list.len().saturating_sub(index));
                if index == 0 && count == list.len() {
                    return Some(There::Value(whole));
                }
                self.fill_to(list, index + count);
                let all = (index..index + count).map(|it| item(list, it));
                return Some(There::Value(Value::of_kind(Kind::View, all)));
            }
            if index >= list.len() && left == 0 && list.kind == Kind::Vec {
                self.fill_to(list, index + 1);
            }
            if index >= list.len() {
                return Some(There::Nothing);
            }
            let known = list.get(index).unwrap_or(Value::Unknown);
            if left == 0 && matches!(known, Value::Unknown) {
                return Some(There::Value(item(list, index)));
            }
            return self.inside(item(list, index), None, left, ty, None);
        }
        let own = match of {
            Some(of) if matches!(read, Value::Unknown) => of.clone(),
            _ => type_of(&read),
        };
        if offset == 0 && (is_seen_as(&own, ty) || matches!(read, Value::Unknown)) {
            return Some(There::Value(whole));
        }
        if let Value::Struct(it) = &read
            && it.ty.is("MaybeUninit")
        {
            let place = Value::Place(Rc::new(Place::Field(it.clone(), "0".into())));
            let of = it.ty.arg(0).clone();
            return self.inside(place, Some(&of), offset, ty, None);
        }
        if let Value::Cell(it) = &read {
            let place = Value::Place(Rc::new(Place::Slot(it.value.clone())));
            return self.inside(place, None, offset, ty, None);
        }
        let same_size = match offset {
            0 if own.foreign().is_none() => false,
            0 => layout_is_known(&own) && self.size_of(&own).is_none(),
            _ => false,
        };
        if same_size {
            return Some(There::Value(whole));
        }
        if self.is_union(&own) {
            let Value::Struct(it) = &read else {
                return None;
            };
            let mut fields = self.fields_at(&own)?.into_iter();
            let (name, ..) = fields.find(|of| offset == 0 && is_seen_as(&of.1, ty))?;
            self.see_as(it, &name);
            it.get(&name)?;
            let place = Place::Field(it.clone(), name);
            return Some(There::Value(Value::Place(Rc::new(place))));
        }
        let fields = self.fields_at(&own)?;
        for (index, (name, of, at)) in fields.into_iter().enumerate() {
            let size = self.size_of(&of)?;
            if size == 0 || !(at..at + size).contains(&offset) {
                continue;
            }
            let place = match &read {
                Value::Struct(it) => match it.get(&name) {
                    Some(inside @ Value::Place(_)) => inside,
                    _ => Value::Place(Rc::new(Place::Field(it.clone(), name))),
                },
                _ => whole.place_of(index)?,
            };
            return self.inside(place, Some(&of), offset - at, ty, None);
        }
        None
    }

    fn fill_to(&self, list: &Rc<List<'a>>, count: usize) {
        if list.kind == Kind::Vec && count < 1 << 20 {
            list.change(|all| {
                if all.len() < count {
                    all.resize_with(count, || Value::Unknown);
                }
            });
        }
    }

    fn block_bytes(&mut self, block: &Block<'a>, offset: i128, count: i128) -> Option<Vec<u8>> {
        let mut bytes = vec![0; count as usize];
        let all: Vec<_> = block.all.borrow().clone().into_iter().collect();
        for (at, slot) in all.into_iter().take_while(|it| it.0 < offset + count) {
            let value = slot.borrow().clone();
            if matches!(value, Value::Unknown) {
                continue;
            }
            for (index, byte) in self.raw_bytes(&value)?.into_iter().enumerate() {
                let to = usize::try_from(at + index as i128 - offset).ok();
                if let Some(to) = to.and_then(|it| bytes.get_mut(it)) {
                    *to = byte;
                }
            }
        }
        Some(bytes)
    }

    /// The bytes from a pointer on.
    fn bytes_at(&mut self, at: i128, count: i128) -> Option<Vec<u8>> {
        let (room, offset) = self.room(at)?;
        if let What::Block(block) = &room.what {
            let block = block.clone();
            return self.block_bytes(&block, offset, count);
        }
        let whole = room.whole()?;
        let bytes = self.raw_bytes(&whole)?;
        let start = usize::try_from(offset).ok()?;
        Some(bytes.get(start..start + count as usize)?.to_vec())
    }

    /// What a pointer has, or where it is.
    pub fn load(&mut self, at: i128, ty: &Ty) -> Value<'a> {
        match self.there(at, ty) {
            There::Value(value) => value,
            There::Nothing => Value::Unknown,
            There::Bytes => {
                let bytes = self.size_of(ty).and_then(|size| self.bytes_at(at, size));
                let value = bytes.and_then(|bytes| self.of_raw_bytes(&bytes, ty));
                value.unwrap_or(Value::Unknown)
            }
        }
    }

    /// Moves what a pointer has out of there.
    pub fn take_at(&mut self, at: i128, ty: &Ty) -> Value<'a> {
        let there = self.load(at, ty);
        let value = there.read();
        if self.index.counts && !self.is_copied(&value) && super::gone::is_only(&value, 2) {
            match &there {
                Value::Place(place) => place.write(Value::Unknown),
                Value::Struct(it) => return self.out_of(it),
                _ => {}
            }
            return value;
        }
        self.moved(&value)
    }

    /// The fields of a `struct` in another one, when only what it was is known.
    fn out_of(&self, it: &Struct<'a>) -> Value<'a> {
        self.watched(Value::structure(it.ty.clone(), it.fields.take()))
    }

    /// Writes where a pointer leads, without letting go what was there. It gives that.
    pub fn store(&mut self, at: i128, ty: &Ty, value: Value<'a>) -> Value<'a> {
        let ty = match layout_is_known(ty) {
            true => ty.clone(),
            false => type_of(&value),
        };
        let value = self.typed(value.clone(), &ty).unwrap_or(value);
        // Something else can be written where another thing was.
        let block = match self.room(at) {
            Some((
                Room {
                    what: What::Block(block),
                    ..
                },
                offset,
            )) => Some((block.clone(), offset)),
            _ => None,
        };
        if let Some((block, offset)) = block {
            let new = self.size_of(&ty).unwrap_or(USUAL);
            let there = self.over(&block, offset, offset + new);
            let is_inside = match &there[..] {
                [] => true,
                [(at, old, to)] if *at <= offset && *to >= offset + new => {
                    let is_whole = *at == offset && *to == offset + new;
                    match is_whole {
                        true => is_seen_as(&type_of(old), &ty),
                        // What is not bytes can't be written in a part of something else.
                        false => {
                            let place = Value::Place(Rc::new(Place::Slot(shared(old.clone()))));
                            let inside = self.inside(place, None, offset - at, &ty, None);
                            matches!(inside, Some(There::Value(_)))
                                || self.raw_bytes(&value).is_some()
                        }
                    }
                }
                _ => false,
            };
            if new > 0 && !is_inside {
                self.split(&block, offset, offset + new);
                self.clear(&block, offset, offset + new, &BTreeSet::new());
            }
        }
        match self.there(at, &ty) {
            There::Value(Value::Place(place)) => {
                let old = place.read();
                place.write(super::eval::settle(value.read(), &old));
                old
            }
            There::Value(Value::Struct(it)) => {
                let old = self.out_of(&it);
                if let Value::Struct(new) = value.read() {
                    let fields = new.fields.borrow().clone();
                    it.fields.replace(fields);
                }
                old
            }
            There::Value(Value::List(list)) => {
                let old = Value::of_kind(Kind::Array, list.all());
                if let Value::List(new) = value.read() {
                    list.put_all(new.all());
                }
                old
            }
            There::Value(_) | There::Nothing => Value::Unknown,
            There::Bytes => {
                if let Some(bytes) = self.raw_bytes(&value) {
                    self.store_bytes(at, &bytes);
                }
                Value::Unknown
            }
        }
    }

    /// Changes some of the bytes of the whole thing that is there.
    fn store_bytes(&mut self, at: i128, bytes: &[u8]) -> Option<()> {
        let (room, offset) = self.room(at)?;
        let start = at - offset;
        let (value, from) = match &room.what {
            What::Block(block) => {
                let all = block.all.borrow();
                let (from, slot) = all.range(..=offset).next_back()?;
                (Value::Place(Rc::new(Place::Slot(slot.clone()))), *from)
            }
            _ => (room.whole()?, 0),
        };
        let read = value.read();
        let mut ty = type_of(&read);
        if let Value::List(list) = &read {
            ty = Ty::new(ARRAY, vec![ty.arg(0).clone(), length(list.len())]);
        }
        let mut whole = self.raw_bytes(&read)?;
        let to = usize::try_from(offset - from).ok()?;
        let count = bytes.len().min(whole.len().checked_sub(to)?);
        whole[to..to + count].copy_from_slice(&bytes[..count]);
        let new = self.of_raw_bytes(&whole, &ty)?;
        match (&value, &read, &new) {
            (_, Value::List(list), Value::List(new)) => list.put_all(new.all()),
            (Value::Place(place), ..) => place.write(new),
            (_, Value::Struct(it), Value::Struct(new)) => {
                let fields = new.fields.borrow().clone();
                it.fields.replace(fields);
            }
            _ => return None,
        }
        match bytes.get(count..) {
            Some(rest) if !rest.is_empty() => {
                self.store_bytes(start + offset + count as i128, rest)
            }
            _ => Some(()),
        }
    }

    /// Some of them, one after the other, as a slice.
    pub fn slice_at(&mut self, at: i128, count: usize, ty: &Ty) -> Value<'a> {
        if count == 0 {
            return Value::of_kind(Kind::View, []);
        }
        let step = self.step_of(at, ty);
        let mut all = Vec::new();
        for index in 0..count {
            all.push(self.load(at + step * index as i128, ty));
        }
        match all.iter().all(|it| matches!(it, Value::Place(_))) {
            true => Value::of_kind(Kind::View, all),
            false => Value::of_kind(Kind::Array, all.iter().map(Value::read)),
        }
    }

    /// The `Rc` whose value is at a pointer.
    pub fn counted_at(&self, at: i128) -> Option<Value<'a>> {
        match self.room(at)? {
            (
                Room {
                    kept: Some(it @ Value::Counted(_)),
                    ..
                },
                0,
            ) => Some(it.clone()),
            (
                Room {
                    what: What::Counted(it),
                    ..
                },
                0,
            ) => it.upgrade().map(Value::Counted),
            _ => None,
        }
    }
}

pub fn length(count: usize) -> Ty {
    Ty::new(&count.to_string(), Vec::new())
}

trait TakeOut<'a> {
    fn take_out(&self) -> Value<'a>;
}

impl<'a> TakeOut<'a> for Shared<Value<'a>> {
    fn take_out(&self) -> Value<'a> {
        self.replace(Value::Unknown)
    }
}

/// Whether a type says how much it takes.
fn layout_is_known(ty: &Ty) -> bool {
    !ty.is_any() && ty.args.iter().all(layout_is_known)
}

/// Whether what is of a type can be used as another one without looking at its bytes.
fn is_seen_as(own: &Ty, ty: &Ty) -> bool {
    if own.is_any() || ty.is_any() {
        return true;
    }
    let name = |ty: &Ty| match ty.foreign() {
        Some("Arc") => "Rc".to_owned(),
        Some(POINTER | "NonNull") => POINTER.to_owned(),
        Some(TUPLE) => format!("{TUPLE}{}", ty.args.len()),
        // They are the same value here as what they hold.
        Some("ManuallyDrop" | "Box" | "Pin") => name_of(ty.held_all()),
        _ => name_of(ty),
    };
    if ty.is("dyn") || own.is("dyn") {
        return true;
    }
    if name(own) != name(ty) {
        // What a closure or something of GPUI is nobody writes.
        return false;
    }
    match own.foreign() {
        Some(ARRAY) => own.arg(1) == ty.arg(1) && is_seen_as(own.arg(0), ty.arg(0)),
        _ => true,
    }
}

fn name_of(ty: &Ty) -> String {
    ty.name.join("::")
}

fn is_same<'a>(one: &Place<'a>, other: &Place<'a>) -> bool {
    match (one, other) {
        (Place::Slot(a), Place::Slot(b)) => Rc::ptr_eq(a, b),
        (Place::Field(a, x), Place::Field(b, y)) => Rc::ptr_eq(a, b) && x == y,
        (Place::Item(a, x), Place::Item(b, y)) => Rc::ptr_eq(a, b) && x == y,
        (Place::Part(a, x), Place::Part(b, y)) => x == y && is_same(a, b),
        (Place::Entry(a, x), Place::Entry(b, y)) => Rc::ptr_eq(a, b) && x.is_same(y),
        _ => false,
    }
}
