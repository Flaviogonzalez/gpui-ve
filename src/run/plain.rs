//! Changes the macros of the standard library for the code they stand for, so that following them
//! is following that code.

use proc_macro2::TokenStream;
use syn::{
    Attribute, Expr, Meta, Pat, Stmt, Token,
    parse::{ParseStream, Parser},
    parse_quote,
    punctuated::Punctuated,
    visit_mut::{self, VisitMut},
};

use crate::read::{
    macros::Macros,
    source::{Name, segments},
};

pub struct Plain<'a> {
    pub macros: &'a Macros,
    pub module: &'a Name,
}

impl VisitMut for Plain<'_> {
    fn visit_expr_mut(&mut self, expression: &mut Expr) {
        if let Expr::Macro(call) = expression
            && let Some(plain) = self.plain(&call.mac)
        {
            *expression = plain;
        }
        visit_mut::visit_expr_mut(self, expression);
    }

    fn visit_block_mut(&mut self, block: &mut syn::Block) {
        block.stmts.retain(|statement| match statement {
            Stmt::Local(it) => is_here(&it.attrs),
            Stmt::Macro(it) => is_here(&it.attrs),
            Stmt::Expr(Expr::Block(it), _) => is_here(&it.attrs),
            Stmt::Expr(Expr::If(it), _) => is_here(&it.attrs),
            _ => true,
        });
        for statement in &mut block.stmts {
            if let Stmt::Macro(call) = statement
                && let Some(plain) = self.plain(&call.mac)
            {
                *statement = Stmt::Expr(plain, call.semi_token);
            }
        }
        visit_mut::visit_block_mut(self, block);
    }
}

impl Plain<'_> {
    fn plain(&self, call: &syn::Macro) -> Option<Expr> {
        let name = segments(&call.path).pop()?;
        let tokens = call.tokens.clone();
        match name.as_str() {
            "vec" | "smallvec" => syn::parse2(quote::quote! { [#tokens] }).ok(),
            "matches" => matches.parse2(tokens).ok(),
            "format" => {
                let arguments = Punctuated::<Expr, Token![,]>::parse_terminated;
                let arguments = arguments.parse2(tokens).ok()?;
                Some(parse_quote! { format(#arguments) })
            }
            "cfg" => {
                let holds = holds(&syn::parse2(tokens).ok()?);
                Some(parse_quote! { #holds })
            }
            "panic" | "unreachable" | "todo" | "unimplemented" => Some(parse_quote! { panic() }),
            "assert" | "assert_eq" | "assert_ne" | "debug_assert" | "debug_assert_eq"
            | "debug_assert_ne" => Some(parse_quote! { () }),
            _ => self.made(call),
        }
    }

    fn made(&self, call: &syn::Macro) -> Option<Expr> {
        let made: TokenStream = self.macros.expand(self.module, call)?;
        syn::parse2(quote::quote! { { #made } }).ok()
    }
}

fn matches(input: ParseStream) -> syn::Result<Expr> {
    let value: Expr = input.parse()?;
    input.parse::<Token![,]>()?;
    let pattern = Pat::parse_multi_with_leading_vert(input)?;
    let guard = match input.parse::<Option<Token![if]>>()? {
        Some(_) => Some(input.parse::<Expr>()?),
        None => None,
    };
    input.parse::<Option<Token![,]>>()?;
    let guard = guard.map(|guard| quote::quote! { if #guard });
    Ok(parse_quote! { match #value { #pattern #guard => true, _ => false } })
}

/// Whether something is there for this system, by its `#[cfg]`.
pub fn is_here(attributes: &[Attribute]) -> bool {
    attributes.iter().all(|attribute| {
        let is_cfg = attribute.path().is_ident("cfg");
        !is_cfg || attribute.parse_args().is_ok_and(|meta| holds(&meta))
    })
}

fn holds(meta: &Meta) -> bool {
    let inside = |list: &syn::MetaList| -> Vec<bool> {
        let all = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated);
        all.iter().flatten().map(holds).collect()
    };
    match meta {
        Meta::List(list) if list.path.is_ident("not") => !inside(list).contains(&true),
        Meta::List(list) if list.path.is_ident("any") => inside(list).contains(&true),
        Meta::List(list) if list.path.is_ident("all") => !inside(list).contains(&false),
        Meta::NameValue(meta) if meta.path.is_ident("target_os") => {
            crate::read::source::text_of(&meta.value).as_deref() == Some(std::env::consts::OS)
        }
        Meta::Path(path) if path.is_ident("windows") => cfg!(windows),
        Meta::Path(path) if path.is_ident("unix") => cfg!(unix),
        _ => false,
    }
}
