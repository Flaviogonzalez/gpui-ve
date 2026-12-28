use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
    future::{self, Future, IntoFuture},
    pin::{Pin, pin},
    rc::Rc,
    sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}},
    task::{Context, Poll, Wake, Waker, ready},
};

type Later<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

struct Count(AtomicUsize);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// It says how many times it was asked too.
fn run<F: Future>(future: F) -> (F::Output, usize) {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    let mut times = 1;
    loop {
        if let Poll::Ready(it) = future.as_mut().poll(&mut cx) {
            return (it, times);
        }
        times += 1;
    }
}

struct Turns(u32);

impl Future for Turns {
    type Output = &'static str;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if self.0 == 0 {
            return Poll::Ready("done");
        }
        self.0 -= 1;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

async fn after<T>(turns: u32, value: T) -> T {
    Turns(turns).await;
    value
}

async fn sum(to: u32) -> u32 {
    let mut all = 0;
    for it in 1..=to {
        all += after(1, it).await;
    }
    all
}

async fn checked(text: &str) -> Result<i32, std::num::ParseIntError> {
    let it: i32 = after(1, text).await.parse()?;
    Ok(it * 2)
}

fn deep(level: u32) -> Later<'static, u32> {
    Box::pin(async move {
        if level == 0 {
            return 1;
        }
        after(1, ()).await;
        deep(level - 1).await + deep(level - 1).await
    })
}

enum Both<A: Future, B: Future> {
    Going(Pin<Box<A>>, Option<A::Output>, Pin<Box<B>>, Option<B::Output>),
    Gone,
}

impl<A: Future, B: Future> Future for Both<A, B>
where
    A::Output: Unpin,
    B::Output: Unpin,
{
    type Output = (A::Output, B::Output);

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let Both::Going(a, first, b, second) = &mut *self else {
            panic!("it already ended");
        };
        if first.is_none() && let Poll::Ready(it) = a.as_mut().poll(cx) {
            *first = Some(it);
        }
        if second.is_none() && let Poll::Ready(it) = b.as_mut().poll(cx) {
            *second = Some(it);
        }
        if first.is_none() || second.is_none() {
            return Poll::Pending;
        }
        let both = (first.take().unwrap(), second.take().unwrap());
        *self = Both::Gone;
        Poll::Ready(both)
    }
}

fn both<A: Future, B: Future>(a: A, b: B) -> Both<A, B> {
    Both::Going(Box::pin(a), None, Box::pin(b), None)
}

struct Channel<T> {
    items: VecDeque<T>,
    waits: Option<Waker>,
    is_closed: bool,
}

struct To<T>(Rc<RefCell<Channel<T>>>);
struct From_<T>(Rc<RefCell<Channel<T>>>);

fn channel<T>() -> (To<T>, From_<T>) {
    let channel = Channel { items: VecDeque::new(), waits: None, is_closed: false };
    let channel = Rc::new(RefCell::new(channel));
    (To(channel.clone()), From_(channel))
}

impl<T> To<T> {
    fn send(&self, it: T) {
        let mut channel = self.0.borrow_mut();
        channel.items.push_back(it);
        if let Some(waker) = channel.waits.take() {
            waker.wake();
        }
    }
}

impl<T> Drop for To<T> {
    fn drop(&mut self) {
        self.0.borrow_mut().is_closed = true;
    }
}

impl<T> From_<T> {
    async fn next(&mut self) -> Option<T> {
        future::poll_fn(|cx| {
            let mut channel = self.0.borrow_mut();
            match channel.items.pop_front() {
                Some(it) => Poll::Ready(Some(it)),
                None if channel.is_closed => Poll::Ready(None),
                None => {
                    channel.waits = Some(cx.waker().clone());
                    Poll::Pending
                }
            }
        })
        .await
    }
}

/// Runs the ones that were woken.
#[derive(Default)]
struct Runs {
    tasks: BTreeMap<usize, Later<'static, ()>>,
    ready: Arc<Mutex<VecDeque<usize>>>,
    last: usize,
}

struct Wakes {
    id: usize,
    ready: Arc<Mutex<VecDeque<usize>>>,
}

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        let mut ready = self.ready.lock().unwrap();
        if !ready.contains(&self.id) {
            ready.push_back(self.id);
        }
    }
}

impl Runs {
    fn spawn(&mut self, future: impl Future<Output = ()> + 'static) {
        self.last += 1;
        self.tasks.insert(self.last, Box::pin(future));
        self.ready.lock().unwrap().push_back(self.last);
    }

    fn run(&mut self) -> Vec<usize> {
        let mut order = Vec::new();
        loop {
            let Some(id) = self.ready.lock().unwrap().pop_front() else { break };
            let Some(task) = self.tasks.get_mut(&id) else { continue };
            order.push(id);
            let waker = Waker::from(Arc::new(Wakes { id, ready: self.ready.clone() }));
            if task.as_mut().poll(&mut Context::from_waker(&waker)).is_ready() {
                self.tasks.remove(&id);
            }
        }
        order
    }
}

struct Says(&'static str, Rc<RefCell<Vec<&'static str>>>);

impl Drop for Says {
    fn drop(&mut self) {
        self.1.borrow_mut().push(self.0);
    }
}

struct Order(u32);

impl IntoFuture for Order {
    type Output = u32;
    type IntoFuture = future::Ready<u32>;

    fn into_future(self) -> Self::IntoFuture {
        future::ready(self.0 + 1)
    }
}

trait Twice: Future + Sized {
    async fn twice(self) -> (Self::Output, Self::Output)
    where
        Self::Output: Clone,
    {
        let it = self.await;
        (it.clone(), it)
    }
}

impl<F: Future> Twice for F {}

struct Mapped<F, G> {
    from: F,
    by: Option<G>,
}

impl<F: Future + Unpin, G: FnOnce(F::Output) -> T + Unpin, T> Future for Mapped<F, G> {
    type Output = T;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let it = ready!(Pin::new(&mut self.from).poll(cx));
        let by = self.by.take().expect("asked after its end");
        Poll::Ready(by(it))
    }
}

fn tried(it: Poll<Result<u8, String>>) -> Poll<Result<u8, String>> {
    let Poll::Ready(it) = it? else { return Poll::Pending };
    Poll::Ready(Ok(it + 1))
}

/// The first that ends, and the other one is let go.
struct Race<A, B>(Option<A>, Option<B>);

impl<A: Future, B: Future<Output = A::Output>> Future for Race<A, B> {
    type Output = (char, A::Output);

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        // Nobody moves what is inside.
        let this = unsafe { self.get_unchecked_mut() };
        if let Some(a) = this.0.as_mut() {
            if let Poll::Ready(it) = unsafe { Pin::new_unchecked(a) }.poll(cx) {
                this.1 = None;
                return Poll::Ready(('a', it));
            }
        }
        let b = unsafe { Pin::new_unchecked(&mut this.1) };
        match b.as_pin_mut().map(|it| it.poll(cx)) {
            Some(Poll::Ready(it)) => {
                this.0.take();
                Poll::Ready(('b', it))
            }
            _ => Poll::Pending,
        }
    }
}

struct All<T> {
    left: Vec<Option<Later<'static, T>>>,
    had: Vec<Option<T>>,
}

impl<T: Unpin> Future for All<T> {
    type Output = Vec<T>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Vec<T>> {
        let this = &mut *self;
        for (slot, had) in this.left.iter_mut().zip(&mut this.had) {
            if let Some(it) = slot
                && let Poll::Ready(it) = it.as_mut().poll(cx)
            {
                *had = Some(it);
                *slot = None;
            }
        }
        match self.left.iter().all(Option::is_none) {
            true => Poll::Ready(self.had.iter_mut().filter_map(Option::take).collect()),
            false => Poll::Pending,
        }
    }
}

fn all<T>(from: impl IntoIterator<Item = Later<'static, T>>) -> All<T> {
    let left: Vec<_> = from.into_iter().map(Some).collect();
    let had = left.iter().map(|_| None).collect();
    All { left, had }
}

/// One at a time.
struct Lock<T> {
    value: RefCell<T>,
    is_taken: Cell<bool>,
}

struct Guard<'a, T>(&'a Lock<T>);

impl<T> Lock<T> {
    async fn lock(&self) -> Guard<'_, T> {
        while self.is_taken.replace(true) {
            Turns(1).await;
        }
        Guard(self)
    }
}

impl<T> Drop for Guard<'_, T> {
    fn drop(&mut self) {
        self.0.is_taken.set(false);
    }
}

trait Steps {
    fn next(&mut self) -> impl Future<Output = Option<u32>>;

    async fn total(&mut self) -> u32 {
        let mut all = 0;
        while let Some(it) = self.next().await {
            all += it;
        }
        all
    }
}

struct Down(u32);

impl Steps for Down {
    async fn next(&mut self) -> Option<u32> {
        Turns(self.0 % 2).await;
        self.0 = self.0.checked_sub(1)?;
        Some(self.0)
    }
}

const TABLE: std::task::RawWakerVTable = std::task::RawWakerVTable::new(
    |data| std::task::RawWaker::new(data, &TABLE),
    |_| {},
    |_| {},
    |_| {},
);

fn more() -> Vec<String> {
    let mut lines = Vec::new();
    let log = Rc::new(RefCell::new(Vec::new()));
    let says = |it| Says(it, log.clone());
    let raced = run(async {
        let slow = async { let _it = says("slow"); Turns(5).await; 1 };
        let fast = async { let _it = says("fast"); Turns(2).await; 2 };
        let first = Race(Some(slow), Some(fast)).await;
        log.borrow_mut().push("raced");
        let second = Race(Some(after(1, 3)), Some(after(1, 4))).await;
        (first, second)
    });
    lines.push(format!("{raced:?} {:?}", log.borrow()));

    let squares = (1..4u32).map(|it| Box::pin(async move { after(4 - it, it * it).await }) as Later<u32>);
    lines.push(format!("{:?}", run(all(squares))));

    let lock = Rc::new(Lock { value: RefCell::new(Vec::new()), is_taken: Cell::new(false) });
    let writers = ["x", "y"].map(|name| {
        let lock = lock.clone();
        Box::pin(async move {
            for it in 0..2 {
                let guard = lock.lock().await;
                guard.0.value.borrow_mut().push(format!("{name}{it}<"));
                Turns(2).await;
                guard.0.value.borrow_mut().push(format!(">{name}{it}"));
            }
        }) as Later<()>
    });
    let turns = run(all(writers)).1;
    lines.push(format!("{turns} {}", lock.value.borrow().join(" ")));
    lines.push(format!("{:?} {}", run(Down(5).total()), Rc::strong_count(&lock)));

    let waker = unsafe { Waker::from_raw(std::task::RawWaker::new(std::ptr::null(), &TABLE)) };
    let mut cx = Context::from_waker(&waker);
    let mut future = Box::pin(after(1, "raw"));
    let first = future.as_mut().poll(&mut cx);
    waker.wake_by_ref();
    lines.push(format!("{first:?} {:?}", future.as_mut().poll(&mut cx)));

    // Nothing happens until someone asks.
    let asked = Cell::new(0);
    let lazy = async { asked.set(asked.get() + 1); asked.get() };
    let before = asked.get();
    lines.push(format!("{before} {:?} {}", run(lazy), asked.get()));
    let mut place = pin!(Turns(1));
    let one = place.as_mut().poll(&mut cx).is_ready();
    place.set(Turns(0));
    lines.push(format!("{one} {} {}", place.as_mut().poll(&mut cx).is_ready(), place.0));
    let nested = run(async {
        let mut grid = vec![vec![0; 3]; 2];
        for (row, line) in grid.iter_mut().enumerate() {
            for (column, it) in line.iter_mut().enumerate() {
                *it = after(1, row * 3).await + column;
            }
        }
        grid[after(1, 1).await][0] += after(1, 100).await;
        let picked = Down { 0: after(1, 8).await }.0 as usize..after(1, 11).await;
        let has = grid[0][1] == 1 && after(1, false).await || after(1, true).await;
        (grid, picked, has)
    });
    lines.push(format!("{nested:?}"));
    lines
}

pub fn lines() -> Vec<String> {
    let mut lines = more();
    lines.push(format!("{:?}", run(async { 5 })));
    lines.push(format!("{:?} {:?}", run(Turns(3)), run(after(2, 'x'))));
    lines.push(format!("{:?} {:?}", run(sum(4)), run(deep(3))));
    lines.push(format!("{:?} {:?}", run(checked("21")), run(checked("no"))));
    lines.push(format!("{:?}", run(both(sum(3), after(1, "b")))));

    // Nothing is done twice when it goes on.
    let log = RefCell::new(Vec::new());
    let say = |it: u32| {
        log.borrow_mut().push(it);
        it
    };
    let all = run(async {
        let one = say(1) + after(1, say(2)).await * say(3) + after(1, say(4)).await;
        let list = [say(5), after(2, say(6)).await, say(7)];
        let pair = (say(8), { let it = say(9); after(1, ()).await; it + say(10) });
        let text = format!("{}-{}-{}", say(11), after(1, say(12)).await, say(13));
        let mut to = Vec::new();
        to.push(after(1, say(14)).await);
        to.extend([after(1, say(15)).await, say(16)]);
        (one, list, pair, text, to)
    });
    lines.push(format!("{all:?}"));
    lines.push(format!("{:?}", log.borrow()));

    let flow = run(async {
        let mut seen = Vec::new();
        let mut left = 3;
        while after(1, left).await > 0 {
            left -= 1;
            if left == 1 { continue; }
            seen.push(after(1, left).await);
        }
        let found = 'out: loop {
            for it in [3, 5, 8, 9] {
                let mut it = it;
                it += 1;
                after(1, ()).await;
                if it % 2 == 1 { break 'out after(1, it).await; }
                seen.push(it);
            }
        };
        let name = match after(1, found).await {
            it if it > 100 => "big",
            9 => { let mut it = "ni"; after(1, ()).await; it = if after(1, true).await { "nine" } else { it }; it }
            _ => "other",
        };
        let maybe = if let Some(it) = Some(4) && after(1, it).await == 4 { after(1, it + 1).await } else { 0 };
        let Some(last) = after(1, seen.last().copied()).await else { return (seen, found, name, maybe, 0) };
        (seen, found, name, maybe, last)
    });
    lines.push(format!("{flow:?}"));

    let (to, mut from) = channel();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let mut runs = Runs::default();
    let hears = heard.clone();
    runs.spawn(async move {
        while let Some(it) = from.next().await {
            hears.borrow_mut().push(it);
        }
        hears.borrow_mut().push("end".to_owned());
    });
    let to = Rc::new(to);
    for name in ["a", "b"] {
        let to = to.clone();
        runs.spawn(async move {
            for it in 0..2 {
                to.send(format!("{name}{it}"));
                Turns(1).await;
            }
        });
    }
    drop(to);
    let order = runs.run();
    lines.push(format!("{:?} {order:?} {}", heard.borrow(), runs.tasks.len()));

    let gone = Rc::new(RefCell::new(Vec::new()));
    let says = |it| Says(it, gone.clone());
    {
        let mut half = Box::pin(async {
            let _one = says("one");
            let _two = says("two");
            {
                let _in = says("in");
                Turns(1).await;
            }
            let _three = says("three");
            Turns(5).await;
            gone.borrow_mut().push("never");
        });
        let mut cx = Context::from_waker(Waker::noop());
        let first = half.as_mut().poll(&mut cx).is_pending();
        gone.borrow_mut().push("asked");
        let second = half.as_mut().poll(&mut cx).is_pending();
        gone.borrow_mut().push("let go");
        lines.push(format!("{first} {second}"));
    }
    lines.push(format!("{:?}", gone.borrow()));

    let count = Arc::new(Count(AtomicUsize::new(0)));
    let waker: Waker = count.clone().into();
    let other = waker.clone();
    let strong = Arc::strong_count(&count);
    other.wake_by_ref();
    let same = waker.will_wake(&other);
    waker.wake();
    let mut cx = Context::from_waker(&other);
    let _ = pin!(Turns(1)).poll(&mut cx);
    lines.push(format!("{} {strong} {same} {}", count.0.load(Ordering::SeqCst), Arc::strong_count(&count)));

    let twice = run(async { after(1, vec![1]).await.len() }.twice());
    lines.push(format!("{twice:?} {:?}", run(async { Order(4).await + 1 })));
    let mapped = Mapped { from: Turns(2), by: Some(|it: &str| it.len()) };
    lines.push(format!("{:?}", run(mapped)));
    let boxed: Vec<Later<u8>> = vec![Box::pin(future::ready(1)), Box::pin(async { 2 }), Box::pin(after(1, 3))];
    lines.push(format!("{:?}", run(async {
        let mut all = Vec::new();
        for it in boxed { all.push(it.await.wrapping_sub(2)); }
        all
    })));
    let mut slot = Some(Box::pin(after(1, 7u8)));
    let mut cx = Context::from_waker(Waker::noop());
    let mut polls = 0;
    while let Some(it) = &mut slot {
        polls += 1;
        if it.as_mut().poll(&mut cx).is_ready() { slot = None; }
    }
    lines.push(format!("{polls} {:?}", pin!(future::pending::<u8>()).poll(&mut cx)));
    let add = async |a: u32, b: u32| after(a, b).await + a;
    lines.push(format!("{:?}", run(async { add(1, 2).await * add(2, 3).await })));
    lines.push(format!("{:?} {:?} {:?}", tried(Poll::Ready(Ok(1))), tried(Poll::Ready(Err("e".into()))), tried(Poll::Pending)));
    lines.push(format!("{:?} {:?}", Poll::Ready(2).map(|it| it * 2), Poll::Ready(Ok::<_, String>(3)).map_ok(|it| it + 1)));
    let result: Result<u8, String> = run(async {
        let it = async { Err::<u8, _>("inside") }.await.unwrap_or(1);
        let other: u8 = after(1, Ok::<u8, &str>(it + 1)).await?;
        after(1, Err::<(), _>("out")).await?;
        Ok(other)
    }).0;
    lines.push(format!("{result:?}"));
    lines
}
