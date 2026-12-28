//! Decides where what is dragged goes, from where GPUI put each node.

use gpui::{Along, Axis, Bounds, Pixels, Point, point, px, size};
use gpui_ve::{Absolute, Cell, Destination, Direction, Grid, Layout, Length, Place};

use super::look::Look;
use super::track::{Area, Areas, Range};
use crate::document::Document;

/// How near the side of a node the pointer has to be to go beside it, and not in it.
const SIDE: Pixels = px(12.);
const LINE: Pixels = px(3.);

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub to: Destination,
    /// The one of the view where it goes. Nothing when it goes around it.
    pub screen: Option<usize>,
    pub guide: Guide,
}

/// What shows where it is going to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub bounds: Bounds<Pixels>,
    /// Between two nodes. If not, it is the space it will take.
    pub is_line: bool,
}

/// What is being dragged, or something new.
pub(super) struct Dragged<'a> {
    /// Empty when it is new.
    pub path: &'a [usize],
    /// Only a node can say its place.
    pub is_node: bool,
    pub bounds: Bounds<Pixels>,
    /// From its corner to where it was grabbed.
    pub grabbed: Point<Pixels>,
    pub look: Look,
    /// It is out of the screens, so it can stay in the canvas.
    pub is_free: bool,
}

/// Something in a container that has a place in its order.
#[derive(Clone, Copy)]
struct Sibling {
    index: usize,
    bounds: Bounds<Pixels>,
    /// It is in the cell it says, and not in the next one that is free.
    is_pinned: bool,
    /// The columns and the rows it takes in a grid.
    span: [usize; 2],
}

/// Where it goes if it is dropped at this point. Nothing when it would stay where it is.
pub(super) fn target(
    document: &Document,
    areas: &Areas,
    dragged: &Dragged,
    pointer: Point<Pixels>,
) -> Option<Target> {
    let own_place = document
        .node(dragged.path)
        .and_then(|node| node.place.as_ref());
    let hit = areas.find(|area| {
        area.is_node
            && area.visible.contains(&pointer)
            && (dragged.path.is_empty() || !area.path.starts_with(dragged.path))
    });
    let Some(hit) = hit else {
        let bounds = Bounds::new(pointer - dragged.grabbed, dragged.bounds.size);
        return dragged.is_free.then(|| Target {
            to: dragged.look.on_canvas(bounds.origin),
            screen: None,
            guide: space(bounds),
        });
    };

    // From here on, all is in the screen where the pointer is.
    let screen = hit.screen;
    let areas = &screen.map_or_else(|| areas.clone(), |screen| areas.on(screen));
    let area = areas.get(dragged.path);

    if let Some(Place::Absolute(place)) = own_place {
        let container = open(document, areas, hit, dragged.path)?;
        let bounds = Bounds::new(pointer - dragged.grabbed, dragged.bounds.size);
        let index = match dragged.path.split_last() {
            Some((index, parent)) if parent == container.path => *index,
            _ => document.node(&container.path)?.children().len(),
        };
        return Some(Target {
            to: Destination {
                index,
                place: Some(Place::Absolute(sides(
                    place,
                    bounds,
                    &container,
                    dragged.look.zoom,
                ))),
                container: container.path,
            },
            screen,
            guide: space(bounds),
        });
    }

    // Over itself it is over its container, however near of a side.
    let is_over_itself = area
        .as_ref()
        .is_some_and(|area| area.visible.contains(&pointer));
    let container = if is_over_itself && dragged.path.len() > 1 {
        areas.get(dragged.path.split_last()?.1)?
    } else {
        container(document, areas, hit, pointer)?
    };
    let container = open(document, areas, container, dragged.path)?;
    let layout = document.node(&container.path)?.layout.as_ref();
    let siblings = siblings(document, areas, &container, dragged.path);
    // In the screen of another state it is not there, so there it can't stay as it is.
    let own = match dragged.path.split_last() {
        Some((index, parent)) if parent == container.path && area.is_some() => Some(*index),
        _ => None,
    };

    let (index, place, guide) = if let Some(Layout::Grid(grid)) = layout {
        let cell = match own_place {
            Some(Place::Cell(cell)) => cell.clone(),
            _ => Cell::default(),
        };
        let own = own.map(|index| (index, dragged.bounds));
        in_grid(grid, areas, &container, &siblings, cell, own, pointer)?
    } else {
        let count = document.node(&container.path)?.children().len();
        let (axis, reversed) = flow(layout);
        let (index, guide) = match nearest(&siblings, pointer) {
            Some(near) => beside(&siblings, near, axis, reversed, container.bounds, pointer),
            None => (count, space(container.bounds)),
        };
        (index, None, guide)
    };

    // The same order and the same place.
    let before = |index| siblings.iter().filter(|s| s.index < index).count();
    if own.is_some_and(|own| before(own) == before(index)) && place.as_ref() == own_place {
        return None;
    }
    if !dragged.is_node && place.is_some() {
        return None;
    }
    Some(Target {
        to: Destination {
            container: container.path,
            index,
            place,
        },
        screen,
        guide,
    })
}

/// This one, or the nearest around it where something can be put. What is dragged can stay in the
/// one where it is.
fn open(document: &Document, areas: &Areas, area: Area, dragged: &[usize]) -> Option<Area> {
    let own = dragged.split_last().map(|(_, container)| container);
    let mut path = &area.path[..];
    loop {
        let node = document.node(path)?;
        if node.takes_more() || node.element == "div" && own == Some(path) {
            return areas.get(path);
        }
        path = path.split_last()?.1;
    }
}

/// The `div` under the pointer, or the one it is in when the pointer is at one of its sides.
fn container(
    document: &Document,
    areas: &Areas,
    hit: Area,
    pointer: Point<Pixels>,
) -> Option<Area> {
    let (_, parent) = hit.path.split_last()?;
    // A component has the canvas at its sides, and there it is not over it any more.
    if parent.is_empty() {
        return document
            .node(&hit.path)
            .is_some_and(|node| node.element == "div")
            .then_some(hit);
    }
    let axis = match document.node(parent)?.layout.as_ref() {
        Some(Layout::Grid(grid)) if grid.columns > 1 => Axis::Horizontal,
        Some(Layout::Grid(_)) => Axis::Vertical,
        layout => flow(layout).0,
    };
    let (start, end) = range(hit.bounds, axis);
    let side = SIDE.min((end - start) * 0.25);
    let at = pointer.along(axis);
    if document.node(&hit.path)?.element != "div" || at < start + side || at > end - side {
        areas.get(parent)
    } else {
        Some(hit)
    }
}

/// The direction in which the children go, and whether it is backwards.
fn flow(layout: Option<&Layout>) -> (Axis, bool) {
    match layout {
        Some(Layout::Flex(flex)) => match flex.direction {
            Direction::Row => (Axis::Horizontal, false),
            Direction::RowReverse => (Axis::Horizontal, true),
            Direction::Column => (Axis::Vertical, false),
            Direction::ColumnReverse => (Axis::Vertical, true),
        },
        _ => (Axis::Vertical, false),
    }
}

fn siblings(
    document: &Document,
    areas: &Areas,
    container: &Area,
    dragged: &[usize],
) -> Vec<Sibling> {
    let count = document
        .node(&container.path)
        .map_or(0, |node| node.children().len());
    let sibling = |index| {
        let path = [&container.path, &[index][..]].concat();
        let place = document.node(&path).and_then(|node| node.place.as_ref());
        let cell = match place {
            Some(Place::Cell(cell)) => cell.clone(),
            _ => Cell::default(),
        };
        if path == dragged || matches!(place, Some(Place::Absolute(_))) {
            return None;
        }
        Some(Sibling {
            index,
            bounds: areas.get(&path)?.bounds,
            is_pinned: cell.column.or(cell.row).is_some(),
            span: [cell.column_span.into(), cell.row_span.into()],
        })
    };
    (0..count).filter_map(sibling).collect()
}

/// The position of the sibling that is nearest to the pointer.
fn nearest(siblings: &[Sibling], pointer: Point<Pixels>) -> Option<usize> {
    let distance = |sibling: &Sibling| {
        let away = |axis| f32::from(outside(range(sibling.bounds, axis), pointer.along(axis)));
        away(Axis::Horizontal).hypot(away(Axis::Vertical))
    };
    let mut distances = siblings.iter().map(distance).enumerate();
    let first = distances.next()?;
    let nearest = distances.fold(first, |near, it| if it.1 < near.1 { it } else { near });
    Some(nearest.0)
}

/// Before or after a sibling, by the half of it where the pointer is.
fn beside(
    siblings: &[Sibling],
    near: usize,
    axis: Axis,
    reversed: bool,
    container: Bounds<Pixels>,
    pointer: Point<Pixels>,
) -> (usize, Guide) {
    let sibling = siblings[near];
    let across = axis.invert();
    let (start, end) = range(sibling.bounds, axis);
    let is_at_end = pointer.along(axis) > (start + end) / 2.;
    let is_after = is_at_end != reversed;

    let edge = if is_at_end { end } else { start };
    let neighbor = if is_after {
        siblings.get(near + 1)
    } else {
        near.checked_sub(1).map(|near| &siblings[near])
    };
    // In a container that wraps, the next one can be in another line.
    let neighbor = neighbor.map(|neighbor| neighbor.bounds).filter(|bounds| {
        let facing = range(*bounds, axis);
        let is_there = if is_at_end {
            facing.0 >= edge
        } else {
            facing.1 <= edge
        };
        is_there && overlap(range(*bounds, across), range(sibling.bounds, across))
    });
    let middle = neighbor.map_or(edge, |bounds| {
        let facing = range(bounds, axis);
        (edge + if is_at_end { facing.0 } else { facing.1 }) / 2.
    });

    let (first, last) = range(container, axis);
    let middle = middle.min(last - LINE / 2.).max(first + LINE / 2.);
    let lines = neighbor.map_or(sibling.bounds, |bounds| bounds.union(&sibling.bounds));
    let mut across = range(lines, across);
    if across.1 - across.0 < px(1.) {
        across = range(container, axis.invert());
    }
    let guide = Guide {
        bounds: from_ranges(axis, (middle - LINE / 2., middle + LINE / 2.), across),
        is_line: true,
    };
    (sibling.index + usize::from(is_after), guide)
}

/// In a free cell it takes that one. Over a sibling it goes before or after it, and then the grid
/// gives it the next free cell.
fn in_grid(
    grid: &Grid,
    areas: &Areas,
    container: &Area,
    siblings: &[Sibling],
    mut cell: Cell,
    own: Option<(usize, Bounds<Pixels>)>,
    pointer: Point<Pixels>,
) -> Option<(usize, Option<Place>, Guide)> {
    let (columns, rows) = areas.tracks(&container.path);
    let column = nearest_track(&columns, pointer.x)?;
    let row = nearest_track(&rows, pointer.y)?;
    // By the cell where it starts, because what is in it can be smaller or stick out.
    let covers = |bounds: Bounds<Pixels>, span: [usize; 2], column: usize, row: usize| {
        let is_in = |tracks: &[Range], start: Pixels, span: usize, track: usize| {
            let after = tracks.partition_point(|track| track.0 <= start + px(0.5));
            let first = after.saturating_sub(1);
            (first..first + span).contains(&track)
        };
        is_in(&columns, bounds.left(), span[0], column) && is_in(&rows, bounds.top(), span[1], row)
    };
    cell.column_span = cell.column_span.min(grid.columns);
    cell.row_span = cell.row_span.min(grid.rows.unwrap_or(u16::MAX));

    if let Some(near) = siblings
        .iter()
        .position(|s| covers(s.bounds, s.span, column, row))
    {
        // The order doesn't move what says its cell, nor what goes beside it.
        if siblings[near].is_pinned {
            return None;
        }
        let axis = if grid.columns == 1 {
            Axis::Vertical
        } else {
            Axis::Horizontal
        };
        let (index, guide) = beside(siblings, near, axis, false, container.bounds, pointer);
        cell.column = None;
        cell.row = None;
        let place = (cell != Cell::default()).then_some(Place::Cell(cell));
        return Some((index, place, guide));
    }
    if own.is_some_and(|(_, bounds)| {
        covers(
            bounds,
            [cell.column_span.into(), cell.row_span.into()],
            column,
            row,
        )
    }) {
        return None;
    }

    let column = column.min(columns.len() - usize::from(cell.column_span));
    let last_column = column + usize::from(cell.column_span) - 1;
    let row = match grid.rows {
        Some(count) => row.min(usize::from(count - cell.row_span)),
        None => row,
    };
    // A row after the last one doesn't exist yet, so it is free.
    let last_row = (row + usize::from(cell.row_span) - 1).min(rows.len() - 1);
    let is_taken = |s: &Sibling| {
        (column..=last_column).any(|c| (row..=last_row).any(|r| covers(s.bounds, s.span, c, r)))
    };
    if siblings.iter().any(is_taken) {
        return None;
    }
    cell.column = Some(column as u16 + 1);
    cell.row = Some(row as u16 + 1);
    let guide = Guide {
        bounds: from_ranges(
            Axis::Horizontal,
            (columns[column].0, columns[last_column].1),
            (rows[row].0, rows[last_row].1),
        ),
        is_line: false,
    };
    let count = siblings.last().map_or(0, |sibling| sibling.index + 1);
    let index = own.map_or(count, |(index, _)| index);
    Some((index, Some(Place::Cell(cell)), guide))
}

fn nearest_track(tracks: &[Range], at: Pixels) -> Option<usize> {
    let distance = |index: &usize| f32::from(outside(tracks[*index], at));
    (0..tracks.len()).min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// The distances that leave it there, from the same sides it already had.
pub(super) fn sides(
    place: &Absolute,
    bounds: Bounds<Pixels>,
    container: &Area,
    zoom: f32,
) -> Absolute {
    let from = container.bounds;
    let border = container.border;
    let length =
        |distance: Pixels| Some(Length::Px(f64::from((f32::from(distance) / zoom).round())));
    let has = |side: Option<Length>| side.is_some_and(|side| side != Length::Auto);
    let (right, bottom) = (has(place.right), has(place.bottom));
    Absolute {
        top: (has(place.top) || !bottom)
            .then(|| length(bounds.top() - from.top() - border.top))
            .flatten(),
        left: (has(place.left) || !right)
            .then(|| length(bounds.left() - from.left() - border.left))
            .flatten(),
        right: right
            .then(|| length(from.right() - border.right - bounds.right()))
            .flatten(),
        bottom: bottom
            .then(|| length(from.bottom() - border.bottom - bounds.bottom()))
            .flatten(),
    }
}

pub(super) fn space(bounds: Bounds<Pixels>) -> Guide {
    Guide {
        bounds,
        is_line: false,
    }
}

fn range(bounds: Bounds<Pixels>, axis: Axis) -> Range {
    let start = bounds.origin.along(axis);
    (start, start + bounds.size.along(axis))
}

fn from_ranges(axis: Axis, along: Range, across: Range) -> Bounds<Pixels> {
    let (x, y) = match axis {
        Axis::Horizontal => (along, across),
        Axis::Vertical => (across, along),
    };
    Bounds::new(point(x.0, y.0), size(x.1 - x.0, y.1 - y.0))
}

/// How far it is from the range. Nothing when it is in it.
fn outside(range: Range, at: Pixels) -> Pixels {
    (range.0 - at).max(at - range.1).max(px(0.))
}

/// More than what is left of rounding.
fn overlap(a: Range, b: Range) -> bool {
    a.1.min(b.1) - a.0.max(b.0) > px(0.5)
}
