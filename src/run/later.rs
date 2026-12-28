//! The type of a name that is only said by how it is used further on: in
//! `let count = text.parse()?;` it is in the field that `count` goes to.
//!
//! It is not an inference: it looks for the first place that says it, in the rest of its block.

use std::rc::Rc;

use syn::{BinOp, Expr, FnArg, Pat, Stmt, UnOp, visit::Visit};

use super::{
    call::Target,
    eval::{Machine, bare},
    generic::{Open, open_names},
    ty::{ANY, ARRAY, Float, SLICE, TUPLE, Ty, Whole},
    value::{At, Function, Generics, Value},
};

/// What was found for a `let`, where the same code can be of several types.
pub type Found = Vec<(Generics, Option<Rc<Ty>>, Ty)>;

/// Where a name can be used.
#[derive(Clone, Copy)]
pub enum Rest<'a> {
    Statements(&'a [Stmt]),
    Expression(&'a Expr),
}

struct Search {
    name: String,
    in_closure: bool,
}

impl<'a> Machine<'a> {
    /// What the statements after a `let` say of what it declares.
    pub fn later(&mut self, pattern: &'a Pat, rest: Rest<'a>, at: &At<'a>, want: &Ty) -> Ty {
        let key = std::ptr::from_ref(pattern);
        let is_same = |it: &&(Generics, Option<Rc<Ty>>, Ty)| it.0 == at.generics && it.1 == at.this;
        if let Some(found) = self.later.get(&key).and_then(|it| it.iter().find(is_same)) {
            return found.2.clone();
        }
        // Someone who asks for it meanwhile goes around in circles.
        let entry = (at.generics.clone(), at.this.clone(), ANY.clone());
        self.later.entry(key).or_default().push(entry);
        let ty = self.type_of_pattern(pattern, rest, at, want);
        let all = self.later.entry(key).or_default();
        if let Some(it) = all.iter_mut().find(|it| is_same(&&**it)) {
            it.2 = ty.clone();
        }
        ty
    }

    fn type_of_pattern(&mut self, pattern: &'a Pat, rest: Rest<'a>, at: &At<'a>, want: &Ty) -> Ty {
        match pattern {
            Pat::Ident(it) => {
                let mut search = Search {
                    name: it.ident.to_string(),
                    in_closure: false,
                };
                let at = hiding(at, [search.name.clone()]);
                let found = match rest {
                    Rest::Statements(all) => self.in_statements(&mut search, all, &at, want),
                    Rest::Expression(it) => self.in_expression(&mut search, it, &at, want),
                };
                found.unwrap_or(ANY.clone())
            }
            Pat::Tuple(it) => {
                let all = it.elems.iter();
                let all = all.map(|it| self.type_of_pattern(it, rest, at, want));
                let all: Vec<_> = all.collect();
                match all.iter().all(Ty::is_any) {
                    true => ANY.clone(),
                    false => Ty::new(TUPLE, all),
                }
            }
            Pat::Paren(it) => self.type_of_pattern(&it.pat, rest, at, want),
            Pat::Type(it) => self.ty(&it.ty, at),
            Pat::Reference(it) => self.type_of_pattern(&it.pat, rest, at, want),
            Pat::TupleStruct(it) if it.elems.len() == 1 => {
                let (name, index) = match it.path.segments.last() {
                    Some(last) if last.ident == "Some" => ("Option", 0),
                    Some(last) if last.ident == "Ok" => ("Result", 0),
                    Some(last) if last.ident == "Err" => ("Result", 1),
                    _ => return self.of_pattern(pattern, at).unwrap_or_default(),
                };
                let inside = self.type_of_pattern(&it.elems[0], rest, at, want);
                if inside.is_any() {
                    return inside;
                }
                let mut args = vec![ANY.clone(); index];
                args.push(inside);
                Ty::new(name, args)
            }
            _ => self.of_pattern(pattern, at).unwrap_or_default(),
        }
    }

    fn in_statements(
        &mut self,
        search: &mut Search,
        statements: &'a [Stmt],
        at: &At<'a>,
        want: &Ty,
    ) -> Option<Ty> {
        let at = &at.inside();
        let mut found = None;
        for (index, statement) in statements.iter().enumerate() {
            let rest = &statements[index + 1..];
            found = match statement {
                Stmt::Local(local) => {
                    let init = local.init.as_ref();
                    let in_it = init.and_then(|init| {
                        if !names(&init.expr).contains(&search.name) {
                            return None;
                        }
                        let ty = self.type_of_pattern(&local.pat, Rest::Statements(rest), at, want);
                        self.in_expression(search, &init.expr, at, &ty)
                    });
                    let in_it = in_it.or_else(|| {
                        let (_, other) = init?.diverge.as_ref()?;
                        self.in_expression(search, other, at, &ANY)
                    });
                    let bound = bound(&local.pat);
                    if in_it.is_none() && bound.contains(&search.name) {
                        break;
                    }
                    bound.into_iter().for_each(|it| at.bind(it, Value::Unknown));
                    if let (None, Pat::Ident(it), Some(init)) = (&in_it, &local.pat, init) {
                        let ty = self.known(&init.expr, at);
                        at.say(&it.ident.to_string(), &ty);
                    }
                    in_it
                }
                Stmt::Expr(it, end) => {
                    let want = if end.is_none() && rest.is_empty() {
                        want
                    } else {
                        &ANY
                    };
                    self.in_expression(search, it, at, want)
                }
                Stmt::Item(_) | Stmt::Macro(_) => None,
            };
            if found.is_some() {
                break;
            }
        }
        found
    }

    /// The same, where a pattern gives other names.
    fn under(
        &mut self,
        search: &mut Search,
        pattern: &'a Pat,
        at: &At<'a>,
        inside: impl FnOnce(&mut Self, &mut Search, &At<'a>) -> Option<Ty>,
    ) -> Option<Ty> {
        let bound = bound(pattern);
        if bound.contains(&search.name) {
            return None;
        }
        inside(self, search, &hiding(at, bound))
    }

    fn in_all(
        &mut self,
        search: &mut Search,
        all: impl IntoIterator<Item = &'a Expr>,
        at: &At<'a>,
        types: &[Ty],
    ) -> Option<Ty> {
        let mut all = all.into_iter().enumerate();
        all.find_map(|(index, it)| {
            self.in_expression(search, it, at, types.get(index).unwrap_or(&ANY))
        })
    }

    fn in_expression(
        &mut self,
        search: &mut Search,
        it: &'a Expr,
        at: &At<'a>,
        want: &Ty,
    ) -> Option<Ty> {
        match bare(it) {
            Expr::Path(it) => {
                let is_it = it.path.is_ident(&search.name);
                // A part of a list says what is in it, and not what it is.
                let ty = match want.is(SLICE) {
                    true => Ty::new("Vec", want.args.clone()),
                    false => want.clone(),
                };
                Some(ty).filter(|ty| is_it && !ty.is_any())
            }
            Expr::Block(it) => self.in_statements(search, &it.block.stmts, at, want),
            Expr::Unsafe(it) => self.in_statements(search, &it.block.stmts, at, want),
            Expr::If(it) => {
                let then = |machine: &mut Self, search: &mut Search, at: &At<'a>| {
                    machine.in_statements(search, &it.then_branch.stmts, at, want)
                };
                let found = self.in_expression(search, &it.cond, at, &ANY);
                let found = found.or_else(|| match &*it.cond {
                    Expr::Let(cond) => self.under(search, &cond.pat, at, then),
                    _ => then(self, search, at),
                });
                found.or_else(|| {
                    let (_, other) = it.else_branch.as_ref()?;
                    self.in_expression(search, other, at, want)
                })
            }
            Expr::Match(it) => {
                let mut arms = it.arms.iter();
                let ty = arms.find_map(|arm| self.of_pattern(&arm.pat, at));
                let ty = ty.unwrap_or(ANY.clone());
                let found = self.in_expression(search, &it.expr, at, &ty);
                let mut arms = it.arms.iter();
                found.or_else(|| {
                    arms.find_map(|arm| {
                        self.under(search, &arm.pat, at, |machine, search, at| {
                            let guard = arm.guard.as_ref();
                            let guard =
                                guard.and_then(|it| machine.in_expression(search, &it.1, at, &ANY));
                            guard.or_else(|| machine.in_expression(search, &arm.body, at, want))
                        })
                    })
                })
            }
            Expr::Let(it) => {
                let ty = self.of_pattern(&it.pat, at).unwrap_or(ANY.clone());
                self.in_expression(search, &it.expr, at, &ty)
            }
            Expr::Loop(it) => self.in_statements(search, &it.body.stmts, at, &ANY),
            Expr::While(it) => {
                let found = self.in_expression(search, &it.cond, at, &ANY);
                found.or_else(|| match &*it.cond {
                    Expr::Let(cond) => self.under(search, &cond.pat, at, |machine, search, at| {
                        machine.in_statements(search, &it.body.stmts, at, &ANY)
                    }),
                    _ => self.in_statements(search, &it.body.stmts, at, &ANY),
                })
            }
            Expr::ForLoop(it) => {
                let found = self.in_expression(search, &it.expr, at, &ANY);
                found.or_else(|| {
                    self.under(search, &it.pat, at, |machine, search, at| {
                        machine.in_statements(search, &it.body.stmts, at, &ANY)
                    })
                })
            }
            Expr::Closure(it) => {
                let all: Vec<_> = it.inputs.iter().flat_map(bound).collect();
                if all.contains(&search.name) {
                    return None;
                }
                let before = std::mem::replace(&mut search.in_closure, true);
                let found = self.in_expression(search, &it.body, &hiding(at, all), &ANY);
                search.in_closure = before;
                found
            }
            Expr::Return(it) => {
                let returns = match search.in_closure {
                    true => ANY.clone(),
                    false => (*at.returns).clone(),
                };
                self.in_expression(search, it.expr.as_ref()?, at, &returns)
            }
            Expr::Break(it) => self.in_expression(search, it.expr.as_ref()?, at, &ANY),
            Expr::Tuple(it) => {
                let types = if want.is(TUPLE) { &want.args[..] } else { &[] };
                self.in_all(search, &it.elems, at, types)
            }
            Expr::Array(it) => {
                let item = match want.foreign() {
                    Some(ARRAY | SLICE | "Vec") => want.arg(0),
                    _ => &ANY,
                };
                let types = vec![item.clone(); it.elems.len()];
                self.in_all(search, &it.elems, at, &types)
            }
            Expr::Repeat(it) => {
                let item = if want.is(ARRAY) { want.arg(0) } else { &ANY };
                self.in_expression(search, &it.expr, at, item)
            }
            Expr::Struct(it) => {
                let (mut ty, variant) =
                    match self.target(&crate::read::source::segments(&it.path), at) {
                        Target::Maker(ty, variant) => (ty, variant),
                        _ => (ANY.clone(), None),
                    };
                if want.name == ty.name {
                    ty = want.clone();
                }
                let fields = self.fields_of(&ty, variant.as_deref());
                let mut all = it.fields.iter();
                all.find_map(|it| {
                    let name = super::eval::member(&it.member);
                    let ty = fields.iter().find(|field| field.0 == name);
                    self.in_expression(search, &it.expr, at, ty.map_or(&ANY, |it| &it.1))
                })
            }
            Expr::Call(it) => {
                let types = self.waited(&it.func, it.args.len(), at, want);
                let found = self.in_expression(search, &it.func, at, &ANY);
                found.or_else(|| self.in_all(search, &it.args, at, &types))
            }
            Expr::MethodCall(it) => {
                let found = self.in_expression(search, &it.receiver, at, &ANY);
                if found.is_some() || !it.args.iter().any(|it| names(it).contains(&search.name)) {
                    return found;
                }
                let base = self.known(&it.receiver, at);
                let types = self.given_to_method(&base, &it.method.to_string());
                self.in_all(search, &it.args, at, &types)
            }
            Expr::Index(it) => {
                let found = self.in_expression(search, &it.expr, at, &ANY);
                let base = self.known(&it.expr, at);
                let index = match base.foreign() {
                    Some("Vec" | ARRAY | SLICE | "VecDeque" | "String" | "str") => {
                        Ty::new("usize", Vec::new())
                    }
                    Some("HashMap" | "BTreeMap") => base.arg(0).clone(),
                    _ => ANY.clone(),
                };
                found.or_else(|| self.in_expression(search, &it.index, at, &index))
            }
            Expr::Range(it) => {
                let start = it.start.as_ref();
                let end = it.end.as_ref();
                // The two ends are of the same.
                let mut both = [start, end].into_iter().flatten();
                let other = both.find_map(|it| Some(self.known(it, at)).filter(is_number));
                let ty = other.unwrap_or(want.clone());
                let found = start.and_then(|it| self.in_expression(search, it, at, &ty));
                found.or_else(|| self.in_expression(search, end?, at, &ty))
            }
            Expr::Assign(it) => {
                let ty = self.known(&it.left, at);
                let found = self.in_expression(search, &it.right, at, &ty);
                found.or_else(|| self.in_expression(search, &it.left, at, &ANY))
            }
            Expr::Binary(it) => {
                let mut left = self.known(&it.left, at);
                let mut right = self.known(&it.right, at);
                let is_shift = matches!(
                    it.op,
                    BinOp::Shl(_) | BinOp::Shr(_) | BinOp::ShlAssign(_) | BinOp::ShrAssign(_)
                );
                let is_compared = matches!(
                    it.op,
                    BinOp::Eq(_)
                        | BinOp::Ne(_)
                        | BinOp::Lt(_)
                        | BinOp::Le(_)
                        | BinOp::Gt(_)
                        | BinOp::Ge(_)
                );
                if !is_compared {
                    // A number can multiply something that is not one.
                    left = Some(left)
                        .filter(|it| is_number(it) && !is_shift)
                        .unwrap_or_default();
                    right = Some(right)
                        .filter(|it| is_number(it) && !is_shift)
                        .unwrap_or_default();
                    if !is_shift && is_number(want) {
                        left = if left.is_any() { want.clone() } else { left };
                        right = if right.is_any() { want.clone() } else { right };
                    }
                }
                let found = self.in_expression(search, &it.left, at, &right);
                found.or_else(|| self.in_expression(search, &it.right, at, &left))
            }
            Expr::Unary(it) => {
                let want = if matches!(it.op, UnOp::Deref(_)) {
                    &ANY
                } else {
                    want
                };
                self.in_expression(search, &it.expr, at, want)
            }
            Expr::Cast(it) => self.in_expression(search, &it.expr, at, &ANY),
            Expr::Field(it) => self.in_expression(search, &it.base, at, &ANY),
            Expr::Try(it) => self.in_expression(search, &it.expr, at, &ANY),
            _ => None,
        }
    }

    /// The types of what a call is given.
    fn waited(&mut self, called: &'a Expr, count: usize, at: &At<'a>, want: &Ty) -> Vec<Ty> {
        let Expr::Path(called) = bare(called) else {
            return Vec::new();
        };
        let name = called.path.get_ident();
        if name.is_some_and(|it| at.slot(&it.to_string()).is_some()) {
            return Vec::new();
        }
        let path = self.whole_path(called, at);
        match self.target(&path, at) {
            Target::Function(mut function) => {
                if let Some(this) = self.written_type(called, at) {
                    function.this = Some(Rc::new(this));
                }
                let types = self.asked(&function);
                // `Type::method(it, …)`.
                match function.sig.receiver() {
                    Some(_) => [vec![ANY.clone()], types].concat(),
                    None => types,
                }
            }
            Target::Maker(ty, variant) => {
                let ty = if want.name == ty.name {
                    want.clone()
                } else {
                    ty
                };
                let fields = self.fields_of(&ty, variant.as_deref());
                fields.into_iter().map(|it| it.1).collect()
            }
            Target::Native(path) => {
                let last = path.last().map(String::as_str);
                let of = path.iter().rev().nth(1).map(String::as_str);
                let inside = match (of, last) {
                    (None | Some("Option"), Some("Some")) if want.is("Option") => want.arg(0),
                    (None | Some("Result"), Some("Ok")) if want.is("Result") => want.arg(0),
                    (None | Some("Result"), Some("Err")) if want.is("Result") => want.arg(1),
                    (Some(of), Some("new" | "from")) if want.is(of) && count == 1 => want.arg(0),
                    _ => &ANY,
                };
                vec![inside.clone()]
            }
            _ => Vec::new(),
        }
    }

    pub fn given_to_method(&mut self, base: &Ty, name: &str) -> Vec<Ty> {
        if let Some(function) = self.index.functions(&base.name, name).first() {
            let mut function = (*function).clone();
            function.this = Some(Rc::new(base.clone()));
            return self.asked(&function);
        }
        let whole = || Ty::new("usize", Vec::new());
        let first = || base.arg(0).clone();
        match (base.foreign(), name) {
            (Some("Vec" | "VecDeque"), "insert") => vec![whole(), first()],
            (Some("Vec" | "VecDeque"), "resize") => vec![whole(), first()],
            (
                Some("Vec" | "VecDeque" | "String"),
                "remove" | "swap_remove" | "truncate" | "split_off" | "split_at" | "nth" | "take",
            ) => vec![whole()],
            (Some("Vec" | "VecDeque" | ARRAY | SLICE), "swap") => vec![whole(), whole()],
            (
                Some("Vec" | "VecDeque" | ARRAY | SLICE | "BinaryHeap" | "HashSet" | "BTreeSet"),
                "push" | "push_back" | "push_front" | "contains" | "insert" | "remove" | "fill"
                | "starts_with" | "ends_with",
            ) => vec![first()],
            (Some("HashMap" | "BTreeMap"), "insert") => vec![first(), base.arg(1).clone()],
            (
                Some("HashMap" | "BTreeMap"),
                "get" | "get_mut" | "entry" | "remove" | "contains_key",
            ) => vec![first()],
            (Some("Option" | "Result"), "unwrap_or" | "insert" | "replace" | "get_or_insert")
            | (Some("Cell" | "RefCell"), "set" | "replace") => vec![first()],
            (
                Some(_),
                "min" | "max" | "clamp" | "abs_diff" | "powf" | "rem_euclid" | "div_euclid",
            ) if is_number(base) => {
                vec![base.clone(); 2]
            }
            (Some(_), _)
                if is_number(base)
                    && ["wrapping_", "saturating_", "checked_", "overflowing_"]
                        .iter()
                        .any(|start| name.starts_with(start))
                    && !name.ends_with("shl")
                    && !name.ends_with("shr")
                    && !name.ends_with("pow")
                    && !name.contains("signed") =>
            {
                vec![base.clone()]
            }
            _ => Vec::new(),
        }
    }

    /// What a function takes, where it is one type: an `impl Into<T>` can be given many.
    fn asked(&mut self, function: &Function<'a>) -> Vec<Ty> {
        let open = open_names(function);
        let inputs = function.sig.inputs.iter().filter_map(|it| match it {
            FnArg::Typed(it) => Some(Open::is_in(&open, &it.ty)),
            FnArg::Receiver(_) => None,
        });
        let inputs: Vec<_> = inputs.collect();
        let types = self.parameters(function).into_iter().zip(inputs);
        types
            .map(|(ty, is_open)| if is_open { ANY.clone() } else { ty })
            .collect()
    }

    fn of_pattern(&mut self, pattern: &'a Pat, at: &At<'a>) -> Option<Ty> {
        let path = match pattern {
            Pat::Path(it) => &it.path,
            Pat::TupleStruct(it) => &it.path,
            Pat::Struct(it) => &it.path,
            Pat::Reference(it) => return self.of_pattern(&it.pat, at),
            Pat::Or(it) => return it.cases.iter().find_map(|it| self.of_pattern(it, at)),
            _ => return None,
        };
        match self.target(&crate::read::source::segments(path), at) {
            Target::Maker(ty, _) if self.is_own(&ty.name) => Some(ty),
            _ => None,
        }
    }
}

/// Where some names are of something that nobody has followed yet.
fn hiding<'a>(at: &At<'a>, names: impl IntoIterator<Item = String>) -> At<'a> {
    let at = at.inside();
    names.into_iter().for_each(|it| at.bind(it, Value::Unknown));
    at
}

fn is_number(ty: &Ty) -> bool {
    let name = ty.foreign().unwrap_or_default();
    Whole::of(name).is_some() || Float::of(name).is_some()
}

/// The names that an expression uses.
fn names(expression: &Expr) -> Vec<String> {
    struct Names(Vec<String>);
    impl<'ast> Visit<'ast> for Names {
        fn visit_expr_path(&mut self, it: &'ast syn::ExprPath) {
            self.0.extend(it.path.get_ident().map(ToString::to_string));
        }
    }
    let mut names = Names(Vec::new());
    names.visit_expr(expression);
    names.0
}

fn bound(pattern: &Pat) -> Vec<String> {
    struct Bound(Vec<String>);
    impl<'ast> Visit<'ast> for Bound {
        fn visit_pat_ident(&mut self, it: &'ast syn::PatIdent) {
            self.0.push(it.ident.to_string());
            syn::visit::visit_pat_ident(self, it);
        }
    }
    let mut bound = Bound(Vec::new());
    bound.visit_pat(pattern);
    bound.0
}
