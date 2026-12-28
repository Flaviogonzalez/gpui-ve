//! What the panels are built with. It knows nothing about the document.

use gpui::{Div, FontWeight, ParentElement, SharedString, Styled, div, px};

use crate::theme;

/// The name of a panel, in its first row.
pub(crate) fn panel_title(title: impl Into<SharedString>) -> Div {
    div()
        .h(px(48.))
        .flex_none()
        .px_3()
        .flex()
        .items_center()
        .border_b_1()
        .border_color(theme::border())
        .font_weight(FontWeight::SEMIBOLD)
        .child(
            div()
                .px_3()
                .py_1()
                .rounded_md()
                .bg(theme::control())
                .child(title.into()),
        )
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
