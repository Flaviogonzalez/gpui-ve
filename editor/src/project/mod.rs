//! The user's project: a package of Cargo, with the views that are made in the editor, its code
//! and the catalogs it takes components from. It knows nothing about the window.

mod painter;
mod registry;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fs, io};

use gpui_ve::{Component, Node};

pub use painter::Painter;
pub use registry::{Failure, Item, Source};

/// Where the views are, in the project.
const VIEWS: &str = "views";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    root: PathBuf,
    name: String,
}

/// What the catalogs of a project have, and what it already took from them.
#[derive(Clone, Debug, Default)]
pub struct Shelf {
    pub sources: Vec<Source>,
    /// The catalog of each item that is installed, by its name.
    pub installed: BTreeMap<String, String>,
    /// The components that are read from the code of the project.
    pub components: Vec<Component>,
    /// What follows their code. There is none without components.
    pub painter: Option<Painter>,
    /// The types of its own code that can say the states of a view, each one with its file, which
    /// is said from the folder of the project.
    pub states: Vec<(String, String)>,
}

impl Project {
    /// The package that has this folder or file.
    pub fn find(from: &Path) -> Result<Self, String> {
        let from = std::path::absolute(from).map_err(|error| error.to_string())?;
        for root in from.ancestors() {
            let Ok(manifest) = fs::read_to_string(root.join("Cargo.toml")) else {
                continue;
            };
            let manifest: toml_edit::DocumentMut = manifest
                .parse()
                .map_err(|error| format!("{}: {error}", root.join("Cargo.toml").display()))?;
            let name = manifest.get("package").and_then(|it| it.get("name"));
            let Some(name) = name.and_then(|name| name.as_str()) else {
                let root = root.display();
                return Err(format!(
                    "{root} is a workspace. Open the folder of one of its packages"
                ));
            };
            return Ok(Self {
                root: root.to_owned(),
                name: name.to_owned(),
            });
        }
        Err(format!(
            "{} has no Cargo.toml, so it is not a project",
            from.display()
        ))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The files of its views, by name.
    pub fn views(&self) -> Vec<PathBuf> {
        let files = fs::read_dir(self.root.join(VIEWS)).into_iter().flatten();
        let files = files.filter_map(|file| Some(file.ok()?.path()));
        let mut views: Vec<_> = files
            .filter(|file| file.extension().is_some_and(|it| it == "json"))
            .collect();
        views.sort();
        views
    }

    /// A name for a new view and its file, which is not there yet.
    pub fn free_view(&self) -> (String, PathBuf) {
        let mut names = (1..).map(|n| match n {
            1 => ("View".to_owned(), "view.json".to_owned()),
            n => (format!("View{n}"), format!("view{n}.json")),
        });
        let free = names.find_map(|(name, file)| {
            let file = self.root.join(VIEWS).join(file);
            (!file.exists()).then_some((name, file))
        });
        free.expect("there is always another number")
    }

    /// What is written in the project, without asking the catalogs.
    pub fn shelf(&self) -> Result<Shelf, String> {
        let sources = registry::sources(&self.root)?;
        let installed = registry::installed(&self.root)?;
        let (components, painter) = self
            .components(&installed)
            .map_err(|error| format!("The components can't be read: {error}"))?;
        Ok(Shelf {
            states: self.states(&installed),
            sources,
            installed,
            components,
            painter,
        })
    }

    /// When the files that say what it has of its catalogs changed, and then the code of what it
    /// has of them.
    pub fn stamp(&self) -> [Option<SystemTime>; 3] {
        let [catalogs, items] = registry::FILES.map(|file| {
            let file = fs::metadata(self.root.join(file)).ok()?;
            file.modified().ok()
        });
        [catalogs, items, self.code_stamp()]
    }

    /// The last change in the folders of its code that are modules.
    fn code_stamp(&self) -> Option<SystemTime> {
        let code = self.root.join("src");
        let start = code.join(format!("{}.rs", registry::START.0));
        let mut last = fs::metadata(start).and_then(|file| file.modified()).ok();
        let entries = fs::read_dir(code).ok()?.flatten().map(|entry| entry.path());
        let mut folders: Vec<_> = entries.filter(|it| it.join("mod.rs").is_file()).collect();
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let Ok(data) = entry.metadata() else { continue };
                if data.is_dir() {
                    folders.push(entry.path());
                } else {
                    last = last.max(data.modified().ok());
                }
            }
        }
        last
    }

    /// What can't be read is left out: it can be half written, and the view can still ask for it.
    fn states(&self, installed: &BTreeMap<String, String>) -> Vec<(String, String)> {
        let code = self.root.join("src");
        let is_installed = |path: &Path| {
            let folder = path.file_name().unwrap_or_default().to_string_lossy();
            let mut ids = installed.keys();
            ids.any(|id| id.split_once('/').is_some_and(|(kind, _)| kind == folder))
        };
        let mut folders = vec![code.clone()];
        let mut states = Vec::new();
        while let Some(folder) = folders.pop() {
            for path in fs::read_dir(&folder).into_iter().flatten() {
                let Ok(path) = path.map(|entry| entry.path()) else {
                    continue;
                };
                if path.is_dir() {
                    if folder != code || !is_installed(&path) {
                        folders.push(path);
                    }
                    continue;
                }
                if path.extension().is_none_or(|it| it != "rs") {
                    continue;
                }
                let text = fs::read_to_string(&path).unwrap_or_default();
                let file = path.strip_prefix(&self.root).unwrap_or(&path);
                let file = file.to_string_lossy().replace('\\', "/");
                let types = gpui_ve::state_types(&text).unwrap_or_default();
                states.extend(types.into_iter().map(|ty| (file.clone(), ty.name)));
            }
        }
        states.sort();
        states
    }

    /// The components that came from a catalog or were written by hand next to them, as the code of
    /// the project has them now.
    fn components(
        &self,
        installed: &BTreeMap<String, String>,
    ) -> io::Result<(Vec<Component>, Option<Painter>)> {
        let kinds = installed.keys().filter_map(|id| id.split_once('/'));
        let mut kinds: Vec<_> = kinds.map(|(kind, _)| kind).collect();
        kinds.dedup();
        kinds.retain(main_kind(&kinds.clone()));
        if !kinds.contains(&registry::COMPONENTS) {
            kinds.push(registry::COMPONENTS);
        }
        let code = self.root.join("src");
        kinds.retain(|kind| code.join(kind).join("mod.rs").is_file());
        if kinds.is_empty() {
            return Ok((Vec::new(), None));
        }
        let kinds = kinds.into_iter().map(str::to_owned).collect();
        let (components, painter) = Painter::open(code, kinds)?;
        Ok((components, Some(painter)))
    }

    /// Everything the catalogs of the project have. It can take a while, because they can be in
    /// another computer.
    pub fn items(&self) -> Result<Vec<Item>, Failure> {
        registry::items(&self.root)
    }

    /// Adds a catalog to the project, without taking anything from it. When it can't be read, the
    /// project stays as it was.
    pub fn add_catalog(&self, address: &str) -> Result<Vec<Item>, Failure> {
        registry::add_catalog(&self.root, address)
    }

    /// Copies an item, and what it needs, to the code of the project.
    pub fn install(&self, item: &Item) -> Result<(), Failure> {
        registry::install(&self.root, item)
    }
}

/// What a view uses. When there is a kind for the components, the others, such as the ones that
/// have the behavior without styles, are what they are made of.
pub(crate) fn main_kind(kinds: &[&str]) -> impl Fn(&&str) -> bool + use<> {
    let has_components = kinds.contains(&registry::COMPONENTS);
    move |kind| !has_components || *kind == registry::COMPONENTS
}

/// The item that a component of the project came from: the one with the path of its module.
pub fn item_of(component: &Component) -> Option<String> {
    let imports = &component.code.as_ref()?.imports;
    let mut modules = imports.iter().filter_map(|import| {
        let (module, name) = import.strip_prefix("crate::")?.rsplit_once("::")?;
        (name == component.name).then_some(module)
    });
    Some(modules.next()?.replace("::", "/"))
}

/// A view with nothing in it.
pub fn empty_view(name: &str) -> Component {
    use gpui_ve::{Direction, Flex, Layout, Method, StyleRule, StyleValue};
    let color = [("bg".to_owned(), StyleValue::Color("#ffffff".into()))];
    Component {
        name: name.into(),
        description: String::new(),
        properties: Vec::new(),
        screen: None,
        at: None,
        states: None,
        commands: Vec::new(),
        code: None,
        body: Some(Node {
            element: "div".into(),
            layout: Some(Layout::Flex(Flex {
                direction: Direction::Column,
                ..Flex::default()
            })),
            style: vec![StyleRule {
                conditions: Vec::new(),
                apply: vec![
                    Method::Plain("size_full".into()),
                    Method::With(color.into()),
                ],
            }],
            ..Node::default()
        }),
    }
}
