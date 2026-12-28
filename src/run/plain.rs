//! Changes the macros of the standard library for the code they stand for, so that following them
//! is following that code.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use proc_macro2::TokenStream;
use syn::{
    Attribute, Expr, Item, Meta, Pat, Stmt, Token,
    parse::{ParseStream, Parser},
    parse_quote,
    punctuated::Punctuated,
    spanned::Spanned,
    visit_mut::{self, VisitMut},
};

use crate::read::{
    macros::Macros,
    source::{Name, segments},
};

pub struct Plain<'a> {
    pub macros: &'a Macros,
    pub module: &'a Name,
    pub file: String,
    pub whole_file: Option<PathBuf>,
    pub project: Option<PathBuf>,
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
        // Who calls a `#[track_caller]` is not known here.
        if let Expr::Call(call) = expression
            && let Expr::Path(path) = &*call.func
            && segments(&path.path).ends_with(&["Location".into(), "caller".into()])
        {
            let (file, line, col) = self.spot(path);
            *expression = parse_quote! { __location(#file, #line, #col) };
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
            file: String::new(),
            whole_file: None,
            project: None,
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

    /// Where some code is written.
    fn spot(&self, it: &impl Spanned) -> (&str, u32, u32) {
        let start = it.span().start();
        (&self.file, start.line as u32, start.column as u32 + 1)
    }

    /// The text of an expression that the compiler has to know: a literal, or one of its macros.
    fn text(&self, it: &Expr) -> Option<String> {
        match it {
            Expr::Lit(it) => Some(match &it.lit {
                syn::Lit::Str(it) => it.value(),
                syn::Lit::Int(it) => it.base10_digits().to_owned(),
                syn::Lit::Float(it) => it.base10_digits().to_owned(),
                syn::Lit::Bool(it) => it.value.to_string(),
                syn::Lit::Char(it) => it.value().to_string(),
                _ => return None,
            }),
            Expr::Macro(it) => self.literal(&it.mac),
            _ => None,
        }
    }

    fn literal(&self, call: &syn::Macro) -> Option<String> {
        let all = arguments(call.tokens.clone())?;
        match &segments(&call.path).pop()?[..] {
            "concat" => all.iter().map(|it| self.text(it)).collect(),
            // The rest are of when it is compiled.
            "env" | "option_env" => match &self.text(all.first()?)?[..] {
                "CARGO_MANIFEST_DIR" => Some(self.project.as_ref()?.to_string_lossy().into()),
                _ => None,
            },
            "stringify" => Some(call.tokens.to_string()),
            "file" => Some(self.file.clone()),
            "line" => Some(self.spot(&call.path).1.to_string()),
            _ => None,
        }
    }

    fn plain(&self, call: &syn::Macro) -> Option<Expr> {
        let name = segments(&call.path).pop()?;
        let tokens = call.tokens.clone();
        let (file, line, col) = self.spot(&call.path);
        match name.as_str() {
            "env" | "option_env" | "concat" => {
                let is_maybe = name == "option_env";
                match self.literal(call) {
                    Some(text) if is_maybe => Some(parse_quote! { Some(#text) }),
                    None if is_maybe => Some(parse_quote! { None }),
                    text => text.map(|text| parse_quote! { #text }),
                }
            }
            "include_str" | "include_bytes" => {
                let path = self.text(arguments(tokens)?.first()?)?;
                let path = self.whole_file.as_ref()?.parent()?.join(path);
                if name == "include_str" {
                    let text = std::fs::read_to_string(path).ok()?;
                    return Some(parse_quote! { #text });
                }
                let bytes = std::fs::read(path).ok()?;
                let bytes = proc_macro2::Literal::byte_string(&bytes);
                Some(parse_quote! { #bytes })
            }
            "line" => Some(parse_quote! { #line }),
            "column" => Some(parse_quote! { #col }),
            "file" => Some(parse_quote! { #file }),
            "module_path" => {
                let path = ["crate".to_owned()].into_iter().chain(self.module.clone());
                let path = path.collect::<Vec<_>>().join("::");
                Some(parse_quote! { #path })
            }
            "vec" | "smallvec" => syn::parse2(quote::quote! { ::vec([#tokens]) }).ok(),
            "matches" => matches.parse2(tokens).ok(),
            "addr_of" => syn::parse2(quote::quote! { &raw const #tokens }).ok(),
            "addr_of_mut" => syn::parse2(quote::quote! { &raw mut #tokens }).ok(),
            "offset_of" => offset_of.parse2(tokens).ok(),
            "format" => {
                let arguments = arguments(tokens)?;
                Some(parse_quote! { ::format(#arguments) })
            }
            "format_args" => {
                let arguments = arguments(tokens)?;
                Some(match literal(&arguments).filter(|it| is_plain(it)) {
                    Some(text) => {
                        let text = unescaped(&text);
                        parse_quote! { ::literal_arguments(#text) }
                    }
                    None => parse_quote! { ::arguments(::format(#arguments)) },
                })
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
                Some(parse_quote! { ::write(&mut #to, ::format(#text)) })
            }
            "print" | "println" | "eprint" | "eprintln" => {
                // What it writes can still do something.
                let arguments = arguments(tokens)?;
                Some(match arguments.is_empty() {
                    true => parse_quote! { () },
                    false => parse_quote! { ::print(::format(#arguments)) },
                })
            }
            "dbg" => {
                let arguments = arguments(tokens)?;
                Some(match arguments.len() {
                    1 => parse_quote! { #arguments },
                    _ => parse_quote! { (#arguments) },
                })
            }
            "pin" => Some(parse_quote! { ::pin(#tokens) }),
            "ready" => Some(parse_quote! {
                match #tokens {
                    ::std::task::Poll::Ready(it) => it,
                    ::std::task::Poll::Pending => return ::std::task::Poll::Pending,
                }
            }),
            "stringify" => {
                let text = tokens.to_string();
                Some(parse_quote! { #text })
            }
            "cfg" => {
                let holds = holds(&syn::parse2(tokens).ok()?);
                Some(parse_quote! { #holds })
            }
            "panic" | "unreachable" | "todo" | "unimplemented" => {
                let start = match name.as_str() {
                    "panic" => "",
                    "unreachable" => "internal error: entered unreachable code",
                    "todo" => "not yet implemented",
                    _ => "not implemented",
                };
                let said = said(tokens, start)?;
                Some(parse_quote! { __panic(#said, #file, #line, #col) })
            }
            "assert" | "debug_assert" => {
                let mut all = arguments(tokens)?.into_iter();
                let holds = all.next()?;
                let rest: Vec<_> = all.collect();
                let said = match rest.is_empty() {
                    true => {
                        let text = format!("assertion failed: {}", written(&holds));
                        parse_quote! { #text }
                    }
                    false => said(quote::quote! { #(#rest),* }, "")?,
                };
                Some(parse_quote! { if !(#holds) { __panic(#said, #file, #line, #col) } })
            }
            "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => {
                let mut both = arguments(tokens)?.into_iter();
                let (one, other) = (both.next()?, both.next()?);
                let rest: Vec<_> = both.collect();
                let is_equal = name.ends_with("eq");
                let sign = if is_equal { "==" } else { "!=" };
                let start = format!("assertion `left {sign} right` failed");
                let said: Expr = match rest.is_empty() {
                    true => parse_quote! { #start },
                    false => parse_quote! { format!("{}: {}", #start, format!(#(#rest),*)) },
                };
                // They are only looked at, and once.
                Some(parse_quote! {
                    match (&#one, &#other) {
                        (left, right) => if (*left == *right) != #is_equal {
                            __panic(
                                format!("{}\n  left: {:?}\n right: {:?}", #said, left, right),
                                #file, #line, #col
                            )
                        }
                    }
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

/// A text with the values that are literal in it, as the compiler writes them.
fn literal(all: &Punctuated<Expr, Token![,]>) -> Option<String> {
    let text = match all.first()? {
        Expr::Lit(it) => match &it.lit {
            syn::Lit::Str(it) => it.value(),
            _ => return None,
        },
        _ => return None,
    };
    let mut values = all.iter().skip(1);
    let mut parts = text.split("{}");
    let mut whole = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let Some(Expr::Lit(value)) = values.next() else {
            return Some(text);
        };
        whole += &match &value.lit {
            syn::Lit::Str(it) => it.value(),
            syn::Lit::Int(it) if it.suffix().is_empty() => it.base10_digits().to_owned(),
            _ => return Some(text),
        };
        whole += part;
    }
    Some(match values.next() {
        Some(_) => text,
        None => whole,
    })
}

/// Whether there is nothing to write in it.
fn is_plain(text: &str) -> bool {
    let text = text.replace("{{", "").replace("}}", "");
    !text.contains(['{', '}'])
}

fn unescaped(text: &str) -> String {
    text.replace("{{", "{").replace("}}", "}")
}

/// What a panic says. It is a `&str` when there is nothing to write in it.
fn said(tokens: TokenStream, start: &str) -> Option<Expr> {
    let all = arguments(tokens.clone())?;
    if all.is_empty() {
        let text = if start.is_empty() {
            "explicit panic"
        } else {
            start
        };
        return Some(parse_quote! { #text });
    }
    let text = literal(&all);
    let is_plain = text.as_deref().is_some_and(is_plain);
    if start.is_empty() {
        if is_plain {
            let text = unescaped(&text?);
            return Some(parse_quote! { #text });
        }
        return Some(parse_quote! { format!(#tokens) });
    }
    Some(parse_quote! { format!("{}: {}", #start, format!(#tokens)) })
}

/// Some code as someone would write it.
fn written(it: &Expr) -> String {
    let mut text = quote::quote!(#it).to_string();
    let tight = [
        (" . ", "."),
        (" (", "("),
        ("( ", "("),
        (" )", ")"),
        (" [", "["),
        ("[ ", "["),
        (" ]", "]"),
        (" ,", ","),
        (" :: ", "::"),
        ("! ", "!"),
        (" ?", "?"),
    ];
    for (loose, tight) in tight {
        text = text.replace(loose, tight);
    }
    // One alone is a reference, and two are not.
    text = text.replace(" & ", " &");
    if let Some(rest) = text.strip_prefix("& ") {
        text = format!("&{rest}");
    }
    for sign in [
        "==", "&&", "||", "+", "-", "/", "<", ">", "%", "<=", ">=", "!=",
    ] {
        text = text.replace(&format!(" {sign}("), &format!(" {sign} ("));
    }
    text
}

/// The ones of a `thread_local!`. The attribute says that each thread has its own.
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
            items.push(
                parse_quote! { #(#attributes)* #vis static #name: #ty = #[thread_local] (#value); },
            );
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
