//! What a component is made of: GPUI elements and other components.
//!
//! A view made in the editor and a component with a known body are the same thing.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Layout, Length, Place};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// `div`, or a component of the catalog.
    pub element: String,
    /// It is only there when all of these hold.
    #[serde(default, rename = "if", skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<Condition>,
    /// What is in it changes with the state of the view: each of its children is of one state, or
    /// of all. Only for a `div`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_state: bool,
    /// Nothing else can be put in it while it is edited. What is in it can still be changed, and
    /// each `div` in it says its own. It is not part of the Rust.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// The properties of the component. `div` has none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, Input>,
    /// How a `div` places its children. A component decides that by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
    /// Where it goes in its container. Without it, by order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// Applied in order, so a later rule wins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style: Vec<StyleRule>,
    /// By slot. In a `div` the slot is `children`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slots: BTreeMap<String, Vec<Content>>,
}

/// What a property of a node receives.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    Literal(Value),
    /// A property of the component this body belongs to.
    Property(String),
    /// A method of the view, for an event.
    Handler(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Content {
    Node(Box<Node>),
    Text(String),
    /// The text in a property.
    Property(String),
    /// Data of the state it is in, by its path from the variant: `user.name`.
    Data(String),
    /// Whatever the user put in a slot of the component this body belongs to.
    Slot(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleRule {
    #[serde(default, rename = "if", skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<Condition>,
    pub apply: Vec<Method>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    /// A property of the component has this value.
    Is(String, Value),
    /// The property has any value.
    Has(String),
    /// The view is in this state, which is a variant of [`Component::states`](crate::Component::states).
    State(String),
    /// This data of the state is true, by its path: `user.is_admin`.
    Data(String),
    /// The other one doesn't hold.
    Not(Box<Condition>),
    Hover,
    Active,
    /// Focused with the keyboard.
    FocusVisible,
}

/// A style method of GPUI, by its name: `"shadow_sm"`, `{"h": {"px": 36}}`,
/// `{"bg": {"theme": "color.primary"}}`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Method {
    Plain(String),
    With(BTreeMap<String, StyleValue>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StyleValue {
    /// For what has no unit, such as the opacity.
    Number(#[serde(serialize_with = "crate::measure::number")] f64),
    Length(Length),
    Theme(Theme),
    Data(Data),
    Text(Text),
    /// A color, such as `#ffffff`.
    Color(String),
}

/// For what is a name, such as the font: `{"text": "Inter"}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub text: String,
}

/// Data of the state it is in, by its path from the variant: `{"data": "user.color"}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub data: String,
}

/// A value of the theme, by its name in [`Catalog::theme`](crate::Catalog::theme).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub theme: String,
    /// For a color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
}

impl Method {
    /// The name of each method, with its value if it takes one.
    pub fn calls(&self) -> Vec<(&str, Option<&StyleValue>)> {
        match self {
            Method::Plain(name) => vec![(name, None)],
            Method::With(values) => values
                .iter()
                .map(|(name, value)| (name.as_str(), Some(value)))
                .collect(),
        }
    }
}
