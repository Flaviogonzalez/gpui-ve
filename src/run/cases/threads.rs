//! Threads, what they share, and what goes wrong in one.

use std::{
    cell::Cell,
    collections::BTreeMap,
    panic::{self, AssertUnwindSafe},
    sync::{
        Arc, Barrier, Condvar, LazyLock, Mutex, Once, OnceLock, RwLock,
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

static COUNT: AtomicUsize = AtomicUsize::new(0);
static NAMES: LazyLock<Mutex<Vec<String>>> = LazyLock::new(|| Mutex::new(vec!["zero".into()]));
static FIRST: Once = Once::new();

thread_local! {
    static HERE: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
}

struct Pool {
    jobs: Option<mpsc::Sender<Box<dyn FnOnce() -> u64 + Send>>>,
    done: mpsc::Receiver<(usize, u64)>,
    workers: Vec<thread::JoinHandle<()>>,
}

impl Pool {
    fn new(count: usize) -> Self {
        let (jobs, next) = mpsc::channel::<Box<dyn FnOnce() -> u64 + Send>>();
        let (say, done) = mpsc::channel();
        let next = Arc::new(Mutex::new(next));
        let workers = (0..count)
            .map(|_| {
                let (next, say) = (next.clone(), say.clone());
                thread::spawn(move || {
                    loop {
                        let job = next.lock().unwrap().recv();
                        let Ok(job) = job else { break };
                        let index = COUNT.fetch_add(1, Ordering::SeqCst);
                        say.send((index, job())).unwrap();
                    }
                })
            })
            .collect();
        Self { jobs: Some(jobs), done, workers }
    }

    fn finish(mut self) -> Vec<u64> {
        drop(self.jobs.take());
        for worker in self.workers.drain(..) {
            worker.join().unwrap();
        }
        let mut all: Vec<_> = self.done.iter().map(|it| it.1).collect();
        all.sort();
        all
    }
}

fn sum(all: &[u64]) -> u64 {
    if all.len() < 3 {
        return all.iter().sum();
    }
    let (left, right) = all.split_at(all.len() / 2);
    thread::scope(|scope| {
        let left = scope.spawn(|| sum(left));
        let right = scope.spawn(|| sum(right));
        left.join().unwrap() + right.join().unwrap()
    })
}

struct Tells(&'static str);

impl Drop for Tells {
    fn drop(&mut self) {
        LOG.lock().unwrap().push(format!("{} {}", self.0, thread::panicking()));
    }
}

static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

thread_local! {
    static MADE: Cell<u32> = const { Cell::new(1) };
    static NAME: String = thread::current().name().unwrap_or("nobody").to_uppercase();
}

#[derive(Default)]
struct Counts {
    all: AtomicU32,
    is_done: AtomicBool,
    names: Mutex<Vec<String>>,
}

fn counts(lines: &mut Vec<String>) {
    let counts = Counts::default();
    thread::scope(|scope| {
        for name in ["one", "two"] {
            let counts = &counts;
            let work = move || {
                MADE.with(|it| it.set(it.get() + 1));
                counts.all.fetch_add(MADE.get(), Ordering::Relaxed);
                counts.names.lock().unwrap().push(NAME.with(|it| it.clone()));
                counts.is_done.store(true, Ordering::Release);
                MADE.take()
            };
            let builder = thread::Builder::new().name(name.into());
            let made = builder.spawn_scoped(scope, work).unwrap().join().unwrap();
            lines.push(format!("{made} {} {}", MADE.get(), MADE.replace(7)));
        }
    });
    lines.push(format!("{:?} {:?}", counts.all, counts.is_done));
    lines.push(format!("{:?}", counts.names.into_inner().unwrap()));
}

/// The ones that wait for each other.
fn together(lines: &mut Vec<String>) {
    let (ask, asked) = mpsc::channel::<(u32, mpsc::Sender<u32>)>();
    let doubles = thread::spawn(move || {
        for (number, back) in asked {
            back.send(number * 2).unwrap();
        }
        "nobody asks"
    });
    for number in 0..3 {
        let (back, answer) = mpsc::channel();
        ask.send((number, back)).unwrap();
        lines.push(answer.recv().unwrap().to_string());
    }
    drop(ask);
    lines.push(doubles.join().unwrap().into());

    let stop = Arc::new(AtomicBool::new(false));
    let told = stop.clone();
    let spins = thread::spawn(move || {
        let mut count = 0u64;
        loop {
            count += 1;
            if told.load(Ordering::Relaxed) {
                break count > 0;
            }
        }
    });
    thread::sleep(Duration::from_millis(5));
    stop.store(true, Ordering::Relaxed);
    lines.push(spins.join().unwrap().to_string());

    let (say, hear) = mpsc::channel();
    for (index, time) in [90, 10, 50].into_iter().enumerate() {
        let say = say.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(time));
            say.send(index).unwrap();
        });
    }
    drop(say);
    lines.push(format!("{:?}", hear.iter().collect::<Vec<_>>()));

    let (say, hear) = mpsc::sync_channel(0);
    let gives = thread::spawn(move || {
        for it in 0..3 {
            say.send(it).unwrap();
        }
        say.send(9).is_err()
    });
    lines.push(format!("{:?}", hear.iter().take(3).collect::<Vec<_>>()));
    drop(hear);
    lines.push(gives.join().unwrap().to_string());

    let count = Arc::new(Mutex::new(0));
    let adds: Vec<_> = (0..4)
        .map(|_| {
            let count = count.clone();
            thread::spawn(move || {
                for _ in 0..50 {
                    let mut it = count.lock().unwrap();
                    let old = *it;
                    thread::yield_now();
                    *it = old + 1;
                }
            })
        })
        .collect();
    adds.into_iter().for_each(|it| it.join().unwrap());
    lines.push(count.lock().unwrap().to_string());

    let parked = thread::spawn(|| {
        thread::park();
        5
    });
    parked.thread().unpark();
    lines.push(parked.join().unwrap().to_string());

    let (door, bell) = (Mutex::new(false), Condvar::new());
    let open = door.lock().unwrap();
    let (open, ended) = bell.wait_timeout(open, Duration::from_millis(3)).unwrap();
    lines.push(format!("{} {}", ended.timed_out(), *open));
    drop(open);
    let ended = thread::scope(|scope| {
        scope.spawn(|| {
            *door.lock().unwrap() = true;
            bell.notify_one();
        });
        *bell.wait_while(door.lock().unwrap(), |open| !*open).unwrap()
    });
    lines.push(ended.to_string());
}

fn parts(all: &[usize]) -> (usize, Vec<usize>, String) {
    (all.len(), all.to_vec(), "all".into())
}

fn wrongs(lines: &mut Vec<String>) {
    let wrong = panic::catch_unwind(|| {
        let _first = Tells("first");
        let _last = Tells("last");
        if LOG.lock().unwrap().is_empty() {
            panic!("with both");
        }
    });
    lines.push(format!("{} {:?}", wrong.is_err(), LOG.lock().unwrap()));
    let size = thread::scope(|scope| {
        let wrong = scope.spawn(|| -> u8 { panic!("inside") }).join().unwrap_err();
        wrong.downcast_ref::<&str>().map(|it| it.len())
    });
    lines.push(format!("{size:?}"));
    let wrong = panic::catch_unwind(|| {
        thread::scope(|scope| {
            scope.spawn(|| panic!("nobody joins it"));
        })
    });
    lines.push(format!("{:?}", wrong.unwrap_err().downcast_ref::<&str>()));
    let all = vec![1, 2, 3];
    for index in [1, 3, 7] {
        let wrong = panic::catch_unwind(|| all[index]);
        lines.push(format!("{:?}", wrong.map_err(|it| it.downcast::<String>().unwrap())));
    }
    let none = all.len() - 3;
    let wrong = panic::catch_unwind(|| all[0] / none).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast_ref::<&str>()));
    let wrong = panic::catch_unwind(|| all[0] % none).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast_ref::<&str>()));
    for (start, end) in [(5, 7), (1, 5), (2, 1)] {
        let wrong = panic::catch_unwind(|| all[start..end].len());
        lines.push(format!("{:?}", wrong.map_err(|it| it.downcast::<String>().unwrap())));
    }
    let wrong = panic::catch_unwind(|| BTreeMap::from([(1, 2)])[&3]).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast_ref::<String>()));
    let mut own = all.clone();
    let wrong = panic::catch_unwind(AssertUnwindSafe(|| own.remove(4)));
    lines.push(format!("{:?} {own:?}", wrong.map_err(|it| it.downcast::<String>().unwrap())));
    let wrong = panic::catch_unwind(|| assert!(all.len() > 3 && all[0] == 1)).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast_ref::<&str>()));
    let wrong = panic::catch_unwind(|| assert_ne!(all[0], 1)).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast_ref::<String>()));
    let wrong = panic::catch_unwind(|| if all.len() == 3 { unreachable!() }).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast_ref::<&str>()));
    let wrong = panic::catch_unwind(|| if all.len() == 3 { todo!("the {}th", all[2]) }).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast_ref::<String>()));
    let again = panic::catch_unwind(|| panic::resume_unwind(Box::new(7i64))).unwrap_err();
    lines.push(format!("{:?}", again.downcast_ref::<i64>()));
    let wrong = panic::catch_unwind(|| {
        assert!(all.is_empty(), "it is not empty");
        parts(&all)
    });
    let (size, own, name) = wrong.unwrap_or_else(|_| Default::default());
    lines.push(format!("{size} {own:?} {name:?}"));
    let once = Once::new();
    let _ = panic::catch_unwind(AssertUnwindSafe(|| once.call_once(|| panic!("the first"))));
    lines.push(format!("{}", once.is_completed()));
    once.call_once_force(|it| lines.push(it.is_poisoned().to_string()));
    lines.push(format!("{}", once.is_completed()));
}

pub fn lines() -> Vec<String> {
    let mut lines = Vec::new();
    panic::set_hook(Box::new(|_| {}));
    let pool = Pool::new(3);
    for it in 1..=6u64 {
        pool.jobs.as_ref().unwrap().send(Box::new(move || it * it)).unwrap();
    }
    lines.push(format!("{:?} {}", pool.finish(), COUNT.load(Ordering::SeqCst)));
    lines.push(sum(&(1..=20).collect::<Vec<_>>()).to_string());

    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let other = Arc::clone(&pair);
    let waits = thread::spawn(move || {
        let (is_open, bell) = &*other;
        let mut open = is_open.lock().unwrap();
        while !*open {
            open = bell.wait(open).unwrap();
        }
        "went in"
    });
    *pair.0.lock().unwrap() = true;
    pair.1.notify_all();
    lines.push(waits.join().unwrap().to_string());

    let barrier = Arc::new(Barrier::new(3));
    let all: Vec<_> = (0..3)
        .map(|_| {
            let barrier = barrier.clone();
            thread::spawn(move || barrier.wait().is_leader())
        })
        .collect();
    lines.push(format!("{}", all.into_iter().filter(|_| true).map(|it| it.join().unwrap()).filter(|it| *it).count()));

    let table = RwLock::new(BTreeMap::new());
    thread::scope(|scope| {
        for id in 0..4u32 {
            let table = &table;
            scope.spawn(move || table.write().unwrap().insert(id, id.pow(2)));
        }
    });
    lines.push(format!("{:?} {}", table.read().unwrap(), table.read().unwrap().len()));
    lines.push(format!("{:?}", table.into_inner().unwrap().into_values().rev().collect::<Vec<_>>()));

    let bad = thread::spawn(|| {
        if COUNT.load(Ordering::SeqCst) > 0 {
            panic!("too many: {}", 7);
        }
        1
    });
    let wrong = bad.join().unwrap_err();
    lines.push(format!("{:?} {:?}", wrong.downcast_ref::<String>(), wrong.downcast_ref::<&str>()));
    let wrong = panic::catch_unwind(|| -> u8 { panic!("only this") }).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast_ref::<&str>()));
    let wrong = panic::catch_unwind(|| panic::panic_any(42u8)).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast::<u8>()));
    let mut seen = 0;
    let wrong = panic::catch_unwind(AssertUnwindSafe(|| {
        seen = 3;
        let all = [1, 2, 3];
        seen += all[seen];
    }));
    lines.push(format!("{} {seen}", wrong.is_err()));
    let wrong = panic::catch_unwind(|| None::<u8>.expect("there is one")).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast_ref::<String>().cloned().or(wrong.downcast_ref::<&str>().map(|it| it.to_string()))));
    let wrong = panic::catch_unwind(|| Err::<u8, _>("no").unwrap()).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast_ref::<String>()));
    let wrong = panic::catch_unwind(|| assert_eq!(1 + 1, 3, "in {}", "sums")).unwrap_err();
    lines.push(format!("{:?}", wrong.downcast_ref::<String>()));

    let poisoned = Arc::new(Mutex::new(5));
    let other = poisoned.clone();
    let _ = thread::spawn(move || {
        let mut it = other.lock().unwrap();
        *it = 6;
        panic!("with it in the hand");
    })
    .join();
    lines.push(format!("{} {}", poisoned.is_poisoned(), poisoned.lock().unwrap_or_else(|it| it.into_inner())));
    poisoned.clear_poison();
    lines.push(format!("{:?}", poisoned.lock().map(|it| *it).ok()));

    let lock = Mutex::new(1);
    let held = lock.lock().unwrap();
    lines.push(format!("{} {}", lock.try_lock().is_err(), *held));
    drop(held);
    lines.push(format!("{:?} {:?}", lock.try_lock().map(|it| *it).ok(), lock));

    NAMES.lock().unwrap().push("one".into());
    for _ in 0..2 {
        FIRST.call_once(|| NAMES.lock().unwrap().push("only once".into()));
    }
    lines.push(format!("{:?} {}", NAMES.lock().unwrap(), FIRST.is_completed()));
    let once = OnceLock::new();
    lines.push(format!("{} {:?} {:?}", once.get_or_init(|| 3), once.set(4), once.get()));

    HERE.with_borrow_mut(|it| it.push(1));
    let there = thread::spawn(|| {
        HERE.with_borrow_mut(|it| it.push(2));
        HERE.with_borrow(Vec::len)
    });
    lines.push(format!("{} {:?}", there.join().unwrap(), HERE.take()));

    let (say, hear) = mpsc::sync_channel(1);
    lines.push(format!("{:?} {:?}", say.try_send(1), say.try_send(2).map_err(|it| it.to_string())));
    lines.push(format!("{:?} {:?}", hear.try_recv(), hear.try_recv()));
    lines.push(format!("{:?}", hear.recv_timeout(Duration::from_millis(1))));
    drop(say);
    lines.push(format!("{:?} {:?}", hear.recv(), hear.try_recv()));
    let (say, hear) = mpsc::channel();
    drop(hear);
    lines.push(format!("{:?}", say.send(8).map_err(|it| it.0)));

    let named = thread::Builder::new().name("worker".into()).spawn(|| thread::current().name().map(str::to_owned));
    lines.push(format!("{:?}", named.unwrap().join().unwrap()));
    let flag = AtomicBool::new(false);
    let many = AtomicU32::new(5);
    lines.push(format!("{:?} {}", flag.compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed), flag.swap(false, Ordering::SeqCst)));
    lines.push(format!("{:?}", flag.compare_exchange(true, false, Ordering::AcqRel, Ordering::Relaxed)));
    lines.push(format!("{} {} {}", many.fetch_max(9, Ordering::SeqCst), many.fetch_xor(1, Ordering::SeqCst), many.load(Ordering::SeqCst)));
    lines.push(format!("{:?} {many:?}", many.try_update(Ordering::SeqCst, Ordering::SeqCst, |it| it.checked_sub(9))));
    counts(&mut lines);
    together(&mut lines);
    wrongs(&mut lines);
    let _ = panic::take_hook();
    lines
}
