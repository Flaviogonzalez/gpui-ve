//! The keyboard: the shortcuts, and writing in a field.

use gpui::{Context, KeyDownEvent};

use super::Editor;
use crate::canvas::{Canvas, Tool};
use crate::document::Document;
use crate::property::{Property, step};

/// A field where something is being written. It is not in the document until it is finished.
pub(super) struct Writing {
    property: Property,
    text: String,
    /// Nothing was typed yet, so the first key replaces all.
    is_whole: bool,
}

/// The letter of each tool, and the one that goes back to selecting.
fn tool(event: &KeyDownEvent) -> Option<Option<Tool>> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    match event.keystroke.key.as_str() {
        "v" => Some(None),
        "f" => Some(Some(Tool::Frame)),
        "t" => Some(Some(Tool::Text)),
        _ => None,
    }
}

impl Editor {
    /// Starts writing in a field.
    pub(crate) fn write(&mut self, property: Property, text: String, cx: &mut Context<Self>) {
        self.writing = Some(Writing {
            property,
            text,
            is_whole: true,
        });
        cx.notify();
    }

    /// What is written in a field, and whether the next key replaces all.
    pub(crate) fn writing(&self, property: Property) -> Option<(&str, bool)> {
        let writing = self.writing.as_ref()?;
        (writing.property == property).then_some((&writing.text, writing.is_whole))
    }

    /// Changes the node with what was written, if it is a value for it.
    pub(super) fn finish(&mut self, cx: &mut Context<Self>) {
        // With nothing typed there is nothing to change.
        if let Some(writing) = self.writing.take()
            && !writing.is_whole
        {
            self.edit(cx, |component, path| {
                writing.property.write(component, path, &writing.text)
            });
        }
        cx.notify();
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.secondary(cx) && !modifiers.alt {
            match keystroke.key.as_str() {
                "s" => {
                    self.finish(cx);
                    self.save(cx);
                }
                // What is being written is the last change.
                "z" if self.writing.take().is_some() => cx.notify(),
                "z" if modifiers.shift => self.redo(cx),
                "z" => self.undo(cx),
                "y" => self.redo(cx),
                "d" => self.update(cx, |document| {
                    document.duplicate();
                }),
                "0" => self.canvas.update(cx, Canvas::real_size),
                "1" => self.canvas.update(cx, Canvas::fit),
                "=" | "+" => self
                    .canvas
                    .update(cx, |canvas, cx| canvas.zoom_by(1.25, cx)),
                "-" => self.canvas.update(cx, |canvas, cx| canvas.zoom_by(0.8, cx)),
                "v" => {
                    let text = cx.read_from_clipboard().and_then(|item| item.text());
                    self.type_text(text.unwrap_or_default().trim(), cx);
                }
                _ => {}
            }
        } else if self.writing.is_some() {
            self.key_in_field(event, cx);
        } else if matches!(keystroke.key.as_str(), "delete" | "backspace") {
            self.update(cx, |document| {
                document.delete();
            });
        } else if let Some(tool) = tool(event) {
            self.use_tool(tool, cx);
        } else if keystroke.key == "escape" {
            cx.notify();
            if self.list.take().is_none() && !self.canvas.update(cx, |canvas, cx| canvas.cancel(cx))
            {
                self.update(cx, Document::select_container);
            }
        }
    }

    fn key_in_field(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let Some(writing) = &mut self.writing else {
            return;
        };
        match keystroke.key.as_str() {
            "enter" | "tab" => self.finish(cx),
            "escape" => self.writing = None,
            "backspace" | "delete" => {
                if writing.is_whole {
                    writing.text.clear();
                }
                writing.text.pop();
                writing.is_whole = false;
            }
            key @ ("up" | "down") if !writing.property.is_text() => {
                let by = if keystroke.modifiers.shift { 10. } else { 1. };
                let by = if key == "up" { by } else { -by };
                if let Some(text) = step(&writing.text, by) {
                    // It is seen at once, and what is written stays selected.
                    let property = writing.property;
                    writing.text = text.clone();
                    writing.is_whole = true;
                    self.edit(cx, |component, path| property.write(component, path, &text));
                    self.reread(cx);
                }
            }
            _ => {
                if let Some(text) = &keystroke.key_char {
                    self.type_text(text, cx);
                }
            }
        }
        cx.notify();
    }

    /// What a field says may not be what was asked for, if it was not a value for it.
    fn reread(&mut self, cx: &mut Context<Self>) {
        let document = self.document.read(cx);
        if let (Some(writing), Some((component, path))) =
            (&mut self.writing, document.selected_in())
        {
            let text = writing.property.read(component, path);
            writing.text = text.unwrap_or_default();
        }
    }

    fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(writing) = &mut self.writing
            && !text.is_empty()
            && !text.contains(char::is_control)
        {
            if writing.is_whole {
                writing.text.clear();
            }
            writing.text.push_str(text);
            writing.is_whole = false;
            cx.notify();
        }
    }
}
