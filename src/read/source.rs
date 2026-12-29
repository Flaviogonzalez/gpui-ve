//! The Rust files of a catalog and of the crates it uses, and where each name in them leads.
//!
//! It follows modules, `use`, re-exports and type aliases. The macros that
//! are written in them are expanded.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use syn::{
    Expr, GenericArgument, ImplItem, ImplItemFn, Item, ItemEnum, ItemImpl, ItemMod, Lit, Meta,
    PathArguments, Type, TypeParamBound, UseTree,
};

use super::macros::Macros;

/// What `run/std/mod.rs` says.
const STD: [(&str, &str); 25] = [
    ("ascii", include_str!("../run/std/ascii.rs")),
    ("backtrace", include_str!("../run/std/backtrace.rs")),
    ("cell", include_str!("../run/std/cell.rs")),
    ("cmp", include_str!("../run/std/cmp.rs")),
    ("collections", include_str!("../run/std/collections.rs")),
    ("env", include_str!("../run/std/env.rs")),
    ("ffi", include_str!("../run/std/ffi.rs")),
    ("fmt", include_str!("../run/std/fmt.rs")),
    ("fs", include_str!("../run/std/fs.rs")),
    ("hint", include_str!("../run/std/hint.rs")),
    ("io", include_str!("../run/std/io.rs")),
    ("mem", include_str!("../run/std/mem.rs")),
    ("net", include_str!("../run/std/net.rs")),
    ("num", include_str!("../run/std/num.rs")),
    ("ops", include_str!("../run/std/ops.rs")),
    ("os::raw", include_str!("../run/std/raw.rs")),
    ("os::windows::ffi", include_str!("../run/std/windows.rs")),
    ("panic", include_str!("../run/std/panic.rs")),
    ("path", include_str!("../run/std/path.rs")),
    ("process", include_str!("../run/std/process.rs")),
    ("slice", include_str!("../run/std/slice.rs")),
    ("str", include_str!("../run/std/str.rs")),
    ("sync", include_str!("../run/std/sync.rs")),
    ("sync::mpsc", include_str!("../run/std/mpsc.rs")),
    ("thread", include_str!("../run/std/thread.rs")),
];

/// The path of a name, with its module: `components::button::Button`.
pub type Name = Vec<String>;

/// A module that is in another file.
#[derive(Clone, Debug)]
pub struct Declared {
    pub name: String,
    /// What its `#[path]` says.
    path: Option<PathBuf>,
}

impl Declared {
    /// Nothing when it is written there.
    pub fn of(item: &ItemMod) -> Option<Self> {
        let path = item
            .attrs
            .iter()
            .find_map(|attribute| match &attribute.meta {
                Meta::NameValue(meta) if meta.path.is_ident("path") => {
                    text_of(&meta.value).map(PathBuf::from)
                }
                _ => None,
            });
        item.content.is_none().then(|| Self {
            name: item.ident.to_string(),
            path,
        })
    }

    /// The file it is in, when `file` is the one that declares it.
    pub fn find(&self, file: &Path, is_root: bool) -> Option<PathBuf> {
        let folder = file.parent().unwrap_or(Path::new(""));
        if let Some(path) = &self.path {
            return Some(folder.join(path)).filter(|file| file.is_file());
        }
        // The submodules of `a/mod.rs` are in `a`, and those of `a.rs` too. Those of the root of a
        // crate are next to it.
        let children = if is_root || file.file_name().is_some_and(|name| name == "mod.rs") {
            folder.to_owned()
        } else {
            file.with_extension("")
        };
        let name = &self.name;
        let files = [
            children.join(format!("{name}.rs")),
            children.join(name).join("mod.rs"),
        ];
        files.into_iter().find(|file| file.is_file())
    }
}

#[derive(Default)]
pub struct Module {
    pub items: Vec<Item>,
    /// By the name they have in this module. The path is as it was written.
    uses: BTreeMap<String, Vec<String>>,
    /// The names of `uses` that other modules can see through this one.
    exported: Vec<String>,
    globs: Vec<Vec<String>>,
}

#[derive(Default)]
pub struct Source {
    /// The modules of the catalog, by their path. Those of another crate start with its name.
    pub modules: BTreeMap<Name, Module>,
    pub crates: BTreeSet<String>,
    /// Where each module was read.
    pub files: BTreeMap<Name, PathBuf>,
    /// The folder with the `Cargo.toml`.
    pub project: Option<PathBuf>,
}

impl Source {
    /// Reads the folders of `root` that have a `mod.rs`. Each one is a module of the crate.
    pub fn open(root: &Path) -> io::Result<Self> {
        let whole = std::path::absolute(root)?;
        let project = whole.ancestors().find(|it| it.join("Cargo.toml").is_file());
        let mut source = Self {
            project: project.map(Path::to_owned),
            ..Self::default()
        };
        for entry in fs::read_dir(root)? {
            let folder = entry?.path();
            let file = folder.join("mod.rs");
            if file.is_file() {
                let name = folder.file_name().unwrap_or_default().to_string_lossy();
                source.add_file(vec![name.into_owned()], &file)?;
            }
        }
        Ok(source)
    }

    pub fn macros(&self) -> Macros {
        let mut macros = Macros::default();
        for (name, module) in &self.modules {
            for item in &module.items {
                if let Item::Macro(item) = item {
                    macros.add(name, item);
                }
            }
        }
        macros
    }

    /// Changes the macros of the catalog that are in its modules for what they make.
    pub fn expand(&mut self) {
        let macros = self.macros();
        for (name, module) in &mut self.modules {
            module.items = macros.items(name, std::mem::take(&mut module.items));
        }
    }

    /// Reads another crate, from the file that is its root.
    pub fn add_crate(&mut self, name: &str, root: &Path) -> io::Result<()> {
        self.crates.insert(name.to_owned());
        self.add_file(vec![name.to_owned()], root)
    }

    /// The part of the standard library that is followed as any other code.
    pub fn add_std(&mut self) {
        let mut own = Self::default();
        for (name, code) in STD {
            let parsed = syn::parse_file(code).expect("it is Rust");
            let path = std::iter::once("std").chain(name.split("::"));
            let path: Name = path.map(str::to_owned).collect();
            // The ones around it can have nothing of their own.
            for end in 1..path.len() {
                own.modules.entry(path[..end].to_vec()).or_default();
            }
            own.add(path, parsed.items);
        }
        own.expand();
        own.modules.remove(&Vec::new());
        self.crates.insert("std".to_owned());
        self.modules.extend(own.modules);
    }

    /// The crate a module is in, as the start of its path. The catalog has none.
    fn crate_of<'a>(&self, module: &'a [String]) -> &'a [String] {
        match module.first() {
            Some(first) if self.crates.contains(first) => &module[..1],
            _ => &[],
        }
    }

    /// The file that a module is written in.
    pub fn file_of(&self, module: &[String]) -> Option<PathBuf> {
        let mut around = (0..=module.len()).rev();
        let file = around.find_map(|it| self.files.get(&module[..it]))?;
        std::path::absolute(file).ok()
    }

    /// The same, as the compiler says it.
    pub fn short_file_of(&self, module: &[String]) -> String {
        let Some(whole) = self.file_of(module) else {
            return String::new();
        };
        let project = self.project.as_deref().unwrap_or(Path::new(""));
        let inside = whole.strip_prefix(project).unwrap_or(&whole);
        inside.to_string_lossy().into_owned()
    }

    /// Whether a name is of the catalog, and not of another crate.
    pub fn is_own(&self, name: &[String]) -> bool {
        self.crate_of(name).is_empty()
    }

    pub fn add_file(&mut self, name: Name, file: &Path) -> io::Result<()> {
        let text = fs::read_to_string(file)?;
        let parsed = syn::parse_file(&text)
            .map_err(|error| io::Error::other(format!("{}: {error}", file.display())))?;
        let is_root = name.len() == 1 && !self.is_own(&name);
        self.files.insert(name.clone(), file.to_owned());
        for declared in self.add(name.clone(), parsed.items) {
            // A module of tests or of another platform may be missing.
            if let Some(file) = declared.find(file, is_root) {
                self.add_file([name.clone(), vec![declared.name]].concat(), &file)?;
            }
        }
        Ok(())
    }

    /// Adds a module, and returns those it declares in other files.
    pub fn add(&mut self, name: Name, items: Vec<Item>) -> Vec<Declared> {
        let mut module = Module::default();
        let mut files = Vec::new();
        for item in items {
            match item {
                Item::Use(item) => {
                    let public = !matches!(item.vis, syn::Visibility::Inherited);
                    module.add_use(&item.tree, Vec::new(), public);
                }
                Item::Mod(item) => {
                    files.extend(Declared::of(&item));
                    if let Some((_, items)) = item.content {
                        self.add([name.clone(), vec![item.ident.to_string()]].concat(), items);
                    }
                }
                Item::Union(item) => module.items.push(as_structure(item)),
                item => module.items.push(item),
            }
        }
        // The root, where the paths that start with `crate` begin.
        self.modules.entry(Vec::new()).or_default();
        self.modules.insert(name, module);
        files
    }

    /// Where a path written in `module` leads, following what is re-exported. `None` when it is
    /// in none of the files that were read.
    pub fn resolve(&self, module: &[String], path: &[String]) -> Option<Name> {
        self.follow(module, path, &mut BTreeMap::new())
    }

    /// The variant that a name of `module` is, because of a `use Enum::*` or a
    /// `use Enum::Variant`.
    pub fn variant(&self, module: &[String], name: &str) -> Option<Name> {
        let here = self.modules.get(module)?;
        let named = here.uses.get(name).and_then(|used| {
            let (variant, ty) = used.split_last()?;
            Some((self.resolve(module, ty)?, variant.as_str()))
        });
        let all = here
            .globs
            .iter()
            .filter_map(|glob| self.resolve(module, glob));
        let all = all.map(|ty| (ty, name));
        named.into_iter().chain(all).find_map(|(ty, variant)| {
            let (ty, _) = self.behind_alias(ty);
            let mut variants = self.enumeration(&ty)?.variants.iter();
            let is_there = variants.any(|it| it.ident == variant);
            is_there.then(|| [ty, vec![variant.to_owned()]].concat())
        })
    }

    /// A path that is of another crate, with the names it has there.
    pub fn foreign(&self, module: &[String], path: &[String]) -> Name {
        let here = self.modules.get(module);
        let used = path.first().and_then(|first| here?.uses.get(first));
        match used {
            Some(used) => [used, &path[1..]].concat(),
            None => path.to_vec(),
        }
    }

    /// `found` is what was already looked for. Modules import each other with globs, so what is
    /// still being looked for is there too, as not found.
    fn follow(
        &self,
        module: &[String],
        path: &[String],
        found: &mut BTreeMap<(Name, Name), Option<Name>>,
    ) -> Option<Name> {
        let key = (module.to_vec(), path.to_vec());
        if let Some(known) = found.get(&key) {
            return known.clone();
        }
        found.insert(key.clone(), None);
        let name = self.search(module, path, found);
        found.insert(key, name.clone());
        name
    }

    fn search(
        &self,
        module: &[String],
        path: &[String],
        found: &mut BTreeMap<(Name, Name), Option<Name>>,
    ) -> Option<Name> {
        let (first, rest) = path.split_first()?;
        let base = match first.as_str() {
            "crate" => self.crate_of(module).to_vec(),
            "self" => module.to_vec(),
            "super" => module.split_last()?.1.to_vec(),
            _ => {
                let here = self.modules.get(module)?;
                let own = [module, std::slice::from_ref(first)].concat();
                if here.defines(first) || self.modules.contains_key(&own) {
                    own
                } else if self.crates.contains(first) {
                    vec![first.clone()]
                } else if let Some(used) = here.uses.get(first) {
                    // `use gpui::gpui` would come back here.
                    if used.first() == Some(first) {
                        return None;
                    }
                    self.follow(module, used, found)?
                } else {
                    let mut globs = here.globs.iter();
                    globs.find_map(|glob| {
                        let from = self.follow(module, glob, found)?;
                        (from != module)
                            .then(|| self.follow(&from, std::slice::from_ref(first), found))?
                    })?
                }
            }
        };
        match rest {
            [] => Some(base),
            _ if self.modules.contains_key(&base) => {
                if rest[0] == "super" || rest[0] == "self" {
                    return self.follow(&base, rest, found);
                }
                let next = self.follow(&base, &rest[..1], found)?;
                if rest.len() == 1 {
                    return Some(next);
                }
                let mut path = vec!["self".to_owned()];
                path.extend_from_slice(&rest[1..]);
                self.follow(&next, &path, found)
            }
            // `Type::function`: the type is as far as it goes.
            _ => Some(base),
        }
    }

    /// The path to use `name`, as `module` sees it, in another file of the crate. `None` when it
    /// comes from GPUI or the prelude, which every file already has.
    pub fn import(&self, module: &[String], name: &str) -> Option<String> {
        let here = self.modules.get(module)?;
        if here.exported.iter().any(|exported| exported == name) {
            return Some(format!("crate::{}::{name}", module.join("::")));
        }
        if let Some(defined) = self.resolve(module, &[name.to_owned()]) {
            let path = self.shortest(&defined).join("::");
            return match self.crate_of(&defined).first().map(String::as_str) {
                None => Some(format!("crate::{path}")),
                Some("gpui") => None,
                Some(_) => Some(path),
            };
        }
        let used = here.uses.get(name)?;
        (used.first()? != "gpui").then(|| used.join("::"))
    }

    /// The path closest to the root that leads to the same place. The file where something is
    /// defined is often private, and one of the modules above exports it.
    fn shortest(&self, defined: &Name) -> Name {
        let Some(name) = defined.last() else {
            return defined.clone();
        };
        (1..defined.len())
            .map(|depth| [&defined[..depth], std::slice::from_ref(name)].concat())
            .find(|path| {
                let (name, module) = path.split_last().expect("it has at least the name");
                self.resolve(module, std::slice::from_ref(name)).as_ref() == Some(defined)
            })
            .unwrap_or_else(|| defined.clone())
    }

    /// What a type is called without its aliases, and the arguments the alias gives it.
    pub fn behind_alias(&self, name: Name) -> (Name, Option<Type>) {
        let alias = self.item(&name, |item| match item {
            Item::Type(alias) if alias.ident == name.last()? => Some(&*alias.ty),
            _ => None,
        });
        match alias {
            Some(ty @ Type::Path(path)) => {
                let segments: Vec<_> = segments(&path.path);
                match self.resolve(&name[..name.len() - 1], &segments) {
                    Some(target) if target != name => (target, Some(ty.clone())),
                    _ => (name, None),
                }
            }
            _ => (name, None),
        }
    }

    /// The type that is written where others have an alias of it, and the module it is in.
    pub fn written_behind<'a>(
        &'a self,
        mut module: &'a Name,
        mut ty: &'a Type,
    ) -> (&'a Name, &'a Type) {
        // An alias of itself doesn't compile, but it can be there while it is written.
        for _ in 0..16 {
            let Type::Path(path) = ty else { break };
            let Some(name) = self.resolve(module, &segments(&path.path)) else {
                break;
            };
            let alias = self.item(&name, |item| match item {
                Item::Type(alias) if alias.ident == name.last()? => Some(&*alias.ty),
                _ => None,
            });
            let home = self.modules.get_key_value(&name[..name.len() - 1]);
            let (Some(alias), Some((home, _))) = (alias, home) else {
                break;
            };
            (module, ty) = (home, alias);
        }
        (module, ty)
    }

    pub fn item<'a, T>(
        &'a self,
        name: &[String],
        find: impl FnMut(&'a Item) -> Option<T>,
    ) -> Option<T> {
        let (_, module) = name.split_last()?;
        self.modules.get(module)?.items.iter().find_map(find)
    }

    pub fn enumeration(&self, name: &[String]) -> Option<&ItemEnum> {
        self.item(name, |item| match item {
            Item::Enum(item) if item.ident == name.last()? => Some(item),
            _ => None,
        })
    }

    /// The `impl` blocks of a type, with the module each one is in. For an alias such as
    /// `Base<Mode>`, only those that are for that mode.
    pub fn impls(&self, name: &Name) -> Vec<(&Name, &ItemImpl)> {
        let (behind, alias) = self.behind_alias(name.clone());
        let mode = alias.as_ref().and_then(first_argument);
        let mut blocks = Vec::new();
        for (module, content) in &self.modules {
            // Rust wants them in the crate of the type.
            if self.crate_of(module) != self.crate_of(name) {
                continue;
            }
            for item in &content.items {
                let Item::Impl(block) = item else { continue };
                let Type::Path(ty) = &*block.self_ty else {
                    continue;
                };
                let Some(target) = self.resolve(module, &segments(&ty.path)) else {
                    continue;
                };
                let applies = target == *name
                    || target == behind
                        && match (&mode, first_argument(&block.self_ty)) {
                            (Some(mode), Some(argument)) => self.fits(mode, &argument, block),
                            _ => true,
                        };
                if applies {
                    blocks.push((module, block));
                }
            }
        }
        blocks
    }

    /// Whether `mode` can be the `argument` of a block: it is the same type, or it has the traits
    /// that the block asks for.
    fn fits(&self, mode: &str, argument: &str, block: &ItemImpl) -> bool {
        let Some(generic) = block.generics.type_params().find(|p| p.ident == argument) else {
            return mode == argument;
        };
        generic.bounds.iter().all(|bound| {
            let TypeParamBound::Trait(bound) = bound else {
                return true;
            };
            let wanted = segments(&bound.path).pop();
            let items = self.modules.values().flat_map(|module| &module.items);
            items.into_iter().any(|item| match item {
                Item::Impl(item) => {
                    let implemented = item
                        .trait_
                        .as_ref()
                        .and_then(|(_, path, _)| segments(path).pop());
                    implemented == wanted && last_name(&item.self_ty).as_deref() == Some(mode)
                }
                _ => false,
            })
        })
    }

    /// The public methods and functions of a type, in the order they are written.
    pub fn methods(&self, name: &Name) -> Vec<(&Name, &ImplItemFn)> {
        let blocks = self.impls(name).into_iter();
        let own = blocks.filter(|(_, block)| block.trait_.is_none());
        own.flat_map(|(module, block)| {
            block.items.iter().filter_map(move |item| match item {
                ImplItem::Fn(function) if matches!(function.vis, syn::Visibility::Public(_)) => {
                    Some((module, function))
                }
                _ => None,
            })
        })
        .collect()
    }
}

fn last_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(path) => segments(&path.path).pop(),
        _ => None,
    }
}

/// `Mode` in `Base<a::Mode>`.
fn first_argument(ty: &Type) -> Option<String> {
    let Type::Path(path) = ty else { return None };
    let PathArguments::AngleBracketed(arguments) = &path.path.segments.last()?.arguments else {
        return None;
    };
    match arguments.args.first()? {
        GenericArgument::Type(ty) => last_name(ty),
        _ => None,
    }
}

impl Module {
    pub fn add_use(&mut self, tree: &UseTree, mut path: Vec<String>, public: bool) {
        let mut insert = |name: String, path: Vec<String>| {
            if public {
                self.exported.push(name.clone());
            }
            self.uses.insert(name, path);
        };
        match tree {
            UseTree::Path(tree) => {
                path.push(tree.ident.to_string());
                self.add_use(&tree.tree, path, public);
            }
            // `use a::b::{self}` is `use a::b`.
            UseTree::Name(tree) if tree.ident == "self" => {
                if let Some(name) = path.last().cloned() {
                    insert(name, path);
                }
            }
            UseTree::Name(tree) => {
                path.push(tree.ident.to_string());
                insert(tree.ident.to_string(), path);
            }
            UseTree::Rename(tree) => {
                if tree.ident != "self" {
                    path.push(tree.ident.to_string());
                }
                insert(tree.rename.to_string(), path);
            }
            UseTree::Glob(_) => self.globs.push(path),
            UseTree::Group(tree) => {
                for tree in &tree.items {
                    self.add_use(tree, path.clone(), public);
                }
            }
        }
    }

    fn defines(&self, name: &str) -> bool {
        self.items.iter().any(|item| match item {
            Item::Struct(item) => item.ident == name,
            Item::Enum(item) => item.ident == name,
            Item::Type(item) => item.ident == name,
            Item::Trait(item) => item.ident == name,
            Item::Fn(item) => item.sig.ident == name,
            Item::Const(item) => item.ident == name,
            Item::Static(item) => item.ident == name,
            _ => false,
        })
    }
}

/// A `union` has the fields of a `struct`, and a mark for the ones that care.
fn as_structure(item: syn::ItemUnion) -> Item {
    let mut attributes = item.attrs;
    attributes.push(syn::parse_quote! { #[it_is_a_union] });
    Item::Struct(syn::ItemStruct {
        attrs: attributes,
        vis: item.vis,
        struct_token: Default::default(),
        ident: item.ident,
        generics: item.generics,
        fields: syn::Fields::Named(item.fields),
        semi_token: None,
    })
}

pub fn segments(path: &syn::Path) -> Vec<String> {
    path.segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect()
}

pub fn text_of(expression: &Expr) -> Option<String> {
    match expression {
        Expr::Lit(literal) => match &literal.lit {
            Lit::Str(text) => Some(text.value()),
            _ => None,
        },
        _ => None,
    }
}
