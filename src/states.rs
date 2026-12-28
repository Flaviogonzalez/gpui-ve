//! The states a view can be in. They are the variants of a type of the user's code: here they are
//! only read, and a body says what is there in each one.

use quote::ToTokens;
use serde::{Deserialize, Serialize};
use syn::{Fields, Item};

use crate::{Component, Condition, Content, Node};

/// Where the type is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct States {
    /// It is looked for from the folder of the view, and then from each one that has it.
    pub file: String,
    /// The name of the type. Empty while it is not chosen.
    #[serde(default, rename = "type", skip_serializing_if = "String::is_empty")]
    pub name: String,
}

/// A type that says in which state something is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateType {
    pub name: String,
    /// In the order of the code.
    pub variants: Vec<Variant>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    pub name: String,
    /// The data that is there in this state: its name, or its position, and its type.
    pub fields: Vec<(String, String)>,
}

/// The types of a file that have states: each `enum`, and each other name for a `Result` or an
/// `Option`.
pub fn state_types(code: &str) -> syn::Result<Vec<StateType>> {
    let mut types = Vec::new();
    add(&syn::parse_file(code)?.items, &mut types);
    Ok(types)
}

fn add(items: &[Item], types: &mut Vec<StateType>) {
    for item in items {
        match item {
            Item::Enum(item) => types.push(StateType {
                name: item.ident.to_string(),
                variants: item
                    .variants
                    .iter()
                    .map(|variant| Variant {
                        name: variant.ident.to_string(),
                        fields: fields(&variant.fields),
                    })
                    .collect(),
            }),
            Item::Type(item) => {
                if let Some(variants) = of_std(&item.ty) {
                    let name = item.ident.to_string();
                    types.push(StateType { name, variants });
                }
            }
            Item::Mod(item) => {
                if let Some((_, items)) = &item.content {
                    add(items, types);
                }
            }
            _ => {}
        }
    }
}

fn fields(fields: &Fields) -> Vec<(String, String)> {
    let fields = fields.iter().enumerate().map(|(index, field)| {
        let name = field.ident.as_ref();
        let name = name.map_or(index.to_string(), ToString::to_string);
        (name, text(&field.ty))
    });
    fields.collect()
}

/// A `Result` of another crate can have its error already said, so only what is seen is there.
fn of_std(ty: &syn::Type) -> Option<Vec<Variant>> {
    let syn::Type::Path(path) = ty else {
        return None;
    };
    let last = path.path.segments.last()?;
    let names = match last.ident.to_string().as_str() {
        "Result" => ["Ok", "Err"],
        "Option" => ["Some", "None"],
        _ => return None,
    };
    let syn::PathArguments::AngleBracketed(arguments) = &last.arguments else {
        return None;
    };
    let mut arguments = arguments.args.iter();
    let variants = names.map(|name| Variant {
        name: name.into(),
        fields: arguments
            .next()
            .map(|argument| ("0".into(), text(argument)))
            .into_iter()
            .collect(),
    });
    Some(variants.into())
}

/// As it is usually written.
fn text(ty: &impl ToTokens) -> String {
    let mut text = ty.to_token_stream().to_string();
    for (from, to) in [
        (" :: ", "::"),
        (":: ", "::"),
        (" < ", "<"),
        (" >", ">"),
        (" ,", ","),
        ("& ", "&"),
        ("( ", "("),
        (" )", ")"),
        ("[ ", "["),
        (" ]", "]"),
        (" ;", ";"),
    ] {
        text = text.replace(from, to);
    }
    text
}

impl Node {
    /// The state this is of. Nothing when it is there in all of them.
    pub fn state(&self) -> Option<&str> {
        self.conditions
            .iter()
            .find_map(|condition| match condition {
                Condition::State(state) => Some(state.as_str()),
                _ => None,
            })
    }

    /// From now on it is only of this state, or of all.
    pub fn set_state(&mut self, state: Option<&str>) {
        self.conditions
            .retain(|condition| !matches!(condition, Condition::State(_)));
        if let Some(state) = state {
            self.conditions.push(Condition::State(state.into()));
        }
    }

    /// Whether it has something of its own for this state.
    pub fn has_state(&self, state: &str) -> bool {
        self.children().iter().any(|child| is_of(child, state))
    }

    /// All in it that changes with the state, itself included.
    fn by_state(&mut self, change: &mut dyn FnMut(&mut Node)) {
        if self.by_state {
            change(self);
        }
        for content in self.slots.values_mut().flatten() {
            if let Content::Node(node) = content {
                node.by_state(change);
            }
        }
    }
}

/// Only an element can be of a state.
fn is_of(content: &Content, state: &str) -> bool {
    matches!(content, Content::Node(node) if node.state() == Some(state))
}

impl Component {
    /// The states that have something of their own, in the order in which they are found.
    pub fn designed_states(&self) -> Vec<String> {
        fn look(node: &Node, states: &mut Vec<String>) {
            if let Some(state) = node.state()
                && !states.iter().any(|known| known == state)
            {
                states.push(state.to_owned());
            }
            for content in node.slots.values().flatten() {
                if let Content::Node(node) = content {
                    look(node, states);
                }
            }
        }
        let mut states = Vec::new();
        if let Some(body) = &self.body {
            look(body, &mut states);
        }
        states
    }

    /// Makes what is in a `div` change with the state, or be the same in all. What it has now is
    /// for `state`, and it is also what stays.
    pub fn set_by_state(&mut self, path: &[usize], by_state: bool, state: &str) -> Option<()> {
        let node = self.node_mut(path).filter(|node| node.element == "div")?;
        if node.by_state == by_state {
            return Some(());
        }
        node.by_state = by_state;
        let Some(children) = node.slots.get_mut("children") else {
            return Some(());
        };
        if by_state {
            for child in children {
                child.wrap().set_state(Some(state));
            }
            return Some(());
        }
        children.retain(|child| match child {
            Content::Node(node) => node.state().is_none_or(|of| of == state),
            _ => true,
        });
        for child in children.iter_mut() {
            if let Content::Node(node) = child {
                node.set_state(None);
            }
        }
        if children.is_empty() {
            node.slots.remove("children");
        }
        Some(())
    }

    /// Starts a state from what another one has, in each place where it has nothing yet.
    pub fn copy_state(&mut self, from: &str, to: &str) -> Option<()> {
        self.body.as_mut()?.by_state(&mut |node| {
            if node.has_state(to) {
                return;
            }
            let Some(children) = node.slots.get_mut("children") else {
                return;
            };
            let copies = children.iter().filter(|child| is_of(child, from));
            let mut copies: Vec<_> = copies.cloned().collect();
            for copy in &mut copies {
                copy.wrap().set_state(Some(to));
            }
            children.extend(copies);
        });
        Some(())
    }

    /// Takes out all that is only of a state.
    pub fn remove_state(&mut self, state: &str) -> Option<()> {
        self.body.as_mut()?.by_state(&mut |node| {
            if let Some(children) = node.slots.get_mut("children") {
                children.retain(|child| !is_of(child, state));
                if children.is_empty() {
                    node.slots.remove("children");
                }
            }
        });
        Some(())
    }
}

impl Content {
    /// As an element. What is not one, such as a text, goes in a `div`.
    pub fn wrap(&mut self) -> &mut Node {
        if !matches!(self, Content::Node(_)) {
            let mut node = Box::new(Node {
                element: "div".into(),
                ..Node::default()
            });
            let content = std::mem::replace(self, Content::Text(String::new()));
            node.slots.insert("children".into(), vec![content]);
            *self = Content::Node(node);
        }
        match self {
            Content::Node(node) => node,
            _ => unreachable!("it was just made one"),
        }
    }
}
