//! Components that use others. What uses one has no body of its own, only its name and what is
//! different, so a change to the component is seen wherever it is.

use std::collections::BTreeMap;

use crate::{Catalog, Component, Condition, Content, Input, Kind, Node, Property, Type};

impl Node {
    /// This node and all that are in it.
    pub fn all(&self) -> Vec<&Node> {
        let mut all = vec![self];
        for content in self.slots.values().flatten() {
            if let Content::Node(node) = content {
                all.extend(node.all());
            }
        }
        all
    }

    /// Whether something else can be put in it.
    pub fn takes_more(&self) -> bool {
        self.element == "div" && !self.locked
    }

    fn each_mut(&mut self, change: &mut impl FnMut(&mut Node) -> Option<()>) -> Option<()> {
        for content in self.slots.values_mut().flatten() {
            if let Content::Node(node) = content {
                node.each_mut(change)?;
            }
        }
        change(self)
    }
}

impl Catalog {
    /// How many times a component is used by the others.
    pub fn uses(&self, name: &str) -> usize {
        let bodies = self.components.iter().filter_map(|it| it.body.as_ref());
        let nodes = bodies.flat_map(Node::all);
        nodes.filter(|node| node.element == name).count()
    }

    /// Whether `name` is one of those that a component is made of, or that they are made of.
    pub fn is_made_of(&self, component: &str, name: &str) -> bool {
        let mut seen = vec![component];
        let mut next = 0;
        while let Some(component) = seen.get(next) {
            next += 1;
            let body = self.component(component).and_then(|it| it.body.as_ref());
            for node in body.map(Node::all).unwrap_or_default() {
                if node.element == name {
                    return true;
                }
                if !seen.contains(&&node.element[..]) {
                    seen.push(&node.element);
                }
            }
        }
        false
    }

    /// Changes the name of a component everywhere.
    pub fn rename(&mut self, from: &str, to: &str) {
        for component in &mut self.components {
            if component.name == from {
                component.name = to.into();
            }
            if let Some(body) = &mut component.body {
                body.each_mut(&mut |node| {
                    if node.element == from {
                        node.element = to.into();
                    }
                    Some(())
                });
            }
        }
    }

    /// The same as a node that uses a component, without using it. Nothing when it doesn't use one
    /// with a body, or its body asks for a property that is not a text.
    pub fn detached(&self, node: &Node) -> Option<Node> {
        detached(self.component(&node.element)?, node)
    }

    /// Takes a property out of a component, and what its copies give it.
    pub fn remove_property(&mut self, component: &str, name: &str) {
        for other in &mut self.components {
            if other.name == component {
                other.properties.retain(|property| property.name != name);
            }
            if let Some(body) = &mut other.body {
                body.each_mut(&mut |node| {
                    if node.element == component {
                        node.properties.remove(name);
                    }
                    Some(())
                });
            }
        }
    }

    /// Leaves what uses this component with a body of its own.
    pub fn detach_all(&mut self, name: &str) -> Option<()> {
        let used = self.component(name)?.clone();
        let mut bodies = self.components.iter_mut().filter_map(|it| it.body.as_mut());
        bodies.try_for_each(|body| {
            body.each_mut(&mut |node| {
                if node.element == name {
                    *node = detached(&used, node)?;
                }
                Some(())
            })
        })
    }
}

fn detached(component: &Component, node: &Node) -> Option<Node> {
    let mut body = component.body.clone()?;
    component.settle(&mut body, &node.properties)?;
    body.place = node.place.clone();
    body.conditions.extend(node.conditions.iter().cloned());
    // What is different is said later, so it wins.
    body.style.extend(node.style.iter().cloned());
    Some(body)
}

impl Component {
    /// The names of the properties that are a text, in order.
    pub fn texts(&self) -> Vec<&str> {
        let texts = self.properties.iter().filter(|it| is_text(it));
        texts.map(|property| property.name.as_str()).collect()
    }

    /// The text that a property has when it receives nothing.
    pub fn default_text(&self, name: &str) -> Option<&str> {
        match &self.property(name).filter(|it| is_text(it))?.kind {
            Kind::Value { default, .. } => default.as_ref()?.as_str(),
            _ => None,
        }
    }

    pub fn set_default_text(&mut self, name: &str, text: &str) -> Option<()> {
        let mut properties = self.properties.iter_mut();
        let property = properties.find(|it| it.name == name && is_text(it))?;
        match &mut property.kind {
            Kind::Value {
                default, required, ..
            } => {
                *default = Some(text.into());
                *required = false;
                Some(())
            }
            _ => None,
        }
    }

    /// Whether the body shows this property, or gives it to another component.
    pub fn shows(&self, name: &str) -> bool {
        let nodes = self.body.as_ref().map(Node::all).unwrap_or_default();
        nodes.into_iter().any(|node| {
            let mut contents = node.slots.values().flatten();
            let mut inputs = node.properties.values();
            contents.any(|it| matches!(it, Content::Property(shown) if shown == name))
                || inputs.any(|it| matches!(it, Input::Property(given) if given == name))
        })
    }

    /// Something of the body is going to be out of it, so the texts it takes from the properties
    /// are written in it: what they receive, or their default value. Nothing when it asks for
    /// something else.
    pub fn settle(&self, node: &mut Node, given: &BTreeMap<String, Input>) -> Option<()> {
        node.each_mut(&mut |node| {
            let rules = node.style.iter().flat_map(|rule| &rule.conditions);
            if node.conditions.iter().chain(rules).any(asks) {
                return None;
            }
            for content in node.slots.values_mut().flatten() {
                self.settle_content(content, given)?;
            }
            for input in node.properties.values_mut() {
                if let Input::Property(name) = input {
                    *input = self.received(name, given)?;
                }
            }
            Some(())
        })
    }

    /// The same for what is not a node.
    pub fn settle_content(
        &self,
        content: &mut Content,
        given: &BTreeMap<String, Input>,
    ) -> Option<()> {
        match content {
            Content::Property(name) => {
                *content = match self.received(name, given)? {
                    Input::Property(name) => Content::Property(name),
                    Input::Literal(value) => Content::Text(value.as_str()?.to_owned()),
                    Input::Handler(_) => return None,
                };
                Some(())
            }
            Content::Slot(_) => None,
            _ => Some(()),
        }
    }

    fn received(&self, name: &str, given: &BTreeMap<String, Input>) -> Option<Input> {
        let default = || Some(Input::Literal(self.default_text(name)?.into()));
        given.get(name).cloned().or_else(default)
    }
}

fn is_text(property: &Property) -> bool {
    matches!(property.kind, Kind::Value { ty: Type::Text, .. })
}

/// Whether a condition asks for a property.
fn asks(condition: &Condition) -> bool {
    match condition {
        Condition::Is(..) | Condition::Has(_) => true,
        Condition::Not(other) => asks(other),
        _ => false,
    }
}
