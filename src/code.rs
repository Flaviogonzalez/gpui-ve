//! How a catalog writes a component in Rust.
//!
//! The templates are Rust with `{name}` where something goes. They are not parsed here: what
//! proves them right is compiling what they write (see `docs/schema.md`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Code {
    /// `use` paths, besides those of the catalog.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
    /// The expression that creates it, such as `Button::new({id})`. Each `{name}` is a property
    /// written as an argument, or a state.
    pub create: String,
    /// By property. Every property has one, except the style, which is always GPUI's methods.
    pub write: BTreeMap<String, Write>,
    /// By command. A statement that can use `window`, `cx` and `{state}` names.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub commands: BTreeMap<String, String>,
}

/// How one property is written. `on` is the state that takes it. Without `on`, the component does.
///
/// What a state takes is only its starting value: the state is created once, so changing the
/// property later does nothing.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "as", rename_all = "snake_case", deny_unknown_fields)]
pub enum Write {
    /// Value: a call in the chain, with `{value}`. Event: the same, with `{handler}`.
    Method {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        code: String,
    },
    /// Value: an argument of `create`. Slot: the same, with `{element}`, and it can't be empty.
    Argument {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        code: String,
        /// What goes in its place when the property has no value.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        absent: Option<String>,
    },
    /// Choice: a different text for each option. It is an argument if `create` has a place for it,
    /// and a call in the chain if not.
    Options {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        code: BTreeMap<String, String>,
    },
    /// Bool: a call that is only there when it is true.
    Flag {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        code: String,
    },
    /// List: `item` says how to write each one, as if it was a component. `code` puts them in their
    /// place: with `{item}` it is a call for each, and with `{items}` it has all of them,
    /// separated by commas. It is an argument if `create` has a place for it.
    Items {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        code: String,
        item: Box<Code>,
    },
    /// The items inside of an item. They are written like it, and `code` is as in `Items`.
    Nested { code: String },
    /// Slot: a call for each element, with `{element}`.
    Child { code: String },
    /// Slot: a call that takes a closure, with `{children}` where the calls of `child` go. The
    /// closure outlives the render, so it can't borrow the view.
    Builder { code: String, child: String },
    /// Event: a subscription to what the state `on` emits. `pattern` can bind the arguments.
    Subscribe {
        on: String,
        event: String,
        pattern: String,
    },
    /// State: the type of the field that keeps it, and the expression that creates it. `{chain}`
    /// is where the methods written on it go.
    Keep {
        #[serde(rename = "type")]
        ty: String,
        create: String,
    },
}

impl Write {
    pub fn on(&self) -> Option<&str> {
        match self {
            Write::Method { on, .. }
            | Write::Argument { on, .. }
            | Write::Options { on, .. }
            | Write::Flag { on, .. }
            | Write::Items { on, .. } => on.as_deref(),
            Write::Subscribe { on, .. } => Some(on),
            _ => None,
        }
    }
}

/// The names between braces in a template, such as `id` in `Button::new({id})`. Braces with
/// anything else inside are Rust.
pub(crate) fn placeholders(template: &str) -> impl Iterator<Item = &str> {
    template.split('{').skip(1).filter_map(|rest| {
        let (name, _) = rest.split_once('}')?;
        let is_name = !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_');
        is_name.then_some(name)
    })
}
