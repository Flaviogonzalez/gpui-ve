use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    error::Error,
    fmt, panic,
    time::Duration,
};

pub type LockResult<T> = Result<T, PoisonError<T>>;
pub type TryLockResult<T> = Result<T, TryLockError<T>>;

/// The locks are of the runner, and these are what they say.
pub struct PoisonError<T> {
    data: T,
}

pub enum TryLockError<T> {
    Poisoned(PoisonError<T>),
    WouldBlock,
}

#[derive(Default)]
pub struct Condvar {
    waiting: RefCell<VecDeque<usize>>,
    last: Cell<usize>,
}

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub struct WaitTimeoutResult(bool);

pub struct Barrier {
    size: usize,
    count: Cell<usize>,
    /// How many times it opened.
    turn: Cell<usize>,
}

pub struct BarrierWaitResult(bool);

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    New,
    Running,
    Poisoned,
    Done,
}

pub struct Once {
    state: Cell<State>,
}

#[derive(Debug)]
pub struct OnceState {
    poisoned: bool,
}

impl<T> PoisonError<T> {
    pub fn new(data: T) -> Self {
        Self { data }
    }

    pub fn into_inner(self) -> T {
        self.data
    }

    pub fn get_ref(&self) -> &T {
        &self.data
    }

    pub fn get_mut(&mut self) -> &mut T {
        &mut self.data
    }
}

impl<T> fmt::Debug for PoisonError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PoisonError").finish_non_exhaustive()
    }
}

impl<T> fmt::Display for PoisonError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("poisoned lock: another task failed inside")
    }
}

impl<T> Error for PoisonError<T> {}

impl<T> fmt::Debug for TryLockError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TryLockError::Poisoned(_) => "Poisoned(..)",
            TryLockError::WouldBlock => "WouldBlock",
        })
    }
}

impl<T> fmt::Display for TryLockError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TryLockError::Poisoned(_) => "poisoned lock: another task failed inside",
            TryLockError::WouldBlock => "try_lock failed because the operation would block",
        })
    }
}

impl<T> Error for TryLockError<T> {}

impl Condvar {
    pub const fn new() -> Self {
        Self {
            waiting: RefCell::new(VecDeque::new()),
            last: Cell::new(0),
        }
    }

    fn enter(&self) -> usize {
        self.last.set(self.last.get() + 1);
        self.waiting.borrow_mut().push_back(self.last.get());
        self.last.get()
    }

    pub fn wait<T>(&self, guard: T) -> LockResult<T> {
        let id = self.enter();
        let lock = __unlock(guard);
        __wait(|| !self.waiting.borrow().contains(&id));
        lock.lock()
    }

    pub fn wait_while<T, F>(&self, mut guard: T, mut condition: F) -> LockResult<T> {
        while condition(&mut *guard) {
            guard = self.wait(guard)?;
        }
        Ok(guard)
    }

    pub fn wait_timeout<T>(&self, guard: T, time: Duration) -> LockResult<(T, WaitTimeoutResult)> {
        let id = self.enter();
        let lock = __unlock(guard);
        let is_told = __wait_for(time, || !self.waiting.borrow().contains(&id));
        self.waiting.borrow_mut().retain(|it| *it != id);
        match lock.lock() {
            Ok(guard) => Ok((guard, WaitTimeoutResult(!is_told))),
            Err(it) => Err(PoisonError::new((
                it.into_inner(),
                WaitTimeoutResult(!is_told),
            ))),
        }
    }

    pub fn wait_timeout_while<T, F>(
        &self,
        mut guard: T,
        time: Duration,
        mut condition: F,
    ) -> LockResult<(T, WaitTimeoutResult)> {
        let end = __clock() + time;
        while condition(&mut *guard) {
            let now = __clock();
            if now >= end {
                return Ok((guard, WaitTimeoutResult(true)));
            }
            guard = self.wait_timeout(guard, end - now)?.0;
        }
        Ok((guard, WaitTimeoutResult(false)))
    }

    pub fn notify_one(&self) {
        self.waiting.borrow_mut().pop_front();
    }

    pub fn notify_all(&self) {
        self.waiting.borrow_mut().clear();
    }
}

impl fmt::Debug for Condvar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Condvar").finish_non_exhaustive()
    }
}

impl WaitTimeoutResult {
    pub fn timed_out(&self) -> bool {
        self.0
    }
}

impl Barrier {
    pub const fn new(size: usize) -> Self {
        Self {
            size,
            count: Cell::new(0),
            turn: Cell::new(0),
        }
    }

    pub fn wait(&self) -> BarrierWaitResult {
        let turn = self.turn.get();
        self.count.set(self.count.get() + 1);
        if self.count.get() >= self.size {
            self.count.set(0);
            self.turn.set(turn + 1);
            return BarrierWaitResult(true);
        }
        __wait(|| self.turn.get() != turn);
        BarrierWaitResult(false)
    }
}

impl fmt::Debug for Barrier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Barrier").finish_non_exhaustive()
    }
}

impl BarrierWaitResult {
    pub fn is_leader(&self) -> bool {
        self.0
    }
}

impl fmt::Debug for BarrierWaitResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BarrierWaitResult")
            .field("is_leader", &self.is_leader())
            .finish()
    }
}

impl Once {
    pub const fn new() -> Self {
        Self {
            state: Cell::new(State::New),
        }
    }

    pub fn call_once<F>(&self, run: F) {
        if self.state.get() == State::Poisoned {
            panic!("Once instance has previously been poisoned");
        }
        self.call_once_force(|_| run());
    }

    pub fn call_once_force<F>(&self, run: F) {
        __wait(|| self.state.get() != State::Running);
        if self.state.get() == State::Done {
            return;
        }
        let poisoned = self.state.replace(State::Running) == State::Poisoned;
        match panic::catch_unwind(|| run(&OnceState { poisoned })) {
            Ok(_) => self.state.set(State::Done),
            Err(it) => {
                self.state.set(State::Poisoned);
                panic::resume_unwind(it);
            }
        }
    }

    pub fn is_completed(&self) -> bool {
        self.state.get() == State::Done
    }

    pub fn wait(&self) {
        __wait(|| self.state.get() == State::Done);
    }
}

impl fmt::Debug for Once {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Once").finish_non_exhaustive()
    }
}

impl OnceState {
    pub fn is_poisoned(&self) -> bool {
        self.poisoned
    }
}
