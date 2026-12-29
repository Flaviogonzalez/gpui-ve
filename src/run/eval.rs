//! Follows Rust, one expression at a time.
//!
//! The type that something has to have goes down with it, because it decides what some of it does:
//! what `parse` reads, or what `collect` makes.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    rc::Rc,
};

use syn::{BinOp, Expr, Lit, Member, Pat, RangeLimits, Stmt, UnOp};

use super::{
    call::type_of,
    gone::takes_all,
    index::Index,
    later::{Found, Rest},
    memory::{Memory, pointee},
    native,
    threads::{Threads, out_of, out_of_range},
    ty::{ANY, Float, POINTER, Ty, Whole},
    value::{At, Closure, Kind, Place, Range, Shared, Value, Values, item},
    wait::{Body, Code, Frame, Plan, Running, Task, Where},
};
use crate::{Length, read::source::Name};

/// More than any component needs. What goes on longer than this doesn't end, or waits for
/// something that only happens when it runs.
const STEPS: usize = 2_000_000;

/// Where a place leads.
enum Led<'a> {
    /// To somewhere in the memory that the code asked for, as a type.
    Far(i128, Ty),
    Near(Value<'a>),
}

/// What goes on after an expression, when it is not the next one.
pub enum Exit<'a> {
    Return(Value<'a>),
    /// With the name of its loop.
    Break(Option<String>, Value<'a>),
    Continue(Option<String>),
    /// Its `async` has to wait.
    Wait,
    /// It panics, with what it says.
    Panic(Value<'a>),
    /// It can't be followed any more.
    Stop(String),
}

impl Exit<'_> {
    /// Why it can't go on, if nobody can do anything about it.
    pub fn reason(&self) -> Option<String> {
        match self {
            Self::Stop(reason) => Some(reason.clone()),
            Self::Panic(with) => Some(match native::text_of(with) {
                text if text.is_empty() => "it panics".into(),
                text => format!("it panics: {text}"),
            }),
            _ => None,
        }
    }
}

/// Something that is made once: where it is written, for which type, and for which thread.
pub type Once = (*const Expr, Option<Rc<Ty>>, usize);

pub type Result<'a, T = Value<'a>> = std::result::Result<T, Exit<'a>>;

pub struct Machine<'a> {
    pub index: &'a Index<'a>,
    /// What GPUI keeps for the whole application, by its type.
    pub globals: BTreeMap<Name, Value<'a>>,
    pub notes: BTreeSet<String>,
    /// The constants that were already asked for, by where they are written.
    pub(super) constants: HashMap<Once, Shared<Value<'a>>>,
    /// What the types of the `let`s are, by how they are used after.
    pub(super) later: HashMap<*const Pat, Found>,
    /// What nobody has any more, before its `drop` is followed.
    pub(super) gone: Shared<Values<'a>>,
    /// What is never let go.
    pub(super) kept: Values<'a>,
    /// The `async` that is being followed, and what is known of each one.
    pub(super) running: Option<Running<'a>>,
    pub(super) plans: HashMap<Where, Rc<Plan>>,
    /// What the pointers lead to.
    pub(super) memory: Memory<'a>,
    /// Whether a type says which parts of it are references.
    pub(super) keeps_references: bool,
    pub threads: Threads<'a>,
    /// Where the code said that it is.
    pub folder: Option<String>,
    pub(super) steps: usize,
    pub(super) depth: usize,
}

impl<'a> Machine<'a> {
    pub fn new(index: &'a Index<'a>) -> Self {
        Self {
            index,
            globals: BTreeMap::new(),
            notes: BTreeSet::new(),
            constants: HashMap::new(),
            later: HashMap::new(),
            gone: Shared::default(),
            kept: Vec::new(),
            running: None,
            plans: HashMap::new(),
            memory: Memory::default(),
            keeps_references: false,
            threads: Threads::default(),
            folder: None,
            steps: 0,
            depth: 0,
        }
    }

    pub(super) fn step(&mut self) -> Result<'a, ()> {
        self.steps += 1;
        match self.steps > STEPS {
            true => Err(Exit::Stop("it takes too long".into())),
            false => Ok(()),
        }
    }

    /// What an expression gives, when nobody says which type it has.
    pub fn eval(&mut self, expression: &'a Expr, at: &At<'a>) -> Result<'a> {
        self.eval_as(expression, at, &ANY)
    }

    /// What goes to another place. What is copied there doesn't change with the one it was.
    pub fn value(&mut self, expression: &'a Expr, at: &At<'a>, want: &Ty) -> Result<'a> {
        let value = self.eval_as(expression, at, want)?;
        if !is_place(expression) {
            return Ok(value);
        }
        self.moves_out(expression, &value, at)?;
        Ok(self.moved(&value))
    }

    /// The same, already with its type.
    pub fn typed_value(&mut self, expression: &'a Expr, at: &At<'a>, want: &Ty) -> Result<'a> {
        let value = self.value(expression, at, want)?;
        self.typed(value, want)
    }

    pub fn eval_as(&mut self, expression: &'a Expr, at: &At<'a>, want: &Ty) -> Result<'a> {
        self.step()?;
        if self.running.is_none() {
            return self.expression(expression, at, want);
        }
        let is_kept = self.keeps(expression);
        if is_kept && let Some(value) = self.had(expression, false) {
            return Ok(value);
        }
        let value = self.expression(expression, at, want);
        if !matches!(value, Err(Exit::Wait)) {
            self.forget(expression);
        }
        if let (true, Ok(value)) = (is_kept, &value) {
            self.keep(expression, false, value);
        }
        value
    }

    fn expression(&mut self, expression: &'a Expr, at: &At<'a>, want: &Ty) -> Result<'a> {
        let place = Where::Expr(expression);
        Ok(match expression {
            Expr::Await(it) => self.wait(expression, &it.base, at, want)?,
            Expr::Async(it) => {
                let mut inside = match it.capture {
                    Some(_) => {
                        let mut names = Names(BTreeSet::new());
                        syn::visit::Visit::visit_block(&mut names, &it.block);
                        self.captured(names, at)
                    }
                    None => at.until_now(),
                };
                let returns = match want.is("Future") {
                    true => want.arg(0).clone(),
                    false => ANY.clone(),
                };
                inside.returns = Rc::new(returns.clone());
                Task::value(Code::Body(Body::Block(&it.block), inside), returns)
            }
            Expr::Paren(it) => self.eval_as(&it.expr, at, want)?,
            Expr::Group(it) => self.eval_as(&it.expr, at, want)?,
            Expr::RawAddr(it) => self.pointer_at(&it.expr, at, want)?,
            Expr::Reference(it) if want.is(POINTER) => self.pointer_at(&it.expr, at, want)?,
            Expr::Reference(it) if it.mutability.is_some() => match self.place(&it.expr, at)? {
                // `&mut 3` is of something that nobody else has.
                value if !is_place(&it.expr) && has_place(&value) => {
                    Value::Place(Rc::new(Place::Slot(super::value::shared(value))))
                }
                value => value,
            },
            Expr::Reference(it) => match self.eval_as(&it.expr, at, want)? {
                // It is not one more that has it.
                Value::Counted(_) if self.index.counts && is_place(&it.expr) => {
                    self.place(&it.expr, at)?
                }
                value => value,
            },
            Expr::Lit(it) => literal(&it.lit, want),
            Expr::Path(it) => self.path(it, at, want)?,
            Expr::Field(it) if is_through(&it.base) => match self.project(expression, at, false)? {
                Led::Far(at, ty) => self.load(at, &ty).read(),
                Led::Near(value) => value,
            },
            Expr::Field(it) => {
                let value = self.eval(&it.base, at)?;
                self.field(&value, &member(&it.member))?
            }
            Expr::Call(it) => self.call_expression(it, at, want)?,
            Expr::MethodCall(it) => self.method_expression(it, at, want)?,
            Expr::Struct(it) => self.structure(it, at, want)?,
            Expr::Closure(it) => Value::Closure(Rc::new(Closure {
                code: it,
                at: match it.capture {
                    Some(_) => {
                        let mut names = Names(BTreeSet::new());
                        syn::visit::Visit::visit_expr(&mut names, &it.body);
                        self.captured(names, at)
                    }
                    None => at.until_now(),
                },
            })),
            Expr::Block(it) => {
                let value = self.block(&it.block, at, want);
                match (value, &it.label) {
                    (Err(Exit::Break(Some(name), value)), Some(label))
                        if label.name.ident == name =>
                    {
                        value
                    }
                    (value, _) => value?,
                }
            }
            Expr::Unsafe(it) => self.block(&it.block, at, want)?,
            Expr::Const(it) => self.block(&it.block, at, want)?,
            Expr::If(it) => {
                let (inside, holds) = match self.back(place) {
                    Some(Frame::Then(inside)) => (inside, true),
                    Some(_) => (at.clone(), false),
                    None => {
                        let inside = at.inside();
                        // What is not known is not there: it is what a component looks like at
                        // rest.
                        let then = Some((&it.then_branch, want));
                        let holds = self.condition(&it.cond, &inside, then)? == Some(true);
                        self.forget(expression);
                        (inside, holds)
                    }
                };
                if holds {
                    let value = self.block(&it.then_branch, &inside, want);
                    let value = self.stays(place, value, || Frame::Then(inside.clone()));
                    self.leave(&inside, value)?
                } else {
                    match &it.else_branch {
                        Some((_, other)) => {
                            let value = self.value(other, at, want);
                            self.stays(place, value, || Frame::Else)?
                        }
                        None => Value::Unit,
                    }
                }
            }
            Expr::Match(it) => self.arms(expression, it, at, want)?,
            Expr::Let(_) => Value::known(self.condition(expression, at, None)?),
            Expr::Unary(it) => self.unary(it, at, want)?,
            Expr::Binary(it) => self.binary(it, at, want)?,
            Expr::Cast(it) => {
                let to = self.ty(&it.ty, at);
                if to.is(POINTER) {
                    let value = self.eval_as(&it.expr, at, &to)?;
                    return Ok(match &value {
                        // `address as *mut T`, that is not a `&T` whose value is a number.
                        Value::Integer(number, Whole::Usize) => Value::pointer(*number, to),
                        Value::Integer(number, _) if matches!(bare(&it.expr), Expr::Lit(_)) => {
                            Value::pointer(*number, to)
                        }
                        _ => self.pointer_to(&value, &to),
                    });
                }
                let value = self.eval(&it.expr, at)?.open();
                self.cast(value, &to)
            }
            Expr::Tuple(it) if it.elems.is_empty() => Value::Unit,
            Expr::Tuple(it) => {
                let mut values = Vec::new();
                for (index, it) in it.elems.iter().enumerate() {
                    values.push(self.value(it, at, want.arg(index))?);
                }
                Value::tuple(values)
            }
            Expr::Array(it) => {
                let values = self.all(&it.elems, at, want.arg(0))?;
                Value::of_kind(Kind::Array, values)
            }
            Expr::Repeat(it) => {
                let value = self.value(&it.expr, at, want.arg(0))?;
                let times = self.eval(&it.len, at)?.count().unwrap_or(0);
                if times > native::ENDLESS {
                    return Err(Exit::Stop("a list is too long".into()));
                }
                Value::of_kind(Kind::Array, (0..times).map(|_| value.copy()))
            }
            Expr::Range(it) => {
                let mut end = |it: &'a Option<Box<Expr>>| match it {
                    Some(it) => Ok(Some(self.eval(it, at)?.read())),
                    None => Ok(None),
                };
                let (start, last) = (end(&it.start)?, end(&it.end)?);
                // One says the type of both.
                let (start, last) = match (start, last) {
                    (Some(start), Some(last)) => {
                        let (start, last) = (settle(start, &last), last);
                        (Some(start.clone()), Some(settle(last, &start)))
                    }
                    ends => ends,
                };
                Value::Range(Rc::new(Range {
                    start,
                    end: last,
                    is_closed: matches!(it.limits, RangeLimits::Closed(_)),
                }))
            }
            Expr::Index(it) => {
                let list = self.eval(&it.expr, at)?;
                let index = self.value(&it.index, at, &ANY)?;
                self.at_index(&list, &index, false)?
            }
            Expr::Assign(it) => {
                let want = self.known(&it.left, at);
                let value = self.value(&it.right, at, &want)?;
                self.assign(&it.left, value, at)?;
                Value::Unit
            }
            Expr::Return(it) => {
                let value = self.maybe(&it.expr, at, &at.returns.clone())?;
                return Err(Exit::Return(value));
            }
            Expr::Break(it) => {
                let value = self.maybe(&it.expr, at, &ANY)?;
                return Err(Exit::Break(name_of(&it.label), value));
            }
            Expr::Continue(it) => return Err(Exit::Continue(name_of(&it.label))),
            Expr::Try(it) => {
                let want = Ty::new(native::TRY, vec![want.clone()]);
                match self.eval_as(&it.expr, at, &want)?.open() {
                    Value::Error(error) => {
                        let error = self.convert((*error).clone(), at.returns.arg(1))?;
                        return Err(Exit::Return(Value::error(error)));
                    }
                    Value::Option(Some(value)) | Value::Good(value) => (*value).clone(),
                    Value::Option(None) | Value::Default => {
                        return Err(Exit::Return(Value::Option(None)));
                    }
                    Value::Variant(it) if it.name == "Continue" => {
                        it.fields.first().map_or(Value::Unit, |it| it.1.clone())
                    }
                    Value::Variant(it) if it.ty.is("Poll") => match native::tried(&it) {
                        Ok(value) => value,
                        Err((error, is_some)) => {
                            let returns = at.returns.arg(0);
                            let returns = if is_some { returns.arg(0) } else { returns };
                            let error = self.convert(error, returns.arg(1))?;
                            return Err(Exit::Return(native::failed(error, is_some)));
                        }
                    },
                    value @ Value::Variant(_) => return Err(Exit::Return(value)),
                    _ => Value::Unknown,
                }
            }
            Expr::ForLoop(it) => {
                let (values, mut turn) = match self.back(place) {
                    Some(Frame::For(values, inside)) => (values, Some(inside)),
                    _ => {
                        let values = self.value(&it.expr, at, &ANY)?;
                        (self.iter(values)?, None)
                    }
                };
                loop {
                    let inside = match turn.take() {
                        Some(inside) => inside,
                        None => {
                            let Some(value) = self.next(&values)? else {
                                break;
                            };
                            let inside = at.inside();
                            self.fits(&it.pat, &value, &inside)?;
                            inside
                        }
                    };
                    let turn = self.turn(&it.body, &inside, &it.label);
                    let turn =
                        self.stays(place, turn, || Frame::For(values.clone(), inside.clone()));
                    if self.leave(&inside, turn)?.is_some() {
                        break;
                    }
                }
                Value::Unit
            }
            Expr::While(it) => {
                loop {
                    let inside = match self.back(place) {
                        Some(Frame::Then(inside)) => inside,
                        _ => {
                            let inside = at.inside();
                            let then = Some((&it.body, &ANY));
                            if self.condition(&it.cond, &inside, then)? != Some(true) {
                                break;
                            }
                            self.forget(expression);
                            inside
                        }
                    };
                    let turn = self.turn(&it.body, &inside, &it.label);
                    let turn = self.stays(place, turn, || Frame::Then(inside.clone()));
                    if turn?.is_some() {
                        break;
                    }
                }
                Value::Unit
            }
            Expr::Loop(it) => loop {
                if let Some(value) = self.turn(&it.body, at, &it.label)? {
                    break value;
                }
            },
            _ => Value::Unknown,
        })
    }

    /// Where a closure sees its names. One that is `move` takes them with it, so what it copies
    /// changes on its own.
    fn captured(&self, names: Names, at: &At<'a>) -> At<'a> {
        let inside = at.alone();
        for name in names.0 {
            if let Some(value) = at.get(&name) {
                if self.index.counts {
                    self.leaves(&name, &value, at);
                }
                inside.bind(name, self.moved(&value));
            }
        }
        inside
    }

    fn unary(&mut self, it: &'a syn::ExprUnary, at: &At<'a>, want: &Ty) -> Result<'a> {
        let want = if let UnOp::Deref(_) = it.op {
            &ANY
        } else {
            want
        };
        let value = self.eval_as(&it.expr, at, want)?;
        if let UnOp::Deref(_) = it.op {
            // Only one of what is around it.
            if let Some(there) = self.pointed(&value) {
                return Ok(there.read());
            }
            return Ok(match value.read() {
                Value::Counted(value) => (*value).clone(),
                Value::Cell(cell) => self.made(&cell)?,
                value => match self.derefs(&value, "deref")? {
                    Some(inside) => inside.read(),
                    None => value,
                },
            });
        }
        let value = value.open();
        let name = if let UnOp::Not(_) = it.op {
            "not"
        } else {
            "neg"
        };
        if let Some(function) = self.own_function(&value, name) {
            return self.function(&function, vec![value], want);
        }
        Ok(negated(name, value))
    }

    /// `as`.
    fn cast(&mut self, value: Value<'a>, to: &Ty) -> Value<'a> {
        let name = to.foreign().unwrap_or_default();
        let number = match &value {
            Value::Char(value) => Some(i128::from(u32::from(*value))),
            Value::Bool(value) => Some((*value).into()),
            Value::Pointer(at, _) => Some(*at),
            Value::Variant(it) if it.ty.is("Ordering") => {
                native::order_of(&value).map(|order| order as i128)
            }
            Value::Variant(it) => self.number_of(it),
            _ => value.whole(),
        };
        if name == "char" {
            let char = number.and_then(|it| char::from_u32(it.try_into().ok()?));
            return char.map_or(Value::Unknown, Value::Char);
        }
        match (Whole::of(name), Float::of(name)) {
            (Some(whole), _) => match (&value, number) {
                (Value::Number(value, _), _) => Value::Integer(whole.cut(*value), whole),
                (_, Some(number)) => Value::Integer(whole.wrap(number), whole),
                _ => Value::Unknown,
            },
            (_, Some(float)) => match value.number() {
                Some(value) => Value::Number(float.round(value), float),
                None => Value::Unknown,
            },
            _ => value,
        }
    }

    /// The number of a variant: the one that is written, or the one after the last.
    pub fn number_of(&mut self, it: &super::value::Variant<'a>) -> Option<i128> {
        let item = self.index.source.enumeration(&it.ty.name)?;
        let (_, home) = it.ty.name.split_last()?;
        let (home, _) = self.index.source.modules.get_key_value(home)?;
        // Only the ones after the last that is written count from it.
        let before = item.variants.iter().take(it.index + 1).enumerate();
        let mut written = before.filter_map(|(at, it)| Some((at, &it.discriminant.as_ref()?.1)));
        let Some((at, written)) = written.next_back() else {
            return it.index.try_into().ok();
        };
        let number = self.eval(written, &At::new(home, None)).ok()?.whole()?;
        Some(number + (it.index - at) as i128)
    }

    /// A `&mut` to what is written there.
    /// The same, for something that has to have a type there.
    fn place_as(&mut self, to: &'a Expr, at: &At<'a>, want: &Ty) -> Result<'a> {
        if !does_more(to) {
            self.eval_as(to, at, want)?;
        }
        self.place(to, at)
    }

    pub fn place(&mut self, to: &'a Expr, at: &At<'a>) -> Result<'a> {
        if self.running.is_none() || !is_place(to) {
            return self.place_of(to, at);
        }
        let is_kept = self.keeps(to);
        if is_kept && let Some(place) = self.had(to, true) {
            return Ok(place);
        }
        let place = self.place_of(to, at)?;
        self.forget(to);
        if is_kept {
            self.keep(to, true, &place);
        }
        Ok(place)
    }

    fn place_of(&mut self, to: &'a Expr, at: &At<'a>) -> Result<'a> {
        let place = |place| Value::Place(Rc::new(place));
        Ok(match bare(to) {
            Expr::Path(it) => {
                let name = it.path.get_ident().map(ToString::to_string);
                let value = self.path(it, at, &ANY)?;
                match name.and_then(|name| at.slot(&name)) {
                    Some(slot) if has_place(&value) => place(Place::Slot(slot)),
                    _ => value,
                }
            }
            Expr::Field(it) if is_through(&it.base) => match self.project(to, at, true)? {
                Led::Far(at, ty) => self.load(at, &ty),
                Led::Near(value) => value,
            },
            Expr::Field(it) => {
                let base = self.place(&it.base, at)?;
                self.place_in(&base, &member(&it.member))?
            }
            Expr::Index(it) => {
                let list = self.place(&it.expr, at)?;
                let index = self.value(&it.index, at, &ANY)?;
                self.at_index(&list, &index, true)?
            }
            Expr::Unary(it) if matches!(it.op, UnOp::Deref(_)) => {
                let inside = self.place(&it.expr, at)?;
                if let Some(there) = self.pointed(&inside) {
                    return Ok(there);
                }
                match self.derefs(&inside.read(), "deref_mut")? {
                    Some(inside) => inside,
                    None => inside,
                }
            }
            _ => self.eval(to, at)?,
        })
    }

    /// `&raw mut` something.
    fn pointer_at(&mut self, to: &'a Expr, at: &At<'a>, want: &Ty) -> Result<'a> {
        let place = match is_through(to) {
            true => match self.project(to, at, true)? {
                Led::Far(at, ty) => Value::pointer(at, Ty::new(POINTER, vec![ty])),
                Led::Near(place) => place,
            },
            false => self.place(to, at)?,
        };
        Ok(self.pointer_to(&place, want))
    }

    /// Where `(*pointer).field.other` leads, without looking at the rest of what is there: it can
    /// be something else.
    fn project(&mut self, to: &'a Expr, at: &At<'a>, is_place: bool) -> Result<'a, Led<'a>> {
        let near = |value| Ok(Led::Near(value));
        match bare(to) {
            Expr::Field(it) if is_through(&it.base) => {
                let name = member(&it.member);
                let base = match self.project(&it.base, at, is_place)? {
                    Led::Far(at, ty) => match self.field_from(at, &ty, &name) {
                        Some((at, ty)) => return Ok(Led::Far(at, ty)),
                        None => self.load(at, &ty),
                    },
                    Led::Near(value) => value,
                };
                match is_place {
                    true => near(self.place_in(&base, &name)?),
                    false => near(self.field(&base, &name)?),
                }
            }
            Expr::Unary(it) if matches!(it.op, UnOp::Deref(_)) => {
                let inside = match is_place {
                    true => self.place(&it.expr, at)?,
                    false => self.eval(&it.expr, at)?,
                };
                if let Value::Pointer(at, ty) = inside.read() {
                    return match self.is_asked(at) {
                        true => Ok(Led::Far(at, pointee(&ty).clone())),
                        false => near(self.load(at, pointee(&ty))),
                    };
                }
                let how = if is_place { "deref_mut" } else { "deref" };
                near(match self.derefs(&inside.read(), how)? {
                    Some(inside) => inside,
                    None => inside,
                })
            }
            _ => near(self.place(to, at)?),
        }
    }

    /// Writes through a pointer. What is not behind one gives its place.
    fn written(
        &mut self,
        to: &'a Expr,
        at: &At<'a>,
        value: Value<'a>,
    ) -> Result<'a, Option<Value<'a>>> {
        let Expr::Unary(it) = to else {
            return self.place(to, at).map(Some);
        };
        if !matches!(it.op, UnOp::Deref(_)) {
            return self.place(to, at).map(Some);
        }
        let inside = self.place(&it.expr, at)?;
        if let Value::Pointer(at, ty) = inside.read() {
            drop(self.store(at, pointee(&ty), value));
            return Ok(None);
        }
        Ok(Some(match self.derefs(&inside.read(), "deref_mut")? {
            Some(inside) => inside,
            None => inside,
        }))
    }

    /// The place of a field.
    fn place_in(&mut self, base: &Value<'a>, name: &str) -> Result<'a> {
        let value = base.open();
        if let Value::Struct(it) = &value {
            self.see_as(it, name);
        }
        Ok(match &value {
            Value::Struct(it) => match it.get(name) {
                Some(value @ Value::Place(_)) => value,
                Some(_) => Value::Place(Rc::new(Place::Field(it.clone(), name.to_owned()))),
                None => match self.derefs(&value, "deref_mut")? {
                    Some(inside) => self.place_in(&inside, name)?,
                    None => Value::Unknown,
                },
            },
            Value::Tuple(values) => {
                let index = name.parse().unwrap_or(usize::MAX);
                match values.get(index) {
                    Some(value @ Value::Place(_)) => value.clone(),
                    // One that nobody has gives what is in it.
                    there => match base.place_of(index) {
                        Some(place) => place,
                        None => there.cloned().unwrap_or(Value::Unknown),
                    },
                }
            }
            // Such as `Reverse`, that is not a `struct` of the code.
            Value::Variant(it) => {
                let Some(index) = it.fields.iter().position(|field| field.0 == name) else {
                    return Ok(Value::Unknown);
                };
                match &it.fields[index].1 {
                    value @ Value::Place(_) => value.clone(),
                    value => base.place_of(index).unwrap_or_else(|| value.clone()),
                }
            }
            Value::Range(_) if matches!(name, "start" | "end" | "last") => {
                let index = usize::from(name != "start");
                match base.place_of(index) {
                    Some(place) => place,
                    None => value.part(index).unwrap_or(Value::Unknown),
                }
            }
            _ => self.field(base, name)?,
        })
    }

    /// What the `deref` of a type of the code leads to.
    pub fn derefs(&mut self, value: &Value<'a>, name: &str) -> Result<'a, Option<Value<'a>>> {
        if !matches!(value, Value::Struct(_)) {
            return Ok(None);
        }
        let found = self.own_function(value, name);
        match found.or_else(|| self.own_function(value, "deref")) {
            Some(function) => Ok(Some(self.function(&function, vec![value.clone()], &ANY)?)),
            None => Ok(None),
        }
    }

    /// `list[index]`, or its place.
    fn at_index(&mut self, list: &Value<'a>, index: &Value<'a>, is_place: bool) -> Result<'a> {
        let there = list.open();
        let name = if is_place { "index_mut" } else { "index" };
        if let Some(function) = self.own_function(&there, name) {
            let given = [there, index.clone()];
            let function = self.choose(function, &given)?;
            let found = self.function(&function, given.into(), &ANY)?;
            return Ok(if is_place { found } else { found.read() });
        }
        let value = match (&there, index.read()) {
            (Value::Map(map), key) => {
                let found = self.find_key(map, &key)?;
                let entry = found.map(|index| map.borrow().entries[index].1.clone());
                return entry.ok_or_else(|| Exit::Panic(Value::text("no entry found for key")));
            }
            (Value::List(list), Value::Range(range)) => {
                let Some((start, end)) = native::bounds(&range, list.len()) else {
                    return Err(out_of_range(&range, list.len()));
                };
                if is_place {
                    Value::of_kind(Kind::View, (start..end).map(|index| item(list, index)))
                } else {
                    Value::of_kind(list.kind, list.all().drain(start..end))
                }
            }
            (Value::List(list), index) => match index.count() {
                Some(index) if index >= list.len() => return Err(out_of(list.len(), index)),
                Some(index) if is_place => item(list, index),
                Some(index) => list.get(index).unwrap_or(Value::Unknown),
                None => Value::Unknown,
            },
            (Value::Text(text), index) if let Some(range) = native::range_of(&index) => {
                let bounds = native::bounds(&range, text.len());
                let part = bounds.and_then(|(start, end)| text.get(start..end));
                match (part, bounds, list) {
                    (Some(_), Some((start, end)), Value::Place(whole)) if is_place => {
                        Value::Place(Rc::new(Place::Text(whole.clone(), start, end)))
                    }
                    (part, ..) => part.map_or(Value::Unknown, Value::str),
                }
            }
            (Value::Struct(_), _) => match self.derefs(&there, "deref_mut")? {
                Some(inside) => self.at_index(&inside, index, is_place)?,
                None => Value::Unknown,
            },
            _ => Value::Unknown,
        };
        Ok(value)
    }

    fn maybe(&mut self, expression: &'a Option<Box<Expr>>, at: &At<'a>, want: &Ty) -> Result<'a> {
        match expression {
            Some(expression) => self.value(expression, at, want),
            None => Ok(Value::Unit),
        }
    }

    pub fn all(
        &mut self,
        expressions: impl IntoIterator<Item = &'a Expr>,
        at: &At<'a>,
        want: &Ty,
    ) -> Result<'a, Values<'a>> {
        let expressions = expressions.into_iter();
        let mut values = Vec::new();
        for expression in expressions {
            values.push(self.typed_value(expression, at, want)?);
        }
        // In a list, one says the type of the others.
        if want.is_any()
            && let Some(like) = values.iter().find(|it| !has_loose(it)).cloned()
            && values.iter().any(has_loose)
        {
            values = values.into_iter().map(|it| settle(it, &like)).collect();
        }
        Ok(values)
    }

    /// Once around a loop. It gives something when the loop ends there.
    fn turn(
        &mut self,
        block: &'a syn::Block,
        at: &At<'a>,
        label: &Option<syn::Label>,
    ) -> Result<'a, Option<Value<'a>>> {
        self.step()?;
        let is_this = |name: &Option<String>| match (name, label) {
            (Some(name), Some(label)) => label.name.ident == name,
            (name, _) => name.is_none(),
        };
        match self.block(block, at, &ANY) {
            Ok(_) => Ok(None),
            Err(Exit::Continue(name)) if is_this(&name) => Ok(None),
            Err(Exit::Break(name, value)) if is_this(&name) => Ok(Some(value)),
            Err(exit) => Err(exit),
        }
    }

    pub fn block(&mut self, block: &'a syn::Block, at: &At<'a>, want: &Ty) -> Result<'a> {
        let mut from = 0;
        if !self.waits_in(Where::Block(block)) {
            let at = at.inside();
            let value = self.statements(block, &at, want, &mut from);
            return self.leave(&at, value);
        }
        let at = match self.back(Where::Block(block)) {
            Some(Frame::Block(at, index)) => {
                from = index;
                at
            }
            _ => at.inside(),
        };
        let value = self.statements(block, &at, want, &mut from);
        let value = self.stays(Where::Block(block), value, || {
            Frame::Block(at.clone(), from)
        });
        self.leave(&at, value)
    }

    /// From one of them on, and says which one it is following.
    fn statements(
        &mut self,
        block: &'a syn::Block,
        at: &At<'a>,
        want: &Ty,
        from: &mut usize,
    ) -> Result<'a> {
        let mut last = Value::Unit;
        for (index, statement) in block.stmts.iter().enumerate().skip(*from) {
            *from = index;
            last = Value::Unit;
            match statement {
                Stmt::Local(local) => {
                    let ty = match &local.pat {
                        Pat::Type(pattern) => self.ty(&pattern.ty, at),
                        _ => ANY.clone(),
                    };
                    let Some(init) = &local.init else {
                        self.declare(&local.pat, at);
                        continue;
                    };
                    let said = match ty.is_any() {
                        true => self.known(&init.expr, at),
                        false => ty.clone(),
                    };
                    let ty = match self.is_whole(&said) {
                        true => ty,
                        false => said.clone().with(self.later(
                            &local.pat,
                            Rest::Statements(&block.stmts[index + 1..]),
                            at,
                            want,
                        )),
                    };
                    let has_ref = native::has_ref(&local.pat);
                    let mut value = match has_ref && does_more(&init.expr) {
                        true => self.place(&init.expr, at)?,
                        false => self.typed_value(&init.expr, at, &ty)?,
                    };
                    if has_ref && !matches!(value, Value::Place(_)) && !does_more(&init.expr) {
                        value = self.place(&init.expr, at)?;
                    }
                    let fits = self.fits(&local.pat, &value, at)?;
                    if let Pat::Ident(it) = &local.pat {
                        if self.gives_own(&init.expr, at) {
                            at.own(&it.ident.to_string());
                        }
                        let mut said = said.with(ty);
                        // What it doesn't have can only be known by how it was asked for.
                        if said.is_any() && matches!(value, Value::Error(_) | Value::Option(None)) {
                            said = self.known(&init.expr, at);
                        }
                        at.say(&it.ident.to_string(), &said);
                    }
                    if let Some((_, other)) = &init.diverge
                        && fits != Some(true)
                    {
                        self.eval(other, at)?;
                    }
                }
                Stmt::Expr(expression, None) => {
                    last = self.value(expression, at, want)?;
                }
                Stmt::Expr(expression, Some(_)) => {
                    self.eval(expression, at)?;
                }
                Stmt::Item(_) | Stmt::Macro(_) => {}
            }
            self.sweep()?;
        }
        Ok(last)
    }

    /// Names that receive their value later.
    fn declare(&mut self, pattern: &'a Pat, at: &At<'a>) {
        match pattern {
            Pat::Ident(it) => at.bind(it.ident.to_string(), Value::Unknown),
            Pat::Type(it) => self.declare(&it.pat, at),
            Pat::Tuple(it) => it.elems.iter().for_each(|it| self.declare(it, at)),
            _ => {}
        }
    }

    /// Nothing when it can't be known.
    pub fn condition(
        &mut self,
        expression: &'a Expr,
        at: &At<'a>,
        then: Option<(&'a syn::Block, &Ty)>,
    ) -> Result<'a, Option<bool>> {
        match expression {
            Expr::Paren(it) => self.condition(&it.expr, at, then),
            Expr::Let(it) => {
                let mut ty = self.known(&it.expr, at);
                if let Some((block, want)) = then
                    && !self.is_whole(&ty)
                {
                    let known = ty;
                    ty = self.later(&it.pat, Rest::Statements(&block.stmts), at, want);
                    ty = known.with(ty);
                }
                let value = match native::has_ref(&it.pat) && is_place(&it.expr) {
                    true => self.place_as(&it.expr, at, &ty)?,
                    false => self.eval_as(&it.expr, at, &ty)?,
                };
                let is_owner = takes_all(&it.pat) && self.is_owner(&it.expr, &value, at);
                let fits = self.fits(&it.pat, &value, at)?;
                if is_owner && fits == Some(true) {
                    self.empties(&it.expr, at)?;
                }
                Ok(fits)
            }
            Expr::Binary(it) if matches!(it.op, BinOp::And(_)) => {
                match self.condition(&it.left, at, then)? {
                    Some(true) => self.condition(&it.right, at, then),
                    Some(false) => Ok(Some(false)),
                    None => {
                        let right = self.condition(&it.right, at, then)?;
                        Ok(right.filter(|right| !right))
                    }
                }
            }
            _ => Ok(self.eval(expression, at)?.truth()),
        }
    }

    fn arms(
        &mut self,
        expression: &'a Expr,
        it: &'a syn::ExprMatch,
        at: &At<'a>,
        want: &Ty,
    ) -> Result<'a> {
        let place = Where::Expr(expression);
        if let Some(Frame::Arm(inside, index)) = self.back(place) {
            let value = self.value(&it.arms[index].body, &inside, want);
            let value = self.stays(place, value, || Frame::Arm(inside.clone(), index));
            return self.leave(&inside, value);
        }
        let mut ty = self.known(&it.expr, at);
        if !self.is_whole(&ty) {
            for arm in &it.arms {
                let found = self.later(&arm.pat, Rest::Expression(&arm.body), at, want);
                ty = ty.with(found);
            }
        }
        let has_ref = it.arms.iter().any(|arm| native::has_ref(&arm.pat));
        let value = match is_place(&it.expr) && has_ref {
            true => self.place_as(&it.expr, at, &ty)?,
            false => self.eval_as(&it.expr, at, &ty)?,
        };
        let is_owner = self.is_owner(&it.expr, &value, at);
        for (index, arm) in it.arms.iter().enumerate() {
            let inside = at.inside();
            if self.fits(&arm.pat, &value, &inside)? != Some(true) {
                continue;
            }
            if let Some((_, guard)) = &arm.guard
                && self.condition(guard, &inside, None)? != Some(true)
            {
                continue;
            }
            if is_owner && takes_all(&arm.pat) {
                self.empties(&it.expr, at)?;
            }
            // It is of who takes it, and not of the `match`.
            drop(value);
            self.forget(expression);
            let value = self.value(&arm.body, &inside, want);
            let value = self.stays(place, value, || Frame::Arm(inside.clone(), index));
            return self.leave(&inside, value);
        }
        Ok(Value::Unknown)
    }

    pub fn field(&mut self, value: &Value<'a>, name: &str) -> Result<'a> {
        let index = || name.parse::<usize>().ok();
        let value = &value.open();
        if let Value::Struct(it) = value {
            self.see_as(it, name);
        }
        let found = match value {
            Value::Struct(it) => match it.get(name) {
                Some(value) => Some(value),
                None => match self.derefs(value, "deref")? {
                    Some(inside) => Some(self.field(&inside, name)?),
                    None => None,
                },
            },
            Value::Variant(value) => {
                let mut fields = value.fields.iter();
                fields.find(|field| field.0 == name).map(|it| it.1.clone())
            }
            Value::Tuple(values) => index().and_then(|index| values.get(index).cloned()),
            Value::Range(range) => match name {
                "start" => range.start.clone(),
                "end" | "last" => range.end.clone(),
                _ => None,
            },
            Value::Color(color) => match name {
                "h" => Some(Value::float(color.h)),
                "s" => Some(Value::float(color.s)),
                "l" => Some(Value::float(color.l)),
                "a" => Some(Value::float(color.a)),
                "r" | "g" | "b" => {
                    let [r, g, b, _] = color.color().0.to_be_bytes();
                    let channel = [("r", r), ("g", g), ("b", b)].into_iter();
                    let mut channel = channel.filter(|it| it.0 == name);
                    let channel = channel.next();
                    channel.map(|it| Value::float(f64::from(it.1) / 255.))
                }
                _ => None,
            },
            // The weight of a font is only its number, and `Reverse` is known by its name.
            Value::Number(..) | Value::Integer(..) if name == "0" => Some(value.clone()),
            _ => None,
        };
        Ok(found.unwrap_or(Value::Unknown))
    }

    pub fn assign(&mut self, to: &'a Expr, value: Value<'a>, at: &At<'a>) -> Result<'a, ()> {
        match to {
            Expr::Paren(it) => self.assign(&it.expr, value, at)?,
            Expr::Group(it) => self.assign(&it.expr, value, at)?,
            Expr::Path(it) => {
                let slot = it.path.get_ident().and_then(|it| at.slot(&it.to_string()));
                let slot = match slot {
                    Some(slot) => Some(slot),
                    None => self.fixed(it, at)?,
                };
                if let Some(slot) = slot {
                    let value = settle(value, &slot.borrow());
                    *slot.borrow_mut() = value;
                }
            }
            Expr::Field(it) => {
                let name = member(&it.member);
                let base = match is_through(&it.base) {
                    true => match self.project(&it.base, at, true)? {
                        Led::Far(at, ty) => match self.field_from(at, &ty, &name) {
                            Some((at, ty)) => {
                                drop(self.store(at, &ty, value));
                                return Ok(());
                            }
                            None => self.load(at, &ty),
                        },
                        Led::Near(value) => value,
                    },
                    false => self.place(&it.base, at)?,
                };
                match base.open() {
                    Value::Struct(it) if it.get(&name).is_some() => {
                        let old = it.get(&name).unwrap_or(Value::Unknown);
                        it.put(&name, settle(value, &old));
                    }
                    _ => {
                        if let Value::Place(place) = self.place_in(&base, &name)? {
                            place.write(settle(value, &place.read()));
                        }
                    }
                }
            }
            Expr::Tuple(it) => {
                for (index, to) in it.elems.iter().enumerate() {
                    let part = value.read().part(index).unwrap_or(Value::Unknown);
                    self.assign(to, part, at)?;
                }
            }
            Expr::Array(it) => {
                let values = self.values(&value)?.unwrap_or_default();
                for (to, value) in it.elems.iter().zip(values) {
                    self.assign(to, value, at)?;
                }
            }
            Expr::Struct(it) => {
                for field in &it.fields {
                    let value = self.field(&value, &member(&field.member))?;
                    self.assign(&field.expr, value, at)?;
                }
            }
            Expr::Infer(_) => {}
            _ => match self.written(to, at, value.clone())? {
                None => {}
                Some(Value::Place(place)) => place.write(settle(value, &place.read())),
                Some(there) => match there {
                    Value::List(old) => {
                        if let Value::List(new) = value.read() {
                            old.put_all(new.all());
                        }
                    }
                    // What is behind it is what changes.
                    Value::Struct(old) => {
                        if let Value::Struct(new) = value.read() {
                            let fields = new.fields.borrow().clone();
                            *old.fields.borrow_mut() = fields;
                        }
                    }
                    Value::Style(old) => {
                        if let Value::Style(new) = value.read()
                            && !Rc::ptr_eq(&old, &new)
                        {
                            let rules = new.borrow().clone();
                            *old.borrow_mut() = rules;
                        }
                    }
                    _ => {}
                },
            },
        }
        Ok(())
    }

    fn binary(&mut self, it: &'a syn::ExprBinary, at: &At<'a>, want: &Ty) -> Result<'a> {
        let is_shift = matches!(
            it.op,
            BinOp::Shl(_) | BinOp::Shr(_) | BinOp::ShlAssign(_) | BinOp::ShrAssign(_)
        );
        let (name, assigns) = name_of_operator(it.op);
        let want = if name.is_empty() || assigns {
            &ANY
        } else {
            want
        };
        // Where it is, only once, and what is there when the other side is already known.
        let to = match assigns {
            true => Some(self.place(&it.left, at)?),
            false => None,
        };
        let mut left = match &to {
            Some(to) => to.read(),
            None => self.value(&it.left, at, want)?.read(),
        };
        if name.is_empty() {
            match (it.op, left.truth()) {
                (BinOp::And(_), Some(false)) => return Ok(Value::Bool(false)),
                (BinOp::Or(_), Some(true)) => return Ok(Value::Bool(true)),
                _ => {}
            }
        }
        let right = if is_shift { &ANY } else { want };
        let right = self.value(&it.right, at, right)?.read();
        if let Some(to) = &to {
            left = to.read();
        }
        match it.op {
            BinOp::And(_) => {
                return Ok(Value::known(match (left.truth(), right.truth()) {
                    (_, Some(false)) => Some(false),
                    (Some(true), right) => right,
                    _ => None,
                }));
            }
            BinOp::Or(_) => {
                return Ok(Value::known(match (left.truth(), right.truth()) {
                    (_, Some(true)) => Some(true),
                    (Some(false), right) => right,
                    _ => None,
                }));
            }
            BinOp::Eq(_) => return Ok(Value::known(self.equals(&left, &right)?)),
            BinOp::Ne(_) => {
                return Ok(Value::known(self.equals(&left, &right)?.map(|it| !it)));
            }
            BinOp::Lt(_) | BinOp::Le(_) | BinOp::Gt(_) | BinOp::Ge(_) => {
                let order = self.compare(&left, &right)?;
                return Ok(match order {
                    Some(order) => Value::Bool(match it.op {
                        BinOp::Lt(_) => order.is_lt(),
                        BinOp::Le(_) => order.is_le(),
                        BinOp::Gt(_) => order.is_gt(),
                        _ => order.is_ge(),
                    }),
                    // A number that is not one is not less nor more than the others.
                    None if left.number().is_some() && right.number().is_some() => {
                        Value::Bool(false)
                    }
                    None => match self.own_function(&left.open(), "partial_cmp") {
                        // Its own code can say that they can't be compared.
                        Some(function) => {
                            let given = vec![left.open(), right.open()];
                            match self.function(&function, given, &ANY)?.read() {
                                Value::Option(None) => Value::Bool(false),
                                _ => Value::Unknown,
                            }
                        }
                        None => Value::Unknown,
                    },
                });
            }
            _ => {}
        }
        if assigns {
            // What `or_default` left there, that is known now.
            if let Value::Default = left {
                left = self.default_of(&type_of(&right))?;
                match &to {
                    Some(Value::Place(to)) => to.write(left.clone()),
                    _ => self.assign(&it.left, left.clone(), at)?,
                }
            }
            let by_itself = format!("{name}_assign");
            if let Some(function) = self.own_function(&left, &by_itself) {
                let place = to.clone().filter(|it| !matches!(it, Value::Unknown));
                let given = [place.unwrap_or(left), right];
                let function = self.choose(function, &given)?;
                self.function(&function, given.into(), &ANY)?;
                return Ok(Value::Unit);
            }
        }
        let value = self.operate(name, left, right)?;
        if assigns {
            match to {
                Some(Value::Place(to)) => to.write(settle(value, &to.read())),
                _ => self.assign(&it.left, value, at)?,
            }
            return Ok(Value::Unit);
        }
        Ok(value)
    }

    /// An operator, by the name of its method.
    pub fn operate(&mut self, name: &str, left: Value<'a>, right: Value<'a>) -> Result<'a> {
        let is_own = |it: &Value<'a>| {
            let ty = it.ty();
            ty.is_some_and(|ty| self.is_own(&ty.name))
        };
        if is_own(&left) || is_own(&right) {
            if let Some(function) = self.own_function(&left, name) {
                let given = [left, right];
                let function = self.choose(function, &given)?;
                return self.function(&function, given.into(), &ANY);
            }
            return Ok(Value::Unknown);
        }
        if let (Value::List(a), Value::List(_)) = (&left, &right)
            && matches!(a.kind, Kind::Set | Kind::Sorted)
        {
            let method = match name {
                "bitand" => "intersection",
                "bitor" => "union",
                "bitxor" => "symmetric_difference",
                _ => "difference",
            };
            let kind = a.kind;
            let values = self.method(left, method, vec![right], &ANY, &ANY)?;
            return Ok(Value::of_kind(
                kind,
                self.values(&values)?.unwrap_or_default(),
            ));
        }
        let (left, right) = (left.open(), right.open());
        if let (Value::Integer(it, whole), Value::Integer(..)) = (&left, &right) {
            return match native::whole_result(name, *it, &right, *whole) {
                Some(Ok(given)) => Ok(given),
                Some(Err(text)) => self.panics(Value::str(text)),
                None => Ok(Value::Unknown),
            };
        }
        Ok(native::arithmetic(name, &left, &right))
    }
}

/// The name of the method of an operator, if it has one, and whether it also changes what is at
/// its left.
fn name_of_operator(op: BinOp) -> (&'static str, bool) {
    match op {
        BinOp::Add(_) => ("add", false),
        BinOp::Sub(_) => ("sub", false),
        BinOp::Mul(_) => ("mul", false),
        BinOp::Div(_) => ("div", false),
        BinOp::Rem(_) => ("rem", false),
        BinOp::BitAnd(_) => ("bitand", false),
        BinOp::BitOr(_) => ("bitor", false),
        BinOp::BitXor(_) => ("bitxor", false),
        BinOp::Shl(_) => ("shl", false),
        BinOp::Shr(_) => ("shr", false),
        BinOp::AddAssign(_) => ("add", true),
        BinOp::SubAssign(_) => ("sub", true),
        BinOp::MulAssign(_) => ("mul", true),
        BinOp::DivAssign(_) => ("div", true),
        BinOp::RemAssign(_) => ("rem", true),
        BinOp::BitAndAssign(_) => ("bitand", true),
        BinOp::BitOrAssign(_) => ("bitor", true),
        BinOp::BitXorAssign(_) => ("bitxor", true),
        BinOp::ShlAssign(_) => ("shl", true),
        BinOp::ShrAssign(_) => ("shr", true),
        _ => ("", false),
    }
}

/// The names that some code uses. Some of them can be its own.
struct Names(BTreeSet<String>);

impl<'ast> syn::visit::Visit<'ast> for Names {
    fn visit_expr_path(&mut self, it: &'ast syn::ExprPath) {
        if let Some(name) = it.path.get_ident() {
            self.0.insert(name.to_string());
        }
    }

    fn visit_lit_str(&mut self, it: &'ast syn::LitStr) {
        // The ones that `format!` has inside of its text.
        let text = it.value();
        let holes = text.split('{').skip(1);
        self.0.extend(holes.flat_map(|hole| {
            let end = hole.find('}').unwrap_or(0);
            let names = hole[..end].split(|it: char| !it.is_alphanumeric() && it != '_');
            names.map(str::to_owned).collect::<Vec<_>>()
        }));
    }
}

/// Whether an expression is of something that is still there after it.
pub fn is_place(expression: &Expr) -> bool {
    match expression {
        Expr::Path(_) | Expr::Field(_) | Expr::Index(_) => true,
        Expr::Unary(it) => matches!(it.op, UnOp::Deref(_)),
        Expr::Paren(it) => is_place(&it.expr),
        Expr::Group(it) => is_place(&it.expr),
        _ => false,
    }
}

/// Whether a place is behind a `*`, or in a field of what is.
fn is_through(expression: &Expr) -> bool {
    match bare(expression) {
        Expr::Field(it) => is_through(&it.base),
        Expr::Unary(it) => matches!(it.op, UnOp::Deref(_)),
        _ => false,
    }
}

/// Whether a place has something in it that can't be done twice.
pub fn does_more(expression: &Expr) -> bool {
    match expression {
        Expr::Path(_) | Expr::Lit(_) => false,
        Expr::Field(it) => does_more(&it.base),
        Expr::Index(it) => does_more(&it.expr) || does_more(&it.index),
        Expr::Unary(it) => does_more(&it.expr),
        Expr::Paren(it) => does_more(&it.expr),
        Expr::Group(it) => does_more(&it.expr),
        Expr::Reference(it) => does_more(&it.expr),
        Expr::Cast(it) => does_more(&it.expr),
        Expr::Binary(it) => does_more(&it.left) || does_more(&it.right),
        Expr::Range(it) => [&it.start, &it.end]
            .into_iter()
            .flatten()
            .any(|it| does_more(it)),
        Expr::Tuple(it) => it.elems.iter().any(does_more),
        _ => true,
    }
}

/// Whether a `&mut` to it has to say where it is. The others are the same wherever they are.
fn has_place(value: &Value) -> bool {
    !matches!(
        value,
        Value::Place(_)
            | Value::Context
            | Value::Entity(_)
            | Value::Element(_)
            | Value::Style(_)
            | Value::Iter(_)
            | Value::Formatter(_)
            | Value::Closure(_)
            | Value::Function(_)
    )
}

fn name_of(label: &Option<syn::Lifetime>) -> Option<String> {
    label.as_ref().map(|it| it.ident.to_string())
}

pub fn is_loose(value: &Value) -> bool {
    matches!(
        value,
        Value::Integer(_, Whole::Any) | Value::Number(_, Float::Any) | Value::Default
    )
}

/// Whether something in it has no type yet.
fn has_loose(value: &Value) -> bool {
    match value {
        Value::Tuple(it) => it.iter().any(has_loose),
        Value::Option(Some(it)) => has_loose(it),
        value => is_loose(value),
    }
}

/// A number that has no type yet, with the one of another that is in the same place.
pub fn settle<'a>(value: Value<'a>, like: &Value<'a>) -> Value<'a> {
    // What is not known can be inside.
    match (&value, like) {
        (Value::Tuple(it), Value::Tuple(like)) if it.iter().any(has_loose) => {
            let parts = it.iter().zip(like.iter());
            return Value::tuple(parts.map(|(it, like)| settle(it.clone(), like)));
        }
        (Value::Option(Some(it)), Value::Option(Some(like))) if has_loose(it) => {
            return Value::some(settle((**it).clone(), like));
        }
        _ => {}
    }
    if !is_loose(&value) {
        return value;
    }
    match (&value, like.read()) {
        (Value::Integer(it, _), Value::Integer(_, whole)) => Value::Integer(*it, whole),
        (Value::Number(it, _), Value::Number(_, float)) => Value::Number(float.round(*it), float),
        (Value::Default, Value::List(list)) => Value::of_kind(list.kind, []),
        (Value::Default, Value::Map(map)) => native::map(map.borrow().is_sorted),
        (Value::Default, Value::Option(_)) => Value::Option(None),
        (Value::Default, Value::Text(_)) => Value::text(""),
        (Value::Default, Value::Bool(_)) => Value::Bool(false),
        (Value::Default, Value::Integer(_, whole)) => Value::Integer(0, whole),
        (Value::Default, Value::Number(_, float)) => Value::Number(0., float),
        _ => value,
    }
}

pub fn member(member: &Member) -> String {
    match member {
        Member::Named(name) => name.to_string(),
        Member::Unnamed(index) => index.index.to_string(),
    }
}

pub fn literal<'a>(literal: &Lit, want: &Ty) -> Value<'a> {
    let name = want.foreign().unwrap_or_default();
    let float = |it: Option<f64>, name: &str| match it {
        Some(it) => {
            let float = Float::of(name).unwrap_or_default();
            Value::Number(float.round(it), float)
        }
        None => Value::Unknown,
    };
    match literal {
        Lit::Str(it) => Value::str(it.value()),
        Lit::ByteStr(it) => {
            let bytes = it.value().into_iter();
            let bytes = bytes.map(|it| Value::Integer(it.into(), Whole::U8));
            Value::of_kind(Kind::Array, bytes)
        }
        Lit::CStr(it) => {
            let bytes = it.value().to_bytes().to_vec().into_iter();
            let bytes = bytes.map(|it| Value::Integer(it.into(), Whole::U8));
            let ty = Ty::of_std("ffi", "CStr");
            Value::structure(ty, vec![("bytes".to_owned(), Value::list(bytes))])
        }
        Lit::Char(it) => Value::Char(it.value()),
        Lit::Byte(it) => Value::Integer(it.value().into(), Whole::U8),
        Lit::Bool(it) => Value::Bool(it.value),
        Lit::Int(it) if matches!(it.suffix(), "f32" | "f64") => {
            float(it.base10_parse().ok(), it.suffix())
        }
        Lit::Int(it) if it.suffix().is_empty() && Float::of(name).is_some() => {
            float(it.base10_parse().ok(), name)
        }
        Lit::Int(it) => {
            let name = if it.suffix().is_empty() {
                name
            } else {
                it.suffix()
            };
            let whole = Whole::of(name).unwrap_or_default();
            // In a pattern it can have its sign.
            let number = it.base10_parse::<i128>();
            let number = number.or_else(|_| it.base10_parse::<u128>().map(|it| it as i128));
            number.map_or(Value::Unknown, |it| Value::Integer(it, whole))
        }
        Lit::Float(it) => {
            let name = if it.suffix().is_empty() {
                name
            } else {
                it.suffix()
            };
            float(it.base10_parse().ok(), name)
        }
        _ => Value::Unknown,
    }
}

pub fn each_length(length: Length, change: impl Fn(f64) -> f64) -> Length {
    match length {
        Length::Px(it) => Length::Px(change(it)),
        Length::Rem(it) => Length::Rem(change(it)),
        Length::Relative(it) => Length::Relative(change(it)),
        Length::Auto => Length::Auto,
    }
}

/// Without the parentheses and references around it.
pub fn bare(mut expression: &Expr) -> &Expr {
    loop {
        expression = match expression {
            Expr::Paren(it) => &it.expr,
            Expr::Group(it) => &it.expr,
            Expr::Reference(it) => &it.expr,
            _ => return expression,
        };
    }
}

/// `!` and `-`, by the name of their method.
pub fn negated<'a>(name: &str, value: Value<'a>) -> Value<'a> {
    match (name, value) {
        ("not", Value::Integer(value, whole)) => Value::Integer(whole.wrap(!value), whole),
        ("not", value) => Value::known(value.truth().map(|it| !it)),
        ("neg", Value::Integer(value, whole)) => value
            .checked_neg()
            .map_or(Value::Unknown, |it| Value::Integer(it, whole)),
        ("neg", Value::Number(value, float)) => Value::Number(-value, float),
        ("neg", Value::Length(value)) => Value::Length(each_length(value, |it| -it)),
        _ => Value::Unknown,
    }
}
