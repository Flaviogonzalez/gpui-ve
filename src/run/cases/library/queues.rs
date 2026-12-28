use std::cmp::Reverse;
use std::collections::{
    BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, LinkedList, VecDeque, binary_heap, linked_list,
    vec_deque,
};
use std::ops::Bound;

fn t_deque_index() -> Vec<String> {
    let mut deque = VecDeque::from([4, 5, 6, 7]);
    deque.push_front(3);
    let got = (deque.get(0).copied(), deque.get(2).copied(), deque.get(9).copied());
    if let Some(slot) = deque.get_mut(1) {
        *slot += 10;
    }
    let missing = deque.get_mut(20).is_none();
    deque[0] = 30;
    let at = deque[3];
    vec![
        format!("{got:?} {missing}"),
        format!("{deque:?} {at}"),
        format!("{:?} {:?}", deque.get(4), VecDeque::<u8>::new().get(0)),
        format!("{}", deque.get_mut(0).map(|it| *it).unwrap_or(0)),
    ]
}

fn t_deque_pop() -> Vec<String> {
    let mut deque: VecDeque<_> = (1..=5).collect();
    let first = deque.pop_front();
    let last = deque.pop_back();
    let mut one = VecDeque::from(["ñ"]);
    let only = one.pop_front();
    let gone = one.pop_back();
    let mut wrap = VecDeque::with_capacity(3);
    wrap.extend([1, 2, 3]);
    wrap.pop_front();
    wrap.push_back(4);
    vec![
        format!("{first:?} {last:?} {deque:?}"),
        format!("{only:?} {gone:?} {}", one.is_empty()),
        format!("{wrap:?} {:?}", wrap.pop_front()),
        format!("{:?} {wrap:?}", wrap.pop_back()),
    ]
}

fn t_deque_pop_if() -> Vec<String> {
    let mut deque = VecDeque::from([0, 1, 2, 3, 4]);
    let even_front = deque.pop_front_if(|it| *it % 2 == 0);
    let odd_front = deque.pop_front_if(|it| *it % 2 == 0);
    let even_back = deque.pop_back_if(|it| *it % 2 == 0);
    let odd_back = deque.pop_back_if(|it| *it % 2 == 0);
    let mut empty = VecDeque::<i32>::new();
    let none = empty.pop_front_if(|_| true);
    let mut mutated = VecDeque::from([5, 6]);
    let kept = mutated.pop_back_if(|it| {
        *it += 1;
        false
    });
    vec![
        format!("{even_front:?} {odd_front:?} {deque:?}"),
        format!("{even_back:?} {odd_back:?}"),
        format!("{none:?} {}", empty.is_empty()),
        format!("{kept:?} {mutated:?}"),
        format!("{:?}", VecDeque::from([8]).pop_front_if(|it| *it > 0)),
    ]
}

fn t_deque_push_mut() -> Vec<String> {
    let mut deque = VecDeque::from([1, 2, 3]);
    *deque.push_front_mut(8) -= 1;
    *deque.push_back_mut(9) += 1;
    *deque.insert_mut(2, 4) *= 3;
    *deque.insert_mut(0, 0) += 5;
    let end = deque.len();
    *deque.insert_mut(end, 11) -= 1;
    let mut empty = VecDeque::new();
    *empty.push_back_mut(String::from("ñ")) += "a";
    vec![
        format!("{deque:?}"),
        format!("{:?} {:?}", deque.front(), deque.back()),
        format!("{empty:?}"),
        format!("{}", deque.get(2).copied().unwrap_or(0)),
    ]
}

fn t_deque_insert() -> Vec<String> {
    let mut deque = VecDeque::from(['b', 'c']);
    deque.insert(0, 'a');
    deque.insert(3, 'd');
    deque.insert(2, 'x');
    let mid = deque.remove(2);
    let head = deque.remove(0);
    let tail = deque.remove(deque.len() - 1);
    let missing = deque.remove(9);
    let mut wrap = VecDeque::from([1, 2, 3, 4]);
    wrap.pop_front();
    wrap.push_back(5);
    wrap.insert(1, 9);
    vec![
        format!("{mid:?} {head:?} {tail:?} {missing:?}"),
        format!("{deque:?}"),
        format!("{wrap:?} {:?}", wrap.remove(0)),
        format!("{:?}", VecDeque::<i32>::new().remove(0)),
    ]
}

fn t_deque_swap_remove() -> Vec<String> {
    let mut deque = VecDeque::from([10, 20, 30, 40, 50]);
    let frontish = deque.swap_remove_front(3);
    let backish = deque.swap_remove_back(0);
    let zero = deque.swap_remove_front(0);
    let last = {
        let at = deque.len() - 1;
        deque.swap_remove_back(at)
    };
    deque.swap(0, deque.len().saturating_sub(1));
    let mut empty = VecDeque::<i32>::new();
    vec![
        format!("{frontish:?} {backish:?} {zero:?} {last:?}"),
        format!("{deque:?}"),
        format!("{:?} {:?}", empty.swap_remove_front(0), empty.swap_remove_back(1)),
        format!("{:?}", VecDeque::from([1]).swap_remove_front(0)),
        format!("{:?}", {
            let mut one = VecDeque::from([1, 2]);
            one.swap(0, 1);
            one
        }),
    ]
}

fn t_deque_rotate() -> Vec<String> {
    let mut deque: VecDeque<_> = (0..6).collect();
    deque.rotate_left(2);
    let left = deque.clone();
    deque.rotate_right(2);
    deque.rotate_left(0);
    deque.rotate_right(deque.len());
    let mut wrap = VecDeque::from([1, 2, 3, 4]);
    wrap.push_front(0);
    wrap.rotate_left(3);
    wrap.rotate_right(1);
    let mut empty = VecDeque::<i32>::new();
    empty.rotate_left(0);
    vec![
        format!("{left:?}"),
        format!("{deque:?}"),
        format!("{wrap:?}"),
        format!("{empty:?} {}", empty.is_empty()),
        format!("{:?}", {
            let mut one = VecDeque::from([9]);
            one.rotate_right(1);
            one
        }),
    ]
}

fn t_deque_iter() -> Vec<String> {
    let mut deque = VecDeque::from([1, 2, 3, 4, 5]);
    deque.push_front(0);
    let mut iter = deque.iter();
    let ends = (iter.next().copied(), iter.next_back().copied(), iter.len());
    let cloned: Vec<_> = iter.clone().copied().collect();
    for it in deque.iter_mut() {
        *it *= 2;
    }
    let mut owned = deque.clone().into_iter();
    let owned_ends = (owned.next(), owned.next_back(), owned.len());
    let default_iter: vec_deque::Iter<'_, u8> = Default::default();
    let default_mut: vec_deque::IterMut<'_, u8> = Default::default();
    vec![
        format!("{ends:?} {cloned:?}"),
        format!("{deque:?}"),
        format!("{owned_ends:?} {:?}", owned.collect::<Vec<_>>()),
        format!("{} {}", default_iter.len(), default_mut.len()),
        format!("{:?}", deque.iter().rev().copied().collect::<Vec<_>>()),
    ]
}

fn t_deque_range() -> Vec<String> {
    let mut deque: VecDeque<_> = (0..6).collect();
    deque.push_front(-1);
    let mid: Vec<_> = deque.range(2..5).copied().collect();
    let incl: Vec<_> = deque.range(1..=2).copied().collect();
    let bounds: Vec<_> = deque
        .range((Bound::Excluded(0), Bound::Included(3)))
        .copied()
        .collect();
    let all: Vec<_> = deque.range(..).copied().collect();
    for it in deque.range_mut(3..) {
        *it += 10;
    }
    for it in deque.range_mut(..) {
        *it *= 2;
    }
    vec![
        format!("{mid:?} {incl:?}"),
        format!("{bounds:?} {all:?}"),
        format!("{deque:?}"),
        format!("{:?}", deque.range(0..0).len()),
        format!("{:?}", VecDeque::<i32>::new().range(..).collect::<Vec<_>>()),
    ]
}

fn t_deque_drain() -> Vec<String> {
    let mut deque: VecDeque<_> = (1..=6).collect();
    let mid: Vec<_> = deque.drain(2..5).collect();
    let mut other: VecDeque<_> = (0..5).collect();
    let partial = {
        let mut drain = other.drain(1..4);
        (drain.next(), drain.next_back(), drain.len())
    };
    let mut all = VecDeque::from(['a', 'ñ', 'z']);
    let drained: Vec<_> = all.drain(..).collect();
    vec![
        format!("{mid:?} {deque:?}"),
        format!("{partial:?} {other:?}"),
        format!("{drained:?} {}", all.is_empty()),
        format!("{:?}", VecDeque::<i32>::new().drain(..).collect::<Vec<_>>()),
    ]
}

fn t_deque_retain() -> Vec<String> {
    let mut deque: VecDeque<_> = (1..=6).collect();
    deque.retain(|it| it % 2 == 0);
    let mut mutated = VecDeque::from([1, 2, 3, 4]);
    mutated.retain_mut(|it| {
        if *it % 2 == 0 {
            *it += 10;
            true
        } else {
            false
        }
    });
    let mut tail = VecDeque::from([1, 2, 3, 4, 5]);
    tail.push_front(0);
    tail.retain_back(3);
    let kept = tail.clone();
    tail.retain_back(0);
    let mut wide = VecDeque::from([7, 8]);
    wide.retain_back(9);
    let mut cut = VecDeque::from([1, 2, 3, 4]);
    cut.truncate(2);
    cut.truncate(9);
    vec![
        format!("{deque:?} {mutated:?}"),
        format!("{kept:?} {tail:?}"),
        format!("{wide:?} {cut:?}"),
        format!("{:?}", {
            let mut empty = VecDeque::<i32>::new();
            empty.retain(|_| true);
            empty.truncate(0);
            empty
        }),
    ]
}

fn t_deque_resize() -> Vec<String> {
    let mut deque = VecDeque::from([1, 2, 3]);
    deque.resize(5, 9);
    let grown = deque.clone();
    deque.resize(2, 0);
    let mut generated = VecDeque::from([4]);
    let mut n = 0;
    generated.resize_with(4, || {
        n += 1;
        n * 10
    });
    generated.resize_with(2, || 0);
    let mut empty = VecDeque::new();
    empty.resize(3, -1);
    empty.clear();
    vec![
        format!("{grown:?} {deque:?}"),
        format!("{generated:?}"),
        format!("{empty:?} {}", empty.is_empty()),
        format!("{:?}", {
            let mut same = VecDeque::from([1]);
            same.resize(1, 8);
            same
        }),
    ]
}

fn t_deque_split() -> Vec<String> {
    let mut deque: VecDeque<_> = (0..6).collect();
    deque.push_front(-1);
    let tail = deque.split_off(3);
    let mut other = VecDeque::from([8, 9]);
    deque.append(&mut other);
    let empty_tail = deque.split_off(deque.len());
    let mut all = VecDeque::from([1, 2]);
    let taken = all.split_off(0);
    deque.extend([70, 80]);
    deque.extend(&[90, 100][..]);
    vec![
        format!("{deque:?} {tail:?}"),
        format!("{other:?} {empty_tail:?}"),
        format!("{all:?} {taken:?}"),
        format!("{:?}", VecDeque::<i32>::new().split_off(0)),
    ]
}

fn t_deque_search() -> Vec<String> {
    let mut deque = VecDeque::from([1, 2, 2, 4, 7, 9]);
    deque.push_front(0);
    let found = deque.binary_search(&2);
    let missing = deque.binary_search(&3);
    let by = deque.binary_search_by(|it| it.cmp(&7));
    let by_key = deque.binary_search_by_key(&8, |it| it * 2);
    let point = deque.partition_point(|it| *it < 4);
    let empty = VecDeque::<i32>::new().binary_search(&1);
    vec![
        format!("{found:?} {missing:?}"),
        format!("{by:?} {by_key:?} {point}"),
        format!("{} {} {}", deque.contains(&0), deque.contains(&5), deque.contains(&9)),
        format!("{empty:?} {}", VecDeque::<i32>::new().contains(&0)),
        format!("{:?}", VecDeque::from([1]).partition_point(|it| *it < 0)),
    ]
}

fn t_deque_reserve() -> Vec<String> {
    let mut deque = VecDeque::from([1, 2, 3]);
    deque.reserve(4);
    deque.reserve_exact(2);
    let try_ok = deque.try_reserve(1).is_ok();
    let try_exact = deque.try_reserve_exact(1).is_ok();
    let overflow = VecDeque::<u8>::new().try_reserve(usize::MAX).is_err();
    deque.shrink_to(2);
    deque.shrink_to_fit();
    deque.push_front(0);
    vec![
        format!("{deque:?} {}", deque.capacity() >= deque.len()),
        format!("{try_ok} {try_exact} {overflow}"),
        format!("{}", deque.try_reserve_exact(usize::MAX).is_err()),
        format!("{:?}", {
            let mut empty = VecDeque::<i32>::new();
            empty.reserve(0);
            empty.shrink_to_fit();
            empty
        }),
    ]
}

fn t_deque_traits() -> Vec<String> {
    let deque = VecDeque::from([1, 2, 3]);
    let cloned = deque.clone();
    let mut target = VecDeque::from([9, 9, 9, 9]);
    target.clone_from(&deque);
    let same_slice = deque == [1, 2, 3];
    let same_vec = deque == vec![1, 2, 3];
    let ordered = VecDeque::from([1, 2]) < VecDeque::from([1, 3]);
    let mut keys = HashSet::new();
    keys.insert(VecDeque::from(["ñ", "a"]));
    let nan = VecDeque::from([1.0, f64::NAN]);
    let nan_eq = nan.partial_cmp(&VecDeque::from([1.0, f64::NAN]));
    let from_fn = VecDeque::from_iter((0..3).map(|it| it + 1));
    vec![
        format!("{cloned:?} {target:?}"),
        format!("{same_slice} {same_vec} {ordered}"),
        format!("{}", keys.contains(&VecDeque::from(["ñ", "a"]))),
        format!("{nan_eq:?} {} {from_fn:?}", nan.contains(&f64::NAN)),
        format!("{:?}", VecDeque::<i32>::default()),
    ]
}

fn t_heap_peek_pop() -> Vec<String> {
    let mut heap = BinaryHeap::from([3, 1, 4, 1, 5]);
    let popped = heap.peek_mut().map(binary_heap::PeekMut::pop);
    let next = heap.peek().copied();
    let mut one = BinaryHeap::from([9]);
    let only = one.peek_mut().map(binary_heap::PeekMut::pop);
    let mut mutated = BinaryHeap::from([2, 6, 4]);
    if let Some(mut top) = mutated.peek_mut() {
        *top = 0;
    }
    let after_mut = mutated.peek_mut().map(binary_heap::PeekMut::pop);
    vec![
        format!("{popped:?} {next:?} {}", heap.len()),
        format!("{only:?} {}", one.is_empty()),
        format!("{after_mut:?} {:?}", mutated.peek()),
        format!("{:?}", BinaryHeap::<i32>::new().pop()),
    ]
}

fn t_heap_reverse() -> Vec<String> {
    let mut low = BinaryHeap::new();
    for it in [5, 1, 3, -2, 0] {
        low.push(Reverse(it));
    }
    let least = low.peek().copied();
    let popped = low.pop().map(|Reverse(it)| it);
    let mut from_arr: BinaryHeap<_> = [4, 0, 2].into_iter().map(Reverse).collect();
    let ordered: Vec<_> = std::iter::from_fn(|| from_arr.pop()).map(|Reverse(it)| it).collect();
    let mut words = BinaryHeap::from([Reverse("ñ"), Reverse("a"), Reverse("z")]);
    vec![
        format!("{least:?} {popped:?} {:?}", low.peek()),
        format!("{ordered:?}"),
        format!("{:?}", words.pop()),
        format!("{:?}", words.into_sorted_vec()),
        format!("{}", Reverse(1) > Reverse(3)),
    ]
}

fn t_heap_sorted() -> Vec<String> {
    let mut heap = BinaryHeap::from([3, 1, 4, 1, 5, 9]);
    heap.push(2);
    let sorted = heap.clone().into_sorted_vec();
    let empty = BinaryHeap::<i32>::new().into_sorted_vec();
    let one = BinaryHeap::from([-7]).into_sorted_vec();
    let negatives = BinaryHeap::from([-5, -1, -3]).into_sorted_vec();
    vec![
        format!("{sorted:?}"),
        format!("{empty:?} {one:?}"),
        format!("{negatives:?}"),
        format!("{:?}", BinaryHeap::from([2, 2, 2]).into_sorted_vec()),
    ]
}

fn t_heap_from() -> Vec<String> {
    let heap = BinaryHeap::from(vec![3, 1, 4, 1]);
    let mut raw = Vec::from(heap.clone());
    raw.sort();
    let from_vec = BinaryHeap::from(vec![8, 2, 6]);
    let mut as_vec = from_vec.clone().into_vec();
    as_vec.sort();
    let array_heap: BinaryHeap<_> = [0, -1, 5].into();
    vec![
        format!("{raw:?} {:?}", heap.peek()),
        format!("{as_vec:?} {:?}", from_vec.into_sorted_vec()),
        format!("{:?}", array_heap.into_sorted_vec()),
        format!("{:?}", Vec::from(BinaryHeap::<i32>::new())),
    ]
}

fn t_heap_append() -> Vec<String> {
    let mut heap = BinaryHeap::from([1, 4]);
    let mut more = BinaryHeap::from([9, 2, 7]);
    heap.append(&mut more);
    let peek = heap.peek().copied();
    let mut empty = BinaryHeap::new();
    heap.append(&mut empty);
    let mut other = BinaryHeap::from([3]);
    empty.append(&mut other);
    vec![
        format!("{peek:?} {}", heap.len()),
        format!("{:?}", heap.into_sorted_vec()),
        format!("{} {}", more.is_empty(), empty.is_empty()),
        format!("{:?}", other.is_empty()),
    ]
}

fn t_heap_retain() -> Vec<String> {
    let mut heap = BinaryHeap::from([-10, -5, 1, 2, 4, 13]);
    heap.retain(|it| it % 2 == 0);
    let kept = heap.clone().into_sorted_vec();
    heap.retain(|it| *it > 0);
    let mut none = BinaryHeap::from([1, 3, 5]);
    none.retain(|_| false);
    let mut all = BinaryHeap::from([2, 1]);
    all.retain(|_| true);
    vec![
        format!("{kept:?}"),
        format!("{:?}", heap.into_sorted_vec()),
        format!("{} {}", none.is_empty(), all.len()),
        format!("{:?}", all.into_sorted_vec()),
    ]
}

fn t_heap_drain() -> Vec<String> {
    let mut heap = BinaryHeap::from([1, 3, 2, 8]);
    let mut drained: Vec<_> = heap.drain().collect();
    drained.sort();
    let empty_after = heap.is_empty();
    let mut partial = BinaryHeap::from([4, 5, 6]);
    {
        let mut drain = partial.drain();
        let _ = drain.next();
    }
    let mut cleared = BinaryHeap::from([7, 1]);
    cleared.clear();
    vec![
        format!("{drained:?} {empty_after}"),
        format!("{} {}", partial.is_empty(), cleared.is_empty()),
        format!("{:?}", BinaryHeap::<i32>::new().drain().collect::<Vec<_>>()),
        format!("{:?}", {
            let mut one = BinaryHeap::from([1]);
            one.clear();
            one.len()
        }),
    ]
}

fn t_heap_iter() -> Vec<String> {
    let heap = BinaryHeap::from([3, 1, 4, 2]);
    let mut seen: Vec<_> = heap.iter().copied().collect();
    seen.sort();
    let mut iter = heap.iter();
    let ends = (iter.next().copied(), iter.next_back().copied());
    let cloned: Vec<_> = {
        let mut copy: Vec<_> = iter.clone().copied().collect();
        copy.sort();
        copy
    };
    let mut owned: Vec<_> = heap.clone().into_iter().collect();
    owned.sort();
    let default_iter: binary_heap::Iter<'_, u8> = Default::default();
    let default_into: binary_heap::IntoIter<u8> = Default::default();
    let mut slice = heap.as_slice().to_vec();
    slice.sort();
    vec![
        format!("{seen:?} {ends:?}"),
        format!("{cloned:?} {owned:?}"),
        format!("{} {}", default_iter.len(), default_into.len()),
        format!("{slice:?} {}", heap.as_slice().first() == heap.peek()),
        format!("{:?}", (&heap).into_iter().copied().max()),
    ]
}

fn t_heap_reserve() -> Vec<String> {
    let mut heap = BinaryHeap::from([1, 2, 3]);
    heap.reserve(4);
    heap.reserve_exact(1);
    let try_ok = heap.try_reserve(2).is_ok();
    let try_exact = heap.try_reserve_exact(2).is_ok();
    let overflow = BinaryHeap::<u8>::new().try_reserve(usize::MAX).is_err();
    heap.shrink_to(1);
    heap.shrink_to_fit();
    heap.push(9);
    vec![
        format!("{:?} {}", heap.peek(), heap.capacity() >= heap.len()),
        format!("{try_ok} {try_exact} {overflow}"),
        format!("{}", heap.try_reserve_exact(usize::MAX).is_err()),
        format!("{:?}", {
            let mut empty = BinaryHeap::<i32>::new();
            empty.reserve(0);
            empty.shrink_to_fit();
            empty.is_empty()
        }),
    ]
}

fn t_heap_traits() -> Vec<String> {
    let heap = BinaryHeap::from([2, 5, 1]);
    let cloned = heap.clone();
    let mut target = BinaryHeap::from([9, 9]);
    target.clone_from(&heap);
    let mut extended = BinaryHeap::new();
    extended.extend([3, 8, 0]);
    extended.extend(&[4, 7][..]);
    let from_fn = BinaryHeap::from_iter([6, 1, 6]);
    vec![
        format!("{:?}", cloned.into_sorted_vec()),
        format!("{:?}", target.into_sorted_vec()),
        format!("{:?}", extended.into_sorted_vec()),
        format!("{:?}", from_fn.into_sorted_vec()),
        format!("{:?}", BinaryHeap::<i32>::default().into_sorted_vec()),
    ]
}

fn t_list_push_mut() -> Vec<String> {
    let mut list = LinkedList::from([1, 2, 3]);
    *list.push_front_mut(8) -= 1;
    *list.push_back_mut(9) += 1;
    let mut words = LinkedList::new();
    words.push_back_mut(String::from("ñ")).push('a');
    words.push_front_mut(String::from("z")).make_ascii_uppercase();
    vec![
        format!("{list:?}"),
        format!("{:?} {:?}", list.front(), list.back()),
        format!("{words:?}"),
        format!("{}", list.contains(&10)),
    ]
}

fn t_list_split() -> Vec<String> {
    let mut list = LinkedList::from([1, 2, 3, 4, 5]);
    let tail = list.split_off(3);
    let mut other = LinkedList::from([8, 9]);
    list.append(&mut other);
    let empty_tail = list.split_off(list.len());
    let mut all = LinkedList::from([1, 2]);
    let taken = all.split_off(0);
    let mut none = LinkedList::<i32>::new();
    let from_empty = none.split_off(0);
    vec![
        format!("{list:?} {tail:?}"),
        format!("{other:?} {empty_tail:?}"),
        format!("{all:?} {taken:?}"),
        format!("{none:?} {from_empty:?}"),
        format!("{:?}", {
            let mut one = LinkedList::from([4]);
            let rest = one.split_off(1);
            (one, rest)
        }),
    ]
}

fn t_list_iter() -> Vec<String> {
    let mut list = LinkedList::from([1, 2, 3, 4]);
    let mut iter = list.iter();
    let ends = (iter.next().copied(), iter.next_back().copied(), iter.len());
    let cloned: Vec<_> = iter.clone().copied().collect();
    for it in list.iter_mut().rev().take(2) {
        *it *= 10;
    }
    let mut owned = list.clone().into_iter();
    let owned_ends = (owned.next(), owned.next_back());
    let default_iter: linked_list::Iter<'_, u8> = Default::default();
    let default_mut: linked_list::IterMut<'_, u8> = Default::default();
    let default_into: linked_list::IntoIter<u8> = Default::default();
    vec![
        format!("{ends:?} {cloned:?}"),
        format!("{list:?}"),
        format!("{owned_ends:?} {:?}", owned.collect::<Vec<_>>()),
        format!("{} {} {}", default_iter.len(), default_mut.len(), default_into.len()),
        format!("{:?}", (&list).into_iter().copied().collect::<Vec<_>>()),
    ]
}

fn t_list_extract() -> Vec<String> {
    let mut list = LinkedList::from([1, 2, 3, 4, 5, 6]);
    let evens: LinkedList<_> = list.extract_if(|it| *it % 2 == 0).collect();
    let mut mutated = LinkedList::from([1, 2, 3, 4]);
    let taken: Vec<_> = mutated
        .extract_if(|it| {
            *it += 1;
            *it % 2 == 0
        })
        .collect();
    let mut partial = LinkedList::from([7, 8, 9]);
    {
        let mut extract = partial.extract_if(|it| *it == 8);
        let _ = extract.next();
    }
    let mut empty = LinkedList::<i32>::new();
    let none: Vec<_> = empty.extract_if(|_| true).collect();
    vec![
        format!("{evens:?} {list:?}"),
        format!("{taken:?} {mutated:?}"),
        format!("{partial:?}"),
        format!("{none:?} {}", empty.is_empty()),
    ]
}

fn t_list_traits() -> Vec<String> {
    let list = LinkedList::from([1, 2, 3]);
    let cloned = list.clone();
    let mut target = LinkedList::from([9, 9, 9, 9]);
    target.clone_from(&list);
    let mut shorter = LinkedList::from([0]);
    shorter.clone_from(&list);
    let ordered = LinkedList::from([1, 2]) < LinkedList::from([1, 3]);
    let mut keys = HashSet::new();
    keys.insert(LinkedList::from(["ñ", "a"]));
    let mut extended = LinkedList::new();
    extended.extend([4, 5]);
    extended.extend(&[6, 7][..]);
    let mut cleared = list.clone();
    cleared.clear();
    vec![
        format!("{cloned:?} {target:?} {shorter:?}"),
        format!("{ordered} {}", keys.contains(&LinkedList::from(["ñ", "a"]))),
        format!("{extended:?} {cleared:?}"),
        format!("{} {}", list.contains(&2), list.contains(&8)),
        format!("{:?}", LinkedList::<i32>::default()),
    ]
}

fn t_conv_seq() -> Vec<String> {
    let start = vec!['ñ', 'a', 'z'];
    let deque = VecDeque::from(start.clone());
    let list: LinkedList<_> = start.iter().copied().collect();
    let from_deque = Vec::from(deque.clone());
    let from_list: Vec<_> = list.iter().copied().collect();
    let deque_from_list: VecDeque<_> = list.iter().copied().collect();
    let list_from_deque: LinkedList<_> = deque.iter().copied().collect();
    let mut wrapped = VecDeque::from(vec![1, 2, 3]);
    wrapped.push_front(0);
    let unwrapped = Vec::from(wrapped);
    let text: String = VecDeque::from(['ñ', 'o']).into_iter().collect();
    vec![
        format!("{from_deque:?} {from_list:?}"),
        format!("{deque_from_list:?} {list_from_deque:?}"),
        format!("{unwrapped:?} {text}"),
        format!("{:?}", VecDeque::<i32>::from(Vec::new())),
        format!("{:?}", LinkedList::<char>::from_iter(VecDeque::from(['x', 'y']))),
    ]
}

fn t_conv_heap() -> Vec<String> {
    let heap = BinaryHeap::from(vec![3, 1, 4]);
    let mut raw = Vec::from(heap.clone());
    raw.sort();
    let again = BinaryHeap::from(raw.clone());
    let from_deque: BinaryHeap<_> = VecDeque::from([5, 2, 8]).into_iter().collect();
    let from_list: BinaryHeap<_> = LinkedList::from([0, 9, 1]).into_iter().collect();
    let list_from_heap: LinkedList<_> = heap.clone().into_sorted_vec().into_iter().collect();
    let deque_from_heap: VecDeque<_> = heap.into_sorted_vec().into();
    vec![
        format!("{raw:?} {:?}", again.peek()),
        format!("{:?}", from_deque.into_sorted_vec()),
        format!("{:?}", from_list.into_sorted_vec()),
        format!("{list_from_heap:?} {deque_from_heap:?}"),
    ]
}

fn t_conv_maps() -> Vec<String> {
    let hash = HashMap::from([("b", 2), ("a", 1), ("ñ", 3)]);
    let tree: BTreeMap<_, _> = hash.iter().map(|(k, v)| (*k, *v)).collect();
    let hash_again: HashMap<_, _> = tree.clone().into_iter().collect();
    let mut keys: Vec<_> = hash_again.keys().copied().collect();
    keys.sort();
    let from_deque: BTreeMap<_, _> = VecDeque::from([(2, 'b'), (1, 'a')]).into_iter().collect();
    let from_list: HashMap<_, _> = LinkedList::from([(3, 9), (1, 7)]).into_iter().collect();
    let mut values: Vec<_> = from_list.values().copied().collect();
    values.sort();
    let tree_keys: Vec<_> = tree.clone().into_keys().collect();
    let tree_vals: Vec<_> = tree.into_values().collect();
    vec![
        format!("{keys:?} {}", hash_again.len()),
        format!("{from_deque:?}"),
        format!("{values:?} {}", from_list.len()),
        format!("{tree_keys:?} {tree_vals:?}"),
        format!("{:?}", BTreeMap::<i32, i32>::from_iter(HashMap::<i32, i32>::new())),
    ]
}

fn t_conv_sets() -> Vec<String> {
    let hash = HashSet::from([3, 1, 2, 1]);
    let tree: BTreeSet<_> = hash.iter().copied().collect();
    let hash_again: HashSet<_> = tree.iter().copied().collect();
    let from_deque: BTreeSet<_> = VecDeque::from([4, 0, 4, 2]).into_iter().collect();
    let from_list: HashSet<_> = LinkedList::from(["ñ", "a", "ñ"]).into_iter().collect();
    let mut words: Vec<_> = from_list.iter().copied().collect();
    words.sort();
    let from_heap: BTreeSet<_> = BinaryHeap::from([5, 1, 5]).into_iter().collect();
    let array_set = BTreeSet::from([9, 8, 9]);
    let array_hash = HashSet::from([7, 7, 6]);
    vec![
        format!("{tree:?} {}", hash_again.len()),
        format!("{from_deque:?} {words:?}"),
        format!("{from_heap:?} {array_set:?}"),
        format!("{} {}", array_hash.len(), array_hash.contains(&6)),
        format!("{:?}", BTreeSet::<i32>::from_iter(VecDeque::<i32>::new())),
    ]
}

fn t_reverse() -> Vec<String> {
    let mut nums = [3, 1, 4, 1, 5];
    nums.sort_by_key(|it| Reverse(*it));
    let mut pair = Reverse(String::from("ab"));
    pair.clone_from(&Reverse(String::from("ñ")));
    let default: Reverse<i32> = Default::default();
    let mut keys = HashSet::new();
    keys.insert(Reverse(2));
    vec![
        format!("{nums:?}"),
        format!("{:?} {}", Reverse(1).cmp(&Reverse(4)), Reverse(2) == Reverse(2)),
        format!("{pair:?} {default:?}"),
        format!("{} {}", keys.contains(&Reverse(2)), Reverse(0) < Reverse(-1)),
        format!("{:?}", [Reverse(3), Reverse(1), Reverse(2)].into_iter().max()),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_deque_index(),
        t_deque_pop(),
        t_deque_pop_if(),
        t_deque_push_mut(),
        t_deque_insert(),
        t_deque_swap_remove(),
        t_deque_rotate(),
        t_deque_iter(),
        t_deque_range(),
        t_deque_drain(),
        t_deque_retain(),
        t_deque_resize(),
        t_deque_split(),
        t_deque_search(),
        t_deque_reserve(),
        t_deque_traits(),
        t_heap_peek_pop(),
        t_heap_reverse(),
        t_heap_sorted(),
        t_heap_from(),
        t_heap_append(),
        t_heap_retain(),
        t_heap_drain(),
        t_heap_iter(),
        t_heap_reserve(),
        t_heap_traits(),
        t_list_push_mut(),
        t_list_split(),
        t_list_iter(),
        t_list_extract(),
        t_list_traits(),
        t_conv_seq(),
        t_conv_heap(),
        t_conv_maps(),
        t_conv_sets(),
        t_reverse(),
    ]
    .concat()
}
