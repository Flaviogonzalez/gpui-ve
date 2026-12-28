//! The one structure the editor knows. Every catalog of components is described with it.
//!
//! A component has up to three parts:
//!
//! - its **contract**: properties and commands. What it is, the same for every catalog.
//! - its **code**: how each property is written in Rust. This is where catalogs differ.
//! - its **body**: the elements it is made of, when they are known.
//!
//! See `docs/schema.md`.

mod body;
mod check;
mod code;
mod color;
mod contract;
mod copies;
mod edit;
mod layout;
mod measure;
mod read;
mod run;
mod states;
mod write;

pub use body::{Condition, Content, Data, Input, Method, Node, StyleRule, StyleValue, Text, Theme};
pub use check::Problem;
pub use code::{Code, Write};
pub use color::Color;
pub use contract::{Argument, Kind, Property, Type};
pub use edit::Destination;
pub use layout::{Absolute, Align, Call, Cell, Direction, Flex, Grid, Justify, Layout, Place};
pub use measure::{Duration, LENGTH_METHODS, Length, Unit, units_of};
pub use read::{Skipped, read};
pub use run::{Drawn, Program, Runner};
pub use states::{CodeStates, DataType, Field, StateType, States, UserCode, Variant, state_types};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A set of components that are written against the same crates and theme.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub name: String,
    /// The version it was described from.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
    /// `use` paths every generated file needs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
    /// Expressions for the names a body uses for theme values, such as `color.primary`.
    /// They can use `cx`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub theme: BTreeMap<String, String>,
    pub components: Vec<Component>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub properties: Vec<Property>,
    /// The window a view is made for. It is only for a view made in the editor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen: Option<Screen>,
    /// Where it is in the canvas of the editor, when it is not in the screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Spot>,
    /// The type of the user's code that says in which state it is. It is only for a view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub states: Option<States>,
    /// What a handler can ask the component to do, such as `open`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<String>,
    /// Missing in a view made in the editor, whose code is generated from its body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<Code>,
    /// Missing in an opaque component: it can be used and exported, but not drawn from here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Node>,
}

/// The size of a window, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screen {
    pub width: u16,
    pub height: u16,
}

/// A point of the canvas, in pixels from the corner of the first screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
}

impl Catalog {
    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }

    pub fn component(&self, name: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.name == name)
    }
}

impl Component {
    pub fn property(&self, name: &str) -> Option<&Property> {
        self.properties.iter().find(|p| p.name == name)
    }
}
