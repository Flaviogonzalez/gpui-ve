use std::{
    borrow::Cow,
    cell::{Cell, LazyCell, OnceCell, RefCell},
    collections::HashMap,
    rc::{Rc, Weak},
    sync::{Arc, LazyLock, Mutex, OnceLock, RwLock, atomic::{AtomicBool, AtomicUsize, Ordering}, mpsc},
    thread,
};

static COUNT: AtomicUsize = AtomicUsize::new(0);
static TABLE: LazyLock<Vec<u32>> = LazyLock::new(|| (1..4).map(|it| it * it).collect());
static ONCE: OnceLock<String> = OnceLock::new();
thread_local! { static HERE: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) }; static N: Cell<u8> = Cell::new(3); }

#[derive(Debug)]
struct Tree { name: &'static str, parent: RefCell<Weak<Tree>>, kids: RefCell<Vec<Rc<Tree>>> }
impl Tree { fn new(name: &'static str) -> Rc<Self> { Rc::new(Self { name, parent: RefCell::new(Weak::new()), kids: RefCell::default() }) } }
fn add(to: &Rc<Tree>, kid: Rc<Tree>) { *kid.parent.borrow_mut() = Rc::downgrade(to); to.kids.borrow_mut().push(kid); }
struct Memo { seen: RefCell<HashMap<u64, u64>>, calls: Cell<u32> }
impl Memo { fn fib(&self, n: u64) -> u64 { if n < 2 { return n; } if let Some(it) = self.seen.borrow().get(&n) { return *it; } self.calls.set(self.calls.get() + 1); let it = self.fib(n - 1) + self.fib(n - 2); self.seen.borrow_mut().insert(n, it); it } }
fn tidy(text: &str) -> Cow<'_, str> { if text.contains(' ') { Cow::Owned(text.replace(' ', "_")) } else { Cow::Borrowed(text) } }

pub fn lines() -> Vec<String> {
    let shared = Rc::new(RefCell::new(vec![1])); let twin = Rc::clone(&shared); let third = shared.clone();
    twin.borrow_mut().push(2); third.borrow_mut().push(3);
    let counts = (Rc::strong_count(&shared), Rc::ptr_eq(&shared, &twin)); drop(third); let less = Rc::strong_count(&shared);
    let deep = shared.borrow().clone(); shared.borrow_mut().clear();
    let cell = Cell::new(5); let old = cell.replace(6); cell.set(cell.get() * 2); let was = cell.take();
    let root = Tree::new("root"); add(&root, Tree::new("a")); add(&root, Tree::new("b"));
    let parent = root.kids.borrow()[1].parent.borrow().upgrade().map(|it| it.name);
    let memo = Memo { seen: RefCell::default(), calls: Cell::new(0) }; let fib = memo.fib(30);
    COUNT.fetch_add(2, Ordering::SeqCst); let before = COUNT.fetch_add(3, Ordering::Relaxed);
    ONCE.get_or_init(|| "first".into()); ONCE.get_or_init(|| "second".into());
    HERE.with(|it| it.borrow_mut().push(4)); HERE.with_borrow_mut(|it| it.push(5)); N.set(N.get() + 1);
    let total = Arc::new(Mutex::new(0));
    let threads: Vec<_> = (1..=4).map(|it| { let total = Arc::clone(&total); thread::spawn(move || { *total.lock().unwrap() += it; it * 10 }) }).collect();
    let made: Vec<i32> = threads.into_iter().map(|it| it.join().unwrap()).collect();
    let (tx, rx) = mpsc::channel(); let tx2 = tx.clone(); thread::spawn(move || { for it in 0..3 { tx.send(it).unwrap(); } }).join().unwrap(); tx2.send(9).unwrap(); drop(tx2);
    let got: Vec<i32> = rx.iter().collect();
    let mut data = [1, 2, 3, 4]; thread::scope(|s| { for part in data.chunks_mut(2) { s.spawn(move || part[0] = 0); } });
    let lock = RwLock::new(String::from("a")); lock.write().unwrap().push('b');
    let lazy = LazyCell::new(|| 40 + 2); let once = OnceCell::new(); let set = (once.set(1).is_ok(), once.set(2).is_err());
    let mut own = Rc::new(3); *Rc::make_mut(&mut own) += 1; let inner = Rc::try_unwrap(own).unwrap();
    let flag = AtomicBool::new(false); let swapped = flag.swap(true, Ordering::SeqCst);
    let weak = { let gone = Rc::new(1); Rc::downgrade(&gone) };
    vec![
        format!("{counts:?} {less} {deep:?} {:?}", twin.borrow()),
        format!("{old} {was} {}", cell.get()),
        format!("{:?} {}", parent, root.kids.borrow().iter().map(|it| it.name).collect::<String>()),
        format!("{fib} {}", memo.calls.get()),
        format!("{before} {} {:?} {:?}", COUNT.load(Ordering::SeqCst), *TABLE, ONCE.get()),
        format!("{:?} {}", HERE.with(|it| it.borrow().clone()), N.get()),
        format!("{} {made:?} {got:?} {data:?}", *total.lock().unwrap()),
        format!("{} {} {:?} {:?}", lock.read().unwrap(), *lazy, set, once.get()),
        format!("{inner} {swapped} {} {}", flag.load(Ordering::SeqCst), weak.upgrade().is_none()),
        format!("{} {} {}", tidy("a b"), tidy("ab"), matches!(tidy("ab"), Cow::Borrowed(_))),
    ]
}
