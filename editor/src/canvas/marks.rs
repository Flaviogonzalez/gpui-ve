//! What is drawn over a view to show what is selected.

use gpui::{
    AnyElement, App, AvailableSpace, BorderStyle, Bounds, IntoElement, ParentElement, Pixels, Rgba,
    SharedString, Styled, Window, canvas, div, fill, point, px, quad, transparent_black, white,
};
use gpui_ve::{Direction, Layout};

use super::target::Guide;
use super::track::{Area, Areas};
use crate::document::{Document, Path};
use crate::theme;

/// How a container places its children, in a few words.
pub fn describe(layout: Option<&Layout>) -> String {
    match layout {
        None => "block".into(),
        Some(Layout::Flex(flex)) => match flex.direction {
            Direction::Row => "flex row".into(),
            Direction::Column => "flex column".into(),
            Direction::RowReverse => "flex row, reversed".into(),
            Direction::ColumnReverse => "flex column, reversed".into(),
        },
        Some(Layout::Grid(grid)) if grid.columns == 1 => "grid, 1 column".into(),
        Some(Layout::Grid(grid)) => format!("grid, {} columns", grid.columns),
    }
}

/// The outlines of the selected node and of a container, and the guide of what is dragged.
pub(super) struct Marks {
    selected: Option<(Path, SharedString)>,
    container: Option<(Path, SharedString)>,
    guide: Option<Guide>,
}

impl Marks {
    pub fn new(document: &Document, container: Option<&[usize]>, guide: Option<Guide>) -> Self {
        let component = document.component();
        let selected = document.selected().map(|path| {
            let label = match component.node(path) {
                // The screen already has its name over it.
                Some(_) if path.is_empty() => "".into(),
                Some(node) => node.element.clone().into(),
                None => "text".into(),
            };
            (path.to_vec(), label)
        });
        let container = container.and_then(|path| {
            let node = component.node(path)?;
            Some((path.to_vec(), describe(node.layout.as_ref()).into()))
        });
        Self {
            selected,
            container,
            guide,
        }
    }

    /// It goes after the view, because it needs to know where the nodes are in this frame.
    pub fn over(self, areas: Areas) -> impl IntoElement {
        let guide = self.guide;
        canvas(
            move |bounds, window, cx| {
                [(self.container, false), (self.selected, true)].map(|(marked, is_selected)| {
                    let (path, label) = marked?;
                    let area = areas.get(&path)?;
                    Some(Mark::new(&area, label, is_selected, bounds, window, cx))
                })
            },
            move |_, marks, window, cx| {
                for mark in marks.into_iter().flatten() {
                    mark.paint(window, cx);
                }
                if let Some(guide) = guide {
                    let alpha = if guide.is_line { 1. } else { 0.25 };
                    let color = theme::selected().alpha(alpha);
                    window.paint_quad(fill(guide.bounds, color));
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

struct Mark {
    bounds: Bounds<Pixels>,
    label: AnyElement,
    is_selected: bool,
}

impl Mark {
    /// The label goes over the selected node and under its container, so that one doesn't cover
    /// the other. It goes inside when there is no room.
    fn new(
        area: &Area,
        label: SharedString,
        is_selected: bool,
        canvas: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let padding = if label.is_empty() { px(0.) } else { px(4.) };
        let mut label = div()
            .bg(color(is_selected))
            .text_color(white())
            .text_size(px(11.))
            .line_height(px(16.))
            .whitespace_nowrap()
            .px(padding)
            .child(label)
            .into_any_element();
        let size = label.layout_as_root(AvailableSpace::min_size(), window, cx);
        let bounds = area.bounds;
        let y = if is_selected {
            let over = bounds.top() - size.height;
            if over < canvas.top() {
                bounds.top()
            } else {
                over
            }
        } else {
            let under = bounds.bottom();
            under.min(canvas.bottom() - size.height)
        };
        label.prepaint_at(point(bounds.left(), y), window, cx);
        Self {
            bounds,
            label,
            is_selected,
        }
    }

    fn paint(mut self, window: &mut Window, cx: &mut App) {
        let (width, style) = if self.is_selected {
            (px(2.), BorderStyle::Solid)
        } else {
            (px(1.), BorderStyle::Dashed)
        };
        window.paint_quad(quad(
            self.bounds,
            px(0.),
            transparent_black(),
            width,
            color(self.is_selected),
            style,
        ));
        self.label.paint(window, cx);
    }
}

fn color(is_selected: bool) -> Rgba {
    if is_selected {
        theme::selected()
    } else {
        theme::container()
    }
}
