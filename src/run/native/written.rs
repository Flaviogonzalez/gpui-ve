//! What is only a text for who sees it, and can do something else: paths and addresses.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::{Path, PathBuf},
    rc::Rc,
};

use crate::run::{
    ty::Whole,
    value::{Kind, Place, Value},
};

use super::{made, text_of};

pub fn path<'a>(text: impl AsRef<Path>) -> Value<'a> {
    let text = Value::text(text.as_ref().to_string_lossy());
    made("PathBuf", "PathBuf", vec![("0".into(), text)])
}

pub fn path_method<'a>(text: &str, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let here = Path::new(text);
    let part = |it: Option<&std::ffi::OsStr>| {
        Some(Value::option(
            it.map(|it| Value::text(it.to_string_lossy())),
        ))
    };
    let other = given.first().map(text_of).unwrap_or_default();
    match (name, given) {
        ("file_name", []) => part(here.file_name()),
        ("extension", []) => part(here.extension()),
        ("file_stem", []) => part(here.file_stem()),
        ("parent", []) => Some(Value::option(here.parent().map(path))),
        ("ancestors", []) => Some(Value::items(here.ancestors().map(path))),
        ("components" | "iter", []) => {
            let parts = here.components().map(|it| it.as_os_str().to_string_lossy());
            Some(Value::items(parts.map(Value::text)))
        }
        ("to_str", []) => Some(Value::some(Value::text(text))),
        ("display" | "to_string_lossy" | "as_os_str" | "into_os_string", []) => {
            Some(Value::text(text))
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
    let other = given.first().map(text_of).unwrap_or_default();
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

fn address<'a>(address: IpAddr) -> Value<'a> {
    let ty = if address.is_ipv4() {
        "Ipv4Addr"
    } else {
        "Ipv6Addr"
    };
    made(
        ty,
        "Address",
        vec![("text".into(), Value::text(address.to_string()))],
    )
}

pub fn parsed_address<'a>(text: &str, ty: &str) -> Option<Value<'a>> {
    let found = match ty {
        "Ipv4Addr" => text.parse::<Ipv4Addr>().map(IpAddr::V4),
        "Ipv6Addr" => text.parse::<Ipv6Addr>().map(IpAddr::V6),
        "IpAddr" => text.parse::<IpAddr>(),
        _ => return None,
    };
    Some(match found {
        Ok(found) => Value::good(address(found)),
        Err(error) => Value::error(super::format::fault(
            "AddrParseError",
            "",
            &error.to_string(),
        )),
    })
}

pub fn address_constant<'a>(of: Option<&str>, name: &str) -> Option<Value<'a>> {
    Some(address(match (of?, name) {
        ("Ipv4Addr", "LOCALHOST") => Ipv4Addr::LOCALHOST.into(),
        ("Ipv4Addr", "UNSPECIFIED") => Ipv4Addr::UNSPECIFIED.into(),
        ("Ipv4Addr", "BROADCAST") => Ipv4Addr::BROADCAST.into(),
        ("Ipv6Addr", "LOCALHOST") => Ipv6Addr::LOCALHOST.into(),
        ("Ipv6Addr", "UNSPECIFIED") => Ipv6Addr::UNSPECIFIED.into(),
        _ => return None,
    }))
}

pub fn address_function<'a>(of: &str, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let parts: Option<Vec<_>> = given.iter().map(|it| it.whole()?.try_into().ok()).collect();
    match (of, name, &parts?[..]) {
        ("Ipv4Addr", "new", [a, b, c, d]) => {
            let part = |it: &u16| *it as u8;
            Some(address(
                Ipv4Addr::new(part(a), part(b), part(c), part(d)).into(),
            ))
        }
        ("Ipv6Addr", "new", parts) => {
            let parts: [u16; 8] = parts.try_into().ok()?;
            Some(address(Ipv6Addr::from(parts).into()))
        }
        _ => None,
    }
}

pub fn address_method<'a>(value: &Value<'a>, name: &str) -> Option<Value<'a>> {
    let Value::Variant(it) = value else {
        return None;
    };
    let address: IpAddr = text_of(&it.fields.first()?.1).parse().ok()?;
    let bytes = |bytes: &[u8]| {
        let bytes = bytes
            .iter()
            .map(|it| Value::Integer((*it).into(), Whole::U8));
        Value::of_kind(Kind::Array, bytes.collect::<Vec<_>>())
    };
    Some(match (name, address) {
        ("octets", IpAddr::V4(it)) => bytes(&it.octets()),
        ("octets", IpAddr::V6(it)) => bytes(&it.octets()),
        ("is_private", IpAddr::V4(it)) => Value::Bool(it.is_private()),
        ("is_loopback", it) => Value::Bool(it.is_loopback()),
        ("is_unspecified", it) => Value::Bool(it.is_unspecified()),
        ("is_multicast", it) => Value::Bool(it.is_multicast()),
        ("is_ipv4", it) => Value::Bool(it.is_ipv4()),
        ("is_ipv6", it) => Value::Bool(it.is_ipv6()),
        _ => return None,
    })
}
