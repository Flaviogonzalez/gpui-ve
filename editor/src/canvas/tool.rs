//! Creating something new by drawing where it goes.

use gpui::{Bounds, Pixels, Point, point, px, size};
use gpui_ve::{Content, Destination, Length, Method, Node, StyleRule, StyleValue};

use super::look::Look;
use super::target::{Dragged, Guide, space, target};
use super::track::Areas;
use crate::document::Document;

/// What a click in the canvas creates, instead of selecting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Frame,
    Text,
}

/// Smaller than this it was a click, and it gets a size of its own.
const CLICK: Pixels = px(4.);
const SIDE: f32 = 100.;

pub(super) struct Drawn {
    pub tool: Tool,
    from: Point<Pixels>,
    to: Point<Pixels>,
}

impl Drawn {
    pub fn new(tool: Tool, at: Point<Pixels>) -> Self {
        Self {
            tool,
            from: at,
            to: at,
        }
    }

    pub fn from(&self) -> Point<Pixels> {
        self.from
    }

    pub fn move_to(&mut self, to: Point<Pixels>) {
        self.to = to;
    }

    fn bounds(&self) -> Bounds<Pixels> {
        let corner = point(self.from.x.min(self.to.x), self.from.y.min(self.to.y));
        let other = point(self.from.x.max(self.to.x), self.from.y.max(self.to.y));
        Bounds::from_corners(corner, other)
    }

    pub fn guide(&self) -> Option<Guide> {
        (self.tool == Tool::Frame).then(|| space(self.bounds()))
    }

    /// Puts it in the `div` where it was started, or in the canvas when there is none.
    pub fn finish(self, document: &mut Document, areas: &Areas, look: Look, is_free: bool) -> bool {
        let bounds = self.bounds();
        let content = match self.tool {
            Tool::Frame => {
                let is_click = bounds.size.width < CLICK && bounds.size.height < CLICK;
                let sides = [bounds.size.width, bounds.size.height].map(|side| {
                    let side = f32::from(side) / look.zoom;
                    if is_click { SIDE } else { side.round().max(1.) }
                });
                frame(sides)
            }
            Tool::Text => Content::Text("Text".into()),
        };
        let dragged = Dragged {
            path: &[],
            is_node: self.tool == Tool::Frame,
            bounds: Bounds::new(bounds.origin, size(px(0.), px(0.))),
            grabbed: point(px(0.), px(0.)),
            look,
            is_free,
        };
        let to = match target(document, areas, &dragged, self.from) {
            // A frame starts at its corner, but it is in what was pressed.
            Some(target) if !target.to.container.is_empty() => target.to,
            _ if is_free && areas.at(self.from).is_none() => look.on_canvas(bounds.origin),
            // Where it can't be beside something it goes last.
            _ => {
                let mut container = areas.at(self.from).map_or(vec![0], |area| area.path);
                while document
                    .node(&container)
                    .is_some_and(|node| node.element != "div")
                {
                    container.pop();
                }
                Destination {
                    index: document
                        .node(&container)
                        .map_or(0, |node| node.children().len()),
                    container,
                    place: None,
                }
            }
        };
        document.insert(content, to)
    }
}

/// It has a color, because without it nobody would see it.
fn frame(sides: [f32; 2]) -> Content {
    let length = |side: f32| StyleValue::Length(Length::Px(side.into()));
    let methods = [
        ("w", length(sides[0])),
        ("h", length(sides[1])),
        ("bg", StyleValue::Color("#d4d4d8".into())),
    ];
    let apply = methods.map(|(name, value)| Method::With([(name.to_owned(), value)].into()));
    Content::Node(Box::new(Node {
        element: "div".into(),
        style: vec![StyleRule {
            conditions: Vec::new(),
            apply: apply.into(),
        }],
        ..Node::default()
    }))
}
