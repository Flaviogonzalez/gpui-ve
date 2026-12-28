//! The functions of the code by the type they are of, because following it asks for them all the
//! time.

use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use syn::{Expr, ImplItem, Item, ItemStruct, TraitItem, Type};

use super::{
    plain::is_here,
    ty::{ARRAY, SLICE, TUPLE, Ty},
    value::Function,
};
use crate::read::source::{Name, Source, segments};

pub struct Index<'a> {
    pub source: &'a Source,
    types: BTreeMap<Name, Methods<'a>>,
    /// The methods that the traits of the code write themselves.
    traits: BTreeMap<String, Vec<Function<'a>>>,
    /// And their constants, by the trait and their name.
    values: BTreeMap<(String, String), Constant<'a>>,
    /// The traits that are for everything that has some others.
    blanket: BTreeMap<String, Vec<BTreeSet<String>>>,
}

/// Where it is, its type and what it is worth.
#[derive(Clone)]
pub struct Constant<'a> {
    pub module: &'a Name,
    /// The type it is of, which is its `Self`.
    pub of: Option<&'a Type>,
    /// The same, where it is asked for.
    pub this: Option<Rc<Ty>>,
    pub block: Option<&'a syn::ItemImpl>,
    pub ty: &'a Type,
    pub value: &'a Expr,
}

/// A type that an `impl` says, with where it is.
pub type Associated<'a> = (&'a Name, &'a Type, &'a syn::ItemImpl);

#[derive(Default)]
struct Methods<'a> {
    functions: BTreeMap<String, Vec<Function<'a>>>,
    constants: BTreeMap<String, Constant<'a>>,
    /// The types that its traits ask for, such as the `Item` of an `Iterator`.
    types: BTreeMap<String, Associated<'a>>,
    /// The traits it has.
    has: BTreeSet<String>,
}

impl<'a> Index<'a> {
    pub fn new(source: &'a Source) -> Self {
        let mut index = Self {
            source,
            types: BTreeMap::new(),
            traits: BTreeMap::new(),
            values: BTreeMap::new(),
            blanket: BTreeMap::new(),
        };
        for (module, content) in &source.modules {
            for item in &content.items {
                match item {
                    Item::Impl(block) if is_here(&block.attrs) => index.add(module, block),
                    Item::Trait(item) => {
                        for method in &item.items {
                            if let TraitItem::Const(constant) = method
                                && let Some((_, value)) = &constant.default
                            {
                                let name = (item.ident.to_string(), constant.ident.to_string());
                                let ty = &constant.ty;
                                index.values.insert(
                                    name,
                                    Constant {
                                        module,
                                        of: None,
                                        this: None,
                                        block: None,
                                        ty,
                                        value,
                                    },
                                );
                            }
                            let TraitItem::Fn(method) = method else {
                                continue;
                            };
                            let Some(block) = &method.default else {
                                continue;
                            };
                            let name = method.sig.ident.to_string();
                            index.traits.entry(name).or_default().push(Function {
                                module,
                                this: None,
                                of: Some(item.ident.to_string()),
                                block: None,
                                sig: &method.sig,
                                body: block,
                                generics: Default::default(),
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        index
    }

    fn add(&mut self, module: &'a Name, block: &'a syn::ItemImpl) {
        let path = path_of(&block.self_ty);
        let name = match (path, bare(&block.self_ty)) {
            (Some(ty), _) => {
                let name = self.name(module, &segments(ty));
                // A type of another crate goes by its name.
                name.unwrap_or_else(|| segments(ty).split_off(ty.segments.len() - 1))
            }
            (None, Type::Slice(_)) => vec![SLICE.to_owned()],
            (None, Type::Array(_)) => vec![ARRAY.to_owned()],
            (None, Type::Tuple(_)) => vec![TUPLE.to_owned()],
            _ => return,
        };
        let of = block.trait_.as_ref();
        let of = of.and_then(|(_, path, _)| segments(path).pop());
        if let (Some(of), Some(generic)) = (&of, path.and_then(syn::Path::get_ident)) {
            let is_it = |it: &&syn::TypeParam| it.ident == *generic;
            if let Some(generic) = block.generics.type_params().find(is_it) {
                let bounds = bounds(generic, &block.generics);
                self.blanket.entry(of.clone()).or_default().push(bounds);
                return;
            }
        }
        let this = Rc::new(Ty {
            name: name.clone(),
            args: Vec::new(),
        });
        let methods = self.types.entry(name).or_default();
        methods.has.extend(of.clone());
        for item in &block.items {
            match item {
                ImplItem::Fn(function) if is_here(&function.attrs) => {
                    let name = function.sig.ident.to_string();
                    let functions = methods.functions.entry(name).or_default();
                    functions.push(Function {
                        module,
                        this: Some(this.clone()),
                        of: of.clone(),
                        block: Some(block),
                        sig: &function.sig,
                        body: &function.block,
                        generics: Default::default(),
                    });
                }
                ImplItem::Const(item) => {
                    let name = item.ident.to_string();
                    let (ty, value) = (&item.ty, &item.expr);
                    let of = Some(&*block.self_ty);
                    let constant = Constant {
                        module,
                        of,
                        this: None,
                        block: Some(block),
                        ty,
                        value,
                    };
                    methods.constants.insert(name, constant);
                }
                ImplItem::Type(item) => {
                    let name = item.ident.to_string();
                    methods.types.insert(name, (module, &item.ty, block));
                }
                _ => {}
            }
        }
    }

    /// Where a type written in `module` is, without its aliases.
    pub fn name(&self, module: &Name, path: &[String]) -> Option<Name> {
        let name = self.source.resolve(module, path)?;
        Some(self.source.behind_alias(name).0)
    }

    /// All with this name, first the ones of the type itself.
    pub fn functions(&self, ty: &Name, name: &str) -> Vec<&Function<'a>> {
        let found = self.types.get(ty).and_then(|it| it.functions.get(name));
        let mut found: Vec<_> = found.into_iter().flatten().collect();
        found.sort_by_key(|function| function.of.is_some());
        found
    }

    /// The method that a trait of the code gives to these types, or to whatever has what
    /// `has` says.
    pub fn of_traits(
        &self,
        name: &str,
        types: &[Name],
        has: impl Fn(&str) -> bool,
    ) -> Option<&Function<'a>> {
        self.traits.get(name)?.iter().find(|function| {
            let of = function.of.as_deref().unwrap_or_default();
            let is_said = |of: &str| {
                let mut types = types.iter().filter_map(|ty| self.types.get(ty));
                types.any(|ty| ty.has.contains(of))
            };
            let mut blanket = self.blanket.get(of).into_iter().flatten();
            is_said(of) || blanket.any(|it| it.iter().all(|it| has(it) || is_said(it)))
        })
    }

    pub fn constant(&self, ty: &Name, name: &str) -> Option<Constant<'a>> {
        let methods = self.types.get(ty)?;
        methods.constants.get(name).cloned().or_else(|| {
            let mut has = methods.has.iter();
            has.find_map(|of| self.values.get(&(of.clone(), name.to_owned())).cloned())
        })
    }

    pub fn ty(&self, of: &Name, name: &str) -> Option<Associated<'a>> {
        self.types.get(of)?.types.get(name).copied()
    }

    /// Whether a name is the one of a trait of the code.
    pub fn is_trait(&self, module: &Name, path: &[String]) -> bool {
        let name = self.source.resolve(module, path);
        name.is_some_and(|name| {
            let found = self.source.item(&name, |item| match item {
                Item::Trait(it) if it.ident == *name.last()? => Some(()),
                _ => None,
            });
            found.is_some()
        })
    }

    /// Whether a type has a trait, by its name.
    pub fn has(&self, ty: &Name, of: &str) -> bool {
        self.types.get(ty).is_some_and(|it| it.has.contains(of))
            || matches!(
                of,
                "Copy" | "PartialEq" | "PartialOrd" | "Ord" | "Default" | "Debug"
            ) && self.derives(ty, of)
    }

    fn derives(&self, ty: &Name, of: &str) -> bool {
        let attributes = match (self.structure(ty), self.source.enumeration(ty)) {
            (Some(item), _) => &item.attrs,
            (_, Some(item)) => &item.attrs,
            _ => return false,
        };
        attributes.iter().any(|it| {
            let mut found = false;
            if it.path().is_ident("derive") {
                it.parse_nested_meta(|meta| {
                    found |= segments(&meta.path).last().is_some_and(|it| it == of);
                    Ok(())
                })
                .ok();
            }
            found
        })
    }

    pub fn structure(&self, name: &Name) -> Option<&'a ItemStruct> {
        self.source.item(name, |item| match item {
            Item::Struct(item) if item.ident == name.last()? => Some(item),
            _ => None,
        })
    }
}

/// The traits that a type has to have to be this generic one.
fn bounds(generic: &syn::TypeParam, all: &syn::Generics) -> BTreeSet<String> {
    let clauses = all.where_clause.iter().flat_map(|it| &it.predicates);
    let clauses = clauses.filter_map(|it| match it {
        syn::WherePredicate::Type(it) => {
            let is_it = path_of(&it.bounded_ty)?.is_ident(&generic.ident);
            is_it.then_some(&it.bounds)
        }
        _ => None,
    });
    let bounds = generic.bounds.iter().chain(clauses.flatten());
    let bounds = bounds.filter_map(|it| match it {
        syn::TypeParamBound::Trait(it) => segments(&it.path).pop(),
        _ => None,
    });
    bounds.filter(|it| it != "Sized" && it != "Clone").collect()
}

/// Without the references around it.
pub fn bare(mut ty: &Type) -> &Type {
    loop {
        ty = match ty {
            Type::Reference(it) => &it.elem,
            Type::Group(it) => &it.elem,
            Type::Paren(it) => &it.elem,
            _ => return ty,
        };
    }
}

pub fn path_of(ty: &Type) -> Option<&syn::Path> {
    match ty {
        Type::Path(ty) => Some(&ty.path),
        Type::Reference(ty) => path_of(&ty.elem),
        Type::Group(ty) => path_of(&ty.elem),
        Type::Paren(ty) => path_of(&ty.elem),
        _ => None,
    }
}
