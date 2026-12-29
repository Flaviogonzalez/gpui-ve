//! The functions of the code by the type they are of, because following it asks for them all the
//! time.

use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use syn::{Expr, ImplItem, Item, ItemStruct, TraitItem, Type, visit::Visit};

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
    /// What those say of each method, with what they ask for.
    wide_constants: Vec<(String, Constant<'a>)>,
    widely: BTreeMap<String, Vec<(BTreeSet<String>, Function<'a>)>>,
    /// Whether something of the code depends on who has each thing and until when.
    pub counts: bool,
    /// Whether who has each `RefCell` matters.
    pub borrows: bool,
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
            widely: BTreeMap::new(),
            wide_constants: Vec::new(),
            counts: false,
            borrows: false,
        };
        let mut counts = Counts::default();
        for (module, content) in &source.modules {
            for item in &content.items {
                if module.first().is_none_or(|it| it != "std") {
                    counts.visit_item(item);
                }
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
        index.counts = counts.counts || counts.borrows;
        index.borrows = counts.borrows;
        index
    }

    fn add(&mut self, module: &'a Name, block: &'a syn::ItemImpl) {
        let (home, ty) = self.source.written_behind(module, bare(&block.self_ty));
        let path = path_of(ty);
        let name = match (path, bare(ty)) {
            (Some(ty), _) => {
                let name = self.name(home, &segments(ty));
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
                for item in &block.items {
                    if let ImplItem::Const(it) = item {
                        let constant = Constant {
                            module,
                            of: Some(&*block.self_ty),
                            this: None,
                            block: Some(block),
                            ty: &it.ty,
                            value: &it.expr,
                        };
                        self.wide_constants.push((it.ident.to_string(), constant));
                    }
                    if let ImplItem::Fn(function) = item
                        && is_here(&function.attrs)
                    {
                        let name = function.sig.ident.to_string();
                        let function = Function {
                            module,
                            this: None,
                            of: Some(of.clone()),
                            block: Some(block),
                            sig: &function.sig,
                            body: &function.block,
                            generics: Default::default(),
                        };
                        let all = self.widely.entry(name).or_default();
                        all.push((bounds.clone(), function));
                    }
                }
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
        let is_said = |of: &str| {
            let mut types = types.iter().filter_map(|ty| self.types.get(ty));
            types.any(|ty| ty.has.contains(of))
        };
        let mut widely = self.widely.get(name).into_iter().flatten();
        let widely = widely.find(|it| it.0.iter().all(|it| has(it) || is_said(it)));
        if let Some((_, function)) = widely {
            return Some(function);
        }
        self.traits.get(name)?.iter().find(|function| {
            let of = function.of.as_deref().unwrap_or_default();
            let mut blanket = self.blanket.get(of).into_iter().flatten();
            is_said(of) || blanket.any(|it| it.iter().all(|it| has(it) || is_said(it)))
        })
    }

    pub fn constant(&self, ty: &Name, name: &str) -> Option<Constant<'a>> {
        let own = self.types.get(ty).and_then(|methods| {
            methods.constants.get(name).cloned().or_else(|| {
                let mut has = methods.has.iter();
                has.find_map(|of| self.values.get(&(of.clone(), name.to_owned())).cloned())
            })
        });
        // The one of an `impl` that is for everything.
        own.or_else(|| {
            let mut all = self.wide_constants.iter();
            all.find(|it| it.0 == name).map(|it| it.1.clone())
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
                "Copy" | "PartialEq" | "PartialOrd" | "Ord" | "Default" | "Debug" | "Hash"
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

/// Looks for what depends on when each thing is let go.
#[derive(Default)]
struct Counts {
    counts: bool,
    /// It asks if someone has a `RefCell`.
    borrows: bool,
}

impl<'ast> Visit<'ast> for Counts {
    fn visit_item_impl(&mut self, it: &'ast syn::ItemImpl) {
        let of = it.trait_.as_ref();
        self.counts |= of.is_some_and(|(_, path, _)| path.is_ident("Drop"));
        syn::visit::visit_item_impl(self, it);
    }

    fn visit_expr_method_call(&mut self, it: &'ast syn::ExprMethodCall) {
        let names = ["try_lock", "try_read", "try_write", "is_poisoned"];
        self.counts |= names.iter().any(|name| it.method == name);
        self.borrows |= it.method == "try_borrow" || it.method == "try_borrow_mut";
        syn::visit::visit_expr_method_call(self, it);
    }

    fn visit_item_use(&mut self, it: &'ast syn::ItemUse) {
        let text = quote::quote!(#it).to_string();
        let names = ["thread", "mpsc"];
        let mut words = text.split(|it: char| !it.is_alphanumeric() && it != '_');
        self.counts |= words.any(|word| names.contains(&word));
    }

    fn visit_path(&mut self, it: &'ast syn::Path) {
        let names = [
            "strong_count",
            "weak_count",
            "try_unwrap",
            "make_mut",
            "get_mut",
            "into_inner",
            "unwrap_or_clone",
            "DropGuard",
            "Weak",
            "BufWriter",
            "LineWriter",
            "thread",
            "mpsc",
        ];
        let mut segments = it.segments.iter();
        self.counts |= segments.any(|it| names.iter().any(|name| it.ident == name));
        syn::visit::visit_path(self, it);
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
