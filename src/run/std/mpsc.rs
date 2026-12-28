use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    error::Error,
    fmt,
    rc::Rc,
    time::Duration,
};

struct Queue<T> {
    all: RefCell<VecDeque<T>>,
    /// How many can be there before who sends has to wait.
    room: Option<usize>,
    senders: Cell<usize>,
    is_heard: Cell<bool>,
    /// Someone is waiting for one.
    is_asked: Cell<bool>,
    sent: Cell<usize>,
    taken: Cell<usize>,
}

pub struct Sender<T> {
    queue: Rc<Queue<T>>,
}

pub struct SyncSender<T> {
    queue: Rc<Queue<T>>,
}

pub struct Receiver<T> {
    queue: Rc<Queue<T>>,
}

pub struct Iter<'a, T> {
    from: &'a Receiver<T>,
}

pub struct TryIter<'a, T> {
    from: &'a Receiver<T>,
}

pub struct IntoIter<T> {
    from: Receiver<T>,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub struct SendError<T>(pub T);

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum TrySendError<T> {
    Full(T),
    Disconnected(T),
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub struct RecvError;

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum TryRecvError {
    Empty,
    Disconnected,
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum RecvTimeoutError {
    Timeout,
    Disconnected,
}

fn queue<T>(room: Option<usize>) -> Rc<Queue<T>> {
    Rc::new(Queue {
        all: RefCell::new(VecDeque::new()),
        room,
        senders: Cell::new(1),
        is_heard: Cell::new(true),
        is_asked: Cell::new(false),
        sent: Cell::new(0),
        taken: Cell::new(0),
    })
}

pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
    let queue: Rc<Queue<T>> = queue(None);
    let sender = Sender {
        queue: queue.clone(),
    };
    (sender, Receiver { queue })
}

pub fn sync_channel<T>(room: usize) -> (SyncSender<T>, Receiver<T>) {
    let queue: Rc<Queue<T>> = queue(Some(room));
    let sender = SyncSender {
        queue: queue.clone(),
    };
    (sender, Receiver { queue })
}

impl<T> Queue<T> {
    fn put(&self, it: T) {
        self.all.borrow_mut().push_back(it);
        self.sent.set(self.sent.get() + 1);
    }

    fn has_room(&self) -> bool {
        let count = self.all.borrow().len();
        match self.room {
            None => true,
            Some(0) => self.is_asked.get() && count == 0,
            Some(room) => count < room,
        }
    }

    fn take(&self) -> Option<T> {
        let it = self.all.borrow_mut().pop_front();
        if it.is_some() {
            self.taken.set(self.taken.get() + 1);
        }
        it
    }

    fn is_ready(&self) -> bool {
        !self.all.borrow().is_empty() || self.senders.get() == 0
    }
}

impl<T> Sender<T> {
    pub fn send(&self, it: T) -> Result<(), SendError<T>> {
        if !self.queue.is_heard.get() {
            return Err(SendError(it));
        }
        self.queue.put(it);
        Ok(())
    }
}

impl<T> SyncSender<T> {
    pub fn send(&self, it: T) -> Result<(), SendError<T>> {
        let queue = &self.queue;
        if queue.room == Some(0) {
            // It is only given from hand to hand.
            if !queue.is_heard.get() {
                return Err(SendError(it));
            }
            queue.put(it);
            let mine = queue.sent.get();
            __wait(|| queue.taken.get() >= mine || !queue.is_heard.get());
            if queue.taken.get() < mine {
                return Err(SendError(queue.all.borrow_mut().pop_front().unwrap()));
            }
            return Ok(());
        }
        __wait(|| queue.has_room() || !queue.is_heard.get());
        if !queue.is_heard.get() {
            return Err(SendError(it));
        }
        queue.put(it);
        Ok(())
    }

    pub fn try_send(&self, it: T) -> Result<(), TrySendError<T>> {
        __glance();
        if !self.queue.is_heard.get() {
            return Err(TrySendError::Disconnected(it));
        }
        if !self.queue.has_room() {
            return Err(TrySendError::Full(it));
        }
        self.queue.put(it);
        Ok(())
    }
}

impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        self.queue.senders.set(self.queue.senders.get() + 1);
        Self {
            queue: self.queue.clone(),
        }
    }
}

impl<T> Clone for SyncSender<T> {
    fn clone(&self) -> Self {
        self.queue.senders.set(self.queue.senders.get() + 1);
        Self {
            queue: self.queue.clone(),
        }
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        self.queue.senders.set(self.queue.senders.get() - 1);
    }
}

impl<T> Drop for SyncSender<T> {
    fn drop(&mut self) {
        self.queue.senders.set(self.queue.senders.get() - 1);
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        self.queue.is_heard.set(false);
        if self.queue.room != Some(0) {
            self.queue.all.borrow_mut().clear();
        }
    }
}

impl<T> Receiver<T> {
    pub fn recv(&self) -> Result<T, RecvError> {
        self.queue.is_asked.set(true);
        __wait(|| self.queue.is_ready());
        self.queue.is_asked.set(false);
        self.queue.take().ok_or(RecvError)
    }

    pub fn try_recv(&self) -> Result<T, TryRecvError> {
        __glance();
        match self.queue.take() {
            Some(it) => Ok(it),
            None if self.queue.senders.get() == 0 => Err(TryRecvError::Disconnected),
            None => Err(TryRecvError::Empty),
        }
    }

    pub fn recv_timeout(&self, time: Duration) -> Result<T, RecvTimeoutError> {
        self.queue.is_asked.set(true);
        let is_ready = __wait_for(time, || self.queue.is_ready());
        self.queue.is_asked.set(false);
        match self.queue.take() {
            Some(it) => Ok(it),
            None if is_ready => Err(RecvTimeoutError::Disconnected),
            None => Err(RecvTimeoutError::Timeout),
        }
    }

    pub fn iter(&self) -> Iter<'_, T> {
        Iter { from: self }
    }

    pub fn try_iter(&self) -> TryIter<'_, T> {
        TryIter { from: self }
    }
}

impl<T> Iterator for Iter<'_, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.from.recv().ok()
    }
}

impl<T> Iterator for TryIter<'_, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.from.try_recv().ok()
    }
}

impl<T> Iterator for IntoIter<T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.from.recv().ok()
    }
}

impl<T> IntoIterator for Receiver<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    fn into_iter(self) -> IntoIter<T> {
        IntoIter { from: self }
    }
}

macro_rules! says {
    ($($type:ident $name:literal)+) => {
        $(
            impl<T> fmt::Debug for $type<T> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct($name).finish_non_exhaustive()
                }
            }
        )+
    };
}

says! { Sender "Sender" SyncSender "SyncSender" Receiver "Receiver" SendError "SendError" }

impl<T> fmt::Debug for TrySendError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TrySendError::Full(_) => "TrySendError::Full(..)",
            TrySendError::Disconnected(_) => "TrySendError::Disconnected(..)",
        })
    }
}

impl<T> fmt::Display for SendError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("sending on a closed channel")
    }
}

impl<T> fmt::Display for TrySendError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TrySendError::Full(_) => "sending on a full channel",
            TrySendError::Disconnected(_) => "sending on a closed channel",
        })
    }
}

impl fmt::Display for RecvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("receiving on a closed channel")
    }
}

impl fmt::Display for TryRecvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TryRecvError::Empty => "receiving on an empty channel",
            TryRecvError::Disconnected => "receiving on a closed channel",
        })
    }
}

impl fmt::Display for RecvTimeoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            RecvTimeoutError::Timeout => "timed out waiting on channel",
            RecvTimeoutError::Disconnected => "channel is empty and sending half is closed",
        })
    }
}

impl<T> Error for SendError<T> {}
impl<T> Error for TrySendError<T> {}
impl Error for RecvError {}
impl Error for TryRecvError {}
impl Error for RecvTimeoutError {}
