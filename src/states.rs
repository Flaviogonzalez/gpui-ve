//! The states a view can be in. They are the variants of a type of the user's code: here they are
//! only read, and a body says what is there in each one.

use std::{
    fs, iter,
    path::{Path, PathBuf},
};

use quote::ToTokens;
use serde::{Deserialize, Serialize};
use syn::{GenericArgument, Item, PathArguments, Type, Visibility};

use crate::{
    Component, Condition, Content, Node,
    read::{
        files::Files,
        snake,
        source::{Name, Source, segments},
    },
};

/// Where the type is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct States {
    /// It is looked for from the folder of the view, and then from each one that has it.
    pub file: String,
    /// The name of the type. Empty while it is not chosen.
    #[serde(default, rename = "type", skip_serializing_if = "String::is_empty")]
    pub name: String,
}

/// A type that says in which state something is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateType {
    pub name: String,
    /// In the order of the code.
    pub variants: Vec<Variant>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    pub name: String,
    /// The data that is there in this state.
    pub fields: Vec<Field>,
}

/// Data that is there in a state, or in other data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// How it is called in the code that uses it. What has no name in a variant is called as its
    /// type: `user` in `Ready(User)`.
    pub name: String,
    /// Its type, as it is written.
    pub ty: String,
    /// What it can be used as, without changing it.
    pub types: Vec<DataType>,
    /// Only the module that has it can use it.
    pub is_private: bool,
    /// What is in it, when its type is a `struct` of the same crate.
    pub fields: Vec<Field>,
}

/// What takes data asks for one of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataType {
    /// What has only one way to be written for a person.
    Text,
    Bool,
    /// An `f32`, which is what GPUI takes.
    Number,
    /// One of the colors of GPUI.
    Color,
}

impl DataType {
    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Bool => "bool",
            Self::Number => "f32",
            Self::Color => "color",
        }
    }
}

impl Variant {
    /// The path of each data that can be used as this, such as `user.name`.
    pub fn data(&self, ty: DataType) -> Vec<String> {
        fn add(fields: &[Field], from: &str, ty: DataType, paths: &mut Vec<String>) {
            for field in fields.iter().filter(|field| !field.is_private) {
                let path = format!("{from}{}", field.name);
                if field.types.contains(&ty) {
                    paths.push(path.clone());
                }
                add(&field.fields, &format!("{path}."), ty, paths);
            }
        }
        let mut paths = Vec::new();
        add(&self.fields, "", ty, &mut paths);
        paths
    }
}

/// The types of a file that have states: each `enum`, and each other name for a `Result` or an
/// `Option`. Only what is in this file is known.
pub fn state_types(code: &str) -> syn::Result<Vec<StateType>> {
    let file = syn::parse_file(code)?;
    let mut source = Source::default();
    source.add(Vec::new(), file.items.clone());
    Ok(types_in(&source, &[], &file.items))
}

/// The code of the user, to read its states each time it changes.
#[derive(Default)]
pub struct UserCode {
    files: Files,
    /// The file that was asked for, and what is there.
    last: Option<(PathBuf, CodeStates)>,
}

/// What a file says about the states, with what is in the rest of its crate.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CodeStates {
    pub types: Vec<StateType>,
    /// A file of the crate that can't be read, and why. Some data can be missing because of it.
    pub unknown: Option<String>,
}

impl UserCode {
    /// The types of `file` that have states. It is cheap when nothing changed. The error says why
    /// this file can't be read, and it goes after its name.
    pub fn states(&mut self, file: &Path) -> Result<CodeStates, String> {
        let file = fs::canonicalize(file).map_err(|error| format!("can't be read: {error}"))?;
        let (module, is_new) = self.files.look(&file);
        if let Some(error) = self.files.error(&file) {
            // It has to be read when it is fixed, even if it is as it was before.
            self.last = None;
            return Err(error.to_owned());
        }
        if let Some((last, states)) = &self.last
            && !is_new
            && *last == file
        {
            return Ok(states.clone());
        }
        let source = self.files.source();
        let unknown = self.files.unknown().map(|(path, error)| {
            // From the folder that has both.
            let mut folders = file.ancestors().skip(1);
            let path = folders.find_map(|folder| path.strip_prefix(folder.parent()?).ok());
            let path = path.unwrap_or(&file).display().to_string();
            format!("{} {error}", path.replace('\\', "/"))
        });
        let states = CodeStates {
            types: types_in(&source, &module, self.files.items(&file)),
            unknown,
        };
        self.last = Some((file, states.clone()));
        Ok(states)
    }
}

/// The types that are in a module, and in the ones that are written in it.
fn types_in(source: &Source, module: &[String], items: &[Item]) -> Vec<StateType> {
    let reader = Reader { source, module };
    let types = items.iter().flat_map(|item| match item {
        Item::Mod(item) => {
            let module = [module, &[item.ident.to_string()]].concat();
            let items = item.content.as_ref().map_or(&[][..], |(_, items)| items);
            types_in(source, &module, items)
        }
        item => reader.state_type(item).into_iter().collect(),
    });
    types.collect()
}

/// Reads types as they are seen in a module.
struct Reader<'a> {
    source: &'a Source,
    module: &'a [String],
}

impl Reader<'_> {
    fn state_type(&self, item: &Item) -> Option<StateType> {
        match item {
            Item::Enum(item) => {
                let variants = item.variants.iter().map(|variant| Variant {
                    name: variant.ident.to_string(),
                    fields: self.data(variant.fields.iter()),
                });
                Some(StateType {
                    name: item.ident.to_string(),
                    variants: variants.collect(),
                })
            }
            Item::Type(item) => Some(StateType {
                name: item.ident.to_string(),
                variants: self.of_std(&item.ty)?,
            }),
            _ => None,
        }
    }

    /// A `Result` of another crate can have its error already said, so only what is seen is there.
    fn of_std(&self, ty: &Type) -> Option<Vec<Variant>> {
        let last = last_segment(ty)?;
        let names = match last.ident.to_string().as_str() {
            "Result" => ["Ok", "Err"],
            "Option" => ["Some", "None"],
            _ => return None,
        };
        let PathArguments::AngleBracketed(arguments) = &last.arguments else {
            return None;
        };
        let mut arguments = arguments.args.iter().filter_map(|argument| match argument {
            GenericArgument::Type(ty) => Some(ty),
            _ => None,
        });
        let variants = names.map(|name| {
            let fields = arguments.next().into_iter();
            let fields = fields.map(|ty| self.field(name_of(ty), ty, false, &mut Vec::new()));
            Variant {
                name: name.into(),
                fields: fields.collect(),
            }
        });
        Some(variants.into())
    }

    /// What is in a variant, with a name for each.
    fn data<'b>(&self, fields: impl Iterator<Item = &'b syn::Field>) -> Vec<Field> {
        let mut data: Vec<Field> = Vec::new();
        for field in fields {
            let base = match &field.ident {
                Some(name) => name.to_string(),
                None => name_of(&field.ty),
            };
            let mut names = iter::once(base.clone()).chain((2..).map(|n| format!("{base}{n}")));
            let name = names.find(|name| data.iter().all(|other| other.name != *name));
            let name = name.expect("there is always another number");
            data.push(self.field(name, &field.ty, false, &mut Vec::new()));
        }
        data
    }

    /// `inside` has the types it is in, because one can have itself behind a pointer.
    fn field(&self, name: String, ty: &Type, is_private: bool, inside: &mut Vec<Name>) -> Field {
        let (types, fields) = self.within(ty, inside);
        Field {
            name,
            ty: text(ty),
            types,
            is_private,
            fields,
        }
    }

    /// What a type can be used as, and what is in it.
    fn within(&self, ty: &Type, inside: &mut Vec<Name>) -> (Vec<DataType>, Vec<Field>) {
        let inner = pointed(ty);
        let own = match inner {
            Type::Path(path) => self.source.resolve(self.module, &segments(&path.path)),
            _ => None,
        };
        // One of the user can be called as one of GPUI.
        let Some(own) = own else {
            return (types_of(inner), Vec::new());
        };
        if inside.contains(&own) {
            return Default::default();
        }
        let (ident, module) = own.split_last().expect("a type has a name");
        let there = Reader { module, ..*self };
        inside.push(own.clone());
        let found = self.source.item(&own, |item| match item {
            Item::Struct(item) if item.ident == ident => {
                let fields = item.fields.iter().enumerate().map(|(index, field)| {
                    let name = field.ident.as_ref();
                    let name = name.map_or(index.to_string(), ToString::to_string);
                    let is_private = matches!(field.vis, Visibility::Inherited);
                    there.field(name, &field.ty, is_private, inside)
                });
                Some((Vec::new(), fields.collect()))
            }
            // Another name for a type.
            Item::Type(item) if item.ident == ident => Some(there.within(&item.ty, inside)),
            _ => None,
        });
        inside.pop();
        found.unwrap_or_default()
    }
}

fn last_segment(ty: &Type) -> Option<&syn::PathSegment> {
    match ty {
        Type::Path(path) => path.path.segments.last(),
        _ => None,
    }
}

/// What a reference or a pointer leads to, because it is used in the same way.
fn pointed(ty: &Type) -> &Type {
    if let Type::Reference(reference) = ty {
        return pointed(&reference.elem);
    }
    let Some(last) = last_segment(ty) else {
        return ty;
    };
    match &last.arguments {
        PathArguments::AngleBracketed(arguments)
            if ["Box", "Rc", "Arc"].iter().any(|name| last.ident == name) =>
        {
            match arguments.args.first() {
                Some(GenericArgument::Type(ty)) => pointed(ty),
                _ => ty,
            }
        }
        _ => ty,
    }
}

fn types_of(ty: &Type) -> Vec<DataType> {
    let mut types = Vec::new();
    if is_text(ty) {
        types.push(DataType::Text);
    }
    let name = last_segment(ty).map(|last| last.ident.to_string());
    types.extend(match name.as_deref() {
        Some("bool") => Some(DataType::Bool),
        Some("f32") => Some(DataType::Number),
        Some("Hsla" | "Rgba") => Some(DataType::Color),
        _ => None,
    });
    types
}

/// The types that have only one way to be written for a person.
fn is_text(ty: &Type) -> bool {
    const TEXTS: [&str; 19] = [
        "String",
        "str",
        "SharedString",
        "char",
        "bool",
        "u8",
        "u16",
        "u32",
        "u64",
        "u128",
        "usize",
        "i8",
        "i16",
        "i32",
        "i64",
        "i128",
        "isize",
        "f32",
        "f64",
    ];
    last_segment(ty).is_some_and(|last| TEXTS.iter().any(|name| last.ident == name))
}

/// `load_error` for `LoadError`. What only says how it is kept, such as a `String`, is a `value`.
fn name_of(ty: &Type) -> String {
    let inner = pointed(ty);
    let name = last_segment(inner).filter(|_| !is_text(inner));
    let name = name.map(|last| snake(&last.ident.to_string()));
    // Not a word of the language, such as `type`.
    let name = name.filter(|name| syn::parse_str::<syn::Ident>(name).is_ok());
    name.unwrap_or_else(|| "value".into())
}

/// As it is usually written.
fn text(ty: &impl ToTokens) -> String {
    let mut text = ty.to_token_stream().to_string();
    for (from, to) in [
        (" :: ", "::"),
        (":: ", "::"),
        (" < ", "<"),
        (" >", ">"),
        (" ,", ","),
        ("& ", "&"),
        ("( ", "("),
        (" )", ")"),
        ("[ ", "["),
        (" ]", "]"),
        (" ;", ";"),
    ] {
        text = text.replace(from, to);
    }
    text
}

impl Node {
    /// The state this is of. Nothing when it is there in all of them.
    pub fn state(&self) -> Option<&str> {
        self.conditions
            .iter()
            .find_map(|condition| match condition {
                Condition::State(state) => Some(state.as_str()),
                _ => None,
            })
    }

    /// From now on it is only of this state, or of all.
    pub fn set_state(&mut self, state: Option<&str>) {
        self.conditions
            .retain(|condition| !matches!(condition, Condition::State(_)));
        if let Some(state) = state {
            self.conditions.push(Condition::State(state.into()));
        }
    }

    /// Whether it has something of its own for this state.
    pub fn has_state(&self, state: &str) -> bool {
        self.children().iter().any(|child| is_of(child, state))
    }

    /// All in it that changes with the state, itself included.
    fn by_state(&mut self, change: &mut dyn FnMut(&mut Node)) {
        if self.by_state {
            change(self);
        }
        for content in self.slots.values_mut().flatten() {
            if let Content::Node(node) = content {
                node.by_state(change);
            }
        }
    }
}

/// Only an element can be of a state.
fn is_of(content: &Content, state: &str) -> bool {
    matches!(content, Content::Node(node) if node.state() == Some(state))
}

impl Component {
    /// The states that have something of their own, in the order in which they are found.
    pub fn designed_states(&self) -> Vec<String> {
        fn look(node: &Node, states: &mut Vec<String>) {
            if let Some(state) = node.state()
                && !states.iter().any(|known| known == state)
            {
                states.push(state.to_owned());
            }
            for content in node.slots.values().flatten() {
                if let Content::Node(node) = content {
                    look(node, states);
                }
            }
        }
        let mut states = Vec::new();
        if let Some(body) = &self.body {
            look(body, &mut states);
        }
        states
    }

    /// Makes what is in a `div` change with the state, or be the same in all. What it has now is
    /// for `state`, and it is also what stays.
    pub fn set_by_state(&mut self, path: &[usize], by_state: bool, state: &str) -> Option<()> {
        let node = self.node_mut(path).filter(|node| node.element == "div")?;
        if node.by_state == by_state {
            return Some(());
        }
        node.by_state = by_state;
        let Some(children) = node.slots.get_mut("children") else {
            return Some(());
        };
        if by_state {
            for child in children {
                child.wrap().set_state(Some(state));
            }
            return Some(());
        }
        children.retain(|child| match child {
            Content::Node(node) => node.state().is_none_or(|of| of == state),
            _ => true,
        });
        for child in children.iter_mut() {
            if let Content::Node(node) = child {
                node.set_state(None);
            }
        }
        if children.is_empty() {
            node.slots.remove("children");
        }
        Some(())
    }

    /// Starts a state from what another one has, in each place where it has nothing yet.
    pub fn copy_state(&mut self, from: &str, to: &str) -> Option<()> {
        self.body.as_mut()?.by_state(&mut |node| {
            if node.has_state(to) {
                return;
            }
            let Some(children) = node.slots.get_mut("children") else {
                return;
            };
            let copies = children.iter().filter(|child| is_of(child, from));
            let mut copies: Vec<_> = copies.cloned().collect();
            for copy in &mut copies {
                copy.wrap().set_state(Some(to));
            }
            children.extend(copies);
        });
        Some(())
    }

    /// Takes out all that is only of a state.
    pub fn remove_state(&mut self, state: &str) -> Option<()> {
        self.body.as_mut()?.by_state(&mut |node| {
            if let Some(children) = node.slots.get_mut("children") {
                children.retain(|child| !is_of(child, state));
                if children.is_empty() {
                    node.slots.remove("children");
                }
            }
        });
        Some(())
    }
}

impl Content {
    /// As an element. What is not one, such as a text, goes in a `div`.
    pub fn wrap(&mut self) -> &mut Node {
        if !matches!(self, Content::Node(_)) {
            let mut node = Box::new(Node {
                element: "div".into(),
                ..Node::default()
            });
            let content = std::mem::replace(self, Content::Text(String::new()));
            node.slots.insert("children".into(), vec![content]);
            *self = Content::Node(node);
        }
        match self {
            Content::Node(node) => node,
            _ => unreachable!("it was just made one"),
        }
    }
}
