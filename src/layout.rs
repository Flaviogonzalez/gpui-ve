//! How a container places its children.
//!
//! It is apart from the style, because the canvas has to know it: it decides which guides to show
//! while something is dragged, and what is written when it is dropped.

use serde::{Deserialize, Serialize};

use crate::{Length, StyleValue};

/// A style method of GPUI, with its value if it takes one.
pub type Call = (&'static str, Option<StyleValue>);

/// The layout of a `div`. Without one it is a block: its children go one below the other.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    Flex(Flex),
    Grid(Grid),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Flex {
    pub direction: Direction,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wrap: bool,
    /// Between columns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap_x: Option<Length>,
    /// Between rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap_y: Option<Length>,
    /// Along the direction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub justify: Option<Justify>,
    /// Across the direction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Justify {
    Start,
    Center,
    End,
    Between,
    Around,
    Evenly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Start,
    Center,
    End,
    Baseline,
    Stretch,
}

/// The columns are all as wide, and so are the rows as high when their number is given. GPUI has
/// no way to give a size to each.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    pub columns: u16,
    /// Without it there are as many as needed, each as high as what is in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap_x: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap_y: Option<Length>,
}

/// Where a node goes, when its container doesn't decide it by the order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// In a grid.
    Cell(Cell),
    /// Out of the layout, at a distance from the sides of its container.
    Absolute(Absolute),
}

/// Columns and rows start at 1. Without them, it goes to the next free cell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cell {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<u16>,
    #[serde(skip_serializing_if = "is_one")]
    pub column_span: u16,
    #[serde(skip_serializing_if = "is_one")]
    pub row_span: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Absolute {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<Length>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<Length>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom: Option<Length>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<Length>,
}

fn is_one(span: &u16) -> bool {
    *span == 1
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            column: None,
            row: None,
            column_span: 1,
            row_span: 1,
        }
    }
}

impl Layout {
    /// The gaps between columns and between rows.
    pub fn gaps(&self) -> [Option<Length>; 2] {
        match self {
            Layout::Flex(flex) => [flex.gap_x, flex.gap_y],
            Layout::Grid(grid) => [grid.gap_x, grid.gap_y],
        }
    }

    /// The GPUI methods that give a `div` this layout, in order.
    pub fn calls(&self) -> Vec<Call> {
        let mut calls = match self {
            Layout::Flex(flex) => flex.calls(),
            Layout::Grid(grid) => {
                let mut calls = vec![("grid", None), number("grid_cols", grid.columns)];
                calls.extend(grid.rows.map(|rows| number("grid_rows", rows)));
                calls
            }
        };
        match self.gaps() {
            [Some(x), Some(y)] if x == y => calls.push(("gap", Some(StyleValue::Length(x)))),
            [x, y] => calls.extend(lengths([("gap_x", x), ("gap_y", y)])),
        }
        calls
    }

    /// The same as [`Layout::calls`], in Rust.
    pub fn code(&self) -> String {
        code(&self.calls())
    }
}

impl Flex {
    fn calls(&self) -> Vec<Call> {
        let direction = match self.direction {
            Direction::Row => None,
            Direction::Column => Some("flex_col"),
            Direction::RowReverse => Some("flex_row_reverse"),
            Direction::ColumnReverse => Some("flex_col_reverse"),
        };
        let wrap = self.wrap.then_some("flex_wrap");
        let justify = self.justify.map(|justify| match justify {
            Justify::Start => "justify_start",
            Justify::Center => "justify_center",
            Justify::End => "justify_end",
            Justify::Between => "justify_between",
            Justify::Around => "justify_around",
            Justify::Evenly => "justify_evenly",
        });
        let align = self.align.map(|align| match align {
            Align::Start => "items_start",
            Align::Center => "items_center",
            Align::End => "items_end",
            Align::Baseline => "items_baseline",
            Align::Stretch => "items_stretch",
        });
        [Some("flex"), direction, wrap, justify, align]
            .into_iter()
            .flatten()
            .map(|name| (name, None))
            .collect()
    }
}

impl Place {
    /// The GPUI methods that put an element there, in order.
    pub fn calls(&self) -> Vec<Call> {
        let mut calls = Vec::new();
        match self {
            // In GPUI the span also replaces the start, so it goes first.
            Place::Cell(cell) => {
                if cell.column_span != 1 {
                    calls.push(number("col_span", cell.column_span));
                }
                calls.extend(cell.column.map(|start| number("col_start", start)));
                if cell.row_span != 1 {
                    calls.push(number("row_span", cell.row_span));
                }
                calls.extend(cell.row.map(|start| number("row_start", start)));
            }
            Place::Absolute(_) => {
                calls.push(("absolute", None));
                calls.extend(lengths(self.sides()));
            }
        }
        calls
    }

    /// The same as [`Place::calls`], in Rust.
    pub fn code(&self) -> String {
        code(&self.calls())
    }

    /// Its lengths, with the name of the side.
    pub(crate) fn sides(&self) -> [(&'static str, Option<Length>); 4] {
        match self {
            Place::Cell(_) => [("", None); 4],
            Place::Absolute(place) => [
                ("top", place.top),
                ("right", place.right),
                ("bottom", place.bottom),
                ("left", place.left),
            ],
        }
    }
}

fn number(name: &'static str, value: impl Into<f64>) -> Call {
    (name, Some(StyleValue::Number(value.into())))
}

fn lengths<const N: usize>(
    lengths: [(&'static str, Option<Length>); N],
) -> impl Iterator<Item = Call> {
    lengths
        .into_iter()
        .filter_map(|(name, length)| Some((name, Some(StyleValue::Length(length?)))))
}

fn code(calls: &[Call]) -> String {
    let calls = calls.iter().map(|(name, value)| match value {
        Some(StyleValue::Number(value)) => format!(".{name}({value})"),
        Some(StyleValue::Length(value)) => format!(".{name}({})", value.code()),
        _ => format!(".{name}()"),
    });
    calls.collect()
}

/// Whether a style method belongs in the layout of the node.
pub(crate) fn is_layout_method(name: &str) -> bool {
    let exact = [
        "block",
        "flex",
        "flex_row",
        "flex_row_reverse",
        "flex_col",
        "flex_col_reverse",
        "flex_wrap",
        "flex_wrap_reverse",
        "flex_nowrap",
    ];
    exact.contains(&name) || is_one_of(name, &["grid", "gap", "items", "justify", "content"])
}

/// Whether a style method belongs in the place of the node.
pub(crate) fn is_place_method(name: &str) -> bool {
    is_one_of(
        name.strip_prefix("neg_").unwrap_or(name),
        &[
            "absolute", "relative", "inset", "top", "right", "bottom", "left", "col", "row",
        ],
    )
}

/// `gap` and also its variants, such as `gap_2`.
fn is_one_of(name: &str, families: &[&str]) -> bool {
    families.iter().any(|family| {
        name.strip_prefix(family)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
    })
}
