//! What a component looks like, by following its code: the call that uses it, its builder and its
//! `render`, with the values that a view gives it.
//!
//! Nothing is compiled. What only GPUI and the standard library know is said in `native`, and there
//! is nothing in here about a catalog: its theme is a global like any other, that its own code
//! reads. What can't be followed is left out, and said.

mod call;
#[cfg(test)]
mod cases;
mod compare;
mod disk;
mod eval;
mod generic;
mod gone;
mod index;
mod later;
mod layout;
mod memory;
mod native;
mod pattern;
mod plain;
#[cfg(test)]
mod tests;
mod threads;
mod ty;
mod value;
mod wait;

use std::{collections::BTreeMap, io, path::Path};

use serde_json::{Value as Json, json};
use syn::visit_mut::VisitMut;

use self::{
    eval::Machine,
    index::Index,
    value::{At, Value},
};
use crate::{
    Component, Content, Kind, Length, Node, Skipped, Type, Unit, Write,
    read::source::{Name, Source},
};

/// The code of a project.
pub struct Program {
    source: Source,
}

/// Follows a program. Making it is slow, and using it is not.
pub struct Runner<'a> {
    index: Index<'a>,
    /// What the application does before it opens a window.
    start: Option<Name>,
}

#[derive(Clone, Debug, Default)]
pub struct Drawn {
    /// Missing when nothing of it can be known.
    pub body: Option<Node>,
    /// What was left out.
    pub notes: Vec<String>,
}

impl Program {
    /// Reads the folders of `root` that are modules, and also `files`, which are modules in a
    /// file next to them.
    pub fn open(root: &Path, files: &[&str]) -> io::Result<Self> {
        let mut source = Source::open(root)?;
        for file in files {
            let path = root.join(format!("{file}.rs"));
            if path.is_file() {
                source.add_file(vec![(*file).to_owned()], &path)?;
            }
        }
        source.expand();
        Ok(Self::new(source))
    }

    fn new(source: Source) -> Self {
        Self { source }
    }

    /// The same as [`read`](crate::read()).
    pub fn describe(&self, folder: &str) -> (Vec<Component>, Vec<Skipped>) {
        crate::read::describe(&self.source, folder)
    }

    /// Leaves it ready to be followed. Nothing else can be read from it after this.
    pub fn plain(mut self) -> Self {
        self.source.add_std();
        let macros = self.source.macros();
        let modules = self.source.modules.keys().cloned();
        let files: BTreeMap<Name, _> = modules
            .map(|it| {
                let files = (self.source.short_file_of(&it), self.source.file_of(&it));
                (it, files)
            })
            .collect();
        let project = self.source.project.clone();
        for (module, content) in &mut self.source.modules {
            let mut plain = plain::Plain::new(&macros, module);
            (plain.file, plain.whole_file) = files.get(module).cloned().unwrap_or_default();
            plain.project.clone_from(&project);
            let locals = content.items.extract_if(.., |item| match item {
                syn::Item::Macro(it) => it.mac.path.is_ident("thread_local"),
                _ => false,
            });
            let locals: Vec<_> = locals.collect();
            for item in locals {
                if let syn::Item::Macro(it) = item {
                    content.items.extend(plain::statics(&it.mac));
                }
            }
            plain.names = content
                .items
                .iter()
                .filter_map(plain::name_of)
                .map(|it| it.to_string())
                .collect();
            for item in &mut content.items {
                plain.visit_item_mut(item);
            }
            for item in plain.lifted {
                match item {
                    syn::Item::Use(item) => content.add_use(&item.tree, Vec::new(), false),
                    item => content.items.push(item),
                }
            }
        }
        self
    }
}

impl<'a> Runner<'a> {
    /// The stack that a thread needs to follow what goes deepest.
    pub const STACK: usize = 128 * 1024 * 1024;

    /// `start` is the path of a function that takes `cx`, such as `crate::registry::init`. If it
    /// is there, what it leaves in the globals is there for the components.
    pub fn new(program: &'a Program, start: &str) -> Self {
        let start: Name = start.split("::").skip(1).map(str::to_owned).collect();
        Self {
            index: Index::new(&program.source),
            start: Some(start).filter(|start| !start.is_empty()),
        }
    }

    /// What a view that gives these properties to a component would show, at rest.
    pub fn draw(&self, component: &Component, given: &BTreeMap<String, Json>) -> Drawn {
        let mut drawn = Drawn::default();
        let expression = call(component, given);
        let module = component.code.iter().flat_map(|code| &code.imports);
        let module = module.filter_map(|import| {
            let (module, name) = import.strip_prefix("crate::")?.rsplit_once("::")?;
            let module: Name = module.split("::").map(str::to_owned).collect();
            (name == component.name).then_some(module)
        });
        let modules = &self.index.source.modules;
        let mut home = module.filter_map(|module| Some(modules.get_key_value(&module)?.0));
        let expression = expression.and_then(|text| syn::parse_str::<syn::Expr>(&text).ok());
        let (Some(home), Some(mut expression)) = (home.next(), expression) else {
            drawn.notes.push("there is no code that uses it".into());
            return drawn;
        };
        let macros = Default::default();
        let mut plain = plain::Plain::new(&macros, home);
        plain.visit_expr_mut(&mut expression);
        run(
            &self.index,
            self.start.as_ref(),
            home,
            &expression,
            &mut drawn,
        );
        drawn
    }
}

fn run<'a>(
    index: &'a Index<'a>,
    start: Option<&Name>,
    home: &'a Name,
    expression: &'a syn::Expr,
    drawn: &mut Drawn,
) {
    let mut machine = Machine::new(index);
    if let Some(start) = start {
        // What it can't do is what the components are without it.
        machine.start(start);
        machine.notes.clear();
    }
    let at = At::new(home, None);
    for name in ["cx", "window"] {
        at.bind(name.into(), Value::Context);
    }
    let made = machine.eval(expression, &at);
    match made.and_then(|made| machine.contents(&made)) {
        Ok(mut contents) => {
            drawn.body = match (contents.pop(), contents.is_empty()) {
                (None, _) => None,
                (Some(Content::Node(node)), true) => Some(*node),
                (Some(last), _) => {
                    contents.push(last);
                    Some(Node {
                        element: "div".into(),
                        slots: [("children".to_owned(), contents)].into(),
                        ..Node::default()
                    })
                }
            };
        }
        Err(exit) => drawn.notes.extend(exit.reason()),
    }
    drawn.notes.extend(std::mem::take(&mut machine.notes));
}

impl Machine<'_> {
    fn start(&mut self, path: &Name) {
        let Some((name, home)) = path.split_last() else {
            return;
        };
        let Some((home, content)) = self.index.source.modules.get_key_value(home) else {
            return;
        };
        let mut items = content.items.iter();
        let block = items.find_map(|item| match item {
            syn::Item::Fn(item) if item.sig.ident == name => Some(&item.block),
            _ => None,
        });
        // One by one, because the others matter even if one can't be followed.
        for statement in block.iter().flat_map(|block| &block.stmts) {
            if let syn::Stmt::Expr(expression, _) = statement {
                let at = At::new(home, None);
                at.bind("cx".into(), Value::Context);
                self.eval(expression, &at).ok();
            }
        }
    }
}

/// The expression that a view would have, with the states where they are used.
fn call(component: &Component, given: &BTreeMap<String, Json>) -> Option<String> {
    let code = component.code.as_ref()?;
    // The calls on the component have no name, and those on a state have its.
    let mut chains = BTreeMap::<Option<&str>, String>::new();
    let mut holes = Vec::new();
    for property in &component.properties {
        let Some(write) = code.write.get(&property.name) else {
            continue;
        };
        let hole = format!("{{{}}}", property.name);
        match &property.kind {
            Kind::Value {
                ty,
                required,
                default,
            } => {
                let value = match given.get(&property.name) {
                    Some(value) if ty.accepts(value) => Some(value.clone()),
                    _ if *required => Some(some_value(ty, &property.name)),
                    _ => None,
                };
                let templates = write.on().map(|state| code.write.get(state));
                let template = match templates {
                    Some(Some(Write::Keep { create, .. })) => create,
                    _ => &code.create,
                };
                if template.contains(&hole) {
                    let value = value.as_ref().or(default.as_ref());
                    holes.push((hole, write.argument(ty, value)));
                } else {
                    *chains.entry(write.on()).or_default() += &write.call(ty, value.as_ref());
                }
            }
            Kind::Slot { .. } => {
                if let Write::Argument { code, .. } = write {
                    let element = format!("__slot({:?})", property.name);
                    holes.push((hole, code.replace("{element}", &element)));
                }
            }
            _ => {}
        }
    }
    let mut text = code.create.clone();
    for (name, write) in &code.write {
        if let Write::Keep { create, .. } = write {
            let chain = chains.remove(&Some(&name[..])).unwrap_or_default();
            let state = create.replace("{chain}", &chain);
            text = text.replace(&format!("{{{name}}}"), &state);
        }
    }
    for (hole, value) in holes {
        text = text.replace(&hole, &value);
    }
    Some(text + chains.get(&None).map_or("", |chain| chain))
}

/// For what a component needs and nobody gave yet.
fn some_value(ty: &Type, name: &str) -> Json {
    match ty {
        Type::Id | Type::Text => json!(name),
        Type::Bool => json!(false),
        Type::Integer => json!(1),
        Type::Number => json!(0),
        Type::Length(units) => json!(match units.first() {
            Some(Unit::Px) => Length::Px(0.),
            Some(Unit::Rem) => Length::Rem(0.),
            Some(Unit::Relative) => Length::Relative(0.),
            _ => Length::Auto,
        }),
        Type::Duration => json!({"ms": 0}),
        Type::Choice(options) => json!(options.first()),
        Type::Color => json!("#00000000"),
        Type::List(_) | Type::Nested => json!([]),
    }
}
