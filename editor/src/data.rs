//! What can take data of the state, and how the view says it.
//!
//! What a style method takes is known by calling it, so none of them is named here.

use gpui_ve::{Component, Condition, Content, Data, DataType, Method, Node, StyleRule, StyleValue};

use crate::property::Property;
use crate::style;

const INVISIBLE: &str = "invisible";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// What a text says.
    Text,
    /// Whether a node is seen. As when it is chosen by hand, it still takes its space.
    Visible,
    Style(&'static str, DataType),
}

impl Target {
    /// Nothing when no data can be given to it as it is.
    pub fn of(property: Property) -> Option<Self> {
        if property == Property::Text {
            return Some(Self::Text);
        }
        let method = property.method()?;
        Some(Self::Style(method, style::data_type(method)?))
    }

    pub fn ty(self) -> DataType {
        match self {
            Self::Text => DataType::Text,
            Self::Visible => DataType::Bool,
            Self::Style(_, ty) => ty,
        }
    }

    /// The data it has now.
    pub fn read(self, component: &Component, path: &[usize]) -> Option<String> {
        match self {
            Self::Text => match component.content(path)? {
                Content::Data(data) => Some(data.clone()),
                _ => None,
            },
            Self::Visible => {
                let mut rules = component.node(path)?.style.iter();
                rules.find_map(visible).map(str::to_owned)
            }
            Self::Style(method, _) => in_style(component.node(path)?, method),
        }
    }

    /// Gives it some data in place of what it had, or takes it out.
    pub fn write(
        self,
        component: &mut Component,
        path: &[usize],
        data: Option<&str>,
    ) -> Option<()> {
        match self {
            Self::Text => {
                let content = component.content_mut(path)?;
                match (data, &*content) {
                    (Some(data), _) => *content = Content::Data(data.into()),
                    (None, Content::Data(old)) => *content = Content::Text(old.clone()),
                    _ => {}
                }
            }
            Self::Visible => {
                let node = component.node_mut(path)?;
                style::clear(node, (INVISIBLE, None));
                node.style.retain(|rule| visible(rule).is_none());
                node.style.extend(data.map(|data| StyleRule {
                    conditions: vec![Condition::Not(Box::new(Condition::Data(data.into())))],
                    apply: vec![Method::Plain(INVISIBLE.into())],
                }));
            }
            Self::Style(method, _) => {
                let node = component.node_mut(path)?;
                let value = |data: &str| StyleValue::Data(Data { data: data.into() });
                match data {
                    Some(data) => style::set(node, (method, Some(value(data)))),
                    None => style::clear(node, (method, Some(value("")))),
                }
            }
        }
        Some(())
    }
}

/// The data that says whether the node is seen, if that is what the rule is for.
pub(crate) fn visible(rule: &StyleRule) -> Option<&str> {
    let ([Condition::Not(condition)], [Method::Plain(method)]) =
        (&rule.conditions[..], &rule.apply[..])
    else {
        return None;
    };
    match &**condition {
        Condition::Data(data) if method == INVISIBLE => Some(data),
        _ => None,
    }
}

/// The data that a style method takes when no condition holds.
pub(crate) fn in_style(node: &Node, method: &str) -> Option<String> {
    let rules = node.style.iter().filter(|rule| rule.conditions.is_empty());
    let mut calls = rules.flat_map(|rule| &rule.apply).flat_map(Method::calls);
    match calls.rfind(|call| call.0 == method)?.1? {
        StyleValue::Data(data) => Some(data.data.clone()),
        _ => None,
    }
}

/// All the data that a node uses for itself, and as what.
pub(crate) fn used(node: &Node) -> Vec<(String, DataType)> {
    let rules = node.style.iter();
    let conditions = rules.clone().flat_map(|rule| &rule.conditions);
    let conditions = node.conditions.iter().chain(conditions);
    let conditions = conditions.filter_map(|condition| {
        let mut condition = condition;
        while let Condition::Not(other) = condition {
            condition = other;
        }
        match condition {
            Condition::Data(data) => Some((data.clone(), DataType::Bool)),
            _ => None,
        }
    });
    let calls = rules.flat_map(|rule| &rule.apply).flat_map(Method::calls);
    let styles = calls.filter_map(|(name, value)| match value? {
        StyleValue::Data(data) => Some((data.data.clone(), style::data_type(name)?)),
        _ => None,
    });
    conditions.chain(styles).collect()
}
