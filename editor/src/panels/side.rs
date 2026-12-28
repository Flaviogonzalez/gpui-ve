//! The panel of the left, which shows one of its tabs.

use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div,
};

use super::{catalogs::catalogs, tree::tree};
use crate::editor::{Editor, Tab};
use crate::theme;
use crate::ui::{panel_header, tab};

pub(crate) fn side(editor: &Editor, cx: &Context<Editor>) -> impl IntoElement + use<> {
    let tabs = [("Layers", Tab::Layers), ("Catalogs", Tab::Catalogs)];
    let tabs = tabs.map(|(name, value)| {
        let tab = tab(name)
            .debug_selector(move || format!("{name} tab"))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |editor, _, _, cx| editor.show_tab(value, cx)),
            );
        if value == editor.tab() {
            tab.bg(theme::control())
        } else {
            tab.text_color(theme::dim())
        }
    });
    let document = editor.document();
    let content = match editor.tab() {
        Tab::Layers => tree(document.read(cx), document).into_any_element(),
        Tab::Catalogs => div()
            .id("catalogs")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_4()
            .children(catalogs(editor, cx))
            .into_any_element(),
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(panel_header().gap_1().children(tabs))
        .child(content)
}
