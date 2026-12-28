//! Changes the macros of the standard library for the code they stand for, so that following them
//! is following that code.

use std::collections::{BTreeMap, BTreeSet};

use proc_macro2::TokenStream;
use syn::{
    Attribute, Expr, Item, Meta, Pat, Stmt, Token,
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
    /// The names that the module already has.
    pub names: BTreeSet<String>,
    /// What was inside of a function, and goes to its module.
    pub lifted: Vec<Item>,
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
        self.lift(block);
    }
}

/// `offset_of!(Type, field.other)`, as a call that has the type and the names.
fn offset_of(input: ParseStream) -> syn::Result<Expr> {
    let ty: syn::Type = input.parse()?;
    input.parse::<Token![,]>()?;
    let path = input.parse::<TokenStream>()?.to_string().replace(' ', "");
    Ok(parse_quote! { __offset_of::<#ty>(#path) })
}

impl<'a> Plain<'a> {
    pub fn new(macros: &'a Macros, module: &'a Name) -> Self {
        Self {
            macros,
            module,
            names: BTreeSet::new(),
            lifted: Vec::new(),
        }
    }

    /// What a function has inside is the same out of it, with another name if that one is of
    /// something else.
    fn lift(&mut self, block: &mut syn::Block) {
        let mut items = Vec::new();
        block.stmts.retain_mut(|statement| match statement {
            Stmt::Item(item) => {
                items.push(item.clone());
                false
            }
            Stmt::Macro(it) if it.mac.path.is_ident("thread_local") => {
                items.extend(statics(&it.mac));
                false
            }
            _ => true,
        });
        let mut names = BTreeMap::new();
        for name in items.iter().filter_map(name_of) {
            let mut new = name.to_string();
            while !self.names.insert(new.clone()) {
                new.push('_');
            }
            if name != new {
                names.insert(name.to_string(), syn::Ident::new(&new, name.span()));
            }
        }
        if !names.is_empty() {
            let mut rename = Rename(names);
            rename.visit_block_mut(block);
            items
                .iter_mut()
                .for_each(|item| rename.visit_item_mut(item));
        }
        self.lifted.extend(items);
    }

    fn plain(&self, call: &syn::Macro) -> Option<Expr> {
        let name = segments(&call.path).pop()?;
        let tokens = call.tokens.clone();
        match name.as_str() {
            "vec" | "smallvec" => syn::parse2(quote::quote! { vec([#tokens]) }).ok(),
            "matches" => matches.parse2(tokens).ok(),
            "addr_of" => syn::parse2(quote::quote! { &raw const #tokens }).ok(),
            "addr_of_mut" => syn::parse2(quote::quote! { &raw mut #tokens }).ok(),
            "offset_of" => offset_of.parse2(tokens).ok(),
            "format" | "format_args" => {
                let arguments = arguments(tokens)?;
                Some(parse_quote! { format(#arguments) })
            }
            "write" | "writeln" => {
                let mut all = arguments(tokens)?.into_iter();
                let to = all.next()?;
                let mut text: Punctuated<Expr, Token![,]> = all.collect();
                if name == "writeln" {
                    let line = match text.first() {
                        Some(first) => crate::read::source::text_of(first)? + "\n",
                        None => "\n".to_owned(),
                    };
                    match text.first_mut() {
                        Some(first) => *first = parse_quote! { #line },
                        None => text.push(parse_quote! { #line }),
                    }
                }
                Some(parse_quote! { write(&mut #to, format(#text)) })
            }
            "print" | "println" | "eprint" | "eprintln" => {
                // What it writes can still do something.
                let arguments = arguments(tokens)?;
                Some(match arguments.is_empty() {
                    true => parse_quote! { () },
                    false => parse_quote! { print(format(#arguments)) },
                })
            }
            "dbg" => {
                let arguments = arguments(tokens)?;
                Some(match arguments.len() {
                    1 => parse_quote! { #arguments },
                    _ => parse_quote! { (#arguments) },
                })
            }
            "pin" => Some(parse_quote! { pin(#tokens) }),
            "ready" => Some(parse_quote! {
                match #tokens {
                    ::std::task::Poll::Ready(it) => it,
                    ::std::task::Poll::Pending => return ::std::task::Poll::Pending,
                }
            }),
            "concat" => {
                let texts = arguments(tokens)?.into_iter();
                let texts = texts.map(|it| match it {
                    Expr::Lit(it) => Some(match it.lit {
                        syn::Lit::Str(it) => it.value(),
                        syn::Lit::Char(it) => it.value().to_string(),
                        syn::Lit::Int(it) => it.base10_digits().to_owned(),
                        syn::Lit::Float(it) => it.base10_digits().to_owned(),
                        syn::Lit::Bool(it) => it.value.to_string(),
                        _ => return None,
                    }),
                    _ => None,
                });
                let text: String = texts.collect::<Option<_>>()?;
                Some(parse_quote! { #text })
            }
            "stringify" => {
                let text = tokens.to_string();
                Some(parse_quote! { #text })
            }
            "cfg" => {
                let holds = holds(&syn::parse2(tokens).ok()?);
                Some(parse_quote! { #holds })
            }
            "panic" | "unreachable" | "todo" | "unimplemented" => Some(parse_quote! { panic() }),
            "assert" | "debug_assert" => {
                let holds = arguments(tokens)?.into_iter().next()?;
                Some(parse_quote! { if !(#holds) { panic() } })
            }
            "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => {
                let mut both = arguments(tokens)?.into_iter();
                let (one, other) = (both.next()?, both.next()?);
                Some(match name.ends_with("eq") {
                    true => parse_quote! { if !(#one == #other) { panic() } },
                    false => parse_quote! { if #one == #other { panic() } },
                })
            }
            _ => self.made(call),
        }
    }

    fn made(&self, call: &syn::Macro) -> Option<Expr> {
        let made: TokenStream = self.macros.expand(self.module, call)?;
        syn::parse2(quote::quote! { { #made } }).ok()
    }
}

fn arguments(tokens: TokenStream) -> Option<Punctuated<Expr, Token![,]>> {
    let arguments = Punctuated::<Expr, Token![,]>::parse_terminated;
    arguments.parse2(tokens).ok()
}

/// The ones of a `thread_local!`. There is only one thread, so they are like the others.
pub fn statics(call: &syn::Macro) -> Vec<Item> {
    let statics = |input: ParseStream| {
        let mut items = Vec::new();
        while !input.is_empty() {
            let attributes = input.call(Attribute::parse_outer)?;
            let vis: syn::Visibility = input.parse()?;
            input.parse::<Token![static]>()?;
            let name: syn::Ident = input.parse()?;
            input.parse::<Token![:]>()?;
            let ty: syn::Type = input.parse()?;
            input.parse::<Token![=]>()?;
            let value: Expr = input.parse()?;
            input.parse::<Option<Token![;]>>()?;
            items.push(parse_quote! { #(#attributes)* #vis static #name: #ty = #value; });
        }
        Ok(items)
    };
    statics.parse2(call.tokens.clone()).unwrap_or_default()
}

pub fn name_of(item: &Item) -> Option<syn::Ident> {
    Some(match item {
        Item::Fn(it) => it.sig.ident.clone(),
        Item::Struct(it) => it.ident.clone(),
        Item::Enum(it) => it.ident.clone(),
        Item::Const(it) => it.ident.clone(),
        Item::Static(it) => it.ident.clone(),
        Item::Trait(it) => it.ident.clone(),
        Item::Type(it) => it.ident.clone(),
        _ => return None,
    })
}

struct Rename(BTreeMap<String, syn::Ident>);

impl Rename {
    fn change(&self, name: &mut syn::Ident) {
        if let Some(new) = self.0.get(&name.to_string()) {
            *name = new.clone();
        }
    }
}

impl VisitMut for Rename {
    fn visit_path_mut(&mut self, path: &mut syn::Path) {
        if let Some(first) = path.segments.first_mut() {
            self.change(&mut first.ident);
        }
        visit_mut::visit_path_mut(self, path);
    }

    fn visit_item_mut(&mut self, item: &mut Item) {
        match item {
            Item::Fn(it) => self.change(&mut it.sig.ident),
            Item::Struct(it) => self.change(&mut it.ident),
            Item::Enum(it) => self.change(&mut it.ident),
            Item::Const(it) => self.change(&mut it.ident),
            Item::Static(it) => self.change(&mut it.ident),
            Item::Trait(it) => self.change(&mut it.ident),
            Item::Type(it) => self.change(&mut it.ident),
            _ => {}
        }
        visit_mut::visit_item_mut(self, item);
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
