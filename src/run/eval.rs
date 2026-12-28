//! Follows Rust, one expression at a time.

use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use syn::{BinOp, Expr, FnArg, Item, Lit, Member, Pat, RangeLimits, ReturnType, Stmt, Type, UnOp};

use super::{
    index::{Index, path_of},
    native,
    value::{At, Closure, Function, Generics, Place, Value, Variant, bare},
};
use crate::{
    Length,
    read::source::{Name, segments},
};

/// More than any component needs. What goes on longer than this doesn't end, or waits for
/// something that only happens when it runs.
const STEPS: usize = 400_000;
const DEEPEST: usize = 90;

/// What goes on after an expression, when it is not the next one.
pub enum Exit<'a> {
    Return(Value<'a>),
    Break(Value<'a>),
    Continue,
    /// It can't be followed any more.
    Stop(String),
}

pub type Result<'a, T = Value<'a>> = std::result::Result<T, Exit<'a>>;

pub struct Machine<'a> {
    pub index: &'a Index<'a>,
    /// What GPUI keeps for the whole application, by its type.
    pub globals: BTreeMap<Name, Value<'a>>,
    pub notes: BTreeSet<String>,
    steps: usize,
    depth: usize,
}

/// What a path that is not a local name leads to.
enum Target<'a> {
    Function(Function<'a>),
    Constant(&'a Name, &'a Expr),
    /// A variant, or a `struct`.
    Maker(Name, Option<String>),
    /// The default value of a type.
    Default(Name),
    Native(Vec<String>),
}

impl<'a> Machine<'a> {
    pub fn new(index: &'a Index<'a>) -> Self {
        Self {
            index,
            globals: BTreeMap::new(),
            notes: BTreeSet::new(),
            steps: 0,
            depth: 0,
        }
    }

    pub fn eval(&mut self, expression: &'a Expr, at: &At<'a>) -> Result<'a> {
        self.steps += 1;
        if self.steps > STEPS {
            return Err(Exit::Stop("it takes too long".into()));
        }
        Ok(match expression {
            Expr::Paren(it) => self.eval(&it.expr, at)?,
            Expr::Group(it) => self.eval(&it.expr, at)?,
            Expr::Reference(it) if it.mutability.is_some() => self.place(&it.expr, at)?,
            Expr::Reference(it) => self.eval(&it.expr, at)?,
            Expr::Lit(it) => literal(&it.lit),
            Expr::Path(it) => self.path(it, at)?,
            Expr::Field(it) => {
                let value = self.eval(&it.base, at)?;
                self.field(&value, &member(&it.member))
            }
            Expr::Call(it) => self.call_expression(it, at)?,
            Expr::MethodCall(it) => self.method_expression(it, at)?,
            Expr::Struct(it) => self.structure(it, at)?,
            Expr::Closure(it) => Value::Closure(Rc::new(Closure {
                code: it,
                at: at.clone(),
            })),
            Expr::Block(it) => self.block(&it.block, &at.inside())?,
            Expr::Unsafe(it) => self.block(&it.block, &at.inside())?,
            Expr::Const(it) => self.block(&it.block, &at.inside())?,
            Expr::If(it) => {
                let inside = at.inside();
                // What is not known is not there: it is what a component looks like at rest.
                if self.condition(&it.cond, &inside)? == Some(true) {
                    self.block(&it.then_branch, &inside)?
                } else {
                    match &it.else_branch {
                        Some((_, other)) => self.eval(other, at)?,
                        None => Value::Unit,
                    }
                }
            }
            Expr::Match(it) => self.arms(it, at)?,
            Expr::Let(_) => self
                .condition(expression, at)?
                .map_or(Value::Unknown, Value::Bool),
            Expr::Unary(it) => {
                let value = self.eval(&it.expr, at)?.read();
                match (it.op, value) {
                    (UnOp::Deref(_), value) => value,
                    (UnOp::Not(_), value) => match value.truth() {
                        Some(value) => Value::Bool(!value),
                        None => Value::Unknown,
                    },
                    (UnOp::Neg(_), Value::Integer(value)) => Value::Integer(-value),
                    (UnOp::Neg(_), Value::Number(value)) => Value::Number(-value),
                    (UnOp::Neg(_), Value::Length(value)) => {
                        Value::Length(each_length(value, |it| -it))
                    }
                    _ => Value::Unknown,
                }
            }
            Expr::Binary(it) => self.binary(it, at)?,
            Expr::Cast(it) => {
                let value = self.eval(&it.expr, at)?.read();
                let to = path_of(&it.ty).and_then(|path| segments(path).pop());
                let is_float = matches!(to.as_deref(), Some("f32" | "f64"));
                match (value, is_float) {
                    (Value::Integer(value), false) if to.as_deref() == Some("char") => {
                        let char = u32::try_from(value).ok().and_then(char::from_u32);
                        char.map_or(Value::Unknown, Value::Char)
                    }
                    (Value::Char(value), false) => Value::Integer(u32::from(value).into()),
                    (Value::Integer(value), true) => Value::Number(value as f64),
                    (Value::Number(value), false) => Value::Integer(value as i64),
                    (Value::Bool(value), false) => Value::Integer(value.into()),
                    (Value::Variant(value), false) => {
                        let item = self.index.source.enumeration(&value.ty);
                        let mut variants = item.iter().flat_map(|item| &item.variants);
                        let number = variants.position(|it| it.ident == value.name);
                        number.map_or(Value::Unknown, |number| Value::Integer(number as i64))
                    }
                    (value, _) => value,
                }
            }
            Expr::Tuple(it) if it.elems.is_empty() => Value::Unit,
            Expr::Tuple(it) => Value::Tuple(Rc::new(self.all(&it.elems, at)?)),
            Expr::Array(it) => Value::list(self.all(&it.elems, at)?),
            Expr::Repeat(it) => {
                let value = self.eval(&it.expr, at)?;
                let times = self.eval(&it.len, at)?.number().unwrap_or(0.);
                let times = (times as usize).min(1000);
                Value::list((0..times).map(|_| value.copy()))
            }
            Expr::Range(it) => {
                let mut end = |it: &'a Option<Box<Expr>>| match it {
                    Some(it) => self.eval(it, at),
                    None => Ok(Value::Unknown),
                };
                let (start, last) = (end(&it.start)?, end(&it.end)?);
                match (start.read(), last.read()) {
                    (Value::Integer(start), Value::Integer(last)) => {
                        let is_closed = matches!(it.limits, RangeLimits::Closed(_));
                        let last = last.saturating_add(is_closed.into());
                        Value::list((start..last).take(1000).map(Value::Integer))
                    }
                    _ => Value::Unknown,
                }
            }
            Expr::Index(it) => {
                let list = self.eval(&it.expr, at)?;
                let index = self.eval(&it.index, at)?;
                match (list.read(), index.read()) {
                    (Value::Map(map), key) => {
                        map.borrow().get(&key).cloned().unwrap_or(Value::Unknown)
                    }
                    (Value::List(list), Value::Integer(index)) => {
                        let found = list.borrow().get(index as usize).cloned();
                        found.unwrap_or(Value::Unknown)
                    }
                    _ => Value::Unknown,
                }
            }
            Expr::Assign(it) => {
                let value = self.eval(&it.right, at)?;
                self.assign(&it.left, value, at)?;
                Value::Unit
            }
            Expr::Return(it) => {
                let value = self.maybe(&it.expr, at)?;
                return Err(Exit::Return(value));
            }
            Expr::Break(it) => {
                let value = self.maybe(&it.expr, at)?;
                return Err(Exit::Break(value));
            }
            Expr::Continue(_) => return Err(Exit::Continue),
            Expr::Try(it) => match self.eval(&it.expr, at)?.read() {
                error @ Value::Error(_) => return Err(Exit::Return(error)),
                Value::Option(Some(value)) => (*value).clone(),
                Value::Option(None) | Value::Default => {
                    return Err(Exit::Return(Value::Option(None)));
                }
                _ => Value::Unknown,
            },
            Expr::ForLoop(it) => {
                let values = self.eval(&it.expr, at)?;
                for value in self.values(&values).unwrap_or_default() {
                    let inside = at.inside();
                    self.fits(&it.pat, &value, &inside)?;
                    if self.turn(&it.body, &inside)?.is_some() {
                        break;
                    }
                }
                Value::Unit
            }
            Expr::While(it) => {
                loop {
                    let inside = at.inside();
                    if self.condition(&it.cond, &inside)? != Some(true)
                        || self.turn(&it.body, &inside)?.is_some()
                    {
                        break;
                    }
                }
                Value::Unit
            }
            Expr::Loop(it) => loop {
                if let Some(value) = self.turn(&it.body, &at.inside())? {
                    break value;
                }
            },
            _ => Value::Unknown,
        })
    }

    /// A `&mut` to what is written there.
    fn place(&mut self, to: &'a Expr, at: &At<'a>) -> Result<'a> {
        Ok(match bare(to) {
            Expr::Path(it) => {
                let value = self.path(it, at)?;
                let name = it.path.get_ident().map(ToString::to_string);
                match name.and_then(|name| at.place(&name)) {
                    Some(place) => value.at(|| place),
                    None => value,
                }
            }
            Expr::Field(it) => {
                let base = self.eval(&it.base, at)?.read();
                let name = member(&it.member);
                let value = self.field(&base, &name);
                match base {
                    Value::Struct(base) => value.at(|| Place::Field(base, name)),
                    _ => value,
                }
            }
            Expr::Index(it) => {
                let list = self.eval(&it.expr, at)?.read();
                let index = self.eval(&it.index, at)?.read();
                match (list, index) {
                    (Value::List(list), Value::Integer(index)) => item(&list, index as usize),
                    _ => Value::Unknown,
                }
            }
            _ => self.eval(to, at)?,
        })
    }

    fn maybe(&mut self, expression: &'a Option<Box<Expr>>, at: &At<'a>) -> Result<'a> {
        match expression {
            Some(expression) => self.eval(expression, at),
            None => Ok(Value::Unit),
        }
    }

    pub fn all(
        &mut self,
        expressions: impl IntoIterator<Item = &'a Expr>,
        at: &At<'a>,
    ) -> Result<'a, Vec<Value<'a>>> {
        expressions
            .into_iter()
            .map(|expression| self.eval(expression, at))
            .collect()
    }

    /// Once around a loop. It gives something when the loop ends there.
    fn turn(&mut self, block: &'a syn::Block, at: &At<'a>) -> Result<'a, Option<Value<'a>>> {
        self.steps += 1;
        if self.steps > STEPS {
            return Err(Exit::Stop("it takes too long".into()));
        }
        match self.block(block, at) {
            Ok(_) | Err(Exit::Continue) => Ok(None),
            Err(Exit::Break(value)) => Ok(Some(value)),
            Err(exit) => Err(exit),
        }
    }

    fn block(&mut self, block: &'a syn::Block, at: &At<'a>) -> Result<'a> {
        let mut last = Value::Unit;
        for statement in &block.stmts {
            last = Value::Unit;
            match statement {
                Stmt::Local(local) => {
                    let Some(init) = &local.init else {
                        self.declare(&local.pat, at);
                        continue;
                    };
                    let mut value = self.eval(&init.expr, at)?;
                    if let Pat::Type(pattern) = &local.pat {
                        value = self.typed(value, &pattern.ty, at.module, at.this.as_ref())?;
                    }
                    let fits = self.fits(&local.pat, &value, at)?;
                    if let Some((_, other)) = &init.diverge
                        && fits != Some(true)
                    {
                        self.eval(other, at)?;
                    }
                }
                Stmt::Expr(expression, semicolon) => {
                    let value = self.eval(expression, at)?;
                    if semicolon.is_none() {
                        last = value;
                    }
                }
                Stmt::Item(_) | Stmt::Macro(_) => {}
            }
        }
        Ok(last)
    }

    /// Names that receive their value later.
    fn declare(&mut self, pattern: &'a Pat, at: &At<'a>) {
        match pattern {
            Pat::Ident(it) => at.bind(it.ident.to_string(), Value::Unknown),
            Pat::Type(it) => self.declare(&it.pat, at),
            _ => {}
        }
    }

    /// Nothing when it can't be known.
    fn condition(&mut self, expression: &'a Expr, at: &At<'a>) -> Result<'a, Option<bool>> {
        match expression {
            Expr::Paren(it) => self.condition(&it.expr, at),
            Expr::Let(it) => {
                let value = self.eval(&it.expr, at)?;
                self.fits(&it.pat, &value, at)
            }
            Expr::Binary(it) if matches!(it.op, BinOp::And(_)) => {
                match self.condition(&it.left, at)? {
                    Some(true) => self.condition(&it.right, at),
                    Some(false) => Ok(Some(false)),
                    None => {
                        let right = self.condition(&it.right, at)?;
                        Ok(right.filter(|right| !right))
                    }
                }
            }
            _ => Ok(self.eval(expression, at)?.truth()),
        }
    }

    fn arms(&mut self, it: &'a syn::ExprMatch, at: &At<'a>) -> Result<'a> {
        let value = self.eval(&it.expr, at)?;
        for arm in &it.arms {
            let inside = at.inside();
            if self.fits(&arm.pat, &value, &inside)? != Some(true) {
                continue;
            }
            if let Some((_, guard)) = &arm.guard
                && self.condition(guard, &inside)? != Some(true)
            {
                continue;
            }
            return self.eval(&arm.body, &inside);
        }
        Ok(Value::Unknown)
    }

    /// Whether a value fits in a pattern, and gives their values to its names.
    pub fn fits(
        &mut self,
        pattern: &'a Pat,
        value: &Value<'a>,
        at: &At<'a>,
    ) -> Result<'a, Option<bool>> {
        // Only a name can keep where it is.
        let read = value.read();
        let value = match pattern {
            Pat::Ident(_) => value,
            _ => &read,
        };
        Ok(match pattern {
            Pat::Wild(_) | Pat::Rest(_) => Some(true),
            Pat::Paren(it) => return self.fits(&it.pat, value, at),
            Pat::Reference(it) => return self.fits(&it.pat, value, at),
            Pat::Type(it) => return self.fits(&it.pat, value, at),
            Pat::Ident(it) => {
                let name = it.ident.to_string();
                if it.subpat.is_none() && name.starts_with(char::is_uppercase) {
                    return self.is(std::slice::from_ref(&name), value, at);
                }
                let fits = match &it.subpat {
                    Some((_, inside)) => self.fits(inside, value, at)?,
                    None => Some(true),
                };
                at.bind(name, value.clone());
                fits
            }
            Pat::Lit(it) => literal(&it.lit).equals(value),
            Pat::Path(it) => return self.is(&segments(&it.path), value, at),
            Pat::Or(it) => {
                let mut fits = Some(false);
                for case in &it.cases {
                    match self.fits(case, value, at)? {
                        Some(true) => return Ok(Some(true)),
                        None => fits = None,
                        Some(false) => {}
                    }
                }
                fits
            }
            Pat::Tuple(it) => {
                let values = match value {
                    Value::Tuple(values) => values.to_vec(),
                    _ => vec![Value::Unknown; it.elems.len()],
                };
                self.fit_all(&it.elems, &values, at)?
            }
            Pat::Slice(it) => match value {
                Value::List(values) => {
                    let values = values.borrow().clone();
                    self.fit_all(&it.elems, &values, at)?
                }
                Value::Default => {
                    let is_empty = it.elems.iter().all(|it| matches!(it, Pat::Rest(_)));
                    Some(is_empty)
                }
                _ => None,
            },
            Pat::TupleStruct(it) => {
                let is = self.is(&segments(&it.path), value, at)?;
                let values = match value {
                    Value::Option(Some(value)) | Value::Error(value) => vec![(**value).clone()],
                    Value::Variant(value) => value.fields.iter().map(|it| it.1.clone()).collect(),
                    Value::Struct(value) => value.fields.borrow().values().cloned().collect(),
                    _ => Vec::new(),
                };
                if is == Some(false) {
                    return Ok(is);
                }
                let values = match is {
                    Some(_) => values,
                    None => vec![Value::Unknown; it.elems.len()],
                };
                let inside = self.fit_all(&it.elems, &values, at)?;
                is.and(inside)
            }
            Pat::Struct(it) => {
                let is = match value {
                    Value::Struct(_) => Some(true),
                    _ => self.is(&segments(&it.path), value, at)?,
                };
                if is == Some(false) {
                    return Ok(is);
                }
                let mut fits = is;
                for field in &it.fields {
                    let inside = self.field(value, &member(&field.member));
                    match self.fits(&field.pat, &inside, at)? {
                        Some(true) => {}
                        Some(false) => return Ok(Some(false)),
                        None => fits = None,
                    }
                }
                fits
            }
            Pat::Range(it) => {
                let mut end = |it: &'a Option<Box<Expr>>| match it {
                    Some(it) => self.eval(it, at).map(|it| it.number()),
                    None => Ok(None),
                };
                let (start, last) = (end(&it.start)?, end(&it.end)?);
                let is_closed = matches!(it.limits, RangeLimits::Closed(_));
                value.number().map(|value| {
                    let before_end = |last| value < last || is_closed && value == last;
                    start.is_none_or(|start| value >= start) && last.is_none_or(before_end)
                })
            }
            _ => None,
        })
    }

    /// The patterns of a tuple or a list, where `..` is the ones that are not said.
    fn fit_all(
        &mut self,
        patterns: impl IntoIterator<Item = &'a Pat>,
        values: &[Value<'a>],
        at: &At<'a>,
    ) -> Result<'a, Option<bool>> {
        let patterns: Vec<_> = patterns.into_iter().collect();
        let is_rest = |pattern: &&Pat| match pattern {
            Pat::Rest(_) => true,
            Pat::Ident(it) => matches!(&it.subpat, Some((_, it)) if matches!(**it, Pat::Rest(_))),
            _ => false,
        };
        let rest = patterns.iter().position(is_rest);
        let others = patterns.len() - usize::from(rest.is_some());
        if values.len() < others || rest.is_none() && values.len() > others {
            return Ok(Some(false));
        }
        let mut fits = Some(true);
        let mut values = values.iter();
        for (index, pattern) in patterns.into_iter().enumerate() {
            let value = if rest == Some(index) {
                let left = values.len() - (others - index);
                Value::list(values.by_ref().take(left).cloned())
            } else {
                values.next().expect("they were counted").clone()
            };
            match self.fits(pattern, &value, at)? {
                Some(true) => {}
                Some(false) => return Ok(Some(false)),
                None => fits = None,
            }
        }
        Ok(fits)
    }

    /// Whether a value is the variant or the constant of a path.
    fn is(&mut self, path: &[String], value: &Value<'a>, at: &At<'a>) -> Result<'a, Option<bool>> {
        let last = path.last().map(String::as_str);
        let value = &value.read();
        if path.len() == 1 {
            if let (Value::Error(_), Some(name @ ("Ok" | "Err"))) = (value, last) {
                return Ok(Some(name == "Err"));
            }
            let is_there = match value {
                Value::Option(value) => Some(value.is_some()),
                Value::Default => Some(false),
                _ => None,
            };
            match last {
                Some("Some" | "Ok") => return Ok(is_there),
                Some("None" | "Err") => return Ok(is_there.map(|it| !it)),
                _ => {}
            }
        }
        if let Value::Variant(variant) = value {
            return Ok(Some(Some(&variant.name[..]) == last));
        }
        match self.target(path, at) {
            Target::Constant(module, expression) => {
                let constant = self.eval(expression, &At::new(module, None))?;
                Ok(constant.equals(value))
            }
            Target::Maker(..) if matches!(value, Value::Struct(_)) => Ok(Some(true)),
            _ => Ok(None),
        }
    }

    pub fn field(&mut self, value: &Value<'a>, name: &str) -> Value<'a> {
        let index = || name.parse::<usize>().ok();
        let found = match value {
            Value::Place(place) => return self.field(&place.read(), name),
            Value::Struct(value) => value.fields.borrow().get(name).cloned(),
            Value::Variant(value) => {
                let mut fields = value.fields.iter();
                fields.find(|field| field.0 == name).map(|it| it.1.clone())
            }
            Value::Tuple(values) => index().and_then(|index| values.get(index).cloned()),
            Value::Color(color) => match name {
                "h" => Some(Value::Number(color.h)),
                "s" => Some(Value::Number(color.s)),
                "l" => Some(Value::Number(color.l)),
                "a" => Some(Value::Number(color.a)),
                "r" | "g" | "b" => {
                    let [r, g, b, _] = color.color().0.to_be_bytes();
                    let channel = [("r", r), ("g", g), ("b", b)].into_iter();
                    let mut channel = channel.filter(|it| it.0 == name);
                    channel
                        .next()
                        .map(|it| Value::Number(f64::from(it.1) / 255.))
                }
                _ => None,
            },
            // The weight of a font is only its number.
            Value::Number(_) if name == "0" => Some(value.clone()),
            _ => None,
        };
        found.unwrap_or(Value::Unknown)
    }

    pub fn assign(&mut self, to: &'a Expr, value: Value<'a>, at: &At<'a>) -> Result<'a, ()> {
        match bare(to) {
            Expr::Path(it) => {
                if let Some(name) = it.path.get_ident() {
                    at.set(&name.to_string(), value);
                }
            }
            Expr::Field(it) => {
                if let Value::Struct(structure) = self.eval(&it.base, at)?.read() {
                    let name = member(&it.member);
                    structure.fields.borrow_mut().insert(name, value);
                }
            }
            Expr::Index(it) => {
                let list = self.eval(&it.expr, at)?.read();
                let index = self.eval(&it.index, at)?.read();
                if let (Value::List(list), Value::Integer(index)) = (list, index)
                    && let Some(old) = list.borrow_mut().get_mut(index as usize)
                {
                    *old = value;
                }
            }
            Expr::Unary(it) => {
                // What is behind the reference is what changes.
                let old = self.eval(&it.expr, at)?;
                match (&old, &value) {
                    (Value::Place(place), _) => place.write(value),
                    (Value::Struct(old), Value::Struct(new)) => {
                        let fields = new.fields.borrow().clone();
                        *old.fields.borrow_mut() = fields;
                    }
                    (Value::List(old), Value::List(new)) if !Rc::ptr_eq(old, new) => {
                        let values = new.borrow().clone();
                        *old.borrow_mut() = values;
                    }
                    (Value::Style(old), Value::Style(new)) if !Rc::ptr_eq(old, new) => {
                        let rules = new.borrow().clone();
                        *old.borrow_mut() = rules;
                    }
                    _ => self.assign(&it.expr, value, at)?,
                }
            }
            Expr::MethodCall(it) if it.args.is_empty() => self.assign(&it.receiver, value, at)?,
            _ => {}
        }
        Ok(())
    }

    fn binary(&mut self, it: &'a syn::ExprBinary, at: &At<'a>) -> Result<'a> {
        let left = self.eval(&it.left, at)?.read();
        match (it.op, left.truth()) {
            (BinOp::And(_), Some(false)) => return Ok(Value::Bool(false)),
            (BinOp::Or(_), Some(true)) => return Ok(Value::Bool(true)),
            _ => {}
        }
        let right = self.eval(&it.right, at)?.read();
        let known = |it: Option<bool>| it.map_or(Value::Unknown, Value::Bool);
        Ok(match it.op {
            BinOp::And(_) => known(match (left.truth(), right.truth()) {
                (_, Some(false)) => Some(false),
                (Some(true), right) => right,
                _ => None,
            }),
            BinOp::Or(_) => known(match (left.truth(), right.truth()) {
                (_, Some(true)) => Some(true),
                (Some(false), right) => right,
                _ => None,
            }),
            BinOp::Eq(_) => known(left.equals(&right)),
            BinOp::Ne(_) => known(left.equals(&right).map(|it| !it)),
            BinOp::Lt(_) | BinOp::Le(_) | BinOp::Gt(_) | BinOp::Ge(_) => {
                known(left.compare(&right).map(|order| match it.op {
                    BinOp::Lt(_) => order.is_lt(),
                    BinOp::Le(_) => order.is_le(),
                    BinOp::Gt(_) => order.is_gt(),
                    _ => order.is_ge(),
                }))
            }
            BinOp::AddAssign(_)
            | BinOp::SubAssign(_)
            | BinOp::MulAssign(_)
            | BinOp::DivAssign(_)
            | BinOp::RemAssign(_)
            | BinOp::BitAndAssign(_)
            | BinOp::BitOrAssign(_)
            | BinOp::BitXorAssign(_)
            | BinOp::ShlAssign(_)
            | BinOp::ShrAssign(_) => {
                let value = arithmetic(it.op, &left, &right);
                self.assign(&it.left, value, at)?;
                Value::Unit
            }
            _ => arithmetic(it.op, &left, &right),
        })
    }

    fn target(&self, path: &[String], at: &At<'a>) -> Target<'a> {
        let native = || Target::Native(path.to_vec());
        let Some((last, before)) = path.split_last() else {
            return native();
        };
        let this = at.this.as_deref();
        if before.is_empty() {
            if last == "Self" {
                return this.map_or_else(native, |this| Target::Maker(this.clone(), None));
            }
        } else if before == ["Self"] {
            return match this {
                Some(this) => self.associated(this, last).unwrap_or_else(native),
                None => native(),
            };
        }
        if let [name] = before
            && let Some(ty) = at.generics.get(name)
        {
            let native = || Target::Native([ty.clone(), vec![last.clone()]].concat());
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
            let found = items.find_map(|(home, item)| match item {
                Item::Fn(it) if it.sig.ident == last => Some(Target::Function(Function {
                    module: home,
                    this: None,
                    of: None,
                    sig: &it.sig,
                    block: &it.block,
                    generics: Generics::default(),
                })),
                Item::Const(it) if it.ident == last => Some(Target::Constant(home, &it.expr)),
                Item::Static(it) if it.ident == last => Some(Target::Constant(home, &it.expr)),
                Item::Struct(it) if it.ident == last => Some(Target::Maker(name.clone(), None)),
                _ => None,
            });
            if let Some(found) = found {
                return found;
            }
        }
        if let Some(ty) = self
            .index
            .name(at.module, before)
            .filter(|_| !before.is_empty())
            && let Some(found) = self.associated(&ty, last)
        {
            return found;
        }
        native()
    }

    /// Something of a type, by its name.
    fn associated(&self, ty: &Name, name: &str) -> Option<Target<'a>> {
        if let Some(item) = self.index.source.enumeration(ty)
            && item.variants.iter().any(|variant| variant.ident == name)
        {
            return Some(Target::Maker(ty.clone(), Some(name.to_owned())));
        }
        if let Some(function) = self.index.functions(ty, name).first() {
            return Some(Target::Function((*function).clone()));
        }
        if let Some((module, expression)) = self.index.constant(ty, name) {
            return Some(Target::Constant(module, expression));
        }
        let of_trait = self
            .index
            .of_traits(name, std::slice::from_ref(ty), |_| false);
        if let Some(function) = of_trait {
            let mut function = function.clone();
            function.this = Some(Rc::new(ty.clone()));
            return Some(Target::Function(function));
        }
        (name == "default" && self.is_own(ty)).then(|| Target::Default(ty.clone()))
    }

    /// Whether a type is in the code.
    pub fn is_own(&self, ty: &Name) -> bool {
        self.index.structure(ty).is_some() || self.index.source.enumeration(ty).is_some()
    }

    /// The type that a path is, from where it is written.
    pub fn type_at(&self, path: &[String], at: &At<'a>) -> Option<Name> {
        if let [name] = path {
            if name == "Self" {
                return at.this.as_deref().cloned();
            }
            if let Some(ty) = at.generics.get(name) {
                return Some(ty.clone());
            }
        }
        self.index.name(at.module, path)
    }

    /// What `::<A, B>` says of the generic types of a function.
    fn generics(
        &self,
        sig: &syn::Signature,
        given: &syn::AngleBracketedGenericArguments,
        at: &At<'a>,
    ) -> Generics {
        let given = given.args.iter().map(|it| match it {
            syn::GenericArgument::Type(ty) => {
                let path = segments(path_of(ty)?);
                // One of another crate goes by its name.
                let foreign = || path.last().map(|name| vec![name.clone()]);
                self.type_at(&path, at).or_else(foreign)
            }
            _ => None,
        });
        let names = sig.generics.type_params().zip(given);
        let names = names.filter_map(|(it, ty)| Some((it.ident.to_string(), ty?)));
        Rc::new(names.collect())
    }

    fn path(&mut self, it: &'a syn::ExprPath, at: &At<'a>) -> Result<'a> {
        if let Some(name) = it.path.get_ident()
            && let Some(value) = at.get(&name.to_string())
        {
            return Ok(value);
        }
        let path = segments(&it.path);
        Ok(match self.target(&path, at) {
            Target::Function(function) => Value::Function(Rc::new(function)),
            Target::Constant(module, expression) => {
                self.eval(expression, &At::new(module, None))?
            }
            Target::Maker(ty, variant) => {
                // One without anything inside is already a value.
                let fields = match &variant {
                    Some(name) => {
                        let item = self.index.source.enumeration(&ty);
                        let mut variants = item.iter().flat_map(|item| &item.variants);
                        variants.find(|it| it.ident == name).map(|it| &it.fields)
                    }
                    None => self.index.structure(&ty).map(|item| &item.fields),
                };
                match (fields, variant) {
                    (Some(fields), Some(name)) if fields.is_empty() => {
                        Value::Variant(Rc::new(Variant {
                            ty,
                            name,
                            fields: Vec::new(),
                        }))
                    }
                    (Some(fields), None) if fields.is_empty() => Value::structure(ty, []),
                    (_, variant) => Value::Maker(Rc::new((ty, variant))),
                }
            }
            Target::Default(ty) => Value::Native(Rc::new([ty, vec!["default".into()]].concat())),
            Target::Native(path) => self.native_path(path),
        })
    }

    fn call_expression(&mut self, it: &'a syn::ExprCall, at: &At<'a>) -> Result<'a> {
        let arguments = self.all(&it.args, at)?;
        let Expr::Path(called) = bare(&it.func) else {
            let function = self.eval(&it.func, at)?;
            return self.call(&function, arguments);
        };
        if let Some(name) = called.path.get_ident()
            && let Some(function) = at.get(&name.to_string())
        {
            return self.call(&function, arguments);
        }
        let path = segments(&called.path);
        match self.target(&path, at) {
            Target::Function(function) => {
                let mut function = self.choose(function, &arguments);
                let last = called.path.segments.last().map(|it| &it.arguments);
                if let Some(syn::PathArguments::AngleBracketed(given)) = last {
                    function.generics = self.generics(function.sig, given, at);
                }
                self.function(&function, arguments)
            }
            Target::Default(ty) => self.default_of(&ty),
            Target::Maker(ty, variant) => {
                self.call(&Value::Maker(Rc::new((ty, variant))), arguments)
            }
            Target::Constant(module, expression) => {
                let function = self.eval(expression, &At::new(module, None))?;
                self.call(&function, arguments)
            }
            Target::Native(path) if path == ["format"] => Ok(self.format(arguments, at)),
            Target::Native(path) => self.native_function(&path, arguments),
        }
    }

    /// A type can be made `from` several, and each one has its function.
    fn choose(&self, function: Function<'a>, arguments: &[Value<'a>]) -> Function<'a> {
        let (Some(this), [argument]) = (&function.this, arguments) else {
            return function;
        };
        let name = function.sig.ident.to_string();
        let given = match argument {
            Value::Struct(_) | Value::Variant(_) => argument.ty().and_then(|ty| ty.last().cloned()),
            Value::Option(_) => Some("Option".into()),
            Value::Text(_) => Some("SharedString".into()),
            _ => None,
        };
        let functions = self.index.functions(this, &name);
        let mut functions = functions.into_iter().filter(|_| function.of.is_some());
        let found = functions.find(|function| {
            let ty = function.sig.inputs.first().and_then(|input| match input {
                FnArg::Typed(input) => path_of(&input.ty),
                FnArg::Receiver(_) => None,
            });
            given.is_some() && ty.and_then(|path| segments(path).pop()) == given
        });
        found.cloned().unwrap_or(function)
    }

    fn method_expression(&mut self, it: &'a syn::ExprMethodCall, at: &At<'a>) -> Result<'a> {
        let mut place = self.eval(&it.receiver, at)?;
        let mut receiver = place.read();
        let name = it.method.to_string();
        let empty = match (&receiver, &name[..], it.args.len()) {
            (Value::Default, "push" | "push_back" | "extend" | "extend_from_slice", 1) => {
                Some(Value::list([]))
            }
            (Value::Default, "entry", 1) | (Value::Default, "insert", 2) => {
                Some(Value::map([], false))
            }
            (Value::Default, "push_str", 1) => Some(Value::text("")),
            _ => None,
        };
        // Now something says what it is.
        if let Some(empty) = empty {
            match &place {
                Value::Place(place) => place.write(empty.clone()),
                _ => self.assign(&it.receiver, empty.clone(), at)?,
            }
            receiver = empty.clone();
            if !matches!(place, Value::Place(_)) {
                place = empty;
            }
        }
        // The fields that are functions are called as `(self.function)(...)`, so this is a method.
        let arguments = self.all(&it.args, at)?;
        let generic = it.turbofish.as_ref().and_then(|it| match it.args.first()? {
            syn::GenericArgument::Type(ty) => Some(ty),
            _ => None,
        });
        // What takes something out of its place, or changes a value that is not shared.
        let after = match (&receiver, &name[..]) {
            (Value::Option(_) | Value::Default, "take") => Some(Value::Option(None)),
            (Value::Option(_) | Value::Default, "insert" | "replace") => {
                arguments.first().cloned().map(Value::some)
            }
            (Value::Option(None) | Value::Default, "get_or_insert_with") => {
                let made = self.call(&arguments[0], Vec::new())?;
                Some(Value::some(made))
            }
            (Value::Text(text), "push_str" | "push") => match arguments.first() {
                Some(Value::Text(more)) => Some(Value::text(format!("{text}{more}"))),
                Some(Value::Char(more)) => Some(Value::text(format!("{text}{more}"))),
                _ => Some(Value::Unknown),
            },
            (Value::Struct(_) | Value::Element(_) | Value::Unknown | Value::Context, _) => None,
            (_, "set") => arguments.first().cloned(),
            _ => None,
        };
        if let Some(after) = after {
            match &place {
                Value::Place(place) => place.write(after.clone()),
                _ => self.assign(&it.receiver, after.clone(), at)?,
            }
            return Ok(match &name[..] {
                "take" | "replace" => receiver,
                "insert" | "get_or_insert_with" => match after {
                    Value::Option(Some(value)) => (*value).clone(),
                    _ => Value::Unknown,
                },
                _ => Value::Unit,
            });
        }
        if let Some(mut function) = self.own_function(&receiver, &name) {
            if let Some(given) = &it.turbofish {
                function.generics = self.generics(function.sig, given, at);
            }
            let this = function.sig.receiver();
            let changes = this.is_some_and(|it| it.reference.is_some() && it.mutability.is_some());
            if !changes {
                place = receiver;
            } else if matches!(receiver, Value::Variant(_)) && !matches!(place, Value::Place(_)) {
                place = self.place(&it.receiver, at)?;
            }
            return self.function(&function, [vec![place], arguments].concat());
        }
        let value = self.method(place, &name, arguments, generic, at)?;
        match generic {
            Some(ty) if name == "collect" => self.typed(value, ty, at.module, at.this.as_ref()),
            _ => Ok(value),
        }
    }

    fn structure(&mut self, it: &'a syn::ExprStruct, at: &At<'a>) -> Result<'a> {
        let path = segments(&it.path);
        let own = self.type_at(&path, at);
        let own = own.filter(|name| self.index.structure(name).is_some());
        let types = own.as_ref().and_then(|name| self.index.structure(name));
        let mut fields = Vec::new();
        for field in &it.fields {
            let name = member(&field.member);
            let mut value = self.eval(&field.expr, at)?;
            let mut declared = types.iter().flat_map(|item| &item.fields);
            let declared = declared.find(|it| it.ident.as_ref().is_some_and(|it| *it == name));
            if let (Some(declared), Some(own)) = (declared, &own) {
                let (_, home) = own.split_last().expect("it has at least the name");
                let home = self.index.source.modules.get_key_value(home);
                if let Some((home, _)) = home {
                    value = self.typed(value, &declared.ty, home, Some(&Rc::new(own.clone())))?;
                }
            }
            fields.push((name, value));
        }
        let Some(own) = own else {
            if let Target::Maker(ty, Some(name)) = self.target(&path, at) {
                return Ok(Value::Variant(Rc::new(Variant { ty, name, fields })));
            }
            let rest = self.maybe(&it.rest, at)?.read();
            return Ok(native::structure(&path, &fields, &rest)
                .unwrap_or_else(|| Value::structure(path, fields)));
        };
        let mut all = BTreeMap::new();
        if let Some(rest) = &it.rest {
            let rest = match self.eval(rest, at)?.read() {
                Value::Default => self.default_of(&own)?,
                rest => rest,
            };
            if let Value::Struct(rest) = rest {
                all = rest.fields.borrow().clone();
            }
        }
        all.extend(fields);
        Ok(Value::structure(own, all))
    }

    /// Calls whatever can be called.
    pub fn call(&mut self, function: &Value<'a>, arguments: Vec<Value<'a>>) -> Result<'a> {
        match function {
            Value::Closure(closure) => {
                let at = closure.at.inside();
                for (pattern, value) in closure.code.inputs.iter().zip(&arguments) {
                    self.fits(pattern, value, &at)?;
                }
                let value = self.deeper(|machine| machine.eval(&closure.code.body, &at))?;
                match &closure.code.output {
                    ReturnType::Type(_, ty) => self.typed(value, ty, at.module, at.this.as_ref()),
                    ReturnType::Default => Ok(value),
                }
            }
            Value::Function(function) => self.function(function, arguments),
            Value::Maker(made) => {
                let (ty, variant) = &**made;
                let fields = arguments.into_iter().enumerate();
                let fields = fields.map(|(index, value)| (index.to_string(), value));
                Ok(match variant {
                    Some(name) => Value::Variant(Rc::new(Variant {
                        ty: ty.clone(),
                        name: name.clone(),
                        fields: fields.collect(),
                    })),
                    None => Value::structure(ty.clone(), fields),
                })
            }
            Value::Native(path) => {
                if let Some((last, ty)) = path.split_last()
                    && last == "default"
                    && self.is_own(&ty.to_vec())
                {
                    return self.default_of(&ty.to_vec());
                }
                self.native_function(path, arguments)
            }
            _ => Ok(Value::Unknown),
        }
    }

    /// Runs the code of a function, where `return` ends.
    fn deeper(&mut self, run: impl FnOnce(&mut Self) -> Result<'a>) -> Result<'a> {
        self.depth += 1;
        if self.depth > DEEPEST {
            self.depth -= 1;
            return Err(Exit::Stop("it goes too deep".into()));
        }
        let value = run(self);
        self.depth -= 1;
        match value {
            Err(Exit::Return(value)) => Ok(value),
            value => value,
        }
    }

    pub fn function(&mut self, it: &Function<'a>, arguments: Vec<Value<'a>>) -> Result<'a> {
        let this = it.this.clone().or_else(|| {
            let receiver = arguments.first().filter(|_| it.sig.receiver().is_some());
            receiver.and_then(|it| it.read().ty().cloned()).map(Rc::new)
        });
        let mut at = At::new(it.module, this);
        at.generics = it.generics.clone();
        // What was not said is known by what it was given.
        for generic in it.sig.generics.type_params() {
            let name = generic.ident.to_string();
            let mut inputs = it.sig.inputs.iter().zip(&arguments);
            let ty = inputs.find_map(|(input, value)| match input {
                FnArg::Typed(input) if path_of(&input.ty)?.is_ident(&generic.ident) => {
                    value.read().ty().cloned()
                }
                _ => None,
            });
            if let Some(ty) = ty.filter(|_| !at.generics.contains_key(&name)) {
                Rc::make_mut(&mut at.generics).insert(name, ty);
            }
        }
        for (input, value) in it.sig.inputs.iter().zip(arguments) {
            match input {
                FnArg::Receiver(_) => at.bind("self".into(), value),
                FnArg::Typed(input) => {
                    let value = self.typed(value, &input.ty, it.module, at.this.as_ref())?;
                    self.fits(&input.pat, &value, &at)?;
                }
            }
        }
        let value = self.deeper(|machine| machine.block(it.block, &at))?;
        match &it.sig.output {
            ReturnType::Type(_, ty) => self.typed(value, ty, it.module, at.this.as_ref()),
            ReturnType::Default => Ok(Value::Unit),
        }
    }

    /// A value, now that its type is known.
    fn typed(
        &mut self,
        value: Value<'a>,
        ty: &'a Type,
        module: &'a Name,
        this: Option<&Rc<Name>>,
    ) -> Result<'a> {
        match &value {
            Value::Default => self.default_type(ty, module, this),
            Value::Integer(it) => {
                let name = path_of(ty).and_then(|path| segments(path).pop());
                let is_float = matches!(name.as_deref(), Some("f32" | "f64"));
                Ok(if is_float {
                    Value::Number(*it as f64)
                } else {
                    value
                })
            }
            Value::List(values) => {
                let name = path_of(ty).and_then(|path| segments(path).pop());
                Ok(match name.as_deref() {
                    Some("String" | "SharedString") => native::whole(&values.borrow()),
                    Some(name @ ("HashMap" | "BTreeMap")) => {
                        Value::map(values.borrow().iter().cloned(), name == "BTreeMap")
                    }
                    _ => value,
                })
            }
            _ => Ok(value),
        }
    }

    fn default_type(
        &mut self,
        ty: &'a Type,
        module: &'a Name,
        this: Option<&Rc<Name>>,
    ) -> Result<'a> {
        if let Type::Tuple(it) = ty {
            let values = it
                .elems
                .iter()
                .map(|ty| self.default_type(ty, module, this));
            let values: Result<'a, Vec<_>> = values.collect();
            return Ok(Value::Tuple(Rc::new(values?)));
        }
        let Some(path) = path_of(ty) else {
            return Ok(Value::Default);
        };
        let names = segments(path);
        if let (["Self"], Some(this)) = (
            &names.iter().map(|it| &it[..]).collect::<Vec<_>>()[..],
            this,
        ) {
            return self.default_of(this);
        }
        let own = self.index.name(module, &names);
        if let Some(own) = own.filter(|name| self.is_own(name)) {
            return self.default_of(&own);
        }
        let last = path.segments.last().expect("a path has a name");
        Ok(match &last.ident.to_string()[..] {
            "Rc" | "Arc" | "Box" | "Cell" | "RefCell" | "Mutex" => {
                let syn::PathArguments::AngleBracketed(arguments) = &last.arguments else {
                    return Ok(Value::Default);
                };
                match arguments.args.first() {
                    Some(syn::GenericArgument::Type(ty)) => self.default_type(ty, module, this)?,
                    _ => Value::Default,
                }
            }
            name => native::default_of(name).unwrap_or(Value::Default),
        })
    }

    /// The default value of a type of the code, written by hand or derived.
    pub fn default_of(&mut self, ty: &Name) -> Result<'a> {
        if let Some(function) = self.index.functions(ty, "default").first() {
            let function = (*function).clone();
            return self.function(&function, Vec::new());
        }
        if let Some(item) = self.index.source.enumeration(ty) {
            let is_default = |it: &&syn::Variant| {
                let mut attributes = it.attrs.iter();
                attributes.any(|it| it.path().is_ident("default"))
            };
            let variant = item.variants.iter().find(is_default);
            return Ok(variant.map_or(Value::Unknown, |variant| {
                Value::Variant(Rc::new(Variant {
                    ty: ty.clone(),
                    name: variant.ident.to_string(),
                    fields: Vec::new(),
                }))
            }));
        }
        let Some(item) = self.index.structure(ty) else {
            return Ok(Value::Unknown);
        };
        let (_, home) = ty.split_last().expect("it has at least the name");
        let Some((home, _)) = self.index.source.modules.get_key_value(home) else {
            return Ok(Value::Unknown);
        };
        let this = Rc::new(ty.clone());
        let mut fields = Vec::new();
        for (index, field) in item.fields.iter().enumerate() {
            let name = match &field.ident {
                Some(name) => name.to_string(),
                None => index.to_string(),
            };
            let value = self.deeper(|it| it.default_type(&field.ty, home, Some(&this)))?;
            fields.push((name, value));
        }
        Ok(Value::structure(ty.clone(), fields))
    }
}

pub fn member(member: &Member) -> String {
    match member {
        Member::Named(name) => name.to_string(),
        Member::Unnamed(index) => index.index.to_string(),
    }
}

fn literal<'a>(literal: &Lit) -> Value<'a> {
    match literal {
        Lit::Str(it) => Value::text(it.value()),
        Lit::Char(it) => Value::Char(it.value()),
        Lit::Byte(it) => Value::Integer(it.value().into()),
        Lit::Bool(it) => Value::Bool(it.value),
        Lit::Int(it) if matches!(it.suffix(), "f32" | "f64") => {
            it.base10_parse().map_or(Value::Unknown, Value::Number)
        }
        Lit::Int(it) => it.base10_parse().map_or(Value::Unknown, Value::Integer),
        Lit::Float(it) => it.base10_parse().map_or(Value::Unknown, Value::Number),
        _ => Value::Unknown,
    }
}

/// A `&mut` to one of a list.
pub fn item<'a>(list: &super::value::Shared<Vec<Value<'a>>>, index: usize) -> Value<'a> {
    let value = list.borrow().get(index).cloned();
    value.map_or(Value::Unknown, |value| {
        value.at(|| Place::Item(list.clone(), index))
    })
}

pub fn each_length(length: Length, change: impl Fn(f64) -> f64) -> Length {
    match length {
        Length::Px(it) => Length::Px(change(it)),
        Length::Rem(it) => Length::Rem(change(it)),
        Length::Relative(it) => Length::Relative(change(it)),
        Length::Auto => Length::Auto,
    }
}

/// What two values are compared by. Lengths have to be of the same unit, which Rust checks.
pub fn measure(value: &Value) -> Option<f64> {
    match value {
        Value::Length(Length::Px(it) | Length::Rem(it) | Length::Relative(it)) => Some(*it),
        _ => value.number(),
    }
}

fn arithmetic<'a>(op: BinOp, left: &Value<'a>, right: &Value<'a>) -> Value<'a> {
    let float = |a: f64, b: f64| match op {
        BinOp::Add(_) | BinOp::AddAssign(_) => Some(a + b),
        BinOp::Sub(_) | BinOp::SubAssign(_) => Some(a - b),
        BinOp::Mul(_) | BinOp::MulAssign(_) => Some(a * b),
        BinOp::Div(_) | BinOp::DivAssign(_) => Some(a / b),
        BinOp::Rem(_) | BinOp::RemAssign(_) => Some(a % b),
        _ => None,
    };
    let is_ratio = matches!(op, BinOp::Div(_));
    let bits = |a: i64, b: i64| match op {
        BinOp::BitAnd(_) | BinOp::BitAndAssign(_) => Some(a & b),
        BinOp::BitOr(_) | BinOp::BitOrAssign(_) => Some(a | b),
        BinOp::BitXor(_) | BinOp::BitXorAssign(_) => Some(a ^ b),
        BinOp::Shl(_) | BinOp::ShlAssign(_) => a.checked_shl(b.try_into().ok()?),
        BinOp::Shr(_) | BinOp::ShrAssign(_) => a.checked_shr(b.try_into().ok()?),
        _ => None,
    };
    match (left, right) {
        (Value::Bool(a), Value::Bool(b)) => {
            bits((*a).into(), (*b).into()).map_or(Value::Unknown, |it| Value::Bool(it != 0))
        }
        (Value::Default, Value::Integer(_)) => arithmetic(op, &Value::Integer(0), right),
        (Value::Default, Value::Length(length)) => {
            arithmetic(op, &Value::Length(each_length(*length, |_| 0.)), right)
        }
        (Value::Integer(a), Value::Integer(b)) => {
            let whole = match op {
                BinOp::Add(_) | BinOp::AddAssign(_) => a.checked_add(*b),
                BinOp::Sub(_) | BinOp::SubAssign(_) => a.checked_sub(*b),
                BinOp::Mul(_) | BinOp::MulAssign(_) => a.checked_mul(*b),
                BinOp::Div(_) | BinOp::DivAssign(_) => a.checked_div(*b),
                BinOp::Rem(_) | BinOp::RemAssign(_) => a.checked_rem(*b),
                _ => bits(*a, *b),
            };
            whole.map_or(Value::Unknown, Value::Integer)
        }
        (Value::Length(a), Value::Length(b)) => {
            let (Some(first), Some(second)) = (measure(left), measure(right)) else {
                return Value::Unknown;
            };
            if a.unit() != b.unit() {
                return Value::Unknown;
            }
            match float(first, second) {
                Some(ratio) if is_ratio => Value::Number(ratio),
                Some(value) => Value::Length(each_length(*a, |_| value)),
                None => Value::Unknown,
            }
        }
        (Value::Length(length), other) | (other, Value::Length(length)) => {
            let is_first = matches!(left, Value::Length(_));
            let Some(other) = other.number() else {
                return Value::Unknown;
            };
            Value::Length(each_length(*length, |it| {
                let (a, b) = if is_first { (it, other) } else { (other, it) };
                float(a, b).unwrap_or(it)
            }))
        }
        (Value::Text(a), Value::Text(b)) if matches!(op, BinOp::Add(_)) => {
            Value::text(format!("{a}{b}"))
        }
        _ => match (left.number(), right.number()) {
            (Some(a), Some(b)) => float(a, b).map_or(Value::Unknown, Value::Number),
            _ => Value::Unknown,
        },
    }
}
