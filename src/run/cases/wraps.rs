//! Numbers that go around, that stop at their end or that are never zero.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, LinkedList, VecDeque},
    num::{NonZero, NonZeroU8, NonZeroU32, NonZeroUsize, Saturating, Wrapping},
    ops::Bound,
};

/// A hand made random.
struct Random(Wrapping<u32>);

impl Iterator for Random {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        Some(self.0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Id(NonZeroU32);

pub fn lines() -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(format!("{:?}", Random(Wrapping(2463534242)).take(4).collect::<Vec<_>>()));
    let mut all = Wrapping(250u8);
    all += 10;
    lines.push(format!("{all} {all:?} {}", all - Wrapping(5)));
    all = -all;
    lines.push(format!("{all} {} {}", !all, (all * Wrapping(3)).0));
    lines.push(format!("{} {}", Wrapping(100i8) << 1, Wrapping(i8::MAX) + Wrapping(1)));
    lines.push(format!("{}", [Wrapping(200u8), Wrapping(100)].iter().sum::<Wrapping<u8>>()));
    let mut sound = Saturating(100i8);
    sound += 100;
    lines.push(format!("{sound} {:?} {}", sound, sound - Saturating(3)));
    sound -= Saturating(127);
    sound -= 100;
    sound -= 100;
    lines.push(format!("{sound} {}", (sound * Saturating(2)).0));

    lines.push(format!("{:?} {:?}", NonZeroU8::new(0), NonZeroU8::new(7)));
    let it = NonZero::new(12u32).unwrap();
    lines.push(format!("{it} {it:?} {} {} {}", it.get(), it.trailing_zeros(), it.leading_zeros()));
    lines.push(format!("{:?} {:?}", it.checked_add(3), NonZeroU8::MAX.checked_add(1)));
    lines.push(format!("{} {:?}", it.saturating_mul(it), it.checked_pow(2)));
    lines.push(format!("{:?} {:?}", "0".parse::<NonZeroU8>().map_err(|it| it.to_string()), "9".parse::<NonZeroU8>()));
    lines.push(format!("{:?} {}", NonZeroUsize::MIN, 100 / it));
    lines.push(format!("{:?}", NonZeroU8::try_from(0).map_err(|it| it.to_string())));
    lines.push(format!("{} {}", size_of::<Option<Id>>(), size_of::<Option<u32>>()));
    let ids: Vec<_> = (0..4).filter_map(NonZeroU32::new).map(Id).collect();
    lines.push(format!("{ids:?} {:?}", ids.iter().max()));
    lines.push(format!("{}", u32::from(it) + 1));

    let mut heap = BinaryHeap::from([3, 1, 4, 1, 5]);
    heap.push(9);
    lines.push(format!("{:?} {:?} {}", heap.peek().copied(), heap.pop(), heap.len()));
    if let Some(mut top) = heap.peek_mut() {
        *top = 0;
    }
    lines.push(format!("{:?}", heap.clone().into_sorted_vec()));
    let mut small: BinaryHeap<_> = heap.drain().map(Reverse).collect();
    lines.push(format!("{:?}", std::iter::from_fn(|| small.pop()).map(|Reverse(it)| it).collect::<Vec<_>>()));
    let mut names = BinaryHeap::new();
    names.extend([(2, "b"), (7, "z"), (2, "a")]);
    lines.push(format!("{:?} {:?}", names.pop(), names.pop()));
    let mut more = BinaryHeap::from(vec![(9, "q")]);
    names.append(&mut more);
    names.retain(|it| it.0 != 2);
    lines.push(format!("{:?} {}", names.into_vec(), more.is_empty()));

    let mut list = LinkedList::from([1, 2, 3, 4]);
    list.push_front(0);
    let mut tail = list.split_off(3);
    tail.push_back(9);
    lines.push(format!("{list:?} {tail:?} {:?} {:?}", list.front(), tail.back()));
    list.append(&mut tail);
    if let Some(it) = list.front_mut() {
        *it = -1;
    }
    for it in list.iter_mut().rev().take(2) {
        *it *= 10;
    }
    lines.push(format!("{list:?} {} {:?} {:?} {}", tail.len(), list.pop_front(), list.pop_back(), list.contains(&3)));

    let mut ring: VecDeque<_> = (0..6).collect();
    ring.rotate_left(2);
    ring.push_front(7);
    lines.push(format!("{ring:?} {:?} {:?}", ring.iter().rposition(|it| *it > 4), ring.get(1)));
    ring.make_contiguous().sort();
    ring.swap(0, 1);
    lines.push(format!("{ring:?} {:?} {:?}", ring.binary_search(&5), ring.range(1..3).collect::<Vec<_>>()));
    ring.truncate(4);
    ring.insert(1, 50);
    lines.push(format!("{:?} {:?} {ring:?}", ring.remove(2), ring.swap_remove_back(0)));
    ring.resize(5, 8);
    lines.push(format!("{:?} {:?}", ring.drain(1..3).collect::<Vec<_>>(), Vec::from(ring.clone())));
    lines.push(format!("{ring:?} {}", ring == [1, 8, 8] || ring.iter().eq([3, 8, 8].iter())));

    let mut tree = BTreeMap::from([(1, 'a'), (3, 'c'), (5, 'e'), (7, 'g')]);
    lines.push(format!("{:?}", tree.range(2..=5).collect::<Vec<_>>()));
    lines.push(format!("{:?}", tree.range((Bound::Excluded(3), Bound::Unbounded)).next()));
    lines.push(format!("{:?} {:?}", tree.range(..4).next_back(), tree.last_key_value()));
    for (_, it) in tree.range_mut(4..) {
        *it = it.to_ascii_uppercase();
    }
    let high = tree.split_off(&5);
    lines.push(format!("{tree:?} {high:?}"));
    tree.extend(high);
    if let Some(mut it) = tree.first_entry() {
        *it.get_mut() = 'z';
    }
    lines.push(format!("{:?} {:?} {:?}", tree.pop_first(), tree.pop_last(), tree));
    tree.entry(3).and_modify(|it| *it = 'x').or_insert('y');
    tree.entry(4).and_modify(|it| *it = 'x').or_insert_with_key(|it| char::from(b'0' + *it as u8));
    lines.push(format!("{tree:?} {:?}", tree.clone().into_values().collect::<String>()));
    lines
}
