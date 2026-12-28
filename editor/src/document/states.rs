//! The states of the view. The user's code says which ones there are: it is read, and never written.

use std::fs;
use std::path::{Path as FilePath, PathBuf};

use gpui_ve::{Catalog, Component, Content, StateType, state_types};

use super::{Document, Path};

/// The code that has the states, as it was last read.
#[derive(Default)]
pub(super) struct Code {
    types: Vec<StateType>,
    /// Why the states are not known.
    error: Option<String>,
    states: Vec<ViewState>,
    /// The name of the one that is being changed.
    active: Option<String>,
}

/// A state of the view, which has a screen of its own in the canvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewState {
    pub name: String,
    /// The data that is there in it, with its type.
    pub fields: Vec<(String, String)>,
    /// It has something in the view, but it is not in the code any more.
    pub is_gone: bool,
}

impl Document {
    /// One for each variant, in the order of the code, and then the ones that are not in it any
    /// more. Empty when the view is always the same.
    pub fn states(&self) -> &[ViewState] {
        &self.code.states
    }

    /// The one that is being changed.
    pub fn state(&self) -> Option<&ViewState> {
        self.states().get(self.screen())
    }

    /// The position of the state that is being changed. It is 0 when there is only one screen.
    pub fn screen(&self) -> usize {
        let active = self.code.active.as_ref();
        let mut states = self.states().iter();
        states
            .position(|state| Some(&state.name) == active)
            .unwrap_or(0)
    }

    /// The types that can be chosen in the file.
    pub fn state_types(&self) -> &[StateType] {
        &self.code.types
    }

    /// Why the states could not be read.
    pub fn state_error(&self) -> Option<&str> {
        self.code.error.as_deref()
    }

    /// Changes another state. What is selected stays if it is there too.
    pub fn show_screen(&mut self, screen: usize) {
        let Some(state) = self.states().get(screen) else {
            return;
        };
        self.code.active = Some(state.name.clone());
        let selected = self.selected.as_deref().unwrap_or_default();
        if self.is_hidden(selected) {
            self.selected = None;
        }
    }

    /// Whether it is only of another state.
    fn is_hidden(&self, path: &[usize]) -> bool {
        let state = self.state_of(path);
        state.is_some() && state != self.state().map(|state| &state.name[..])
    }

    /// The only state where something of the view is there. Nothing when it is in all.
    pub fn state_of(&self, path: &[usize]) -> Option<&str> {
        let ancestors = (1..=path.len()).filter(|_| path.first() == Some(&0));
        let mut nodes = ancestors.filter_map(|end| self.node(&path[..end]));
        nodes.find_map(|node| node.state())
    }

    /// The state of what is selected is the one that is being changed.
    pub(super) fn follow_selected(&mut self) {
        let selected = self.selected.as_deref().unwrap_or_default();
        if let Some(state) = self.state_of(selected) {
            self.code.active = Some(state.to_owned());
        }
    }

    /// Reads the code again. True when something is not as it was.
    pub fn refresh(&mut self) -> bool {
        let (types, error) = match self.read_types() {
            Ok(types) => (types, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        let mut code = Code {
            types,
            error,
            states: Vec::new(),
            active: self.code.active.take(),
        };
        code.find_states(&self.catalog.components[0]);
        let is_same = code.types == self.code.types
            && code.error == self.code.error
            && code.states == self.code.states;
        self.code = code;
        let selected = self.selected.as_deref().unwrap_or_default();
        if self.is_hidden(selected) {
            self.follow_selected();
        }
        !is_same
    }

    fn read_types(&self) -> Result<Vec<StateType>, String> {
        let Some(states) = &self.component().states else {
            return Ok(Vec::new());
        };
        let file = self.find(FilePath::new(&states.file));
        let file = file.ok_or_else(|| format!("There is no {}", states.file))?;
        let code = fs::read_to_string(file).map_err(|error| error.to_string())?;
        state_types(&code).map_err(|error| format!("{} is not Rust: {error}", states.file))
    }

    /// From the folder of the view, or the nearest one that has it. This way it can be written from
    /// the root of the project.
    fn find(&self, code: &FilePath) -> Option<PathBuf> {
        let view =
            std::path::absolute(self.file.as_deref().unwrap_or(FilePath::new("view"))).ok()?;
        let mut files = view.ancestors().skip(1).map(|folder| folder.join(code));
        files.find(|file| file.is_file())
    }
}

impl Code {
    fn find_states(&mut self, view: &Component) {
        let Some(chosen) = view
            .states
            .as_ref()
            .filter(|states| !states.name.is_empty())
        else {
            return;
        };
        let found = self.types.iter().find(|ty| ty.name == chosen.name);
        if found.is_none() && self.error.is_none() {
            let message = format!("There is no `{}` in {}", chosen.name, chosen.file);
            self.error = Some(message);
        }
        let variants = found.map_or(&[][..], |found| &found.variants);
        self.states = variants
            .iter()
            .map(|variant| ViewState {
                name: variant.name.clone(),
                fields: variant.fields.clone(),
                is_gone: false,
            })
            .collect();
        for name in view.designed_states() {
            if !variants.iter().any(|variant| variant.name == name) {
                self.states.push(ViewState {
                    name,
                    fields: Vec::new(),
                    // Without the code it is not known.
                    is_gone: found.is_some(),
                });
            }
        }
    }
}

/// Something was put in this path. In what changes with the state it is only of the one where it
/// was put, and out of there it is in all. What only changed its order stays in the same ones.
/// Returns its path, because a text goes in an element to be of a state.
pub(super) fn settle(
    catalog: &mut Catalog,
    path: Path,
    state: Option<&str>,
    is_reordered: bool,
) -> Option<Path> {
    let (&root, inner) = path.split_first()?;
    let component = catalog.components.get_mut(root)?;
    let container = component.node(inner.split_last()?.1)?;
    let state = state.filter(|_| root == 0 && container.by_state);
    let content = component.content_mut(inner)?;
    let is_shared = !matches!(content, Content::Node(node) if node.state().is_some());
    if is_shared && (is_reordered || state.is_none()) {
        return Some(path);
    }
    let is_text = !matches!(content, Content::Node(_));
    content.wrap().set_state(state);
    Some(if is_text {
        [&path[..], &[0]].concat()
    } else {
        path
    })
}
