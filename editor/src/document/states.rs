//! The states of the view. The user's code says which ones there are: it is read, and never written.

use std::path::{Path as FilePath, PathBuf};

use gpui_ve::{
    Catalog, CodeStates, Component, Content, DataType, Node, StateType, UserCode, Variant,
};

use super::{Document, Path};
use crate::data::used;

/// The code that has the states, as it was last read.
#[derive(Default)]
pub(super) struct Code {
    /// The file, as the view says it.
    file: String,
    /// All that was read of the crate it is in.
    user: UserCode,
    found: CodeStates,
    /// Why it could not be read.
    read_error: Option<String>,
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
    /// As it is in the code. Nothing when it is not there, or it can't be read.
    pub variant: Option<Variant>,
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
        &self.code.found.types
    }

    /// Why the states could not be read.
    pub fn state_error(&self) -> Option<&str> {
        let unknown = self.code.found.unknown.as_deref();
        self.code.error.as_deref().or(unknown)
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

    /// The data that can be used as this in this path.
    pub fn data(&self, path: &[usize], ty: DataType) -> Vec<String> {
        let state = self.state_of(path);
        let mut states = self.states().iter();
        let state = states.find(|it| Some(&it.name[..]) == state);
        let variant = state.and_then(|state| state.variant.as_ref());
        variant.map_or_else(Vec::new, |variant| variant.data(ty))
    }

    /// Why this data can't be used in this path, if it can't.
    pub(crate) fn why_lost(&self, path: &[usize], data: &str, ty: DataType) -> Option<String> {
        let Some(name) = self.state_of(path) else {
            return Some(format!(
                "{data} is only there in a state, and this is in all"
            ));
        };
        let state = self.states().iter().find(|state| state.name == name)?;
        // Without the code it is not known.
        state.variant.as_ref()?;
        if self.code.found.unknown.is_some() {
            return None;
        }
        let is_there = self.data(path, ty).iter().any(|it| it == data);
        (!is_there).then(|| format!("There is no {} {data} in {name}", ty.name()))
    }

    /// The first data that what is in this path uses and is not there.
    pub fn data_error(&self, path: &[usize]) -> Option<String> {
        let mut used = self.used(path).into_iter();
        used.find_map(|(data, ty)| self.why_lost(path, &data, ty))
    }

    fn used(&self, path: &[usize]) -> Vec<(String, DataType)> {
        if let Some(node) = self.node(path) {
            return used(node);
        }
        let Some((index, inner)) = path.split_first() else {
            return Vec::new();
        };
        let component = self.components().get(*index);
        match component.and_then(|component| component.content(inner)) {
            Some(Content::Data(data)) => vec![(data.clone(), DataType::Text)],
            _ => Vec::new(),
        }
    }

    /// The data that is not there, with the path of what uses it.
    pub(crate) fn lost_data(&self) -> Vec<(Path, String)> {
        fn add(node: &Node, path: Path, paths: &mut Vec<Path>) {
            for (index, content) in node.children().iter().enumerate() {
                let path = [&path[..], &[index]].concat();
                match content {
                    Content::Node(node) => add(node, path, paths),
                    _ => paths.push(path),
                }
            }
            paths.push(path);
        }
        let mut paths = Vec::new();
        for (root, component) in self.components().iter().enumerate() {
            if let Some(body) = &component.body {
                add(body, vec![root], &mut paths);
            }
        }
        let mut lost = Vec::new();
        for path in paths {
            for (data, ty) in self.used(&path) {
                if self.why_lost(&path, &data, ty).is_some() {
                    lost.push((path.clone(), data));
                }
            }
        }
        lost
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
        let states = self.component().states.as_ref();
        let file = states.map_or(String::new(), |states| states.file.clone());
        let mut user = std::mem::take(&mut self.code.user);
        let (found, read_error) = match self.read_code(&mut user) {
            Ok(found) => (found, None),
            // It can be half written, so what it said the last time is still there.
            Err(error) if file == self.code.file => (self.code.found.clone(), Some(error)),
            Err(error) => (CodeStates::default(), Some(error)),
        };
        self.set_code(Code {
            file,
            user,
            found,
            read_error,
            ..Code::default()
        })
    }

    /// The view changed, and the code is as it was read unless it is of another file now.
    pub(super) fn update_states(&mut self) {
        let states = self.component().states.as_ref();
        if states.map_or("", |states| &states.file) != self.code.file {
            self.refresh();
            return;
        }
        let code = &mut self.code;
        let code = Code {
            file: code.file.clone(),
            user: std::mem::take(&mut code.user),
            found: code.found.clone(),
            read_error: code.read_error.clone(),
            ..Code::default()
        };
        self.set_code(code);
    }

    /// True when something is not as it was.
    fn set_code(&mut self, mut code: Code) -> bool {
        code.error = code.read_error.clone();
        code.active = self.code.active.take();
        code.find_states(&self.catalog.components[0]);
        let is_same = code.found == self.code.found
            && code.error == self.code.error
            && code.states == self.code.states;
        self.code = code;
        let selected = self.selected.as_deref().unwrap_or_default();
        if self.is_hidden(selected) {
            self.follow_selected();
        }
        !is_same
    }

    fn read_code(&self, user: &mut UserCode) -> Result<CodeStates, String> {
        let Some(states) = &self.component().states else {
            return Ok(CodeStates::default());
        };
        let file = self.find(FilePath::new(&states.file));
        let file = file.ok_or_else(|| format!("There is no {}", states.file))?;
        user.states(&file)
            .map_err(|error| format!("{} {error}", states.file))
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
        let found = self.found.types.iter().find(|ty| ty.name == chosen.name);
        if found.is_none() && self.error.is_none() {
            let message = format!("There is no `{}` in {}", chosen.name, chosen.file);
            self.error = Some(message);
        }
        let variants = found.map_or(&[][..], |found| &found.variants);
        self.states = variants
            .iter()
            .map(|variant| ViewState {
                name: variant.name.clone(),
                variant: Some(variant.clone()),
                is_gone: false,
            })
            .collect();
        for name in view.designed_states() {
            if !variants.iter().any(|variant| variant.name == name) {
                self.states.push(ViewState {
                    name,
                    variant: None,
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
