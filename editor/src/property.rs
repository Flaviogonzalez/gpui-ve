//! What can be changed of a node by writing it: how it is read, and what is written.

use gpui::{AbsoluteLength, DefiniteLength, Length as GpuiLength, Rgba};
use gpui_ve::{
    Absolute, Cell, Color, Component, Content, Grid, Layout, Length, Node, Place, StyleValue, Text,
};

use crate::{data, screen, style};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Property {
    ScreenWidth,
    ScreenHeight,
    /// What a text says.
    Text,
    /// One of the texts that a copy can say, by its position in its component.
    TextOfCopy(usize),
    /// The name of a component.
    Name,
    /// The file of the user's code that has the states of the view.
    StatesFile,
    /// Where a component is in the canvas.
    X,
    Y,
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
    MarginTop,
    MarginRight,
    MarginBottom,
    MarginLeft,
    PaddingTop,
    PaddingRight,
    PaddingBottom,
    PaddingLeft,
    FontFamily,
    FontSize,
    LineHeight,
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
            Self::MarginTop => "mt",
            Self::MarginRight => "mr",
            Self::MarginBottom => "mb",
            Self::MarginLeft => "ml",
            Self::PaddingTop => "pt",
            Self::PaddingRight => "pr",
            Self::PaddingBottom => "pb",
            Self::PaddingLeft => "pl",
            Self::FontFamily => "font_family",
            Self::LineHeight => "line_height",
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

    /// Any value for its method, to know what it changes.
    pub(crate) fn like(self) -> StyleValue {
        match self {
            _ if self.is_color() => StyleValue::Color("#000000".into()),
            Self::Opacity => StyleValue::Number(1.),
            Self::FontFamily => StyleValue::Text(Text {
                text: String::new(),
            }),
            _ => StyleValue::Length(Length::Px(0.)),
        }
    }

    /// What is written in it is kept as it is.
    pub fn is_text(self) -> bool {
        matches!(
            self,
            Self::Text | Self::TextOfCopy(_) | Self::Name | Self::FontFamily | Self::StatesFile
        )
    }

    /// Nothing when what is in this path doesn't say it.
    pub fn read(self, component: &Component, path: &[usize]) -> Option<String> {
        match self {
            Self::ScreenWidth => Some(screen::of(component).width.to_string()),
            Self::ScreenHeight => Some(screen::of(component).height.to_string()),
            Self::Name => Some(component.name.clone()),
            Self::StatesFile => component.states.as_ref().map(|states| states.file.clone()),
            Self::X => Some(component.at.unwrap_or_default().x.to_string()),
            Self::Y => Some(component.at.unwrap_or_default().y.to_string()),
            Self::Text => match component.content(path)? {
                Content::Text(text) => Some(text.clone()),
                Content::Property(name) => component.default_text(name).map(str::to_owned),
                _ => None,
            },
            _ => self.read_node(component.node(path)?),
        }
    }

    pub(crate) fn read_node(self, node: &Node) -> Option<String> {
        // What it is worth is not known.
        if self
            .method()
            .is_some_and(|method| data::in_style(node, method).is_some())
        {
            return None;
        }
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
            Self::ScreenWidth
            | Self::ScreenHeight
            | Self::Text
            | Self::TextOfCopy(_)
            | Self::Name
            | Self::StatesFile
            | Self::X
            | Self::Y => None,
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
            Self::MarginTop => style.margin.top.map(any),
            Self::MarginRight => style.margin.right.map(any),
            Self::MarginBottom => style.margin.bottom.map(any),
            Self::MarginLeft => style.margin.left.map(any),
            Self::PaddingTop => style.padding.top.map(definite),
            Self::PaddingRight => style.padding.right.map(definite),
            Self::PaddingBottom => style.padding.bottom.map(definite),
            Self::PaddingLeft => style.padding.left.map(definite),
            Self::FontFamily => style.text.font_family.map(|name| name.to_string()),
            // Alone, a number is how many times the size of the text.
            Self::LineHeight => style.text.line_height.map(|height| match height {
                DefiniteLength::Fraction(times) => ((times * 100.).round() / 100.).to_string(),
                DefiniteLength::Absolute(AbsoluteLength::Pixels(height)) => {
                    format!("{}px", f32::from(height))
                }
                height => definite(height),
            }),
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
            Some(StyleValue::Color(color)) if Some(name) == self.method() => Color::parse(color),
            _ => None,
        });
        Some(color_text(written.next_back().unwrap_or(Color(resolved))))
    }

    /// Writes what the user typed. Nothing changes when it is not a value for this.
    pub fn write(self, component: &mut Component, path: &[usize], text: &str) -> Option<()> {
        match self {
            Self::Text => {
                match component.content_mut(path)? {
                    Content::Text(old) => *old = text.to_owned(),
                    Content::Property(name) => {
                        let name = name.clone();
                        component.set_default_text(&name, text)?;
                    }
                    _ => return None,
                }
                return Some(());
            }
            // It is in another component, so the document does it.
            Self::TextOfCopy(_) => return None,
            Self::Name => {
                // It is the one of its type in Rust.
                let mut letters = text.chars();
                let is_name = letters.next().is_some_and(|c| c.is_ascii_alphabetic())
                    && letters.all(|c| c.is_ascii_alphanumeric() || c == '_');
                is_name.then(|| component.name = text.to_owned())?;
                return Some(());
            }
            Self::StatesFile => {
                let file = text.trim().replace('\\', "/");
                if file.is_empty() {
                    component.states = None;
                } else {
                    component.states.get_or_insert_default().file = file;
                }
                return Some(());
            }
            Self::X | Self::Y => {
                let mut at = component.at.unwrap_or_default();
                *(if self == Self::X {
                    &mut at.x
                } else {
                    &mut at.y
                }) = text.trim().parse().ok()?;
                component.at = Some(at);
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
        if self.method().is_some() {
            return self.write_node(component.node_mut(path)?, text);
        }
        let text = text.trim().to_lowercase();
        let text = text.as_str();
        let is_empty = text.is_empty();
        let current = component.node(path)?.clone();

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

    /// The same for what is in the style of a node.
    pub(crate) fn write_node(self, node: &mut Node, text: &str) -> Option<()> {
        let method = self.method()?;
        let name = text.trim();
        let text = name.to_lowercase();
        let text = text.as_str();
        if text.is_empty() {
            style::clear(node, (method, Some(self.like())));
            return Some(());
        }
        let value = if self.is_color() {
            let Color(color) = parse_color(text)?;
            StyleValue::Color(match color & 0xff {
                0xff => format!("#{:06x}", color >> 8),
                _ => format!("#{color:08x}"),
            })
        } else if self == Self::FontFamily {
            StyleValue::Text(Text { text: name.into() })
        } else if self == Self::Opacity {
            let percent: f64 = text.trim_end_matches('%').trim().parse().ok()?;
            let percent = percent.is_finite().then_some(percent)?;
            StyleValue::Number(percent.clamp(0., 100.) / 100.)
        } else {
            let length = match text.parse::<f64>() {
                Ok(times) if self == Self::LineHeight && times.is_finite() => {
                    Length::Relative(times)
                }
                _ => parse(text)?,
            };
            let is_margin = method.starts_with('m');
            (is_margin || is_positive(length)).then_some(())?;
            StyleValue::Length(length)
        };
        style::apply(gpui::StyleRefinement::default(), method, Some(&value)).ok()?;
        style::set(node, (method, Some(value)));
        Some(())
    }
}

/// `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(51, 51, 51)` or `rgba(51, 51, 51, 0.5)`. The `#` can be
/// missing.
pub(crate) fn parse_color(text: &str) -> Option<Color> {
    let text = text.trim();
    let Some((name, numbers)) = text.split_once('(') else {
        let digits = text.trim_start_matches('#');
        if digits.len() == 3 {
            let twice: String = digits.chars().flat_map(|digit| [digit, digit]).collect();
            return Color::parse(&format!("#{twice}"));
        }
        return Color::parse(&format!("#{digits}"));
    };
    if !matches!(name.trim(), "rgb" | "rgba") {
        return None;
    }
    let numbers: Vec<_> = numbers
        .strip_suffix(')')?
        .split(',')
        .map(str::trim)
        .collect();
    let (channels, alpha) = match numbers[..] {
        [r, g, b] => ([r, g, b], 1.),
        [r, g, b, alpha] => {
            let alpha: f64 = match alpha.strip_suffix('%') {
                Some(percent) => percent.trim().parse::<f64>().ok()? / 100.,
                None => alpha.parse().ok()?,
            };
            ([r, g, b], alpha)
        }
        _ => return None,
    };
    if !(0. ..=1.).contains(&alpha) {
        return None;
    }
    let alpha = (alpha * 255.).round() as u32;
    let rgb = channels.iter().try_fold(0, |all, channel| {
        Some(all << 8 | u32::from(channel.parse::<u8>().ok()?))
    })?;
    Some(Color(rgb << 8 | alpha))
}

/// With its opacity only when it has one.
fn color_text(Color(color): Color) -> String {
    let [r, g, b, alpha] = color.to_be_bytes();
    if alpha == 0xff {
        return format!("#{:06x}", color >> 8);
    }
    // Two decimals, or three when with two it would be another one.
    let alpha = f64::from(alpha);
    let shorter = [100., 1000.].map(|by| (alpha / 255. * by).round() / by);
    let is_same = (shorter[0] * 255.).round() == alpha;
    let alpha = if is_same { shorter[0] } else { shorter[1] };
    format!("rgba({r}, {g}, {b}, {alpha})")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_is_read_in_any_way_and_written_in_one() {
        for (text, expected) in [
            ("#2C2C3F".to_lowercase().as_str(), "#2c2c3f"),
            ("fff", "#ffffff"),
            ("rgb(51, 51, 51)", "#333333"),
            ("rgba(51,51,51,1)", "#333333"),
            ("rgba(51, 51, 51, 0.5)", "rgba(51, 51, 51, 0.5)"),
            ("rgba(0, 0, 0, 25%)", "rgba(0, 0, 0, 0.25)"),
            ("#00000080", "rgba(0, 0, 0, 0.5)"),
        ] {
            assert_eq!(color_text(parse_color(text).unwrap()), expected, "{text}");
        }
        for text in [
            "",
            "red",
            "rgb(1, 2)",
            "rgb(256, 0, 0)",
            "rgba(0, 0, 0, 2)",
            "#12345",
        ] {
            assert!(parse_color(text).is_none(), "{text}");
        }
        // Every opacity is still the same after reading what was written.
        for alpha in 0..=255 {
            let color = Color(0x10203000 | alpha);
            assert_eq!(parse_color(&color_text(color)), Some(color));
        }
    }
}
