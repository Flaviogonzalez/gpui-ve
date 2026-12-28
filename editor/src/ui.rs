//! What the panels are built with. It knows nothing about the document.

use gpui::{Div, FontWeight, ParentElement, Rgba, SharedString, Styled, div, px};

use crate::theme;

/// The name of a panel, in its first row.
pub(crate) fn panel_title(title: impl Into<SharedString>) -> Div {
    panel_header().child(tab(title).bg(theme::control()))
}

/// The first row of a panel, with its name or its tabs.
pub(crate) fn panel_header() -> Div {
    div()
        .h(px(48.))
        .flex_none()
        .px_3()
        .flex()
        .items_center()
        .border_b_1()
        .border_color(theme::border())
        .font_weight(FontWeight::SEMIBOLD)
}

pub(crate) fn tab(title: impl Into<SharedString>) -> Div {
    div().px_3().py_1().rounded_md().child(title.into())
}

/// A padlock, which is open or closed.
pub(crate) fn padlock(is_closed: bool, color: Rgba) -> Div {
    let shackle = div()
        .absolute()
        .top_0()
        .left(px(if is_closed { 2. } else { 5. }))
        .w(px(6.))
        .h(px(7.))
        .rounded_t(px(3.))
        .border_1()
        .border_color(color);
    let body = div().absolute().bottom_0().left_0().w(px(10.)).h(px(7.));
    div()
        .relative()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(shackle)
        .child(body.rounded(px(1.5)).bg(color))
}

/// Rows with a title over them.
pub(crate) fn section(title: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px_3()
        .py_3()
        .flex()
        .flex_col()
        .gap_2()
        .border_b_1()
        .border_color(theme::border())
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.into()))
}

/// A name and, at its side, what it is. They share the space.
pub(crate) fn row(name: impl Into<SharedString>) -> Div {
    div().flex().items_center().gap_2().child(
        div()
            .w(px(76.))
            .flex_none()
            .text_color(theme::dim())
            .child(name.into()),
    )
}
