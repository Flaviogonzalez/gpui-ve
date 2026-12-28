//! The window: the panels around the canvas, and what they ask for.

mod catalogs;
mod keys;
mod saving;

use std::time::Duration;

use gpui::{
    App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, Styled, Window, div, px,
};
use gpui_ve::{Component, Place};

use crate::canvas::{AskLooks, Canvas, Tool, WriteText};
use crate::document::Document;
use crate::panels::{catalog_dialog, inspector, side, toolbar};
use crate::project::Project;
use crate::property::Property;
use crate::theme;
use keys::Writing;

pub use catalogs::Tab;
pub(crate) use catalogs::{Busy, Catalogs, DEFAULT, INSTALL};

/// How often the code that has the states is read.
const REFRESH: Duration = Duration::from_secs(1);

pub struct Editor {
    document: Entity<Document>,
    canvas: Entity<Canvas>,
    focus: FocusHandle,
    tab: Tab,
    project: Option<Project>,
    catalogs: Catalogs,
    /// Why it could not be saved the last time.
    error: Option<SharedString>,
    /// It is asking what to do with what is not saved.
    is_leaving: bool,
    writing: Option<Writing>,
    /// The list that is open.
    list: Option<SharedString>,
    /// The one that was open when the button of the mouse went down.
    closed: Option<SharedString>,
}

impl Editor {
    pub fn new(document: Document, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let document = cx.new(|_| document);
        let canvas = cx.new(|cx| Canvas::new(document.clone(), cx));
        cx.observe_in(&document, window, |editor, _, window, cx| {
            editor.show_title(window, cx);
            cx.notify();
        })
        .detach();
        cx.subscribe(&canvas, |editor, _, _: &WriteText, cx| {
            if let Some(text) = editor.document.read(cx).read(Property::Text) {
                editor.write(Property::Text, text, cx);
            }
        })
        .detach();
        cx.subscribe(&canvas, |editor, _, AskLooks(wanted), cx| {
            editor.ask_looks(wanted.clone(), cx);
        })
        .detach();
        // The states of the view are in the user's code, which is changed with another program.
        cx.spawn(async move |editor, cx| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                let refreshed = editor.update(cx, |editor: &mut Self, cx| {
                    editor.follow_project(cx);
                    editor.document.update(cx, |document, cx| {
                        if document.refresh() {
                            cx.notify();
                        }
                    });
                });
                if refreshed.is_err() {
                    break;
                }
            }
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let editor = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            editor
                .update(cx, |editor, cx| editor.can_close(window, cx))
                .unwrap_or(true)
        });
        let mut editor = Self {
            document,
            canvas,
            focus,
            tab: Tab::default(),
            project: None,
            catalogs: Catalogs::default(),
            error: None,
            is_leaving: false,
            writing: None,
            list: None,
            closed: None,
        };
        editor.find_project(cx);
        editor.show_title(window, cx);
        editor
    }

    pub fn document(&self) -> &Entity<Document> {
        &self.document
    }

    pub fn canvas(&self) -> &Entity<Canvas> {
        &self.canvas
    }

    /// Why it could not be saved the last time.
    pub(crate) fn error(&self) -> Option<SharedString> {
        self.error.clone()
    }

    /// Changes the selected node.
    pub(crate) fn edit(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Component, &[usize]) -> Option<()>,
    ) {
        self.update(cx, |document| {
            document.edit(change);
        });
    }

    pub(crate) fn undo(&mut self, cx: &mut Context<Self>) {
        self.update(cx, Document::undo);
    }

    pub(crate) fn redo(&mut self, cx: &mut Context<Self>) {
        self.update(cx, Document::redo);
    }

    pub(crate) fn use_tool(&mut self, tool: Option<Tool>, cx: &mut Context<Self>) {
        self.canvas
            .update(cx, |canvas, cx| canvas.use_tool(tool, cx));
    }

    /// Makes a component of the selected `div`, under all that there is.
    pub(crate) fn make_component(&mut self, cx: &mut Context<Self>) {
        let at = self.canvas.read(cx).free_spot(cx);
        if let Some(size) = self.size(cx) {
            self.update(cx, |document| {
                document.make_component(at, size);
            });
        }
    }

    pub(crate) fn use_component(&mut self, cx: &mut Context<Self>) {
        self.update(cx, |document| {
            document.use_component();
        });
    }

    /// Puts a copy of one of the components that are around the view in it.
    pub(crate) fn use_own(&mut self, root: usize, cx: &mut Context<Self>) {
        self.update(cx, |document| {
            document.select(Some(vec![root]));
            document.use_component();
        });
    }

    pub(crate) fn detach(&mut self, cx: &mut Context<Self>) {
        self.update(cx, |document| {
            document.detach();
        });
    }

    /// Goes to the component that the selected node is a copy of.
    pub(crate) fn show_original(&mut self, cx: &mut Context<Self>) {
        self.update(cx, Document::select_original);
        let selected = self.document.read(cx).selected().map(<[usize]>::to_vec);
        if let Some(path) = selected {
            self.canvas
                .update(cx, |canvas, cx| canvas.reveal(&path, cx));
        }
    }

    /// Changes one of the texts of the selected copy to the one of its component.
    pub(crate) fn clear(&mut self, property: Property, cx: &mut Context<Self>) {
        self.update(cx, |document| {
            document.write(property, "");
        });
    }

    pub(crate) fn set_text_of_copy(&mut self, is_of_copy: bool, cx: &mut Context<Self>) {
        self.update(cx, |document| {
            document.set_text_of_copy(is_of_copy);
        });
    }

    fn update(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Document)) {
        self.document.update(cx, |document, cx| {
            change(document);
            cx.notify();
        });
    }

    pub(crate) fn is_open(&self, list: &str) -> bool {
        self.list.as_deref() == Some(list)
    }

    /// The click that asks for it already closed the one that was open.
    pub(crate) fn toggle(&mut self, list: SharedString, cx: &mut Context<Self>) {
        self.list = (self.closed.as_ref() != Some(&list)).then_some(list);
        cx.notify();
    }

    /// Something in the list was chosen. That click doesn't get to the window, which is under it.
    pub(crate) fn close_list(&mut self) {
        self.list = None;
    }

    /// The width and the height of the selected node in the canvas.
    pub(crate) fn size(&self, cx: &App) -> Option<[f32; 2]> {
        let path = self.document.read(cx).selected()?;
        self.canvas.read(cx).size(path, cx)
    }

    /// The absolute place that leaves the selected node where it is.
    pub(crate) fn absolute(&self, cx: &App) -> Option<Place> {
        let path = self.document.read(cx).selected()?;
        self.canvas.read(cx).absolute(path, cx)
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The size and the color of the text are of each panel, so the view doesn't take them.
        let panel = || {
            div()
                .flex_none()
                .bg(theme::panel())
                .border_color(theme::border())
                .text_color(theme::text())
                .text_size(px(12.))
        };
        let layers = panel().w(px(256.)).border_r_1();
        let properties = panel().w(px(300.)).border_l_1();
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            // Before anything knows of the click: it finishes what is written and closes the list.
            .capture_any_mouse_down(cx.listener(|editor, _, _, cx| {
                editor.finish(cx);
                editor.closed = editor.list.take();
                cx.notify();
            }))
            .on_key_down(cx.listener(|editor, event, _, cx| editor.key(event, cx)))
            .child(panel().border_b_1().child(toolbar(self, cx)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(layers.child(side(self, cx)))
                    .child(div().flex_1().min_w_0().child(self.canvas.clone()))
                    .child(properties.child(inspector(self, cx))),
            )
            .children(catalog_dialog(self, cx))
    }
}
