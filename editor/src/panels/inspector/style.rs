//! How the node and the texts in it look.

use gpui::Overflow;
use gpui::{Context, Div, FontWeight, ParentElement, StyleRefinement, TextAlign, Visibility};
use gpui_ve::{Length, Node, StyleValue};

use crate::editor::Editor;
use crate::panels::controls::{Choice, field, list, options};
use crate::property::Property;
use crate::style::{clear, resolve, set};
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

/// Every method that has a control, with any value. What they don't cover is shown apart.
pub(super) fn shown() -> Vec<(&'static str, Option<StyleValue>)> {
    use Property::*;
    let color = || StyleValue::Color("#000000".into());
    let lengths = [Width, Height, PaddingX, PaddingY, FontSize, Radius, Border];
    let lengths = lengths.map(|property| (property, StyleValue::Length(Length::Px(0.))));
    let colors = [TextColor, Fill, BorderColor].map(|property| (property, color()));
    let opacity = [(Opacity, StyleValue::Number(1.))];
    let fields = lengths.into_iter().chain(colors).chain(opacity);
    let fields = fields.filter_map(|(property, value)| Some((property.method()?, Some(value))));
    let weight = ("font_weight", Some(StyleValue::Number(400.)));
    let plain = [
        weight,
        (ALIGN[0].1, None),
        (HIDDEN, None),
        (INVISIBLE, None),
    ];
    fields.chain(plain).collect()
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
    section("Typography")
        .child(row("Size").child(field(Property::FontSize, "")))
        .child(row("Weight").child(list("weight", weights, editor, cx)))
        .child(row("Color").child(field(Property::TextColor, "")))
        .child(row("Align").child(options(align, cx)))
}

pub(super) fn styles(node: &Node, editor: &Editor, cx: &Context<Editor>) -> Div {
    let field = |property, hint| field(property, hint, editor, cx);
    let style = resolve(node);
    let overflow = style.overflow;
    let is_hidden = overflow.x == Some(Overflow::Hidden) && overflow.y == Some(Overflow::Hidden);
    let is_invisible = style.visibility == Some(Visibility::Hidden);
    let visible = switch(INVISIBLE, is_invisible, ["Yes", "No"]);
    let overflow = switch(HIDDEN, is_hidden, ["Visible", "Hidden"]);
    section("Styles")
        .child(row("Opacity").child(field(Property::Opacity, "%")))
        .child(row("Visible").child(options(visible, cx)))
        .child(row("Fill").child(field(Property::Fill, "")))
        .child(row("Overflow").child(options(overflow, cx)))
        .child(row("Radius").child(field(Property::Radius, "")))
        .child(
            row("Border")
                .child(field(Property::Border, ""))
                .child(field(Property::BorderColor, "")),
        )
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
