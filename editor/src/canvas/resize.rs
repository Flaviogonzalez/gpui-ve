//! Changing the size of the selected node from its right side, its bottom, or the corner.

use gpui::{Bounds, CursorStyle, Pixels, Point, px, size};

use super::target::{Guide, space};
use crate::document::{Document, Path};
use crate::property::Property;

/// How far of a side it can be grabbed. Less inside, because there it is also what moves it.
const OUTSIDE: Pixels = px(7.);
const INSIDE: Pixels = px(3.);

/// The sides that move: the right one and the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sides {
    right: bool,
    bottom: bool,
}

impl Sides {
    pub fn at(bounds: Bounds<Pixels>, at: Point<Pixels>) -> Option<Self> {
        let is_near = |end: Pixels, at: Pixels| at >= end - INSIDE && at <= end + OUTSIDE;
        let is_in = at.x >= bounds.left()
            && at.y >= bounds.top()
            && at.x <= bounds.right() + OUTSIDE
            && at.y <= bounds.bottom() + OUTSIDE;
        let sides = Self {
            right: is_near(bounds.right(), at.x),
            bottom: is_near(bounds.bottom(), at.y),
        };
        (is_in && (sides.right || sides.bottom)).then_some(sides)
    }

    pub fn cursor(self) -> CursorStyle {
        match self {
            Self {
                right: true,
                bottom: true,
            } => CursorStyle::ResizeUpLeftDownRight,
            Self { right: true, .. } => CursorStyle::ResizeLeftRight,
            _ => CursorStyle::ResizeUpDown,
        }
    }
}

pub(super) struct Resize {
    pub sides: Sides,
    path: Path,
    before: Bounds<Pixels>,
    from: Point<Pixels>,
    to: Point<Pixels>,
}

impl Resize {
    pub fn new(path: Path, bounds: Bounds<Pixels>, sides: Sides, at: Point<Pixels>) -> Self {
        Self {
            sides,
            path,
            before: bounds,
            from: at,
            to: at,
        }
    }

    pub fn move_to(&mut self, to: Point<Pixels>) {
        self.to = to;
    }

    fn bounds(&self) -> Bounds<Pixels> {
        let moved = self.to - self.from;
        let side = |is_moved: bool, side: Pixels, by: Pixels| {
            let side = if is_moved { side + by } else { side };
            side.max(px(1.))
        };
        let before = self.before.size;
        let width = side(self.sides.right, before.width, moved.x);
        let height = side(self.sides.bottom, before.height, moved.y);
        Bounds::new(self.before.origin, size(width, height))
    }

    pub fn guide(&self) -> Guide {
        space(self.bounds())
    }

    pub fn finish(self, document: &mut Document, zoom: f32) {
        if self.from == self.to {
            return;
        }
        let now = self.bounds().size;
        let sides = [
            (self.sides.right, Property::Width, now.width),
            (self.sides.bottom, Property::Height, now.height),
        ];
        document.select(Some(self.path));
        document.edit(|component, path| {
            for (is_moved, property, side) in sides {
                if is_moved {
                    let side = (f32::from(side) / zoom).round().max(1.);
                    property.write(component, path, &side.to_string())?;
                }
            }
            Some(())
        });
    }
}
