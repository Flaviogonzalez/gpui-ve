//! What makes a component of a node, and what can be done with it and its copies.

use gpui::{Context, Div, ParentElement, Styled, div};
use gpui_ve::{Component, Content, Input, Kind, Node, Type};
use serde_json::Value;

use super::states::hint;
use crate::document::Document;
use crate::editor::Editor;
use crate::panels::controls::{Choice, button, field, list, options, switch};
use crate::property::Property;
use crate::ui::{row, section};

/// Whether a text of a component is the same in all of its copies.
pub(super) fn text(content: &Content, document: &Document, cx: &Context<Editor>) -> Option<Div> {
    if document.selected()?[0] == 0 {
        return None;
    }
    let is_of_copy = match content {
        Content::Text(_) => false,
        Content::Property(_) => true,
        _ => return None,
    };
    let names = ["The same", "Of each one"];
    let choices = switch(names, is_of_copy, Editor::set_text_of_copy, cx);
    let section = section("In the copies").child(div().flex().child(choices));
    Some(if is_of_copy {
        section.child(hint(
            "Each copy can say its own. The ones that don't say this one.",
        ))
    } else {
        section
    })
}

pub(super) fn copies(
    node: &Node,
    document: &Document,
    editor: &Editor,
    cx: &Context<Editor>,
) -> Option<Div> {
    let path = document.selected()?;
    let buttons = div().flex().gap_2();
    if let Some(original) = document.original(node) {
        let name = &node.element;
        let text = format!("It changes with {name}. What is said here is only of this copy.");
        let buttons = buttons
            .child(button("Go to component", Editor::show_original, cx))
            .child(button("Detach", Editor::detach, cx));
        let texts = document.components()[original].texts();
        let texts = texts.into_iter().enumerate().map(|(index, name)| {
            let name = name.replace('_', " ");
            row(name).child(field(Property::TextOfCopy(index), "", editor, cx))
        });
        let section = section("Copy").child(hint(text)).children(texts);
        return Some(section.child(buttons));
    }
    if let [root] = path {
        let text = match document.copies(*root) {
            0 => "It has no copies. Dragged into the view, it is no longer apart.".to_owned(),
            1 => "It has 1 copy, which changes with it.".to_owned(),
            count => format!("It has {count} copies, which change with it."),
        };
        let buttons = buttons.child(button("Put a copy in the view", Editor::use_component, cx));
        return Some(section("Copies").child(hint(text)).child(buttons));
    }
    if let Some(component) = document.installed(node) {
        return Some(installed(node, component, editor, cx));
    }
    if node.element != "div" {
        let text = "It is not in the project, so nothing else is known of it.";
        return Some(section("Component").child(hint(text)));
    }
    let section = section("Component");
    Some(match document.why_not_component() {
        Some(why) => section.child(hint(why)),
        None => section.child(buttons.child(button("Make component", Editor::make_component, cx))),
    })
}

/// What a component of the project says it can receive. What is a value that can be written or
/// chosen here has its control, and the rest only its name.
fn installed(node: &Node, component: &Component, editor: &Editor, cx: &Context<Editor>) -> Div {
    let mut section = section("Component");
    let description = component.description.lines().next().unwrap_or_default();
    if !description.is_empty() {
        section = section.child(hint(description.to_owned()));
    }
    let texts = component.texts();
    let mut others = Vec::new();
    for property in &component.properties {
        let name = &property.name;
        let shown = name.replace('_', " ");
        let (ty, default) = match &property.kind {
            Kind::Value { ty, default, .. } => (ty, default.as_ref()),
            _ => {
                others.push(shown);
                continue;
            }
        };
        let given = match node.properties.get(name) {
            Some(Input::Literal(value)) => Some(value),
            _ => None,
        };
        let now = given.or(default);
        // What is as it would be without saying it is not said.
        let choice = |label: &str, value: Value| {
            let (name, is_default) = (name.clone(), default == Some(&value));
            Choice::new(label.to_owned(), now == Some(&value), move |owner, path| {
                let given = &mut owner.node_mut(path)?.properties;
                if is_default {
                    given.remove(&name);
                } else {
                    given.insert(name.clone(), Input::Literal(value.clone()));
                }
                Some(())
            })
        };
        let control = match ty {
            Type::Text => {
                let index = texts.iter().position(|text| text == name);
                let index = index.unwrap_or_default();
                div()
                    .flex_1()
                    .flex()
                    .child(field(Property::TextOfCopy(index), "", editor, cx))
            }
            Type::Bool => {
                let choices = [choice("No", false.into()), choice("Yes", true.into())];
                div().flex_1().flex().child(options(choices, cx))
            }
            Type::Choice(values) => {
                let mut choices: Vec<_> = values
                    .iter()
                    .map(|value| choice(value, value.as_str().into()))
                    .collect();
                if now.is_none() {
                    choices.insert(0, Choice::new("Not said", true, |_, _| Some(())));
                }
                let id = format!("property {name}");
                div().flex_1().flex().child(list(&id, choices, editor, cx))
            }
            // The editor is the one that gives it.
            Type::Id => continue,
            _ => {
                others.push(shown);
                continue;
            }
        };
        section = section.child(row(shown).child(control));
    }
    if !others.is_empty() {
        section = section.child(hint(format!("It also has {}.", others.join(", "))));
    }
    section
}
