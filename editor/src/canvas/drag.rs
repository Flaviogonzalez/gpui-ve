//! What happens from when the button of the mouse goes down until it goes up.

use gpui::{Pixels, Point};
use gpui_ve::Component;

use super::target::{Dragged, Target, target};
use super::track::Areas;
use crate::document::{Document, Path};

/// How far the pointer has to go for a click to be a drag.
const DRAG: f32 = 4.;

pub(super) struct Press {
    at: Point<Pixels>,
    /// What a click selects.
    under: Option<Path>,
    /// What moves if it is dragged. The root doesn't.
    grabbed: Option<Path>,
    /// It was selected before.
    is_selected: bool,
    is_drag: bool,
    target: Option<Target>,
}

impl Press {
    pub fn new(at: Point<Pixels>, selected: Option<&[usize]>, areas: &Areas) -> Self {
        let under = areas.at(at);
        // Inside what is selected, it is what moves. This way a container that is covered by its
        // children can be dragged.
        let selected = selected.filter(|path| {
            !path.is_empty()
                // A text is not a node, so what is under the pointer is what it is in.
                && under
                    .as_ref()
                    .is_some_and(|under| under.starts_with(path) || path.starts_with(under))
                && areas
                    .get(path)
                    .is_some_and(|area| area.visible.contains(&at))
        });
        let grabbed = selected.map(<[usize]>::to_vec).or(under.clone());
        Self {
            at,
            grabbed: grabbed.filter(|path| !path.is_empty()),
            is_selected: selected.is_some(),
            under,
            is_drag: false,
            target: None,
        }
    }

    /// What has to be selected without waiting for the button to go up, if something has to.
    pub fn selects_at_once(&self) -> Option<Option<Path>> {
        (!self.is_selected).then(|| self.under.clone())
    }

    pub fn is_on_something(&self) -> bool {
        self.under.is_some()
    }

    pub fn dragged(&self) -> Option<&[usize]> {
        self.grabbed.as_deref().filter(|_| self.is_drag)
    }

    pub fn target(&self) -> Option<&Target> {
        self.target.as_ref()
    }

    pub fn move_to(&mut self, to: Point<Pixels>, component: &Component, areas: &Areas, zoom: f32) {
        let moved = to - self.at;
        self.is_drag |= f32::from(moved.x).hypot(f32::from(moved.y)) >= DRAG;
        self.target = self.dragged().and_then(|path| {
            let corner = areas.get(path)?.bounds.origin;
            let grabbed = self.at - corner;
            target(
                component,
                areas,
                &Dragged {
                    path,
                    grabbed,
                    zoom,
                },
                to,
            )
        });
    }

    /// The button went up.
    pub fn finish(self, document: &mut Document) {
        if !self.is_drag {
            document.select(self.under);
        } else if let (Some(from), Some(target)) = (self.grabbed, self.target) {
            document.move_node(&from, target.to);
        }
    }
}
