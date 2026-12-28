//! What the generic names of a function, an `impl` or a `struct` stand for, by comparing what is
//! written with what there is.

use syn::{Expr, GenericArgument, PathArguments, Type, visit::Visit};

use super::{
    index::{bare, path_of},
    native::TRY,
    ty::{ARRAY, SLICE, TUPLE, Ty},
    value::Function,
};

/// The names that a list of generics gives, without the lifetimes.
pub fn names(generics: &syn::Generics) -> impl Iterator<Item = String> + '_ {
    generics.params.iter().filter_map(name)
}

pub fn name(it: &syn::GenericParam) -> Option<String> {
    match it {
        syn::GenericParam::Type(it) => Some(it.ident.to_string()),
        syn::GenericParam::Const(it) => Some(it.ident.to_string()),
        syn::GenericParam::Lifetime(_) => None,
    }
}

/// The ones that a function and its `impl` leave open.
pub fn open_names(function: &Function) -> Vec<String> {
    let block = function.block.map(|it| &it.generics);
    let all = [Some(&function.sig.generics), block].into_iter().flatten();
    all.flat_map(names).collect()
}

/// The ones that nobody said are not known, instead of a type with that name.
pub fn leave_open(open: Vec<String>, all: &mut Vec<(String, Ty)>) {
    for name in open {
        if !all.iter().any(|it| it.0 == name) {
            all.push((name, Ty::default()));
        }
    }
}

/// Says in `all` what the `open` names of a written type are, when it is `ty`.
pub fn tell(written: &Type, ty: &Ty, open: &[String], all: &mut Vec<(String, Ty)>) {
    if ty.is_any() {
        return;
    }
    let mut say = |name: String, ty: &Ty| {
        if open.contains(&name) && !ty.is_any() && !all.iter().any(|it| it.0 == name) {
            all.push((name, ty.clone()));
        }
    };
    match bare(written) {
        Type::Path(it) => {
            let Some(last) = it.path.segments.last() else {
                return;
            };
            if let Some(name) = it.path.get_ident()
                && open.contains(&name.to_string())
            {
                return say(name.to_string(), ty);
            }
            let PathArguments::AngleBracketed(given) = &last.arguments else {
                return;
            };
            let is_try = ty.is(TRY) && (last.ident == "Option" || last.ident == "Result");
            if !is_try && ty.name.last().is_none_or(|name| last.ident != name) {
                return;
            }
            let given = given.args.iter();
            let given = given.filter(|it| !matches!(it, GenericArgument::Lifetime(_)));
            for (it, ty) in given.zip(&ty.args) {
                match it {
                    GenericArgument::Type(it) => tell(it, ty, open, all),
                    GenericArgument::Const(it) => tell_length(it, ty, open, all),
                    _ => {}
                }
            }
        }
        Type::Tuple(it) if ty.is(TUPLE) => {
            for (it, ty) in it.elems.iter().zip(&ty.args) {
                tell(it, ty, open, all);
            }
        }
        Type::Array(it) if ty.is(ARRAY) => {
            tell(&it.elem, ty.arg(0), open, all);
            tell_length(&it.len, ty.arg(1), open, all);
        }
        Type::Slice(it) if matches!(ty.foreign(), Some(ARRAY | SLICE | "Vec")) => {
            tell(&it.elem, ty.arg(0), open, all);
        }
        _ => {}
    }
}

fn tell_length(written: &Expr, ty: &Ty, open: &[String], all: &mut Vec<(String, Ty)>) {
    if let Expr::Path(it) = written
        && let Some(name) = it.path.get_ident().map(ToString::to_string)
        && open.contains(&name)
        && !ty.is_any()
        && !all.iter().any(|it| it.0 == name)
    {
        all.push((name, ty.clone()));
    }
}

/// Looks for what is not one type in a written one.
pub struct Open<'n> {
    names: &'n [String],
    is_open: bool,
}

impl<'n> Open<'n> {
    pub fn is_in(names: &'n [String], ty: &Type) -> bool {
        let is_open = false;
        let mut open = Self { names, is_open };
        open.visit_type(ty);
        open.is_open
    }
}

impl<'ast> Visit<'ast> for Open<'_> {
    fn visit_type_impl_trait(&mut self, _: &'ast syn::TypeImplTrait) {
        self.is_open = true;
    }

    fn visit_type_trait_object(&mut self, _: &'ast syn::TypeTraitObject) {
        self.is_open = true;
    }

    fn visit_type(&mut self, it: &'ast Type) {
        let first = path_of(it).and_then(|it| it.segments.first());
        self.is_open |= first.is_some_and(|it| self.names.iter().any(|name| it.ident == name));
        syn::visit::visit_type(self, it);
    }
}
