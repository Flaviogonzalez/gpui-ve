//! Calls the style methods of GPUI by their name, and changes the ones of a node.
//!
//! There are many ways to say the same: `size` and `w`, or `text_sm` and `text_size`. None of them
//! is known here. What a method does is what changes in a style of GPUI after calling it.

use std::any::Any;
use std::collections::HashMap;
use std::sync::LazyLock;

use gpui::{
    AbsoluteLength, DefiniteLength, FontWeight, Hsla, Length as GpuiLength, StyleRefinement,
    Styled, auto, px, relative, rems, rgba,
};
use gpui_ve::{Color, DataType, Length, Method, Node, StyleRule, StyleValue};

use crate::theme;

type Plain = fn(Box<dyn Any>) -> Box<dyn Any>;

/// The methods that take nothing, which GPUI lists by itself.
static PLAIN: LazyLock<HashMap<&str, Plain>> = LazyLock::new(|| {
    gpui::styled_reflection::methods::<StyleRefinement>()
        .into_iter()
        .map(|method| (method.name, method.function))
        .collect()
});

/// Calls the method `name`. It is an error when it can't be called from here.
pub(crate) fn apply(
    style: StyleRefinement,
    name: &str,
    value: Option<&StyleValue>,
) -> Result<StyleRefinement, String> {
    let styled = match value {
        None => PLAIN.get(name).map(|method| {
            let style = method(Box::new(style));
            *style.downcast().expect("it returns what it takes")
        }),
        Some(StyleValue::Number(value)) => with_number(style, name, *value),
        Some(StyleValue::Length(value)) => with_length(style, name, *value),
        Some(StyleValue::Color(value)) => {
            let Some(color) = Color::parse(value) else {
                return Err(format!("`{value}` is not a color"));
            };
            with_color(style, name, rgba(color.0).into())
        }
        Some(StyleValue::Text(value)) => {
            let text = value.text.clone();
            (name == "font_family").then(|| style.font_family(text))
        }
        Some(StyleValue::Data(_)) => with_data(style, name, theme::by_state().into()),
        Some(StyleValue::Theme(value)) => {
            return Err(format!(
                "`{name}` uses `{}` of the theme, which is not read yet",
                value.theme
            ));
        }
    };
    styled.ok_or_else(|| match value {
        None => format!("GPUI has no style method `{name}` that takes nothing"),
        Some(_) => format!("`{name}` can't be drawn with this value"),
    })
}

/// The type of the data that a method takes as it is.
pub(crate) fn data_type(name: &str) -> Option<DataType> {
    let style = StyleRefinement::default();
    if with_color(style.clone(), name, Hsla::default()).is_some() {
        Some(DataType::Color)
    } else {
        with_float(style, name, 1.).map(|_| DataType::Number)
    }
}

/// The value is only known when the view is used. A color is drawn as `mark`, softer when it is
/// behind something, and a number as if it was not there.
pub(crate) fn with_data(style: StyleRefinement, name: &str, mark: Hsla) -> Option<StyleRefinement> {
    match data_type(name)? {
        DataType::Color => {
            let alone = with_color(StyleRefinement::default(), name, mark)?;
            let is_behind = alone.background.is_some();
            let mark = if is_behind { mark.opacity(0.3) } else { mark };
            with_color(style, name, mark)
        }
        _ => Some(style),
    }
}

/// The pixels in a rem, in a window that doesn't change it.
pub(crate) const REM: f32 = 16.;

/// Makes all of a style bigger or smaller. GPUI can't do it with what is already drawn.
pub(crate) fn scale(style: &mut StyleRefinement, zoom: f32) {
    let absolute = |length: AbsoluteLength| AbsoluteLength::from(length.to_pixels(px(REM)) * zoom);
    let definite = |length: DefiniteLength| match length {
        DefiniteLength::Absolute(length) => absolute(length).into(),
        fraction => fraction,
    };
    let any = |length: GpuiLength| match length {
        GpuiLength::Definite(length) => definite(length).into(),
        GpuiLength::Auto => length,
    };
    let sizes = [&mut style.size, &mut style.min_size, &mut style.max_size];
    let sizes = sizes
        .into_iter()
        .flat_map(|size| [&mut size.width, &mut size.height]);
    let edges = [&mut style.margin, &mut style.inset];
    let edges = edges.into_iter().flat_map(|edges| {
        [
            &mut edges.top,
            &mut edges.right,
            &mut edges.bottom,
            &mut edges.left,
        ]
    });
    for length in sizes.chain(edges).chain([&mut style.flex_basis]) {
        *length = length.map(any);
    }
    let (padding, gap, text) = (&mut style.padding, &mut style.gap, &mut style.text);
    for length in [
        &mut padding.top,
        &mut padding.right,
        &mut padding.bottom,
        &mut padding.left,
        &mut gap.width,
        &mut gap.height,
        &mut text.line_height,
    ] {
        *length = length.map(definite);
    }
    let (border, corners) = (&mut style.border_widths, &mut style.corner_radii);
    for length in [
        &mut border.top,
        &mut border.right,
        &mut border.bottom,
        &mut border.left,
        &mut corners.top_left,
        &mut corners.top_right,
        &mut corners.bottom_left,
        &mut corners.bottom_right,
        &mut text.font_size,
        &mut style.scrollbar_width,
    ] {
        *length = length.map(absolute);
    }
    for shadow in style.box_shadow.iter_mut().flatten() {
        shadow.offset *= zoom;
        shadow.blur_radius *= zoom;
        shadow.spread_radius *= zoom;
    }
}

/// A method with its value, if it takes one.
type Set<'a> = (&'a str, Option<StyleValue>);

/// The style of a node when no condition holds. What GPUI can't be told yet is left out.
pub(crate) fn resolve(node: &Node) -> StyleRefinement {
    let methods = always(node).flat_map(|rule| &node.style[rule].apply);
    call_all(StyleRefinement::default(), methods)
}

/// Whether something of it is seen without anything inside.
pub(crate) fn is_seen(style: &StyleRefinement) -> bool {
    let has_color = |color: Option<Hsla>| color.is_some_and(|color| !color.is_transparent());
    let border = &style.border_widths;
    let sides = [&border.top, &border.right, &border.bottom, &border.left];
    let has_border = sides
        .into_iter()
        .flatten()
        .any(|side| side.to_pixels(px(REM)) > px(0.));
    let background = style.background.as_ref().and_then(|fill| fill.color());
    background.is_some_and(|color| !color.is_transparent())
        || has_border && has_color(style.border_color)
}

/// Gives a node a style, in place of what it said before about the same.
pub(crate) fn set(node: &mut Node, (name, value): Set) {
    split(node);
    let useful = |node: &Node, rule: usize, index: usize| {
        let all = resolve(node);
        let mut without = node.clone();
        without.style[rule].apply.remove(index);
        resolve(&without) != all
    };
    let method = match value {
        Some(value) => Method::With([(name.to_owned(), value)].into()),
        None => Method::Plain(name.to_owned()),
    };
    let places: Vec<_> = always(node)
        .flat_map(|rule| (0..node.style[rule].apply.len()).map(move |index| (rule, index)))
        .collect();
    let was_useful: Vec<_> = places.iter().map(|at| useful(node, at.0, at.1)).collect();

    // Before the rules with conditions if there is no other, because the last one wins.
    if always(node).next().is_none() {
        let rule = StyleRule {
            conditions: Vec::new(),
            apply: Vec::new(),
        };
        node.style.insert(0, rule);
    }
    let last = always(node).last().expect("there is one");
    node.style[last].apply.push(method);

    // From the end, so the positions of the others don't change.
    for ((rule, index), was_useful) in places.into_iter().zip(was_useful).rev() {
        let is_same = node.style[rule].apply[index]
            .calls()
            .iter()
            .any(|call| call.0 == name);
        if is_same || was_useful && !useful(node, rule, index) {
            node.style[rule].apply.remove(index);
        }
    }
    node.style.retain(|rule| !rule.apply.is_empty());
}

/// Takes from a node all that only says the same as this method.
pub(crate) fn clear(node: &mut Node, like: Set) {
    split(node);
    let rules: Vec<_> = always(node).collect();
    for rule in rules {
        node.style[rule]
            .apply
            .retain(|method| !is_covered(method, std::slice::from_ref(&like)));
    }
    node.style.retain(|rule| !rule.apply.is_empty());
}

/// Whether nothing is left of a method after calling these.
pub(crate) fn is_covered(method: &Method, by: &[Set]) -> bool {
    if method
        .calls()
        .iter()
        .any(|(name, _)| by.iter().any(|by| by.0 == *name))
    {
        return true;
    }
    let after = |style| {
        by.iter()
            .fold(style, |style: StyleRefinement, (name, value)| {
                apply(style.clone(), name, value.as_ref()).unwrap_or(style)
            })
    };
    let nothing = StyleRefinement::default();
    let called = call_all(nothing.clone(), [method]);
    called != nothing && after(called) == after(nothing)
}

fn call_all<'a>(
    style: StyleRefinement,
    methods: impl IntoIterator<Item = &'a Method>,
) -> StyleRefinement {
    let calls = methods.into_iter().flat_map(Method::calls);
    calls.fold(style, |style, (name, value)| {
        apply(style.clone(), name, value).unwrap_or(style)
    })
}

/// The rules without conditions.
fn always(node: &Node) -> impl Iterator<Item = usize> {
    let rules = node.style.iter().enumerate();
    rules
        .filter(|(_, rule)| rule.conditions.is_empty())
        .map(|(index, _)| index)
}

/// Leaves one method in each step of the rules without conditions.
fn split(node: &mut Node) {
    for rule in node
        .style
        .iter_mut()
        .filter(|rule| rule.conditions.is_empty())
    {
        let methods = std::mem::take(&mut rule.apply);
        rule.apply = methods
            .into_iter()
            .flat_map(|method| match method {
                Method::Plain(_) => vec![method],
                Method::With(values) => {
                    let one = |value| Method::With([value].into());
                    values.into_iter().map(one).collect()
                }
            })
            .collect();
    }
}

/// Calls the method whose name is in `$name`, if it is one of these.
macro_rules! call {
    ($style:ident, $name:ident, $value:expr, [$($method:ident)*]) => {
        match $name {
            $(stringify!($method) => Some($style.$method($value)),)*
            _ => None,
        }
    };
}

fn with_color(style: StyleRefinement, name: &str, color: Hsla) -> Option<StyleRefinement> {
    call!(style, name, color, [bg text_color text_bg text_decoration_color border_color])
}

fn with_number(style: StyleRefinement, name: &str, value: f64) -> Option<StyleRefinement> {
    match name {
        "font_weight" => Some(style.font_weight(FontWeight(value as f32))),
        "line_clamp" => Some(style.line_clamp(value as usize)),
        "col_start" | "col_end" | "row_start" | "row_end" => {
            call!(style, name, value as i16, [col_start col_end row_start row_end])
        }
        "grid_cols"
        | "grid_cols_min_content"
        | "grid_cols_max_content"
        | "grid_rows"
        | "grid_rows_min_content"
        | "grid_rows_max_content"
        | "col_span"
        | "row_span" => {
            call!(style, name, value as u16, [
                grid_cols grid_cols_min_content grid_cols_max_content
                grid_rows grid_rows_min_content grid_rows_max_content
                col_span row_span
            ])
        }
        _ => with_float(style, name, value as f32),
    }
}

fn with_float(style: StyleRefinement, name: &str, value: f32) -> Option<StyleRefinement> {
    call!(style, name, value, [opacity flex_grow flex_shrink aspect_ratio])
}

fn with_length(style: StyleRefinement, name: &str, length: Length) -> Option<StyleRefinement> {
    // GPUI has a type for each set of units, and each one is part of the next.
    let absolute: Option<AbsoluteLength> = match length {
        Length::Px(value) => Some(px(value as f32).into()),
        Length::Rem(value) => Some(rems(value as f32).into()),
        Length::Relative(_) | Length::Auto => None,
    };
    let definite: Option<DefiniteLength> = match length {
        Length::Relative(value) => Some(relative(value as f32)),
        _ => absolute.map(Into::into),
    };
    let any: GpuiLength = definite.map_or_else(auto, Into::into);

    if gpui_ve::units_of(name)? == gpui_ve::Unit::ALL {
        return call!(style, name, any, [
            w h size min_w min_h min_size max_w max_h max_size
            m mt mr mb ml mx my top right bottom left inset flex_basis
        ]);
    }
    if gpui_ve::units_of(name)? == gpui_ve::Unit::DEFINITE {
        return call!(style, name, definite?, [
            p pt pr pb pl px py gap gap_x gap_y line_height
        ]);
    }
    call!(style, name, absolute?, [
        text_size border border_t border_r border_b border_l border_x border_y
        rounded rounded_t rounded_r rounded_b rounded_l
        rounded_tl rounded_tr rounded_bl rounded_br
    ])
}

#[cfg(test)]
mod tests {
    use gpui_ve::{LENGTH_METHODS, Unit};

    use super::*;

    /// The schema says which methods take a length, and here they are called.
    #[test]
    fn every_length_of_the_schema_can_be_drawn() {
        for (units, methods) in LENGTH_METHODS {
            for method in *methods {
                for unit in *units {
                    let length = match unit {
                        Unit::Px => Length::Px(4.),
                        Unit::Rem => Length::Rem(1.),
                        Unit::Relative => Length::Relative(0.5),
                        Unit::Auto => Length::Auto,
                    };
                    let value = StyleValue::Length(length);
                    let styled = apply(StyleRefinement::default(), method, Some(&value));
                    assert!(styled.is_ok(), "{method} {length:?}");
                }
            }
        }
    }

    #[test]
    fn a_method_is_called_by_its_name() {
        let style = apply(StyleRefinement::default(), "italic", None).unwrap();
        assert_eq!(style, StyleRefinement::default().italic());
        let error = apply(StyleRefinement::default(), "italics", None).unwrap_err();
        assert_eq!(
            error,
            "GPUI has no style method `italics` that takes nothing"
        );
    }

    fn node(style: serde_json::Value) -> Node {
        let node = serde_json::json!({ "element": "div", "style": style });
        serde_json::from_value(node).unwrap()
    }

    fn written(node: &Node) -> serde_json::Value {
        serde_json::to_value(&node.style).unwrap()
    }

    fn px(value: f64) -> Option<StyleValue> {
        Some(StyleValue::Length(Length::Px(value)))
    }

    #[test]
    fn a_new_value_takes_the_place_of_what_said_the_same() {
        use serde_json::json;
        // By another name.
        let mut text = node(json!([{ "apply": ["text_sm", "italic"] }]));
        set(&mut text, ("text_size", px(20.)));
        assert_eq!(
            written(&text),
            json!([{ "apply": ["italic", { "text_size": { "px": 20 } }] }])
        );
        // It still says the height, so it stays.
        let mut half = node(json!([{ "apply": [{ "size": { "px": 40 } }] }]));
        set(&mut half, ("w", px(10.)));
        let size = json!([{ "apply": [{ "size": { "px": 40 } }, { "w": { "px": 10 } }] }]);
        assert_eq!(written(&half), size);
        // And now there is nothing left of it.
        set(&mut half, ("h", px(20.)));
        let both = json!([{ "apply": [{ "w": { "px": 10 } }, { "h": { "px": 20 } }] }]);
        assert_eq!(written(&half), both);
    }

    #[test]
    fn what_has_a_condition_is_not_touched() {
        use serde_json::json;
        let hover = json!({ "if": ["hover"], "apply": [{ "bg": "#ff0000" }] });
        let mut node = node(json!([hover]));
        let blue = Some(StyleValue::Color("#0000ff".into()));
        set(&mut node, ("bg", blue.clone()));
        assert_eq!(
            written(&node),
            json!([{ "apply": [{ "bg": "#0000ff" }] }, hover])
        );
        clear(&mut node, ("bg", blue));
        assert_eq!(written(&node), json!([hover]));
    }

    #[test]
    fn what_can_not_be_called_stays_until_it_is_replaced() {
        use serde_json::json;
        let theme = json!({ "bg": { "theme": "color.primary" } });
        let mut node = node(json!([{ "apply": [theme, "italics"] }]));
        set(&mut node, ("w", px(10.)));
        let expected = json!([{ "apply": [theme, "italics", { "w": { "px": 10 } }] }]);
        assert_eq!(written(&node), expected);
        set(&mut node, ("bg", Some(StyleValue::Color("#ffffff".into()))));
        assert!(!written(&node).to_string().contains("theme"));
    }
}
