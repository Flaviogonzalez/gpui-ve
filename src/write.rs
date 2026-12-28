//! Writes the values of the properties in Rust, as the code of a component says.

use serde::Deserialize;
use serde_json::Value;

use crate::{Code, Color, Duration, Kind, Length, Property, Type, Write};

impl Write {
    /// What goes in the place of a property in `create`. The values are of its type, which
    /// `check` looks at.
    pub fn argument(&self, ty: &Type, value: Option<&Value>) -> String {
        match (self, value) {
            (Write::Argument { code, .. }, Some(value)) => {
                code.replace("{value}", &literal(ty, value))
            }
            (Write::Argument { absent, .. }, None) => absent.clone().unwrap_or_default(),
            _ => self.call(ty, value),
        }
    }

    /// The calls that give a value to a property. Nothing without a value.
    pub fn call(&self, ty: &Type, value: Option<&Value>) -> String {
        let Some(value) = value else {
            return String::new();
        };
        match (self, ty) {
            (Write::Method { code, .. }, _) => code.replace("{value}", &literal(ty, value)),
            (Write::Options { code, .. }, _) => {
                code[value.as_str().expect("a choice is text")].clone()
            }
            (Write::Flag { code, .. }, _) if value == &Value::Bool(true) => code.clone(),
            (Write::Items { code, item, .. }, Type::List(properties)) => {
                items(code, properties, item, value)
            }
            _ => String::new(),
        }
    }
}

fn items(code: &str, properties: &[Property], item: &Code, value: &Value) -> String {
    let values = value.as_array().expect("a list is an array");
    let items = values
        .iter()
        .map(|value| write_item(properties, item, value));
    if code.contains("{item}") {
        items.map(|item| code.replace("{item}", &item)).collect()
    } else {
        code.replace("{items}", &items.collect::<Vec<_>>().join(", "))
    }
}

/// An item, with the values it has.
fn write_item(properties: &[Property], item: &Code, given: &Value) -> String {
    let mut create = item.create.clone();
    let mut chain = String::new();
    for property in properties {
        let write = &item.write[&property.name];
        let value = given.get(&property.name);
        let hole = format!("{{{}}}", property.name);
        let text = match (&property.kind, write) {
            (Kind::Value { .. }, Write::Nested { code }) => {
                value.map_or(String::new(), |value| items(code, properties, item, value))
            }
            (Kind::Value { ty, default, .. }, write) if create.contains(&hole) => {
                write.argument(ty, value.or(default.as_ref()))
            }
            (Kind::Value { ty, .. }, write) => write.call(ty, value),
            (_, Write::Argument { code, .. } | Write::Child { code }) => {
                let contents = match value {
                    Some(Value::Array(contents)) => contents.iter().collect(),
                    value => value.into_iter().collect::<Vec<_>>(),
                };
                let element = |content: &&Value| {
                    code.replace("{element}", &format!("div().child({})", content["text"]))
                };
                contents.iter().map(element).collect()
            }
            (_, Write::Builder { code, child }) => {
                let child = child.replace("{element}", "div().child(\"One\")");
                code.replace("{children}", &child)
            }
            _ => unreachable!("`check` allows no other way"),
        };
        if create.contains(&hole) {
            create = create.replace(&hole, &text);
        } else {
            chain += &text;
        }
    }
    create + &chain
}

/// Rust writes numbers and booleans like JSON.
fn literal(ty: &Type, value: &Value) -> String {
    let checked = "`check` looks at the types";
    match (ty, value) {
        (Type::Length(_), value) => Length::deserialize(value).expect(checked).code(),
        (Type::Duration, value) => Duration::deserialize(value).expect(checked).code(),
        (Type::Color, value) => {
            let color = value.as_str().and_then(Color::parse);
            color.expect(checked).code()
        }
        (_, Value::String(text)) => format!("{text:?}"),
        (_, value) => value.to_string(),
    }
}
