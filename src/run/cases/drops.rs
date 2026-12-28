//! When each thing is let go, and in which order.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    mem::{self, ManuallyDrop},
    ops::{Deref, DerefMut},
    rc::{Rc, Weak},
};

type Log = Rc<RefCell<Vec<String>>>;

struct Noisy {
    name: &'static str,
    log: Log,
}

impl Noisy {
    fn new(name: &'static str, log: &Log) -> Self {
        Self { name, log: log.clone() }
    }

    fn say(&self) -> usize {
        self.log.borrow_mut().push(format!("say {}", self.name));
        self.name.len()
    }

    fn end(self) {
        self.log.borrow_mut().push(format!("end {}", self.name));
    }

    fn same(self) -> Self {
        self
    }
}

impl Drop for Noisy {
    fn drop(&mut self) {
        self.log.borrow_mut().push(format!("-{}", self.name));
    }
}

fn told(run: impl FnOnce(&Log)) -> String {
    let log = Log::default();
    run(&log);
    log.borrow().join(" ")
}

trait Named {
    fn named(&self) -> &'static str;
}

impl Named for Noisy {
    fn named(&self) -> &'static str {
        self.name
    }
}

struct Two {
    first: Noisy,
    second: Noisy,
}

struct Outer {
    log: Log,
    inside: Noisy,
}

impl Drop for Outer {
    fn drop(&mut self) {
        self.log.borrow_mut().push(format!("outer of {}", self.inside.name));
    }
}

fn early(log: &Log, fails: bool) -> Result<u8, String> {
    let _a = Noisy::new("a", log);
    if fails {
        let _b = Noisy::new("b", log);
        Err("bad")?;
    }
    let _c = Noisy::new("c", log);
    Ok(1)
}

fn takes(_it: Noisy, log: &Log) {
    log.borrow_mut().push("in".into());
}

fn looks(it: &Noisy) -> &'static str {
    it.name
}

/// What is lent goes back when it is let go.
struct Pool {
    free: RefCell<Vec<u8>>,
    lent: Cell<usize>,
}

struct Lease {
    pool: Rc<Pool>,
    item: Option<u8>,
}

impl Pool {
    fn new(count: u8) -> Rc<Self> {
        let free = RefCell::new((0..count).rev().collect());
        Rc::new(Self { free, lent: Cell::new(0) })
    }

    fn take(self: &Rc<Self>) -> Option<Lease> {
        let item = self.free.borrow_mut().pop()?;
        self.lent.set(self.lent.get() + 1);
        Some(Lease { pool: Rc::clone(self), item: Some(item) })
    }
}

impl Deref for Lease {
    type Target = u8;
    fn deref(&self) -> &u8 {
        self.item.as_ref().unwrap()
    }
}

impl DerefMut for Lease {
    fn deref_mut(&mut self) -> &mut u8 {
        self.item.as_mut().unwrap()
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(item) = self.item.take() {
            self.pool.free.borrow_mut().push(item);
        }
        self.pool.lent.set(self.pool.lent.get() - 1);
    }
}

struct Node {
    name: &'static str,
    up: Weak<Node>,
    down: RefCell<Vec<Rc<Node>>>,
}

fn grown() -> Rc<Node> {
    Rc::new_cyclic(|me| {
        let kid = Node { name: "kid", up: me.clone(), down: RefCell::default() };
        Node { name: "root", up: Weak::new(), down: RefCell::new(vec![Rc::new(kid)]) }
    })
}

fn held(it: &Rc<Node>) -> usize {
    Rc::strong_count(it)
}

fn kept(it: Rc<Node>) -> usize {
    Rc::strong_count(&it)
}

pub fn lines() -> Vec<String> {
    let mut lines = vec![
        told(|log| {
            let _a = Noisy::new("a", log);
            let _b = Noisy::new("b", log);
            log.borrow_mut().push("body".into());
        }),
        told(|log| {
            let _ = Noisy::new("now", log);
            Noisy::new("also", log);
            let _later = Noisy::new("later", log);
            log.borrow_mut().push("body".into());
        }),
        told(|log| {
            let a = Noisy::new("a", log);
            drop(a);
            let a = Noisy::new("again", log);
            let b = a;
            log.borrow_mut().push("moved".into());
            b.end();
            log.borrow_mut().push("after".into());
        }),
        told(|log| {
            let _it = Noisy::new("one", log);
            let _it = Noisy::new("two", log);
            log.borrow_mut().push("shadowed".into());
        }),
        told(|log| {
            let mut it = Noisy::new("old", log);
            it = Noisy::new("new", log);
            log.borrow_mut().push(it.name.into());
        }),
        told(|log| drop(Two { second: Noisy::new("2", log), first: Noisy::new("1", log) })),
        told(|log| {
            let inside = Noisy::new("in", log);
            let _outer = Outer { log: log.clone(), inside };
        }),
        told(|log| {
            let shown = format!("{:?} {:?}", early(log, true), early(log, false));
            log.borrow_mut().push(shown);
        }),
        told(|log| {
            for name in ["x", "y", "z"] {
                let _it = Noisy::new(name, log);
                if name == "x" {
                    continue;
                }
                log.borrow_mut().push("turn".into());
                if name == "y" {
                    break;
                }
            }
            log.borrow_mut().push("end".into());
        }),
        told(|log| {
            let mut all = vec![Noisy::new("a", log), Noisy::new("b", log), Noisy::new("c", log)];
            let b = all.remove(1);
            log.borrow_mut().push("removed".into());
            all.push(b);
            all.truncate(2);
            log.borrow_mut().push("truncated".into());
            all.clear();
            log.borrow_mut().push("cleared".into());
        }),
        told(|log| {
            takes(Noisy::new("given", log), log);
            let a = Noisy::new("a", log);
            log.borrow_mut().push(looks(&a).into());
            takes(a.same(), log);
            log.borrow_mut().push("end".into());
        }),
        told(|log| {
            let size = Noisy::new("four", log).say();
            log.borrow_mut().push(size.to_string());
        }),
        told(|log| {
            let mut a = Some(Noisy::new("a", log));
            let taken = a.take();
            log.borrow_mut().push(format!("{} {}", a.is_none(), taken.is_some()));
            a = taken;
            a.replace(Noisy::new("b", log));
            log.borrow_mut().push("replaced".into());
        }),
        told(|log| {
            let mut a = Noisy::new("a", log);
            let old = mem::replace(&mut a, Noisy::new("b", log));
            log.borrow_mut().push(old.name.into());
        }),
        told(|log| {
            let a = Noisy::new("caught", log);
            let run = move || a.say();
            let size = run();
            log.borrow_mut().push(size.to_string());
            drop(run);
            log.borrow_mut().push("end".into());
        }),
        told(|log| {
            let shared = Rc::new(Noisy::new("shared", log));
            let other = shared.clone();
            drop(shared);
            log.borrow_mut().push(format!("still {}", Rc::strong_count(&other)));
            drop(other);
            log.borrow_mut().push("end".into());
        }),
        told(|log| {
            let mut all = BTreeMap::new();
            all.insert(2, Noisy::new("two", log));
            all.insert(1, Noisy::new("one", log));
            all.insert(2, Noisy::new("dos", log));
            log.borrow_mut().push("end".into());
        }),
        told(|log| {
            let _kept = ManuallyDrop::new(Noisy::new("kept", log));
            mem::forget(Noisy::new("forgotten", log));
            log.borrow_mut().push("end".into());
        }),
        told(|log| {
            let all: Vec<_> = ["a", "b"].iter().map(|it| Noisy::new(it, log)).collect();
            let first = all.first().map(|it| it.name);
            for it in all {
                log.borrow_mut().push(format!("for {}", it.name));
            }
            log.borrow_mut().push(format!("{first:?}"));
        }),
        told(|log| {
            let by = 3;
            let add = move |it: i32| it + by;
            let twice = move |it| add(add(it));
            let thrice = move |it| add(twice(it));
            let pair = (1, "one");
            let (a, b) = (pair, pair);
            log.borrow_mut().push(format!("{} {} {a:?} {b:?}", twice(1), thrice(1)));
        }),
        told(|log| {
            let mut all: Vec<_> = ["a", "b", "c", "d"].map(|it| Noisy::new(it, log)).into();
            all.retain(|it| it.name != "b");
            log.borrow_mut().push("kept".into());
            for it in all.drain(..2) {
                log.borrow_mut().push(format!("out {}", it.name));
            }
            log.borrow_mut().push(all.len().to_string());
            while let Some(it) = all.pop() {
                log.borrow_mut().push(format!("pop {}", it.name));
            }
            log.borrow_mut().push("end".into());
        }),
        told(|log| {
            let boxed: Vec<Box<dyn Named>> =
                vec![Box::new(Noisy::new("a", log)), Box::new(Noisy::new("b", log))];
            let names: Vec<_> = boxed.iter().map(|it| it.named()).collect();
            log.borrow_mut().push(names.join("+"));
            drop(boxed);
            log.borrow_mut().push("end".into());
        }),
        told(|log| {
            let found = loop {
                let it = Noisy::new("it", log);
                if it.name.len() == 2 {
                    break it;
                }
            };
            log.borrow_mut().push("found".into());
            let Two { first, .. } = Two { first: found, second: Noisy::new("other", log) };
            log.borrow_mut().push(first.name.into());
        }),
        told(|log| {
            let two = Two { first: Noisy::new("1", log), second: Noisy::new("2", log) };
            let second = two.second;
            log.borrow_mut().push("split".into());
            drop(two.first);
            log.borrow_mut().push(second.name.into());
        }),
        told(|log| {
            let pair = (Noisy::new("l", log), Noisy::new("r", log));
            let (left, right) = pair;
            drop(right);
            log.borrow_mut().push(left.name.into());
        }),
        told(|log| {
            let given = Some(Noisy::new("some", log));
            if let Some(it) = given {
                log.borrow_mut().push(it.name.into());
            }
            log.borrow_mut().push("after".into());
        }),
        told(|log| {
            let it = Noisy::new("once", log);
            let run = move || drop(it);
            log.borrow_mut().push("before".into());
            run();
            log.borrow_mut().push("after".into());
        }),
        told(|log| {
            let one = Noisy::new("cond", log);
            let two = if one.name.len() > 3 { one } else { Noisy::new("else", log) };
            let all = [two];
            log.borrow_mut().push(all[0].name.into());
            let kept: Vec<_> = all.into_iter().filter(|it| it.name == "no").collect();
            log.borrow_mut().push(kept.len().to_string());
        }),
        told(|log| {
            let cell = RefCell::new(Some(Noisy::new("cell", log)));
            cell.borrow_mut().take();
            log.borrow_mut().push("taken".into());
            *cell.borrow_mut() = Some(Noisy::new("next", log));
            cell.replace(None);
            log.borrow_mut().push("replaced".into());
        }),
        told(|log| match Noisy::new("matched", log) {
            it if it.name.is_empty() => {}
            it => log.borrow_mut().push(it.name.to_uppercase()),
        }),
    ];

    let pool = Pool::new(3);
    let mut a = pool.take().unwrap();
    let b = pool.take().unwrap();
    *a += 10;
    lines.push(format!("{} {} {} {:?}", *a, *b, pool.lent.get(), pool.free.borrow()));
    drop(a);
    {
        let _c = pool.take();
        let _d = pool.take();
        lines.push(format!("{} {:?}", pool.lent.get(), pool.take().is_none()));
    }
    lines.push(format!("{} {:?} {}", pool.lent.get(), pool.free.borrow(), Rc::strong_count(&pool)));

    struct Panel {
        data: Rc<u8>,
        more: Rc<u8>,
    }
    struct Seen<'a> {
        data: &'a Rc<u8>,
    }
    let panel = Panel { data: Rc::new(1), more: Rc::new(2) };
    let seen = Seen { data: &panel.data };
    let looked = seen.data;
    lines.push(format!("{} {}", Rc::strong_count(looked), Rc::strong_count(seen.data)));
    let data = panel.data;
    let more = vec![panel.more];
    lines.push(format!("{} {} {:?}", Rc::strong_count(&data), Rc::strong_count(&more[0]), Rc::try_unwrap(data)));

    lines.push(told(|log| {
        let a = Noisy::new("a", log);
        let looks = || a.name;
        log.borrow_mut().push(looks().into());
        let _b = Noisy::new("b", log);
    }));
    lines.push(told(|log| {
        let a = Noisy::new("a", log);
        let _b = Noisy::new("b", log);
        let takes = || a.end();
        takes();
        log.borrow_mut().push("after".into());
    }));

    let root = grown();
    let kid = root.down.borrow()[0].clone();
    let up = kid.up.upgrade().map(|it| (it.name, Rc::strong_count(&it)));
    lines.push(format!("{up:?} {} {}", Rc::strong_count(&root), Rc::weak_count(&root)));
    lines.push(format!("{} {} {}", held(&root), kept(root.clone()), held(&kid)));
    let counts: Vec<_> = root.down.borrow().iter().map(Rc::strong_count).collect();
    drop(root);
    lines.push(format!("{counts:?} {} {}", kid.up.upgrade().is_none(), Rc::strong_count(&kid)));
    let same = kid;
    lines.push(format!("{} {:?}", Rc::strong_count(&same), Rc::try_unwrap(same).map(|it| it.name).ok()));
    lines
}
