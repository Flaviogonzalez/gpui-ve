//! Turns the body of a component into elements of GPUI.

use std::collections::BTreeSet;

use gpui::{AnyElement, Axis, Div, IntoElement, ParentElement, SharedString, Styled, div, px, rgb};
use gpui_ve::{Component, Condition, Content, Grid, Input, Kind, Layout, Node, Place, StyleValue};
use serde_json::Value;

use super::Shown;
use super::track::Areas;
use crate::document::{Document, Given, Installed, Path};
use crate::{style, theme};

/// What could not be drawn as it is described.
pub type Notes = BTreeSet<String>;

/// A component at rest, with the default value of each property. While the button of the mouse is
/// down it also finds out what is needed to know where a node can be dropped.
pub(super) fn draw(
    document: &Document,
    shown: &Shown,
    lost: &[(Path, String)],
    areas: &Areas,
    zoom: f32,
    is_pressed: bool,
    dragged: Option<&[usize]>,
) -> Option<AnyElement> {
    let component = shown.component;
    let mut drawing = Drawing {
        components: document.components(),
        installed: document.catalogs(),
        component,
        given: Given::new(),
        state: shown.state.map(|state| &state.name[..]),
        lost,
        is_ghost: false,
        is_copy: false,
        areas,
        zoom,
        is_pressed,
        dragged,
        notes: Notes::new(),
    };
    let body = component.body.as_ref()?;
    Some(drawing.node(body, &[shown.root]))
}

pub fn notes(document: &Document) -> Notes {
    let components = document.components();
    let mut notes = Notes::new();
    for component in components {
        notes.extend(notes_of(component, components, document.catalogs()));
    }
    notes
}

fn notes_of(component: &Component, components: &[Component], installed: &Installed) -> Notes {
    let mut drawing = Drawing {
        components,
        installed,
        component,
        given: Given::new(),
        // All of them.
        state: None,
        lost: &[],
        is_ghost: false,
        is_copy: false,
        areas: &Areas::default(),
        zoom: 1.,
        is_pressed: false,
        dragged: None,
        notes: Notes::new(),
    };
    if let Some(body) = &component.body {
        drawing.node(body, &[]);
    }
    drawing.notes
}

struct Drawing<'a> {
    components: &'a [Component],
    installed: &'a Installed,
    /// The one that has what is being drawn.
    component: &'a Component,
    /// What its properties receive, when it is a copy.
    given: Given,
    state: Option<&'a str>,
    /// The data that is not there, with what uses it.
    lost: &'a [(Path, String)],
    /// It takes its space, and it is not seen.
    is_ghost: bool,
    /// It is in a copy of a component, so it is not a part of this body and can't be selected.
    is_copy: bool,
    areas: &'a Areas,
    zoom: f32,
    is_pressed: bool,
    dragged: Option<&'a [usize]>,
    notes: Notes,
}

impl<'a> Drawing<'a> {
    fn node(&mut self, node: &'a Node, path: &[usize]) -> AnyElement {
        let mut element = self.element(node, path);
        if self.dragged == Some(path) {
            element = element.opacity(0.4);
        }
        style::scale(element.style(), self.zoom);
        if self.is_ghost {
            return element.invisible().into_any_element();
        }
        if self.is_copy {
            return element.into_any_element();
        }
        let border = element.style().border_widths.clone();
        self.areas.track(element, path, border).into_any_element()
    }

    /// As it is in the body of the component, with what the node says over it.
    fn copy(&mut self, component: &'a Component, body: &'a Node, node: &'a Node) -> Div {
        if !node.slots.is_empty() {
            let note = format!("what is put in `{}` is not drawn", node.element);
            self.notes.insert(note);
        }
        let given = self.given(node);
        let given = std::mem::replace(&mut self.given, given);
        let owner = std::mem::replace(&mut self.component, component);
        let state = self.state.take();
        let was_copy = std::mem::replace(&mut self.is_copy, true);
        let element = self.element(body, &[]);
        self.is_copy = was_copy;
        self.state = state;
        self.component = owner;
        self.given = given;
        element
    }

    /// What a copy gives to the component.
    fn given(&self, node: &Node) -> Given {
        let given = node.properties.iter().filter_map(|(name, input)| {
            let value = match input {
                Input::Literal(value) => value,
                Input::Property(from) => self.value(from)?,
                Input::Handler(_) => return None,
            };
            Some((name.clone(), value.clone()))
        });
        given.collect()
    }

    /// Not scaled yet.
    fn element(&mut self, node: &'a Node, path: &[usize]) -> Div {
        let is_div = node.element == "div";
        let mut components = self.components.iter();
        let used = components.find(|component| component.name == node.element);
        let used = match used {
            Some(used) => Some(used),
            None if is_div => None,
            None => {
                let look = self.installed.look(&node.element, &self.given(node));
                if look.is_some_and(|look| !look.is_whole && look.component.body.is_some()) {
                    let note = format!("some of what `{}` has is not drawn", node.element);
                    self.notes.insert(note);
                }
                look.map(|look| &look.component)
            }
        };
        let used = used.and_then(|used| Some((used, used.body.as_ref()?)));
        let mut element = if is_div {
            div()
        } else if let Some((component, body)) = used {
            self.copy(component, body, node)
        } else {
            let note = format!("`{}` is not drawn, only its place", node.element);
            self.notes.insert(note);
            placeholder(&node.element)
        };

        for (name, value) in node.layout.iter().flat_map(|layout| layout.calls()) {
            self.style(&mut element, path, name, value.as_ref());
        }
        for (name, value) in node.place.iter().flat_map(|place| place.calls()) {
            self.style(&mut element, path, name, value.as_ref());
        }
        for rule in &node.style {
            if self.holds(&rule.conditions) {
                for (name, value) in rule.apply.iter().flat_map(|method| method.calls()) {
                    self.style(&mut element, path, name, value);
                }
            }
        }

        if is_div {
            for (index, content) in node.children().iter().enumerate() {
                // In a copy nothing has a path.
                let path = if self.is_copy {
                    Path::new()
                } else {
                    [path, &[index]].concat()
                };
                element = element.children(self.content(content, &path));
            }
            if let Some(state) = self.state.filter(|it| node.by_state && !node.has_state(it)) {
                element = self.missing(element, node, state);
            }
        }
        if let Some(Layout::Grid(grid)) = &node.layout
            && self.is_pressed
            && !self.is_copy
        {
            let columns = (1..=grid.columns).map(|number| (Axis::Horizontal, number));
            let rows = (1..=most_rows(grid, node)).map(|number| (Axis::Vertical, number));
            for (axis, number) in columns.chain(rows) {
                element = element.child(self.areas.probe(path, axis, number as i16));
            }
        }
        element
    }

    fn content(&mut self, content: &'a Content, path: &[usize]) -> Option<AnyElement> {
        let text = match content {
            Content::Node(node) if !self.holds(&node.conditions) => return None,
            Content::Node(node) => return Some(self.node(node, path)),
            Content::Text(text) => SharedString::from(text.clone()),
            Content::Property(name) => {
                let text = match self.value(name).and_then(Value::as_str) {
                    Some(text) => text.to_owned(),
                    None => format!("{{{name}}}"),
                };
                SharedString::from(text)
            }
            Content::Data(data) => SharedString::from(format!("{{{data}}}")),
            Content::Slot(name) => {
                let mut slot = placeholder(name);
                style::scale(slot.style(), self.zoom);
                return Some(if self.is_copy {
                    slot.into_any_element()
                } else {
                    self.areas.track_text(slot, path).into_any_element()
                });
            }
        };
        if self.is_ghost || self.is_copy {
            return Some(text.into_any_element());
        }
        if self.lost.iter().any(|(lost, _)| lost == path) {
            let text = div().text_color(theme::error()).child(text);
            return Some(self.areas.track_text(text, path).into_any_element());
        }
        Some(self.areas.track_text(text, path).into_any_element())
    }

    /// What says that there is nothing for this state. It takes the space of what there is for
    /// another one, so that the rest of the view is where it is going to be.
    fn missing(&mut self, element: Div, node: &'a Node, state: &'a str) -> Div {
        let box_ = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .border_1()
            .border_dashed()
            .border_color(theme::by_state())
            .text_color(theme::by_state())
            .text_size(px(12.))
            .child(SharedString::from(format!("{state} is not designed")));
        let states = node.children().iter().filter_map(|child| match child {
            Content::Node(child) => child.state(),
            _ => None,
        });
        let Some(like) = states.into_iter().next() else {
            let side = |side: f32| px(side * self.zoom);
            let space = div().relative().flex_grow_1().min_w(side(160.));
            return element.child(space.min_h(side(120.)).child(box_));
        };
        let was_ghost = std::mem::replace(&mut self.is_ghost, true);
        let shown = self.state.replace(like);
        let mut element = element;
        for content in node.children() {
            if matches!(content, Content::Node(child) if child.state() == Some(like)) {
                element = element.children(self.content(content, &[]));
            }
        }
        self.state = shown;
        self.is_ghost = was_ghost;
        element.child(box_)
    }

    fn style(&mut self, element: &mut Div, path: &[usize], name: &str, value: Option<&StyleValue>) {
        if let Some(StyleValue::Data(data)) = value
            && self
                .lost
                .iter()
                .any(|(lost, name)| lost == path && *name == data.data)
            && let Some(style) =
                style::with_data(element.style().clone(), name, theme::error().into())
        {
            *element.style() = style;
            return;
        }
        match style::apply(element.style().clone(), name, value) {
            Ok(style) => *element.style() = style,
            Err(note) => {
                self.notes.insert(note);
            }
        }
    }

    /// Nobody is pointing at it or using it, so what depends on that doesn't hold.
    fn holds(&self, conditions: &[Condition]) -> bool {
        conditions.iter().all(|condition| match condition {
            Condition::Is(name, value) => self.value(name) == Some(value),
            Condition::Has(name) => self.value(name).is_some(),
            Condition::State(name) => self.state.is_none_or(|state| state == name),
            // It is not known, and what is being made has to be seen.
            Condition::Data(_) => true,
            Condition::Not(other) => !self.holds(std::slice::from_ref(&**other)),
            Condition::Hover | Condition::Active | Condition::FocusVisible => false,
        })
    }

    /// What a property receives, or its default value.
    fn value(&self, name: &str) -> Option<&Value> {
        if let Some(value) = self.given.get(name) {
            return Some(value);
        }
        match &self.component.property(name)?.kind {
            Kind::Value { default, .. } => default.as_ref(),
            _ => None,
        }
    }
}

/// A box with the name of what goes there.
fn placeholder(name: &str) -> Div {
    div()
        .border_1()
        .border_dashed()
        .border_color(rgb(0x94a3b8))
        .text_color(rgb(0x64748b))
        .px_2()
        .py_1()
        .child(SharedString::from(name.to_owned()))
}

/// No fewer than the rows a grid can have, and two more: the one after the last, and one that is
/// not there, which tells where they end.
fn most_rows(grid: &Grid, node: &Node) -> u16 {
    let cells = node.children().iter().map(|content| match content {
        Content::Node(node) => match &node.place {
            Some(Place::Cell(cell)) => (cell.row.unwrap_or(0), cell.row_span),
            _ => (0, 1),
        },
        _ => (0, 1),
    });
    let (last, spans) = cells.fold((0, 0), |(last, spans), (row, span)| {
        (last.max(row), span.saturating_add(spans))
    });
    let rows = last.saturating_add(spans).max(grid.rows.unwrap_or(0));
    rows.saturating_add(2).min(200)
}
