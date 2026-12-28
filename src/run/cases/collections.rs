use std::{cmp::Reverse, collections::{btree_map::Entry, *}};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)] enum Key { B, A }
#[derive(PartialEq, Eq)] struct State { cost: u32, at: usize }
impl Ord for State { fn cmp(&self, o: &Self) -> std::cmp::Ordering { o.cost.cmp(&self.cost).then_with(|| self.at.cmp(&o.at)) } }
impl PartialOrd for State { fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
fn shortest(graph: &[Vec<(usize, u32)>], from: usize) -> Vec<u32> {
    let mut best = vec![u32::MAX; graph.len()]; let mut heap = BinaryHeap::new(); best[from] = 0; heap.push(State { cost: 0, at: from });
    while let Some(State { cost, at }) = heap.pop() { if cost > best[at] { continue; } for &(to, by) in &graph[at] { let next = State { cost: cost + by, at: to }; if next.cost < best[to] { best[to] = next.cost; heap.push(next); } } } best
}
fn flood(map: &[&str], from: (usize, usize)) -> usize { let mut seen = HashSet::from([from]); let mut queue = VecDeque::from([from]);
    while let Some((x, y)) = queue.pop_front() { for (dx, dy) in [(0, 1), (1, 0), (0, -1), (-1, 0)] { let (Some(nx), Some(ny)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) else { continue }; if map.get(ny).and_then(|row| row.as_bytes().get(nx)) == Some(&b'.') && seen.insert((nx, ny)) { queue.push_back((nx, ny)); } } } seen.len() }

pub fn lines() -> Vec<String> {
    let mut map = BTreeMap::from([(3, "c"), (1, "a"), (2, "b")]); let old = map.insert(1, "z"); let gone = map.remove(&9);
    if let Entry::Occupied(mut it) = map.entry(3) { *it.get_mut() = "C"; } map.entry(7).or_insert("g"); *map.get_mut(&2).unwrap() = "B";
    let mut words: HashMap<&str, Vec<usize>> = HashMap::new(); for (index, it) in "a b a c b a".split(' ').enumerate() { words.entry(it).or_default().push(index); }
    let mut top: Vec<_> = words.iter().map(|(it, at)| (at.len(), *it)).collect(); top.sort_by(|a, b| b.cmp(a));
    let a: BTreeSet<_> = (1..6).collect(); let b = BTreeSet::from([4, 5, 6]); let mut h = BinaryHeap::from(vec![3, 9, 4]); h.push(7); let popped = (h.pop(), h.peek().copied(), h.len());
    let mut low = BinaryHeap::new(); for it in [5, 1, 3] { low.push(Reverse(it)); } let Reverse(least) = low.pop().unwrap();
    let mut d: VecDeque<i32> = (1..=4).collect(); d.push_front(0); d.rotate_left(2); d.pop_back(); let mut keep = map.clone(); keep.retain(|it, _| it % 2 == 1);
    let mut set = HashSet::new(); let news = (set.insert("x"), set.insert("x"), set.remove("x"), set.contains("x")); let mut l = LinkedList::new(); l.push_back(2); l.push_front(1);
    let keyed: BTreeMap<Key, i32> = [(Key::A, 1), (Key::B, 2)].into_iter().collect(); let mut nested: BTreeMap<String, BTreeMap<u8, u8>> = BTreeMap::new(); nested.entry("k".into()).or_default().insert(1, 2); *nested.entry("k".into()).or_default().entry(1).or_insert(0) += 5;
    vec![
        format!("{map:?} {old:?} {gone:?} {}", map[&2]),
        format!("{top:?} {}", words["a"].len()),
        format!("{:?} {:?} {:?}", a.intersection(&b).collect::<Vec<_>>(), a.difference(&b).collect::<Vec<_>>(), a.union(&b).count()),
        format!("{:?} {:?} {}", &a | &b, a.symmetric_difference(&b).collect::<Vec<_>>(), a.is_subset(&b)),
        format!("{popped:?} {least} {:?}", h.into_sorted_vec()),
        format!("{d:?} {:?} {:?} {keep:?}", d.front(), d.iter().rev().next()),
        format!("{news:?} {l:?} {keyed:?} {nested:?}"),
        format!("{:?} {:?}", map.range(2..4).collect::<Vec<_>>(), map.first_key_value()),
        format!("{:?} {:?}", map.keys().collect::<Vec<_>>(), map.values().copied().collect::<String>()),
        format!("{:?} {:?}", a.first(), a.range(3..).next()),
        format!("{:?}", shortest(&[vec![(1, 7), (2, 1)], vec![(3, 1)], vec![(1, 2), (3, 9)], vec![]], 0)),
        format!("{}", flood(&["..#", "#.#", "#.."], (0, 0))),
        format!("{:?} {:?}", map.contains_key(&7), map.iter().next_back()),
        format!("{:?}", { let mut m = map; m.pop_first(); let last = m.last_key_value().map(|(k, v)| (*k, *v)); (m.len(), last, m.into_iter().map(|(k, _)| k).sum::<i32>()) }),
        format!("{:?}", { let mut m = HashMap::from([("a", 1)]); m.extend([("a", 5)]); m.entry("a").and_modify(|it| *it += 1).or_insert(0); (m.get("a").copied(), m.remove_entry("a"), m.is_empty()) }),
    ]
}
