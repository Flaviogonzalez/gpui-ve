//! Describes the components of a catalog by reading its code.
//!
//! It relies on how builders are written in Rust, not on the names of a catalog: a component is a
//! public `struct` that derives `IntoElement`, and its properties are the arguments of `new` and
//! the methods that take `self` and return it. What it can't describe, it reports.

pub(crate) mod files;
pub(crate) mod source;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, io,
    path::{Path, PathBuf},
};

use quote::ToTokens;
use serde_json::{Value, json};
use syn::{
    Expr, FnArg, GenericArgument, ImplItemFn, Item, ItemEnum, ItemMacro, ItemStruct, Pat,
    PathArguments, ReturnType, Stmt, TypeParamBound, visit::Visit,
};

use self::source::{Name, Source, segments, text_of};
use crate::{Argument, Code, Component, Duration, Kind, Length, Property, Type, Unit, Write};

/// Something of a component that was left out, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub component: String,
    /// The method, or empty when it is the whole component.
    pub method: String,
    pub reason: String,
}

impl fmt::Display for Skipped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            component,
            method,
            reason,
        } = self;
        match method.as_str() {
            "" => write!(f, "{component}: {reason}"),
            _ => write!(f, "{component}.{method}: {reason}"),
        }
    }
}

/// Describes what is in `folder`, and in the folders inside it. `root` is the folder of the
/// catalog, because the components use types from the rest of it. They also use types from other
/// crates, such as GPUI: `crates` has the name of each and the file that is its root.
pub fn read(
    root: &Path,
    folder: &str,
    crates: &[(String, PathBuf)],
) -> io::Result<(Vec<Component>, Vec<Skipped>)> {
    let mut source = Source::open(root)?;
    for (name, root) in crates {
        source.add_crate(name, root)?;
    }
    Ok(describe(&source, folder))
}

fn describe(source: &Source, folder: &str) -> (Vec<Component>, Vec<Skipped>) {
    let mut components = Vec::new();
    let mut skipped = Vec::new();
    for (module, content) in &source.modules {
        if module.first().is_none_or(|first| first != folder) {
            continue;
        }
        let traits = Traits::of(&content.items);
        for item in &content.items {
            let (name, docs, macro_made) = match item {
                Item::Struct(item) if is_component(item) => {
                    (item.ident.to_string(), &item.attrs, false)
                }
                Item::Macro(item) => match made_by_part(item) {
                    Some(name) => (name, &item.attrs, true),
                    None => {
                        skipped.extend(unread_macro(module, item));
                        continue;
                    }
                },
                _ => continue,
            };
            let mut reader = Reader::new(source, [module.clone(), vec![name.clone()]].concat());
            reader
                .imports
                .insert(format!("crate::{}::{name}", module.join("::")));
            let create = if macro_made {
                Ok(format!("{name}::new()"))
            } else {
                reader.component()
            };
            skipped.append(&mut reader.skipped);
            let create = match create {
                Ok(create) => create,
                Err(reason) => {
                    skipped.push(Skipped {
                        component: name,
                        method: String::new(),
                        reason,
                    });
                    continue;
                }
            };
            reader.traits(
                macro_made || traits.parent.contains(&name),
                macro_made || traits.styled.contains(&name),
            );
            skipped.append(&mut reader.skipped);
            components.push(Component {
                name,
                description: documentation(docs),
                properties: reader.properties,
                screen: None,
                at: None,
                states: None,
                commands: reader.commands.keys().cloned().collect(),
                code: Some(Code {
                    imports: reader.imports.into_iter().collect(),
                    create,
                    write: reader.write,
                    commands: reader.commands,
                }),
                body: None,
            });
        }
    }
    (components, skipped)
}

struct Reader<'a> {
    source: &'a Source,
    name: Name,
    properties: Vec<Property>,
    write: BTreeMap<String, Write>,
    commands: BTreeMap<String, String>,
    imports: BTreeSet<String>,
    skipped: Vec<Skipped>,
    /// The items it is inside of, up to the one it reads. Empty for a component.
    items: Vec<Name>,
}

/// What the type of an argument says about it.
enum Parameter {
    Value(Type),
    /// Several items, or only one, which a method adds to a list.
    Items(Items),
    Item(Items),
    Element,
    /// A closure that makes an element, with how many arguments it receives, and what to add to
    /// the element so that it is of the type it returns.
    Builder(usize, &'static str),
    Event(Vec<Argument>),
    /// `cx` or `window`, which are at hand wherever a component or a state is created.
    Context(&'static str),
    State {
        ty: String,
        name: Name,
        entity: bool,
    },
}

/// The items that a list takes.
struct Items {
    ty: Type,
    /// How each one is written. `None` for more items like the one they are in.
    code: Option<Code>,
    /// Of its methods.
    skipped: Vec<Skipped>,
}

impl Items {
    /// The type of the list, and how it is written with `code`.
    fn write(self, on: Option<String>, code: String) -> (Type, Write) {
        let write = match self.code {
            Some(item) => Write::Items {
                on,
                code,
                item: Box::new(item),
            },
            None => Write::Nested { code },
        };
        (self.ty, write)
    }

    /// Whether there is an element in them.
    fn has_slot(&self) -> bool {
        has_slot(&self.ty)
    }
}

fn has_slot(ty: &Type) -> bool {
    let Type::List(item) = ty else { return false };
    item.iter().any(|property| match &property.kind {
        Kind::Value { ty, .. } => has_slot(ty),
        kind => matches!(kind, Kind::Slot { .. }),
    })
}

/// What a method does with its arguments.
enum Effect {
    /// Replaces a field.
    Set(String),
    /// Adds to a field.
    Push(String),
    /// Passes the argument to a method of a field.
    Delegate(String, String),
    Unknown,
}

impl<'a> Reader<'a> {
    fn new(source: &'a Source, name: Name) -> Self {
        Self {
            source,
            name,
            properties: Vec::new(),
            write: BTreeMap::new(),
            commands: BTreeMap::new(),
            imports: BTreeSet::new(),
            skipped: Vec::new(),
            items: Vec::new(),
        }
    }

    /// Adds what a component has for being a `ParentElement` or `Styled`.
    fn traits(&mut self, parent: bool, styled: bool) {
        if parent {
            let write = Write::Child {
                code: ".child({element})".into(),
            };
            self.add("children", Kind::Slot { many: true }, Some(write));
        }
        if styled {
            self.add("style", Kind::Style, None);
        }
    }

    /// Reads the items of a list by their type: a `struct` of the catalog, which is read like a
    /// component, or a plain value.
    fn item(
        &mut self,
        module: &Name,
        method: &ImplItemFn,
        ty: &syn::Type,
    ) -> Result<Items, String> {
        let unknown = || Err(format!("has a `{}`", tokens(ty)));
        let name = segments_of(ty).and_then(|path| self.source.resolve(module, &path));
        let name =
            name.filter(|name| self.source.is_own(name) && self.source.enumeration(name).is_none());
        let Some(name) = name else {
            let Ok(Parameter::Value(value)) = self.parameter(module, method, "value", ty) else {
                return unknown();
            };
            let (kind, write) = self.argument_of(module, ty, value, None);
            return Ok(Items {
                ty: Type::List(vec![Property {
                    name: "value".into(),
                    kind,
                }]),
                code: Some(Code {
                    imports: Vec::new(),
                    create: "{value}".into(),
                    write: BTreeMap::from([("value".into(), write)]),
                    commands: BTreeMap::new(),
                }),
                skipped: Vec::new(),
            });
        };

        if self.items.last() == Some(&name) {
            return Ok(Items {
                ty: Type::Nested,
                code: None,
                skipped: Vec::new(),
            });
        }
        if self.items.contains(&name) {
            return unknown();
        }
        let mut reader = Reader::new(self.source, name.clone());
        reader.items = [self.items.clone(), vec![name.clone()]].concat();
        let create = reader.component()?;
        let (called, home) = name.split_last().expect("it has at least the name");
        let traits = Traits::of(&self.source.modules[home].items);
        reader.traits(
            traits.parent.contains(called),
            traits.styled.contains(called),
        );

        let (item, others): (Vec<_>, Vec<_>) = std::mem::take(&mut reader.properties)
            .into_iter()
            .partition(|p| matches!(p.kind, Kind::Value { .. } | Kind::Slot { .. }));
        for property in others {
            if matches!(property.kind, Kind::State) {
                return Err(format!("has a `{called}`, which has a state"));
            }
            reader.write.remove(&property.name);
            let kind = property.kind.name();
            reader.skip(
                &property.name,
                &format!("the items of a list can't have this kind of property: {kind}"),
            );
        }
        self.import_all(module, ty);
        self.imports.extend(reader.imports);
        Ok(Items {
            ty: Type::List(item),
            code: Some(Code {
                imports: Vec::new(),
                create,
                write: reader.write,
                commands: BTreeMap::new(),
            }),
            skipped: reader.skipped,
        })
    }

    /// Reads `new` and the methods. Returns the expression that creates it.
    fn component(&mut self) -> Result<String, String> {
        let source = self.source;
        let name = self.name.clone();
        let methods = source.methods(&name);
        let new = methods.iter().find(|(_, method)| method.sig.ident == "new");
        let Some((module, new)) = new else {
            return Err("it has no `new`".into());
        };
        if !returns_self(new) {
            return Err("its `new` doesn't return it, so it could fail".into());
        }

        let mut arguments = Vec::new();
        let mut states = Vec::new();
        for (argument, ty) in parameters(new) {
            let parameter = self.parameter(module, new, &argument, ty);
            let parameter =
                parameter.map_err(|reason| format!("`{argument}` of `new` {reason}"))?;
            let code = |hole: &str| Write::Argument {
                on: None,
                code: hole.into(),
                absent: None,
            };
            match parameter {
                Parameter::Context(name) => {
                    arguments.push(name.to_owned());
                    continue;
                }
                Parameter::Value(value) => {
                    self.argument(module, &argument, ty, value, None);
                }
                Parameter::Element => {
                    self.add(
                        &argument,
                        Kind::Slot { many: false },
                        Some(code("{element}")),
                    );
                }
                Parameter::State { ty, name, entity } => {
                    states.push((argument.clone(), ty, name, entity));
                    arguments.push(format!("&{{{argument}}}"));
                    continue;
                }
                Parameter::Items(items) => self.list(&argument, items, None),
                Parameter::Item(_) => {
                    return Err(format!("`{argument}` of `new` is a `{}`", tokens(ty)));
                }
                Parameter::Event(_) | Parameter::Builder(..) => {
                    return Err(format!("`{argument}` of `new` is a closure"));
                }
            }
            arguments.push(format!("{{{argument}}}"));
        }

        for (module, method) in &methods {
            if is_builder(method) {
                self.method(&name, module, method, None);
            }
        }
        for (argument, ty, name, entity) in states {
            self.state(&argument, ty, &name, entity)?;
        }
        Ok(format!(
            "{}::new({})",
            name[name.len() - 1],
            arguments.join(", ")
        ))
    }

    /// Adds a value that `new` takes, of the component or of the state `on`.
    fn argument(
        &mut self,
        module: &Name,
        name: &str,
        ty: &syn::Type,
        value: Type,
        on: Option<&str>,
    ) {
        let (kind, write) = self.argument_of(module, ty, value, on);
        self.add(name, kind, Some(write));
    }

    fn argument_of(
        &mut self,
        module: &Name,
        ty: &syn::Type,
        value: Type,
        on: Option<&str>,
    ) -> (Kind, Write) {
        let on = on.map(str::to_owned);
        let write = match self.options(module, ty, &value) {
            Some(code) => Write::Options { on, code },
            None => Write::Argument {
                on,
                code: value_code(ty),
                absent: None,
            },
        };
        let kind = Kind::Value {
            ty: value,
            required: true,
            default: None,
        };
        (kind, write)
    }

    /// Adds a list that `new` takes.
    fn list(&mut self, name: &str, mut items: Items, on: Option<&str>) {
        self.skipped.append(&mut items.skipped);
        let (ty, write) = items.write(on.map(str::to_owned), "vec![{items}]".into());
        let kind = Kind::Value {
            ty,
            required: true,
            default: None,
        };
        self.add(name, kind, Some(write));
    }

    /// Adds a state, and what is written on it: what it takes, emits and does.
    fn state(&mut self, field: &str, ty: String, name: &Name, entity: bool) -> Result<(), String> {
        let source = self.source;
        let called = name[name.len() - 1].clone();
        let methods = source.methods(name);
        let Some((module, new)) = methods.iter().find(|(_, method)| method.sig.ident == "new")
        else {
            return Err(format!(
                "nothing says how to create `{called}`: it has no `new`"
            ));
        };
        if !returns_self(new) {
            return Err(format!(
                "the `new` of `{called}` doesn't return it, so it could fail"
            ));
        }

        let mut arguments = Vec::new();
        for (argument, ty) in parameters(new) {
            match self.parameter(module, new, &argument, ty) {
                Ok(Parameter::Context(name)) => arguments.push(name.to_owned()),
                Ok(Parameter::Value(value)) => {
                    self.argument(module, &argument, ty, value, Some(field));
                    arguments.push(format!("{{{argument}}}"));
                }
                Ok(Parameter::Items(items)) if !items.has_slot() => {
                    self.list(&argument, items, Some(field));
                    arguments.push(format!("{{{argument}}}"));
                }
                Ok(_) => {
                    return Err(format!(
                        "`{called}` needs `{argument}`, which is not a value"
                    ));
                }
                Err(reason) => {
                    return Err(format!("`{called}` needs `{argument}`, which {reason}"));
                }
            }
        }

        for (module, method) in &methods {
            if is_builder(method) {
                self.method(name, module, method, Some(field));
            } else if !entity && is_command(method) {
                let command = method.sig.ident.to_string();
                let statement = format!("{{{field}}}.{command}(window, cx);");
                self.commands.insert(command, statement);
            }
        }

        let has_chain = self.write.iter().any(|(property, write)| {
            write.on() == Some(field) && !arguments.contains(&format!("{{{property}}}"))
        });
        let chain = if has_chain { "{chain}" } else { "" };
        let new = format!("{called}::new({}){chain}", arguments.join(", "));
        let create = if entity {
            format!("cx.new(|cx| {new})")
        } else {
            new
        };
        self.add(field, Kind::State, Some(Write::Keep { ty, create }));
        self.emitted(field, name);
        Ok(())
    }

    /// Adds an event for each variant of what a state emits.
    fn emitted(&mut self, field: &str, state: &Name) {
        let source = self.source;
        for (module, block) in source.impls(state) {
            let Some((_, path, _)) = &block.trait_ else {
                continue;
            };
            let Some(last) = path
                .segments
                .last()
                .filter(|last| last.ident == "EventEmitter")
            else {
                continue;
            };
            let PathArguments::AngleBracketed(arguments) = &last.arguments else {
                continue;
            };
            let Some(GenericArgument::Type(ty)) = arguments.args.first() else {
                continue;
            };
            let Some(path) = segments_of(ty) else {
                continue;
            };
            let event = path[path.len() - 1].clone();
            let Some(name) = source.resolve(module, &path) else {
                self.skip(&event, "it is emitted, but it is not of the catalog");
                continue;
            };
            let Some(emitted) = source.enumeration(&name) else {
                self.skip(&event, "it is emitted, but it is not an `enum`");
                continue;
            };
            let component = &self.name[..self.name.len() - 1];
            // Its own file may be private, so the way the component sees it comes first.
            let import = source
                .import(component, &event)
                .or_else(|| source.import(module, &event));
            self.imports.extend(import);
            self.variants(field, &event, &name, emitted);
        }
    }

    fn variants(&mut self, field: &str, event: &str, name: &Name, emitted: &ItemEnum) {
        let module = &name[..name.len() - 1];
        for variant in &emitted.variants {
            let mut arguments = Vec::new();
            for (index, field) in variant.fields.iter().enumerate() {
                let name = match &field.ident {
                    Some(name) => name.to_string(),
                    None if index == 0 => "value".into(),
                    None => format!("value_{index}"),
                };
                self.import_all(module, &field.ty);
                arguments.push(Argument {
                    name,
                    ty: format!("&{}", tokens(&field.ty)),
                });
            }
            let names: Vec<_> = arguments.iter().map(|a| a.name.as_str()).collect();
            let binding = match &variant.fields {
                syn::Fields::Unit => String::new(),
                syn::Fields::Named(_) => format!(" {{ {} }}", names.join(", ")),
                syn::Fields::Unnamed(_) => format!("({})", names.join(", ")),
            };
            let write = Write::Subscribe {
                on: field.to_owned(),
                event: event.to_owned(),
                pattern: format!("{event}::{}{binding}", variant.ident),
            };
            let name = format!("on_{}", snake(&variant.ident.to_string()));
            self.add(&name, Kind::Event { arguments }, Some(write));
        }
    }

    /// Adds the property a builder method is. `owner` is the type that has it.
    fn method(&mut self, owner: &Name, module: &Name, method: &ImplItemFn, on: Option<&str>) {
        let name = method.sig.ident.to_string();
        let mut read = Vec::new();
        for (argument, ty) in parameters(method) {
            match self.parameter(module, method, &argument, ty) {
                Ok(parameter) => read.push((argument, parameter)),
                Err(reason) => return self.skip(&name, &format!("`{argument}` {reason}")),
            }
        }
        let effect = effect(method);
        let on = on.map(str::to_owned);

        // A method that adds a value or a record to a field makes a list of that field.
        let is_push = matches!(effect, Effect::Push(_));
        let adds = is_push && matches!(read[..], [(_, Parameter::Value(_) | Parameter::Item(_))]);

        if let [(_, parameter)] = &mut read[..]
            && !adds
        {
            let call = |hole: &str| format!(".{name}({{{hole}}})");
            let (kind, write) = match parameter {
                Parameter::Value(ty) => {
                    let default = self.default_of(owner, method, ty, 4);
                    // The options of a choice are written one by one, so that they are readable.
                    let argument = parameters(method).next().map(|(_, argument)| argument);
                    let write =
                        match argument.and_then(|argument| self.options(module, argument, ty)) {
                            Some(options) => {
                                let code = options
                                    .into_iter()
                                    .map(|(option, code)| (option, format!(".{name}({code})")))
                                    .collect();
                                Write::Options { on, code }
                            }
                            None => Write::Method {
                                on,
                                code: format!(
                                    ".{name}({})",
                                    argument.map_or("{value}".into(), value_code)
                                ),
                            },
                        };
                    (
                        Kind::Value {
                            ty: ty.clone(),
                            required: false,
                            default,
                        },
                        write,
                    )
                }
                Parameter::Items(items) if on.is_none() || !items.has_slot() => {
                    self.skipped.append(&mut items.skipped);
                    let items = Items {
                        ty: std::mem::replace(&mut items.ty, Type::Nested),
                        code: items.code.take(),
                        skipped: Vec::new(),
                    };
                    let (ty, write) = items.write(on, format!(".{name}(vec![{{items}}])"));
                    (
                        Kind::Value {
                            ty,
                            required: false,
                            default: None,
                        },
                        write,
                    )
                }
                Parameter::Item(_) => {
                    let ty = parameters(method).next().map(|(_, ty)| tokens(ty));
                    let reason = format!("it takes a `{}`", ty.unwrap_or_default());
                    return self.skip(&name, &reason);
                }
                Parameter::Event(arguments) if on.is_none() => {
                    let arguments = std::mem::take(arguments);
                    (
                        Kind::Event { arguments },
                        Write::Method {
                            on,
                            code: call("handler"),
                        },
                    )
                }
                Parameter::Element if on.is_none() => {
                    let many = matches!(effect, Effect::Push(_));
                    (
                        Kind::Slot { many },
                        Write::Child {
                            code: call("element"),
                        },
                    )
                }
                Parameter::Builder(arguments, after) if on.is_none() => {
                    let ignored = vec!["_"; *arguments].join(", ");
                    (
                        Kind::Slot { many: false },
                        Write::Builder {
                            code: format!(".{name}(move |{ignored}| {{children}})"),
                            child: format!("{{element}}{after}"),
                        },
                    )
                }
                _ => return self.skip(&name, "nothing in the schema is written this way"),
            };
            return self.add(&name, kind, Some(write));
        }

        if read.is_empty() {
            let kind = Kind::Value {
                ty: Type::Bool,
                required: false,
                default: Some(json!(false)),
            };
            let code = format!(".{name}()");
            return self.add(&name, kind, Some(Write::Flag { on, code }));
        }

        // Several arguments only make sense together, as an item of a list.
        let Effect::Push(list) = effect else {
            return self.skip(
                &name,
                "it takes several arguments, and doesn't add to a list",
            );
        };
        if self.write.contains_key(&list) {
            return self.skip(&name, &format!("it adds to `{list}`, like another method"));
        }
        let single = read.len() == 1;
        let mut item = Vec::new();
        let mut write = BTreeMap::new();
        let types: Vec<_> = parameters(method).map(|(_, ty)| ty).collect();
        for ((argument, parameter), ty) in read.into_iter().zip(types) {
            let (kind, how) = match parameter {
                // The item is already a list of its own.
                Parameter::Item(mut items) if single && (on.is_none() || !items.has_slot()) => {
                    self.skipped.append(&mut items.skipped);
                    let (ty, write) = items.write(on, format!(".{name}({{item}})"));
                    let kind = Kind::Value {
                        ty,
                        required: false,
                        default: None,
                    };
                    return self.add(&list, kind, Some(write));
                }
                Parameter::Value(value) => self.argument_of(module, ty, value, None),
                Parameter::Element if on.is_none() => (
                    Kind::Slot { many: false },
                    Write::Argument {
                        on: None,
                        code: "{element}".into(),
                        absent: None,
                    },
                ),
                _ => {
                    let reason = format!("it adds to a list, and `{argument}` is not a value");
                    return self.skip(&name, &reason);
                }
            };
            write.insert(argument.clone(), how);
            item.push(Property {
                name: argument,
                kind,
            });
        }
        let holes: Vec<_> = item.iter().map(|p| format!("{{{}}}", p.name)).collect();
        let write = Write::Items {
            on,
            code: format!(".{name}({{item}})"),
            item: Box::new(Code {
                imports: Vec::new(),
                create: holes.join(", "),
                write,
                commands: BTreeMap::new(),
            }),
        };
        let kind = Kind::Value {
            ty: Type::List(item),
            required: false,
            default: None,
        };
        self.add(&list, kind, Some(write));
    }

    fn parameter(
        &mut self,
        module: &Name,
        method: &ImplItemFn,
        name: &str,
        ty: &syn::Type,
    ) -> Result<Parameter, String> {
        let unknown = || Err(format!("is a `{}`", tokens(ty)));
        if let Some(item) = items_of(ty) {
            let items = self.item(module, method, item);
            return items
                .map(Parameter::Items)
                .map_err(|reason| format!("is a list, and {reason}"));
        }
        match ty {
            syn::Type::ImplTrait(ty) => {
                let Some(TypeParamBound::Trait(bound)) = ty.bounds.first() else {
                    return unknown();
                };
                let Some(last) = bound.path.segments.last() else {
                    return unknown();
                };
                match (last.ident.to_string().as_str(), &last.arguments) {
                    ("IntoElement", _) => Ok(Parameter::Element),
                    ("Into", PathArguments::AngleBracketed(arguments)) => {
                        match arguments.args.first().map(tokens).as_deref() {
                            Some("ElementId") => Ok(Parameter::Value(Type::Id)),
                            Some("SharedString") if name == "id" => Ok(Parameter::Value(Type::Id)),
                            Some("SharedString") => Ok(Parameter::Value(Type::Text)),
                            Some(name) => match type_of_gpui(name) {
                                Some(ty) => Ok(Parameter::Value(ty)),
                                None => unknown(),
                            },
                            None => unknown(),
                        }
                    }
                    ("Fn" | "FnOnce", PathArguments::Parenthesized(arguments))
                        if !matches!(arguments.output, ReturnType::Default) =>
                    {
                        match after_element(&arguments.output, &method.sig.generics) {
                            Some(after) => Ok(Parameter::Builder(arguments.inputs.len(), after)),
                            None => Err(format!("is a closure that returns {}", {
                                let ReturnType::Type(_, ty) = &arguments.output else {
                                    return unknown();
                                };
                                format!("`{}`", tokens(ty))
                            })),
                        }
                    }
                    ("Fn", PathArguments::Parenthesized(arguments)) => {
                        let types: Vec<_> = arguments.inputs.iter().collect();
                        let [own @ .., window, cx] = &types[..] else {
                            return unknown();
                        };
                        if tokens(window) != "&mutWindow" || tokens(cx) != "&mutApp" {
                            return unknown();
                        }
                        for ty in own {
                            self.import_all(module, ty);
                        }
                        Ok(Parameter::Event(name_arguments(own)))
                    }
                    _ => unknown(),
                }
            }
            syn::Type::Path(path) => match tokens(ty).as_str() {
                "bool" => Ok(Parameter::Value(Type::Bool)),
                "usize" | "u8" | "u16" | "u32" | "u64" => Ok(Parameter::Value(Type::Integer)),
                "f32" | "f64" => Ok(Parameter::Value(Type::Number)),
                _ => {
                    // Only the value is described: a `None` that means something can't be given.
                    if let Some(inner) = inside(ty, "Option") {
                        return match self.parameter(module, method, name, inner) {
                            Ok(Parameter::Value(ty)) if inside(inner, "Option").is_none() => {
                                Ok(Parameter::Value(ty))
                            }
                            _ => unknown(),
                        };
                    }
                    let generic = method
                        .sig
                        .generics
                        .type_params()
                        .any(|p| path.path.is_ident(&p.ident));
                    let path = segments(&path.path);
                    let choice = self.source.resolve(module, &path);
                    // Of GPUI or `std`, unless the catalog has a type with the same name.
                    let is_own = choice.as_ref().is_some_and(|name| self.source.is_own(name));
                    if !is_own && !generic {
                        match path.last().map(String::as_str) {
                            Some("Duration") => return Ok(Parameter::Value(Type::Duration)),
                            Some("SharedString" | "String") => {
                                return Ok(Parameter::Value(Type::Text));
                            }
                            Some(name) => {
                                if let Some(ty) = type_of_gpui(name) {
                                    return Ok(Parameter::Value(ty));
                                }
                            }
                            None => {}
                        }
                    }
                    let choice = choice
                        .and_then(|name| self.source.enumeration(&name))
                        .and_then(options_of);
                    match choice {
                        Some(options) if !generic => Ok(Parameter::Value(Type::Choice(options))),
                        None if is_own && !generic => match self.item(module, method, ty) {
                            Ok(items) => Ok(Parameter::Item(items)),
                            Err(_) => unknown(),
                        },
                        _ => unknown(),
                    }
                }
            },
            syn::Type::Reference(reference) => {
                if reference.mutability.is_some() {
                    return match tokens(&reference.elem).as_str() {
                        "Window" => Ok(Parameter::Context("window")),
                        "App" | "Context<Self>" => Ok(Parameter::Context("cx")),
                        _ => unknown(),
                    };
                }
                let kept = tokens(&reference.elem);
                let (path, entity) = match inside(&reference.elem, "Entity") {
                    Some(inner) => (segments_of(inner), true),
                    None => (segments_of(&reference.elem), false),
                };
                match path.and_then(|path| self.source.resolve(module, &path)) {
                    Some(name) => {
                        self.import_all(module, &reference.elem);
                        Ok(Parameter::State {
                            ty: kept,
                            name,
                            entity,
                        })
                    }
                    None => unknown(),
                }
            }
            _ => unknown(),
        }
    }

    /// How each option is written, when `argument` is a choice.
    fn options(
        &mut self,
        module: &Name,
        argument: &syn::Type,
        ty: &Type,
    ) -> Option<BTreeMap<String, String>> {
        let Type::Choice(_) = ty else { return None };
        let (ty, code) = match inside(argument, "Option") {
            Some(ty) => (ty, value_code(argument)),
            None => (argument, "{value}".into()),
        };
        self.import_all(module, ty);
        let path = segments_of(ty)?;
        let name = self.source.resolve(module, &path)?;
        let called = &path[path.len() - 1];
        let variants = &self.source.enumeration(&name)?.variants;
        Some(
            variants
                .iter()
                .map(|v| {
                    let option = format!("{called}::{}", v.ident);
                    (
                        snake(&v.ident.to_string()),
                        code.replace("{value}", &option),
                    )
                })
                .collect(),
        )
    }

    /// The value the field of a method has after `new`. It follows the methods that only pass the
    /// argument to another type, such as the unstyled version of the component.
    fn default_of(
        &self,
        owner: &Name,
        method: &ImplItemFn,
        ty: &Type,
        depth: usize,
    ) -> Option<Value> {
        let depth = depth.checked_sub(1)?;
        let methods = self.source.methods(owner);
        let (module, new) = methods
            .iter()
            .find(|(_, method)| method.sig.ident == "new")?;
        let initial = |field: &str| initial_value(new, field);
        match effect(method) {
            Effect::Set(field) => self.literal(module, initial(&field)?, ty),
            Effect::Delegate(field, target) => {
                let Expr::Call(call) = initial(&field)? else {
                    return None;
                };
                let Expr::Path(function) = &*call.func else {
                    return None;
                };
                let mut path = segments(&function.path);
                path.pop();
                let owner = self.source.resolve(module, &path)?;
                let methods = self.source.methods(&owner);
                let (_, method) = methods
                    .iter()
                    .find(|(_, method)| method.sig.ident == target)?;
                self.default_of(&owner, method, ty, depth)
            }
            _ => None,
        }
    }

    fn literal(&self, module: &Name, expression: &Expr, ty: &Type) -> Option<Value> {
        let value = match expression {
            Expr::Lit(literal) => match &literal.lit {
                syn::Lit::Bool(value) => json!(value.value),
                syn::Lit::Int(value) if *ty == Type::Number => {
                    json!(value.base10_parse::<f64>().ok()?)
                }
                syn::Lit::Int(value) => json!(value.base10_parse::<u64>().ok()?),
                syn::Lit::Float(value) => json!(value.base10_parse::<f64>().ok()?),
                _ => json!(text_of(expression)?),
            },
            Expr::MethodCall(call) if call.method == "into" => json!(text_of(&call.receiver)?),
            // An option, such as `Size::Md`. For any other type a name says nothing, like `None`.
            Expr::Path(path) if matches!(ty, Type::Choice(_)) && !path.path.is_ident("None") => {
                json!(snake(segments(&path.path).last()?))
            }
            Expr::Call(call) => {
                let Expr::Path(function) = &*call.func else {
                    return None;
                };
                let mut path = segments(&function.path);
                let called = path.pop()?;
                if called == "Some" {
                    return self.literal(module, call.args.first()?, ty);
                }
                if let Some(value) = measure(&called, call.args.first()) {
                    return ty.accepts(&value).then_some(value);
                }
                if called != "default" {
                    return None;
                }
                let name = self.source.resolve(module, &path)?;
                let variants = &self.source.enumeration(&name)?.variants;
                let is_default =
                    |v: &&syn::Variant| v.attrs.iter().any(|a| a.path().is_ident("default"));
                json!(snake(&variants.iter().find(is_default)?.ident.to_string()))
            }
            _ => return None,
        };
        ty.accepts(&value).then_some(value)
    }

    /// Imports every type in `ty` that a file doesn't already have.
    fn import_all(&mut self, module: &[String], ty: &syn::Type) {
        struct Names(Vec<String>);
        impl Visit<'_> for Names {
            fn visit_path(&mut self, path: &syn::Path) {
                self.0.extend(segments(path).into_iter().next());
                syn::visit::visit_path(self, path);
            }
        }
        let mut names = Names(Vec::new());
        names.visit_type(ty);
        let imports = names
            .0
            .iter()
            .filter_map(|name| self.source.import(module, name));
        self.imports.extend(imports);
    }

    fn add(&mut self, name: &str, kind: Kind, write: Option<Write>) {
        if self.properties.iter().any(|property| property.name == name) {
            return self.skip(name, "there is already a property with this name");
        }
        self.properties.push(Property {
            name: name.to_owned(),
            kind,
        });
        self.write
            .extend(write.map(|write| (name.to_owned(), write)));
    }

    fn skip(&mut self, method: &str, reason: &str) {
        self.skipped.push(Skipped {
            component: self.name[self.name.len() - 1].clone(),
            method: method.to_owned(),
            reason: reason.to_owned(),
        });
    }
}

/// The components of a file that take styles and children, by macro or by `impl`.
#[derive(Default)]
struct Traits {
    styled: BTreeSet<String>,
    parent: BTreeSet<String>,
}

impl Traits {
    fn of(items: &[Item]) -> Self {
        let mut traits = Self::default();
        for item in items {
            let (name, types) = match item {
                Item::Macro(item) => {
                    let text = item.mac.tokens.to_string();
                    let types = text.split(',').map(|name| name.trim().to_owned()).collect();
                    (segments(&item.mac.path).pop(), types)
                }
                Item::Impl(item) => {
                    let name = item
                        .trait_
                        .as_ref()
                        .and_then(|(_, path, _)| segments(path).pop());
                    (
                        name,
                        segments_of(&item.self_ty)
                            .and_then(|mut path| path.pop())
                            .into_iter()
                            .collect(),
                    )
                }
                _ => continue,
            };
            let types: Vec<String> = types;
            match name.as_deref() {
                Some("styled" | "Styled") => traits.styled.extend(types),
                Some("parent" | "ParentElement") => traits.parent.extend(types),
                _ => {}
            }
        }
        traits
    }
}

fn is_component(item: &ItemStruct) -> bool {
    let derives = item
        .attrs
        .iter()
        .filter(|attribute| attribute.path().is_ident("derive"));
    matches!(item.vis, syn::Visibility::Public(_))
        && derives.into_iter().any(|derive| {
            let text = derive.meta.to_token_stream().to_string();
            text.split(|c: char| !c.is_alphanumeric())
                .any(|name| name == "IntoElement")
        })
}

/// The name in `part!(/** docs */ Name, |base, cx| ...)`, the macro of gpui-catalog for a
/// component that only has styles and children.
fn made_by_part(item: &ItemMacro) -> Option<String> {
    if !item.mac.path.is_ident("part") {
        return None;
    }
    item.mac
        .tokens
        .clone()
        .into_iter()
        .find_map(|token| match token {
            proc_macro2::TokenTree::Ident(name) => Some(name.to_string()),
            _ => None,
        })
}

/// Any other macro may be hiding a component.
fn unread_macro(module: &Name, item: &ItemMacro) -> Option<Skipped> {
    let called = segments(&item.mac.path).pop()?;
    let known = ["macro_rules", "styled", "parent"].contains(&called.as_str());
    (!known).then(|| Skipped {
        component: module.join("::"),
        method: String::new(),
        reason: format!("it uses the macro `{called}!`, and what it makes is not read"),
    })
}

fn documentation(attributes: &[syn::Attribute]) -> String {
    let lines = attributes
        .iter()
        .filter_map(|attribute| match &attribute.meta {
            syn::Meta::NameValue(meta) if meta.path.is_ident("doc") => text_of(&meta.value),
            _ => None,
        });
    lines
        .map(|line| line.trim().to_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The arguments besides `self`. One without a name, `_`, keeps it.
fn parameters(method: &ImplItemFn) -> impl Iterator<Item = (String, &syn::Type)> {
    method.sig.inputs.iter().filter_map(|input| match input {
        FnArg::Typed(input) => Some(match &*input.pat {
            Pat::Ident(name) => (name.ident.to_string(), &*input.ty),
            _ => ("_".to_owned(), &*input.ty),
        }),
        FnArg::Receiver(_) => None,
    })
}

/// `fn name(self, ..) -> Self`
fn is_builder(method: &ImplItemFn) -> bool {
    let takes_self = method
        .sig
        .receiver()
        .is_some_and(|this| this.reference.is_none());
    takes_self && returns_self(method)
}

fn returns_self(method: &ImplItemFn) -> bool {
    matches!(&method.sig.output, ReturnType::Type(_, ty) if tokens(&**ty) == "Self")
}

/// `fn name(&self, window, cx)`
fn is_command(method: &ImplItemFn) -> bool {
    let types: Vec<_> = parameters(method).map(|(_, ty)| tokens(ty)).collect();
    method.sig.receiver().is_some()
        && matches!(method.sig.output, ReturnType::Default)
        && types == ["&mutWindow", "&mutApp"]
}

/// Looks for the statement of a builder that uses its argument.
fn effect(method: &ImplItemFn) -> Effect {
    for statement in &method.block.stmts {
        let Stmt::Expr(expression, _) = statement else {
            continue;
        };
        match expression {
            Expr::Assign(assign) => {
                let Some(field) = own_field(&assign.left) else {
                    continue;
                };
                return match &*assign.right {
                    Expr::MethodCall(call)
                        if own_field(&call.receiver).as_ref() == Some(&field) =>
                    {
                        Effect::Delegate(field, call.method.to_string())
                    }
                    _ => Effect::Set(field),
                };
            }
            Expr::MethodCall(call) if call.method == "push" => {
                if let Some(field) = own_field(&call.receiver) {
                    return Effect::Push(field);
                }
            }
            _ => {}
        }
    }
    Effect::Unknown
}

/// `field` in `self.field`.
fn own_field(expression: &Expr) -> Option<String> {
    let Expr::Field(field) = expression else {
        return None;
    };
    let Expr::Path(base) = &*field.base else {
        return None;
    };
    match &field.member {
        syn::Member::Named(name) if base.path.is_ident("self") => Some(name.to_string()),
        _ => None,
    }
}

/// The value of a field in the `Self { .. }` that `new` ends with.
fn initial_value<'a>(new: &'a ImplItemFn, field: &str) -> Option<&'a Expr> {
    let Some(Stmt::Expr(Expr::Struct(created), None)) = new.block.stmts.last() else {
        return None;
    };
    let is_field =
        |f: &&syn::FieldValue| matches!(&f.member, syn::Member::Named(name) if name == field);
    created
        .fields
        .iter()
        .find(is_field)
        .map(|field| &field.expr)
}

/// The options of an `enum` without data.
fn options_of(item: &ItemEnum) -> Option<Vec<String>> {
    let plain = item
        .variants
        .iter()
        .all(|variant| variant.fields.is_empty());
    plain.then(|| {
        item.variants
            .iter()
            .map(|v| snake(&v.ident.to_string()))
            .collect()
    })
}

/// A closure doesn't name its arguments, so the name comes from the type: `reason` for
/// `DialogChangeReason`, and `value` for those that say nothing.
fn name_arguments(types: &[&syn::Type]) -> Vec<Argument> {
    let mut arguments: Vec<Argument> = Vec::new();
    for ty in types {
        let ty = tokens(ty);
        let last = snake(ty.trim_start_matches('&'));
        let last = last.rsplit('_').next().unwrap_or_default();
        let plain = matches!(
            ty.trim_start_matches('&'),
            "SharedString" | "String" | "str"
        );
        let is_name =
            ty.contains(char::is_uppercase) && last.chars().all(|c| c.is_ascii_lowercase());
        let mut name = if is_name && !plain { last } else { "value" }.to_owned();
        if arguments.iter().any(|argument| argument.name == name) {
            name = format!("{name}_{}", arguments.len());
        }
        arguments.push(Argument { name, ty });
    }
    arguments
}

/// The type of a color or a length of GPUI, by the units that fit in it.
fn type_of_gpui(name: &str) -> Option<Type> {
    let units = match name {
        "Pixels" => Unit::PIXELS,
        "Rems" => Unit::REMS,
        "AbsoluteLength" => Unit::ABSOLUTE,
        "DefiniteLength" => Unit::DEFINITE,
        "Length" => Unit::ALL,
        "Hsla" | "Rgba" => return Some(Type::Color),
        _ => return None,
    };
    Some(Type::Length(units.to_vec()))
}

/// The value of `px(12.)` or `Duration::from_secs(5)`, by the name of the function.
fn measure(function: &str, argument: Option<&Expr>) -> Option<Value> {
    if function == "auto" {
        return Some(json!(Length::Auto));
    }
    let Some(Expr::Lit(literal)) = argument else {
        return None;
    };
    let (float, whole) = match &literal.lit {
        syn::Lit::Float(value) => (value.base10_parse().ok()?, None),
        syn::Lit::Int(value) => (value.base10_parse().ok()?, value.base10_parse::<u64>().ok()),
        _ => return None,
    };
    Some(match function {
        "px" => json!(Length::Px(float)),
        "rems" => json!(Length::Rem(float)),
        "relative" => json!(Length::Relative(float)),
        "rgb" => json!(format!("#{:06x}", whole?)),
        "rgba" => json!(format!("#{:08x}", whole?)),
        "from_millis" => json!(Duration::Ms(whole?)),
        "from_secs" => json!(Duration::Ms(whole? * 1000)),
        _ => return None,
    })
}

/// What to add to an element for a closure to return it, or `None` when it doesn't return one.
fn after_element(output: &ReturnType, generics: &syn::Generics) -> Option<&'static str> {
    let ReturnType::Type(_, ty) = output else {
        return None;
    };
    let name = tokens(ty);
    if name == "AnyElement" {
        return Some(".into_any_element()");
    }
    let is_element = |bound: &TypeParamBound| {
        matches!(bound, TypeParamBound::Trait(bound)
            if bound.path.segments.last().is_some_and(|last| last.ident == "IntoElement"))
    };
    let declared = generics
        .type_params()
        .any(|p| p.ident == name && p.bounds.iter().any(is_element));
    let in_where = generics.where_clause.iter().any(|clause| {
        clause.predicates.iter().any(|predicate| {
            matches!(predicate, syn::WherePredicate::Type(p)
                if tokens(&p.bounded_ty) == name && p.bounds.iter().any(is_element))
        })
    });
    (declared || in_where).then_some("")
}

/// How a value is written where a `ty` is expected.
fn value_code(ty: &syn::Type) -> String {
    if let Some(ty) = inside(ty, "Option") {
        return format!("Some({})", value_code(ty));
    }
    let name = segments_of(ty).and_then(|mut path| path.pop());
    match name.as_deref() {
        Some("Hsla" | "SharedString" | "String") => "{value}.into()".into(),
        _ => "{value}".into(),
    }
}

/// `T` in `Vec<T>`, `impl Into<Vec<T>>` or `impl IntoIterator<Item = T>`. The three take a `vec!`.
fn items_of(ty: &syn::Type) -> Option<&syn::Type> {
    let syn::Type::ImplTrait(of) = ty else {
        return inside(ty, "Vec");
    };
    let TypeParamBound::Trait(bound) = of.bounds.first()? else {
        return None;
    };
    let last = bound.path.segments.last()?;
    let PathArguments::AngleBracketed(arguments) = &last.arguments else {
        return None;
    };
    match (last.ident.to_string().as_str(), arguments.args.first()?) {
        ("Into", GenericArgument::Type(ty)) => inside(ty, "Vec"),
        ("IntoIterator", GenericArgument::AssocType(item)) if item.ident == "Item" => {
            Some(&item.ty)
        }
        _ => None,
    }
}

/// `T` in `Entity<T>`, with `wrapper` as `Entity`.
fn inside<'a>(ty: &'a syn::Type, wrapper: &str) -> Option<&'a syn::Type> {
    let syn::Type::Path(path) = ty else {
        return None;
    };
    let last = path
        .path
        .segments
        .last()
        .filter(|last| last.ident == wrapper)?;
    let PathArguments::AngleBracketed(arguments) = &last.arguments else {
        return None;
    };
    match arguments.args.first()? {
        GenericArgument::Type(ty) => Some(ty),
        _ => None,
    }
}

fn segments_of(ty: &syn::Type) -> Option<Vec<String>> {
    match ty {
        syn::Type::Path(path) => Some(segments(&path.path)),
        _ => None,
    }
}

/// The code of a type, without the spaces between its tokens.
fn tokens(ty: &impl ToTokens) -> String {
    ty.to_token_stream().to_string().replace(' ', "")
}

/// `focus_visible` from `FocusVisible`.
pub(crate) fn snake(name: &str) -> String {
    let mut snake = String::new();
    for c in name.chars() {
        if c.is_uppercase() && !snake.is_empty() {
            snake.push('_');
        }
        snake.extend(c.to_lowercase());
    }
    snake
}
