//! Turns the body of a component into elements of GPUI.

use std::collections::BTreeSet;

use gpui::{AnyElement, Axis, Div, IntoElement, ParentElement, SharedString, Styled, div, rgb};
use gpui_ve::{Component, Condition, Content, Grid, Kind, Layout, Node, Place, StyleValue};
use serde_json::Value;

use super::track::Areas;
use crate::style;

/// What could not be drawn as it is described.
pub type Notes = BTreeSet<String>;

/// A component at rest, with the default value of each property. While the button of the mouse is
/// down it also finds out what is needed to know where a node can be dropped.
pub(super) fn draw(
    component: &Component,
    root: usize,
    areas: &Areas,
    zoom: f32,
    is_pressed: bool,
    dragged: Option<&[usize]>,
) -> Option<AnyElement> {
    let mut drawing = Drawing {
        component,
        areas,
        zoom,
        is_pressed,
        dragged,
        notes: Notes::new(),
    };
    let body = component.body.as_ref()?;
    Some(drawing.node(body, &[root]))
}

pub fn notes(component: &Component) -> Notes {
    let mut drawing = Drawing {
        component,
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
    component: &'a Component,
    areas: &'a Areas,
    zoom: f32,
    is_pressed: bool,
    dragged: Option<&'a [usize]>,
    notes: Notes,
}

impl Drawing<'_> {
    fn node(&mut self, node: &Node, path: &[usize]) -> AnyElement {
        let is_div = node.element == "div";
        let mut element = if is_div {
            div()
        } else {
            let note = format!("`{}` is not drawn, only its place", node.element);
            self.notes.insert(note);
            placeholder(&node.element)
        };

        for (name, value) in node.layout.iter().flat_map(|layout| layout.calls()) {
            self.style(&mut element, name, value.as_ref());
        }
        for (name, value) in node.place.iter().flat_map(|place| place.calls()) {
            self.style(&mut element, name, value.as_ref());
        }
        for rule in &node.style {
            if self.holds(&rule.conditions) {
                for (name, value) in rule.apply.iter().flat_map(|method| method.calls()) {
                    self.style(&mut element, name, value);
                }
            }
        }

        if is_div {
            for (index, content) in node.children().iter().enumerate() {
                let path = [path, &[index]].concat();
                element = element.children(self.content(content, &path));
            }
        }
        if let Some(Layout::Grid(grid)) = &node.layout
            && self.is_pressed
        {
            let columns = (1..=grid.columns).map(|number| (Axis::Horizontal, number));
            let rows = (1..=most_rows(grid, node)).map(|number| (Axis::Vertical, number));
            for (axis, number) in columns.chain(rows) {
                element = element.child(self.areas.probe(path, axis, number as i16));
            }
        }
        if self.dragged == Some(path) {
            element = element.opacity(0.4);
        }
        style::scale(element.style(), self.zoom);
        let border = element.style().border_widths.clone();
        self.areas.track(element, path, border).into_any_element()
    }

    fn content(&mut self, content: &Content, path: &[usize]) -> Option<AnyElement> {
        let text = match content {
            Content::Node(node) if !self.holds(&node.conditions) => return None,
            Content::Node(node) => return Some(self.node(node, path)),
            Content::Text(text) => SharedString::from(text.clone()),
            Content::Property(name) => {
                let text = match self.default(name).and_then(Value::as_str) {
                    Some(text) => text.to_owned(),
                    None => format!("{{{name}}}"),
                };
                SharedString::from(text)
            }
            Content::Slot(name) => {
                let slot = {
                    let mut slot = placeholder(name);
                    style::scale(slot.style(), self.zoom);
                    self.areas.track_text(slot, path)
                };
                return Some(slot.into_any_element());
            }
        };
        Some(self.areas.track_text(text, path).into_any_element())
    }

    fn style(&mut self, element: &mut Div, name: &str, value: Option<&StyleValue>) {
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
            Condition::Is(name, value) => self.default(name) == Some(value),
            Condition::Has(name) => self.default(name).is_some(),
            Condition::Hover | Condition::Active | Condition::FocusVisible => false,
        })
    }

    fn default(&self, name: &str) -> Option<&Value> {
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
