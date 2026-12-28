//! What changes the selected node: a field to write in, options, and a list of them.

use std::rc::Rc;

use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, Styled, Window, deferred, div, px, rgba,
};
use gpui_ve::{Color, Component};

use crate::editor::Editor;
use crate::property::{Property, parse_color};
use crate::theme;

type Change = Rc<dyn Fn(&mut Component, &[usize]) -> Option<()>>;

/// Something that can be chosen for the selected node.
pub(super) struct Choice {
    name: SharedString,
    is_on: bool,
    change: Change,
}

impl Choice {
    pub fn new(
        name: impl Into<SharedString>,
        is_on: bool,
        change: impl Fn(&mut Component, &[usize]) -> Option<()> + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            is_on,
            change: Rc::new(change),
        }
    }

    pub fn is_on(&self) -> bool {
        self.is_on
    }

    fn listen(self, element: Div, cx: &Context<Editor>) -> Div {
        let change = self.change;
        let name = self.name.to_string();
        element
            .debug_selector(move || name)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |editor, _, _, cx| {
                    editor.close_list();
                    editor.edit(cx, |component, path| change(component, path));
                }),
            )
    }
}

/// What does something at once, which is not only a change to the selected node.
pub(super) fn button(
    name: &'static str,
    act: fn(&mut Editor, &mut Context<Editor>),
    cx: &Context<Editor>,
) -> Div {
    action(name, cx, move |editor, _, cx| act(editor, cx))
}

/// The same for what has to know something else to be done.
pub(super) fn action(
    name: impl Into<SharedString>,
    cx: &Context<Editor>,
    act: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Div {
    let name = name.into();
    let selector = name.to_string();
    control()
        .debug_selector(move || selector)
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|style| style.bg(theme::control_on()))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |editor, _, window, cx| act(editor, window, cx)),
        )
        .child(name)
}

/// Two options that are not only a change to the selected node: whether it is so or not.
pub(super) fn switch(
    names: [&'static str; 2],
    is_on: bool,
    act: fn(&mut Editor, bool, &mut Context<Editor>),
    cx: &Context<Editor>,
) -> impl IntoElement + use<> {
    let options = names.into_iter().zip([false, true]).map(|(name, value)| {
        let option = div()
            .debug_selector(move || name.to_owned())
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |editor, _, _, cx| act(editor, value, cx)),
            )
            .child(name);
        if value == is_on {
            option.bg(theme::control_on())
        } else {
            option.text_color(theme::dim())
        }
    });
    control().p(px(2.)).children(options.collect::<Vec<_>>())
}

/// A few options, all in sight.
pub(super) fn options<const N: usize>(
    choices: [Choice; N],
    cx: &Context<Editor>,
) -> impl IntoElement + use<N> {
    let choices = choices.into_iter().map(|choice| {
        let option = div()
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .child(choice.name.clone());
        let option = if choice.is_on {
            option.bg(theme::control_on())
        } else {
            option.text_color(theme::dim())
        };
        choice.listen(option, cx)
    });
    let choices: Vec<_> = choices.collect();
    control().p(px(2.)).children(choices)
}

/// A list of options that opens under the one that is chosen.
pub(super) fn list(
    id: &str,
    choices: Vec<Choice>,
    editor: &Editor,
    cx: &Context<Editor>,
) -> impl IntoElement + use<> {
    let id = SharedString::from(id.to_owned());
    let selector = id.to_string();
    let chosen = choices.iter().find(|choice| choice.is_on);
    let chosen = chosen.map_or("Mixed".into(), |choice| choice.name.clone());
    let menu = editor.is_open(&id).then(|| menu(choices, cx));
    control()
        .debug_selector(move || selector)
        .relative()
        .px_2()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |editor, _, _, cx| editor.toggle(id.clone(), cx)),
        )
        .child(chosen)
        .child(div().text_color(theme::dim()).child("⌄"))
        .children(menu)
}

/// What opens under a control, which has to be `relative`.
pub(super) fn menu(choices: Vec<Choice>, cx: &Context<Editor>) -> impl IntoElement + use<> {
    let choices = choices.into_iter().map(|choice| {
        let option = div()
            .px_2()
            .py_1()
            .rounded_md()
            .hover(|style| style.bg(theme::control_on()))
            .child(choice.name.clone());
        let option = if choice.is_on {
            option.text_color(theme::selected())
        } else {
            option
        };
        choice.listen(option, cx)
    });
    popover(choices.collect())
}

/// It goes over what comes after it, which would cover it if not.
pub(super) fn popover(rows: Vec<Div>) -> impl IntoElement + use<> {
    deferred(
        div()
            .absolute()
            .top(px(32.))
            .left_0()
            .w_full()
            .p_1()
            .rounded_md()
            .bg(theme::control())
            .border_1()
            .border_color(theme::control_on())
            .shadow_lg()
            .occlude()
            .children(rows),
    )
}

/// Where a value is written. The hint says what it is when there is no other name at its side.
pub(super) fn field(
    property: Property,
    hint: &'static str,
    editor: &Editor,
    cx: &Context<Editor>,
) -> impl IntoElement + use<> {
    let document = editor.document().read(cx);
    let value = document.read(property);
    let inherited = document.inherited(property).unwrap_or("–".into());
    let swatch = value.as_deref().filter(|_| property.is_color());
    let swatch = swatch.and_then(parse_color).map(|color: Color| {
        div()
            .size(px(18.))
            .flex_none()
            .rounded(px(4.))
            .border_1()
            .border_color(theme::control_on())
            .bg(rgba(color.0))
    });
    let can_clear = property.is_color() || matches!(property, Property::TextOfCopy(_));
    let clear = (can_clear && value.is_some()).then(|| {
        div()
            .flex_none()
            .text_color(theme::dim())
            .hover(|style| style.text_color(theme::text()))
            .child("×")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |editor, _, _, cx| {
                    cx.stop_propagation();
                    editor.clear(property, cx);
                }),
            )
    });
    let text: AnyElement = match (editor.writing(property), &value) {
        (Some((text, is_whole)), _) => {
            let text = div().child(SharedString::from(text.to_owned()));
            let text = if is_whole {
                text.bg(theme::selected())
            } else {
                text
            };
            let caret = div().w(px(1.)).h(px(14.)).bg(theme::text());
            div()
                .flex()
                .items_center()
                .child(text)
                .child(caret)
                .into_any_element()
        }
        (None, Some(value)) => SharedString::from(value.clone()).into_any_element(),
        (None, None) => div()
            .text_color(theme::dim())
            .child(SharedString::from(inherited))
            .into_any_element(),
    };
    let field = control()
        .debug_selector(move || format!("{property:?} field"))
        .px_2()
        .gap_2()
        .items_center()
        .overflow_hidden()
        .cursor_text()
        .border_1()
        .border_color(if editor.writing(property).is_some() {
            theme::selected()
        } else {
            theme::control()
        });
    let current = value.unwrap_or_default();
    field
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |editor, _, _, cx| editor.write(property, current.clone(), cx)),
        )
        .children(swatch)
        .child(div().flex_1().min_w_0().overflow_hidden().child(text))
        .child(
            div()
                .flex_none()
                .text_size(px(10.))
                .text_color(theme::dim())
                .child(hint),
        )
        .children(clear)
}

pub(super) fn control() -> Div {
    div()
        .flex_1()
        .min_w_0()
        .h(px(30.))
        .flex()
        .whitespace_nowrap()
        .rounded_md()
        .bg(theme::control())
}
