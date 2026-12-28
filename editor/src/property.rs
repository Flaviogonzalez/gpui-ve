//! What can be changed of a node by writing it: how it is read, and what is written.

use gpui::{AbsoluteLength, DefiniteLength, Length as GpuiLength, Rgba};
use gpui_ve::{
    Absolute, Cell, Color, Component, Content, Grid, Layout, Length, Node, Place, StyleValue,
};

use crate::{screen, style};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Property {
    ScreenWidth,
    ScreenHeight,
    /// What a text says.
    Text,
    Top,
    Right,
    Bottom,
    Left,
    Column,
    Row,
    ColumnSpan,
    RowSpan,
    Width,
    Height,
    GapX,
    GapY,
    Columns,
    Rows,
    PaddingX,
    PaddingY,
    FontSize,
    TextColor,
    Fill,
    Radius,
    Border,
    BorderColor,
    Opacity,
}

impl Property {
    /// The style method that writes it, if it is part of the style.
    pub fn method(self) -> Option<&'static str> {
        Some(match self {
            Self::Width => "w",
            Self::Height => "h",
            Self::PaddingX => "px",
            Self::PaddingY => "py",
            Self::FontSize => "text_size",
            Self::TextColor => "text_color",
            Self::Fill => "bg",
            Self::Radius => "rounded",
            Self::Border => "border",
            Self::BorderColor => "border_color",
            Self::Opacity => "opacity",
            _ => return None,
        })
    }

    pub fn is_color(self) -> bool {
        matches!(self, Self::TextColor | Self::Fill | Self::BorderColor)
    }

    /// Nothing when what is in this path doesn't say it.
    pub fn read(self, component: &Component, path: &[usize]) -> Option<String> {
        match self {
            Self::ScreenWidth => Some(screen::of(component).width.to_string()),
            Self::ScreenHeight => Some(screen::of(component).height.to_string()),
            Self::Text => match component.content(path)? {
                Content::Text(text) => Some(text.clone()),
                _ => None,
            },
            _ => self.read_node(component.node(path)?),
        }
    }

    pub(crate) fn read_node(self, node: &Node) -> Option<String> {
        let place = match &node.place {
            Some(Place::Absolute(place)) => place.clone(),
            _ => Absolute::default(),
        };
        let cell = match &node.place {
            Some(Place::Cell(cell)) => cell.clone(),
            _ => Cell::default(),
        };
        let grid = match &node.layout {
            Some(Layout::Grid(grid)) => Some(grid),
            _ => None,
        };
        let gaps = node.layout.as_ref().map_or([None, None], Layout::gaps);
        let style = style::resolve(node);
        let number = |number: Option<u16>| number.map(|number| number.to_string());
        match self {
            Self::ScreenWidth | Self::ScreenHeight | Self::Text => None,
            Self::Top => place.top.map(length),
            Self::Right => place.right.map(length),
            Self::Bottom => place.bottom.map(length),
            Self::Left => place.left.map(length),
            Self::Column => number(cell.column),
            Self::Row => number(cell.row),
            Self::ColumnSpan => number(Some(cell.column_span)),
            Self::RowSpan => number(Some(cell.row_span)),
            Self::GapX => gaps[0].map(length),
            Self::GapY => gaps[1].map(length),
            Self::Columns => number(grid.map(|grid| grid.columns)),
            Self::Rows => number(grid.and_then(|grid| grid.rows)),
            Self::Width => style.size.width.map(any),
            Self::Height => style.size.height.map(any),
            Self::PaddingX => same([style.padding.left, style.padding.right]).map(definite),
            Self::PaddingY => same([style.padding.top, style.padding.bottom]).map(definite),
            Self::FontSize => style.text.font_size.map(absolute),
            Self::Radius => {
                let radii = style.corner_radii;
                let corners = [radii.top_left, radii.top_right];
                let bottom = [radii.bottom_left, radii.bottom_right];
                same([corners, bottom].concat()).map(absolute)
            }
            Self::Border => {
                let widths = style.border_widths;
                same([widths.top, widths.right, widths.bottom, widths.left]).map(absolute)
            }
            Self::Opacity => style
                .opacity
                .map(|opacity| (opacity * 100.).round().to_string()),
            Self::TextColor => self.color(node, style.text.color.map(Rgba::from)),
            Self::BorderColor => self.color(node, style.border_color.map(Rgba::from)),
            Self::Fill => {
                let fill = style.background.as_ref().and_then(|fill| fill.color());
                self.color(node, fill.and_then(|fill| fill.as_solid()).map(Rgba::from))
            }
        }
    }

    /// As it is written if it can be, because the one of GPUI is not the same after converting it.
    fn color(self, node: &Node, resolved: Option<Rgba>) -> Option<String> {
        let resolved = u32::from(resolved?);
        let rules = node.style.iter().filter(|rule| rule.conditions.is_empty());
        let calls = rules.flat_map(|rule| &rule.apply).flat_map(|m| m.calls());
        let mut written = calls.filter_map(|(name, value)| match value {
            Some(StyleValue::Color(color)) if Some(name) == self.method() => Some(color.clone()),
            _ => None,
        });
        let text = match resolved & 0xff {
            0xff => format!("#{:06x}", resolved >> 8),
            _ => format!("#{resolved:08x}"),
        };
        Some(written.next_back().unwrap_or(text))
    }

    /// Writes what the user typed. Nothing changes when it is not a value for this.
    pub fn write(self, component: &mut Component, path: &[usize], text: &str) -> Option<()> {
        match self {
            Self::Text => {
                let Content::Text(old) = component.content_mut(path)? else {
                    return None;
                };
                *old = text.to_owned();
                return Some(());
            }
            Self::ScreenWidth | Self::ScreenHeight => {
                let side = text.trim().parse().ok().filter(|side| *side > 0)?;
                let mut screen = screen::of(component);
                *(if self == Self::ScreenWidth {
                    &mut screen.width
                } else {
                    &mut screen.height
                }) = side;
                component.screen = Some(screen);
                return Some(());
            }
            _ => {}
        }
        let text = text.trim().to_lowercase();
        let text = text.as_str();
        let is_empty = text.is_empty();
        let current = component.node(path)?.clone();

        if let Some(method) = self.method() {
            let node = component.node_mut(path)?;
            if is_empty {
                // Any value does, because it is only to know what it changes.
                let like = if self.is_color() {
                    StyleValue::Color("#000000".into())
                } else if self == Self::Opacity {
                    StyleValue::Number(1.)
                } else {
                    StyleValue::Length(Length::Px(0.))
                };
                style::clear(node, (method, Some(like)));
                return Some(());
            }
            let value = if self.is_color() {
                let color = format!("#{}", text.trim_start_matches('#'));
                Color::parse(&color)?;
                StyleValue::Color(color)
            } else if self == Self::Opacity {
                let percent: f64 = text.trim_end_matches('%').trim().parse().ok()?;
                let percent = percent.is_finite().then_some(percent)?;
                StyleValue::Number(percent.clamp(0., 100.) / 100.)
            } else {
                let length = parse(text)?;
                is_positive(length).then_some(())?;
                StyleValue::Length(length)
            };
            style::apply(gpui::StyleRefinement::default(), method, Some(&value)).ok()?;
            style::set(node, (method, Some(value)));
            return Some(());
        }

        let number = if is_empty || text == "auto" {
            None
        } else {
            text.parse::<u16>().ok()
        };
        match self {
            Self::Top | Self::Right | Self::Bottom | Self::Left => {
                let Some(Place::Absolute(mut place)) = current.place else {
                    return None;
                };
                let side = match self {
                    Self::Top => &mut place.top,
                    Self::Right => &mut place.right,
                    Self::Bottom => &mut place.bottom,
                    _ => &mut place.left,
                };
                *side = if is_empty { None } else { Some(parse(text)?) };
                component.node_mut(path)?.place = Some(Place::Absolute(place));
            }
            Self::Column | Self::Row | Self::ColumnSpan | Self::RowSpan => {
                let mut cell = match current.place {
                    Some(Place::Cell(cell)) => cell,
                    None => Cell::default(),
                    Some(Place::Absolute(_)) => return None,
                };
                if number.is_none() && !is_empty && text != "auto" {
                    return None;
                }
                match self {
                    Self::Column => cell.column = number,
                    Self::Row => cell.row = number,
                    Self::ColumnSpan => cell.column_span = number.unwrap_or(1),
                    _ => cell.row_span = number.unwrap_or(1),
                }
                let place = (cell != Cell::default()).then_some(Place::Cell(cell));
                component.node_mut(path)?.place = place;
            }
            Self::Columns | Self::Rows => {
                let Some(Layout::Grid(grid)) = current.layout else {
                    return None;
                };
                let grid = match self {
                    Self::Columns => Grid {
                        columns: number.filter(|count| *count > 0)?,
                        ..grid
                    },
                    _ if number.is_none() && !is_empty && text != "auto" => return None,
                    _ if number == Some(0) => return None,
                    _ => Grid {
                        rows: number,
                        ..grid
                    },
                };
                component.set_layout(path, Some(Layout::Grid(grid)))?;
            }
            _ => {
                let gap = if is_empty { None } else { Some(parse(text)?) };
                if gap.is_some_and(|gap| !is_positive(gap)) {
                    return None;
                }
                let mut layout = current.layout?;
                let [x, y] = match &mut layout {
                    Layout::Flex(flex) => [&mut flex.gap_x, &mut flex.gap_y],
                    Layout::Grid(grid) => [&mut grid.gap_x, &mut grid.gap_y],
                };
                *(if self == Self::GapX { x } else { y }) = gap;
                component.set_layout(path, Some(layout))?;
            }
        }
        Some(())
    }
}

/// The same text with its number changed, for the arrows of the keyboard.
pub fn step(text: &str, by: f64) -> Option<String> {
    let end = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(text.len());
    let number: f64 = text[..end].parse().ok()?;
    Some(format!("{}{}", number + by, &text[end..]))
}

/// `16`, `16px`, `1rem`, `50%` or `auto`.
fn parse(text: &str) -> Option<Length> {
    if text == "auto" {
        return Some(Length::Auto);
    }
    let number = |text: &str| {
        let number: f64 = text.trim().parse().ok()?;
        number.is_finite().then_some(number)
    };
    if let Some(text) = text.strip_suffix("rem") {
        number(text).map(Length::Rem)
    } else if let Some(text) = text.strip_suffix('%') {
        number(text).map(|value| Length::Relative(value / 100.))
    } else {
        number(text.strip_suffix("px").unwrap_or(text)).map(Length::Px)
    }
}

fn is_positive(length: Length) -> bool {
    match length {
        Length::Px(value) | Length::Rem(value) | Length::Relative(value) => value >= 0.,
        Length::Auto => true,
    }
}

/// Without the unit when it is pixels.
fn length(length: Length) -> String {
    match length {
        Length::Px(value) => value.to_string(),
        Length::Rem(value) => format!("{value}rem"),
        // Less than what is lost with the numbers of GPUI.
        Length::Relative(value) => format!("{}%", (value * 10000.).round() / 100.),
        Length::Auto => "auto".into(),
    }
}

fn absolute(value: AbsoluteLength) -> String {
    match value {
        AbsoluteLength::Pixels(value) => f32::from(value).to_string(),
        AbsoluteLength::Rems(value) => format!("{}rem", value.0),
    }
}

fn definite(value: DefiniteLength) -> String {
    match value {
        DefiniteLength::Absolute(value) => absolute(value),
        DefiniteLength::Fraction(value) => length(Length::Relative(value.into())),
    }
}

fn any(value: GpuiLength) -> String {
    match value {
        GpuiLength::Definite(value) => definite(value),
        GpuiLength::Auto => "auto".into(),
    }
}

/// The value of all of them, if it is only one.
fn same<T: PartialEq>(values: impl IntoIterator<Item = Option<T>>) -> Option<T> {
    let mut values = values.into_iter();
    let first = values.next()??;
    values
        .all(|value| value.as_ref() == Some(&first))
        .then_some(first)
}
