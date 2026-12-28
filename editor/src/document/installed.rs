//! The components of the project that come from a catalog, and what each one looks like with the
//! properties that a copy gives it.
//!
//! It is their code that says it, and following it takes a while. So whoever draws takes what
//! there is, and what is missing is left here to be asked for.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use gpui_ve::{Component, Content, Drawn, Node};
use serde_json::Value;

use crate::style;

/// The properties that a copy gives, by their names.
pub type Given = BTreeMap<String, Value>;

/// Something that is not known yet.
#[derive(Clone, Debug)]
pub struct Wanted {
    pub component: Component,
    pub given: Given,
}

/// A component without properties, because they are already in its body. The body is missing when
/// there is nothing to see in it.
pub struct Look {
    pub component: Component,
    /// Everything in its code could be followed.
    pub is_whole: bool,
}

#[derive(Default)]
pub struct Installed {
    components: Vec<Component>,
    looks: BTreeMap<String, Look>,
    /// The last one that was seen of each component, for while the next one arrives.
    last: BTreeMap<String, String>,
    asked: RefCell<BTreeSet<String>>,
    wanted: RefCell<Vec<Wanted>>,
    /// How many times the code was read.
    times: usize,
}

fn key(name: &str, given: &Given) -> String {
    let given = serde_json::to_string(given).expect("it is only data");
    format!("{name} {given}")
}

impl Installed {
    pub fn components(&self) -> &[Component] {
        &self.components
    }

    pub fn find(&self, name: &str) -> Option<&Component> {
        self.components.iter().find(|it| it.name == name)
    }

    /// Its code can be another one, so all has to be asked again.
    pub fn set(&mut self, components: Vec<Component>) {
        self.components = components;
        self.asked.take();
        self.wanted.take();
        self.times += 1;
    }

    pub fn times(&self) -> usize {
        self.times
    }

    /// What a component looks like. If it is not known, it is asked for, and until then it is as
    /// it was the last time.
    pub fn look(&self, name: &str, given: &Given) -> Option<&Look> {
        let component = self.find(name)?;
        let key = key(name, given);
        if self.asked.borrow_mut().insert(key.clone()) {
            self.wanted.borrow_mut().push(Wanted {
                component: component.clone(),
                given: given.clone(),
            });
        }
        let look = self.looks.get(&key);
        look.or_else(|| self.looks.get(self.last.get(name)?))
    }

    /// What was asked for since the last time.
    pub fn wanted(&self) -> Vec<Wanted> {
        self.wanted.take()
    }

    pub fn show(&mut self, wanted: Wanted, drawn: Drawn) {
        let name = wanted.component.name;
        let key = key(&name, &wanted.given);
        let mut body = drawn.body;
        if let Some(body) = &mut body {
            clean(body);
        }
        let body = body.filter(is_seen);
        let component = Component {
            name: name.clone(),
            properties: Vec::new(),
            code: None,
            body,
            ..wanted.component
        };
        self.last.insert(name, key.clone());
        let is_whole = drawn.notes.is_empty();
        self.looks.insert(
            key,
            Look {
                component,
                is_whole,
            },
        );
    }
}

fn nodes(node: &Node) -> impl Iterator<Item = &Node> {
    let contents = node.slots.values().flatten();
    contents.filter_map(|content| match content {
        Content::Node(node) => Some(&**node),
        _ => None,
    })
}

/// Leaves only what can be drawn. The code also calls what is not of a style.
fn clean(node: &mut Node) {
    for rule in &mut node.style {
        rule.apply.retain(|method| {
            let mut calls = method.calls().into_iter();
            calls.all(|(name, value)| style::apply(Default::default(), name, value).is_ok())
        });
    }
    for content in node.slots.values_mut().flatten() {
        if let Content::Node(node) = content {
            clean(node);
        }
    }
}

/// Whether there is something to see in it. Many components only place what is put in them.
fn is_seen(node: &Node) -> bool {
    let has_text = node.children().iter().any(|content| match content {
        Content::Text(text) => !text.is_empty(),
        Content::Node(_) => false,
        _ => true,
    });
    has_text || style::is_seen(&style::resolve(node)) || nodes(node).any(is_seen)
}
