//! Where the node goes in its container, and how big it is.

use gpui::{Context, Div, ParentElement};
use gpui_ve::{Component, Layout, Node, Place};

use crate::editor::Editor;
use crate::panels::controls::{Choice, field, list, options};
use crate::property::Property;
use crate::screen::{self, TEMPLATES};
use crate::ui::{row, section};

pub(super) fn position(
    node: &Node,
    container: &Node,
    editor: &Editor,
    cx: &Context<Editor>,
) -> Div {
    let is_absolute = matches!(node.place, Some(Place::Absolute(_)));
    let field = |property, hint| field(property, hint, editor, cx);
    let in_order = Choice::new("In order", !is_absolute, move |component, path| {
        if is_absolute {
            component.node_mut(path)?.place = None;
        }
        Some(())
    });
    // It stays where it is now.
    let place = editor.absolute(cx);
    let absolute = Choice::new("Absolute", is_absolute, move |component, path| {
        if !is_absolute {
            component.node_mut(path)?.place = Some(place.clone()?);
        }
        Some(())
    });
    let section = section("Position").child(row("Type").child(options([in_order, absolute], cx)));
    if is_absolute {
        section
            .child(
                row("Sides")
                    .child(field(Property::Left, "L"))
                    .child(field(Property::Right, "R")),
            )
            .child(
                row("")
                    .child(field(Property::Top, "T"))
                    .child(field(Property::Bottom, "B")),
            )
    } else if matches!(container.layout, Some(Layout::Grid(_))) {
        section
            .child(
                row("Cell")
                    .child(field(Property::Column, "COL"))
                    .child(field(Property::Row, "ROW")),
            )
            .child(
                row("Takes")
                    .child(field(Property::ColumnSpan, "COLS"))
                    .child(field(Property::RowSpan, "ROWS")),
            )
    } else {
        section
    }
}

/// What a component that is around the view has, and nothing in a view does.
pub(super) fn component(editor: &Editor, cx: &Context<Editor>) -> Div {
    let field = |property, hint| field(property, hint, editor, cx);
    section("Component")
        .child(row("Name").child(field(Property::Name, "")))
        .child(
            row("Canvas")
                .child(field(Property::X, "X"))
                .child(field(Property::Y, "Y")),
        )
}

/// The width and the height, each one in its row.
pub(super) fn size(node: &Node, editor: &Editor, cx: &Context<Editor>) -> [Div; 2] {
    let [width, height] = editor.size(cx).unwrap_or([0.; 2]);
    let side = |name, id, property: Property, now: f32| {
        let value = property.read_node(node);
        let value = value.as_deref();
        let is_auto = matches!(value, None | Some("auto"));
        let is_full = value == Some("100%");
        let choice = |name, is_on, text: String| {
            Choice::new(name, is_on, move |component, path| {
                property.write(component, path, &text)
            })
        };
        let choices = vec![
            choice("Fixed", !is_auto && !is_full, now.round().to_string()),
            choice("Fill", is_full, "100%".into()),
            choice("Auto", is_auto, "auto".into()),
        ];
        row(name)
            .child(field(property, "", editor, cx))
            .child(list(id, choices, editor, cx))
    };
    [
        side("Width", "width", Property::Width, width),
        side("Height", "height", Property::Height, height),
    ]
}

/// The window the view is made for.
pub(super) fn screen(component: &Component, editor: &Editor, cx: &Context<Editor>) -> Div {
    let current = screen::of(component);
    let mut choices: Vec<_> = TEMPLATES
        .map(|(name, screen)| {
            Choice::new(name, screen == current, move |component, _| {
                component.screen = Some(screen);
                Some(())
            })
        })
        .into();
    if screen::name(current) == "Custom" {
        choices.push(Choice::new("Custom", true, |_, _| Some(())));
    }
    section("Screen")
        .child(row("Template").child(list("template", choices, editor, cx)))
        .child(
            row("Size")
                .child(field(Property::ScreenWidth, "W", editor, cx))
                .child(field(Property::ScreenHeight, "H", editor, cx)),
        )
}
