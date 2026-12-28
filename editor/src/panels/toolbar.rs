//! The name of the view, its file, and what can be done with all of it.

use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, div, px,
};

use super::controls::popover;
use crate::canvas::Tool;
use crate::editor::Editor;
use crate::project::Project;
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
    let menu = project_menu(editor, cx);
    div()
        .h(px(44.))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .child(menu)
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

/// The project, and the list of its views.
fn project_menu(editor: &Editor, cx: &Context<Editor>) -> impl IntoElement + use<> {
    const LIST: &str = "project";
    let row = |name: String| {
        div()
            .debug_selector({
                let name = name.clone();
                move || name
            })
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .hover(|style| style.bg(theme::control_on()))
            .child(SharedString::from(name))
    };
    let name = editor.project().map_or("No project", Project::name);
    let menu = editor.is_open(LIST).then(|| {
        let mut rows = Vec::new();
        if let Some(project) = editor.project() {
            let open = editor.document().read(cx).file();
            let open = open.and_then(|file| std::path::absolute(file).ok());
            for view in project.views() {
                let name = view.file_stem().unwrap_or_default().to_string_lossy();
                let row = row(name.into_owned());
                rows.push(if open.as_ref() == Some(&view) {
                    row.text_color(theme::selected())
                } else {
                    row.on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |editor, _, window, cx| {
                            editor.close_list();
                            editor.open(view.clone(), window, cx);
                        }),
                    )
                });
            }
            rows.push(row("New view".into()).on_mouse_down(
                MouseButton::Left,
                cx.listener(|editor, _, window, cx| {
                    editor.close_list();
                    editor.new_view(window, cx);
                }),
            ));
        }
        rows.push(row("Open project…".into()).on_mouse_down(
            MouseButton::Left,
            cx.listener(|editor, _, window, cx| {
                editor.close_list();
                editor.choose_project(window, cx);
            }),
        ));
        popover(rows)
    });
    div()
        .debug_selector(|| LIST.into())
        .relative()
        .w(px(200.))
        .h(px(30.))
        .px_2()
        .flex()
        .items_center()
        .justify_between()
        .rounded_md()
        .bg(theme::control())
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|editor, _, _, cx| editor.toggle(LIST.into(), cx)),
        )
        .child(div().truncate().child(SharedString::from(name.to_owned())))
        .child(div().text_color(theme::dim()).child("⌄"))
        .children(menu)
}
