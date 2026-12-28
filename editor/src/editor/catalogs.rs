//! The project that is open: its views, its catalogs, and what is taken from them. Everything that
//! can take a while is done out of the window, and what comes back late is dropped.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gpui::{AsyncApp, ClipboardItem, Context, KeyDownEvent, PathPromptOptions, WeakEntity, Window};

use super::Editor;
use crate::document::{Document, Wanted};
use crate::project::{Failure, Item, Project, Shelf};

/// What the panel of the left shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Layers,
    Catalogs,
}

/// Something that is being done with the catalogs. Only one at a time, because each one can write
/// in the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Busy {
    Listing,
    Adding,
    /// The item, with its catalog.
    Installing(Item),
}

/// Where the user says which catalog to add.
#[derive(Default)]
pub(crate) struct Dialog {
    pub address: String,
    pub problem: Option<Failure>,
}

#[derive(Default)]
pub(crate) struct Catalogs {
    /// What is written in the project.
    pub shelf: Shelf,
    /// What there is in the catalogs. Nothing until they are asked.
    pub items: Option<Vec<Item>>,
    /// The cards that show their list.
    open: BTreeSet<String>,
    pub is_reading: bool,
    pub busy: Option<Busy>,
    pub problem: Option<Failure>,
    pub dialog: Option<Dialog>,
    /// Which project this is of, to drop what was asked for another one.
    project: usize,
    /// When its files changed, as they were last read.
    stamp: [Option<SystemTime>; 3],
}

/// The one that is offered first.
pub(crate) const DEFAULT: &str = "Flaviogonzalez/gpui-catalog";
pub(crate) const INSTALL: &str = "cargo install gpui-registry";

impl Editor {
    pub(crate) fn project(&self) -> Option<&Project> {
        self.project.as_ref()
    }

    pub(crate) fn catalogs(&self) -> &Catalogs {
        &self.catalogs
    }

    pub(crate) fn tab(&self) -> Tab {
        self.tab
    }

    pub(crate) fn is_catalog_open(&self, name: &str) -> bool {
        self.catalogs.open.contains(name)
    }

    pub(crate) fn toggle_catalog(&mut self, name: &str, cx: &mut Context<Self>) {
        if !self.catalogs.open.remove(name) {
            self.catalogs.open.insert(name.to_owned());
        }
        cx.notify();
    }

    pub fn show_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.list_items(cx);
        cx.notify();
    }

    /// The project of the view that is open, if it is not the one that was there.
    pub(super) fn find_project(&mut self, cx: &mut Context<Self>) {
        let file = self.document.read(cx).file();
        let project = file.and_then(|file| Project::find(file).ok());
        if project == self.project {
            self.give_installed(cx);
            return;
        }
        self.project = project;
        self.catalogs = Catalogs {
            project: self.catalogs.project + 1,
            ..Catalogs::default()
        };
        self.read_shelf(cx);
        self.list_items(cx);
    }

    fn give_installed(&self, cx: &mut Context<Self>) {
        let components = self.catalogs.shelf.components.clone();
        self.document.update(cx, |document, cx| {
            document.set_installed(components);
            cx.notify();
        });
    }

    /// Follows the code of some components, to know what they look like.
    pub(super) fn ask_looks(&mut self, wanted: Vec<Wanted>, cx: &mut Context<Self>) {
        let Some(painter) = self.catalogs.shelf.painter.clone() else {
            return;
        };
        let times = self.document.read(cx).catalogs().times();
        let job = move |_: &Project| painter.paint(wanted);
        self.work(cx, job, move |editor, painted, cx| {
            editor.document.update(cx, |document, cx| {
                let catalogs = document.catalogs_mut();
                // The code can be another one by now, and then they were asked again.
                if catalogs.times() == times {
                    for (wanted, drawn) in painted {
                        catalogs.show(wanted, drawn);
                    }
                    cx.notify();
                }
            });
        });
    }

    /// Does something with the project out of the window.
    fn work<T: Send + 'static>(
        &self,
        cx: &mut Context<Self>,
        job: impl FnOnce(&Project) -> T + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        let Some(project) = self.project.clone() else {
            return;
        };
        let asked = self.catalogs.project;
        let result = cx.background_executor().spawn(async move { job(&project) });
        cx.spawn(async move |editor: WeakEntity<Self>, cx: &mut AsyncApp| {
            let result = result.await;
            let late = editor.update(cx, |editor, cx| {
                if editor.catalogs.project == asked {
                    done(editor, result, cx);
                    cx.notify();
                }
            });
            // The window can be closed by then.
            late.ok();
        })
        .detach();
        cx.notify();
    }

    fn read_shelf(&mut self, cx: &mut Context<Self>) {
        let Some(project) = &self.project else {
            return;
        };
        self.catalogs.stamp = project.stamp();
        self.catalogs.is_reading = true;
        self.work(cx, Project::shelf, |editor, shelf, cx| {
            editor.catalogs.is_reading = false;
            match shelf {
                Ok(shelf) => {
                    editor.catalogs.shelf = shelf;
                    editor.give_installed(cx);
                }
                Err(error) => editor.catalogs.problem = Some(Failure::Said(error)),
            }
        });
    }

    /// Reads the project again when another program changed what it has of its catalogs.
    pub(super) fn follow_project(&mut self, cx: &mut Context<Self>) {
        let Some(project) = &self.project else {
            return;
        };
        let catalogs = &self.catalogs;
        if catalogs.busy.is_some() || catalogs.is_reading {
            return;
        }
        let (now, before) = (project.stamp(), catalogs.stamp);
        if now != before {
            self.catalogs.problem = None;
            self.read_shelf(cx);
        }
        // The code of a component says nothing about what the catalogs have.
        if now[..2] != before[..2] {
            self.catalogs.items = None;
            self.list_items(cx);
        }
    }

    /// Asks the catalogs, which can be in another computer. That is why it waits until the user
    /// looks at them.
    fn list_items(&mut self, cx: &mut Context<Self>) {
        let catalogs = &mut self.catalogs;
        if self.tab != Tab::Catalogs || catalogs.items.is_some() || catalogs.busy.is_some() {
            return;
        }
        catalogs.problem = None;
        self.start(
            Busy::Listing,
            cx,
            Project::items,
            |editor, items, _| match items {
                Ok(items) => editor.catalogs.items = Some(items),
                Err(problem) => editor.catalogs.problem = Some(problem),
            },
        );
    }

    fn start<T: Send + 'static>(
        &mut self,
        busy: Busy,
        cx: &mut Context<Self>,
        job: impl FnOnce(&Project) -> T + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        if self.project.is_none() || self.catalogs.busy.is_some() {
            return;
        }
        self.catalogs.busy = Some(busy);
        self.work(cx, job, |editor, result, cx| {
            editor.catalogs.busy = None;
            done(editor, result, cx);
        });
    }

    pub(crate) fn retry(&mut self, cx: &mut Context<Self>) {
        self.catalogs.items = None;
        self.list_items(cx);
    }

    /// Copies an item to the code of the project.
    pub(crate) fn install(&mut self, item: Item, cx: &mut Context<Self>) {
        let job = {
            let item = item.clone();
            move |project: &Project| project.install(&item)
        };
        self.catalogs.problem = None;
        self.start(Busy::Installing(item), cx, job, |editor, result, cx| {
            editor.catalogs.problem = result.err();
            // When it fails there can be something written.
            editor.read_shelf(cx);
        });
    }

    pub(crate) fn ask_catalog(&mut self, cx: &mut Context<Self>) {
        self.catalogs.dialog = Some(Dialog::default());
        cx.notify();
    }

    pub(crate) fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.catalogs.dialog = None;
        cx.notify();
    }

    pub(crate) fn add_written_catalog(&mut self, cx: &mut Context<Self>) {
        if let Some(dialog) = &self.catalogs.dialog {
            self.add_catalog(dialog.address.clone(), cx);
        }
    }

    pub(crate) fn add_catalog(&mut self, address: String, cx: &mut Context<Self>) {
        let job = move |project: &Project| project.add_catalog(&address);
        if let Some(dialog) = &mut self.catalogs.dialog {
            dialog.problem = None;
        }
        self.start(Busy::Adding, cx, job, |editor, items, cx| match items {
            Ok(items) => {
                // The new one is the last, and it is what the user wants to see.
                let added = items.last().map(|item| item.catalog.clone());
                editor.catalogs.open.extend(added);
                editor.catalogs.items = Some(items);
                editor.catalogs.problem = None;
                editor.catalogs.dialog = None;
                editor.read_shelf(cx);
            }
            Err(problem) => match &mut editor.catalogs.dialog {
                Some(dialog) => dialog.problem = Some(problem),
                // It was closed while waiting.
                None => editor.catalogs.problem = Some(problem),
            },
        });
    }

    pub(crate) fn copy_install(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(INSTALL.into()));
    }

    /// The keys are of the dialog while it is open. False when there is none.
    pub(super) fn key_in_dialog(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(dialog) = &mut self.catalogs.dialog else {
            return false;
        };
        let keystroke = &event.keystroke;
        let is_command = keystroke.modifiers.secondary(cx) && !keystroke.modifiers.alt;
        let typed = match keystroke.key.as_str() {
            "v" if is_command => cx.read_from_clipboard().and_then(|item| item.text()),
            _ if is_command => None,
            "enter" => {
                self.add_written_catalog(cx);
                return true;
            }
            "escape" => {
                self.close_dialog(cx);
                return true;
            }
            "backspace" => {
                dialog.address.pop();
                None
            }
            _ => keystroke.key_char.clone(),
        };
        let typed = typed.unwrap_or_default();
        if !typed.trim().contains(char::is_control) {
            dialog.address.push_str(typed.trim());
        }
        cx.notify();
        true
    }

    /// Puts a component in the view, or in what is selected of it.
    pub fn use_installed(&mut self, name: &str, cx: &mut Context<Self>) {
        let used = self.document.update(cx, |document, cx| {
            cx.notify();
            document.use_installed(name)
        });
        self.error = used.err().map(Into::into);
        cx.notify();
    }

    /// Asks for the folder of a project.
    pub(crate) fn choose_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open project".into()),
        });
        cx.spawn_in(window, async move |editor, cx| {
            let Ok(chosen) = chosen.await else {
                return;
            };
            let opened = editor.update_in(cx, |editor, window, cx| match chosen {
                Ok(Some(paths)) => {
                    if let Some(path) = paths.into_iter().next() {
                        editor.open(path, window, cx);
                    }
                }
                Ok(None) => {}
                Err(error) => editor.fail(error.to_string(), cx),
            });
            // The window can be closed by then.
            opened.ok();
        })
        .detach();
    }

    /// Opens a view or a project in this window, after asking about what is not saved.
    pub fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(window, cx, move |editor, _, cx| {
            match Document::open_any(&path) {
                Ok(document) => editor.set_document(document, cx),
                Err(error) => editor.fail(format!("{}: {error}", name_of(&path)), cx),
            }
        });
    }

    pub(crate) fn new_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(window, cx, |editor, _, cx| {
            if let Some(project) = &editor.project {
                let document = Document::new_in(project);
                editor.set_document(document, cx);
            }
        });
    }

    fn set_document(&mut self, document: Document, cx: &mut Context<Self>) {
        self.writing = None;
        self.list = None;
        self.error = None;
        self.document.update(cx, |current, cx| {
            *current = document;
            cx.notify();
        });
        self.canvas.update(cx, |canvas, cx| {
            canvas.cancel(cx);
            canvas.fit(cx);
        });
        self.find_project(cx);
        cx.notify();
    }

    fn fail(&mut self, error: String, cx: &mut Context<Self>) {
        self.error = Some(error.into());
        cx.notify();
    }
}

fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}
