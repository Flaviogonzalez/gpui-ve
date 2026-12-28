//! `std::any`: which type something is.

use crate::run::{
    call::type_of,
    eval::{Machine, Result},
    ty::{ANY, ARRAY, SLICE, TUPLE, Ty, Whole},
    value::Value,
};

use super::made;

/// Whether two types are the same one, as far as it is known. What has nothing inside doesn't
/// say of what it is.
fn is_same(one: &Ty, other: &Ty) -> bool {
    let (one, other) = (one.held(), other.held());
    if one.is_any() || other.is_any() {
        return true;
    }
    // They are the same value here.
    let name = |ty: &Ty| match ty.foreign() {
        Some("Arc") => Some("Rc".to_owned()),
        Some("VecDeque" | "LinkedList") => Some("Vec".to_owned()),
        name => name.map(ToOwned::to_owned),
    };
    match (name(one), name(other)) {
        (None, None) if one.name != other.name => return false,
        (one, other) if one != other => return false,
        _ => {}
    }
    let count = one.args.len().max(other.args.len());
    (0..count).all(|it| is_same(one.arg(it), other.arg(it)))
}

/// The whole path of a type, as `type_name` gives it.
fn written(ty: &Ty) -> Option<String> {
    let args = || {
        let args: Option<Vec<_>> = ty.args.iter().map(written).collect();
        args.map(|it| it.join(", "))
    };
    let Some(name) = ty.foreign() else {
        // The crate is not known here by its name.
        let name = Some(ty.name.join("::")).filter(|it| !it.is_empty())?;
        return Some(match ty.args.is_empty() {
            true => name,
            false => format!("{name}<{}>", args()?),
        });
    };
    let home = match name {
        TUPLE if ty.args.len() == 1 => return Some(format!("({},)", args()?)),
        TUPLE => return Some(format!("({})", args()?)),
        ARRAY => {
            return Some(format!(
                "[{}; {}]",
                written(ty.arg(0))?,
                ty.arg(1).foreign()?
            ));
        }
        SLICE => return Some(format!("&[{}]", written(ty.arg(0))?)),
        "str" => return Some("&str".into()),
        "f32" | "f64" | "bool" | "char" => return Some(name.into()),
        name if Whole::of(name).is_some() => return Some(name.into()),
        "String" => "alloc::string",
        "Vec" => "alloc::vec",
        "Box" => "alloc::boxed",
        "Rc" => "alloc::rc",
        "Arc" => "alloc::sync",
        "Option" => "core::option",
        "Result" => "core::result",
        "Cell" | "RefCell" => "core::cell",
        "Duration" => "core::time",
        "BTreeMap" => "alloc::collections::btree::map",
        "BTreeSet" => "alloc::collections::btree::set",
        "VecDeque" => "alloc::collections::vec_deque",
        _ => return None,
    };
    Some(match ty.args.is_empty() {
        true => format!("{home}::{name}"),
        false => format!("{home}::{name}<{}>", args()?),
    })
}

fn id<'a>(ty: &Ty) -> Value<'a> {
    if ty.is_any() {
        return Value::Unknown;
    }
    made(
        "TypeId",
        "TypeId",
        vec![("t".into(), Value::text(format!("{ty:?}")))],
    )
}

impl<'a> Machine<'a> {
    /// What an `Any` can be asked. The type can be said by who waits for it.
    pub fn dyn_method(
        &mut self,
        receiver: &Value<'a>,
        read: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
        turbofish: &Ty,
        want: &Ty,
    ) -> Option<Value<'a>> {
        if !given.is_empty() {
            return None;
        }
        if name == "type_id" {
            return Some(id(&type_of(read)));
        }
        if !matches!(name, "is" | "downcast_ref" | "downcast_mut" | "downcast") {
            return None;
        }
        let ty = match turbofish.is_any() {
            true => want.arg(0).held(),
            false => turbofish,
        };
        // Nobody says for what it is asked.
        if ty.is_any() {
            return Some(Value::Unknown);
        }
        let is_it = match read {
            // An `Rc<dyn Any>` is asked for what it has.
            Value::Counted(inside) => is_same(&type_of(read), ty) || is_same(&type_of(inside), ty),
            read => is_same(&type_of(read), ty),
        };
        let gives = match name {
            "downcast_mut" => receiver.clone(),
            _ => read.clone(),
        };
        Some(match name {
            "is" => Value::Bool(is_it),
            "downcast" if is_it => Value::good(gives),
            "downcast" => Value::error(gives),
            _ => Value::option(is_it.then_some(gives)),
        })
    }

    pub fn any_function(
        &mut self,
        of: &str,
        name: &str,
        given: &[Value<'a>],
        generic: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let name_of = |ty: &Ty| written(ty).map_or(Value::Unknown, Value::text);
        Ok(Some(match (of, name, given) {
            ("TypeId", "of", []) => id(generic.held()),
            (_, "type_name", []) => name_of(generic),
            (_, "type_name_of_val", [it]) => name_of(&type_of(it)),
            ("panic", "catch_unwind", [by]) => match self.call(by, Vec::new(), &ANY) {
                Err(crate::run::eval::Exit::Stop(text)) if text == "it panics" => {
                    Value::error(Value::Unknown)
                }
                value => Value::good(value?),
            },
            ("panic", "AssertUnwindSafe", [by]) => by.clone(),
            _ => return Ok(None),
        }))
    }
}
