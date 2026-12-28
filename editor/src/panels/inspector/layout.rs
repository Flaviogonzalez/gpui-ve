//! How a `div` places its children. Changing it moves them at once.

use gpui::{Context, Div, ParentElement};
use gpui_ve::{Align, Component, Direction, Flex, Grid, Justify, Layout, Node};

use super::position::size;
use crate::editor::Editor;
use crate::panels::controls::{Choice, field, list, options};
use crate::property::Property;
use crate::ui::{row, section};

const DIRECTIONS: [(&str, Direction); 4] = [
    ("→", Direction::Row),
    ("↓", Direction::Column),
    ("←", Direction::RowReverse),
    ("↑", Direction::ColumnReverse),
];

const DISTRIBUTE: [(&str, Option<Justify>); 7] = [
    ("Default", None),
    ("Start", Some(Justify::Start)),
    ("Center", Some(Justify::Center)),
    ("End", Some(Justify::End)),
    ("Space between", Some(Justify::Between)),
    ("Space around", Some(Justify::Around)),
    ("Space evenly", Some(Justify::Evenly)),
];

pub(super) const MARGIN: [Property; 4] = [
    Property::MarginTop,
    Property::MarginRight,
    Property::MarginBottom,
    Property::MarginLeft,
];

pub(super) const PADDING: [Property; 4] = [
    Property::PaddingTop,
    Property::PaddingRight,
    Property::PaddingBottom,
    Property::PaddingLeft,
];

const ALIGN: [(&str, Option<Align>); 6] = [
    ("Default", None),
    ("Start", Some(Align::Start)),
    ("Center", Some(Align::Center)),
    ("End", Some(Align::End)),
    ("Baseline", Some(Align::Baseline)),
    ("Stretch", Some(Align::Stretch)),
];

/// The view is as big as its screen, so it doesn't say its size nor what is left around it.
pub(super) fn layout(node: &Node, is_view: bool, editor: &Editor, cx: &Context<Editor>) -> Div {
    let field = |property, hint| field(property, hint, editor, cx);
    let layout = node.layout.as_ref();
    // The gaps are the same in both, so they are kept.
    let [gap_x, gap_y] = layout.map_or([None, None], Layout::gaps);
    let kind = |name, is_on, layout: Option<Layout>| {
        Choice::new(name, is_on, move |component, path| {
            if is_on {
                return Some(());
            }
            component.set_layout(path, layout.clone())
        })
    };
    let flex = Layout::Flex(Flex {
        gap_x,
        gap_y,
        ..Flex::default()
    });
    let grid = Layout::Grid(Grid {
        columns: 2,
        rows: None,
        gap_x,
        gap_y,
    });
    let kinds = [
        kind("Block", layout.is_none(), None),
        kind("Flex", matches!(layout, Some(Layout::Flex(_))), Some(flex)),
        kind("Grid", matches!(layout, Some(Layout::Grid(_))), Some(grid)),
    ];
    let is_div = node.element == "div";
    let mut section = section("Layout");
    if is_div {
        section = section.child(row("Display").child(options(kinds, cx)));
        let children = [("Free", false), ("Locked", true)].map(|(name, locked)| {
            Choice::new(name, node.locked == locked, move |component, path| {
                component.node_mut(path)?.locked = locked;
                Some(())
            })
        });
        section = section.child(row("Children").child(options(children, cx)));
    }
    if !is_view {
        section = section.children(size(node, editor, cx));
    }

    match layout {
        Some(Layout::Flex(flex)) => {
            let directions = DIRECTIONS.map(|(name, direction)| {
                Choice::new(name, flex.direction == direction, move |component, path| {
                    change(component, path, |flex| flex.direction = direction)
                })
            });
            let distribute = DISTRIBUTE.map(|(name, justify)| {
                Choice::new(name, flex.justify == justify, move |component, path| {
                    change(component, path, |flex| flex.justify = justify)
                })
            });
            let align = ALIGN.map(|(name, align)| {
                Choice::new(name, flex.align == align, move |component, path| {
                    change(component, path, |flex| flex.align = align)
                })
            });
            let wrap = [("Yes", true), ("No", false)].map(|(name, wrap)| {
                Choice::new(name, flex.wrap == wrap, move |component, path| {
                    change(component, path, |flex| flex.wrap = wrap)
                })
            });
            section = section
                .child(row("Direction").child(options(directions, cx)))
                .child(row("Distribute").child(list("distribute", distribute.into(), editor, cx)))
                .child(row("Align").child(list("align", align.into(), editor, cx)))
                .child(row("Wrap").child(options(wrap, cx)));
        }
        Some(Layout::Grid(_)) => {
            section = section.child(
                row("Tracks")
                    .child(field(Property::Columns, "COLS"))
                    .child(field(Property::Rows, "ROWS")),
            );
        }
        None => {}
    }
    if layout.is_some() {
        section = section.child(
            row("Gap")
                .child(field(Property::GapX, "X"))
                .child(field(Property::GapY, "Y")),
        );
    }
    let sides = |name, [top, right, bottom, left]: [Property; 4]| {
        [
            row(name).child(field(top, "T")).child(field(right, "R")),
            row("").child(field(bottom, "B")).child(field(left, "L")),
        ]
    };
    if !is_view {
        section = section.children(sides("Margin", MARGIN));
    }
    section.children(sides("Padding", PADDING))
}

fn change(component: &mut Component, path: &[usize], change: impl Fn(&mut Flex)) -> Option<()> {
    match &mut component.node_mut(path)?.layout {
        Some(Layout::Flex(flex)) => {
            change(flex);
            Some(())
        }
        _ => None,
    }
}
