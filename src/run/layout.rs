//! How much each type takes, where its fields are, and which bytes a value is.
//!
//! The order of the fields of a `struct` is only promised with `repr(C)`. The rest are here as
//! the compiler puts them today, which gives the same sizes.

use super::{
    call::type_of,
    eval::Machine,
    ty::{ARRAY, CALL, Float, POINTER, REFERENCE, SLICE, TUPLE, Ty, Whole},
    value::{At, Fields, Kind, List, Value},
};

/// What a type takes.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub size: i128,
    pub align: i128,
    /// How many numbers it never is, and how much what has them takes.
    spare: (u128, i128),
}

impl Layout {
    const EMPTY: Self = Self::of(0, 1);

    const fn of(size: i128, align: i128) -> Self {
        Self {
            size,
            align,
            spare: (0, 0),
        }
    }

    const fn with(self, spare: u128, size: i128) -> Self {
        Self {
            spare: (spare, size),
            ..self
        }
    }
}

pub fn up_to(size: i128, align: i128) -> i128 {
    (size + align - 1).div_euclid(align) * align
}

/// How the fields of something go one after the other.
#[derive(Clone, Copy, PartialEq)]
enum Order {
    Written,
    Biggest,
    Smallest,
}

/// Where each one is, and what all of them take.
fn put(all: &[Layout], order: Order, start: i128, most: i128) -> (Vec<i128>, Layout) {
    let align = |it: usize| all[it].align.min(most);
    let mut indexes: Vec<_> = (0..all.len()).collect();
    match order {
        Order::Written => {}
        Order::Biggest => indexes.sort_by_key(|it| -align(*it)),
        Order::Smallest => indexes.sort_by_key(|it| align(*it)),
    }
    let (mut at, mut whole) = (start, Layout::EMPTY);
    let mut places = vec![0; all.len()];
    for index in indexes {
        at = up_to(at, align(index));
        places[index] = at;
        at += all[index].size;
        whole.align = whole.align.max(align(index));
        if all[index].spare.0 > whole.spare.0 {
            whole.spare = all[index].spare;
        }
    }
    whole.size = up_to(at, whole.align);
    (places, whole)
}

/// What an `enum` takes. A variant can be told by a number that another one never is.
fn choice(variants: &[Vec<Layout>], tag: Option<i128>) -> Layout {
    let count = variants.len() as u128;
    if tag.is_none() && variants.len() == 1 {
        return put(&variants[0], Order::Biggest, 0, i128::MAX).1;
    }
    let tag_size = tag.unwrap_or(if count <= 256 { 1 } else { 2 });
    let mut tagged = Layout::of(tag_size, tag_size);
    for all in variants {
        let one = put(all, Order::Smallest, tag_size, i128::MAX).1;
        tagged.align = tagged.align.max(one.align);
        tagged.size = tagged.size.max(one.size);
    }
    tagged.size = up_to(tagged.size, tagged.align);
    let numbers = 1u128 << (tag_size * 8).min(64);
    tagged = tagged.with(numbers.saturating_sub(count), tag_size);
    if tag.is_some() || count < 2 {
        return tagged;
    }
    let all = variants.iter();
    let mut all: Vec<_> = all
        .map(|it| put(it, Order::Biggest, 0, i128::MAX).1)
        .collect();
    all.sort_by_key(|it| -it.size);
    let biggest = all[0];
    let (spare, size) = biggest.spare;
    let fits = all[1..]
        .iter()
        .all(|it| it.size == 0 || up_to(it.size, it.align) <= biggest.size - size);
    if fits && spare >= count - 1 && biggest.size <= tagged.size {
        let align = all.iter().map(|it| it.align).max().unwrap_or(1);
        return Layout::of(up_to(biggest.size, align), align).with(spare + 1 - count, size);
    }
    tagged
}

/// What `#[repr(…)]` says.
#[derive(Default)]
struct Repr {
    is_c: bool,
    is_union: bool,
    /// The most that a field can be aligned to.
    packed: Option<i128>,
    align: i128,
    tag: Option<i128>,
}

impl Repr {
    fn of(attributes: &[syn::Attribute]) -> Self {
        let mut repr = Self::default();
        for attribute in attributes {
            repr.is_union |= attribute.path().is_ident(UNION);
            if !attribute.path().is_ident("repr") {
                continue;
            }
            let _ = attribute.parse_nested_meta(|meta| {
                let name = meta.path.get_ident().map(ToString::to_string);
                let name = name.unwrap_or_default();
                let number = match meta.input.peek(syn::token::Paren) {
                    true => {
                        let inside;
                        syn::parenthesized!(inside in meta.input);
                        inside.parse::<syn::LitInt>()?.base10_parse::<i128>()?
                    }
                    false => 1,
                };
                match name.as_str() {
                    "C" | "transparent" => repr.is_c = true,
                    "packed" => repr.packed = Some(number),
                    "align" => repr.align = number,
                    name => repr.tag = Whole::of(name).map(|it| i128::from(it.bits()) / 8),
                }
                Ok(())
            });
        }
        repr
    }
}

/// What a `union` is marked with, that for the rest is a `struct`.
pub const UNION: &str = "it_is_a_union";

fn alone(ty: &Ty) -> Option<Layout> {
    let name = ty.foreign()?;
    let fat = matches!(ty.arg(0).foreign(), Some("str" | SLICE | "dyn"));
    let pointer = Layout::of(if fat { 16 } else { 8 }, 8);
    let whole = |name: &str| {
        let size = i128::from(Whole::of(name)?.bits()) / 8;
        Some(Layout::of(size, size))
    };
    if let Some(it) = whole(name) {
        return Some(it);
    }
    if let Some(it) = name.strip_prefix("NonZero") {
        let it = match it {
            "" => whole(ty.arg(0).foreign()?),
            it => whole(&it.to_lowercase()),
        };
        return it.map(|it| it.with(1, it.size));
    }
    if let Some(it) = name.strip_prefix("Atomic") {
        return match it {
            "Bool" => Some(Layout::of(1, 1)),
            "Ptr" => Some(Layout::of(8, 8)),
            it => whole(&it.to_lowercase()),
        };
    }
    Some(match name {
        "f32" | "Pixels" | "Rems" => Layout::of(4, 4),
        "f64" => Layout::of(8, 8),
        "bool" => Layout::of(1, 1).with(254, 1),
        "char" => Layout::of(4, 4).with(0xffff_ffff - 0x10_ffff, 4),
        "Ordering" => Layout::of(1, 1).with(253, 1),
        "Hsla" | "Rgba" => Layout::of(16, 4),
        "PhantomData" => Layout::EMPTY,
        POINTER => pointer,
        REFERENCE | "Box" | "Rc" | "Arc" | "NonNull" | "Weak" => pointer.with(1, 8),
        CALL => Layout::of(8, 8).with(1, 8),
        "String" | "Vec" | "BinaryHeap" | "PathBuf" => Layout::of(24, 8).with(1 << 63, 8),
        "BTreeMap" | "BTreeSet" => Layout::of(24, 8),
        "VecDeque" => Layout::of(32, 8).with(1 << 63, 8),
        "HashMap" | "HashSet" => Layout::of(48, 8).with(1, 8),
        "Duration" => Layout::of(16, 8).with(u128::from(u32::MAX) - 999_999_999, 4),
        "TypeId" => Layout::of(16, 16),
        _ => return None,
    })
}

impl<'a> Machine<'a> {
    /// Reads types with what the rest doesn't need to know: which ones are references.
    pub fn with_references<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let old = std::mem::replace(&mut self.keeps_references, true);
        let given = read(self);
        self.keeps_references = old;
        given
    }

    pub fn size_of(&mut self, ty: &Ty) -> Option<i128> {
        self.layout(ty).map(|it| it.size)
    }

    pub fn layout(&mut self, ty: &Ty) -> Option<Layout> {
        if let Some(it) = alone(ty) {
            return Some(it);
        }
        let inside = |machine: &mut Self| machine.layout(ty.arg(0));
        match ty.foreign() {
            None => self.own_layout(ty),
            Some(TUPLE) => {
                let all = self.layouts(&ty.args)?;
                Some(put(&all, Order::Biggest, 0, i128::MAX).1)
            }
            Some(ARRAY) => {
                let count: i128 = ty.arg(1).foreign()?.parse().ok()?;
                let one = inside(self)?;
                let all = Layout::of(one.size * count, one.align);
                Some(if count > 0 {
                    all.with(one.spare.0, one.spare.1)
                } else {
                    all
                })
            }
            Some("Option") => {
                let inside = inside(self)?;
                Some(choice(&[Vec::new(), vec![inside]], None))
            }
            Some("Result") => {
                let all = self.layouts(&[ty.arg(0).clone(), ty.arg(1).clone()])?;
                Some(choice(&[vec![all[0]], vec![all[1]]], None))
            }
            Some("ManuallyDrop" | "Wrapping" | "Reverse" | "Saturating" | "Pin") => inside(self),
            Some("Cell" | "UnsafeCell" | "MaybeUninit") => inside(self).map(|it| it.with(0, 0)),
            Some("RefCell") => {
                let all = [Layout::of(8, 8), inside(self)?.with(0, 0)];
                Some(put(&all, Order::Biggest, 0, i128::MAX).1)
            }
            Some("Range") => {
                let inside = inside(self)?;
                Some(put(&[inside; 2], Order::Biggest, 0, i128::MAX).1)
            }
            _ => None,
        }
    }

    fn layouts(&mut self, types: &[Ty]) -> Option<Vec<Layout>> {
        types.iter().map(|it| self.layout(it)).collect()
    }

    fn repr(&self, ty: &Ty) -> Repr {
        let attributes = match self.index.structure(&ty.name) {
            Some(it) => &it.attrs[..],
            None => match self.index.source.enumeration(&ty.name) {
                Some(it) => &it.attrs[..],
                None => &[],
            },
        };
        Repr::of(attributes)
    }

    pub fn is_union(&self, ty: &Ty) -> bool {
        let item = self.index.structure(&ty.name);
        item.is_some_and(|it| it.attrs.iter().any(|it| it.path().is_ident(UNION)))
    }

    fn own_layout(&mut self, ty: &Ty) -> Option<Layout> {
        if self.index.structure(&ty.name).is_some() {
            return self.fields_layout(ty).map(|it| it.1);
        }
        let item = self.index.source.enumeration(&ty.name)?;
        let mut variants = Vec::new();
        for variant in &item.variants {
            let name = variant.ident.to_string();
            let types = self.with_references(|it| it.fields_of(ty, Some(&name)));
            let types: Vec<_> = types.into_iter().map(|it| it.1).collect();
            variants.push(self.layouts(&types)?);
        }
        let mut tag = self.repr(ty).tag;
        if tag.is_none() && variants.iter().all(Vec::is_empty) && variants.len() > 1 {
            let written = item.variants.iter().filter_map(|it| {
                let (_, home) = ty.name.split_last()?;
                let home = self.index.source.modules.get_key_value(home)?.0;
                Some((home, &it.discriminant.as_ref()?.1))
            });
            let written: Vec<_> = written.collect();
            let numbers = written.into_iter().filter_map(|(home, it)| {
                let number = self.eval(it, &At::new(home, None)).ok()?;
                number.whole()
            });
            let numbers: Vec<_> = numbers.collect();
            let is_in = |whole: Whole| numbers.iter().all(|it| whole.fits(*it));
            let sizes = [
                (Whole::U8, 1),
                (Whole::I8, 1),
                (Whole::U16, 2),
                (Whole::I16, 2),
                (Whole::U32, 4),
                (Whole::I32, 4),
            ];
            let found = sizes.into_iter().find(|it| is_in(it.0));
            tag = Some(found.map_or(8, |it| it.1)).filter(|it| *it > 1);
        }
        Some(choice(&variants, tag))
    }

    /// Where each field of a `struct` of the code or a tuple is.
    pub fn fields_at(&mut self, ty: &Ty) -> Option<Vec<(String, Ty, i128)>> {
        if ty.is(TUPLE) {
            let all = self.layouts(&ty.args)?;
            let places = put(&all, Order::Biggest, 0, i128::MAX).0;
            let all = ty.args.iter().zip(places).enumerate();
            return Some(
                all.map(|(index, (ty, at))| (index.to_string(), ty.clone(), at))
                    .collect(),
            );
        }
        self.fields_layout(ty).map(|it| it.0)
    }

    #[allow(clippy::type_complexity)]
    fn fields_layout(&mut self, ty: &Ty) -> Option<(Vec<(String, Ty, i128)>, Layout)> {
        self.index.structure(&ty.name)?;
        let types = self.with_references(|it| it.fields_of(ty, None));
        let inside: Vec<_> = types.iter().map(|it| it.1.clone()).collect();
        let all = self.layouts(&inside)?;
        let repr = self.repr(ty);
        let most = repr.packed.unwrap_or(i128::MAX);
        let order = match repr.is_c || repr.packed.is_some() {
            true => Order::Written,
            false => Order::Biggest,
        };
        let (mut places, mut whole) = put(&all, order, 0, most);
        if repr.is_union {
            places.fill(0);
            whole.size = all.iter().map(|it| it.size).max().unwrap_or(0);
            whole = whole.with(0, 0);
        }
        whole.align = whole.align.max(repr.align);
        whole.size = up_to(whole.size, whole.align);
        let fields = types.into_iter().zip(places);
        let fields = fields.map(|((name, ty), at)| (name, ty, at));
        Some((fields.collect(), whole))
    }

    /// Whether letting go one of these does something.
    pub fn needs_drop(&mut self, ty: &Ty) -> Option<bool> {
        if alone(ty).is_some() || matches!(ty.foreign(), Some("MaybeUninit" | "ManuallyDrop")) {
            return Some(matches!(
                ty.foreign(),
                Some(
                    "String"
                        | "Vec"
                        | "Box"
                        | "Rc"
                        | "Arc"
                        | "Weak"
                        | "BinaryHeap"
                        | "PathBuf"
                        | "BTreeMap"
                        | "BTreeSet"
                        | "VecDeque"
                        | "HashMap"
                        | "HashSet"
                )
            ));
        }
        if self.index.has(&ty.name, "Drop") {
            return Some(true);
        }
        let mut types = match ty.foreign() {
            Some(ARRAY) => vec![ty.arg(0).clone()],
            Some(_) => ty.args.clone(),
            None => self
                .with_references(|it| it.fields_of(ty, None))
                .into_iter()
                .map(|it| it.1)
                .collect(),
        };
        if let Some(item) = self.index.source.enumeration(&ty.name) {
            for variant in &item.variants {
                let name = variant.ident.to_string();
                let fields = self.with_references(|it| it.fields_of(ty, Some(&name)));
                types.extend(fields.into_iter().map(|it| it.1));
            }
        }
        for ty in &types {
            if self.needs_drop(ty)? {
                return Some(true);
            }
        }
        Some(false)
    }

    /// The bytes of a value, as they are in memory. What is between its fields is zero.
    pub fn raw_bytes(&mut self, value: &Value<'a>) -> Option<Vec<u8>> {
        let value = value.read();
        Some(match &value {
            Value::Integer(it, whole) => it.to_le_bytes()[..whole.bits() as usize / 8].to_vec(),
            Value::Number(it, Float::F32) => (*it as f32).to_le_bytes().to_vec(),
            Value::Number(it, _) => it.to_le_bytes().to_vec(),
            Value::Bool(it) => vec![u8::from(*it)],
            Value::Char(it) => u32::from(*it).to_le_bytes().to_vec(),
            Value::Pointer(at, _) => (*at as u64).to_le_bytes().to_vec(),
            Value::Unit => Vec::new(),
            Value::List(list) => {
                let mut bytes = Vec::new();
                for it in list.all() {
                    bytes.extend(self.raw_bytes(&it)?);
                }
                bytes
            }
            Value::Cell(it) => {
                let inside = it.value.borrow().clone();
                self.raw_bytes(&inside)?
            }
            Value::Tuple(all) => {
                let all = all.iter().enumerate();
                let fields = all.map(|(index, it)| (index.to_string(), it.clone()));
                self.bytes_of_fields(&type_of(&value), &fields.collect())?
            }
            Value::Struct(it) if matches!(it.ty.foreign(), Some("MaybeUninit")) => {
                let inside = it.get("0")?;
                self.raw_bytes(&inside)?
            }
            Value::Struct(it) => {
                let fields = it.fields.borrow().clone();
                self.bytes_of_fields(&it.ty, &fields)?
            }
            Value::Variant(it) if it.fields.is_empty() && self.is_own(&it.ty.name) => {
                let size = self.size_of(&it.ty)?;
                self.number_of(it)?.to_le_bytes()[..size as usize].to_vec()
            }
            _ => return None,
        })
    }

    fn bytes_of_fields(&mut self, ty: &Ty, fields: &Fields<'a>) -> Option<Vec<u8>> {
        let size = self.size_of(ty)?;
        let mut bytes = vec![0; size as usize];
        for (name, _, at) in self.fields_at(ty)? {
            // Of a `union` there is only one.
            let Some((_, value)) = fields.iter().find(|it| it.0 == name) else {
                continue;
            };
            let all = self.raw_bytes(value)?;
            let at = at as usize;
            bytes.get_mut(at..at + all.len())?.copy_from_slice(&all);
        }
        Some(bytes)
    }

    /// The value of a type that has these bytes.
    pub fn of_raw_bytes(&mut self, bytes: &[u8], ty: &Ty) -> Option<Value<'a>> {
        let mut number = [0; 16];
        let count = bytes.len().min(16);
        number[..count].copy_from_slice(&bytes[..count]);
        let number = i128::from_le_bytes(number);
        let name = ty.foreign().unwrap_or_default();
        if let Some(whole) = Whole::of(name) {
            return Some(Value::Integer(whole.wrap(number), whole));
        }
        Some(match name {
            "f32" => Value::Number(f32::from_bits(number as u32).into(), Float::F32),
            "f64" => Value::Number(f64::from_bits(number as u64), Float::F64),
            "bool" => Value::Bool(number != 0),
            "char" => Value::Char(char::from_u32(number as u32)?),
            POINTER | "NonNull" => Value::pointer(number, ty.clone()),
            "Option" if matches!(ty.arg(0).foreign(), Some("NonNull" | REFERENCE | "Box")) => {
                match number {
                    0 => Value::Option(None),
                    _ => Value::some(self.of_raw_bytes(bytes, ty.arg(0))?),
                }
            }
            ARRAY => {
                let one = self.size_of(ty.arg(0))? as usize;
                let mut all = Vec::new();
                for part in bytes.chunks_exact(one.max(1)) {
                    all.push(self.of_raw_bytes(part, ty.arg(0))?);
                }
                Value::of_kind(Kind::Array, all)
            }
            "MaybeUninit" => {
                let inside = self.of_raw_bytes(bytes, ty.arg(0))?;
                Value::structure(ty.clone(), vec![("0".into(), inside)])
            }
            "Cell" | "UnsafeCell" | "RefCell" => {
                let inside = self.of_raw_bytes(bytes, ty.arg(0))?;
                Value::cell(super::native::cell_of(name)?, inside)
            }
            TUPLE => {
                let fields = self.fields_from(bytes, ty)?;
                match fields.is_empty() {
                    true => Value::Unit,
                    false => Value::tuple(fields.into_iter().map(|it| it.1)),
                }
            }
            _ if self.index.structure(&ty.name).is_some() => {
                let mut fields = self.fields_from(bytes, ty)?;
                if self.is_union(ty) {
                    fields.truncate(1);
                }
                Value::structure(ty.clone(), fields)
            }
            _ => {
                let item = self.index.source.enumeration(&ty.name)?;
                let size = self.size_of(ty)? as usize;
                for variant in item.variants.iter().filter(|it| it.fields.is_empty()) {
                    let made = self.variant(ty.clone(), variant.ident.to_string(), Vec::new());
                    if self.raw_bytes(&made).as_deref() == bytes.get(..size) {
                        return Some(made);
                    }
                }
                return None;
            }
        })
    }

    fn fields_from(&mut self, bytes: &[u8], ty: &Ty) -> Option<Fields<'a>> {
        let mut fields = Vec::new();
        for (name, ty, at) in self.fields_at(ty)? {
            let size = self.size_of(&ty)?;
            let part = bytes.get(at as usize..(at + size) as usize)?;
            let value = self.of_raw_bytes(part, &ty)?;
            fields.push((name, value));
        }
        Some(fields)
    }

    /// One that has the room of its type, and nothing in it yet.
    pub fn blank(&mut self, ty: &Ty) -> Value<'a> {
        match ty.foreign() {
            Some(ARRAY) => {
                let count = ty.arg(1).foreign().and_then(|it| it.parse().ok());
                let all = (0..count.unwrap_or(0)).map(|_| self.blank(ty.arg(0)));
                let all: Vec<_> = all.collect();
                Value::List(List::new(Kind::Array, all))
            }
            Some(TUPLE) if !ty.args.is_empty() => {
                let all: Vec<_> = ty.args.iter().map(|it| self.blank(it)).collect();
                Value::tuple(all)
            }
            Some("MaybeUninit") => {
                let inside = self.blank(ty.arg(0));
                Value::structure(ty.clone(), vec![("0".into(), inside)])
            }
            None if self.index.structure(&ty.name).is_some() && !self.is_union(ty) => {
                let mut fields = Vec::new();
                for (name, ty) in self.fields_of(ty, None) {
                    fields.push((name, self.blank(&ty)));
                }
                self.watched(Value::structure(ty.clone(), fields))
            }
            _ => Value::Unknown,
        }
    }

    /// Makes a `union` be the field that is asked for, with the same bytes.
    pub fn see_as(&mut self, it: &super::value::Struct<'a>, name: &str) -> Option<()> {
        if !self.is_union(&it.ty) || it.get(name).is_some() {
            return None;
        }
        let whole = it.fields.borrow().clone();
        let bytes = self.bytes_of_fields(&it.ty, &whole)?;
        let types = self.fields_of(&it.ty, None);
        let ty = types.into_iter().find(|it| it.0 == name)?.1;
        let size = self.size_of(&ty)?;
        let value = self.of_raw_bytes(bytes.get(..size as usize)?, &ty)?;
        *it.fields.borrow_mut() = vec![(name.to_owned(), value)];
        Some(())
    }

    /// Where a field is, that can be inside of another.
    pub fn offset_of(&mut self, ty: &Ty, path: &str) -> Option<i128> {
        let mut ty = ty.clone();
        let mut whole = 0;
        for name in path.split('.') {
            let fields = self.fields_at(&ty)?;
            let (_, inside, at) = fields.into_iter().find(|it| it.0 == name)?;
            whole += at;
            ty = inside;
        }
        Some(whole)
    }
}
