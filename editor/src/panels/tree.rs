//! The view and what is around it, with every node and text inside its container. A click selects
//! it, also when it can't be reached in the canvas. What changes with the state of the view has a row
//! for each one.

use gpui::prelude::FluentBuilder;
use gpui::{
    Div, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use gpui_ve::{Content, Node};

use crate::canvas::describe;
use crate::document::{Document, Path};
use crate::ui::{padlock, panel_title};
use crate::{screen, theme};

pub(crate) fn tree(document: &Document, entity: &Entity<Document>) -> impl IntoElement + use<> {
    let mut tree = Tree {
        document,
        entity,
        rows: Vec::new(),
        states: 0,
    };
    for (root, component) in document.components().iter().enumerate() {
        if let Some(body) = &component.body {
            tree.node(body, vec![root]);
        }
    }
    let rows = tree.rows;
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(panel_title("Layers"))
        .child(
            div()
                .id("layers")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_2()
                .children(rows),
        )
}

struct Tree<'a> {
    document: &'a Document,
    entity: &'a Entity<Document>,
    rows: Vec<Div>,
    /// How many states what is being added is in, because each one is a level more.
    states: usize,
}

impl Tree<'_> {
    fn node(&mut self, node: &Node, path: Path) {
        let is_selected = self.document.selected() == Some(&path);
        let is_container = self.document.container() == Some(&path);
        let (icon, detail) = if is_selected {
            (theme::text(), theme::text())
        } else if is_container {
            (theme::container(), theme::dim())
        } else {
            (theme::selected(), theme::dim())
        };
        let icon = div()
            .size(px(10.))
            .flex_none()
            .rounded(px(2.))
            .border_1()
            .border_color(icon);
        let is_lost = self.document.data_error(&path).is_some();
        let mut row = self
            .row(&path)
            .cursor_pointer()
            .when(is_lost, |row| row.text_color(theme::error()))
            .child(icon)
            .child(SharedString::from(match path[..] {
                [root] => {
                    let component = &self.document.components()[root];
                    screen::shown(root, component)
                        .map_or(component.name.clone(), |it| screen::name(it).into())
                }
                _ => node.element.clone(),
            }));
        if node.element == "div" {
            let layout = SharedString::from(describe(node.layout.as_ref()));
            row = row.child(div().text_color(detail).child(layout));
        }
        if self.document.original(node).is_some() {
            row = row.child(div().text_color(detail).child("copy"));
        }
        if !is_selected {
            row = row.hover(|style| style.bg(theme::control()));
        }
        if node.element == "div" {
            row = row.child(self.lock(node, &path, is_selected));
        }
        self.push(row, path.clone());

        let of = |content: &Content| match content {
            Content::Node(node) => node.state().map(str::to_owned),
            _ => None,
        };
        self.children(node, &path, |content| of(content).is_none());
        if !node.by_state {
            return;
        }
        for screen in 0..self.document.states().len() {
            let name = self.document.states()[screen].name.clone();
            self.state(screen, &path, node.has_state(&name));
            self.states += 1;
            self.children(node, &path, |content| of(content).as_ref() == Some(&name));
            self.states -= 1;
        }
    }

    /// Whether something else can be put in it. An open one is only seen under the pointer.
    fn lock(&self, node: &Node, path: &[usize], is_selected: bool) -> impl IntoElement + use<> {
        let (document, path) = (self.entity.clone(), path.to_vec());
        let selector = format!("lock {path:?}");
        let color = if is_selected || node.locked {
            theme::text()
        } else {
            theme::dim()
        };
        let button = div()
            .debug_selector(move || selector)
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .justify_end()
            .child(
                div()
                    .p_1()
                    .child(padlock(node.locked, color))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        cx.stop_propagation();
                        document.update(cx, |document, cx| {
                            document.toggle_lock(&path);
                            cx.notify();
                        });
                    }),
            );
        if node.locked {
            button
        } else {
            button
                .opacity(0.)
                .group_hover("layer", |style| style.opacity(1.))
        }
    }

    /// The name of a state. A click shows it, with what changes selected.
    fn state(&mut self, screen: usize, path: &[usize], is_designed: bool) {
        let state = &self.document.states()[screen];
        let detail = match (state.is_gone, is_designed) {
            (true, _) => "not in the code",
            (_, false) => "not designed",
            _ => "",
        };
        let name = state.name.clone();
        let selector = format!("{name} layer");
        let row = self
            .row(&[path, &[usize::MAX]].concat())
            .cursor_pointer()
            .debug_selector(move || selector)
            .text_color(theme::by_state())
            .child(SharedString::from(name))
            .child(div().text_color(theme::dim()).child(detail));
        let (document, path) = (self.entity.clone(), path.to_vec());
        self.rows
            .push(row.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                document.update(cx, |document, cx| {
                    document.select(Some(path.clone()));
                    document.show_screen(screen);
                    cx.notify();
                });
            }));
    }

    /// Those in a node that pass.
    fn children(&mut self, node: &Node, path: &[usize], passes: impl Fn(&Content) -> bool) {
        for (index, content) in node.children().iter().enumerate() {
            if !passes(content) {
                continue;
            }
            let path = [path, &[index]].concat();
            let text = match content {
                Content::Node(child) => {
                    self.node(child, path);
                    continue;
                }
                Content::Text(text) => text.clone(),
                Content::Property(name) | Content::Data(name) => format!("{{{name}}}"),
                Content::Slot(name) => format!("slot {name}"),
            };
            let row = self
                .row(&path)
                .cursor_pointer()
                .text_color(if self.document.data_error(&path).is_some() {
                    theme::error()
                } else if self.document.selected() == Some(&path) {
                    theme::text()
                } else {
                    theme::dim()
                })
                .child(div().flex_none().w(px(10.)).text_size(px(10.)).child("T"))
                .child(div().truncate().child(SharedString::from(text)));
            self.push(row, path);
        }
    }

    /// A click on the row selects what is in this path.
    fn push(&mut self, row: Div, path: Path) {
        let document = self.entity.clone();
        self.rows
            .push(row.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                document.update(cx, |document, cx| {
                    document.select(Some(path.clone()));
                    cx.notify();
                });
            }));
    }

    /// What is in the selected node is seen as part of it.
    fn row(&self, path: &[usize]) -> Div {
        let row = div()
            .group("layer")
            .h(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .rounded_md()
            .whitespace_nowrap()
            .overflow_hidden()
            .pr_2()
            .pl(px(8. + 14. * (path.len() - 1 + self.states) as f32));
        match self.document.selected() {
            Some(selected) if path == selected => row.bg(theme::selected()),
            Some(selected) if path.starts_with(selected) => row.bg(theme::in_selected()),
            _ => row,
        }
    }
}
