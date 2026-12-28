//! The states of the view: which ones there are, and what changes with them.

use std::path::Path;

use gpui::{Context, Div, ParentElement, SharedString, Styled, div, px};
use gpui_ve::{Content, Field, Node, States};

use crate::document::Document;
use crate::editor::Editor;
use crate::panels::controls::{Choice, field, list, options};
use crate::property::Property;
use crate::theme;
use crate::ui::{row, section};

/// Where the states of the view come from.
pub(super) fn source(document: &Document, editor: &Editor, cx: &Context<Editor>) -> Div {
    let states = document.component().states.as_ref();
    let mut section = section("States");
    // The view can say its file from another folder, so only the end is the same.
    let is_chosen = |file: &str, name: &str| {
        states.is_some_and(|it| it.name == name && Path::new(file).ends_with(&it.file))
    };
    let known = &editor.catalogs().shelf.states;
    if !known.is_empty() {
        let is_none = states.is_none();
        let mut choices = vec![Choice::new("None", is_none, |component, _| {
            component.states = None;
            Some(())
        })];
        choices.extend(known.iter().map(|(file, name)| {
            let chosen = States {
                file: file.clone(),
                name: name.clone(),
            };
            let label = format!("{name}  ·  {}", file.trim_start_matches("src/"));
            Choice::new(label, is_chosen(file, name), move |component, _| {
                component.states = Some(chosen.clone());
                Some(())
            })
        }));
        if !choices.iter().any(Choice::is_on) {
            choices.insert(0, Choice::new("Another one", true, |_, _| Some(())));
        }
        section = section.child(row("Project").child(list("project type", choices, editor, cx)));
    }
    section = section.child(row("File").child(field(Property::StatesFile, "", editor, cx)));
    if let Some(states) = states {
        let mut choices: Vec<_> = document
            .state_types()
            .iter()
            .map(|ty| {
                let name = ty.name.clone();
                Choice::new(
                    ty.name.clone(),
                    ty.name == states.name,
                    move |component, _| {
                        component.states.as_mut()?.name = name.clone();
                        Some(())
                    },
                )
            })
            .collect();
        if !choices.iter().any(|choice| choice.is_on()) {
            let name = if states.name.is_empty() {
                "Choose".to_owned()
            } else {
                states.name.clone()
            };
            choices.insert(0, Choice::new(name, true, |_, _| Some(())));
        }
        section = section.child(row("Type").child(list("state type", choices, editor, cx)));
    } else {
        section = section.child(hint(
            "A Rust file with an enum, such as src/profile.rs. Each variant has its screen.",
        ));
    }
    if let Some(error) = document.state_error() {
        let error = SharedString::from(error.to_owned());
        section = section.child(div().text_color(theme::error()).child(error));
    }
    section
}

/// What there is in the state that is being changed.
pub(super) fn state(document: &Document, editor: &Editor, cx: &Context<Editor>) -> Option<Div> {
    let state = document.state()?;
    let name = &state.name;
    let mut section = section(format!("State {name}"));
    if state.is_gone {
        let name = name.clone();
        let delete = Choice::new("Delete what is only in it", false, move |component, _| {
            component.remove_state(&name)
        });
        section = section
            .child(hint("It is not in the code any more."))
            .child(options([delete], cx));
    }
    let fields = state.variant.iter().flat_map(|variant| &variant.fields);
    section = section.children(data(fields, 0));
    let is_missing = document
        .component()
        .body
        .as_ref()
        .is_some_and(|body| lacks(body, name));
    let designed = document.component().designed_states();
    let others: Vec<_> = designed.into_iter().filter(|it| it != name).collect();
    if is_missing && !others.is_empty() {
        let mut choices = vec![Choice::new("Choose", true, |_, _| Some(()))];
        choices.extend(others.into_iter().map(|from| {
            let to = name.clone();
            Choice::new(from.clone(), false, move |component, _| {
                component.copy_state(&from, &to)
            })
        }));
        section = section.child(row("Start from").child(list("start from", choices, editor, cx)));
    }
    Some(section)
}

/// The data and what is in it, each one with its type.
fn data<'a>(fields: impl IntoIterator<Item = &'a Field>, level: usize) -> Vec<Div> {
    let mut rows = Vec::new();
    for field in fields {
        let mut ty = field.ty.clone();
        if field.is_private {
            ty.push_str(", private");
        }
        rows.push(
            div()
                .flex()
                .gap_2()
                .pl(px(12. * level as f32))
                .child(SharedString::from(field.name.clone()))
                .child(div().text_color(theme::dim()).child(SharedString::from(ty))),
        );
        rows.extend(data(&field.fields, level + 1));
    }
    rows
}

/// Whether the node changes with the state.
pub(super) fn node(node: &Node, document: &Document, cx: &Context<Editor>) -> Option<Div> {
    let now = &document.state()?.name;
    let path = document.selected()?;
    if path[0] != 0 {
        return None;
    }
    let section = section("Changes");
    if let Some(state) = document.state_of(path) {
        return Some(section.child(hint(format!("It is only in {state}."))));
    }
    if node.element != "div" {
        return Some(section.child(hint("It is the same in all the states.")));
    }
    let choice = |name, by_state| {
        let now = now.clone();
        Choice::new(name, node.by_state == by_state, move |component, path| {
            component.set_by_state(path, by_state, &now)
        })
    };
    let choices = options([choice("Never", false), choice("By state", true)], cx);
    Some(section.child(row("What is in it").child(choices)))
}

/// Whether something that changes with the state has nothing for this one.
fn lacks(node: &Node, state: &str) -> bool {
    node.by_state && !node.has_state(state)
        || node.children().iter().any(|child| match child {
            Content::Node(child) => lacks(child, state),
            _ => false,
        })
}

pub(crate) fn hint(text: impl Into<SharedString>) -> Div {
    div().text_color(theme::dim()).child(text.into())
}
