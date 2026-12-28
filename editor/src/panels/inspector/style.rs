//! How the node and the texts in it look.

use gpui::{
    BorderStyle, Context, Div, FontStyle, FontWeight, Overflow, ParentElement, StyleRefinement,
    TextAlign, Visibility,
};
use gpui_ve::{Node, StyleValue};

use super::data;
use super::layout::{MARGIN, PADDING};
use crate::data::Target;
use crate::editor::Editor;
use crate::panels::controls::{Choice, field, list, options};
use crate::property::Property;
use crate::style::{apply, clear, resolve, set};
use crate::ui::{row, section};

const WEIGHTS: [(&str, f64); 6] = [
    ("Light", 300.),
    ("Regular", 400.),
    ("Medium", 500.),
    ("Semibold", 600.),
    ("Bold", 700.),
    ("Black", 900.),
];

const ALIGN: [(&str, &str, TextAlign); 3] = [
    ("Left", "text_left", TextAlign::Left),
    ("Center", "text_center", TextAlign::Center),
    ("Right", "text_right", TextAlign::Right),
];

const HIDDEN: &str = "overflow_hidden";
const INVISIBLE: &str = "invisible";

const ITALIC: &str = "italic";
const DASHED: &str = "border_dashed";
const UNDERLINE: &str = "underline";
const STRIKE: &str = "line_through";

/// The ones of GPUI. Any of them says all of the shadow.
const SHADOWS: [(&str, &str); 7] = [
    ("2XS", "shadow_2xs"),
    ("XS", "shadow_xs"),
    ("Small", "shadow_sm"),
    ("Medium", "shadow_md"),
    ("Large", "shadow_lg"),
    ("XL", "shadow_xl"),
    ("2XL", "shadow_2xl"),
];

/// Every method that has a control, with any value. What they don't cover is shown apart.
pub(super) fn shown() -> Vec<(&'static str, Option<StyleValue>)> {
    use Property::*;
    let fields = [
        Width,
        Height,
        FontFamily,
        FontSize,
        LineHeight,
        TextColor,
        Fill,
        Radius,
        Border,
        BorderColor,
        Opacity,
    ];
    let fields = fields.into_iter().chain(MARGIN).chain(PADDING);
    let fields = fields.filter_map(|property| Some((property.method()?, Some(property.like()))));
    let weight = ("font_weight", Some(StyleValue::Number(400.)));
    let plain = [
        ALIGN[0].1,
        HIDDEN,
        INVISIBLE,
        ITALIC,
        DASHED,
        UNDERLINE,
        STRIKE,
        SHADOWS[0].1,
    ];
    let plain = plain.map(|method| (method, None));
    fields.chain([weight]).chain(plain).collect()
}

pub(super) fn typography(node: &Node, editor: &Editor, cx: &Context<Editor>) -> Div {
    let field = |property, hint| field(property, hint, editor, cx);
    let StyleRefinement { text, .. } = resolve(node);
    let inherit = Choice::new("Inherit", text.font_weight.is_none(), |component, path| {
        let any = Some(StyleValue::Number(400.));
        clear(component.node_mut(path)?, ("font_weight", any));
        Some(())
    });
    let weights = WEIGHTS.map(|(name, weight)| {
        let is_on = text.font_weight == Some(FontWeight(weight as f32));
        Choice::new(name, is_on, move |component, path| {
            let value = Some(StyleValue::Number(weight));
            set(component.node_mut(path)?, ("font_weight", value));
            Some(())
        })
    });
    let weights = std::iter::once(inherit).chain(weights).collect();
    let align = ALIGN.map(|(name, method, align)| {
        let is_on = text.text_align == Some(align);
        Choice::new(name, is_on, move |component, path| {
            let node = component.node_mut(path)?;
            // Choosing it again leaves what comes from its container.
            if is_on {
                clear(node, (method, None));
            } else {
                set(node, (method, None));
            }
            Some(())
        })
    });
    let is_italic = text.font_style == Some(FontStyle::Italic);
    let is_underlined = text.underline.is_some();
    let is_struck = text.strikethrough.is_some();
    let none = Choice::new("None", !is_underlined && !is_struck, |component, path| {
        let node = component.node_mut(path)?;
        clear(node, (UNDERLINE, None));
        clear(node, (STRIKE, None));
        Some(())
    });
    // A text can have both.
    let lines = [
        none,
        toggle("Under", UNDERLINE, is_underlined),
        toggle("Strike", STRIKE, is_struck),
    ];
    section("Typography")
        .child(row("Font").child(field(Property::FontFamily, "")))
        .child(row("Size").child(field(Property::FontSize, "")))
        .child(row("Weight").child(list("weight", weights, editor, cx)))
        .child(row("Style").child(options(switch(ITALIC, is_italic, ["Normal", "Italic"]), cx)))
        .child(row("Line height").child(field(Property::LineHeight, "")))
        .child(row("Align").child(options(align, cx)))
        .child(row("Decoration").child(options(lines, cx)))
}

/// The color of the text, and what is behind it.
pub(super) fn colors(editor: &Editor, cx: &Context<Editor>) -> [Div; 2] {
    let property = |name, property| data::property(name, property, "", editor, cx);
    [
        section("Color").child(property("Text", Property::TextColor)),
        section("Background").child(property("Fill", Property::Fill)),
    ]
}

pub(super) fn border(node: &Node, editor: &Editor, cx: &Context<Editor>) -> Div {
    let field = |property| field(property, "", editor, cx);
    let is_dashed = resolve(node).border_style == Some(BorderStyle::Dashed);
    section("Border")
        .child(data::property(
            "Color",
            Property::BorderColor,
            "",
            editor,
            cx,
        ))
        .child(row("Style").child(options(switch(DASHED, is_dashed, ["Solid", "Dashed"]), cx)))
        .child(row("Width").child(field(Property::Border)))
}

pub(super) fn appearance(node: &Node, editor: &Editor, cx: &Context<Editor>) -> Div {
    let field = |property, hint| field(property, hint, editor, cx);
    let style = resolve(node);
    let overflow = style.overflow;
    let is_hidden = overflow.x == Some(Overflow::Hidden) && overflow.y == Some(Overflow::Hidden);
    let is_invisible = style.visibility == Some(Visibility::Hidden);
    let visible = switch(INVISIBLE, is_invisible, ["Yes", "No"]);
    let overflow = switch(HIDDEN, is_hidden, ["Visible", "Hidden"]);
    section("Appearance")
        .child(data::property(
            "Opacity",
            Property::Opacity,
            "%",
            editor,
            cx,
        ))
        .child(data::with_data(
            "Visible",
            Target::Visible,
            options(visible, cx),
            editor,
            cx,
        ))
        .child(row("Overflow").child(options(overflow, cx)))
        .child(row("Corners").child(field(Property::Radius, "")))
}

pub(super) fn shadow(node: &Node, editor: &Editor, cx: &Context<Editor>) -> Div {
    let now = resolve(node).box_shadow;
    let none = Choice::new("None", now.is_none(), |component, path| {
        clear(component.node_mut(path)?, (SHADOWS[0].1, None));
        Some(())
    });
    let shadows = SHADOWS.map(|(name, method)| {
        let style = apply(StyleRefinement::default(), method, None);
        let is_on = now.is_some() && style.is_ok_and(|style| style.box_shadow == now);
        Choice::new(name, is_on, move |component, path| {
            set(component.node_mut(path)?, (method, None));
            Some(())
        })
    });
    let shadows = std::iter::once(none).chain(shadows).collect();
    section("Shadow").child(row("Shadow").child(list("shadow", shadows, editor, cx)))
}

/// Puts a method or takes it out.
fn toggle(name: &'static str, method: &'static str, is_on: bool) -> Choice {
    Choice::new(name, is_on, move |component, path| {
        let node = component.node_mut(path)?;
        if is_on {
            clear(node, (method, None));
        } else {
            set(node, (method, None));
        }
        Some(())
    })
}

/// Without a method and with it.
fn switch(method: &'static str, is_set: bool, names: [&'static str; 2]) -> [Choice; 2] {
    [(names[0], false), (names[1], true)].map(|(name, sets)| {
        Choice::new(name, is_set == sets, move |component, path| {
            let node = component.node_mut(path)?;
            if sets {
                set(node, (method, None));
            } else {
                clear(node, (method, None));
            }
            Some(())
        })
    })
}
