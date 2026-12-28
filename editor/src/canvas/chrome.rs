//! What is over the canvas and is not part of the view: the name of the screen and the zoom.

use gpui::{Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div, px};

use super::{Canvas, Look};
use crate::{screen, theme};

impl Canvas {
    /// Over the screen. A click selects it, also when what is in it covers it.
    pub(super) fn title(&self, look: Look, cx: &Context<Self>) -> impl IntoElement + use<> {
        let is_selected = self.document.read(cx).selected() == Some(&[]);
        let screen = self.screen;
        div()
            .absolute()
            .left(look.corner.x)
            .top(look.corner.y - px(26.))
            .flex()
            .gap_2()
            .whitespace_nowrap()
            .text_size(px(12.))
            .text_color(if is_selected {
                theme::selected()
            } else {
                theme::dim()
            })
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|canvas, _, _, cx| {
                    cx.stop_propagation();
                    canvas.select(Some(Vec::new()), cx);
                }),
            )
            .child(screen::name(screen))
            .child(format!("{} × {}", screen.width, screen.height))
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
