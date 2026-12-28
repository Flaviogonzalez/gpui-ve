use std::{
    any::Any,
    cell::{Cell, RefCell},
    fmt, io, panic,
    rc::Rc,
    time::Duration,
};

pub type Result<T> = std::result::Result<T, Box<dyn Any + Send>>;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ThreadId(u64);

#[derive(Clone)]
pub struct Thread {
    id: ThreadId,
    name: Option<String>,
    /// Someone said that it can go on.
    can_go: Rc<Cell<bool>>,
}

pub struct JoinHandle<T> {
    left: Rc<RefCell<Option<Result<T>>>>,
    is_done: Rc<Cell<bool>>,
    thread: Thread,
}

pub struct ScopedJoinHandle<T> {
    inner: JoinHandle<T>,
}

#[derive(Debug, Default)]
pub struct Builder {
    name: Option<String>,
    stack_size: Option<usize>,
}

pub struct Scope {
    running: Cell<usize>,
    /// Where each one leaves what it gives, until someone takes it.
    left: RefCell<Vec<Rc<RefCell<Option<Result<()>>>>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessError;

impl Thread {
    /// The runner makes the first one with it too.
    fn new(id: u64, name: Option<String>) -> Self {
        Self {
            id: ThreadId(id),
            name,
            can_go: Rc::new(Cell::new(false)),
        }
    }

    pub fn id(&self) -> ThreadId {
        self.id
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn unpark(&self) {
        self.can_go.set(true);
    }
}

impl fmt::Debug for Thread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Thread")
            .field("id", &self.id())
            .field("name", &self.name())
            .finish_non_exhaustive()
    }
}

impl Builder {
    pub fn new() -> Self {
        Self {
            name: None,
            stack_size: None,
        }
    }

    pub fn name(mut self, name: String) -> Self {
        self.name = Some(name);
        self
    }

    pub fn stack_size(mut self, size: usize) -> Self {
        self.stack_size = Some(size);
        self
    }

    pub fn spawn<F, T>(self, run: F) -> io::Result<JoinHandle<T>> {
        self.start(run, || {})
    }

    /// `after` is for when what it gives is already there.
    fn start<F, G, T>(self, run: F, after: G) -> io::Result<JoinHandle<T>> {
        let thread = Thread::new(__next_thread(), self.name);
        let left = Rc::new(RefCell::new(None));
        let is_done = Rc::new(Cell::new(false));
        let (gives, says) = (left.clone(), is_done.clone());
        __start(thread.clone(), move || {
            let given = panic::catch_unwind(run);
            *gives.borrow_mut() = Some(given);
            says.set(true);
            after();
        });
        Ok(JoinHandle {
            left,
            is_done,
            thread,
        })
    }

    pub fn spawn_scoped<F, T>(self, scope: &Scope, run: F) -> io::Result<ScopedJoinHandle<T>> {
        scope.running.set(scope.running.get() + 1);
        let inner = self.start(run, || {
            scope.running.set(scope.running.get() - 1);
        })?;
        scope.left.borrow_mut().push(inner.left.clone());
        Ok(ScopedJoinHandle { inner })
    }
}

impl<T> JoinHandle<T> {
    pub fn join(self) -> Result<T> {
        __wait(|| self.is_done.get());
        self.left.take().unwrap()
    }

    pub fn is_finished(&self) -> bool {
        __glance();
        self.is_done.get()
    }

    pub fn thread(&self) -> &Thread {
        &self.thread
    }
}

impl<T> ScopedJoinHandle<T> {
    pub fn join(self) -> Result<T> {
        self.inner.join()
    }

    pub fn is_finished(&self) -> bool {
        self.inner.is_finished()
    }

    pub fn thread(&self) -> &Thread {
        &self.inner.thread
    }
}

impl<T> fmt::Debug for JoinHandle<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JoinHandle").finish_non_exhaustive()
    }
}

impl Scope {
    pub fn spawn<F, T>(&self, run: F) -> ScopedJoinHandle<T> {
        Builder::new().spawn_scoped(self, run).unwrap()
    }
}

impl fmt::Display for AccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("already destroyed")
    }
}

pub fn spawn<F, T>(run: F) -> JoinHandle<T> {
    Builder::new().spawn(run).unwrap()
}

pub fn scope<F, T>(run: F) -> T {
    let scope = Scope {
        running: Cell::new(0),
        left: RefCell::new(Vec::new()),
    };
    let given = panic::catch_unwind(|| run(&scope));
    __wait(|| scope.running.get() == 0);
    // Nobody joined it.
    let is_wrong = |it: &Rc<RefCell<Option<Result<()>>>>| matches!(&*it.borrow(), Some(Err(_)));
    match given {
        Err(it) => panic::resume_unwind(it),
        Ok(_) if scope.left.borrow().iter().any(is_wrong) => panic!("a scoped thread panicked"),
        Ok(it) => it,
    }
}

pub fn current() -> Thread {
    __this_thread()
}

pub fn park() {
    let this = __this_thread();
    __wait(|| this.can_go.get());
    this.can_go.set(false);
}

pub fn park_timeout(time: Duration) {
    let this = __this_thread();
    __wait_for(time, || this.can_go.get());
    this.can_go.set(false);
}

pub fn sleep(time: Duration) {
    __wait_for(time, || false);
}

pub fn yield_now() {
    __yield();
}

pub fn panicking() -> bool {
    __is_panicking()
}
