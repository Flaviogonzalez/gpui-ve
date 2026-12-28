//! What is being edited. It doesn't know how it is shown.

mod copies;
mod installed;
mod states;

use std::path::{Path as FilePath, PathBuf};
use std::{fs, io};

use gpui_ve::{Catalog, Component, Content, Destination, Length, Node, Place, Spot};

use crate::project::{Project, empty_view};
use crate::property::Property;
use copies::{component, copy, forget_texts};
use states::{Code, settle};

pub(crate) use installed::{Given, Installed, Wanted};
pub use states::ViewState;

/// Which component of the file, and then the position in each of the containers of its body. The
/// first component is the view, so its root is `[0]`. The canvas, where the components are, is the
/// empty one.
pub type Path = Vec<usize>;

pub struct Document {
    /// The view is the first component. The others are around it in the canvas.
    catalog: Catalog,
    /// The components of the project that come from a catalog. They are not in the file.
    installed: Installed,
    file: Option<PathBuf>,
    /// As it is in its file.
    saved: String,
    is_changed: bool,
    code: Code,
    selected: Option<Path>,
    undo: Vec<Moment>,
    redo: Vec<Moment>,
}

/// How it was before or after a change.
struct Moment {
    catalog: Catalog,
    selected: Option<Path>,
}

impl Document {
    pub fn new(view: Component) -> Self {
        Self::of(Catalog {
            name: view.name.clone(),
            version: String::new(),
            imports: Vec::new(),
            theme: Default::default(),
            components: vec![view],
        })
    }

    fn of(catalog: Catalog) -> Self {
        let mut document = Self {
            saved: written(&catalog),
            catalog,
            installed: Installed::default(),
            file: None,
            is_changed: false,
            code: Code::default(),
            selected: None,
            undo: Vec::new(),
            redo: Vec::new(),
        };
        document.refresh();
        document
    }

    /// The file where it is saved.
    pub fn with_file(mut self, file: impl Into<PathBuf>) -> Self {
        self.file = Some(file.into());
        self.refresh();
        self
    }

    /// A view, or the first one of the project that is in a folder.
    pub fn open_any(path: &FilePath) -> Result<Self, String> {
        if !path.is_dir() {
            return Self::open(path);
        }
        let project = Project::find(path)?;
        let mut error = None;
        for view in project.views() {
            match Self::open(&view) {
                Ok(document) => return Ok(document),
                Err(found) => error = error.or(Some(format!("{}: {found}", view.display()))),
            }
        }
        error.map_or_else(|| Ok(Self::new_in(&project)), Err)
    }

    /// A new view of a project. Its file is written when it is saved.
    pub fn new_in(project: &Project) -> Self {
        let (name, file) = project.free_view();
        Self::new(empty_view(&name)).with_file(file)
    }

    /// Reads a view and checks it, so what is wrong is said before drawing it. The file has a
    /// catalog, or only the view.
    pub fn open(file: impl Into<PathBuf>) -> Result<Self, String> {
        let file = file.into();
        let json = fs::read_to_string(&file).map_err(|error| error.to_string())?;
        let json: serde_json::Value =
            serde_json::from_str(&json).map_err(|error| error.to_string())?;
        let document = if json.get("components").is_some() {
            serde_json::from_value(json).map(Self::of)
        } else {
            serde_json::from_value(json).map(Self::new)
        };
        let document = document.map_err(|error| error.to_string())?;
        if document.catalog.components.is_empty() {
            return Err("it has no components, so there is nothing to draw".into());
        }
        if let Some(opaque) = document.components().iter().find(|c| c.body.is_none()) {
            let name = &opaque.name;
            return Err(format!("`{name}` has no body, so there is nothing to draw"));
        }
        // What it uses of the project is not known yet.
        let problems = document.catalog.check_with(&[]);
        if problems.is_empty() {
            Ok(document.with_file(file))
        } else {
            let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
            Err(problems.join("\n  "))
        }
    }

    /// The view.
    pub fn component(&self) -> &Component {
        &self.catalog.components[0]
    }

    /// The view, and what is around it.
    pub fn components(&self) -> &[Component] {
        &self.catalog.components
    }

    pub fn node(&self, path: &[usize]) -> Option<&Node> {
        let (index, path) = path.split_first()?;
        self.components().get(*index)?.node(path)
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

    /// The component that has what is selected, and the path in its body.
    pub fn selected_in(&self) -> Option<(&Component, &[usize])> {
        let (index, path) = self.selected()?.split_first()?;
        Some((self.components().get(*index)?, path))
    }

    pub fn selected_node(&self) -> Option<&Node> {
        self.node(self.selected()?)
    }

    /// What decides where the selected node goes. A root has the canvas.
    pub fn container(&self) -> Option<&[usize]> {
        Some(self.selected()?.split_last()?.1)
    }

    pub fn select(&mut self, path: Option<Path>) {
        self.selected = path;
        self.follow_selected();
    }

    /// From a root there is nowhere to go, so nothing is selected.
    pub fn select_container(&mut self) {
        let container = self.container().filter(|path| !path.is_empty());
        self.selected = container.map(<[usize]>::to_vec);
    }

    /// Changes the component of what is selected, given the path in its body. Nothing changes when
    /// it can't be done or what comes out is wrong, and then it returns false.
    pub fn edit(&mut self, change: impl FnOnce(&mut Component, &[usize]) -> Option<()>) -> bool {
        let Some(selected) = self.selected.clone() else {
            return false;
        };
        self.change(|catalog| {
            let (index, path) = selected.split_first()?;
            let component = catalog.components.get_mut(*index)?;
            let old = component.name.clone();
            change(component, path)?;
            let new = component.name.clone();
            if new != old {
                // What uses another one with this name would be a copy of this.
                if catalog.uses(&new) > 0 {
                    return None;
                }
                catalog.rename(&old, &new);
            }
            Some(Some(selected))
        })
    }

    /// Moves a node or a text and selects it. In the canvas, its place is from the corner of the
    /// view. A component that has copies stays in the canvas, and what goes in is one more. Nothing
    /// changes when it can't go there.
    pub fn move_node(&mut self, from: &[usize], mut to: Destination) -> bool {
        let state = self.state_name();
        let is_reordered = from.split_last().is_some_and(|it| it.1 == to.container);
        if !is_reordered && self.is_locked(&to.container) {
            return false;
        }
        self.change(|catalog| {
            let (&root, inner) = from.split_first()?;
            if to.container.first() == Some(&root) {
                to.container.remove(0);
                let moved = catalog.components.get_mut(root)?.move_node(inner, to)?;
                let moved = [vec![root], moved].concat();
                return settle(catalog, moved, state.as_deref(), is_reordered).map(Some);
            }
            if inner.is_empty() && to.container.is_empty() {
                catalog.components.get_mut(root)?.at = Some(spot(&to)?);
                return Some(Some(vec![root]));
            }
            let used = catalog.components.get(root).filter(|_| inner.is_empty());
            let used = used.filter(|used| root != 0 && catalog.uses(&used.name) > 0);
            if let Some(content) = used.map(copy) {
                return put(catalog, content, to, state.as_deref()).map(Some);
            }
            let content = take(catalog, from)?;
            // The ones after a component that is not there any more are one position before.
            if inner.is_empty() && to.container.first().is_some_and(|other| *other > root) {
                to.container[0] -= 1;
            }
            put(catalog, content, to, state.as_deref()).map(Some)
        })
    }

    /// Takes something out to the canvas. What had its size from its container keeps the one it
    /// has now.
    pub fn take_out(&mut self, from: &[usize], to: Destination, size: [f32; 2]) -> bool {
        let is_hugging = self.is_hugging(from);
        let whole = self.node(from).map(|node| self.whole(node));
        self.change(|catalog| {
            let mut content = take(catalog, from)?;
            if let Content::Node(node) = &mut content {
                keep_size(node, &whole?, is_hugging, size)?;
            }
            put(catalog, content, to, None).map(Some)
        })
    }

    /// Adds something new and selects it.
    pub fn insert(&mut self, content: Content, to: Destination) -> bool {
        if self.is_locked(&to.container) {
            return false;
        }
        let state = self.state_name();
        self.change(|catalog| put(catalog, content, to, state.as_deref()).map(Some))
    }

    /// Takes out what is selected. The view can't be. The copies of a component stay as they are,
    /// each one on its own.
    pub fn delete(&mut self) -> bool {
        let Some(selected) = self.selected.clone().filter(|path| path[..] != [0]) else {
            return false;
        };
        self.change(|catalog| {
            if let [root] = selected[..] {
                let name = catalog.components.get(root)?.name.clone();
                catalog.detach_all(&name)?;
            }
            take(catalog, &selected)?;
            let container = &selected[..selected.len() - 1];
            Some((!container.is_empty()).then(|| container.to_vec()))
        })
    }

    /// Another one like what is selected, after it.
    pub fn duplicate(&mut self) -> bool {
        let Some(selected) = self.selected.clone().filter(|path| path[..] != [0]) else {
            return false;
        };
        if self.is_locked(&selected[..selected.len() - 1]) {
            return false;
        }
        self.change(|catalog| {
            let (index, container) = selected.split_last()?;
            if container.is_empty() {
                let mut copy = catalog.components.get(*index)?.clone();
                let at = copy.at.unwrap_or_default();
                copy.name = free_name(catalog, &copy.name);
                copy.at = Some(Spot {
                    x: at.x + 24,
                    y: at.y + 24,
                });
                catalog.components.push(copy);
                return Some(Some(vec![catalog.components.len() - 1]));
            }
            let component = catalog.components.get(selected[0])?;
            let content = component.content(&selected[1..])?.clone();
            let place = match &content {
                Content::Node(node) => match node.place.clone() {
                    // The same cell is taken.
                    Some(Place::Cell(mut cell)) => {
                        cell.column = None;
                        cell.row = None;
                        (cell != Default::default()).then_some(Place::Cell(cell))
                    }
                    place => place,
                },
                _ => None,
            };
            let to = Destination {
                container: container.to_vec(),
                index: index + 1,
                place,
            };
            // It keeps its state, or that it is in all.
            let root = to.container[0];
            let to = Destination {
                container: to.container[1..].to_vec(),
                ..to
            };
            let copy = catalog.components.get_mut(root)?.insert(content, to)?;
            Some(Some([vec![root], copy].concat()))
        })
    }

    fn state_name(&self) -> Option<String> {
        self.state().map(|state| state.name.clone())
    }

    /// The change returns what is selected after it.
    fn change(&mut self, change: impl FnOnce(&mut Catalog) -> Option<Option<Path>>) -> bool {
        let mut catalog = self.catalog.clone();
        let Some(selected) = change(&mut catalog) else {
            return false;
        };
        forget_texts(&self.catalog, &mut catalog);
        if written(&catalog) == written(&self.catalog) {
            return true;
        }
        // The code of the project can change, so what was already wrong doesn't stop the rest.
        let known = self.catalog.check_with(self.installed.components());
        let problems = catalog.check_with(self.installed.components());
        if problems.iter().any(|problem| !known.contains(problem)) {
            return false;
        }
        let before = self.replace(catalog, selected);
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
            let after = self.replace(moment.catalog, moment.selected);
            self.redo.push(after);
        }
    }

    pub fn redo(&mut self) {
        if let Some(moment) = self.redo.pop() {
            let before = self.replace(moment.catalog, moment.selected);
            self.undo.push(before);
        }
    }

    /// Returns how it was.
    fn replace(&mut self, catalog: Catalog, selected: Option<Path>) -> Moment {
        self.is_changed = written(&catalog) != self.saved;
        let before = Moment {
            catalog: std::mem::replace(&mut self.catalog, catalog),
            selected: std::mem::replace(&mut self.selected, selected),
        };
        self.update_states();
        self.follow_selected();
        before
    }

    /// Writes it to its file. The old one is there until the new one is complete.
    pub fn save(&mut self) -> io::Result<()> {
        let Some(file) = &self.file else {
            return Err(io::Error::other("it has no file"));
        };
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut name = file.file_name().unwrap_or_default().to_owned();
        name.push(".new");
        let new = file.with_file_name(name);
        fs::write(&new, written(&self.catalog))?;
        fs::rename(new, file)?;
        self.saved = written(&self.catalog);
        self.is_changed = false;
        Ok(())
    }
}

/// As it goes in a file.
fn written(catalog: &Catalog) -> String {
    let json = serde_json::to_string_pretty(catalog).expect("a catalog is always JSON");
    json + "\n"
}

/// Out of its container, or out of the canvas with its whole component. The view stays. It says
/// its own texts, because where it goes there are not the same properties.
fn take(catalog: &mut Catalog, path: &[usize]) -> Option<Content> {
    match path {
        [] | [0] => None,
        [root] if *root < catalog.components.len() => {
            let component = catalog.components.remove(*root);
            let mut body = component.body.clone()?;
            component.settle(&mut body, &Default::default());
            Some(Content::Node(Box::new(body)))
        }
        [root, inner @ ..] => {
            let component = catalog.components.get_mut(*root)?;
            let mut content = component.remove(inner)?;
            // What asks for something else is refused when all is checked.
            match &mut content {
                Content::Node(node) => component.settle(node, &Default::default()),
                content => component.settle_content(content, &Default::default()),
            };
            Some(content)
        }
    }
}

/// In a container, or in the canvas as a component of its own.
fn put(
    catalog: &mut Catalog,
    content: Content,
    mut to: Destination,
    state: Option<&str>,
) -> Option<Path> {
    if !to.container.is_empty() {
        let root = to.container.remove(0);
        let path = catalog.components.get_mut(root)?.insert(content, to)?;
        return settle(catalog, [vec![root], path].concat(), state, false);
    }
    let at = spot(&to)?;
    let (name, mut body) = match content {
        Content::Node(node) => ("Frame", *node),
        // A component is made of elements.
        content => {
            let slots = [("children".to_owned(), vec![content])].into();
            let element = "div".into();
            let body = Node {
                element,
                slots,
                ..Node::default()
            };
            ("Text", body)
        }
    };
    body.place = None;
    body.set_state(None);
    let name = free_name(catalog, name);
    catalog.components.push(component(name, at, body));
    Some(vec![catalog.components.len() - 1])
}

/// Out of its container, a node keeps the size it had from it. `whole` says all of its style.
/// Returns the sides that had to be written.
fn keep_size(
    node: &mut Node,
    whole: &Node,
    is_hugging: bool,
    size: [f32; 2],
) -> Option<Vec<Property>> {
    let sides = [(Property::Width, !is_hugging), (Property::Height, false)];
    let mut written = Vec::new();
    for ((property, is_filled), now) in sides.into_iter().zip(size) {
        let said = property.read_node(whole);
        let is_auto = matches!(said.as_deref(), None | Some("auto"));
        if is_auto && is_filled || said.is_some_and(|said| said.ends_with('%')) {
            property.write_node(node, &now.ceil().to_string())?;
            written.push(property);
        }
    }
    Some(written)
}

/// The place of something in the canvas.
pub(crate) fn spot(to: &Destination) -> Option<Spot> {
    let Some(Place::Absolute(place)) = &to.place else {
        return None;
    };
    let pixels = |side| match side {
        Some(Length::Px(value)) => Some(value as i32),
        _ => None,
    };
    Some(Spot {
        x: pixels(place.left)?,
        y: pixels(place.top)?,
    })
}

/// This name, or with a number when there is another one.
fn free_name(catalog: &Catalog, name: &str) -> String {
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let names = std::iter::once(base.to_owned()).chain((2..).map(|n| format!("{base}{n}")));
    let is_free = |name: &String| catalog.component(name).is_none() && catalog.uses(name) == 0;
    let mut free = names.filter(is_free);
    free.next().expect("there is always another number")
}
