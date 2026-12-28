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
mod layout;
mod measure;
mod read;

pub use body::{Condition, Content, Input, Method, Node, StyleRule, StyleValue, Theme};
pub use check::Problem;
pub use code::{Code, Write};
pub use color::Color;
pub use contract::{Argument, Kind, Property, Type};
pub use layout::{Absolute, Align, Cell, Direction, Flex, Grid, Justify, Layout, Place};
pub use measure::{Duration, LENGTH_METHODS, Length, Unit, units_of};
pub use read::{Skipped, read};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A set of components that are written against the same crates and theme.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub name: String,
    /// The version it was described from.
    pub version: String,
    /// `use` paths every generated file needs.
    pub imports: Vec<String>,
    /// Expressions for the names a body uses for theme values, such as `color.primary`.
    /// They can use `cx`.
    #[serde(default)]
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
