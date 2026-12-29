//! What is only a text for who sees it, and can do something else: paths, and the texts of the
//! system.

use std::{
    ffi::OsStr,
    path::{Component, Path, PathBuf},
    rc::Rc,
};

use crate::run::{
    ty::{Ty, Whole},
    value::{Gone, Place, Value, Variant},
};

use super::{made, text_of};

pub fn path<'a>(text: impl AsRef<Path>) -> Value<'a> {
    let text = Value::text(text.as_ref().to_string_lossy());
    made("PathBuf", "PathBuf", vec![("0".into(), text)])
}

/// One of the parts of a path.
fn component<'a>(it: Component) -> Value<'a> {
    let (name, index) = match it {
        Component::Prefix(_) => ("Prefix", 0),
        Component::RootDir => ("RootDir", 1),
        Component::CurDir => ("CurDir", 2),
        Component::ParentDir => ("ParentDir", 3),
        Component::Normal(_) => ("Normal", 4),
    };
    let text = os(it.as_os_str());
    let is_with = matches!(it, Component::Prefix(_) | Component::Normal(_));
    let fields = is_with.then(|| ("0".to_owned(), text));
    Value::Variant(Rc::new(Variant {
        ty: Ty::new("Component", Vec::new()),
        name: name.to_owned(),
        index,
        fields: fields.into_iter().collect(),
        gone: Gone::new(),
    }))
}

/// The text of what can be a path.
pub fn path_text(value: &Value) -> String {
    match value.open() {
        Value::Variant(it) if it.ty.is("Component") => match (&*it.name, it.fields.first()) {
            (_, Some((_, text))) => text_of(text),
            ("RootDir", _) => std::path::MAIN_SEPARATOR_STR.to_owned(),
            ("ParentDir", _) => "..".to_owned(),
            _ => ".".to_owned(),
        },
        value => text_of(&value),
    }
}

fn os<'a>(text: &OsStr) -> Value<'a> {
    Value::text_as(text.to_string_lossy(), "OsStr")
}

/// What was not changed.
fn borrowed<'a>(value: Value<'a>) -> Value<'a> {
    made("Cow", "Borrowed", vec![("0".into(), value)])
}

/// What only a text of the system has.
pub fn os_method<'a>(text: &str, name: &str) -> Option<Value<'a>> {
    Some(match name {
        "into_string" => Value::good(Value::text(text)),
        "to_str" => Value::some(Value::str(text)),
        "to_string_lossy" => borrowed(Value::str(text)),
        "display" => Value::str(text),
        "to_os_string" | "to_owned" | "into_os_string" | "clone" => {
            Value::text_as(text, "OsString")
        }
        "as_encoded_bytes" | "into_encoded_bytes" => {
            Value::list(text.bytes().map(|it| Value::Integer(it.into(), Whole::U8)))
        }
        "as_os_str" => Value::text_as(text, "OsStr"),
        _ => return None,
    })
}

pub fn path_method<'a>(text: &str, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let here = Path::new(text);
    let part = |it: Option<&OsStr>| Some(Value::option(it.map(os)));
    let other = given.first().map(path_text).unwrap_or_default();
    match (name, given) {
        ("file_name", []) => part(here.file_name()),
        ("extension", []) => part(here.extension()),
        ("file_stem", []) => part(here.file_stem()),
        ("file_prefix", []) => part(here.file_prefix()),
        ("is_empty", []) => Some(Value::Bool(text.is_empty())),
        ("trim_prefix", [_]) => Some(path(here.strip_prefix(other).unwrap_or(here))),
        ("parent", []) => Some(Value::option(here.parent().map(path))),
        ("ancestors", []) => Some(Value::items(here.ancestors().map(path))),
        ("components", []) => Some(Value::items(here.components().map(component))),
        ("iter" | "into_iter", []) => Some(Value::items(here.iter().map(os))),
        ("to_str" | "display" | "to_string_lossy" | "as_os_str" | "into_os_string", []) => {
            os_method(text, name)
        }
        ("has_root", []) => Some(Value::Bool(here.has_root())),
        ("with_added_extension", [_]) => {
            let mut it = here.file_name()?.to_os_string();
            if !other.is_empty() {
                it.push(format!(".{other}"));
            }
            Some(path(here.with_file_name(it)))
        }
        ("to_path_buf" | "as_path" | "clone" | "to_owned", []) => Some(path(here)),
        ("join", [_]) => Some(path(here.join(other))),
        ("with_extension", [_]) => Some(path(here.with_extension(other))),
        ("with_file_name", [_]) => Some(path(here.with_file_name(other))),
        ("starts_with", [_]) => Some(Value::Bool(here.starts_with(other))),
        ("ends_with", [_]) => Some(Value::Bool(here.ends_with(other))),
        ("is_absolute", []) => Some(Value::Bool(here.is_absolute())),
        ("is_relative", []) => Some(Value::Bool(here.is_relative())),
        ("strip_prefix", [_]) => Some(match here.strip_prefix(other) {
            Ok(rest) => Value::good(path(rest)),
            Err(error) => Value::error(super::format::fault(
                "StripPrefixError",
                "",
                &error.to_string(),
            )),
        }),
        _ => None,
    }
}

/// What changes a path where it is.
pub fn change_path<'a>(
    place: &Rc<Place<'a>>,
    text: &str,
    name: &str,
    given: &[Value<'a>],
) -> Option<Value<'a>> {
    let mut here = PathBuf::from(text);
    let other = given.first().map(path_text).unwrap_or_default();
    let gives = match name {
        "push" => {
            here.push(other);
            Value::Unit
        }
        "pop" => Value::Bool(here.pop()),
        "set_extension" => Value::Bool(here.set_extension(other)),
        "set_file_name" => {
            here.set_file_name(other);
            Value::Unit
        }
        _ => return None,
    };
    place.write(path(here));
    Some(gives)
}
