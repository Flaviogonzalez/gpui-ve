//! `std::hash`: what each value gives to a hasher, and the hashers that are not in the code.

use std::{
    cell::RefCell,
    hash::{DefaultHasher, Hash, Hasher},
    net::IpAddr,
    path::Path,
    rc::Rc,
};

use crate::run::{
    eval::{Machine, Result},
    ty::{ANY, Ty, Whole},
    value::{Kind, Value, Variant},
};

use super::{bytes, text_of};

/// One of the calls that a hasher gets.
enum Told {
    Bytes(Vec<u8>),
    Whole(i128, Whole),
}

/// It hashes nothing: it keeps what the standard library tells, in its order.
#[derive(Default)]
struct Listener(Vec<Told>);

macro_rules! listens {
    ($($name:ident $ty:ident $whole:ident,)+) => {
        impl Hasher for Listener {
            fn finish(&self) -> u64 {
                0
            }

            fn write(&mut self, bytes: &[u8]) {
                self.0.push(Told::Bytes(bytes.to_vec()));
            }

            $(fn $name(&mut self, it: $ty) {
                self.0.push(Told::Whole(it as i128, Whole::$whole));
            })+
        }
    };
}

listens! {
    write_u8 u8 U8, write_u16 u16 U16, write_u32 u32 U32, write_u64 u64 U64, write_u128 u128 U128,
    write_usize usize Usize, write_i8 i8 I8, write_i16 i16 I16, write_i32 i32 I32,
    write_i64 i64 I64, write_i128 i128 I128, write_isize isize Isize,
}

/// What a value of the standard library tells, as it does it itself.
fn told(it: impl Hash) -> Vec<Told> {
    let mut to = Listener::default();
    it.hash(&mut to);
    to.0
}

fn bytes_of(it: i128, whole: Whole) -> Vec<u8> {
    let size = whole.bits() as usize / 8;
    let all = it.to_ne_bytes();
    match cfg!(target_endian = "little") {
        true => all[..size].to_vec(),
        false => all[16 - size..].to_vec(),
    }
}

/// The hashers and the ones that make them, by the name of their type.
pub fn default_of<'a>(ty: &Ty) -> Option<Value<'a>> {
    Some(match ty.foreign()? {
        "DefaultHasher" | "SipHasher" => {
            Value::Hasher(Rc::new(RefCell::new(Some(DefaultHasher::new()))))
        }
        // It would be another one each time that the program runs, so any is as good.
        "RandomState" | "BuildHasherDefault" | "PhantomData" => {
            Value::structure(ty.clone(), Vec::new())
        }
        _ => return None,
    })
}

impl<'a> Machine<'a> {
    pub fn hash_method(
        &mut self,
        this: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let whole = name.strip_prefix("write_").and_then(Whole::of);
        Ok(Some(match (this, name, given) {
            (_, "hash", [to]) => {
                self.hash(this, to)?;
                Value::Unit
            }
            (Value::List(list), "hash_slice", [to]) => {
                self.hash_items(&list.all(), true, to)?;
                Value::Unit
            }
            (Value::Struct(_) | Value::Variant(_), "hash_one", [it]) => {
                let to = self.method(this.clone(), "build_hasher", Vec::new(), &ANY, &ANY)?;
                self.hash(it, &to)?;
                self.method(to, "finish", Vec::new(), &ANY, &ANY)?
            }
            (Value::Struct(it), "build_hasher", []) => match it.ty.foreign() {
                Some("RandomState") => {
                    let ty = Ty::new("DefaultHasher", Vec::new());
                    self.default_of(&ty)?
                }
                Some("BuildHasherDefault") => {
                    let made = it.ty.arg(0).clone();
                    self.default_of(&made)?
                }
                _ => return Ok(None),
            },
            (Value::Hasher(it), "finish", []) => match &*it.borrow() {
                Some(it) => Value::Integer(it.finish().into(), Whole::U64),
                None => Value::Unknown,
            },
            (Value::Hasher(it), "clone", []) => {
                Value::Hasher(Rc::new(RefCell::new(it.borrow().clone())))
            }
            (Value::Hasher(_), "write", [it]) => {
                let values = self.values(it)?.and_then(|it| bytes(&it));
                self.tell(this, values.map(Told::Bytes))?;
                Value::Unit
            }
            (Value::Hasher(_), _, [it]) if whole.is_some() => {
                let whole = whole.unwrap_or_default();
                self.tell(this, it.whole().map(|it| Told::Whole(it, whole)))?;
                Value::Unit
            }
            // The ones that every hasher has, if its own code doesn't say another thing.
            (Value::Struct(_) | Value::Variant(_), _, [it])
                if whole.is_some() && self.own_function(this, "write").is_some() =>
            {
                let whole = whole.unwrap_or_default();
                self.tell(this, it.whole().map(|it| Told::Whole(it, whole)))?;
                Value::Unit
            }
            _ => return Ok(None),
        }))
    }

    /// Gives something to a hasher, or nothing if it is not known. Then what comes out of it is
    /// not known either.
    fn tell(&mut self, to: &Value<'a>, told: Option<Told>) -> Result<'a, ()> {
        if let Value::Hasher(it) = to.read() {
            let mut it = it.borrow_mut();
            match (told, it.as_mut()) {
                (Some(Told::Bytes(bytes)), Some(it)) => it.write(&bytes),
                (Some(Told::Whole(number, whole)), Some(it)) => it.write(&bytes_of(number, whole)),
                (None, _) => *it = None,
                _ => {}
            }
            return Ok(());
        }
        let list = |bytes: Vec<u8>| {
            let bytes = bytes.into_iter();
            Value::list(bytes.map(|it| Value::Integer(it.into(), Whole::U8)))
        };
        let (name, value) = match told {
            Some(Told::Bytes(bytes)) => ("write".to_owned(), list(bytes)),
            Some(Told::Whole(number, whole)) => {
                let own = |whole: Whole| format!("write_{}", whole.name());
                // One with a sign goes as the one without it.
                let bare = Whole::of(&whole.name().replacen('i', "u", 1)).unwrap_or(whole);
                let read = to.read();
                let mut ways = [whole, bare].into_iter();
                match ways.find(|it| self.own_function(&read, &own(*it)).is_some()) {
                    Some(it) => (own(it), Value::Integer(it.wrap(number), it)),
                    None => ("write".to_owned(), list(bytes_of(number, whole))),
                }
            }
            None => ("write".to_owned(), Value::Unknown),
        };
        self.method(to.clone(), &name, vec![value], &ANY, &ANY)?;
        Ok(())
    }

    fn tell_all(&mut self, to: &Value<'a>, all: Vec<Told>) -> Result<'a, ()> {
        for told in all {
            self.tell(to, Some(told))?;
        }
        Ok(())
    }

    /// `value.hash(to)`, as its code says it or as it is derived.
    pub fn hash(&mut self, value: &Value<'a>, to: &Value<'a>) -> Result<'a, ()> {
        if let Some(function) = self.own_function(&value.read(), "hash") {
            let given = vec![value.read(), to.clone()];
            self.function(&function, given, &ANY)?;
            return Ok(());
        }
        let all = match value.read() {
            Value::Counted(it) => return self.hash(&it, to),
            Value::Unit => return Ok(()),
            Value::Bool(it) => told(it),
            Value::Char(it) => told(it),
            Value::Pointer(it, _) => told(it as usize),
            Value::Text(it) => told(&it.text),
            Value::Duration(it) => told(it),
            Value::Integer(it, Whole::Any) => vec![Told::Whole(it, Whole::I32)],
            Value::Integer(it, whole) => vec![Told::Whole(it, whole)],
            Value::Option(it) => {
                self.tell_all(to, told(isize::from(it.is_some())))?;
                return match it {
                    Some(it) => self.hash(&it, to),
                    None => Ok(()),
                };
            }
            Value::Good(it) => {
                self.tell_all(to, told(0isize))?;
                return self.hash(&it, to);
            }
            Value::Error(it) => {
                self.tell_all(to, told(1isize))?;
                return self.hash(&it, to);
            }
            Value::Tuple(it) => return self.hash_items(&it, false, to),
            Value::List(it) if !matches!(it.kind, Kind::Set | Kind::Heap) => {
                let values = it.all();
                self.tell_all(to, told(values.len()))?;
                return self.hash_items(&values, it.kind != Kind::Sorted, to);
            }
            Value::Map(it) if it.borrow().is_sorted => {
                let entries = it.borrow().entries.clone();
                self.tell_all(to, told(entries.len()))?;
                for (key, value) in entries {
                    self.hash(&key, to)?;
                    self.hash(&value, to)?;
                }
                return Ok(());
            }
            Value::Range(it) => {
                for end in it.start.iter().chain(&it.end) {
                    self.hash(end, to)?;
                }
                // It remembers whether it was gone through.
                match it.is_closed && it.start.is_some() {
                    true => told(false),
                    false => return Ok(()),
                }
            }
            Value::Struct(it) if it.ty.is("PhantomData") => return Ok(()),
            Value::Struct(it) if self.index.has(&it.ty.name, "Hash") => {
                return self.hash_items(&it.values(), false, to);
            }
            Value::Variant(it) => return self.hash_variant(&it, to),
            _ => {
                self.note("the hash of something is not known");
                return self.tell(to, None);
            }
        };
        self.tell_all(to, all)
    }

    /// One after the other. The numbers of a slice go all at once.
    fn hash_items(
        &mut self,
        items: &[Value<'a>],
        is_slice: bool,
        to: &Value<'a>,
    ) -> Result<'a, ()> {
        let numbers = items.iter().map(|it| match it.read() {
            Value::Integer(it, Whole::Any) => Some(bytes_of(it, Whole::I32)),
            Value::Integer(it, whole) => Some(bytes_of(it, whole)),
            _ => None,
        });
        if is_slice
            && !items.is_empty()
            && let Some(numbers) = numbers.collect::<Option<Vec<_>>>()
        {
            return self.tell(to, Some(Told::Bytes(numbers.concat())));
        }
        for it in items {
            self.hash(it, to)?;
        }
        Ok(())
    }

    fn hash_variant(&mut self, it: &Rc<Variant<'a>>, to: &Value<'a>) -> Result<'a, ()> {
        if let Some(item) = self.index.source.enumeration(&it.ty.name) {
            if !self.index.has(&it.ty.name, "Hash") {
                self.note("the hash of something is not known");
                return self.tell(to, None);
            }
            // One that is alone has nothing to tell it from.
            if item.variants.len() > 1 {
                let whole = written_as(&item.attrs).unwrap_or(Whole::Isize);
                let number = self.number_of(it);
                self.tell(to, number.map(|it| Told::Whole(it, whole)))?;
            }
        } else {
            let text = || {
                it.fields
                    .first()
                    .map(|it| text_of(&it.1))
                    .unwrap_or_default()
            };
            let number = match (it.ty.foreign().unwrap_or_default(), &it.name[..]) {
                ("Reverse" | "Wrapping" | "Cow" | "Saturating", _) => None,
                ("Ordering", _) => Some(told(it.index as i8 - 1)),
                ("PathBuf", _) => return self.tell_all(to, told(Path::new(&text()))),
                (_, "Address") => {
                    let all = match text().parse() {
                        Ok(IpAddr::V4(it)) => told(it),
                        Ok(IpAddr::V6(it)) => told(it),
                        Err(_) => return self.tell(to, None),
                    };
                    return self.tell_all(to, all);
                }
                ("ControlFlow", "Continue") | ("Bound", "Included") => Some(told(0isize)),
                ("ControlFlow", "Break") | ("Bound", "Excluded") => Some(told(1isize)),
                ("Bound", "Unbounded") => Some(told(2isize)),
                ("Discriminant", _) => {
                    let number = it.fields.first().and_then(|it| it.1.whole());
                    return self.tell(to, number.map(|it| Told::Whole(it, Whole::Isize)));
                }
                _ => {
                    self.note("the hash of something is not known");
                    return self.tell(to, None);
                }
            };
            self.tell_all(to, number.unwrap_or_default())?;
        }
        for (_, field) in &it.fields {
            self.hash(field, to)?;
        }
        Ok(())
    }
}

/// The integer of `#[repr(u8)]`.
fn written_as(attributes: &[syn::Attribute]) -> Option<Whole> {
    let mut found = None;
    for it in attributes.iter().filter(|it| it.path().is_ident("repr")) {
        it.parse_nested_meta(|meta| {
            let name = meta.path.get_ident().map(ToString::to_string);
            found = found.or(name.and_then(|it| Whole::of(&it)));
            Ok(())
        })
        .ok();
    }
    found
}
