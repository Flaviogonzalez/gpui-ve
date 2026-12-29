use std::any::Any;
use std::cell::{Cell, LazyCell, OnceCell, Ref, RefCell, RefMut};
use std::mem::{self, DropGuard, ManuallyDrop, MaybeUninit};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::rc::{Rc, Weak};
use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicPtr, AtomicU8, AtomicU32, Ordering, compiler_fence, fence,
};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, RwLock, TryLockError, Weak as ArcWeak};

fn t_cell_get_set() -> Vec<String> {
    let cell = Cell::new(5);
    let mut out = vec![format!("{}", cell.get())];
    cell.set(-3);
    out.push(format!("{}", cell.get()));
    out.push(format!("{}", cell.replace(0)));
    out.push(format!("{}", cell.take()));
    out.push(format!("{}", Cell::new(()).into_inner() == ()));
    let nan = Cell::new(f32::NAN);
    out.push(format!("{}", nan.get().is_nan()));
    out
}

fn t_cell_swap_update() -> Vec<String> {
    let a = Cell::new(1);
    let b = Cell::new(9);
    a.swap(&b);
    a.update(|n| n + 4);
    let mut owned = Cell::new(2);
    *owned.get_mut() = 8;
    vec![
        format!("{} {}", a.get(), b.get()),
        format!("{}", owned.get()),
        format!("{}", owned.into_inner()),
        format!("{}", Cell::new(true).get()),
    ]
}

fn t_cell_from_mut() -> Vec<String> {
    let mut n = 4;
    let seen;
    {
        let cell = Cell::from_mut(&mut n);
        cell.set(11);
        seen = cell.get();
    }
    let mut pair = (1, 2);
    {
        let cell = Cell::from_mut(&mut pair);
        cell.update(|(x, y)| (x + y, y));
    }
    vec![
        format!("{seen}"),
        format!("{n}"),
        format!("{pair:?}"),
        format!("{}", ptr::eq(Cell::new(1).as_ptr(), Cell::new(1).as_ptr())),
    ]
}

fn t_cell_slices() -> Vec<String> {
    let mut data = [1, 2, 3];
    {
        let slice_cell = Cell::from_mut(&mut data[..]);
        let cells = slice_cell.as_slice_of_cells();
        cells[0].set(7);
        cells[2].update(|n| n * 2);
    }
    let arr = Cell::new([4, 5, 6]);
    arr.as_array_of_cells()[1].set(8);
    let as_ref: &[Cell<i32>; 3] = arr.as_ref();
    let as_slice: &[Cell<i32>] = arr.as_ref();
    vec![
        format!("{data:?}"),
        format!("{:?}", arr.get()),
        format!("{}", as_ref[1].get()),
        format!("{}", as_slice.len()),
        format!("{}", Cell::new([0; 0]).as_array_of_cells().len()),
    ]
}

fn t_cell_traits() -> Vec<String> {
    let a = Cell::from(3);
    let b = a.clone();
    let d: Cell<i32> = Default::default();
    vec![
        format!("{:?}", a),
        format!("{}", a == b),
        format!("{}", Cell::new(1) < Cell::new(2)),
        format!("{}", d.get()),
        format!("{}", Cell::new(-1).cmp(&Cell::new(0)) as i32),
        format!("{}", Cell::new(()).get() == ()),
    ]
}

fn t_refcell_borrow() -> Vec<String> {
    let cell = RefCell::new(String::new());
    let mut out = vec![format!("{:?}", *cell.borrow())];
    cell.borrow_mut().push_str("λ");
    out.push(format!("{}", *cell.borrow()));
    {
        let _hold = cell.borrow();
        out.push(format!("{}", cell.try_borrow().is_ok()));
        out.push(cell.try_borrow_mut().unwrap_err().to_string());
    }
    {
        let _hold = cell.borrow_mut();
        out.push(cell.try_borrow().unwrap_err().to_string());
        out.push(format!("{:?}", cell));
    }
    out.push(format!("{}", cell.try_borrow_mut().is_ok()));
    out
}

fn t_refcell_replace() -> Vec<String> {
    let a = RefCell::new(5);
    let b = RefCell::new(1);
    let old = a.replace(6);
    let prev = a.replace_with(|n| *n + 1);
    a.swap(&b);
    let taken = a.take();
    let mut owned = RefCell::new(vec![1]);
    owned.get_mut().push(2);
    vec![
        format!("{old} {prev}"),
        format!("{} {}", a.borrow(), b.borrow()),
        format!("{taken}"),
        format!("{:?}", owned.into_inner()),
        format!("{}", RefCell::new(0).as_ptr() == RefCell::new(0).as_ptr()),
    ]
}

fn t_refcell_traits() -> Vec<String> {
    let a = RefCell::from(2);
    let b = a.clone();
    let d: RefCell<i32> = Default::default();
    vec![
        format!("{:?}", a),
        format!("{}", a == b),
        format!("{}", RefCell::new(1) < RefCell::new(3)),
        format!("{}", *d.borrow()),
        format!("{}", RefCell::new("café").borrow().len()),
    ]
}

fn t_refmut_map() -> Vec<String> {
    let cell = RefCell::new((1, vec![9, 8, 7, 6]));
    {
        let mut mapped = RefMut::map(cell.borrow_mut(), |t| &mut t.0);
        *mapped += 4;
    }
    {
        let (mut left, mut right) =
            RefMut::map_split(RefMut::map(cell.borrow_mut(), |t| t.1.as_mut_slice()), |s| {
                s.split_at_mut(2)
            });
        left[0] = 0;
        right[1] = 1;
    }
    vec![
        format!("{}", cell.borrow().0),
        format!("{:?}", cell.borrow().1),
        format!("{}", RefMut::map(cell.borrow_mut(), |t| &mut t.0).eq(&5)),
        format!("{:?}", *cell.borrow_mut()),
    ]
}

fn t_oncecell() -> Vec<String> {
    let cell = OnceCell::new();
    let mut out = vec![format!("{:?}", cell.get())];
    out.push(format!("{:?}", cell.set(3)));
    out.push(format!("{:?}", cell.set(4)));
    out.push(format!("{:?}", cell.get()));
    out.push(format!("{}", cell.get_or_init(|| 9)));
    let mut owned = OnceCell::from(8);
    *owned.get_mut().unwrap() += 1;
    out.push(format!("{:?}", owned.take()));
    out.push(format!("{:?}", owned.get()));
    out.push(format!("{:?}", OnceCell::<i32>::new().into_inner()));
    out
}

fn t_oncecell_traits() -> Vec<String> {
    let empty: OnceCell<i32> = Default::default();
    let filled = OnceCell::from(2);
    let cloned = filled.clone();
    vec![
        format!("{:?}", empty),
        format!("{:?}", filled),
        format!("{}", filled == cloned),
        format!("{}", empty == OnceCell::new()),
        format!("{}", filled.get() == cloned.get()),
    ]
}

fn t_lazycell() -> Vec<String> {
    let lazy = LazyCell::new(|| String::from("ab"));
    let mut out = vec![format!("{:?}", LazyCell::get(&lazy))];
    out.push(format!("{}", LazyCell::force(&lazy)));
    out.push(format!("{:?}", LazyCell::get(&lazy).map(String::as_str)));
    let mut owned = LazyCell::new(|| 10);
    *LazyCell::force_mut(&mut owned) += 5;
    out.push(format!("{}", *owned));
    *LazyCell::get_mut(&mut owned).unwrap() += 1;
    out.push(format!("{}", *owned));
    out.push(format!("{}", LazyCell::<i32>::get(&LazyCell::new(|| 1)).is_none()));
    out
}

fn t_rc_share() -> Vec<String> {
    let a = Rc::new(3);
    let b = Rc::clone(&a);
    let w = Rc::downgrade(&a);
    let mut out = vec![
        format!("{} {}", Rc::strong_count(&a), Rc::weak_count(&a)),
        format!("{}", Rc::ptr_eq(&a, &b)),
        format!("{}", w.upgrade().as_deref() == Some(&3)),
    ];
    drop(b);
    out.push(format!("{}", Rc::strong_count(&a)));
    out.push(format!("{}", Rc::ptr_eq(&a, &Rc::new(3))));
    out.push(format!("{:?}", a));
    out
}

fn t_rc_unique() -> Vec<String> {
    let mut a = Rc::new(1);
    *Rc::get_mut(&mut a).unwrap() = 4;
    let b = Rc::clone(&a);
    Rc::make_mut(&mut a);
    *Rc::get_mut(&mut a).unwrap() = 9;
    vec![
        format!("{} {}", *a, *b),
        format!("{:?}", Rc::try_unwrap(Rc::new(2))),
        format!("{:?}", Rc::try_unwrap(Rc::clone(&b))),
        format!("{:?}", Rc::into_inner(Rc::new(5))),
        format!("{:?}", Rc::into_inner(Rc::clone(&b))),
        format!("{}", Rc::unwrap_or_clone(Rc::new(String::from("x")))),
        format!("{}", Rc::unwrap_or_clone(b)),
    ]
}

fn t_rc_from() -> Vec<String> {
    let from_t: Rc<i32> = Rc::from(6);
    let from_str: Rc<str> = Rc::from("café");
    let from_slice: Rc<[i32]> = Rc::from(&[1, 2, 3][..]);
    let from_vec: Rc<[i32]> = Rc::from(vec![4, 5]);
    let from_box: Rc<i32> = Rc::from(Box::new(7));
    let from_arr: Rc<[i32]> = Rc::from([8, 9]);
    let collected: Rc<[i32]> = (0..0).collect();
    let d: Rc<i32> = Default::default();
    let ds: Rc<str> = Default::default();
    vec![
        format!("{from_t} {from_str} {from_box} {d}"),
        format!("{from_slice:?} {from_vec:?} {from_arr:?}"),
        format!("{} {}", collected.len(), ds.len()),
        format!("{}", Rc::<[i32]>::from(&mut [1][..])[0]),
    ]
}

fn t_weak_rc() -> Vec<String> {
    let empty: Weak<i32> = Weak::new();
    let rc = Rc::new(4);
    let w = Rc::downgrade(&rc);
    let w2 = w.clone();
    let mut out = vec![
        format!("{} {}", empty.strong_count(), empty.weak_count()),
        format!("{}", empty.upgrade().is_none()),
        format!("{}", Weak::ptr_eq(&w, &w2)),
        format!("{} {}", w.strong_count(), w.weak_count()),
    ];
    drop(rc);
    out.push(format!("{}", w.upgrade().is_none()));
    out.push(format!("{}", w.strong_count()));
    out
}

fn t_arc_share() -> Vec<String> {
    let a = Arc::new(3);
    let b = Arc::clone(&a);
    let w = Arc::downgrade(&a);
    vec![
        format!("{} {}", Arc::strong_count(&a), Arc::weak_count(&a)),
        format!("{}", Arc::ptr_eq(&a, &b)),
        format!("{}", w.upgrade().as_deref() == Some(&3)),
        format!("{:?}", a),
        format!("{}", Arc::as_ptr(&a) == Arc::as_ptr(&b)),
    ]
}

fn t_mem_move() -> Vec<String> {
    let mut a = 1;
    let mut b = 2;
    mem::swap(&mut a, &mut b);
    let old = mem::replace(&mut a, 9);
    let taken = mem::take(&mut b);
    let dropped = {
        let v = String::from("z");
        mem::drop(v);
        1
    };
    mem::forget(String::from("keep"));
    vec![
        format!("{a} {b}"),
        format!("{old} {taken}"),
        format!("{dropped}"),
        format!("{}", mem::take(&mut String::from("ab")).len()),
    ]
}

fn t_mem_layout() -> Vec<String> {
    let arr = [1u8, 2, 3];
    vec![
        format!("{} {}", mem::size_of::<u8>(), mem::size_of::<()>()),
        format!("{}", mem::size_of::<[u8; 3]>()),
        format!("{} {}", mem::align_of::<u8>(), mem::align_of::<u32>()),
        format!("{} {}", mem::size_of_val(&arr), mem::align_of_val(&arr)),
        format!("{} {}", mem::needs_drop::<u8>(), mem::needs_drop::<String>()),
        format!(
            "{} {}",
            mem::discriminant(&Some(1)) == mem::discriminant(&Some(9)),
            mem::discriminant(&Some(1)) == mem::discriminant(&None::<i32>)
        ),
    ]
}

fn t_maybe_uninit() -> Vec<String> {
    let mut slot = MaybeUninit::<i32>::uninit();
    let written = *slot.write(-2);
    let mut ready = MaybeUninit::new(5);
    let again = *ready.write(6);
    let zeroed = MaybeUninit::<u8>::zeroed();
    vec![
        format!("{written}"),
        format!("{again}"),
        format!("{}", ptr::eq(slot.as_ptr(), slot.as_mut_ptr())),
        format!("{}", ptr::eq(zeroed.as_ptr(), zeroed.as_ptr())),
    ]
}

fn t_maybe_uninit_slice() -> Vec<String> {
    let mut copy_buf = [MaybeUninit::<u8>::uninit(); 3];
    let copied = copy_buf.write_copy_of_slice(&[1, 2, 3]);
    let mut clone_buf = [MaybeUninit::<String>::uninit(), MaybeUninit::uninit()];
    let cloned = clone_buf.write_clone_of_slice(&[String::from("a"), String::from("λ")]);
    let empty: [MaybeUninit<u8>; 0] = [];
    let mut empty_mut = empty;
    vec![
        format!("{copied:?}"),
        format!("{cloned:?}"),
        format!("{}", empty_mut.write_copy_of_slice(&[]).len()),
        format!("{}", copy_buf.len()),
    ]
}

fn t_drop_guard() -> Vec<String> {
    let log = Cell::new(0);
    {
        let mut guard = DropGuard::new(3, |v| log.set(v));
        *guard += 1;
    }
    let kept = DropGuard::dismiss(DropGuard::new(8, |_| log.set(99)));
    vec![
        format!("{}", log.get()),
        format!("{kept}"),
        format!("{}", {
            let g = DropGuard::new(String::from("x"), |_| {});
            g.len()
        }),
    ]
}

fn t_atomic_arith() -> Vec<String> {
    let n = AtomicU32::from(10);
    let s = AtomicI32::new(-2);
    vec![
        format!("{}", n.load(Ordering::SeqCst)),
        format!("{}", n.fetch_add(5, Ordering::Relaxed)),
        format!("{}", n.fetch_sub(3, Ordering::Acquire)),
        format!("{}", n.swap(1, Ordering::SeqCst)),
        format!("{}", s.fetch_add(-4, Ordering::SeqCst)),
        format!("{}", s.load(Ordering::SeqCst)),
        format!("{}", AtomicU8::new(255).fetch_add(1, Ordering::SeqCst)),
    ]
}

fn t_atomic_bits() -> Vec<String> {
    let n = AtomicU32::new(0b1100);
    vec![
        format!("{}", n.fetch_and(0b1010, Ordering::SeqCst)),
        format!("{}", n.fetch_or(0b0001, Ordering::SeqCst)),
        format!("{}", n.fetch_xor(0b0011, Ordering::SeqCst)),
        format!("{}", n.fetch_nand(0b1111, Ordering::SeqCst)),
        format!("{}", n.fetch_max(3, Ordering::SeqCst)),
        format!("{}", n.fetch_min(0, Ordering::SeqCst)),
        format!("{}", n.load(Ordering::SeqCst)),
        format!("{} {}", AtomicI32::new(-5).fetch_max(-1, Ordering::SeqCst), AtomicI32::new(-5).fetch_min(-9, Ordering::SeqCst)),
    ]
}

fn t_atomic_cas() -> Vec<String> {
    let n = AtomicU32::new(4);
    let cas = n.compare_exchange(4, 7, Ordering::SeqCst, Ordering::SeqCst);
    let fail = n.compare_exchange(4, 1, Ordering::SeqCst, Ordering::SeqCst);
    let mut cur = n.load(Ordering::SeqCst);
    let weak = loop {
        match n.compare_exchange_weak(cur, cur + 1, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(v) => break v,
            Err(v) => cur = v,
        }
    };
    let updated = n.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |x| Some(x + 2));
    let skipped = n.try_update(Ordering::SeqCst, Ordering::SeqCst, |_| None);
    let prev = n.update(Ordering::SeqCst, Ordering::SeqCst, |x| x * 2);
    vec![
        format!("{cas:?}"),
        format!("{fail:?}"),
        format!("{weak}"),
        format!("{updated:?}"),
        format!("{skipped:?}"),
        format!("{prev}"),
        format!("{}", n.load(Ordering::SeqCst)),
    ]
}

fn t_atomic_bool() -> Vec<String> {
    let b = AtomicBool::from(true);
    vec![
        format!("{}", b.load(Ordering::SeqCst)),
        format!("{}", b.fetch_and(false, Ordering::SeqCst)),
        format!("{}", b.fetch_or(true, Ordering::SeqCst)),
        format!("{}", b.fetch_xor(true, Ordering::SeqCst)),
        format!("{}", b.fetch_nand(true, Ordering::SeqCst)),
        format!("{}", b.fetch_not(Ordering::SeqCst)),
        format!("{}", b.swap(false, Ordering::SeqCst)),
        format!("{:?}", AtomicBool::new(false).compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)),
    ]
}

fn t_atomic_mut() -> Vec<String> {
    let mut n = AtomicU32::new(3);
    *n.get_mut() = 8;
    let inner = n.into_inner();
    let mut raw = 4u32;
    {
        let atom = AtomicU32::from_mut(&mut raw);
        atom.store(9, Ordering::SeqCst);
    }
    let mut atoms = [AtomicU32::new(1), AtomicU32::new(2)];
    AtomicU32::get_mut_slice(&mut atoms)[0] = 7;
    let mut nums = [5u32, 6];
    AtomicU32::from_mut_slice(&mut nums)[1].fetch_add(1, Ordering::SeqCst);
    let d: AtomicU32 = Default::default();
    vec![
        format!("{inner}"),
        format!("{raw}"),
        format!("{} {}", atoms[0].load(Ordering::SeqCst), atoms[1].load(Ordering::SeqCst)),
        format!("{nums:?}"),
        format!("{}", d.load(Ordering::SeqCst)),
        format!("{:?}", AtomicU32::new(2)),
    ]
}

fn t_atomic_ptr() -> Vec<String> {
    let mut data = [10, 20, 30];
    let atom = AtomicPtr::new(&mut data[0]);
    let first = atom.load(Ordering::SeqCst);
    atom.store(&mut data[1], Ordering::SeqCst);
    let swapped = atom.swap(&mut data[2], Ordering::SeqCst);
    let added = atom.fetch_ptr_add(0, Ordering::SeqCst);
    let back = {
        atom.store((&mut data[1] as *mut i32).wrapping_add(1), Ordering::SeqCst);
        atom.fetch_ptr_sub(1, Ordering::SeqCst)
    };
    let bytes = AtomicPtr::<u8>::new(ptr::null_mut());
    let d: AtomicPtr<i32> = Default::default();
    vec![
        format!("{}", ptr::eq(first, &data[0])),
        format!("{}", ptr::eq(swapped, &data[1])),
        format!("{}", ptr::eq(added, &data[2])),
        format!("{}", ptr::eq(back, data.as_ptr().wrapping_add(2))),
        format!("{}", bytes.load(Ordering::SeqCst).is_null()),
        format!("{}", d.load(Ordering::SeqCst).is_null()),
        format!("{:?}", atom.compare_exchange(&mut data[1], &mut data[0], Ordering::SeqCst, Ordering::SeqCst).is_ok()),
    ]
}

fn t_atomic_fence() -> Vec<String> {
    fence(Ordering::SeqCst);
    fence(Ordering::Acquire);
    compiler_fence(Ordering::Release);
    compiler_fence(Ordering::AcqRel);
    let n = AtomicU32::new(1);
    n.store(2, Ordering::Release);
    vec![
        format!("{:?}", Ordering::Relaxed),
        format!("{:?}", Ordering::Acquire),
        format!("{:?}", Ordering::Release),
        format!("{:?}", Ordering::AcqRel),
        format!("{:?}", Ordering::SeqCst),
        format!("{}", n.load(Ordering::Acquire)),
        format!("{}", Ordering::SeqCst == Ordering::SeqCst),
    ]
}

fn t_mutex_lock() -> Vec<String> {
    let m = Mutex::new(1);
    {
        let mut g = m.lock().unwrap();
        *g += 2;
    }
    let blocked = {
        let _g = m.lock().unwrap();
        matches!(m.try_lock(), Err(TryLockError::WouldBlock))
    };
    let mut owned = Mutex::from(4);
    *owned.get_mut().unwrap() += 1;
    let d: Mutex<i32> = Default::default();
    vec![
        format!("{}", *m.lock().unwrap()),
        format!("{blocked}"),
        format!("{:?}", m),
        format!("{}", *owned.lock().unwrap()),
        format!("{}", *d.lock().unwrap()),
        format!("{}", Mutex::new(0).into_inner().unwrap()),
        format!("{}", m.is_poisoned()),
    ]
}

fn t_mutex_poison() -> Vec<String> {
    let m = Mutex::new(3);
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        let mut g = m.lock().unwrap();
        *g = 9;
        panic!("x");
    }))
    .is_err();
    let poisoned = m.is_poisoned();
    let recovered = match m.lock() {
        Ok(_) => 0,
        Err(e) => {
            let msg = e.to_string();
            let mut g = e.into_inner();
            *g += 1;
            let _ = msg;
            *g
        }
    };
    m.clear_poison();
    vec![
        format!("{panicked}"),
        format!("{poisoned}"),
        format!("{recovered}"),
        format!("{}", m.is_poisoned()),
        format!("{}", *m.lock().unwrap()),
        format!("{:?}", m.try_lock().ok().as_deref()),
    ]
}

fn t_rwlock() -> Vec<String> {
    let lock = RwLock::new(1);
    {
        let a = lock.read().unwrap();
        let b = lock.try_read().unwrap();
        let blocked = lock.try_write().is_err();
        let _ = (*a, *b, blocked);
    }
    {
        let mut w = lock.write().unwrap();
        *w += 4;
    }
    let write_blocks_read = {
        let _w = lock.write().unwrap();
        lock.try_read().is_err()
    };
    let mut owned = RwLock::from(2);
    *owned.get_mut().unwrap() += 3;
    let d: RwLock<i32> = Default::default();
    vec![
        format!("{}", *lock.read().unwrap()),
        format!("{write_blocks_read}"),
        format!("{:?}", lock),
        format!("{}", *owned.read().unwrap()),
        format!("{}", *d.read().unwrap()),
        format!("{}", RwLock::new(8).into_inner().unwrap()),
        format!("{}", lock.is_poisoned()),
    ]
}

fn t_rwlock_poison() -> Vec<String> {
    let lock = RwLock::new(3);
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        let mut g = lock.write().unwrap();
        *g = 6;
        panic!("x");
    }))
    .is_err();
    let recovered = lock.write().unwrap_or_else(|e| e.into_inner());
    let value = *recovered;
    drop(recovered);
    lock.clear_poison();
    vec![
        format!("{panicked}"),
        format!("{value}"),
        format!("{}", lock.is_poisoned()),
        format!("{}", *lock.read().unwrap()),
        format!("{}", lock.try_write().is_ok()),
    ]
}

fn t_oncelock() -> Vec<String> {
    let cell = OnceLock::new();
    let mut out = vec![format!("{:?}", cell.get())];
    out.push(format!("{:?}", cell.set(3)));
    out.push(format!("{:?}", cell.set(4)));
    out.push(format!("{}", cell.wait()));
    out.push(format!("{}", cell.get_or_init(|| 9)));
    let mut owned = OnceLock::from(8);
    *owned.get_mut().unwrap() += 1;
    out.push(format!("{:?}", owned.take()));
    out.push(format!("{:?}", OnceLock::<i32>::new().into_inner()));
    let cloned = OnceLock::from(2).clone();
    out.push(format!("{:?}", cloned.get()));
    out
}

fn t_lazylock() -> Vec<String> {
    let lazy = LazyLock::new(|| String::from("ab"));
    let mut out = vec![format!("{:?}", LazyLock::get(&lazy))];
    out.push(format!("{}", LazyLock::force(&lazy)));
    let mut owned = LazyLock::new(|| 10);
    *LazyLock::force_mut(&mut owned) += 5;
    out.push(format!("{}", *owned));
    *LazyLock::get_mut(&mut owned).unwrap() += 1;
    out.push(format!("{}", *owned));
    let made: LazyLock<i32> = LazyLock::from(4);
    out.push(format!("{}", *made));
    out.push(format!("{:?}", lazy));
    out
}

pub fn lines() -> Vec<String> {
    [
        t_cell_get_set(),
        t_cell_swap_update(),
        t_cell_from_mut(),
        t_cell_slices(),
        t_cell_traits(),
        t_refcell_borrow(),
        t_refcell_replace(),
        t_refcell_traits(),
        t_refmut_map(),
        t_oncecell(),
        t_oncecell_traits(),
        t_lazycell(),
        t_rc_share(),
        t_rc_unique(),
        t_rc_from(),
        t_weak_rc(),
        t_arc_share(),
        t_mem_move(),
        t_mem_layout(),
        t_maybe_uninit(),
        t_maybe_uninit_slice(),
        t_drop_guard(),
        t_atomic_arith(),
        t_atomic_bits(),
        t_atomic_cas(),
        t_atomic_bool(),
        t_atomic_mut(),
        t_atomic_ptr(),
        t_atomic_fence(),
        t_mutex_lock(),
        t_mutex_poison(),
        t_rwlock(),
        t_rwlock_poison(),
        t_oncelock(),
        t_lazylock(),
    ]
    .concat()
}
