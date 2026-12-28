//! Saving, and what happens with what is not saved.

use gpui::{App, Context, PromptLevel, Window};

use super::Editor;

impl Editor {
    /// Whether it was saved.
    pub(crate) fn save(&mut self, cx: &mut Context<Self>) -> bool {
        let saved = self.document.update(cx, |document, cx| {
            cx.notify();
            document.save()
        });
        self.error = saved
            .err()
            .map(|error| format!("Not saved: {error}").into());
        cx.notify();
        self.error.is_none()
    }

    pub(super) fn show_title(&self, window: &mut Window, cx: &App) {
        let document = self.document.read(cx);
        let mark = if document.is_changed() { "• " } else { "" };
        window.set_window_title(&format!("{mark}{}", document.component().name));
        window.set_window_edited(document.is_changed());
    }

    pub(super) fn can_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.finish(cx);
        let is_changed = self.document.read(cx).is_changed();
        if !is_changed || self.is_closing {
            return !is_changed;
        }
        self.is_closing = true;
        let answer = window.prompt(
            PromptLevel::Warning,
            "Save the changes?",
            Some("If you don't save them, they are lost."),
            &["Save", "Don't save", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |editor, cx| {
            let answer = answer.await;
            let closed = editor.update_in(cx, |editor, window, cx| {
                editor.is_closing = false;
                if answer == Ok(1) || answer == Ok(0) && editor.save(cx) {
                    window.remove_window();
                }
            });
            // It only fails if the window is already closed.
            closed.ok();
        })
        .detach();
        false
    }
}
