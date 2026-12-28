//! What makes a component of a node, and what can be done with it and its copies.

use gpui::{Context, Div, ParentElement, Styled, div};
use gpui_ve::{Content, Node};

use super::states::hint;
use crate::document::Document;
use crate::editor::Editor;
use crate::panels::controls::{button, field, switch};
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
    if node.element != "div" {
        return None;
    }
    let section = section("Component");
    Some(match document.why_not_component() {
        Some(why) => section.child(hint(why)),
        None => section.child(buttons.child(button("Make component", Editor::make_component, cx))),
    })
}
