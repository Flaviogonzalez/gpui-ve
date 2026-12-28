//! A property that can take data of the state: the button that connects it, and what it is
//! connected to.

use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, Styled, div, px,
};

use crate::data::Target;
use crate::document::Document;
use crate::editor::Editor;
use crate::panels::controls::{Choice, control, field, menu, popover};
use crate::property::Property;
use crate::theme;
use crate::ui::row;

/// A row to write a property in, which can also take data when there is a type for it.
pub(super) fn property(
    name: &'static str,
    property: Property,
    hint: &'static str,
    editor: &Editor,
    cx: &Context<Editor>,
) -> Div {
    let field = field(property, hint, editor, cx);
    match Target::of(property) {
        Some(target) => with_data(name, target, field, editor, cx),
        None => row(name).child(field),
    }
}

/// A row with this control, or with the data that takes its place.
pub(super) fn with_data(
    name: &'static str,
    target: Target,
    control: impl IntoElement,
    editor: &Editor,
    cx: &Context<Editor>,
) -> Div {
    let document = editor.document().read(cx);
    let path = document.selected().unwrap_or_default();
    let selected = document.selected_in();
    let data = selected.and_then(|(component, path)| target.read(component, path));
    // Without states there is no data anywhere.
    if document.states().is_empty() && data.is_none() {
        return row(name).child(control);
    }

    let id = SharedString::from(format!("{name} data"));
    let is_open = editor.is_open(&id);
    let menu = is_open.then(|| choices(target, data.as_deref(), document, path, cx));
    let error = data
        .as_ref()
        .and_then(|data| document.why_lost(path, data, target.ty()));
    let button = button(id, is_open || data.is_some(), cx);
    let control = match data {
        Some(data) => connected(name, target, data, error.is_some(), cx).into_any_element(),
        None => control.into_any_element(),
    };
    let label = div()
        .w(px(76.))
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .text_color(theme::dim())
        .child(name)
        .child(button);
    let row = div().flex().items_center().gap_2().child(label).child(
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .flex()
            .child(control)
            .children(menu),
    );
    let error = error.map(|error| {
        let error = SharedString::from(error);
        div().text_color(theme::error()).child(error)
    });
    div().flex().flex_col().gap_2().child(row).children(error)
}

/// The data there is for it, by its path. When there is none, why.
fn choices(
    target: Target,
    data: Option<&str>,
    document: &Document,
    path: &[usize],
    cx: &Context<Editor>,
) -> AnyElement {
    let found = document.data(path, target.ty());
    if found.is_empty() {
        let ty = target.ty().name();
        let why = match document.state_of(path) {
            Some(state) => format!("{state} has no {ty}"),
            None => "Only what is in a state has data".into(),
        };
        let row = div().px_2().py_1().whitespace_normal();
        let row = row.text_color(theme::dim()).child(SharedString::from(why));
        return popover(vec![row]).into_any_element();
    }
    let choices = found.into_iter().map(|found| {
        let is_on = data == Some(&found);
        Choice::new(found.clone(), is_on, move |component, path| {
            target.write(component, path, Some(&found))
        })
    });
    menu(choices.collect(), cx).into_any_element()
}

/// A plus in a circle, at the side of the name.
fn button(id: SharedString, is_on: bool, cx: &Context<Editor>) -> Div {
    let selector = id.to_string();
    let button = div()
        .debug_selector(move || selector)
        .size(px(14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .text_size(px(11.))
        .text_color(theme::panel())
        .cursor_pointer()
        .child("+");
    let button = if is_on {
        button.bg(theme::by_state()).text_color(theme::text())
    } else {
        button
            .bg(theme::dim())
            .hover(|style| style.bg(theme::text()))
    };
    button.on_mouse_down(
        MouseButton::Left,
        cx.listener(move |editor, _, _, cx| editor.toggle(id.clone(), cx)),
    )
}

/// What the property is connected to. A click changes it, and the cross takes it out.
fn connected(
    name: &'static str,
    target: Target,
    data: String,
    is_lost: bool,
    cx: &Context<Editor>,
) -> Div {
    let color = if is_lost {
        theme::error()
    } else {
        theme::by_state()
    };
    let cross = div()
        .debug_selector(move || format!("{name} disconnect"))
        .flex_none()
        .text_color(theme::dim())
        .hover(|style| style.text_color(theme::text()))
        .child("×")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |editor, _, _, cx| {
                cx.stop_propagation();
                editor.edit(cx, |component, path| target.write(component, path, None));
            }),
        );
    control()
        .px_2()
        .gap_2()
        .items_center()
        .border_1()
        .border_color(color)
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |editor, _, _, cx| {
                editor.toggle(format!("{name} data").into(), cx);
            }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::from(data)),
        )
        .child(cross)
}
