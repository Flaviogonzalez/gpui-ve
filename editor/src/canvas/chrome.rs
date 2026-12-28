//! What is over the canvas and is not part of the view: the name of the screen and the zoom.

use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Styled,
    div, px,
};

use super::drag::Press;
use super::{Canvas, Gesture, Look, Shown};
use crate::{screen, theme};

impl Canvas {
    /// Over a component. A click selects it, also when what is in it covers it, and what is not the
    /// view can be dragged from here.
    pub(super) fn title(
        &self,
        shown: &Shown,
        look: Look,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let (root, screen) = (shown.root, shown.screen);
        let document = self.document.read(cx);
        let is_active = root != 0 || document.screen() == screen;
        let is_selected = is_active && document.selected() == Some(&[root]);
        let corner = look.point(shown.at);
        let component = shown.component;
        let (name, size) = match (shown.size, shown.state) {
            (_, Some(state)) => {
                let gone = state.is_gone.then(|| "not in the code any more".to_owned());
                (state.name.clone(), Some(gone.unwrap_or_default()))
            }
            (Some(screen), None) => {
                let size = format!("{} × {}", screen.width, screen.height);
                (screen::name(screen).to_owned(), Some(size))
            }
            (None, None) => (component.name.clone(), None),
        };
        div()
            .absolute()
            .left(corner.x)
            .top(corner.y - px(if size.is_some() { 26. } else { 20. }))
            .flex()
            .gap_2()
            .whitespace_nowrap()
            .text_size(px(12.))
            .text_color(if is_selected {
                theme::selected()
            } else if shown.state.is_some() && is_active {
                theme::text()
            } else {
                theme::dim()
            })
            .cursor_pointer()
            .debug_selector(|| format!("{name} title"))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |canvas, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    canvas.select(Some(vec![root]), cx);
                    if root == 0 {
                        canvas.show_screen(screen, cx);
                    }
                    canvas.gesture = Some(Gesture::Press(Press::on(vec![root], event.position)));
                }),
            )
            .child(name.clone())
            .children(size)
    }

    pub(super) fn zoom_bar(&self, look: Look, cx: &Context<Self>) -> impl IntoElement + use<> {
        let button = |name: String, act: fn(&mut Self, &mut Context<Self>)| {
            div()
                .px_3()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .hover(|style| style.bg(theme::control()))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |canvas, _, _, cx| {
                        cx.stop_propagation();
                        act(canvas, cx);
                    }),
                )
                .child(name)
        };
        let percent = format!("{:.0}%", look.zoom * 100.);
        let bar = div()
            .flex()
            .p_1()
            .rounded_lg()
            .bg(theme::panel())
            .border_1()
            .border_color(theme::border())
            .text_color(theme::text())
            .text_size(px(12.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(button("−".into(), |canvas, cx| canvas.zoom_by(0.8, cx)))
            .child(button(percent, Self::real_size))
            .child(button("+".into(), |canvas, cx| canvas.zoom_by(1.25, cx)))
            .child(button("Fit".into(), Self::fit));
        div()
            .absolute()
            .bottom_4()
            .left_0()
            .w_full()
            .flex()
            .justify_center()
            .child(bar)
    }

    /// As big as in its window.
    pub(crate) fn real_size(&mut self, cx: &mut Context<Self>) {
        if let Some(look) = self.look {
            self.zoom_by(1. / look.zoom, cx);
        }
    }
}
