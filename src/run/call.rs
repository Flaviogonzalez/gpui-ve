//! What a name leads to, how a function is called, and what a value is once its type is known.

use std::rc::Rc;

use syn::{Expr, FnArg, Item, PathArguments, ReturnType, Type};

use super::{
    eval::{Exit, Machine, Result, bare, does_more, is_loose, is_place, literal, member},
    generic::{self, Open, open_names, tell},
    gone::takes_it,
    index::{Constant, bare as bare_type, path_of},
    native,
    ty::{ANY, ARRAY, CALL, EACH, Float, POINTER, REFERENCE, SLICE, TUPLE, Ty, Whole},
    value::{
        At, Fields, Function, Generics, Gone, Kind, Range, Shared, Value, Values, Variant, shared,
    },
    wait::{Body, Code, Task},
};
use crate::read::source::{Name, segments};

/// The types of a text.
const TEXTS: [&str; 3] = ["str", "String", "SharedString"];

const DEEPEST: usize = 250;

/// What a path that is not a local name leads to.
pub enum Target<'a> {
    Function(Function<'a>),
    Constant(Constant<'a>),
    /// A variant, or a `struct`.
    Maker(Ty, Option<String>),
    /// The default value of a type.
    Default(Ty),
    Native(Vec<String>),
}

impl<'a> Machine<'a> {
    pub fn target(&self, path: &[String], at: &At<'a>) -> Target<'a> {
        let native = || Target::Native(self.index.source.foreign(at.module, path));
        let Some((last, before)) = path.split_last() else {
            return native();
        };
        let this = at.this.as_deref();
        if before.is_empty() {
            if last == "Self" {
                return this.map_or_else(native, |this| Target::Maker(this.clone(), None));
            }
            if let Some(mut name) = self.index.source.variant(at.module, last) {
                let variant = name.pop();
                let args = Vec::new();
                return Target::Maker(Ty { name, args }, variant);
            }
        } else if let [name] = before
            && let said = at.generic(name).filter(|it| !it.is_any())
            && let Some(ty) = said.or(this.filter(|_| name == "Self"))
        {
            let native = || Target::Native([ty.name.clone(), vec![last.clone()]].concat());
            return self.associated(ty, last).unwrap_or_else(native);
        }
        if let Some(name) = self.index.source.resolve(at.module, path)
            && name.last() == Some(last)
        {
            let (_, home) = name.split_last().expect("it has at least the name");
            let home = self.index.source.modules.get_key_value(home);
            let mut items = home.iter().flat_map(|(home, content)| {
                let items = content.items.iter();
                items.map(move |item| (*home, item))
            });
            let constant = |module, ty, value| {
                Target::Constant(Constant {
                    module,
                    of: None,
                    this: None,
                    block: None,
                    ty,
                    value,
                })
            };
            let found = items.find_map(|(home, item)| match item {
                Item::Fn(it) if it.sig.ident == last => Some(Target::Function(Function {
                    module: home,
                    this: None,
                    of: None,
                    block: None,
                    sig: &it.sig,
                    body: &it.block,
                    generics: Generics::default(),
                })),
                Item::Const(it) if it.ident == last => Some(constant(home, &it.ty, &it.expr)),
                Item::Static(it) if it.ident == last => Some(constant(home, &it.ty, &it.expr)),
                Item::Struct(it) if it.ident == last => {
                    let ty = Ty {
                        name: name.clone(),
                        args: Vec::new(),
                    };
                    Some(Target::Maker(ty, None))
                }
                _ => None,
            });
            if let Some(found) = found {
                return found;
            }
        }
        if !before.is_empty()
            && let Some(name) = self.index.name(at.module, before)
        {
            let ty = Ty {
                name,
                args: Vec::new(),
            };
            // `Trait::method(value)`, where the value says the type.
            if let Some(found) = self.associated(&ty, last) {
                return found;
            }
        }
        // `Bits::stamp`, where `Bits` is an `u128`.
        let behind = self.foreign_behind(before, at);
        let before = behind.as_slice().first().map_or(before, |it| &it[..]);
        // What an `impl<T> Trait for T` says of a type that is not of the code.
        if let [name] = before
            && let Some(mut constant) = self.index.constant(&vec![name.clone()], last)
        {
            constant.this = Some(Rc::new(Ty::new(name, Vec::new())));
            return Target::Constant(constant);
        }
        // Nor what an `impl Trait for String` does, except what every type can have.
        let is_of_all = matches!(
            last.as_str(),
            "from" | "try_from" | "default" | "from_str" | "from_iter"
        );
        if let Some(name) = before.last().filter(|_| !is_of_all)
            && let ty = Ty::new(name, Vec::new())
            && let Some(function) = self.index.functions(&ty.name, last).first()
            && function.sig.receiver().is_none()
        {
            let mut function = (*function).clone();
            function.this = Some(Rc::new(ty));
            return Target::Function(function);
        }
        native()
    }

    /// The name of the type of others that an alias of the code stands for.
    fn foreign_behind(&self, path: &[String], at: &At<'a>) -> Option<Name> {
        let source = &self.index.source;
        let name = source.resolve(at.module, path)?;
        let (last, home) = name.split_last()?;
        let (home, _) = source.modules.get_key_value(home)?;
        let alias = source.item(&name, |item| match item {
            Item::Type(it) if it.ident == *last => Some(&*it.ty),
            _ => None,
        })?;
        let (_, ty) = source.written_behind(home, alias);
        let name = match ty {
            syn::Type::Path(ty) => segments(&ty.path).pop()?,
            syn::Type::Array(_) => ARRAY.to_owned(),
            syn::Type::Slice(_) => SLICE.to_owned(),
            syn::Type::Tuple(_) => TUPLE.to_owned(),
            _ => return None,
        };
        Some(vec![name])
    }

    /// Something of a type, by its name.
    fn associated(&self, ty: &Ty, name: &str) -> Option<Target<'a>> {
        if let Some(item) = self.index.source.enumeration(&ty.name)
            && item.variants.iter().any(|variant| variant.ident == name)
        {
            return Some(Target::Maker(ty.clone(), Some(name.to_owned())));
        }
        let with_args = |function: &Function<'a>| {
            let mut function = function.clone();
            if !ty.args.is_empty() || function.this.is_none() {
                function.this = Some(Rc::new(ty.clone()));
            }
            Target::Function(function)
        };
        if let Some(function) = self.index.functions(&ty.name, name).first() {
            return Some(with_args(function));
        }
        if let Some(mut constant) = self.index.constant(&ty.name, name) {
            constant.this = Some(Rc::new(ty.clone()));
            return Some(Target::Constant(constant));
        }
        let types = std::slice::from_ref(&ty.name);
        if let Some(function) = self.index.of_traits(name, types, |_| false) {
            return Some(with_args(function));
        }
        (name == "default" && self.is_own(&ty.name)).then(|| Target::Default(ty.clone()))
    }

    /// Whether a type is in the code.
    pub fn is_own(&self, ty: &Name) -> bool {
        self.index.structure(ty).is_some() || self.index.source.enumeration(ty).is_some()
    }

    /// The type that is written there.
    pub fn ty(&mut self, ty: &'a Type, at: &At<'a>) -> Ty {
        if self.keeps_references {
            match ty {
                Type::Reference(it) => return Ty::new(REFERENCE, vec![self.ty(&it.elem, at)]),
                Type::TraitObject(_) => return Ty::new("dyn", Vec::new()),
                _ => {}
            }
        }
        match bare_type(ty) {
            Type::Ptr(it) => Ty::new(POINTER, vec![self.ty(&it.elem, at)]),
            Type::Tuple(it) => Ty::new(TUPLE, self.types(&it.elems, at)),
            Type::Slice(it) => Ty::new(SLICE, vec![self.ty(&it.elem, at)]),
            Type::Array(it) => {
                let item = self.ty(&it.elem, at);
                let length = self.eval(&it.len, at).ok().and_then(|it| it.whole());
                let length = length.map_or(ANY.clone(), |it| Ty::new(&it.to_string(), Vec::new()));
                Ty::new(ARRAY, vec![item, length])
            }
            Type::BareFn(it) => {
                let returns = self.returned(&it.output, at);
                Ty::new(CALL, vec![returns])
            }
            Type::ImplTrait(it) => self.bounded(&it.bounds, at),
            Type::TraitObject(it) => self.bounded(&it.bounds, at),
            Type::Path(it) => match &it.qself {
                Some(this) => {
                    let base = self.ty(&this.ty, at);
                    let last = segments(&it.path).pop().unwrap_or_default();
                    self.of_type(&base, &last)
                }
                None => self.path_type(&it.path, at),
            },
            _ => ANY.clone(),
        }
    }

    fn types(&mut self, types: impl IntoIterator<Item = &'a Type>, at: &At<'a>) -> Vec<Ty> {
        types.into_iter().map(|ty| self.ty(ty, at)).collect()
    }

    fn returned(&mut self, output: &'a ReturnType, at: &At<'a>) -> Ty {
        match output {
            ReturnType::Type(_, ty) => self.ty(ty, at),
            ReturnType::Default => ANY.clone(),
        }
    }

    /// What a type has because of one of its traits.
    fn of_type(&mut self, base: &Ty, name: &str) -> Ty {
        if let Some((module, ty, block)) = self.index.ty(&base.name, name) {
            let at = self.inside_of(module, Some(Rc::new(base.clone())), Some(block));
            return self.ty(ty, &at);
        }
        match name {
            "Item" | "Target" | "Output" => base.item(),
            _ => ANY.clone(),
        }
    }

    /// `impl Trait` and `dyn Trait`.
    fn bounded(
        &mut self,
        bounds: impl IntoIterator<Item = &'a syn::TypeParamBound>,
        at: &At<'a>,
    ) -> Ty {
        for bound in bounds {
            let syn::TypeParamBound::Trait(bound) = bound else {
                continue;
            };
            let Some(last) = bound.path.segments.last() else {
                continue;
            };
            let name = last.ident.to_string();
            match &last.arguments {
                PathArguments::Parenthesized(it) => {
                    let returns = self.returned(&it.output, at);
                    return Ty::new(CALL, vec![returns]);
                }
                PathArguments::AngleBracketed(given) => {
                    for it in &given.args {
                        if let syn::GenericArgument::AssocType(it) = it
                            && matches!(&name[..], "Future" | "IntoFuture")
                            && it.ident == "Output"
                        {
                            return Ty::new("Future", vec![self.ty(&it.ty, at)]);
                        }
                        if let syn::GenericArgument::AssocType(it) = it
                            && it.ident == "Item"
                        {
                            return Ty::new(EACH, vec![self.ty(&it.ty, at)]);
                        }
                    }
                    let types = given.args.iter().filter_map(|it| match it {
                        syn::GenericArgument::Type(ty) => Some(ty),
                        _ => None,
                    });
                    let types: Vec<_> = types.collect();
                    return Ty::new(&name, self.types(types, at));
                }
                PathArguments::None => return Ty::new(&name, Vec::new()),
            }
        }
        ANY.clone()
    }

    pub fn path_type(&mut self, path: &'a syn::Path, at: &At<'a>) -> Ty {
        let names = segments(path);
        let Some(last) = path.segments.last() else {
            return ANY.clone();
        };
        let known = |name: &str| match name {
            "Self" => at.this.as_deref().cloned(),
            name => at.generic(name).cloned(),
        };
        match &names[..] {
            [name] => {
                if let Some(known) = known(name) {
                    return known;
                }
            }
            [first, .., last] => {
                if let Some(base) = known(first) {
                    // An `impl` says its own, as the `Output` of each thing it is multiplied by.
                    let own = at.block.filter(|_| first == "Self");
                    let own = own.and_then(|block| {
                        block.items.iter().find_map(|it| match it {
                            syn::ImplItem::Type(it) if it.ident == *last => Some(&it.ty),
                            _ => None,
                        })
                    });
                    return match own {
                        Some(ty) => self.ty(ty, at),
                        None => self.of_type(&base, last),
                    };
                }
            }
            [] => {}
        }
        let args = match &last.arguments {
            PathArguments::AngleBracketed(given) => {
                let mut args = Vec::new();
                for it in &given.args {
                    match it {
                        syn::GenericArgument::Type(ty) => args.push(self.given_type(ty, at)),
                        syn::GenericArgument::Const(it) => {
                            let value = self.eval(it, at).ok();
                            args.push(value.map_or(ANY.clone(), |it| number_type(&it)));
                        }
                        _ => {}
                    }
                }
                args
            }
            _ => Vec::new(),
        };
        if let Some(name) = self.index.source.resolve(at.module, &names) {
            let (_, home) = name.split_last().expect("it has at least the name");
            let alias = self.index.source.item(&name, |item| match item {
                Item::Type(alias) if alias.ident == *name.last()? => Some(alias),
                _ => None,
            });
            let home = self.index.source.modules.get_key_value(home);
            if let (Some(alias), Some((home, _))) = (alias, home) {
                let mut inside = At::new(home, None);
                let names = alias.generics.type_params().map(|it| it.ident.to_string());
                inside.generics = Rc::new(names.zip(args).collect());
                return self.ty(&alias.ty, &inside);
            }
            if self.is_own(&name) {
                return Ty { name, args };
            }
        }
        let names = self.index.source.foreign(at.module, &names);
        if names.ends_with(&["fmt".into(), "Result".into()]) {
            let unit = Ty::new(TUPLE, Vec::new());
            return Ty::new("Result", vec![unit, Ty::new("Error", Vec::new())]);
        }
        if names.ends_with(&["io".into(), "Result".into()]) {
            let mut args = args;
            args.resize(1, ANY.clone());
            args.push(Ty::new("Error", Vec::new()));
            return Ty::new("Result", args);
        }
        Ty::new(&names[names.len() - 1], args)
    }

    /// What `::<A, B>` says of the generic types of a function.
    fn given_types(&mut self, arguments: &'a PathArguments, at: &At<'a>) -> Vec<Ty> {
        let PathArguments::AngleBracketed(given) = arguments else {
            return Vec::new();
        };
        self.turbofish(given, at)
    }

    /// A name alone can also be a constant: `Grid<SIDE>`.
    fn given_type(&mut self, ty: &'a Type, at: &At<'a>) -> Ty {
        if let Type::Path(it) = ty
            && it.qself.is_none()
            && let Some(name) = it.path.get_ident().map(ToString::to_string)
            && at.generic(&name).is_none()
            && let Target::Constant(constant) = self.target(&[name], at)
        {
            let value = self.constant(constant).ok();
            return value.map_or(ANY.clone(), |it| number_type(&it));
        }
        self.ty(ty, at)
    }

    fn turbofish(
        &mut self,
        given: &'a syn::AngleBracketedGenericArguments,
        at: &At<'a>,
    ) -> Vec<Ty> {
        let mut types = Vec::new();
        for it in &given.args {
            match it {
                syn::GenericArgument::Type(ty) => types.push(self.given_type(ty, at)),
                syn::GenericArgument::Const(it) => {
                    let value = self.eval(it, at).ok();
                    types.push(value.map_or(ANY.clone(), |it| number_type(&it)));
                }
                _ => {}
            }
        }
        types
    }

    /// What a constant is worth. It is only looked at once, as the ones that are `static` can
    /// change.
    pub fn constant_slot(&mut self, it: Constant<'a>) -> Result<'a, Shared<Value<'a>>> {
        // The ones of a `thread_local!` say it (`plain::statics`).
        let thread = match it.value {
            Expr::Paren(it) if !it.attrs.is_empty() => self.threads.now() + 1,
            _ => 0,
        };
        let key = (std::ptr::from_ref(it.value), it.this.clone(), thread);
        if let Some(slot) = self.constants.get(&key) {
            return Ok(slot.clone());
        }
        let mut at = self.inside_of(it.module, it.this.clone(), it.block);
        if at.this.as_ref().is_none_or(|it| it.args.is_empty())
            && let Some(of) = it.of
        {
            at.this = Some(Rc::new(self.ty(of, &at)));
        }
        let ty = self.ty(it.ty, &at);
        let value = self.typed_value(it.value, &at, &ty)?;
        let slot = shared(value);
        self.constants.insert(key, slot.clone());
        Ok(slot)
    }

    pub fn constant(&mut self, it: Constant<'a>) -> Result<'a> {
        let slot = self.constant_slot(it)?;
        let value = slot.borrow().clone();
        Ok(value)
    }

    /// The place of a `static`.
    pub fn fixed(
        &mut self,
        it: &'a syn::ExprPath,
        at: &At<'a>,
    ) -> Result<'a, Option<Shared<Value<'a>>>> {
        match self.target(&segments(&it.path), at) {
            Target::Constant(constant) => self.constant_slot(constant).map(Some),
            _ => Ok(None),
        }
    }

    pub fn path(&mut self, it: &'a syn::ExprPath, at: &At<'a>, want: &Ty) -> Result<'a> {
        if let Some(name) = it.path.get_ident() {
            let name = name.to_string();
            if let Some(value) = at.get(&name) {
                return Ok(value);
            }
            // `const N: usize`.
            if let Some(number) = at.generic(&name).and_then(Ty::foreign) {
                match number.parse::<i128>() {
                    Ok(number) => return Ok(Value::Integer(number, Whole::Usize)),
                    Err(_) if number == "true" => return Ok(Value::Bool(true)),
                    Err(_) if number == "false" => return Ok(Value::Bool(false)),
                    Err(_) => {}
                }
            }
        }
        let path = self.whole_path(it, at);
        Ok(match self.wanted_target(&path, at, want) {
            Target::Function(mut function) => {
                if let Some(this) = self.written_type(it, at) {
                    function.this = Some(Rc::new(this));
                }
                Value::Function(Rc::new(function))
            }
            Target::Constant(mut constant) => {
                constant.this = self.written_type(it, at).map(Rc::new).or(constant.this);
                self.constant(constant)?
            }
            Target::Maker(ty, variant) => self.maker(ty, variant),
            Target::Default(ty) => {
                Value::Native(Rc::new([ty.name, vec!["default".into()]].concat()))
            }
            // It has nothing, but its type is what it is for.
            Target::Native(path) if path.last().is_some_and(|it| it == "PhantomData") => {
                let last = it.path.segments.last();
                let args = last.map(|it| self.given_types(&it.arguments, at));
                let args = args.filter(|it| !it.is_empty());
                let args = args.unwrap_or_else(|| want.held().args.clone());
                Value::structure(Ty::new("PhantomData", args), Vec::new())
            }
            Target::Native(mut path) => {
                // `Table::MAX` is of what `Table` stands for.
                let alias = self.alias(it, at);
                if let Some(name) = alias.as_ref().and_then(Ty::foreign)
                    && let Some(last) = path.pop()
                {
                    path = vec![name.to_owned(), last];
                }
                self.native_path(path)
            }
        })
    }

    /// One without anything inside is already a value.
    fn maker(&self, ty: Ty, variant: Option<String>) -> Value<'a> {
        let is_empty = match &variant {
            Some(name) => {
                let item = self.index.source.enumeration(&ty.name);
                let mut variants = item.iter().flat_map(|item| &item.variants);
                variants.any(|it| it.ident == name && it.fields.is_empty())
            }
            None => {
                let item = self.index.structure(&ty.name);
                item.is_some_and(|item| item.fields.is_empty())
            }
        };
        match (is_empty, variant) {
            (true, Some(name)) => self.variant(ty, name, Vec::new()),
            (true, None) => self.watched(Value::structure(ty, Vec::new())),
            (false, variant) => Value::Maker(Rc::new((ty, variant))),
        }
    }

    pub fn variant(&self, ty: Ty, name: String, fields: Fields<'a>) -> Value<'a> {
        let item = self.index.source.enumeration(&ty.name);
        let mut variants = item.iter().flat_map(|item| &item.variants);
        self.watched(Value::Variant(Rc::new(Variant {
            index: variants.position(|it| it.ident == name).unwrap_or(0),
            ty,
            name,
            fields,
            gone: Gone::new(),
        })))
    }

    /// The same, but `Trait::name` is of who is waited for.
    fn wanted_target(&self, path: &[String], at: &At<'a>, want: &Ty) -> Target<'a> {
        let target = self.target(path, at);
        if let Target::Native(_) = &target
            && !want.is_any()
            && let Some((last, before)) = path.split_last()
            && !before.is_empty()
            && self.index.is_trait(at.module, before)
        {
            return self.associated(want.held(), last).unwrap_or(target);
        }
        target
    }

    /// Where the code of an `impl` is, with what its generic names are when it is for `this`.
    fn inside_of(
        &self,
        module: &'a Name,
        this: Option<Rc<Ty>>,
        block: Option<&'a syn::ItemImpl>,
    ) -> At<'a> {
        let mut generics = Vec::new();
        if let (Some(block), Some(this)) = (block, &this) {
            let open: Vec<_> = generic::names(&block.generics).collect();
            tell(&block.self_ty, this, &open, &mut generics);
        }
        let mut at = At::new(module, this);
        at.generics = Rc::new(generics);
        at.block = block;
        at
    }

    fn inside_function(&self, it: &Function<'a>) -> At<'a> {
        let mut at = self.inside_of(it.module, it.this.clone(), it.block);
        let mut generics = [&it.generics[..], &at.generics[..]].concat();
        generic::leave_open(open_names(it), &mut generics);
        at.generics = Rc::new(generics);
        at
    }

    /// Whether there is nothing left to know of a type.
    pub fn is_whole(&self, ty: &Ty) -> bool {
        let count = match ty.foreign() {
            Some("Vec" | "VecDeque" | "HashSet" | "BTreeSet" | "Option" | ARRAY | SLICE) => 1,
            Some("HashMap" | "BTreeMap" | "Result") => 2,
            Some(_) => 0,
            None => {
                let generics = match (
                    self.index.structure(&ty.name),
                    self.index.source.enumeration(&ty.name),
                ) {
                    (Some(it), _) => Some(&it.generics),
                    (_, Some(it)) => Some(&it.generics),
                    _ => None,
                };
                generics.map_or(0, |it| generic::names(it).count())
            }
        };
        !ty.is_any() && ty.args.len() >= count && ty.args.iter().all(|it| self.is_whole(it))
    }

    /// What `Table` is in `Table::default()`, when the code calls so something of another crate.
    fn alias(&mut self, it: &'a syn::ExprPath, at: &At<'a>) -> Option<Ty> {
        let names = segments(&it.path);
        let (_, before) = names.split_last()?;
        let name = self.index.source.resolve(at.module, before)?;
        let (last, home) = name.split_last()?;
        let ty = self.index.source.item(&name, |item| match item {
            Item::Type(it) if it.ident == *last && it.generics.params.is_empty() => Some(&*it.ty),
            _ => None,
        })?;
        let (home, _) = self.index.source.modules.get_key_value(home)?;
        Some(self.ty(ty, &At::new(home, None)))
    }

    /// The type before the last name of `Self::Output::default`.
    fn prefix(&mut self, it: &'a syn::ExprPath, at: &At<'a>) -> Option<Ty> {
        let names = segments(&it.path);
        let [first, between @ .., _] = &names[..] else {
            return None;
        };
        if it.qself.is_some() || between.is_empty() {
            return None;
        }
        let mut base = match &first[..] {
            "Self" => at.this.as_deref().cloned()?,
            name => at.generic(name).cloned()?,
        };
        for name in between {
            let own = at.block.filter(|_| first == "Self" && between.len() == 1);
            let own = own.and_then(|block| {
                block.items.iter().find_map(|it| match it {
                    syn::ImplItem::Type(it) if it.ident == *name => Some(&it.ty),
                    _ => None,
                })
            });
            base = match own {
                Some(ty) => self.ty(ty, at),
                None => self.of_type(&base, name),
            };
        }
        Some(base).filter(|it| !it.is_any())
    }

    /// `<Type as Trait>::name` without its trait.
    pub fn whole_path(&mut self, it: &'a syn::ExprPath, at: &At<'a>) -> Name {
        let mut path = segments(&it.path);
        let ty = match &it.qself {
            Some(this) => Some(self.ty(&this.ty, at)),
            None => self.prefix(it, at),
        };
        if let Some(ty) = ty {
            let last = path.pop().unwrap_or_default();
            let mut start = ty.name;
            if self.is_own(&start) {
                start.insert(0, "crate".into());
            }
            path = [start, vec![last]].concat();
        }
        path
    }

    /// `Grid<3, 2>` in `Grid::<3, 2>::new`.
    pub fn written_type(&mut self, it: &'a syn::ExprPath, at: &At<'a>) -> Option<Ty> {
        if let Some(this) = &it.qself {
            let ty = self.ty(&this.ty, at);
            return (!ty.args.is_empty()).then_some(ty);
        }
        if let Some(ty) = self.prefix(it, at) {
            return Some(ty);
        }
        let index = it.path.segments.len().checked_sub(2)?;
        let args = self.given_types(&it.path.segments[index].arguments, at);
        let names = segments(&it.path);
        let name = self.index.name(at.module, &names[..=index])?;
        (!args.is_empty()).then_some(Ty { name, args })
    }

    pub fn call_expression(&mut self, it: &'a syn::ExprCall, at: &At<'a>, want: &Ty) -> Result<'a> {
        let Expr::Path(called) = bare(&it.func) else {
            let function = self.eval(&it.func, at)?;
            let arguments = self.arguments(&it.args, at, &[])?;
            return self.call(&function, arguments, want);
        };
        if let Some(name) = called.path.get_ident()
            && let Some(function) = at.get(&name.to_string())
        {
            let arguments = self.arguments(&it.args, at, &[])?;
            return self.call(&function, arguments, want);
        }
        let path = self.whole_path(called, at);
        // What a macro becomes is never something of the code with the same name.
        let target = match called.path.leading_colon.is_some() && path.len() == 1 {
            true => Target::Native(path),
            false => self.wanted_target(&path, at, want),
        };
        match target {
            Target::Function(mut function) => {
                if let Some(this) = self.written_type(called, at) {
                    function.this = Some(Rc::new(this));
                }
                let last = called.path.segments.last();
                let given = last.map(|it| self.given_types(&it.arguments, at));
                let names = function
                    .sig
                    .generics
                    .params
                    .iter()
                    .filter_map(generic::name);
                let generics = names.zip(given.unwrap_or_default());
                function.generics = Rc::new(generics.collect());
                let types = self.parameters(&function);
                let arguments = self.arguments(&it.args, at, &types)?;
                let function = self.choose(function, &arguments)?;
                self.function(&function, arguments, want)
            }
            Target::Default(ty) => self.default_of(&ty),
            Target::Maker(mut ty, variant) => {
                // `Type::<T>(…)`, `Type::<T>::Variant(…)` or `Variant::<T>(…)`.
                if ty.args.is_empty()
                    && let Expr::Path(called) = bare(&it.func)
                {
                    let last = called.path.segments.iter().rev().take(2);
                    let mut given = last.map(|it| self.given_types(&it.arguments, at));
                    ty.args = given.find(|it| !it.is_empty()).unwrap_or_default();
                }
                if want.held().name == ty.name {
                    ty = ty.with(want.held().clone());
                }
                let types = self.fields_of(&ty, variant.as_deref());
                let types: Vec<_> = types.into_iter().map(|it| it.1).collect();
                let arguments = self.arguments(&it.args, at, &types)?;
                let mut fields = Vec::new();
                for (index, value) in arguments.into_iter().enumerate() {
                    let value = self.typed(value, types.get(index).unwrap_or(&ANY))?;
                    fields.push((index.to_string(), value));
                }
                self.learn(&mut ty, variant.as_deref(), &fields);
                Ok(match variant {
                    Some(name) => self.variant(ty, name, fields),
                    None => self.watched(Value::structure(ty, fields)),
                })
            }
            Target::Constant(constant) => {
                let function = self.constant(constant)?;
                let arguments = self.arguments(&it.args, at, &[])?;
                self.call(&function, arguments, want)
            }
            Target::Native(mut path) => {
                // `Table::new()` is of what `Table` stands for.
                let alias = self.alias(called, at);
                if let (Some(name), Some(index)) = (
                    alias.as_ref().and_then(Ty::foreign),
                    path.len().checked_sub(2),
                ) {
                    path[index] = name.to_owned();
                }
                let last = path.last().map(String::as_str);
                // Nobody else has it after this.
                if let (Some("drop"), Some(Expr::Path(given))) = (last, it.args.first())
                    && let Some(name) = given.path.get_ident()
                    && let Some(slot) = at.slot(&name.to_string())
                {
                    *slot.borrow_mut() = Value::Unknown;
                    return Ok(Value::Unit);
                }
                if let Some("format") = last
                    && path.len() == 1
                {
                    return self.format(it.args.iter(), at);
                }
                let inside = match last {
                    Some("Some" | "Ok") => want.arg(0).clone(),
                    Some("Err") => want.arg(1).clone(),
                    Some("new") => match want.held() {
                        ty if ty.foreign().is_some_and(native::is_around) => ty.arg(0).clone(),
                        ty => ty.clone(),
                    },
                    // `vec![…]`.
                    Some("vec") if path.len() == 1 => Ty::new(
                        ARRAY,
                        want.held().args.first().cloned().into_iter().collect(),
                    ),
                    _ => ANY.clone(),
                };
                // The type that is written before the last name: `Vec::<u8>::from`.
                let of = match path.len() {
                    0 | 1 => ANY.clone(),
                    _ if alias.is_some() => alias.unwrap_or_default(),
                    count => {
                        let segment = called.path.segments.iter().rev().nth(1);
                        let args = segment.map(|it| self.given_types(&it.arguments, at));
                        let ty = called.qself.as_ref().map(|it| self.ty(&it.ty, at));
                        let ty = ty.or_else(|| {
                            let name = called.path.segments.first()?.ident.to_string();
                            at.generic(&name).filter(|it| !it.is_any()).cloned()
                        });
                        ty.unwrap_or(Ty::new(&path[count - 2], args.unwrap_or_default()))
                    }
                };
                let last = called.path.segments.last();
                let is_size = path.iter().any(|it| it == "Layout")
                    || path.last().is_some_and(|it| {
                        matches!(
                            it.as_str(),
                            "size_of" | "align_of" | "needs_drop" | "__offset_of"
                        )
                    });
                let given = last.map(|it| match is_size {
                    true => self.with_references(|this| this.given_types(&it.arguments, at)),
                    false => self.given_types(&it.arguments, at),
                });
                let given = given.unwrap_or_default();
                let sized = Ty::new(ARRAY, given.clone());
                let is_array = matches!(&path[..], [.., of, it] if of == "array" && matches!(&it[..], "from_fn" | "repeat"));
                let want = if is_array && given.len() > 1 {
                    &sized
                } else if path.ends_with(&["transmute".into()]) && given.len() > 1 {
                    &given[1]
                } else {
                    want
                };
                let want = &want.clone();
                let given = given.first().cloned().unwrap_or_default();
                let arguments = match native::pointer::asks_pointer(&path) {
                    true => {
                        let to = Ty::new(POINTER, Vec::new());
                        self.arguments(&it.args, at, &[to.clone(), to])?
                    }
                    false => self.arguments(&it.args, at, &[inside])?,
                };
                // What is taken whole is of its name no more.
                if let [.., of, name] = &path[..]
                    && matches!(&of[..], "Rc" | "Arc")
                    && matches!(&name[..], "try_unwrap" | "into_inner" | "unwrap_or_clone")
                    && let Some(Expr::Path(given)) = it.args.first()
                    && let Some(name) = given.path.get_ident()
                    && let Some(slot) = at.slot(&name.to_string())
                {
                    *slot.borrow_mut() = Value::Unknown;
                }
                self.native_function(&path, arguments, &of, &given, want)
            }
        }
    }

    fn arguments(
        &mut self,
        expressions: impl IntoIterator<Item = &'a Expr>,
        at: &At<'a>,
        types: &[Ty],
    ) -> Result<'a, Values<'a>> {
        let mut values = Vec::new();
        for (index, it) in expressions.into_iter().enumerate() {
            values.push(self.value(it, at, types.get(index).unwrap_or(&ANY))?);
        }
        Ok(values)
    }

    /// The types of what a function takes, without its `self`.
    pub fn parameters(&mut self, function: &Function<'a>) -> Vec<Ty> {
        let at = self.inside_function(function);
        let inputs = function.sig.inputs.iter();
        let types = inputs.filter_map(|input| match input {
            FnArg::Typed(input) => Some(&*input.ty),
            FnArg::Receiver(_) => None,
        });
        let types: Vec<_> = types.collect();
        self.types(types, &at)
    }

    /// The types of the fields of a `struct` or a variant, with their names.
    pub fn fields_of(&mut self, ty: &Ty, variant: Option<&str>) -> Vec<(String, Ty)> {
        let (fields, generics) = match variant {
            Some(name) => {
                let Some(item) = self.index.source.enumeration(&ty.name) else {
                    return Vec::new();
                };
                let found = item.variants.iter().find(|it| it.ident == name);
                (found.map(|it| &it.fields), &item.generics)
            }
            None => match self.index.structure(&ty.name) {
                Some(item) => (Some(&item.fields), &item.generics),
                None => return Vec::new(),
            },
        };
        let home = ty.name.split_last().map_or(&[][..], |it| it.1);
        let Some((home, _)) = self.index.source.modules.get_key_value(home) else {
            return Vec::new();
        };
        let mut at = At::new(home, Some(Rc::new(ty.clone())));
        let names = generics.params.iter().filter_map(generic::name);
        // The ones that nobody said are not known, instead of a type with that name.
        let args = ty.args.iter().cloned();
        let args = args.chain(std::iter::repeat_with(|| ANY.clone()));
        at.generics = Rc::new(names.zip(args).collect());
        let mut types = Vec::new();
        for (index, field) in fields.into_iter().flatten().enumerate() {
            let name = match &field.ident {
                Some(name) => name.to_string(),
                None => index.to_string(),
            };
            types.push((name, self.ty(&field.ty, &at)));
        }
        types
    }

    /// A type can be made `from` several, and each one has its function. So can be what it is
    /// multiplied by.
    pub fn choose(
        &mut self,
        function: Function<'a>,
        arguments: &[Value<'a>],
    ) -> Result<'a, Function<'a>> {
        let (Some(this), Some(argument)) = (function.this.clone(), arguments.last()) else {
            return Ok(function);
        };
        let name = function.sig.ident.to_string();
        let functions: Vec<_> = self.index.functions(&this.name, &name);
        if functions.len() < 2 || function.of.is_none() {
            return Ok(function);
        }
        let functions: Vec<_> = functions.into_iter().cloned().collect();
        let mut maybe = None;
        for mut other in functions {
            other.this = Some(this.clone());
            other.generics = function.generics.clone();
            let types = self.parameters(&other);
            match types.last().map(|ty| self.is_of(argument, ty)) {
                Some(Some(true)) => return Ok(other),
                Some(None) => maybe = maybe.or(Some(other)),
                _ => {}
            }
        }
        Ok(maybe.unwrap_or(function))
    }

    /// Whether a value is of a type, when it can be known.
    pub fn is_of(&self, value: &Value<'a>, ty: &Ty) -> Option<bool> {
        let value = value.open();
        if let Some(own) = value.ty() {
            return Some(own.name == ty.name);
        }
        if self.is_own(&ty.held().name) {
            return Some(false);
        }
        let name = ty.held().foreign()?;
        Some(match &value {
            Value::Integer(_, Whole::Any) => match Whole::of(name) {
                Some(Whole::I32) => true,
                Some(_) => return None,
                None => false,
            },
            Value::Number(_, Float::Any) => match Float::of(name) {
                Some(Float::F64) => true,
                Some(_) => return None,
                None => false,
            },
            Value::Integer(_, whole) => whole.name() == name,
            Value::Number(_, float) => Float::of(name) == Some(*float),
            Value::Text(it) if it.ty == name => true,
            Value::Text(_) if TEXTS.contains(&name) => return None,
            Value::Text(_) => false,
            Value::Bool(_) => name == "bool",
            Value::Char(_) => name == "char",
            Value::Color(_) => matches!(name, "Hsla" | "Rgba"),
            Value::Length(_) => name.contains("Length") || matches!(name, "Pixels" | "Rems"),
            Value::Option(_) => name == "Option",
            Value::Good(_) | Value::Error(_) => name == "Result",
            Value::Tuple(_) | Value::Unit => name == TUPLE,
            Value::List(list) => match list.kind {
                Kind::Array if name == ARRAY => {
                    let length = ty.held().arg(1).foreign();
                    let length = length.and_then(|it| it.parse::<usize>().ok());
                    let item = ty.held().arg(0);
                    return match (length, list.get(0)) {
                        (Some(length), _) if length != list.len() => Some(false),
                        // Its numbers can have been taken for others when nobody had said it.
                        (_, Some(first)) if !item.is_any() => {
                            self.is_of(&first, item).filter(|is_it| *is_it)
                        }
                        _ => Some(true),
                    };
                }
                Kind::Array => name == SLICE,
                Kind::Set => name == "HashSet",
                Kind::Sorted => name == "BTreeSet",
                _ => matches!(name, "Vec" | SLICE | "VecDeque" | "LinkedList"),
            },
            Value::Map(_) => name.ends_with("Map"),
            _ => return None,
        })
    }

    pub fn method_expression(
        &mut self,
        it: &'a syn::ExprMethodCall,
        at: &At<'a>,
        want: &Ty,
    ) -> Result<'a> {
        let name = it.method.to_string();
        let given = match &it.turbofish {
            Some(given) => self.turbofish(given, at),
            None => Vec::new(),
        };
        let turbofish = given.first().unwrap_or(&ANY);
        let wanted = native::wanted_of(&name, want, turbofish);
        let receiver = match is_place(&it.receiver) && does_more(&it.receiver) {
            true => self.place(&it.receiver, at)?,
            false => self.eval_as(&it.receiver, at, &wanted)?,
        };
        let read = receiver.read();

        // What is behind it can have the method too.
        let mut there = read.clone();
        let mut is_behind = false;
        let mut counted = None;
        let mut found = self.own_function(&there, &name);
        while found.is_none() {
            there = match &there {
                Value::Counted(value) => {
                    counted = Some(there.clone());
                    (**value).clone()
                }
                Value::Struct(_) if !native::is_of_all(&name) => {
                    let Some(inside) = self.derefs(&there, "deref")? else {
                        break;
                    };
                    let inside_changes = native::changes(&inside.read(), &name)
                        || self.takes_place(&inside.read(), &name);
                    match inside_changes {
                        true => self.derefs(&there, "deref_mut")?.unwrap_or(inside),
                        false => inside,
                    }
                }
                _ => break,
            };
            is_behind |= matches!(there, Value::Place(_)) || matches!(read, Value::Struct(_));
            found = self.own_function(&there.read(), &name);
        }
        if let Some(mut function) = found {
            let names = function
                .sig
                .generics
                .params
                .iter()
                .filter_map(generic::name);
            function.generics = Rc::new(names.zip(given.iter().cloned()).collect());
            if function.this.is_none() || there.read().ty().is_some_and(|it| !it.args.is_empty()) {
                function.this = Some(Rc::new(type_of(&there.read())));
            }
            let types = self.parameters(&function);
            let arguments = self.arguments(&it.args, at, &types)?;
            let this = function.sig.receiver();
            let changes = this.is_some_and(|it| referred(it) == Some(true));
            let this = if !changes {
                let this = self.moved(&there.read());
                drop((there, receiver));
                this
            } else if matches!(there, Value::Place(_)) {
                there
            } else if matches!(receiver, Value::Place(_)) {
                receiver
            } else if is_place(&it.receiver) && !does_more(&it.receiver) {
                self.place(&it.receiver, at)?
            } else {
                there
            };
            let this = if matches!(this, Value::Unknown) {
                read
            } else {
                drop(read);
                this
            };
            // `self: Rc<Self>`.
            let is_counted = function.sig.receiver().is_some_and(|it| {
                let ty = path_of(&it.ty).and_then(|it| it.segments.last());
                it.colon_token.is_some()
                    && ty.is_some_and(|it| it.ident == "Rc" || it.ident == "Arc")
            });
            let this = counted.filter(|_| is_counted).unwrap_or(this);
            let takes = function
                .sig
                .receiver()
                .is_some_and(|it| referred(it).is_none());
            if takes {
                self.moves_out(&it.receiver, &this, at)?;
            }
            let mut given = vec![this];
            given.extend(arguments);
            let function = self.choose(function, &given)?;
            return self.function(&function, given, want);
        }
        if !is_behind {
            there = receiver;
        }
        let there = match there {
            there @ Value::Place(_) => there,
            // What is not shared can only change where it is.
            there
                if !is_behind
                    && native::changes(&there, &name)
                    && is_place(&it.receiver)
                    && !does_more(&it.receiver) =>
            {
                match self.place(&it.receiver, at)? {
                    Value::Unknown => there,
                    place => place,
                }
            }
            there => there,
        };
        // What it had is not there, but its type can be known.
        let known;
        let want = match name.as_str() {
            "unwrap_or_default" | "unwrap_or" | "unwrap_or_else" | "get_or_insert_default"
                if want.is_any() =>
            {
                known = self.known(&it.receiver, at).arg(0).clone();
                &known
            }
            _ => want,
        };
        drop(read);
        let mut types = native::given_to(&there, &name);
        // A list without anything can't say of what it is, but how it is written can.
        let is_filled = matches!(
            name.as_str(),
            "push" | "push_back" | "push_front" | "insert" | "resize" | "fill" | "set" | "replace"
        );
        if types.is_empty() && is_filled && it.args.iter().any(does_more) {
            let of = self.known(&it.receiver, at);
            types = self.given_to_method(&of, &name);
        }
        let arguments = self.arguments(&it.args, at, &types)?;
        if takes_it(&name) {
            self.moves_out(&it.receiver, &there, at)?;
        }
        self.method(there, &name, arguments, turbofish, want)
    }

    /// Whether a method of the code changes what it is called on.
    fn takes_place(&self, value: &Value<'a>, name: &str) -> bool {
        let function = self.own_function(value, name);
        let receiver = function.and_then(|it| it.sig.receiver());
        receiver.is_some_and(|it| it.reference.is_some() && it.mutability.is_some())
    }

    /// The type of an expression by how it is written, when what it is worth doesn't say it: a
    /// `None` is the same for all of them.
    /// `None::<u8>`, or the `Err::<u8, String>` of a call.
    fn said_of(&mut self, path: &'a syn::Path, at: &At<'a>) -> Ty {
        let name = match path.segments.last() {
            Some(it) if it.ident == "None" || it.ident == "Some" => "Option",
            Some(it) if it.ident == "Ok" || it.ident == "Err" => "Result",
            _ => return ANY.clone(),
        };
        match path.segments.last().map(|it| &it.arguments) {
            Some(syn::PathArguments::AngleBracketed(given)) => {
                Ty::new(name, self.turbofish(given, at))
            }
            _ => ANY.clone(),
        }
    }

    pub fn known(&mut self, expression: &'a Expr, at: &At<'a>) -> Ty {
        match bare(expression) {
            Expr::Unary(it) if matches!(it.op, syn::UnOp::Deref(_)) => self.known(&it.expr, at),
            Expr::Try(it) => self.known(&it.expr, at).arg(0).clone(),
            Expr::Await(it) => {
                let future = self.known(&it.base, at);
                match future.held().is("Future") {
                    true => future.held().arg(0).clone(),
                    false => ANY.clone(),
                }
            }
            Expr::Cast(it) => self.ty(&it.ty, at),
            Expr::Lit(it) => type_unless_loose(&literal(&it.lit, &ANY)),
            Expr::Array(it) => {
                let item = it.elems.first().map(|it| self.known(it, at));
                Ty::new(ARRAY, vec![item.unwrap_or_default()])
            }
            Expr::Repeat(it) => Ty::new(ARRAY, vec![self.known(&it.expr, at)]),
            Expr::Path(it) => match it.path.get_ident() {
                Some(name) => {
                    let name = name.to_string();
                    match at.ty(&name) {
                        Some(ty) if !ty.is_any() => (*ty).clone(),
                        Some(_) => at
                            .get(&name)
                            .map_or(ANY.clone(), |it| type_unless_loose(&it)),
                        None => match self.target(&[name], at) {
                            Target::Constant(it) => {
                                let at = self.inside_of(it.module, it.this, it.block);
                                self.ty(it.ty, &at)
                            }
                            _ => ANY.clone(),
                        },
                    }
                }
                None => self.said_of(&it.path, at),
            },
            Expr::Field(it) => {
                let base = self.known(&it.base, at);
                let name = member(&it.member);
                let base = match base.foreign() {
                    Some("Rc" | "Arc" | "RefCell" | "Ref" | "RefMut") => base.arg(0).clone(),
                    _ => base,
                };
                if base.is(TUPLE) {
                    return name.parse().map_or(ANY.clone(), |it| base.arg(it).clone());
                }
                let mut fields = self.fields_of(&base, None).into_iter();
                fields
                    .find(|it| it.0 == name)
                    .map_or(ANY.clone(), |it| it.1)
            }
            Expr::Index(it) => {
                let base = self.known(&it.expr, at);
                if let Some(function) = self.index.functions(&base.name, "index").first() {
                    let mut function = (*function).clone();
                    function.this = Some(Rc::new(base));
                    return self.gives(&function);
                }
                match (bare(&it.index), base.foreign()) {
                    (Expr::Range(_), _) => base,
                    (_, Some("HashMap" | "BTreeMap")) => base.arg(1).clone(),
                    _ => base.arg(0).clone(),
                }
            }
            Expr::Struct(it) => self.path_type(&it.path, at),
            // What it gives, for who calls it.
            Expr::Closure(it) => match &it.output {
                ReturnType::Type(_, ty) => self.ty(ty, at),
                ReturnType::Default => self.known(&it.body, at),
            },
            Expr::Block(it) => match it.block.stmts.last() {
                Some(syn::Stmt::Expr(it, None)) => self.known(it, at),
                _ => ANY.clone(),
            },
            Expr::Call(it) => match bare(&it.func) {
                Expr::Path(called) => {
                    let path = self.whole_path(called, at);
                    match self.target(&path, at) {
                        Target::Function(it) => self.gives(&it),
                        Target::Maker(ty, _) => ty,
                        Target::Native(_) if self.alias(called, at).is_some() => {
                            self.alias(called, at).unwrap_or_default()
                        }
                        Target::Native(path) => match &path[..] {
                            [name] if name == "vec" => {
                                let given = it.args.first().map(|it| self.known(it, at));
                                Ty::new("Vec", given.unwrap_or_default().args)
                            }
                            [name] if name == "format" => Ty::new("String", Vec::new()),
                            [.., name] if name == "Ok" || name == "Err" => {
                                self.said_of(&called.path, at)
                            }
                            [.., name] if name == "catch_unwind" => {
                                let given = it.args.first().map(|it| self.known(it, at));
                                Ty::new("Result", vec![given.unwrap_or_default()])
                            }
                            [.., name] if name == "AssertUnwindSafe" => {
                                let given = it.args.first().map(|it| self.known(it, at));
                                given.unwrap_or_default()
                            }
                            [.., of, _] if of == "String" => Ty::new("String", Vec::new()),
                            _ => ANY.clone(),
                        },
                        _ => ANY.clone(),
                    }
                }
                _ => ANY.clone(),
            },
            Expr::MethodCall(it) => {
                let base = self.known(&it.receiver, at);
                let name = it.method.to_string();
                if let Some(function) = self.index.functions(&base.name, &name).first() {
                    let mut function = (*function).clone();
                    function.this = Some(Rc::new(base));
                    if let Some(given) = &it.turbofish {
                        let names = function.sig.generics.params.iter();
                        let names = names.filter_map(generic::name);
                        let said = names.zip(self.turbofish(given, at));
                        function.generics = Rc::new(said.collect());
                    }
                    return self.gives(&function);
                }
                let maybe = |ty: &Ty| Ty::new("Option", vec![ty.clone()]);
                match (name.as_str(), base.foreign()) {
                    (
                        "clone" | "cloned" | "copied" | "as_ref" | "as_mut" | "as_deref" | "take"
                        | "filter" | "or" | "xor" | "or_else" | "inspect" | "rev" | "to_owned"
                        | "skip" | "step_by" | "iter" | "into_iter" | "iter_mut" | "peekable",
                        _,
                    ) => base,
                    ("get" | "get_mut" | "remove", Some("HashMap" | "BTreeMap")) => {
                        maybe(base.arg(1))
                    }
                    (
                        "unwrap" | "expect" | "unwrap_or" | "unwrap_or_default" | "borrow"
                        | "borrow_mut" | "lock" | "into_inner",
                        _,
                    ) => base.arg(0).clone(),
                    ("finish" | "hash_one", _) => Ty::new("u64", Vec::new()),
                    ("ok", _) => maybe(base.arg(0)),
                    ("err", _) => maybe(base.arg(1)),
                    (
                        "get" | "get_mut" | "first" | "last" | "first_mut" | "last_mut" | "pop"
                        | "pop_front" | "pop_back" | "front" | "back" | "next" | "next_back"
                        | "max" | "min" | "nth" | "find" | "peek",
                        Some(
                            "Vec" | ARRAY | SLICE | "VecDeque" | "HashSet" | "BTreeSet"
                            | "BinaryHeap" | EACH,
                        ),
                    ) => maybe(base.arg(0)),
                    _ => ANY.clone(),
                }
            }
            _ => ANY.clone(),
        }
    }

    fn gives(&mut self, function: &Function<'a>) -> Ty {
        // It is another one each time, if it is not said there.
        let mut open = open_names(function);
        open.retain(|name| !function.generics.iter().any(|it| it.0 == *name));
        if let ReturnType::Type(_, ty) = &function.sig.output
            && Open::is_in(&open, ty)
        {
            return ANY.clone();
        }
        let at = self.inside_function(function);
        let returns = self.returned(&function.sig.output, &at);
        match function.sig.asyncness {
            Some(_) => Ty::new("Future", vec![returns]),
            None => returns,
        }
    }

    pub fn structure(&mut self, it: &'a syn::ExprStruct, at: &At<'a>, want: &Ty) -> Result<'a> {
        let path = segments(&it.path);
        let (ty, variant) = match self.target(&path, at) {
            Target::Maker(ty, variant) => (Some(ty), variant),
            _ => {
                let ty = self.path_type(&it.path, at);
                (Some(ty).filter(|ty| self.is_own(&ty.name)), None)
            }
        };
        let Some(mut ty) = ty else {
            let mut fields = Vec::new();
            for field in &it.fields {
                fields.push((member(&field.member), self.value(&field.expr, at, &ANY)?));
            }
            let rest = self.maybe_rest(&it.rest, at)?;
            let made = native::structure(&path, &fields, &rest);
            let made = made.or_else(|| native::gpui::range(&path, &fields));
            let ty = Ty::new(&path[path.len() - 1], Vec::new());
            return Ok(made.unwrap_or_else(|| Value::structure(ty, fields)));
        };
        // It is what it is inside of its `impl`, or what someone waits for.
        if ty.args.is_empty() {
            let this = at.this.as_deref().filter(|this| this.name == ty.name);
            let known = this.or(Some(want.held()).filter(|want| want.name == ty.name));
            ty.args = known.map_or(Vec::new(), |it| it.args.clone());
        }
        let types = self.fields_of(&ty, variant.as_deref());
        let mut given = Vec::new();
        for field in &it.fields {
            let name = member(&field.member);
            let ty = types
                .iter()
                .find(|it| it.0 == name)
                .map_or(&ANY, |it| &it.1);
            given.push((name, self.typed_value(&field.expr, at, ty)?));
        }
        if let Some(rest) = &it.rest {
            let rest = match self.eval_as(rest, at, &ty)?.read() {
                Value::Default => self.default_of(&ty)?,
                rest => rest,
            };
            if let Value::Struct(rest) = rest {
                for (name, value) in rest.fields.borrow().iter() {
                    if !given.iter().any(|it| it.0 == *name) {
                        given.push((name.clone(), self.moved(value)));
                    }
                }
            }
        }
        // As they are declared, and not as they are written.
        let place = |name: &str| types.iter().position(|it| it.0 == name);
        given.sort_by_key(|it| place(&it.0));
        self.learn(&mut ty, variant.as_deref(), &given);
        Ok(match variant {
            Some(name) => self.variant(ty, name, given),
            None => self.watched(Value::structure(ty, given)),
        })
    }

    /// What the generic types of something made are, by what was put in it.
    fn learn(&self, ty: &mut Ty, variant: Option<&str>, given: &Fields<'a>) {
        if !ty.args.is_empty() {
            return;
        }
        let (fields, generics) = match (variant, self.index.structure(&ty.name)) {
            (None, Some(item)) => (&item.fields, &item.generics),
            (Some(variant), _) => {
                let Some(item) = self.index.source.enumeration(&ty.name) else {
                    return;
                };
                match item.variants.iter().find(|it| it.ident == variant) {
                    Some(it) => (&it.fields, &item.generics),
                    None => return,
                }
            }
            _ => return,
        };
        let open: Vec<_> = generic::names(generics).collect();
        if open.is_empty() {
            return;
        }
        let mut known = Vec::new();
        for (index, field) in fields.iter().enumerate() {
            let name = field.ident.as_ref().map(ToString::to_string);
            let name = name.unwrap_or(index.to_string());
            if let Some((_, value)) = given.iter().find(|it| it.0 == name) {
                tell(&field.ty, &type_unless_loose(value), &open, &mut known);
            }
        }
        if known.is_empty() {
            return;
        }
        let args = open.iter().map(|name| {
            let ty = known.iter().find(|it| it.0 == *name);
            ty.map_or(ANY.clone(), |it| it.1.clone())
        });
        ty.args = args.collect();
    }

    fn maybe_rest(&mut self, rest: &'a Option<Box<Expr>>, at: &At<'a>) -> Result<'a> {
        match rest {
            Some(rest) => Ok(self.eval(rest, at)?.read()),
            None => Ok(Value::Unit),
        }
    }

    /// Calls whatever can be called.
    pub fn call(&mut self, function: &Value<'a>, arguments: Values<'a>, want: &Ty) -> Result<'a> {
        self.step()?;
        match function.open() {
            Value::Closure(closure) => {
                let mut at = closure.at.inside();
                for (pattern, value) in closure.code.inputs.iter().zip(arguments) {
                    self.fits(pattern, &value, &at)?;
                }
                let returns = match &closure.code.output {
                    ReturnType::Type(_, ty) => self.ty(ty, &at),
                    ReturnType::Default => want.clone(),
                };
                at.returns = Rc::new(returns.clone());
                let body = &closure.code.body;
                let is_async = closure.code.asyncness.is_some();
                drop(closure);
                if is_async {
                    return Ok(Task::value(Code::Body(Body::Expr(body), at), returns));
                }
                self.deeper(&returns, |machine| {
                    let value = machine.value(body, &at, &returns);
                    machine.leave(&at, value)
                })
            }
            Value::Function(function) => {
                let function = self.choose((*function).clone(), &arguments)?;
                self.function(&function, arguments, want)
            }
            Value::Maker(made) => {
                let (ty, variant) = &*made;
                let types = self.fields_of(ty, variant.as_deref());
                let mut fields = Vec::new();
                for (index, value) in arguments.into_iter().enumerate() {
                    let ty = types.get(index).map_or(&ANY, |it| &it.1);
                    fields.push((index.to_string(), self.typed(value, ty)?));
                }
                Ok(match variant {
                    Some(name) => self.variant(ty.clone(), name.clone(), fields),
                    None => self.watched(Value::structure(ty.clone(), fields)),
                })
            }
            Value::Native(path) => {
                if let Some((last, ty)) = path.split_last()
                    && last == "default"
                    && self.is_own(&ty.to_vec())
                {
                    let ty = Ty {
                        name: ty.to_vec(),
                        args: Vec::new(),
                    };
                    return self.default_of(&ty);
                }
                let of = match path.len() {
                    0 | 1 => ANY.clone(),
                    count => Ty::new(&path[count - 2], Vec::new()),
                };
                self.native_function(&path, arguments, &of, &ANY, want)
            }
            _ => Ok(Value::Unknown),
        }
    }

    /// Runs the code of a function, where `return` ends.
    pub fn deeper(
        &mut self,
        returns: &Ty,
        run: impl FnOnce(&mut Self) -> Result<'a>,
    ) -> Result<'a> {
        self.depth += 1;
        if self.depth > DEEPEST {
            self.depth -= 1;
            return Err(Exit::Stop("it goes too deep".into()));
        }
        let value = run(self);
        self.depth -= 1;
        let value = match value {
            Err(Exit::Return(value)) => value,
            value => value?,
        };
        self.typed(value, returns)
    }

    pub fn function(&mut self, it: &Function<'a>, arguments: Values<'a>, want: &Ty) -> Result<'a> {
        let is_async = it.sig.asyncness.is_some();
        let want = match want.is("Future") && is_async {
            true => want.arg(0),
            false if is_async => &ANY,
            false => want,
        };
        let receiver = arguments.first().filter(|_| it.sig.receiver().is_some());
        let receiver = receiver.map(|it| type_of(&it.open()));
        let mut this = it.this.clone();
        if let Some(receiver) = receiver
            && (this.is_none() || !receiver.args.is_empty() && !receiver.is_any())
            && this.as_ref().is_none_or(|this| this.name == receiver.name)
        {
            this = Some(Rc::new(receiver));
        }
        // What it makes can say what it is of.
        if let Some(known) = &this
            && known.args.is_empty()
            && known.name == want.held().name
        {
            this = Some(Rc::new(want.held().clone()));
        }
        let mut generics = it.generics.to_vec();
        let open = open_names(it);
        if let (Some(block), Some(this)) = (it.block, &this) {
            tell(&block.self_ty, this, &open, &mut generics);
        }
        // What was not said is known by what it was given.
        for (input, value) in it.sig.inputs.iter().zip(&arguments) {
            if let FnArg::Typed(input) = input
                && !open.is_empty()
            {
                tell(&input.ty, &type_of(&value.open()), &open, &mut generics);
            }
        }
        // And by what is waited of it.
        if let ReturnType::Type(_, ty) = &it.sig.output {
            tell(ty, want, &open, &mut generics);
        }
        generic::leave_open(open, &mut generics);
        let mut at = At::new(it.module, this);
        at.generics = Rc::new(generics);
        at.block = it.block;
        for (input, value) in it.sig.inputs.iter().zip(arguments) {
            match input {
                FnArg::Receiver(_) => at.bind("self".into(), value),
                FnArg::Typed(input) => {
                    let ty = self.ty(&input.ty, &at);
                    let value = self.typed(value, &ty)?;
                    self.fits(&input.pat, &value, &at)?;
                    if let syn::Pat::Ident(it) = &*input.pat {
                        at.say(&it.ident.to_string(), &ty);
                        if matches!(&*input.ty, Type::Path(_)) {
                            at.own(&it.ident.to_string());
                        }
                    }
                }
            }
        }
        let returns = self.returned(&it.sig.output, &at);
        let returns = match returns.foreign() {
            Some(name) if name.starts_with(char::is_uppercase) && returns.args.is_empty() => {
                // `impl Trait` says less than who asks for it.
                let is_known = Whole::of(name).is_some() || name == "String";
                if is_known || want.is_any() {
                    returns
                } else {
                    want.clone()
                }
            }
            _ => returns.with(want.clone()),
        };
        at.returns = Rc::new(returns.clone());
        if is_async {
            return Ok(Task::value(Code::Body(Body::Block(it.body), at), returns));
        }
        let value = self.deeper(&returns, |machine| {
            let value = machine.block(it.body, &at, &returns);
            machine.leave(&at, value)
        })?;
        match &it.sig.output {
            ReturnType::Type(..) => Ok(value),
            ReturnType::Default => Ok(Value::Unit),
        }
    }

    /// A value that goes somewhere else. What is copied, and not moved, is another one there.
    pub fn moved(&self, value: &Value<'a>) -> Value<'a> {
        if !self.is_copied(value) {
            return value.clone();
        }
        let fields = |fields: &Fields<'a>| -> Fields<'a> {
            let fields = fields.iter();
            fields
                .map(|(name, it)| (name.clone(), self.moved(it)))
                .collect()
        };
        match value {
            Value::List(list) => {
                Value::of_kind(list.kind, list.all().iter().map(|it| self.moved(it)))
            }
            Value::Struct(it) => Value::structure(it.ty.clone(), fields(&it.fields.borrow())),
            Value::Option(Some(it)) => Value::some(self.moved(it)),
            Value::Good(it) => Value::good(self.moved(it)),
            Value::Error(it) => Value::error(self.moved(it)),
            Value::Tuple(it) => Value::tuple(it.iter().map(|it| self.moved(it))),
            Value::Variant(it) => Value::Variant(Rc::new(Variant {
                ty: it.ty.clone(),
                name: it.name.clone(),
                index: it.index,
                fields: fields(&it.fields),
                gone: Gone::new(),
            })),
            _ => value.clone(),
        }
    }

    pub fn is_copied(&self, value: &Value<'a>) -> bool {
        match value {
            Value::List(list) => list.kind == Kind::Array,
            Value::Struct(it) => self.index.has(&it.ty.name, "Copy"),
            Value::Option(Some(it)) | Value::Good(it) | Value::Error(it) => self.is_copied(it),
            Value::Tuple(it) => it.iter().any(|it| self.is_copied(it)),
            Value::Variant(it) => it.fields.iter().any(|it| self.is_copied(&it.1)),
            _ => false,
        }
    }

    /// `into()`, with the `From` that the code has for it.
    pub fn convert(&mut self, value: Value<'a>, to: &Ty) -> Result<'a> {
        if to.is("Cow") && !matches!(value.read(), Value::Variant(it) if it.ty.is("Cow")) {
            let is_own = match value.open() {
                Value::Text(it) => it.ty != "str",
                Value::List(it) => it.kind.grows(),
                _ => true,
            };
            let name = if is_own { "Owned" } else { "Borrowed" };
            return Ok(native::made("Cow", name, vec![("0".into(), value)]));
        }
        let to = to.held();
        if to.is_any() || value.open().ty().is_some_and(|ty| ty.name == to.name) {
            return Ok(value);
        }
        let is_own = self.is_own(&to.name);
        if is_own || value.open().ty().is_some() {
            let functions = self.index.functions(&to.name, "from");
            if let Some(function) = functions.first() {
                let mut function = (*function).clone();
                if !to.args.is_empty() {
                    function.this = Some(Rc::new(to.clone()));
                }
                let given = vec![value];
                let function = self.choose(function, &given)?;
                return self.function(&function, given, to);
            }
            if let Some(function) = self.own_function(&value.open(), "into") {
                return self.function(&function, vec![value], to);
            }
        }
        if to.is("Option") && !matches!(value.open(), Value::Option(_)) {
            let value = self.convert(value, to.arg(0))?;
            return Ok(Value::some(value));
        }
        self.made_from(value, to)
    }

    /// A value, now that its type is known.
    pub fn typed(&mut self, value: Value<'a>, ty: &Ty) -> Result<'a> {
        if ty.is_any() {
            return Ok(value);
        }
        let ty = ty.held();
        if matches!(ty.foreign(), Some(POINTER | "NonNull")) {
            return Ok(match &value {
                Value::Unknown => value,
                Value::Pointer(..) if ty.arg(0).is_any() => value,
                Value::Pointer(_, own) if !own.arg(0).is_any() => value,
                Value::Pointer(..) | Value::Place(_) | Value::Struct(_) | Value::List(_) => {
                    self.pointer_to(&value, ty)
                }
                _ => value,
            });
        }
        Ok(match &value {
            // A `&String` is given where a `&str` is asked.
            Value::Text(it) => match TEXTS.iter().find(|name| ty.is(name)) {
                Some(name) if *name != it.ty => Value::text_as(it.text.clone(), name),
                _ => value,
            },
            Value::Default => self.default_of(ty)?,
            Value::Integer(it, Whole::Any) => {
                let name = ty.foreign().unwrap_or_default();
                match (Whole::of(name), Float::of(name)) {
                    (Some(whole), _) => Value::Integer(*it, whole),
                    (_, Some(float)) => Value::Number(*it as f64, float),
                    _ => value,
                }
            }
            Value::Number(it, Float::Any) => match Float::of(ty.foreign().unwrap_or_default()) {
                Some(float) => Value::Number(float.round(*it), float),
                None => value,
            },
            Value::Option(Some(it)) if ty.is("Option") && self.is_typed(it, ty.arg(0)) => {
                Value::some(self.typed((**it).clone(), ty.arg(0))?)
            }
            Value::Good(it) if ty.is("Result") && self.is_typed(it, ty.arg(0)) => {
                Value::good(self.typed((**it).clone(), ty.arg(0))?)
            }
            Value::Error(it) if ty.is("Result") && self.is_typed(it, ty.arg(1)) => {
                Value::error(self.typed((**it).clone(), ty.arg(1))?)
            }
            Value::Tuple(it) if ty.is(TUPLE) && it.len() == ty.args.len() => {
                let mut values = Vec::new();
                for (it, ty) in it.iter().zip(&ty.args) {
                    values.push(self.typed(it.clone(), ty)?);
                }
                Value::tuple(values)
            }
            Value::List(list) if list.kind == Kind::Loose => self.collect(list.all(), ty)?,
            // Where it is, because others can have it too.
            Value::List(list) if ty.foreign().is_some() => {
                let item = ty.item();
                let all = list.all();
                match all.first() {
                    Some(first) if self.is_typed(first, &item) => {
                        let mut values = Vec::new();
                        for it in all {
                            values.push(self.typed(it, &item)?);
                        }
                        list.put_all(values);
                    }
                    _ => {}
                }
                value
            }
            Value::Counted(it) if matches!(ty.foreign(), Some("Rc" | "Arc")) => {
                match self.is_typed(it, ty.arg(0)) && Rc::strong_count(it) == 1 {
                    true => Value::Counted(Rc::new(self.typed((**it).clone(), ty.arg(0))?)),
                    false => value,
                }
            }
            Value::Task(task) if ty.is("Future") => {
                if task.returns.borrow().is_any() {
                    task.returns.replace(ty.arg(0).clone());
                }
                value
            }
            Value::Cell(cell) if cell.make.borrow().is_some() => {
                if let Some((_, of)) = &mut *cell.make.borrow_mut()
                    && of.is_any()
                {
                    *of = ty.arg(0).clone();
                }
                value
            }
            Value::Cell(cell) => {
                let inside = cell.value.borrow().clone();
                if self.is_typed(&inside, ty.arg(0)) {
                    let inside = self.typed(inside, ty.arg(0))?;
                    *cell.value.borrow_mut() = inside;
                }
                value
            }
            _ => value,
        })
    }

    /// Whether knowing its type can change it.
    fn is_typed(&self, value: &Value<'a>, ty: &Ty) -> bool {
        if ty.is_any() {
            return false;
        }
        match value {
            Value::Default => true,
            Value::Integer(_, Whole::Any) | Value::Number(_, Float::Any) => true,
            Value::Option(Some(it)) | Value::Good(it) => self.is_typed(it, ty.arg(0)),
            Value::Error(it) => self.is_typed(it, ty.arg(1)),
            Value::Tuple(it) => {
                let mut both = it.iter().zip(&ty.args);
                both.any(|(it, ty)| self.is_typed(it, ty))
            }
            Value::List(list) if list.kind == Kind::Loose => true,
            Value::List(list) => list.get(0).is_some_and(|it| self.is_typed(&it, &ty.item())),
            Value::Counted(it) => self.is_typed(it, ty.arg(0)),
            Value::Cell(it) if it.make.borrow().is_some() => true,
            Value::Cell(it) => self.is_typed(&it.value.borrow(), ty.arg(0)),
            Value::Task(it) => it.returns.borrow().is_any(),
            Value::Pointer(_, own) => own.arg(0).is_any(),
            _ => false,
        }
    }

    /// The default value of a type, written by hand or derived.
    pub fn default_of(&mut self, ty: &Ty) -> Result<'a> {
        if ty.is(TUPLE) {
            let mut values = Vec::new();
            for ty in &ty.args {
                values.push(self.default_of(ty)?);
            }
            return Ok(if values.is_empty() {
                Value::Unit
            } else {
                Value::tuple(values)
            });
        }
        if ty.is(ARRAY) {
            let count = ty
                .arg(1)
                .foreign()
                .and_then(|it| it.parse().ok())
                .unwrap_or(0);
            let value = self.default_of(ty.arg(0))?;
            let values = (0..count).map(|_| value.copy());
            return Ok(Value::of_kind(Kind::Array, values));
        }
        if let Some(function) = self.index.functions(&ty.name, "default").first() {
            let mut function = (*function).clone();
            function.this = Some(Rc::new(ty.clone()));
            return self.function(&function, Vec::new(), ty);
        }
        if let Some(item) = self.index.source.enumeration(&ty.name) {
            let is_default = |it: &&syn::Variant| {
                let mut attributes = it.attrs.iter();
                attributes.any(|it| it.path().is_ident("default"))
            };
            let variant = item.variants.iter().find(is_default);
            return Ok(variant.map_or(Value::Unknown, |variant| {
                self.variant(ty.clone(), variant.ident.to_string(), Vec::new())
            }));
        }
        if self.index.structure(&ty.name).is_none() {
            let inside = ty.arg(0).clone();
            return Ok(match ty.foreign() {
                Some("Box" | "Pin" | "ManuallyDrop" | "AssertUnwindSafe") => {
                    self.default_of(&inside)?
                }
                Some(name @ "Reverse") => {
                    let inside = self.default_of(&inside)?;
                    native::made(name, name, vec![("0".into(), inside)])
                }
                Some(name @ "Cow") => {
                    let inside = self.default_of(&inside)?;
                    native::made(name, "Owned", vec![("0".into(), inside)])
                }
                Some("Range") => {
                    let end = self.default_of(&inside)?;
                    Value::Range(Rc::new(Range {
                        start: Some(end.clone()),
                        end: Some(end),
                        is_closed: false,
                    }))
                }
                Some("RangeFull") => Value::Range(Rc::default()),
                Some("Rc" | "Arc") => Value::Counted(Rc::new(self.default_of(&inside)?)),
                Some(name) => match native::cell_of(name) {
                    Some(cell) if let Some(number) = native::atomic(cell) => {
                        let number = Ty::new(&number, Vec::new());
                        Value::cell(cell, self.default_of(&number)?)
                    }
                    Some("AtomicPtr") => {
                        let ty = Ty::new(POINTER, vec![inside]);
                        Value::cell("AtomicPtr", Value::pointer(0, ty))
                    }
                    Some(cell) if cell.starts_with("Once") => {
                        Value::cell(cell, Value::Option(None))
                    }
                    Some(cell) if inside.is_any() => Value::cell(cell, Value::Default),
                    Some(cell) => Value::cell(cell, self.default_of(&inside)?),
                    None => {
                        let made = native::hash::default_of(ty);
                        let made = made.or_else(|| native::default_of(name));
                        if let Some(Value::Map(map)) = &made
                            && !ty.arg(2).is_any()
                        {
                            map.borrow_mut().hasher = Some(self.default_of(ty.arg(2))?);
                        }
                        made.unwrap_or(Value::Default)
                    }
                },
                None => Value::Default,
            });
        }
        let mut fields = Vec::new();
        for (name, field) in self.fields_of(ty, None) {
            let ty = &field;
            let value = self.deeper(&ANY, |machine| machine.default_of(ty))?;
            fields.push((name, value));
        }
        Ok(self.watched(Value::structure(ty.clone(), fields)))
    }
}

/// The type that a `const N: usize` stands for.
fn number_type(value: &Value) -> Ty {
    match value {
        Value::Bool(it) => Ty::new(&it.to_string(), Vec::new()),
        _ => match value.whole() {
            Some(it) => Ty::new(&it.to_string(), Vec::new()),
            None => ANY.clone(),
        },
    }
}

/// The type of a value, as far as it can be seen.
/// The same, but a number that has no type yet can still be of any.
fn type_unless_loose(value: &Value) -> Ty {
    match is_loose(&value.read()) {
        true => ANY.clone(),
        false => type_of(value),
    }
}

/// Whether a function changes the one it is called on, or nothing when it takes it.
fn referred(it: &syn::Receiver) -> Option<bool> {
    let mut ty = &*it.ty;
    // `Pin<&mut Self>`.
    while let Some(path) = path_of(ty)
        && let Some(last) = path.segments.last()
        && last.ident == "Pin"
        && let PathArguments::AngleBracketed(given) = &last.arguments
        && let Some(syn::GenericArgument::Type(inside)) = given.args.first()
    {
        ty = inside;
    }
    match ty {
        Type::Reference(it) => Some(it.mutability.is_some()),
        _ => it.reference.as_ref().map(|_| it.mutability.is_some()),
    }
}

pub fn type_of(value: &Value) -> Ty {
    let one = |name: &str| Ty::new(name, Vec::new());
    match value {
        Value::Place(place) => type_of(&place.read()),
        Value::Bool(_) => one("bool"),
        Value::Integer(_, whole) => one(whole.name()),
        Value::Number(_, Float::F32) => one("f32"),
        Value::Number(..) => one("f64"),
        Value::Text(it) => one(it.ty),
        Value::Char(_) => one("char"),
        Value::Length(_) => one("Pixels"),
        Value::Color(_) => one("Hsla"),
        Value::Duration(_) => one("Duration"),
        Value::Option(it) => {
            let inside = it.as_ref().map_or(ANY.clone(), |it| type_of(it));
            Ty::new("Option", vec![inside])
        }
        Value::List(list) => {
            let name = match list.kind {
                Kind::Array => ARRAY,
                Kind::Set => "HashSet",
                Kind::Sorted => "BTreeSet",
                Kind::Heap => "BinaryHeap",
                Kind::Ring => "VecDeque",
                Kind::Linked => "LinkedList",
                _ => "Vec",
            };
            let item = list.get(0).map_or(ANY.clone(), |it| type_of(&it));
            let mut args = vec![item];
            if list.kind == Kind::Array {
                args.push(one(&list.len().to_string()));
            }
            Ty::new(name, args)
        }
        Value::Good(it) => Ty::new("Result", vec![type_of(it), ANY.clone()]),
        Value::Error(it) => Ty::new("Result", vec![ANY.clone(), type_of(it)]),
        Value::Counted(it) => Ty::new("Rc", vec![type_of(it)]),
        Value::Cell(it) => Ty::new(it.ty, vec![type_of(&it.value.borrow())]),
        Value::Map(map) => {
            let map = map.borrow();
            let name = if map.is_sorted { "BTreeMap" } else { "HashMap" };
            let first = map.entries.first();
            Ty::new(
                name,
                first.map_or(Vec::new(), |it| vec![type_of(&it.0), type_of(&it.1)]),
            )
        }
        Value::Tuple(values) => Ty::new(TUPLE, values.iter().map(type_of).collect()),
        Value::Unit => one(TUPLE),
        Value::Pointer(_, ty) => (**ty).clone(),
        Value::Task(it) => Ty::new("Future", vec![it.returns.borrow().clone()]),
        _ => value.ty().cloned().unwrap_or_default(),
    }
}
