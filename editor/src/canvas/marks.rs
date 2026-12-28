//! What is drawn over a view to show what is selected.

use gpui::{
    AnyElement, App, AvailableSpace, BorderStyle, Bounds, IntoElement, ParentElement, Pixels, Rgba,
    SharedString, Styled, Window, canvas, div, fill, point, px, quad, size, transparent_black,
    white,
};
use gpui_ve::{Content, Direction, Layout, Node};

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
    /// The screen where the container is.
    screen: usize,
    /// What changes with the state of the view.
    by_state: Vec<Path>,
    guide: Option<Guide>,
    /// The selected node can be made bigger from its sides.
    has_handles: bool,
}

impl Marks {
    pub fn new(
        document: &Document,
        container: Option<&[usize]>,
        screen: usize,
        guide: Option<Guide>,
    ) -> Self {
        let selected = document.selected().map(|path| {
            let label = match document.node(path) {
                // A component already has its name over it.
                Some(_) if path.len() == 1 => "".into(),
                Some(node) => node.element.clone().into(),
                None => "text".into(),
            };
            (path.to_vec(), label)
        });
        let container = container.and_then(|path| {
            let node = document.node(path)?;
            Some((path.to_vec(), describe(node.layout.as_ref()).into()))
        });
        Self {
            selected,
            container,
            screen,
            by_state: if document.states().is_empty() {
                Vec::new()
            } else {
                by_state(document)
            },
            guide,
            has_handles: can_resize(document),
        }
    }

    /// It goes after the view, because it needs to know where the nodes are in this frame.
    pub fn over(self, areas: Areas) -> impl IntoElement {
        let (guide, has_handles) = (self.guide, self.has_handles);
        canvas(
            move |bounds, window, cx| {
                // What is in all the states changes in all of them.
                let selected = self.selected.iter().filter(|(path, _)| path.len() > 1);
                let also = selected.flat_map(|(path, _)| areas.all(path));
                let also: Vec<_> = also.map(|area| area.bounds).collect();
                let by_state = self.by_state.iter().flat_map(|path| areas.all(path));
                let by_state: Vec<_> = by_state.map(|area| area.bounds).collect();
                let of_container = areas.on(self.screen);
                let marks = [
                    (self.container, false, &of_container),
                    (self.selected, true, &areas),
                ];
                let marks = marks.map(|(marked, is_selected, areas)| {
                    let (path, label) = marked?;
                    let area = areas.get(&path)?;
                    Some(Mark::new(&area, label, is_selected, bounds, window, cx))
                });
                (by_state, also, marks)
            },
            move |_, (by_state, also, marks), window, cx| {
                let mut outline = |bounds, color: Rgba, style| {
                    let none = transparent_black();
                    window.paint_quad(quad(bounds, px(0.), none, px(1.), color, style));
                };
                for bounds in by_state {
                    outline(bounds, theme::by_state(), BorderStyle::Dashed);
                }
                for bounds in also {
                    outline(bounds, theme::selected(), BorderStyle::Solid);
                }
                let selected = marks[1].as_ref().map(|mark| mark.bounds);
                for mark in marks.into_iter().flatten() {
                    mark.paint(window, cx);
                }
                for bounds in selected
                    .filter(|_| has_handles)
                    .into_iter()
                    .flat_map(handles)
                {
                    let blue = theme::selected();
                    let solid = BorderStyle::Solid;
                    window.paint_quad(quad(bounds, px(1.), white(), px(1.), blue, solid));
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

/// The paths of what changes with the state of the view.
fn by_state(document: &Document) -> Vec<Path> {
    fn look(node: &Node, path: Path, found: &mut Vec<Path>) {
        for (index, child) in node.children().iter().enumerate() {
            if let Content::Node(child) = child {
                look(child, [&path[..], &[index]].concat(), found);
            }
        }
        if node.by_state {
            found.push(path);
        }
    }
    let mut found = Vec::new();
    if let Some(body) = &document.component().body {
        look(body, vec![0], &mut found);
    }
    found
}

/// The size of the view is the one of its screen, and the one of a text is what it says.
pub(super) fn can_resize(document: &Document) -> bool {
    document.selected() != Some(&[0]) && document.selected_node().is_some()
}

/// In the middle of the right side and of the bottom, and in the corner.
fn handles(bounds: Bounds<Pixels>) -> [Bounds<Pixels>; 3] {
    let (corner, middle) = (bounds.bottom_right(), bounds.center());
    [point(corner.x, middle.y), point(middle.x, corner.y), corner]
        .map(|at| Bounds::centered_at(at, size(px(7.), px(7.))))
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
        let label_size = label.layout_as_root(AvailableSpace::min_size(), window, cx);
        let bounds = area.bounds;
        let y = if is_selected {
            let over = bounds.top() - label_size.height;
            if over < canvas.top() {
                bounds.top()
            } else {
                over
            }
        } else {
            let under = bounds.bottom();
            under.min(canvas.bottom() - label_size.height)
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
