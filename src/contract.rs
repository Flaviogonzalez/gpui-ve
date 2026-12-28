//! What a component is, with nothing about how a catalog writes it.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Color, Content, Duration, Length, Unit};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Property {
    pub name: String,
    #[serde(flatten)]
    pub kind: Kind,
}

/// Every property is one of these five. The editor has one way to edit each.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Kind {
    /// Data that goes in.
    Value {
        #[serde(rename = "type")]
        ty: Type,
        #[serde(default)]
        required: bool,
        /// What the component does when the property is not written.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<Value>,
    },
    /// Something that is reported out.
    Event {
        #[serde(default)]
        arguments: Vec<Argument>,
    },
    /// A place for other elements.
    Slot {
        /// Whether it takes several.
        #[serde(default)]
        many: bool,
    },
    /// GPUI's style methods.
    Style,
    /// Something the view that uses the component has to keep between renders.
    State,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Type {
    /// Tells apart two elements of the same parent. The editor fills it in.
    Id,
    Text,
    Bool,
    Integer,
    Number,
    /// With one of these units.
    Length(Vec<Unit>),
    Duration,
    /// One of a closed list.
    Choice(Vec<String>),
    /// `#rrggbb` or `#rrggbbaa`.
    Color,
    /// Any number of items. An item is described like a component, but it only has values and
    /// slots.
    List(Vec<Property>),
    /// Inside of an item, a list of more items like it.
    Nested,
}

/// `ty` is a Rust type, because it ends up in the signature of the user's handler.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Argument {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
}

impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Value { .. } => "value",
            Kind::Event { .. } => "event",
            Kind::Slot { .. } => "slot",
            Kind::Style => "style",
            Kind::State => "state",
        }
    }
}

impl Type {
    /// Whether `value` can be given to a property of this type.
    pub fn accepts(&self, value: &Value) -> bool {
        self.accepts_in(value, &[])
    }

    /// `item` is the description of the item this type is in.
    fn accepts_in(&self, value: &Value, item: &[Property]) -> bool {
        match self {
            Type::Id | Type::Text => value.is_string(),
            Type::Bool => value.is_boolean(),
            Type::Integer => value.is_u64(),
            Type::Number => value.is_number(),
            Type::Length(units) => {
                Length::deserialize(value).is_ok_and(|length| units.contains(&length.unit()))
            }
            Type::Duration => Duration::deserialize(value).is_ok(),
            Type::Choice(options) => value
                .as_str()
                .is_some_and(|value| options.iter().any(|option| option == value)),
            Type::Color => value.as_str().and_then(Color::parse).is_some(),
            Type::List(item) => accepts_items(value, item),
            Type::Nested => accepts_items(value, item),
        }
    }
}

fn accepts_items(value: &Value, item: &[Property]) -> bool {
    let Some(items) = value.as_array() else {
        return false;
    };
    items.iter().all(|value| {
        let Some(given) = value.as_object() else {
            return false;
        };
        let known = |name: &String| item.iter().any(|property| property.name == *name);
        given.keys().all(known)
            && item.iter().all(
                |property| match (&property.kind, given.get(&property.name)) {
                    (Kind::Value { required, .. }, None) => !required,
                    (Kind::Value { ty, .. }, Some(value)) => ty.accepts_in(value, item),
                    (Kind::Slot { .. }, None) => true,
                    (Kind::Slot { many: false }, Some(value)) => {
                        Content::deserialize(value).is_ok()
                    }
                    (Kind::Slot { many: true }, Some(value)) => {
                        Vec::<Content>::deserialize(value).is_ok()
                    }
                    _ => false,
                },
            )
    })
}
