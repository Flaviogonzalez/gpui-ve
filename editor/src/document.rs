//! What is being edited. It doesn't know how it is shown.

use std::collections::BTreeMap;
use std::path::{Path as FilePath, PathBuf};
use std::{fs, io};

use gpui_ve::{Catalog, Component, Destination, Node};

/// The position of a node in each of its containers, from the root, whose path is empty.
pub type Path = Vec<usize>;

pub struct Document {
    component: Component,
    file: Option<PathBuf>,
    /// As it is in its file.
    saved: String,
    is_changed: bool,
    selected: Option<Path>,
    undo: Vec<Moment>,
    redo: Vec<Moment>,
}

/// How it was before or after a change.
struct Moment {
    component: Component,
    selected: Option<Path>,
}

impl Document {
    pub fn new(component: Component) -> Self {
        Self {
            saved: written(&component),
            component,
            file: None,
            is_changed: false,
            selected: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// The file where it is saved.
    pub fn with_file(mut self, file: impl Into<PathBuf>) -> Self {
        self.file = Some(file.into());
        self
    }

    /// Reads a view and checks it, so what is wrong is said before drawing it.
    pub fn open(file: impl Into<PathBuf>) -> Result<Self, String> {
        let file = file.into();
        let json = fs::read_to_string(&file).map_err(|error| error.to_string())?;
        let component: Component =
            serde_json::from_str(&json).map_err(|error| error.to_string())?;
        if component.body.is_none() {
            return Err("it has no body, so there is nothing to draw".into());
        }
        let problems = problems(&component);
        if problems.is_empty() {
            Ok(Self::new(component).with_file(file))
        } else {
            Err(problems.join("\n  "))
        }
    }

    pub fn component(&self) -> &Component {
        &self.component
    }

    pub fn file(&self) -> Option<&FilePath> {
        self.file.as_deref()
    }

    /// Whether it is different from what is in its file.
    pub fn is_changed(&self) -> bool {
        self.is_changed
    }

    pub fn selected(&self) -> Option<&[usize]> {
        self.selected.as_deref()
    }

    pub fn selected_node(&self) -> Option<&Node> {
        self.component.node(self.selected()?)
    }

    /// What decides where the selected node goes. The root has none.
    pub fn container(&self) -> Option<&[usize]> {
        Some(self.selected()?.split_last()?.1)
    }

    pub fn select(&mut self, path: Option<Path>) {
        self.selected = path;
    }

    /// From the root there is nowhere to go, so nothing is selected.
    pub fn select_container(&mut self) {
        self.selected = self.container().map(<[usize]>::to_vec);
    }

    /// Changes the component, given the path of the selected node. Nothing changes when it can't
    /// be done or what comes out is wrong, and then it returns false.
    pub fn edit(&mut self, change: impl FnOnce(&mut Component, &[usize]) -> Option<()>) -> bool {
        let Some(path) = self.selected.clone() else {
            return false;
        };
        self.change(|component| {
            change(component, &path)?;
            Some(path)
        })
    }

    /// Moves a node and selects it. Nothing changes when it can't go there.
    pub fn move_node(&mut self, from: &[usize], to: Destination) {
        self.change(|component| component.move_node(from, to));
    }

    /// The change returns what is selected after it.
    fn change(&mut self, change: impl FnOnce(&mut Component) -> Option<Path>) -> bool {
        let mut component = self.component.clone();
        let Some(selected) = change(&mut component) else {
            return false;
        };
        if written(&component) == written(&self.component) {
            return true;
        }
        if !problems(&component).is_empty() {
            return false;
        }
        let before = self.replace(component, Some(selected));
        self.undo.push(before);
        self.redo.clear();
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(moment) = self.undo.pop() {
            let after = self.replace(moment.component, moment.selected);
            self.redo.push(after);
        }
    }

    pub fn redo(&mut self) {
        if let Some(moment) = self.redo.pop() {
            let before = self.replace(moment.component, moment.selected);
            self.undo.push(before);
        }
    }

    /// Returns how it was.
    fn replace(&mut self, component: Component, selected: Option<Path>) -> Moment {
        self.is_changed = written(&component) != self.saved;
        Moment {
            component: std::mem::replace(&mut self.component, component),
            selected: std::mem::replace(&mut self.selected, selected),
        }
    }

    /// Writes it to its file. The old one is there until the new one is complete.
    pub fn save(&mut self) -> io::Result<()> {
        let Some(file) = &self.file else {
            return Err(io::Error::other("it has no file"));
        };
        let mut name = file.file_name().unwrap_or_default().to_owned();
        name.push(".new");
        let new = file.with_file_name(name);
        fs::write(&new, written(&self.component))?;
        fs::rename(new, file)?;
        self.saved = written(&self.component);
        self.is_changed = false;
        Ok(())
    }
}

/// As it goes in a file.
fn written(component: &Component) -> String {
    let json = serde_json::to_string_pretty(component).expect("a component is always JSON");
    json + "\n"
}

fn problems(component: &Component) -> Vec<String> {
    let catalog = Catalog {
        name: component.name.clone(),
        version: String::new(),
        imports: Vec::new(),
        theme: BTreeMap::new(),
        components: vec![component.clone()],
    };
    let problems = catalog.check();
    problems
        .into_iter()
        .map(|problem| problem.message)
        .collect()
}
