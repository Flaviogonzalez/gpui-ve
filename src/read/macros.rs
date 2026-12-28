//! Expands the macros that are written with `macro_rules!` in the code that is read, because what
//! they make is as much a part of it as the rest.
//!
//! What isn't Rust, or doesn't fit any rule, stays as it was.

use std::collections::BTreeMap;

use proc_macro2::{Delimiter, Group, Ident, Punct, Spacing, Span, TokenStream, TokenTree};
use quote::{ToTokens, TokenStreamExt};
use syn::{
    ImplItem, Item, ItemMacro, Lit, Macro, TraitItem,
    ext::IdentExt,
    parse::{ParseStream, Parser, discouraged::Speculative},
};

use super::source::{Name, segments};

/// A macro that makes another one, and so on, ends before this.
const DEEPEST: usize = 16;

/// The macros of a crate, by the module that has them and their name.
#[derive(Default)]
pub struct Macros {
    rules: BTreeMap<(Name, String), Vec<Rule>>,
}

struct Rule {
    takes: Vec<Piece>,
    makes: Vec<Piece>,
}

/// A piece of what a rule takes or makes.
enum Piece {
    Token(TokenTree),
    /// `$name:kind`. What a rule makes has no kind.
    Name(String, Option<String>),
    Group(Delimiter, Vec<Piece>),
    /// `$(...),*`
    Repeat {
        pieces: Vec<Piece>,
        separator: Option<TokenTree>,
        times: char,
    },
}

#[derive(Clone)]
enum Bound {
    One(TokenStream),
    Many(Vec<Bound>),
}

type Bounds = BTreeMap<String, Bound>;

impl Macros {
    pub fn add(&mut self, module: &Name, item: &ItemMacro) {
        let Some(name) = &item.ident else { return };
        if !item.mac.path.is_ident("macro_rules") {
            return;
        }
        if let Some(rules) = rules(item.mac.tokens.clone()) {
            self.rules.insert((module.clone(), name.to_string()), rules);
        }
    }

    /// What a macro makes. A macro can be used before its module says so, so the closest one with
    /// its name is enough.
    pub fn expand(&self, module: &Name, called: &Macro) -> Option<TokenStream> {
        let name = segments(&called.path).pop()?;
        let here = self.rules.get(&(module.clone(), name.clone()));
        let rules = here.or_else(|| {
            let mut all = self.rules.iter();
            all.find_map(|((_, other), rules)| (*other == name).then_some(rules))
        })?;
        rules.iter().find_map(|rule| {
            let mut bounds = Bounds::new();
            let parser = |input: ParseStream| {
                take(input, &rule.takes, &mut bounds)?;
                if input.is_empty() {
                    Ok(())
                } else {
                    Err(input.error("there is more"))
                }
            };
            parser.parse2(called.tokens.clone()).ok()?;
            let mut made = TokenStream::new();
            make(&rule.makes, &bounds, &mut made)?;
            Some(made)
        })
    }

    pub fn items(&self, module: &Name, items: Vec<Item>) -> Vec<Item> {
        self.items_in(module, items, 0)
    }

    fn items_in(&self, module: &Name, items: Vec<Item>, depth: usize) -> Vec<Item> {
        let mut expanded = Vec::new();
        for mut item in items {
            match &mut item {
                Item::Macro(call) if call.ident.is_none() && depth < DEEPEST => {
                    let made = self.expand(module, &call.mac);
                    let made = made.and_then(|made| syn::parse2::<syn::File>(made).ok());
                    if let Some(made) = made {
                        expanded.extend(self.items_in(module, made.items, depth + 1));
                        continue;
                    }
                }
                Item::Impl(block) => {
                    let items = std::mem::take(&mut block.items);
                    for item in items {
                        let made = match &item {
                            ImplItem::Macro(call) => self.expand(module, &call.mac),
                            _ => None,
                        };
                        let made = made.and_then(|made| {
                            let made = quote::quote! { impl Made { #made } };
                            syn::parse2::<syn::ItemImpl>(made).ok()
                        });
                        match made {
                            Some(made) => block.items.extend(made.items),
                            None => block.items.push(item),
                        }
                    }
                }
                Item::Trait(block) => {
                    let items = std::mem::take(&mut block.items);
                    for item in items {
                        let made = match &item {
                            TraitItem::Macro(call) => self.expand(module, &call.mac),
                            _ => None,
                        };
                        let made = made.and_then(|made| {
                            let made = quote::quote! { trait Made { #made } };
                            syn::parse2::<syn::ItemTrait>(made).ok()
                        });
                        match made {
                            Some(made) => block.items.extend(made.items),
                            None => block.items.push(item),
                        }
                    }
                }
                _ => {}
            }
            expanded.push(item);
        }
        expanded
    }
}

/// `(takes) => { makes }; ...`
fn rules(tokens: TokenStream) -> Option<Vec<Rule>> {
    let mut tokens = tokens.into_iter().peekable();
    let mut rules = Vec::new();
    while tokens.peek().is_some() {
        let TokenTree::Group(takes) = tokens.next()? else {
            return None;
        };
        // `=>`
        tokens.next()?;
        tokens.next()?;
        let TokenTree::Group(makes) = tokens.next()? else {
            return None;
        };
        rules.push(Rule {
            takes: pieces(takes.stream(), true)?,
            makes: pieces(makes.stream(), false)?,
        });
        if tokens.peek().is_some() {
            tokens.next()?;
        }
    }
    Some(rules)
}

fn pieces(tokens: TokenStream, has_kinds: bool) -> Option<Vec<Piece>> {
    let is = |token: &TokenTree, c: char| matches!(token, TokenTree::Punct(p) if p.as_char() == c);
    let mut tokens = tokens.into_iter().peekable();
    let mut pieces = Vec::new();
    while let Some(token) = tokens.next() {
        if let TokenTree::Group(group) = &token {
            let inside = self::pieces(group.stream(), has_kinds)?;
            pieces.push(Piece::Group(group.delimiter(), inside));
            continue;
        }
        if !is(&token, '$') {
            pieces.push(Piece::Token(token));
            continue;
        }
        match tokens.next()? {
            // The paths of the other crate start with its name, and those of this one with `crate`.
            TokenTree::Ident(name) if name == "crate" => pieces.push(Piece::Token(name.into())),
            TokenTree::Ident(name) => {
                let mut kind = None;
                if has_kinds {
                    tokens.next().filter(|token| is(token, ':'))?;
                    kind = Some(tokens.next()?.to_string());
                }
                pieces.push(Piece::Name(name.to_string(), kind));
            }
            TokenTree::Group(group) => {
                let times = |token: &TokenTree| match token {
                    TokenTree::Punct(p) if "*+?".contains(p.as_char()) => Some(p.as_char()),
                    _ => None,
                };
                let next = tokens.next()?;
                let (separator, times) = match times(&next) {
                    Some(times) => (None, times),
                    None => (Some(next), times(&tokens.next()?)?),
                };
                pieces.push(Piece::Repeat {
                    pieces: self::pieces(group.stream(), has_kinds)?,
                    separator,
                    times,
                });
            }
            _ => return None,
        }
    }
    Some(pieces)
}

/// All the names in some pieces.
fn names<'a>(pieces: &'a [Piece], found: &mut Vec<&'a str>) {
    for piece in pieces {
        match piece {
            Piece::Name(name, _) => found.push(name),
            Piece::Group(_, pieces) | Piece::Repeat { pieces, .. } => names(pieces, found),
            Piece::Token(_) => {}
        }
    }
}

fn take(input: ParseStream, pieces: &[Piece], bounds: &mut Bounds) -> syn::Result<()> {
    for piece in pieces {
        match piece {
            Piece::Token(token) => take_token(input, token)?,
            Piece::Name(name, kind) => {
                let kind = kind.as_deref().unwrap_or("tt");
                bounds.insert(name.clone(), Bound::One(take_kind(input, kind)?));
            }
            Piece::Group(delimiter, pieces) => {
                let token = input.parse::<TokenTree>()?;
                let TokenTree::Group(group) = &token else {
                    return Err(input.error("it is not a group"));
                };
                if group.delimiter() != *delimiter {
                    return Err(input.error("it is another group"));
                }
                let inside = |input: ParseStream| take(input, pieces, bounds);
                inside.parse2(group.stream())?;
            }
            Piece::Repeat {
                pieces,
                separator,
                times,
            } => {
                let mut found = Vec::new();
                while !input.is_empty() && (*times != '?' || found.is_empty()) {
                    let ahead = input.fork();
                    let mut once = Bounds::new();
                    let separated = match separator {
                        Some(separator) if !found.is_empty() => take_token(&ahead, separator),
                        _ => Ok(()),
                    };
                    let taken = separated.and_then(|()| take(&ahead, pieces, &mut once));
                    if taken.is_err() {
                        break;
                    }
                    input.advance_to(&ahead);
                    found.push(once);
                }
                if *times == '+' && found.is_empty() {
                    return Err(input.error("there has to be one"));
                }
                let mut inside = Vec::new();
                names(pieces, &mut inside);
                for name in inside {
                    let all = found.iter().filter_map(|once| once.get(name).cloned());
                    bounds.insert(name.to_owned(), Bound::Many(all.collect()));
                }
            }
        }
    }
    Ok(())
}

fn take_token(input: ParseStream, token: &TokenTree) -> syn::Result<()> {
    let found = input.parse::<TokenTree>()?;
    if found.to_string() == token.to_string() {
        Ok(())
    } else {
        Err(input.error("it is another token"))
    }
}

fn take_kind(input: ParseStream, kind: &str) -> syn::Result<TokenStream> {
    Ok(match kind {
        "ident" => input.call(Ident::parse_any)?.into_token_stream(),
        // In a group without delimiters, so that what is around doesn't change its order.
        "expr" | "expr_2021" => {
            let expression = input.parse::<syn::Expr>()?.into_token_stream();
            TokenTree::from(Group::new(Delimiter::None, expression)).into()
        }
        "ty" => input.parse::<syn::Type>()?.into_token_stream(),
        "path" => input.parse::<syn::Path>()?.into_token_stream(),
        "literal" => {
            let minus = input.parse::<Option<syn::Token![-]>>()?;
            let literal = input.parse::<Lit>()?;
            quote::quote! { #minus #literal }
        }
        "meta" => input.parse::<syn::Meta>()?.into_token_stream(),
        "block" => input.parse::<syn::Block>()?.into_token_stream(),
        "stmt" => input.parse::<syn::Stmt>()?.into_token_stream(),
        "item" => input.parse::<Item>()?.into_token_stream(),
        "vis" => input.parse::<syn::Visibility>()?.into_token_stream(),
        "lifetime" => input.parse::<syn::Lifetime>()?.into_token_stream(),
        "pat" | "pat_param" => {
            let pattern = input.call(syn::Pat::parse_multi_with_leading_vert)?;
            pattern.into_token_stream()
        }
        _ => input.parse::<TokenTree>()?.into(),
    })
}

fn make(pieces: &[Piece], bounds: &Bounds, made: &mut TokenStream) -> Option<()> {
    for piece in pieces {
        match piece {
            Piece::Token(token) => made.append(token.clone()),
            Piece::Name(name, _) => match bounds.get(name) {
                Some(Bound::One(tokens)) => made.extend(tokens.clone()),
                Some(Bound::Many(_)) => return None,
                // The macro that it makes has names of its own.
                None => {
                    made.append(Punct::new('$', Spacing::Alone));
                    made.append(syn::parse_str::<Ident>(name).ok()?);
                }
            },
            Piece::Group(delimiter, pieces) => {
                let mut inside = TokenStream::new();
                make(pieces, bounds, &mut inside)?;
                let mut group = Group::new(*delimiter, inside);
                group.set_span(Span::call_site());
                made.append(group);
            }
            Piece::Repeat {
                pieces, separator, ..
            } => {
                let mut used = Vec::new();
                names(pieces, &mut used);
                let many = used.iter().filter_map(|name| match bounds.get(*name)? {
                    Bound::Many(all) => Some((*name, all)),
                    Bound::One(_) => None,
                });
                let many: Vec<_> = many.collect();
                let times = many.iter().map(|(_, all)| all.len()).max()?;
                for index in 0..times {
                    if let Some(separator) = separator.as_ref().filter(|_| index > 0) {
                        made.append(separator.clone());
                    }
                    let mut once = bounds.clone();
                    for (name, all) in &many {
                        once.insert((*name).to_owned(), all.get(index)?.clone());
                    }
                    make(pieces, &once, made)?;
                }
            }
        }
    }
    Some(())
}
