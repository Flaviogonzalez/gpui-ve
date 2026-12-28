//! Knows where GPUI puts each node, without adding anything to the layout.

use std::cell::RefCell;
use std::panic;
use std::rc::Rc;

use gpui::Edges;
use gpui::{
    AbsoluteLength, App, Axis, Bounds, EdgesRefinement, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Point, Styled, Window, canvas, px,
};

use crate::document::Path;

/// A node that was drawn, or a text.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub path: Path,
    /// Which of the screens of the view it is in. Nothing when it is around it.
    pub screen: Option<usize>,
    pub bounds: Bounds<Pixels>,
    /// The part that its containers don't hide.
    pub(super) visible: Bounds<Pixels>,
    pub(super) border: Edges<Pixels>,
    pub(super) is_node: bool,
}

/// A column or a row of a grid.
struct Track {
    path: Path,
    screen: Option<usize>,
    axis: Axis,
    bounds: Bounds<Pixels>,
}

/// The start and the end of a column or a row.
pub(super) type Range = (Pixels, Pixels);

/// The nodes of the last frame, each one before its children. The view is drawn once for each of its
/// states, so a path is looked for in one of the screens.
#[derive(Clone, Default)]
pub(super) struct Areas {
    areas: Rc<RefCell<Vec<Area>>>,
    tracks: Rc<RefCell<Vec<Track>>>,
    screen: usize,
}

impl Areas {
    /// The same ones, looking in another screen.
    pub fn on(&self, screen: usize) -> Self {
        Self {
            screen,
            ..self.clone()
        }
    }

    /// What is around the view is seen from all of its screens.
    fn sees(&self, screen: Option<usize>) -> bool {
        screen.is_none_or(|screen| screen == self.screen)
    }

    fn screen_of(&self, path: &[usize]) -> Option<usize> {
        (path.first() == Some(&0)).then_some(self.screen)
    }

    /// The same node in each of the screens.
    pub fn all(&self, path: &[usize]) -> Vec<Area> {
        let areas = self.areas.borrow();
        areas
            .iter()
            .filter(|area| area.path == path)
            .cloned()
            .collect()
    }

    pub fn clear(&self) {
        self.areas.borrow_mut().clear();
        self.tracks.borrow_mut().clear();
    }

    /// The last one drawn of those that pass. What is drawn later covers what was there.
    pub fn find(&self, passes: impl Fn(&Area) -> bool) -> Option<Area> {
        let areas = self.areas.borrow();
        areas.iter().rev().find(|area| passes(area)).cloned()
    }

    /// The node on top at this point.
    pub fn at(&self, point: Point<Pixels>) -> Option<Area> {
        self.find(|area| area.is_node && area.visible.contains(&point))
    }

    pub fn text_at(&self, point: Point<Pixels>) -> Option<Path> {
        let node = self.at(point)?;
        let text = self.find(|area| !area.is_node && area.visible.contains(&point))?;
        // One in a node that is covered is not seen.
        text.path.starts_with(&node.path).then_some(text.path)
    }

    pub fn get(&self, path: &[usize]) -> Option<Area> {
        self.find(|area| area.path == path && self.sees(area.screen))
    }

    /// The columns and the rows of a grid. After the last row there is one more, which is the
    /// space that is left under it.
    pub fn tracks(&self, path: &[usize]) -> (Vec<Range>, Vec<Range>) {
        let tracks = self.tracks.borrow();
        let bounds = |axis| {
            let tracks = tracks
                .iter()
                .filter(move |t| t.path == path && t.axis == axis && self.sees(t.screen));
            tracks.map(|track| track.bounds)
        };
        let columns = bounds(Axis::Horizontal).map(|b| (b.left(), b.right()));
        let mut rows: Vec<Range> = Vec::new();
        for row in bounds(Axis::Vertical).map(|b| (b.top(), b.bottom())) {
            // One that the grid doesn't have goes back to the top.
            if rows.last().is_some_and(|last| row.0 < last.1 - px(0.5)) {
                break;
            }
            rows.push(row);
        }
        (columns.collect(), rows)
    }

    /// Asks GPUI where a column or a row of a grid is. What is absolute doesn't take part in the
    /// layout, but it can be put in a cell, so an empty one says it without moving anything.
    pub fn probe(&self, path: &[usize], axis: Axis, number: i16) -> impl IntoElement + use<> {
        let (tracks, screen, path) = (self.tracks.clone(), self.screen_of(path), path.to_vec());
        let probe = canvas(
            move |bounds, _, _| {
                tracks.borrow_mut().push(Track {
                    path,
                    screen,
                    axis,
                    bounds,
                })
            },
            |_, _, _, _| {},
        );
        let probe = probe.absolute().inset_0();
        match axis {
            Axis::Horizontal => probe.col_start(number).col_end(number + 1),
            Axis::Vertical => probe.row_start(number).row_end(number + 1),
        }
    }

    /// Wraps the element of a node to know where it ends up.
    pub fn track<E: Element>(
        &self,
        inner: E,
        path: &[usize],
        border: EdgesRefinement<AbsoluteLength>,
    ) -> Tracked<E> {
        let area = Area {
            path: path.to_vec(),
            screen: self.screen_of(path),
            bounds: Bounds::default(),
            visible: Bounds::default(),
            border: Edges::default(),
            is_node: true,
        };
        self.wrap(inner, area, border)
    }

    /// The same for a text, or what takes the place of something that is not a node.
    pub fn track_text<E: Element>(&self, inner: E, path: &[usize]) -> Tracked<E> {
        let area = Area {
            path: path.to_vec(),
            screen: self.screen_of(path),
            bounds: Bounds::default(),
            visible: Bounds::default(),
            border: Edges::default(),
            is_node: false,
        };
        self.wrap(inner, area, EdgesRefinement::default())
    }

    fn wrap<E: Element>(
        &self,
        inner: E,
        area: Area,
        border: EdgesRefinement<AbsoluteLength>,
    ) -> Tracked<E> {
        Tracked {
            inner,
            area,
            border,
            areas: self.clone(),
        }
    }
}

/// An element that is the same as the one inside, and says where it is.
pub(super) struct Tracked<E> {
    inner: E,
    area: Area,
    border: EdgesRefinement<AbsoluteLength>,
    areas: Areas,
}

impl<E: Element> Element for Tracked<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.inner.id()
    }

    fn source_location(&self) -> Option<&'static panic::Location<'static>> {
        self.inner.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.inner.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        // Before the children, so they are found first when looking from the end.
        let border = |side: Option<AbsoluteLength>| {
            side.map_or(px(0.), |side| side.to_pixels(window.rem_size()))
        };
        let border = Edges {
            top: border(self.border.top),
            right: border(self.border.right),
            bottom: border(self.border.bottom),
            left: border(self.border.left),
        };
        self.areas.areas.borrow_mut().push(Area {
            bounds,
            border,
            visible: bounds.intersect(&window.content_mask().bounds),
            ..self.area.clone()
        });
        self.inner
            .prepaint(id, inspector_id, bounds, state, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner
            .paint(id, inspector_id, bounds, state, prepaint, window, cx);
    }
}
