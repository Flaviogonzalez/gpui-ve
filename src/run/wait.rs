//! `async`: a body that stops where it waits and goes on from there.
//!
//! Something can only wait in its own body, and never inside of a function that it calls. So
//! when it does, each block, loop and `match` that is around keeps where it was (`Frame`), and
//! what the expressions around had already is kept too. To go on, the body is followed from its
//! start again, and each one of those goes straight to where it was.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use syn::{
    Block, Expr,
    visit::{self, Visit},
};

use super::{
    eval::{Exit, Machine, Result},
    native,
    ty::{ANY, Ty},
    value::{At, Value},
};

/// Where some code is written. A block can be at the same place as its expression.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Where {
    Expr(*const Expr),
    Block(*const Block),
}

/// Where something was when the body stopped.
pub enum Frame<'a> {
    /// The scope of a block, and the statement.
    Block(At<'a>, usize),
    /// What an `if` or a `while` holds.
    Then(At<'a>),
    Else,
    Arm(At<'a>, usize),
    /// What a `for` goes through, and its turn.
    For(Value<'a>, At<'a>),
    /// What is waited for.
    Wait(Value<'a>),
}

#[derive(Clone, Copy)]
pub enum Body<'a> {
    Block(&'a Block),
    Expr(&'a Expr),
}

pub enum Code<'a> {
    Body(Body<'a>, At<'a>),
    /// `future::ready`.
    Ready(Value<'a>),
    /// `future::pending`.
    Never,
    /// `future::poll_fn`.
    Asks(Value<'a>),
    /// It is being followed right now, or it already ended.
    Done,
}

pub struct Task<'a> {
    pub code: RefCell<Code<'a>>,
    /// What it gives.
    pub returns: RefCell<Ty>,
    /// The ones that are more inside go first.
    frames: RefCell<Vec<(Where, Frame<'a>)>>,
    /// If it is where it was, and not what was there, it says so.
    had: RefCell<Vec<(*const Expr, bool, Value<'a>)>>,
}

impl<'a> Task<'a> {
    /// The scopes that it has.
    pub fn each_scope(&self, see: &mut dyn FnMut(&At<'a>)) {
        if let Code::Body(_, at) = &*self.code.borrow() {
            see(at);
        }
        for (_, frame) in &*self.frames.borrow() {
            match frame {
                Frame::Block(at, _) | Frame::Then(at) | Frame::Arm(at, _) | Frame::For(_, at) => {
                    see(at);
                }
                Frame::Else | Frame::Wait(_) => {}
            }
        }
    }

    pub fn value(code: Code<'a>, returns: Ty) -> Value<'a> {
        Value::Task(Rc::new(Self {
            code: RefCell::new(code),
            returns: RefCell::new(returns),
            frames: RefCell::default(),
            had: RefCell::default(),
        }))
    }
}

/// One that is let go in the middle lets go what it has, the last one first.
impl Drop for Task<'_> {
    fn drop(&mut self) {
        let clear = |at: At| while at.leave().is_some() {};
        for (_, frame) in self.frames.take() {
            match frame {
                Frame::Block(at, _) | Frame::Then(at) | Frame::Arm(at, _) => clear(at),
                Frame::For(values, at) => {
                    clear(at);
                    drop(values);
                }
                Frame::Else | Frame::Wait(_) => {}
            }
        }
        let mut had = self.had.take();
        while had.pop().is_some() {}
        if let Code::Body(_, at) = self.code.replace(Code::Done) {
            clear(at);
        }
    }
}

/// The body that is being followed.
#[derive(Clone)]
pub struct Running<'a> {
    task: Rc<Task<'a>>,
    plan: Rc<Plan>,
    /// The `Context` it was asked with.
    context: Value<'a>,
}

/// What is around the places where a body waits.
#[derive(Default)]
pub struct Plan {
    waits: HashSet<Where>,
    /// What comes before a wait in the same expression, that is not done twice.
    keeps: HashSet<*const Expr>,
    /// The ones of each expression.
    parts: HashMap<*const Expr, Vec<*const Expr>>,
    /// The ones that are not needed any more when a wait ends.
    lasts: HashMap<*const Expr, Vec<*const Expr>>,
}

#[derive(Default)]
struct Level<'a> {
    parts: Vec<(&'a Expr, bool)>,
    /// The waits that have no other one after them.
    ends: Vec<*const Expr>,
    waits: bool,
}

struct Look<'a> {
    plan: Plan,
    levels: Vec<Level<'a>>,
}

impl<'a> Look<'a> {
    fn waits(&mut self, ends: Vec<*const Expr>) {
        if let Some(around) = self.levels.last_mut() {
            around.waits = true;
            around.ends = ends;
        }
    }
}

impl<'a> Visit<'a> for Look<'a> {
    fn visit_expr(&mut self, it: &'a Expr) {
        self.levels.push(Level::default());
        // They wait on their own.
        match it {
            Expr::Closure(_) | Expr::Async(_) => {}
            // In the order that they are followed.
            Expr::Assign(it) => {
                self.visit_expr(&it.right);
                self.visit_expr(&it.left);
            }
            _ => visit::visit_expr(self, it),
        }
        let mut level = self.levels.pop().unwrap_or_default();
        level.waits |= matches!(it, Expr::Await(_));
        if level.waits {
            self.plan.waits.insert(Where::Expr(it));
            let last = level.parts.iter().rposition(|it| it.1).unwrap_or(0);
            let mut parts = Vec::new();
            for (part, _) in &level.parts[..last] {
                kept(part, &mut parts);
            }
            match it {
                Expr::Await(_) => level.ends = vec![it],
                Expr::Loop(_) | Expr::While(_) | Expr::ForLoop(_) => level.ends.clear(),
                _ => {}
            }
            for end in &level.ends {
                self.plan.lasts.entry(*end).or_default().extend(&parts);
            }
            self.plan.keeps.extend(&parts);
            self.plan.parts.insert(it, parts);
            self.waits(level.ends);
        }
        if let Some(around) = self.levels.last_mut() {
            around.parts.push((it, level.waits));
        }
    }

    fn visit_block(&mut self, it: &'a Block) {
        self.levels.push(Level::default());
        visit::visit_block(self, it);
        let level = self.levels.pop().unwrap_or_default();
        if level.waits {
            self.plan.waits.insert(Where::Block(it));
            self.waits(level.ends);
        }
    }

    fn visit_item(&mut self, _: &'a syn::Item) {}
}

/// A condition is not asked as a whole, only its parts.
fn kept(it: &Expr, parts: &mut Vec<*const Expr>) {
    match it {
        Expr::Let(it) => kept(&it.expr, parts),
        Expr::Paren(it) => kept(&it.expr, parts),
        Expr::Binary(both) if matches!(both.op, syn::BinOp::And(_)) => {
            kept(&both.left, parts);
            kept(&both.right, parts);
        }
        _ => parts.push(it),
    }
}

impl<'a> Machine<'a> {
    pub fn waits_in(&self, it: Where) -> bool {
        let running = self.running.as_ref();
        running.is_some_and(|running| running.plan.waits.contains(&it))
    }

    /// Whether what an expression gives is needed if something after it waits.
    pub fn keeps(&self, it: &Expr) -> bool {
        let running = self.running.as_ref();
        running.is_some_and(|running| running.plan.keeps.contains(&(it as *const _)))
    }

    pub fn had(&self, it: &Expr, is_place: bool) -> Option<Value<'a>> {
        let had = self.running.as_ref()?.task.had.borrow();
        let found = had
            .iter()
            .find(|had| std::ptr::eq(had.0, it) && had.1 == is_place);
        found.map(|it| it.2.clone())
    }

    pub fn keep(&self, it: &Expr, is_place: bool, value: &Value<'a>) {
        if let Some(running) = &self.running {
            running
                .task
                .had
                .borrow_mut()
                .push((it, is_place, value.clone()));
        }
    }

    fn forget_all(&self, parts: Option<&Vec<*const Expr>>) {
        if let (Some(running), Some(parts)) = (&self.running, parts)
            && !parts.is_empty()
        {
            let mut had = running.task.had.borrow_mut();
            had.retain(|it| !parts.contains(&it.0));
        }
    }

    /// An expression ended, or it doesn't need its parts any more.
    pub fn forget(&self, it: &Expr) {
        if let Some(running) = &self.running {
            self.forget_all(running.plan.parts.get(&(it as *const _)));
        }
    }

    /// Where something was the last time, only once.
    pub fn back(&self, it: Where) -> Option<Frame<'a>> {
        let mut frames = self.running.as_ref()?.task.frames.borrow_mut();
        let index = frames.iter().position(|frame| frame.0 == it)?;
        Some(frames.remove(index).1)
    }

    /// If it waits, it goes on from there the next time.
    pub fn stays<T>(
        &self,
        it: Where,
        given: Result<'a, T>,
        frame: impl FnOnce() -> Frame<'a>,
    ) -> Result<'a, T> {
        if let (Err(Exit::Wait), Some(running)) = (&given, &self.running) {
            running.task.frames.borrow_mut().push((it, frame()));
        }
        given
    }

    /// `.await`.
    pub fn wait(
        &mut self,
        expression: &'a Expr,
        base: &'a Expr,
        at: &At<'a>,
        want: &Ty,
    ) -> Result<'a> {
        let Some(running) = self.running.clone() else {
            return Err(Exit::Stop("it waits out of an `async`".into()));
        };
        let future = match self.back(Where::Expr(expression)) {
            Some(Frame::Wait(it)) => it,
            _ => {
                let given = self.value(base, at, &Ty::new("Future", vec![want.clone()]))?;
                match self.own_function(&given.read(), "into_future") {
                    Some(function) => self.function(&function, vec![given.read()], &ANY)?,
                    None => native::source(&given),
                }
            }
        };
        match self.poll(&future, &running.context)? {
            Some(value) => {
                drop(future);
                self.forget_all(running.plan.lasts.get(&(expression as *const _)));
                self.sweep()?;
                self.typed(value, want)
            }
            None => self.stays(Where::Expr(expression), Err(Exit::Wait), || {
                Frame::Wait(future)
            }),
        }
    }

    /// Asks a future once. Nothing when it isn't ready.
    pub fn poll(
        &mut self,
        future: &Value<'a>,
        context: &Value<'a>,
    ) -> Result<'a, Option<Value<'a>>> {
        self.step()?;
        let read = future.read();
        let Value::Task(task) = &read else {
            let Some(function) = self.own_function(&read, "poll") else {
                self.note("what comes from out of the code is not waited for");
                return Ok(Some(Value::Unknown));
            };
            drop(read);
            let given = vec![future.clone(), context.clone()];
            let given = self.function(&function, given, &ANY)?;
            return Ok(native::polled(&given));
        };
        let code = task.code.replace(Code::Done);
        let returns = task.returns.borrow().clone();
        let (body, at) = match code {
            Code::Ready(value) => return self.typed(value, &returns).map(Some),
            Code::Never => {
                task.code.replace(code);
                return Ok(None);
            }
            Code::Asks(by) => {
                let given = self.call(&by, vec![context.clone()], &ANY)?;
                task.code.replace(Code::Asks(by));
                let given = native::polled(&given);
                return given.map(|it| self.typed(it, &returns)).transpose();
            }
            Code::Body(body, at) => (body, at),
            Code::Done => {
                let text = "`async fn` resumed after completion";
                return self.panics(Value::str(text)).map(Some);
            }
        };
        let running = Running {
            task: task.clone(),
            plan: self.plan(body),
            context: context.clone(),
        };
        let before = self.running.replace(running);
        let given = self.deeper(&returns, |machine| {
            let value = match body {
                Body::Block(it) => machine.block(it, &at, &returns),
                Body::Expr(it) => machine.value(it, &at, &returns),
            };
            machine.leave(&at, value)
        });
        self.running = before;
        match given {
            Err(Exit::Wait) => {
                task.code.replace(Code::Body(body, at));
                Ok(None)
            }
            given => given.map(Some),
        }
    }

    fn plan(&mut self, body: Body<'a>) -> Rc<Plan> {
        let place = match body {
            Body::Block(it) => Where::Block(it),
            Body::Expr(it) => Where::Expr(it),
        };
        let plan = self.plans.entry(place).or_insert_with(|| {
            let mut look = Look {
                plan: Plan::default(),
                levels: Vec::new(),
            };
            match body {
                Body::Block(it) => look.visit_block(it),
                Body::Expr(it) => look.visit_expr(it),
            }
            Rc::new(look.plan)
        });
        plan.clone()
    }
}
