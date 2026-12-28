//! Threads: each one is followed until it waits, and then another one goes on.
//!
//! A thread can wait inside of any function that it calls, so what is around has to stay as it
//! is. For that each one that is followed has one of its own here, with its own stack. But only
//! one goes at a time: the others are asleep until it gives them the turn. So the order is
//! always the same, and nothing is ever touched by two of them.
//!
//! What they wait for is asked again each time that they have the turn. When everybody asked and
//! nobody could go on, the clock goes to the first one that sleeps, and if nobody does, the
//! program would never end.

use std::{
    cell::Cell as Flag,
    rc::Rc,
    sync::{Arc, Condvar, Mutex},
    thread::JoinHandle,
    time::Duration,
};

use super::{
    Runner,
    eval::{Exit, Machine, Result},
    ty::{ANY, Ty, Whole},
    value::{Cell, Guard, Place, Range, Value},
    wait::Running,
};

/// The turn of a thread.
#[derive(Default)]
struct Turn {
    is_mine: Mutex<bool>,
    bell: Condvar,
}

impl Turn {
    fn give(&self) {
        *self.is_mine.lock().unwrap_or_else(|it| it.into_inner()) = true;
        self.bell.notify_one();
    }

    fn wait(&self) {
        let mine = self.is_mine.lock().unwrap_or_else(|it| it.into_inner());
        let mine = self.bell.wait_while(mine, |mine| !*mine);
        *mine.unwrap_or_else(|it| it.into_inner()) = false;
    }
}

#[derive(Default)]
struct Thread<'a> {
    turn: Arc<Turn>,
    /// The value that the code has for it.
    this: Option<Value<'a>>,
    handle: Option<JoinHandle<()>>,
    is_done: bool,
    /// When it stops waiting, whatever happens.
    until: Option<Duration>,
}

pub struct Threads<'a> {
    all: Vec<Thread<'a>>,
    now: usize,
    /// How many asked and couldn't go on, one after the other.
    idle: usize,
    glances: usize,
    pub clock: Duration,
    /// Why nobody can go on.
    over: Option<String>,
    next: i128,
    /// The one that has the turn is going out because of a panic.
    pub is_panicking: Rc<Flag<bool>>,
    /// What is told of a panic.
    pub hook: Option<Value<'a>>,
}

impl Default for Threads<'_> {
    fn default() -> Self {
        Self {
            all: vec![Thread::default()],
            now: 0,
            idle: 0,
            glances: 0,
            clock: Duration::ZERO,
            over: None,
            next: 2,
            is_panicking: Rc::default(),
            hook: None,
        }
    }
}

impl<'a> Threads<'a> {
    pub fn now(&self) -> usize {
        self.now
    }

    fn after(&self) -> Option<usize> {
        let count = self.all.len();
        let mut others = (1..count).map(|it| (self.now + it) % count);
        others.find(|it| !self.all[*it].is_done)
    }
}

/// What goes to the thread that will follow it.
struct Carried<T>(T);

// SAFETY: it has `Rc`s and a pointer to the machine, that can't be used by two threads at once.
// They aren't: whoever has them only goes on while it has the turn, there is only one turn, and
// it goes from one to the other through a `Mutex`, so each one sees what the one before did.
unsafe impl<T> Send for Carried<T> {}

impl<T> Carried<T> {
    /// The whole of it goes, and not only what is inside.
    fn open(self) -> T {
        self.0
    }
}

impl<'a> Machine<'a> {
    /// Another thread goes on, and this one waits until someone gives it the turn.
    #[inline(never)]
    fn give_turn(&mut self) -> Result<'a, ()> {
        let Some(next) = self.threads.after() else {
            return Ok(());
        };
        let me = self.threads.now;
        let mine = self.threads.all[me].turn.clone();
        let theirs = self.threads.all[next].turn.clone();
        let running: Option<Running<'a>> = self.running.take();
        let depth = std::mem::take(&mut self.depth);
        let is_panicking = self.threads.is_panicking.replace(false);
        self.threads.now = next;
        // The others change the machine while this one is asleep.
        std::hint::black_box(std::ptr::from_mut(self));
        theirs.give();
        mine.wait();
        self.running = running;
        self.depth = depth;
        self.threads.is_panicking.set(is_panicking);
        self.may_go()
    }

    fn may_go(&self) -> Result<'a, ()> {
        match &self.threads.over {
            Some(reason) => Err(Exit::Stop(reason.clone())),
            None => Ok(()),
        }
    }

    /// Waits until something holds, and says if it does. It doesn't when the time ends before.
    pub fn wait_until(
        &mut self,
        time: Option<Duration>,
        mut holds: impl FnMut(&mut Self) -> Result<'a, bool>,
    ) -> Result<'a, bool> {
        let until = time.map(|it| self.threads.clock.saturating_add(it));
        loop {
            self.may_go()?;
            self.step()?;
            let does = holds(self)?;
            if does || until.is_some_and(|it| it <= self.threads.clock) {
                self.threads.idle = 0;
                return Ok(does);
            }
            let me = self.threads.now;
            self.threads.all[me].until = until;
            self.threads.idle += 1;
            let alive = self.threads.all.iter().filter(|it| !it.is_done);
            if self.threads.idle >= alive.clone().count() {
                let Some(first) = alive.filter_map(|it| it.until).min() else {
                    return Err(Exit::Stop("it waits for what never comes".into()));
                };
                self.threads.clock = first.max(self.threads.clock);
                self.threads.idle = 0;
            }
            let given = self.give_turn();
            self.threads.all[me].until = None;
            given?;
        }
    }

    /// It could go on, but the others go first.
    fn yields(&mut self) -> Result<'a, ()> {
        self.threads.idle = 0;
        self.threads.clock += Duration::from_micros(50);
        let given = self.give_turn();
        // What it does now can be what the others wait for.
        self.threads.idle = 0;
        given
    }

    /// Something that others change was looked at. Who only does that has to let them.
    pub fn glance(&mut self) -> Result<'a, ()> {
        self.threads.glances += 1;
        match self.threads.glances.is_multiple_of(32) {
            true => self.yields(),
            false => Ok(()),
        }
    }

    fn start_thread(&mut self, this: Value<'a>, function: Value<'a>) -> Result<'a, ()> {
        const MOST: usize = 256;
        let alive = self.threads.all.iter().filter(|it| !it.is_done).count();
        if alive > MOST {
            return Err(Exit::Stop("it has too many threads".into()));
        }
        let turn = Arc::new(Turn::default());
        let index = self.threads.all.len();
        let carried = Carried((std::ptr::from_mut(self), function));
        let mine = turn.clone();
        let run = move || {
            mine.wait();
            let (machine, function) = carried.open();
            // SAFETY: the machine is where it was, because it waits for all the threads before
            // it goes (`end_threads`), and who had it is asleep while this one has the turn.
            let machine = unsafe { &mut *machine };
            machine.follow_thread(function);
        };
        let builder = std::thread::Builder::new().stack_size(Runner::STACK);
        // SAFETY: what it has can end before `'static`, but it ends before that (`end_threads`).
        let handle = unsafe { builder.spawn_unchecked(run) };
        let Ok(handle) = handle else {
            return Err(Exit::Stop("the machine gives no more threads".into()));
        };
        self.threads.all.push(Thread {
            turn,
            this: Some(this),
            handle: Some(handle),
            ..Thread::default()
        });
        debug_assert_eq!(self.threads.all.len(), index + 1);
        Ok(())
    }

    /// All that a thread does, from its first turn to its last one.
    fn follow_thread(&mut self, function: Value<'a>) {
        self.threads.idle = 0;
        let me = self.threads.now;
        if self.threads.over.is_none() {
            let follow = || {
                let given = self.call(&function, Vec::new(), &ANY);
                drop(function);
                self.constants.retain(|key, _| key.2 != me + 1);
                given.and_then(|_| self.sweep())
            };
            let given = std::panic::catch_unwind(std::panic::AssertUnwindSafe(follow));
            let given = given.unwrap_or_else(|_| Err(Exit::Stop("a thread was lost".into())));
            if let Err(Exit::Stop(reason)) = given {
                self.threads.over.get_or_insert(reason);
            }
        } else {
            drop(function);
        }
        self.running = None;
        self.depth = 0;
        self.threads.all[me].is_done = true;
        self.threads.is_panicking.set(false);
        if self.threads.is_ending() {
            return;
        }
        // When it is over, the first one says so.
        let next = match self.threads.over {
            Some(_) => Some(0),
            None => self.threads.after(),
        };
        if let Some(next) = next {
            self.threads.now = next;
            let turn = self.threads.all[next].turn.clone();
            turn.give();
        }
    }

    /// The program ended, and with it the threads that nobody waited for.
    pub fn end_threads(&mut self) {
        self.threads.over.get_or_insert_default();
        self.threads.all[0].is_done = true;
        for index in 1..self.threads.all.len() {
            let handle = self.threads.all[index].handle.take();
            if !self.threads.all[index].is_done {
                self.threads.now = index;
                let turn = self.threads.all[index].turn.clone();
                std::hint::black_box(std::ptr::from_mut(self));
                turn.give();
            }
            if let Some(handle) = handle {
                handle.join().ok();
            }
        }
        self.threads.now = 0;
    }

    /// What `std/thread.rs` and the ones around it are made of.
    pub fn thread_function(
        &mut self,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let time = || match given.first().map(Value::read) {
            Some(Value::Duration(it)) => Some(it),
            _ => None,
        };
        Ok(Some(match (name, given) {
            ("__wait", [by]) => {
                self.wait_by(None, by)?;
                Value::Unit
            }
            ("__wait_for", [_, by]) => Value::Bool(self.wait_by(time(), by)?),
            ("__yield", []) => {
                self.yields()?;
                Value::Unit
            }
            ("__glance", []) => {
                self.glance()?;
                Value::Unit
            }
            ("__clock", []) => Value::Duration(self.threads.clock),
            ("__next_thread", []) => {
                self.threads.next += 1;
                Value::int(self.threads.next - 1)
            }
            ("__start", [this, function]) => {
                self.start_thread(this.read(), function.read())?;
                Value::Unit
            }
            ("__this_thread", []) => {
                let now = self.threads.now;
                if let Some(it) = &self.threads.all[now].this {
                    return Ok(Some(it.clone()));
                }
                let ty = Ty::of_std("thread", "Thread");
                let function = self.index.functions(&ty.name, "new").into_iter().next();
                let Some(function) = function.cloned() else {
                    return Ok(None);
                };
                let name = Value::some(Value::text("main"));
                let this = self.function(&function, vec![Value::int(1), name], &ty)?;
                self.threads.all[now].this = Some(this.clone());
                this
            }
            ("__is_panicking", []) => Value::Bool(self.threads.is_panicking.get()),
            ("__unlock", [guard]) => match guard {
                Value::Place(place) => match &**place {
                    Place::Guard(_, guard) => {
                        guard.leave();
                        Value::Cell(guard.cell.clone())
                    }
                    _ => Value::Unknown,
                },
                _ => Value::Unknown,
            },
            _ => return Ok(None),
        }))
    }

    fn wait_by(&mut self, time: Option<Duration>, by: &Value<'a>) -> Result<'a, bool> {
        self.wait_until(time, |machine| {
            let holds = machine.call(by, Vec::new(), &ANY)?;
            let holds = holds.truth();
            holds.ok_or_else(|| Exit::Stop("it waits for what is not known".into()))
        })
    }

    /// What `lock`, `read`, `write` and the ones that only try give.
    /// A `RefCell` that says if someone has it.
    pub fn borrow(&mut self, cell: &Rc<Cell<'a>>, is_write: bool, only_tries: bool) -> Result<'a> {
        let is_written = cell.lock.writer.get().is_some();
        if is_written || is_write && cell.lock.readers.get() > 0 {
            if !only_tries {
                return self.panics(Value::text(match is_write {
                    true => "RefCell already borrowed",
                    false => "RefCell already mutably borrowed",
                }));
            }
            let name = if is_write {
                "BorrowMutError"
            } else {
                "BorrowError"
            };
            let error = Value::structure(Ty::of_std("cell", name), Vec::new());
            return Ok(Value::error(error));
        }
        let place = self.had_by(cell, is_write);
        Ok(if only_tries {
            Value::good(place)
        } else {
            place
        })
    }

    pub fn lock(&mut self, cell: &Rc<Cell<'a>>, is_write: bool, only_tries: bool) -> Result<'a> {
        let me = self.threads.now;
        // One that this same thread has would wait for ever, but maybe it is only that nobody
        // saw it go.
        let is_free = |cell: &Cell, is_mine: bool| {
            let holder = cell.lock.writer.get();
            let is_free = holder.is_none() || is_mine && holder == Some(me);
            is_free && (!is_write || cell.lock.readers.get() == 0 || is_mine)
        };
        if only_tries {
            self.glance()?;
            if !is_free(cell, false) {
                let ty = Ty::of_std("sync", "TryLockError");
                return Ok(Value::error(self.made_of_std(ty, "WouldBlock", Vec::new())));
            }
        } else if !is_free(cell, false) {
            let is_mine = cell.lock.writer.get() == Some(me);
            if !is_mine && self.threads.after().is_none() {
                cell.lock.readers.set(0);
            }
            self.wait_until(None, |_| Ok(is_free(cell, true)))?;
        }
        let place = self.had_by(cell, is_write);
        if !cell.lock.is_poisoned.get() {
            return Ok(Value::good(place));
        }
        let ty = Ty::of_std("sync", "PoisonError");
        let error = Value::structure(ty, vec![("data".into(), place)]);
        Ok(Value::error(match only_tries {
            true => {
                let ty = Ty::of_std("sync", "TryLockError");
                self.made_of_std(ty, "Poisoned", vec![("0".into(), error)])
            }
            false => error,
        }))
    }

    fn had_by(&self, cell: &Rc<Cell<'a>>, is_write: bool) -> Value<'a> {
        match is_write {
            true => cell.lock.writer.set(Some(self.threads.now)),
            false => cell.lock.readers.update(|it| it + 1),
        }
        let guard = Guard {
            cell: cell.clone(),
            is_write,
            is_gone: Flag::new(false),
            is_panicking: self.threads.is_panicking.clone(),
            was_panicking: self.threads.is_panicking.get(),
        };
        let place = Place::Guard(cell.value.clone(), guard);
        Value::Place(Rc::new(place))
    }

    fn made_of_std(&self, ty: Ty, name: &str, fields: super::value::Fields<'a>) -> Value<'a> {
        let made = super::native::made("", name, fields);
        match made {
            Value::Variant(it) => Value::Variant(Rc::new(super::value::Variant {
                ty,
                name: it.name.clone(),
                index: usize::from(name == "WouldBlock"),
                fields: it.fields.clone(),
                gone: super::value::Gone::new(),
            })),
            it => it,
        }
    }

    /// The program would stop there, unless someone catches it.
    pub fn panics(&mut self, with: Value<'a>) -> Result<'a> {
        self.panics_at(with, None)
    }

    fn panics_at(&mut self, with: Value<'a>, at: Option<Value<'a>>) -> Result<'a> {
        if let Some(hook) = self.threads.hook.clone() {
            let ty = Ty::of_std("panic", "PanicHookInfo");
            let fields = vec![
                ("payload".into(), with.clone()),
                ("location".into(), Value::option(at)),
            ];
            let info = Value::structure(ty, fields);
            self.call(&hook, vec![info], &ANY)?;
        }
        self.threads.is_panicking.set(true);
        Err(Exit::Panic(with))
    }

    pub fn panic_function(
        &mut self,
        name: &str,
        given: &[Value<'a>],
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        Ok(Some(match (name, given) {
            ("panic", []) => return self.panics(Value::str("explicit panic")).map(Some),
            ("panic" | "panic_any", [with]) => return self.panics(with.read()).map(Some),
            ("__panic", [with, at @ ..]) => {
                return self.panics_at(with.read(), Some(location(at))).map(Some);
            }
            ("__location", at) => location(at),
            ("resume_unwind", [with]) => {
                self.threads.is_panicking.set(true);
                return Err(Exit::Panic(with.read()));
            }
            ("catch_unwind", [by]) => {
                let depth = self.depth;
                let want = want.arg(0).clone();
                match self.call(by, Vec::new(), &want) {
                    Err(Exit::Panic(with)) => {
                        self.sweep()?;
                        self.depth = depth;
                        self.threads.is_panicking.set(false);
                        Value::error(with)
                    }
                    given => Value::good(given?),
                }
            }
            ("set_hook", [by]) => {
                self.threads.hook = Some(by.read());
                Value::Unit
            }
            ("take_hook", []) => {
                let nothing = Value::Native(Rc::new(vec!["__nothing".to_owned()]));
                self.threads.hook.take().unwrap_or(nothing)
            }
            ("__nothing", _) => Value::Unit,
            _ => return Ok(None),
        }))
    }
}

impl Threads<'_> {
    fn is_ending(&self) -> bool {
        self.all[0].is_done
    }
}

fn location<'a>(at: &[Value<'a>]) -> Value<'a> {
    let names = ["file", "line", "col"].into_iter();
    let fields = names.zip(at).map(|(name, it)| {
        let it = match it.read() {
            Value::Integer(it, _) => Value::Integer(it, Whole::U32),
            it => it,
        };
        (name.to_owned(), it)
    });
    Value::structure(Ty::of_std("panic", "Location"), fields.collect())
}

/// The index that a list doesn't have.
pub fn out_of<'a>(len: usize, index: usize) -> Exit<'a> {
    let text = format!("index out of bounds: the len is {len} but the index is {index}");
    Exit::Panic(Value::text(text))
}

/// The part that a list doesn't have.
pub fn out_of_range<'a>(range: &Range, len: usize) -> Exit<'a> {
    let start = range.start.as_ref().map_or(Some(0), Value::count);
    let end = match &range.end {
        Some(end) => end.count().map(|it| it + usize::from(range.is_closed)),
        None => Some(len),
    };
    let (Some(start), Some(end)) = (start, end) else {
        return Exit::Stop("it goes out of a list".into());
    };
    let text = if start > len {
        format!("range start index {start} out of range for slice of length {len}")
    } else if end > len {
        format!("range end index {end} out of range for slice of length {len}")
    } else {
        format!("slice index starts at {start} but ends at {end}")
    };
    Exit::Panic(Value::text(text))
}

impl Drop for Machine<'_> {
    fn drop(&mut self) {
        self.end_threads();
    }
}
