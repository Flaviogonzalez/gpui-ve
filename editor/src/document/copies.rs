//! Components and their copies. A copy only says what is different in it, so the rest changes with
//! the component.

use gpui_ve::{
    Catalog, Component, Condition, Content, Destination, Direction, Input, Kind, Layout, Node,
    Spot, Type,
};

use super::{Document, Installed, Path, free_name, keep_size, put};
use crate::data;
use crate::property::Property;

impl Document {
    /// How many copies there are of a component that is around the view.
    pub fn copies(&self, root: usize) -> usize {
        let component = self.components().get(root);
        component.map_or(0, |component| self.catalog.uses(&component.name))
    }

    /// The component that a node is a copy of.
    pub fn original(&self, node: &Node) -> Option<usize> {
        let mut components = self.components().iter();
        components.position(|component| component.name == node.element)
    }

    pub fn set_installed(&mut self, components: Vec<Component>) {
        self.installed.set(components);
    }

    /// All that the project has of its catalogs.
    pub(crate) fn catalogs(&self) -> &Installed {
        &self.installed
    }

    pub(crate) fn catalogs_mut(&mut self) -> &mut Installed {
        &mut self.installed
    }

    /// The component of the project that a node uses, if it is not one of the view.
    pub fn installed(&self, node: &Node) -> Option<&Component> {
        if self.original(node).is_some() {
            return None;
        }
        self.installed.find(&node.element)
    }

    /// Puts a component of the project in the selected `div`, or in the nearest one that takes it.
    /// With nothing selected, it goes in the view.
    pub fn use_installed(&mut self, name: &str) -> Result<(), String> {
        if self.catalog.component(name).is_some() {
            return Err(format!("There is already a {name} in this view"));
        }
        if self.installed.find(name).is_none() {
            return Err(format!("There is no {name} in the project"));
        }
        let selected = self.selected().unwrap_or(&[0]);
        let mut ends = (1..=selected.len()).rev().map(|end| &selected[..end]);
        let container = ends.find(|path| self.node(path).is_some_and(Node::takes_more));
        let container = container.ok_or("All of it is locked")?.to_vec();
        let to = Destination {
            index: self.node(&container).map_or(0, |it| it.children().len()),
            container,
            place: None,
        };
        let node = Node {
            element: name.to_owned(),
            ..Node::default()
        };
        let is_in = self.insert(Content::Node(Box::new(node)), to);
        is_in.then_some(()).ok_or(format!("{name} can't go there"))
    }

    /// With all that it takes from the components it is a copy of.
    pub(crate) fn whole(&self, node: &Node) -> Node {
        let mut whole = node.clone();
        while let Some(detached) = self.catalog.detached(&whole) {
            whole = detached;
        }
        whole
    }

    /// Whether this can go in this container. Nothing can be in a copy of itself.
    pub(crate) fn fits(&self, path: &[usize], container: &[usize]) -> bool {
        let Some(owner) = container.first().and_then(|it| self.components().get(*it)) else {
            return true;
        };
        let is_in = |name: &str| name == owner.name || self.catalog.is_made_of(name, &owner.name);
        match path {
            [root] if self.copies(*root) > 0 => !is_in(&self.components()[*root].name),
            _ => {
                let nodes = self.node(path).map(Node::all).unwrap_or_default();
                !nodes.iter().any(|node| is_in(&node.element))
            }
        }
    }

    /// Why what is selected can't be made a component, if it can't.
    pub fn why_not_component(&self) -> Option<&'static str> {
        let mut body = self.selected_node()?.clone();
        data::take(&mut body);
        body.conditions.clear();
        why_not(&body)
    }

    /// Makes a component of the selected `div`, and leaves a copy in its place. What it has from
    /// where it is, such as its place and the data it uses, is of the copy.
    pub fn make_component(&mut self, at: Spot, size: [f32; 2]) -> bool {
        let selected = self.selected.clone().filter(|path| path.len() > 1);
        let Some(selected) = selected.filter(|_| self.why_not_component().is_none()) else {
            return false;
        };
        let is_hugging = self.is_hugging(&selected);
        self.change(|catalog| {
            let name = free_name(catalog, "Component");
            let (root, inner) = selected.split_first()?;
            let node = catalog.components.get_mut(*root)?.node_mut(inner)?;
            if node.element != "div" {
                return None;
            }
            let mut body = std::mem::take(node);
            *node = Node {
                element: name.clone(),
                conditions: std::mem::take(&mut body.conditions),
                place: body.place.take(),
                style: data::take(&mut body),
                ..Node::default()
            };
            let like = body.clone();
            for property in keep_size(&mut body, &like, is_hugging, size)? {
                let said = property.read_node(&like).unwrap_or("auto".into());
                property.write_node(node, &said)?;
            }
            catalog.components.push(component(name, at, body));
            Some(Some(selected))
        })
    }

    /// Puts a copy of the selected component in the view, after what there is.
    pub fn use_component(&mut self) -> bool {
        let Some(&[root]) = self.selected().filter(|path| *path != [0]) else {
            return false;
        };
        if self.is_locked(&[0]) {
            return false;
        }
        let to = Destination {
            container: vec![0],
            index: self.node(&[0]).map_or(0, |view| view.children().len()),
            place: None,
        };
        let state = self.state_name();
        self.change(|catalog| {
            let content = copy(catalog.components.get(root)?);
            put(catalog, content, to, state.as_deref()).map(Some)
        })
    }

    /// The selected copy stays as it is, and no longer changes with its component.
    pub fn detach(&mut self) -> bool {
        let Some(selected) = self.selected.clone() else {
            return false;
        };
        self.change(|catalog| {
            let (root, inner) = selected.split_first()?;
            let node = catalog.components.get(*root)?.node(inner)?;
            let detached = catalog.detached(node)?;
            *catalog.components.get_mut(*root)?.node_mut(inner)? = detached;
            Some(Some(selected))
        })
    }

    /// The component that the selected node is a copy of, and one of its texts, by its position.
    fn text_of_copy(&self, index: usize) -> Option<(&Component, &str)> {
        let node = self.selected_node()?;
        let component = match self.original(node) {
            Some(root) => self.components().get(root)?,
            None => self.installed(node)?,
        };
        Some((component, component.texts().get(index)?))
    }

    /// What a field shows for what is selected.
    pub(crate) fn read(&self, property: Property) -> Option<String> {
        if let Property::TextOfCopy(index) = property {
            let name = self.text_of_copy(index)?.1;
            return match self.selected_node()?.properties.get(name)? {
                Input::Literal(value) => value.as_str().map(str::to_owned),
                Input::Property(name) => Some(format!("{{{name}}}")),
                Input::Handler(_) => None,
            };
        }
        let (component, path) = self.selected_in()?;
        property.read(component, path)
    }

    /// What it is when a copy doesn't say it.
    pub(crate) fn inherited(&self, property: Property) -> Option<String> {
        let Property::TextOfCopy(index) = property else {
            return None;
        };
        let (component, name) = self.text_of_copy(index)?;
        component.default_text(name).map(str::to_owned)
    }

    /// Changes what is selected with what was written in a field.
    pub(crate) fn write(&mut self, property: Property, text: &str) -> bool {
        let Property::TextOfCopy(index) = property else {
            return self.edit(|component, path| property.write(component, path, text));
        };
        let Some(name) = self.text_of_copy(index).map(|it| it.1.to_owned()) else {
            return false;
        };
        self.edit(|component, path| {
            let given = &mut component.node_mut(path)?.properties;
            if text.is_empty() {
                given.remove(&name);
            } else {
                given.insert(name, Input::Literal(text.into()));
            }
            Some(())
        })
    }

    /// Lets each copy say the selected text of a component, or makes it the same in all of them.
    pub fn set_text_of_copy(&mut self, is_of_copy: bool) -> bool {
        let Some(selected) = self.selected.clone().filter(|path| path[0] != 0) else {
            return false;
        };
        self.change(|catalog| {
            let (root, inner) = selected.split_first()?;
            let component = catalog.components.get_mut(*root)?;
            match (component.content(inner)?.clone(), is_of_copy) {
                (Content::Text(text), true) => {
                    let name = property_name(component, &text);
                    *component.content_mut(inner)? = Content::Property(name.clone());
                    component.properties.push(gpui_ve::Property {
                        name,
                        kind: Kind::Value {
                            ty: Type::Text,
                            required: false,
                            default: Some(text.into()),
                        },
                    });
                }
                (Content::Property(name), false) => {
                    let text = component.default_text(&name)?.to_owned();
                    *component.content_mut(inner)? = Content::Text(text);
                }
                _ => {}
            }
            Some(Some(selected))
        })
    }

    /// Whether something else can't be put here.
    pub fn is_locked(&self, container: &[usize]) -> bool {
        self.node(container).is_some_and(|node| node.locked)
    }

    /// Locks or unlocks a `div`, without selecting it.
    pub fn toggle_lock(&mut self, path: &[usize]) -> bool {
        let selected = self.selected.clone();
        self.change(|catalog| {
            let (root, inner) = path.split_first()?;
            let node = catalog.components.get_mut(*root)?.node_mut(inner)?;
            node.locked = !node.locked;
            Some(selected)
        })
    }

    /// Selects the component that the selected node is a copy of.
    pub fn select_original(&mut self) {
        if let Some(root) = self.selected_node().and_then(|node| self.original(node)) {
            self.select(Some(Path::from([root])));
        }
    }

    /// Its width is the one of what is in it, and not the one of its container.
    pub(super) fn is_hugging(&self, path: &[usize]) -> bool {
        path.split_last().is_some_and(|(_, container)| {
            matches!(
                self.node(container).and_then(|node| node.layout.as_ref()),
                Some(Layout::Flex(flex))
                    if matches!(flex.direction, Direction::Row | Direction::RowReverse)
            )
        })
    }
}

/// A name in Rust for a text, from its first words. It is not one that the component has.
fn property_name(component: &Component, text: &str) -> String {
    let words = text.split(|c: char| !c.is_ascii_alphanumeric());
    let words = words.filter(|word| !word.is_empty()).take(3);
    let name = words.collect::<Vec<_>>().join("_").to_lowercase();
    let name = match name.chars().next() {
        Some(first) if first.is_ascii_alphabetic() && !is_keyword(&name) => name,
        _ => format!("text_{name}").trim_end_matches('_').to_owned(),
    };
    let names = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name}_{n}")));
    let mut free = names.filter(|name| component.property(name).is_none());
    free.next().expect("there is always another number")
}

/// One word that can't be a name in Rust.
fn is_keyword(name: &str) -> bool {
    const KEYWORDS: &str = "as async await break const continue crate dyn else enum extern false \
        fn for if impl in let loop match mod move mut pub ref return self static struct super \
        trait true type unsafe use where while abstract become box do final gen macro override \
        priv try typeof unsized virtual yield";
    KEYWORDS.split_whitespace().any(|keyword| keyword == name)
}

/// The texts that a component showed and doesn't any more, because what showed them is gone. Its
/// copies don't say them either.
pub(super) fn forget_texts(before: &Catalog, now: &mut Catalog) {
    let mut gone = Vec::new();
    for component in now.components.iter().skip(1) {
        let Some(old) = before.component(&component.name) else {
            continue;
        };
        let names = component.texts().into_iter();
        let names = names.filter(|name| old.shows(name) && !component.shows(name));
        gone.extend(names.map(|name| (component.name.clone(), name.to_owned())));
    }
    for (component, name) in gone {
        now.remove_property(&component, &name);
    }
}

/// What goes in a view to use a component.
pub(super) fn copy(component: &Component) -> Content {
    Content::Node(Box::new(Node {
        element: component.name.clone(),
        ..Node::default()
    }))
}

/// Around the view.
pub(super) fn component(name: String, at: Spot, body: Node) -> Component {
    Component {
        name,
        description: String::new(),
        properties: Vec::new(),
        screen: None,
        at: Some(at),
        states: None,
        commands: Vec::new(),
        code: None,
        body: Some(body),
    }
}

/// A component doesn't know the state of the view that uses it, nor its properties.
fn why_not(body: &Node) -> Option<&'static str> {
    body.all().into_iter().find_map(|node| {
        let is_of_view =
            |content: &Content| matches!(content, Content::Property(_) | Content::Slot(_));
        let has_data = |content: &Content| matches!(content, Content::Data(_));
        if node.by_state
            || node
                .conditions
                .iter()
                .any(|it| matches!(it, Condition::State(_)))
        {
            Some("What is in it changes with the state of the view.")
        } else if !data::used(node).is_empty() || node.children().iter().any(has_data) {
            Some("What is in it uses data of the state of the view.")
        } else if node.children().iter().any(is_of_view) {
            Some("What is in it uses the properties of what it is in.")
        } else {
            None
        }
    })
}
