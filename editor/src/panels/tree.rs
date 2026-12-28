//! The view and what is around it, with every node and text inside its container. A click selects
//! it, also when it can't be reached in the canvas.

use gpui::{
    Div, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use gpui_ve::{Content, Node};

use crate::canvas::describe;
use crate::document::{Document, Path};
use crate::ui::panel_title;
use crate::{screen, theme};

pub(crate) fn tree(document: &Document, entity: &Entity<Document>) -> impl IntoElement + use<> {
    let mut tree = Tree {
        document,
        entity,
        rows: Vec::new(),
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
        let mut row = self
            .row(&path)
            .cursor_pointer()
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
        if !is_selected {
            row = row.hover(|style| style.bg(theme::control()));
        }
        self.push(row, path.clone());

        for (index, content) in node.children().iter().enumerate() {
            let path = [&path[..], &[index]].concat();
            let text = match content {
                Content::Node(child) => {
                    self.node(child, path);
                    continue;
                }
                Content::Text(text) => text.clone(),
                Content::Property(name) => format!("{{{name}}}"),
                Content::Slot(name) => format!("slot {name}"),
            };
            let row = self
                .row(&path)
                .cursor_pointer()
                .text_color(if self.document.selected() == Some(&path) {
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
            .h(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .rounded_md()
            .whitespace_nowrap()
            .overflow_hidden()
            .pr_2()
            .pl(px(8. + 14. * (path.len() - 1) as f32));
        match self.document.selected() {
            Some(selected) if path == selected => row.bg(theme::selected()),
            Some(selected) if path.starts_with(selected) => row.bg(theme::in_selected()),
            _ => row,
        }
    }
}
