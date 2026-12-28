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
        if !self.document.read(cx).is_changed() {
            return true;
        }
        self.leave(window, cx, |_, window, _| window.remove_window());
        false
    }

    /// Does what leaves this view behind. When it is not saved, the user says what to do first.
    pub(super) fn leave(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.finish(cx);
        if self.is_leaving {
            return;
        }
        if !self.document.read(cx).is_changed() {
            then(self, window, cx);
            return;
        }
        self.is_leaving = true;
        let answer = window.prompt(
            PromptLevel::Warning,
            "Save the changes?",
            Some("If you don't save them, they are lost."),
            &["Save", "Don't save", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |editor, cx| {
            let answer = answer.await;
            let left = editor.update_in(cx, |editor, window, cx| {
                editor.is_leaving = false;
                if answer == Ok(1) || answer == Ok(0) && editor.save(cx) {
                    then(editor, window, cx);
                }
            });
            // It only fails if the window is already closed.
            left.ok();
        })
        .detach();
    }
}
