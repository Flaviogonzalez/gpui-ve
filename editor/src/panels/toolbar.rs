//! The name of the view, its file, and what can be done with all of it.

use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, div, px,
};

use crate::canvas::Tool;
use crate::editor::Editor;
use crate::theme;

pub(crate) fn toolbar(editor: &Editor, cx: &Context<Editor>) -> impl IntoElement + use<> {
    let document = editor.document().read(cx);
    let file = document.file().and_then(|file| file.file_name());
    let file = file.map(|name| SharedString::from(name.to_string_lossy().into_owned()));
    let button = |name, is_on: bool, act: fn(&mut Editor, &mut Context<Editor>)| {
        let button = div().px_3().py_1().rounded_md().child(name);
        if is_on {
            button.cursor_pointer().on_mouse_down(
                MouseButton::Left,
                cx.listener(move |editor, _, _, cx| act(editor, cx)),
            )
        } else {
            button.text_color(theme::dim()).opacity(0.5)
        }
    };
    let save = button("Save", document.is_changed(), |editor, cx| {
        editor.save(cx);
    });
    let current = editor.canvas().read(cx).tool();
    let tools = [
        ("Select", "V", None),
        ("Frame", "F", Some(Tool::Frame)),
        ("Text", "T", Some(Tool::Text)),
    ];
    let tools = tools.map(|(name, key, tool)| {
        let button = div()
            .debug_selector(move || format!("{name} tool"))
            .flex()
            .gap_2()
            .px_3()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .child(name)
            .child(div().text_color(theme::dim()).child(key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |editor, _, _, cx| editor.use_tool(tool, cx)),
            );
        if tool == current {
            button.bg(theme::control_on())
        } else {
            button.hover(|style| style.bg(theme::control()))
        }
    });
    let error = editor.error();
    div()
        .h(px(44.))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(document.component().name.clone())),
        )
        .children(file.map(|file| div().text_color(theme::dim()).child(file)))
        .child(div().flex_1())
        .children(tools)
        .child(div().flex_1())
        .children(error.map(|error| div().text_color(theme::error()).child(error)))
        .child(button("Undo", document.can_undo(), Editor::undo).bg(theme::control()))
        .child(button("Redo", document.can_redo(), Editor::redo).bg(theme::control()))
        .child(save.bg(if document.is_changed() {
            theme::selected()
        } else {
            theme::control()
        }))
}
