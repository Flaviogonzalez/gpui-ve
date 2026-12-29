use std::collections::{
    btree_map::{self, Entry as BEntry},
    hash_map::{self, Entry as HEntry},
    BTreeMap, BTreeSet, HashMap, HashSet,
};
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash, Hasher};
use std::ops::Bound::{Excluded, Included, Unbounded};

fn hash_of(it: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    it.hash(&mut hasher);
    hasher.finish()
}

fn sorted_map<K: Ord + Copy, V: Ord + Copy>(map: &HashMap<K, V>) -> Vec<(K, V)> {
    let mut items: Vec<_> = map.iter().map(|(&k, &v)| (k, v)).collect();
    items.sort();
    items
}

fn sorted_set<T: Ord + Copy>(set: &HashSet<T>) -> Vec<T> {
    let mut items: Vec<_> = set.iter().copied().collect();
    items.sort();
    items
}

fn t_btree_map_build() -> Vec<String> {
    let empty: BTreeMap<i32, i32> = BTreeMap::new();
    let mut map = BTreeMap::from([(3, "c"), (1, "a"), (2, "b"), (1, "z")]);
    let old = map.insert(4, "d");
    let again = map.insert(2, "B");
    let cloned = map.clone();
    let mut other = BTreeMap::new();
    other.clone_from(&cloned);
    map.clear();
    vec![
        format!("{} {} {:?}", empty.len(), empty.is_empty(), empty.first_key_value()),
        format!("{cloned:?} {old:?} {again:?}"),
        format!("{other:?} {}", other == cloned),
        format!("{} {} {:?}", map.len(), map.is_empty(), map.get(&1)),
        format!("{:?}", BTreeMap::<i32, &str>::default()),
        format!("{:?}", [(0, "zero"), (-2, "neg")].into_iter().collect::<BTreeMap<_, _>>()),
    ]
}

fn t_btree_map_lookup() -> Vec<String> {
    let mut map = BTreeMap::from([("ana".to_string(), 1), ("leo".to_string(), 2), ("ñandú".to_string(), 3)]);
    *map.get_mut("leo").unwrap() += 10;
    let missing = map.get_mut("zoe").is_none();
    vec![
        format!("{:?} {:?}", map.get("ana"), map.get("nobody")),
        format!("{:?}", map.get_key_value("ñandú")),
        format!("{:?}", map.get_key_value("leo")),
        format!("{} {} {}", map.contains_key("ana"), map.contains_key(""), missing),
        format!("{} {}", map["ana"], map["leo"]),
        format!("{:?}", map.get("")),
    ]
}

fn t_btree_map_remove() -> Vec<String> {
    let mut map = BTreeMap::from([(1, 'a'), (2, 'b'), (3, 'c'), (-1, 'n')]);
    let gone = map.remove(&2);
    let missing = map.remove(&9);
    let pair = map.remove_entry(&-1);
    let none = map.remove_entry(&8);
    vec![
        format!("{gone:?} {missing:?} {map:?}"),
        format!("{pair:?} {none:?}"),
        format!("{} {}", map.contains_key(&1), map.len()),
        format!("{:?}", map.remove(&1)),
        format!("{:?}", map.remove_entry(&3)),
        format!("{} {:?}", map.is_empty(), map.remove(&0)),
    ]
}

fn t_btree_map_iters() -> Vec<String> {
    let mut map = BTreeMap::from([(1, 10), (2, 20), (3, 30), (4, 40)]);
    for (_, v) in map.iter_mut() {
        *v += 1;
    }
    for v in map.values_mut() {
        *v *= 2;
    }
    let keys: Vec<_> = map.keys().copied().collect();
    let values: Vec<_> = map.values().copied().collect();
    let rev: Vec<_> = map.iter().rev().map(|(&k, &v)| (k, v)).collect();
    let min = map.iter().min().map(|(&k, &v)| (k, v));
    let max = map.values().copied().max();
    let cloned_iter = map.iter().clone().count();
    let into_keys: Vec<_> = map.clone().into_keys().collect();
    let into_values: Vec<_> = map.clone().into_values().rev().collect();
    let default_iter = btree_map::Iter::<i32, i32>::default().count();
    vec![
        format!("{keys:?} {values:?}"),
        format!("{rev:?} {min:?} {max:?}"),
        format!("{cloned_iter} {} {}", map.iter().len(), map.keys().len()),
        format!("{into_keys:?} {into_values:?}"),
        format!("{default_iter} {}", btree_map::Values::<i32, i32>::default().count()),
        format!("{:?}", (&map).into_iter().map(|(&k, &v)| k + v).sum::<i32>()),
        format!("{:?}", {
            let mut copy = map.clone();
            for (k, v) in &mut copy {
                *v += *k;
            }
            copy
        }),
    ]
}

fn t_btree_map_range() -> Vec<String> {
    let map = BTreeMap::from([(1, 'a'), (3, 'c'), (5, 'e'), (7, 'g'), (9, 'i')]);
    let empty: BTreeMap<i32, char> = BTreeMap::new();
    let closed: Vec<_> = map.range(3..=7).map(|(&k, &v)| (k, v)).collect();
    let half: Vec<_> = map.range(3..7).map(|(&k, _)| k).collect();
    let bounds: Vec<_> = map
        .range((Excluded(3), Included(7)))
        .map(|(&k, _)| k)
        .collect();
    let unbounded: Vec<_> = map.range((Unbounded, Excluded(5))).rev().map(|(&k, _)| k).collect();
    let from: Vec<_> = map.range(5..).map(|(_, &v)| v).collect();
    let cloned = map.range(1..5).clone().count();
    vec![
        format!("{closed:?} {half:?}"),
        format!("{bounds:?} {unbounded:?}"),
        format!("{from:?} {cloned}"),
        format!("{:?}", empty.range(..).next()),
        format!("{:?}", map.range(4..4).collect::<Vec<_>>()),
        format!("{:?}", btree_map::Range::<i32, char>::default().count()),
        format!("{:?} {:?}", map.range(..).min(), map.range(2..8).max()),
        format!("{:?}", map.range((Included(9), Unbounded)).next_back()),
    ]
}

fn t_btree_map_range_mut() -> Vec<String> {
    let mut map = BTreeMap::from([(1, 1), (2, 2), (3, 3), (4, 4), (5, 5)]);
    for (_, v) in map.range_mut(2..=4) {
        *v *= 10;
    }
    let mut copy = map.clone();
    if let Some((_, v)) = copy.range_mut(..).next_back() {
        *v = 99;
    }
    vec![
        format!("{map:?}"),
        format!("{copy:?}"),
        format!("{:?}", map.range_mut(10..).next()),
        format!("{}", btree_map::RangeMut::<i32, i32>::default().count()),
        format!("{:?}", map.range_mut(1..2).min().map(|(&k, v)| (k, *v))),
        format!("{:?}", {
            let mut one = BTreeMap::from([(0, 0)]);
            one.range_mut(..).for_each(|(_, v)| *v = 8);
            one
        }),
    ]
}

fn t_btree_map_entry_or() -> Vec<String> {
    let mut map: BTreeMap<&str, i32> = BTreeMap::new();
    *map.entry("a").or_insert(1) += 1;
    map.entry("b").or_insert_with(|| 7);
    map.entry("c").or_insert_with_key(|k| k.len() as i32);
    *map.entry("d").or_default() += 4;
    map.entry("a").or_insert(99);
    map.entry("b").and_modify(|v| *v *= 2).or_insert(0);
    map.entry("e").and_modify(|v| *v = 1).or_insert(5);
    let key = map.entry("c").key().to_string();
    vec![
        format!("{map:?}"),
        format!("{key}"),
        format!("{:?}", map.entry("z").key()),
        format!("{:?}", map.get("d")),
        format!("{:?}", map.entry("a").or_insert_with_key(|_| 0)),
        format!("{:?}", {
            let mut empty: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
            empty.entry(1).or_default().push(3);
            empty
        }),
    ]
}

fn t_btree_map_entry_occupied() -> Vec<String> {
    let mut map = BTreeMap::from([(1, "a"), (2, "b"), (3, "c")]);
    let occupied = match map.entry(2) {
        BEntry::Occupied(mut entry) => {
            let key = *entry.key();
            let got = *entry.get();
            *entry.get_mut() = "B";
            let old = entry.insert("bb");
            format!("{key} {got} {old} {}", entry.get())
        }
        BEntry::Vacant(_) => "vacant".into(),
    };
    let removed = match map.entry(1) {
        BEntry::Occupied(entry) => format!("{:?}", entry.remove_entry()),
        BEntry::Vacant(_) => "vacant".into(),
    };
    let gone = match map.entry(3) {
        BEntry::Occupied(entry) => entry.remove(),
        BEntry::Vacant(_) => "none",
    };
    let into = match map.entry(2) {
        BEntry::Occupied(entry) => {
            *entry.into_mut() = "Z";
            "into"
        }
        BEntry::Vacant(_) => "vacant",
    };
    let inserted = map.entry(4).insert_entry("d");
    vec![
        format!("{occupied}"),
        format!("{removed} {gone} {into}"),
        format!("{:?} {:?}", inserted.key(), inserted.get()),
        format!("{map:?}"),
        format!("{:?}", map.entry(2).insert_entry("y").get()),
        format!("{map:?}"),
    ]
}

fn t_btree_map_entry_vacant() -> Vec<String> {
    let mut map: BTreeMap<String, i32> = BTreeMap::new();
    let vacant = match map.entry("k".into()) {
        BEntry::Vacant(entry) => {
            let key = entry.key().clone();
            let value = *entry.insert(4);
            format!("{key} {value}")
        }
        BEntry::Occupied(_) => "occupied".into(),
    };
    let recovered = match map.entry("gone".into()) {
        BEntry::Vacant(entry) => entry.into_key(),
        BEntry::Occupied(_) => "no".into(),
    };
    let occupied = match map.entry("n".into()) {
        BEntry::Vacant(entry) => {
            let entry = entry.insert_entry(9);
            format!("{} {}", entry.key(), entry.get())
        }
        BEntry::Occupied(_) => "occupied".into(),
    };
    vec![
        format!("{vacant}"),
        format!("{recovered}"),
        format!("{occupied}"),
        format!("{map:?}"),
        format!("{:?}", match BTreeMap::<i32, i32>::new().entry(0) {
            BEntry::Vacant(entry) => Some(*entry.key()),
            BEntry::Occupied(_) => None,
        }),
    ]
}

fn t_btree_map_retain() -> Vec<String> {
    let mut map = BTreeMap::from([(1, 1), (2, 2), (3, 3), (4, 4), (-1, 9)]);
    map.retain(|k, v| {
        *v += 1;
        k % 2 != 0
    });
    let mut empty: BTreeMap<i32, i32> = BTreeMap::new();
    empty.retain(|_, _| false);
    let mut one = BTreeMap::from([(0, 0)]);
    one.retain(|_, v| *v == 0);
    vec![
        format!("{map:?}"),
        format!("{} {}", empty.len(), empty.is_empty()),
        format!("{one:?}"),
        format!("{:?}", {
            let mut all = BTreeMap::from([("a", 1), ("b", 2)]);
            all.retain(|k, _| k.starts_with('a'));
            all
        }),
        format!("{:?}", {
            let mut keep = map.clone();
            keep.retain(|_, _| true);
            keep
        }),
    ]
}

fn t_btree_map_extract_if() -> Vec<String> {
    let mut map: BTreeMap<_, _> = (0..8).map(|x| (x, x * 10)).collect();
    let evens: BTreeMap<_, _> = map.extract_if(.., |k, _| k % 2 == 0).collect();
    let mut ranged = BTreeMap::from([(1, 1), (2, 2), (3, 3), (4, 4), (5, 5)]);
    let taken: Vec<_> = ranged.extract_if(2..=4, |_, v| {
        *v += 10;
        *v > 12
    }).collect();
    let mut partial = BTreeMap::from([(1, 1), (2, 2), (3, 3)]);
    let first = {
        let mut it = partial.extract_if(.., |_, _| true);
        let hint = it.size_hint();
        (it.next(), hint)
    };
    vec![
        format!("{evens:?} {map:?}"),
        format!("{taken:?} {ranged:?}"),
        format!("{first:?} {partial:?}"),
        format!("{:?}", BTreeMap::<i32, i32>::new().extract_if(.., |_, _| true).count()),
        format!("{:?}", {
            let mut one = BTreeMap::from([(9, 9)]);
            let got: Vec<_> = one.extract_if(9..=9, |k, v| k == v).collect();
            (got, one)
        }),
        format!("{:?}", {
            let mut m = BTreeMap::from([(-2, 1), (0, 2), (3, 3)]);
            m.extract_if(.., |k, _| *k < 0).for_each(drop);
            m
        }),
    ]
}

fn t_btree_map_append_split() -> Vec<String> {
    let mut left = BTreeMap::from([(1, 'a'), (2, 'b'), (3, 'c')]);
    let mut right = BTreeMap::from([(3, 'C'), (4, 'd')]);
    left.append(&mut right);
    let mut map = BTreeMap::from([(1, 1), (3, 3), (5, 5), (7, 7)]);
    let high = map.split_off(&5);
    let none = BTreeMap::<i32, i32>::new().split_off(&0);
    let mut all = BTreeMap::from([(1, 1), (2, 2)]);
    let empty_high = all.split_off(&9);
    vec![
        format!("{left:?} {right:?}"),
        format!("{map:?} {high:?}"),
        format!("{none:?} {all:?} {empty_high:?}"),
        format!("{:?}", {
            let mut a = BTreeMap::from([(1, 1)]);
            let mut b = BTreeMap::new();
            a.append(&mut b);
            a
        }),
        format!("{:?}", {
            let mut m = BTreeMap::from([(-3, 1), (0, 2), (4, 3)]);
            let tail = m.split_off(&0);
            (m, tail)
        }),
    ]
}

fn t_btree_set_build() -> Vec<String> {
    let empty: BTreeSet<i32> = BTreeSet::new();
    let mut set = BTreeSet::from([3, 1, 2, 1]);
    let fresh = (set.insert(4), set.insert(2));
    let cloned = set.clone();
    let mut other = BTreeSet::new();
    other.clone_from(&cloned);
    set.clear();
    vec![
        format!("{} {} {:?}", empty.len(), empty.is_empty(), empty.first()),
        format!("{cloned:?} {fresh:?}"),
        format!("{other:?} {}", other == cloned),
        format!("{} {} {:?}", set.len(), set.is_empty(), set.contains(&1)),
        format!("{:?}", BTreeSet::<i32>::default()),
        format!("{:?}", [-1, 0, -1, 2].into_iter().collect::<BTreeSet<_>>()),
    ]
}

fn t_btree_set_recover() -> Vec<String> {
    let mut set = BTreeSet::from(["ana".to_string(), "leo".to_string(), "ñandú".to_string()]);
    let got = set.get("leo").cloned();
    let missing = set.get("zoe").cloned();
    let replaced = set.replace("leo".to_string());
    let taken = set.take("ana");
    let absent = set.take("nobody");
    let removed = (set.remove("ñandú"), set.remove("ñandú"));
    vec![
        format!("{got:?} {missing:?}"),
        format!("{replaced:?} {taken:?} {absent:?}"),
        format!("{removed:?} {set:?}"),
        format!("{} {}", set.contains("leo"), set.contains("")),
        format!("{:?}", BTreeSet::from([1, 2]).get(&2)),
        format!("{:?}", {
            let mut nums = BTreeSet::from([1, 2, 3]);
            (nums.replace(2), nums)
        }),
    ]
}

fn t_btree_set_range() -> Vec<String> {
    let set = BTreeSet::from([1, 3, 5, 7, 9]);
    let words = BTreeSet::from(["α", "m", "ñ", "z"]);
    let closed: Vec<_> = set.range(3..=7).copied().collect();
    let bounds: Vec<_> = set.range((Excluded(3), Included(7))).copied().collect();
    let rev: Vec<_> = set.range(..).rev().copied().collect();
    let cloned = set.range(1..6).clone().collect::<Vec<_>>();
    vec![
        format!("{closed:?} {bounds:?}"),
        format!("{rev:?} {cloned:?}"),
        format!("{:?}", words.range("m".."z").copied().collect::<Vec<_>>()),
        format!("{:?}", BTreeSet::<i32>::new().range(..).next()),
        format!("{:?}", set.range(4..4).copied().collect::<Vec<_>>()),
        format!("{:?}", set.iter().min()),
        format!("{:?}", set.range(2..8).max()),
        format!("{}", btree_set_default_count()),
    ]
}

fn btree_set_default_count() -> usize {
    std::collections::btree_set::Range::<i32>::default().count()
}

fn t_btree_set_ops() -> Vec<String> {
    let a = BTreeSet::from([1, 2, 3, 4]);
    let b = BTreeSet::from([3, 4, 5]);
    let empty: BTreeSet<i32> = BTreeSet::new();
    vec![
        format!("{:?}", a.difference(&b).copied().collect::<Vec<_>>()),
        format!("{:?}", a.intersection(&b).copied().collect::<Vec<_>>()),
        format!("{:?}", a.union(&b).copied().collect::<Vec<_>>()),
        format!("{:?}", a.symmetric_difference(&b).copied().collect::<Vec<_>>()),
        format!("{} {} {}", a.is_disjoint(&b), a.is_subset(&b), a.is_superset(&b)),
        format!("{} {} {}", empty.is_subset(&a), a.is_superset(&empty), empty.is_disjoint(&a)),
        format!("{} {}", a.is_subset(&a), a.intersection(&empty).count()),
        format!("{:?}", a.difference(&a).count()),
    ]
}

fn t_btree_set_bitops() -> Vec<String> {
    let a = BTreeSet::from([1, 2, 3]);
    let b = BTreeSet::from([3, 4]);
    let empty: BTreeSet<i32> = BTreeSet::new();
    vec![
        format!("{:?}", &a & &b),
        format!("{:?}", &a | &b),
        format!("{:?}", &a ^ &b),
        format!("{:?}", &a - &b),
        format!("{:?} {:?}", &a & &empty, &empty | &b),
        format!("{:?}", &a - &a),
    ]
}

fn t_btree_set_retain_extract() -> Vec<String> {
    let mut set: BTreeSet<_> = (0..8).collect();
    set.retain(|v| v % 2 == 0);
    let mut more: BTreeSet<_> = (0..8).collect();
    let odds: BTreeSet<_> = more.extract_if(.., |v| v % 2 == 1).collect();
    let mut ranged = BTreeSet::from([1, 2, 3, 4, 5]);
    let taken: Vec<_> = ranged.extract_if(2..=4, |v| *v != 3).collect();
    let mut partial = BTreeSet::from([1, 2, 3]);
    let first = {
        let mut it = partial.extract_if(.., |_| true);
        it.next()
    };
    vec![
        format!("{set:?}"),
        format!("{odds:?} {more:?}"),
        format!("{taken:?} {ranged:?}"),
        format!("{first:?} {partial:?}"),
        format!("{:?}", BTreeSet::<i32>::new().extract_if(.., |_| true).count()),
        format!("{:?}", {
            let mut one = BTreeSet::from([-1, 0, 1]);
            one.extract_if(.., |v| *v < 0).for_each(drop);
            one
        }),
    ]
}

fn t_btree_set_append_split() -> Vec<String> {
    let mut left = BTreeSet::from([1, 2, 3]);
    let mut right = BTreeSet::from([3, 4, 5]);
    left.append(&mut right);
    let mut set = BTreeSet::from([1, 3, 5, 7]);
    let high = set.split_off(&5);
    let mut all = BTreeSet::from([1, 2]);
    let none = all.split_off(&9);
    vec![
        format!("{left:?} {right:?}"),
        format!("{set:?} {high:?}"),
        format!("{all:?} {none:?}"),
        format!("{:?}", {
            let mut a = BTreeSet::from([1]);
            a.append(&mut BTreeSet::new());
            a
        }),
        format!("{:?}", {
            let mut s = BTreeSet::from([-2, 0, 3]);
            let tail = s.split_off(&0);
            (s, tail)
        }),
    ]
}

fn t_hash_map_build() -> Vec<String> {
    let empty: HashMap<i32, i32> = HashMap::new();
    let mut map = HashMap::with_capacity(4);
    map.insert(3, "c");
    map.insert(1, "a");
    let old = map.insert(1, "z");
    let cloned = map.clone();
    let mut other = HashMap::new();
    other.clone_from(&cloned);
    map.clear();
    vec![
        format!("{} {}", empty.len(), empty.is_empty()),
        format!("{:?} {old:?}", sorted_map(&cloned)),
        format!("{:?} {}", sorted_map(&other), other == cloned),
        format!("{} {} {:?}", map.len(), map.is_empty(), map.get(&1)),
        format!("{:?}", sorted_map(&HashMap::<i32, i32>::default())),
        format!("{:?}", sorted_map(&[(0, 1), (-2, 2), (0, 9)].into_iter().collect::<HashMap<_, _>>())),
    ]
}

fn t_hash_map_lookup() -> Vec<String> {
    let mut map = HashMap::from([("ana".to_string(), 1), ("leo".to_string(), 2), ("ñandú".to_string(), 3)]);
    *map.get_mut("leo").unwrap() += 10;
    let missing = map.get_mut("zoe").is_none();
    let gone = map.remove("ana");
    let pair = map.remove_entry("ñandú");
    vec![
        format!("{:?} {:?}", map.get("leo"), map.get("nobody")),
        format!("{:?}", map.get_key_value("leo")),
        format!("{} {} {missing}", map.contains_key("leo"), map.contains_key("")),
        format!("{}", map["leo"]),
        format!("{gone:?} {pair:?}"),
        format!("{:?}", sorted_map_str(&map)),
    ]
}

fn sorted_map_str(map: &HashMap<String, i32>) -> Vec<(String, i32)> {
    let mut items: Vec<_> = map.iter().map(|(k, &v)| (k.clone(), v)).collect();
    items.sort();
    items
}

fn sorted_map_ref<'a>(map: &'a HashMap<&'a str, i32, BuildHasherDefault<DefaultHasher>>) -> Vec<(&'a str, i32)> {
    let mut items: Vec<_> = map.iter().map(|(&k, &v)| (k, v)).collect();
    items.sort();
    items
}

fn sorted_map_ref_plain(map: &HashMap<&str, i32>) -> Vec<(String, i32)> {
    let mut items: Vec<_> = map.iter().map(|(&k, &v)| (k.to_string(), v)).collect();
    items.sort();
    items
}

fn t_hash_map_iters() -> Vec<String> {
    let mut map = HashMap::from([(1, 10), (2, 20), (3, 30)]);
    for (_, v) in map.iter_mut() {
        *v += 1;
    }
    for v in map.values_mut() {
        *v *= 2;
    }
    let mut keys: Vec<_> = map.keys().copied().collect();
    keys.sort();
    let mut values: Vec<_> = map.values().copied().collect();
    values.sort();
    let mut into_keys: Vec<_> = map.clone().into_keys().collect();
    into_keys.sort();
    let mut into_values: Vec<_> = map.clone().into_values().collect();
    into_values.sort();
    vec![
        format!("{keys:?} {values:?}"),
        format!("{:?}", sorted_map(&map)),
        format!("{into_keys:?} {into_values:?}"),
        format!("{} {}", map.iter().len(), map.keys().len()),
        format!("{}", hash_map::Iter::<i32, i32>::default().count()),
        format!("{:?}", {
            let mut copy = map.clone();
            for (k, v) in &mut copy {
                *v += *k;
            }
            sorted_map(&copy)
        }),
        format!("{}", HashMap::<i32, i32>::new().values().len()),
    ]
}

fn t_hash_map_drain() -> Vec<String> {
    let mut map = HashMap::from([(1, 1), (2, 2), (3, 3)]);
    let mut drained: Vec<_> = map.drain().collect();
    drained.sort();
    let mut partial = HashMap::from([(4, 4), (5, 5)]);
    let first = {
        let mut it = partial.drain();
        let n = it.len();
        (n, it.next().is_some())
    };
    vec![
        format!("{drained:?} {} {}", map.len(), map.is_empty()),
        format!("{first:?} {} {}", partial.len(), partial.is_empty()),
        format!("{:?}", HashMap::<i32, i32>::new().drain().count()),
        format!("{:?}", {
            let mut one = HashMap::from([(9, 8)]);
            let items: Vec<_> = one.drain().collect();
            (items, one.len())
        }),
    ]
}

fn t_hash_map_retain_extract() -> Vec<String> {
    let mut map: HashMap<_, _> = (0..6).map(|x| (x, x * 10)).collect();
    map.retain(|k, v| {
        *v += 1;
        k % 2 == 0
    });
    let mut more: HashMap<_, _> = (0..6).map(|x| (x, x)).collect();
    let mut extracted: Vec<_> = more.extract_if(|k, v| {
        *v += 100;
        k % 2 == 1
    }).collect();
    extracted.sort();
    let mut partial = HashMap::from([(1, 1), (2, 2), (3, 3)]);
    let first = {
        let mut it = partial.extract_if(|_, _| true);
        it.next().is_some()
    };
    vec![
        format!("{:?}", sorted_map(&map)),
        format!("{extracted:?} {:?}", sorted_map(&more)),
        format!("{first} {}", partial.len()),
        format!("{}", HashMap::<i32, i32>::new().extract_if(|_, _| true).count()),
        format!("{:?}", {
            let mut one = HashMap::from([(-1, 1), (0, 2)]);
            one.extract_if(|k, _| *k < 0).for_each(drop);
            sorted_map(&one)
        }),
        format!("{:?}", {
            let mut keep = map.clone();
            keep.retain(|_, _| true);
            sorted_map(&keep)
        }),
    ]
}

fn t_hash_map_traits() -> Vec<String> {
    let a = HashMap::from([(1, 1), (2, 2)]);
    let b = HashMap::from([(2, 2), (1, 1)]);
    let c = HashMap::from([(1, 1), (2, 3)]);
    let mut ext = HashMap::new();
    ext.extend([(2, 20), (1, 10)]);
    ext.extend([(&1, &11), (&3, &30)]);
    vec![
        format!("{} {} {}", a == b, a == c, a != c),
        format!("{:?}", sorted_map(&ext)),
        format!("{}", HashMap::<i32, i32>::new() == HashMap::default()),
        format!("{:?}", sorted_map(&a)),
        format!("{}", a.len() == b.len()),
    ]
}

fn t_hash_set_build() -> Vec<String> {
    let empty: HashSet<i32> = HashSet::new();
    let mut set = HashSet::with_capacity(4);
    let fresh = (set.insert(3), set.insert(1), set.insert(3));
    let cloned = set.clone();
    let mut other = HashSet::new();
    other.clone_from(&cloned);
    set.clear();
    vec![
        format!("{} {}", empty.len(), empty.is_empty()),
        format!("{:?} {fresh:?}", sorted_set(&cloned)),
        format!("{:?} {}", sorted_set(&other), other == cloned),
        format!("{} {} {}", set.len(), set.is_empty(), set.contains(&1)),
        format!("{:?}", sorted_set(&HashSet::<i32>::default())),
        format!("{:?}", sorted_set(&[-1, 0, -1, 2].into_iter().collect::<HashSet<_>>())),
    ]
}

fn t_hash_set_recover() -> Vec<String> {
    let mut set = HashSet::from(["ana".to_string(), "leo".to_string(), "ñandú".to_string()]);
    let got = set.get("leo").cloned();
    let missing = set.get("zoe").cloned();
    let replaced = set.replace("leo".to_string());
    let taken = set.take("ana");
    let absent = set.take("nobody");
    let removed = (set.remove("ñandú"), set.remove("ñandú"));
    let mut left: Vec<_> = set.iter().cloned().collect();
    left.sort();
    vec![
        format!("{got:?} {missing:?}"),
        format!("{replaced:?} {taken:?} {absent:?}"),
        format!("{removed:?} {left:?}"),
        format!("{} {}", set.contains("leo"), set.contains("")),
        format!("{:?}", HashSet::from([1, 2]).get(&2).copied()),
        format!("{:?}", {
            let mut nums = HashSet::from([1, 2, 3]);
            let old = nums.replace(2);
            (old, sorted_set(&nums))
        }),
    ]
}

fn t_hash_set_ops() -> Vec<String> {
    let a = HashSet::from([1, 2, 3, 4]);
    let b = HashSet::from([3, 4, 5]);
    let empty: HashSet<i32> = HashSet::new();
    let mut diff: Vec<_> = a.difference(&b).copied().collect();
    diff.sort();
    let mut inter: Vec<_> = a.intersection(&b).copied().collect();
    inter.sort();
    let mut union: Vec<_> = a.union(&b).copied().collect();
    union.sort();
    let mut sym: Vec<_> = a.symmetric_difference(&b).copied().collect();
    sym.sort();
    vec![
        format!("{diff:?} {inter:?}"),
        format!("{union:?} {sym:?}"),
        format!("{} {} {}", a.is_disjoint(&b), a.is_subset(&b), a.is_superset(&b)),
        format!("{} {} {}", empty.is_subset(&a), a.is_superset(&empty), empty.is_disjoint(&a)),
        format!("{} {}", a.is_subset(&a), a.intersection(&empty).count()),
        format!("{}", a.difference(&a).count()),
        format!("{:?}", sorted_set(&a.union(&empty).copied().collect())),
    ]
}

fn t_hash_set_bitops() -> Vec<String> {
    let a = HashSet::from([1, 2, 3]);
    let b = HashSet::from([3, 4]);
    let empty: HashSet<i32> = HashSet::new();
    vec![
        format!("{:?}", sorted_set(&(&a & &b))),
        format!("{:?}", sorted_set(&(&a | &b))),
        format!("{:?}", sorted_set(&(&a ^ &b))),
        format!("{:?}", sorted_set(&(&a - &b))),
        format!("{:?} {:?}", sorted_set(&(&a & &empty)), sorted_set(&(&empty | &b))),
        format!("{:?}", sorted_set(&(&a - &a))),
    ]
}

fn t_hash_set_retain_extract() -> Vec<String> {
    let mut set: HashSet<_> = (0..6).collect();
    set.retain(|v| v % 2 == 0);
    let mut more: HashSet<_> = (0..6).collect();
    let mut odds: Vec<_> = more.extract_if(|v| v % 2 == 1).collect();
    odds.sort();
    let mut drained: Vec<_> = HashSet::from([1, 2, 3]).drain().collect();
    drained.sort();
    let mut partial = HashSet::from([4, 5, 6]);
    let first = {
        let mut it = partial.extract_if(|_| true);
        it.next().is_some()
    };
    vec![
        format!("{:?}", sorted_set(&set)),
        format!("{odds:?} {:?}", sorted_set(&more)),
        format!("{drained:?}"),
        format!("{first} {}", partial.len()),
        format!("{}", HashSet::<i32>::new().extract_if(|_| true).count()),
        format!("{:?}", {
            let mut one = HashSet::from([-1, 0, 1]);
            one.extract_if(|v| *v < 0).for_each(drop);
            sorted_set(&one)
        }),
        format!("{}", HashSet::<i32>::new().drain().count()),
    ]
}

fn t_hash_set_traits() -> Vec<String> {
    let a = HashSet::from([1, 2, 3]);
    let b = HashSet::from([3, 2, 1]);
    let c = HashSet::from([1, 2, 4]);
    let mut ext = HashSet::new();
    ext.extend([2, 1]);
    ext.extend([&1, &3]);
    let mut words: Vec<_> = HashSet::from(["ñ", "a", "α"]).into_iter().collect();
    words.sort();
    vec![
        format!("{} {} {}", a == b, a == c, a != c),
        format!("{:?}", sorted_set(&ext)),
        format!("{}", HashSet::<i32>::new() == HashSet::default()),
        format!("{words:?}"),
        format!("{}", (&a).into_iter().copied().sum::<i32>()),
        format!("{:?}", sorted_set(&a)),
        format!("{}", a.len() == b.len()),
    ]
}

fn t_hash_map_edges() -> Vec<String> {
    let mut map = HashMap::new();
    map.insert(-10, "neg");
    map.insert(0, "zero");
    map.insert(10, "pos");
    let words = HashMap::from([("α", 1), ("ñ", 2), ("z", 3)]);
    let mut word_items: Vec<_> = words.iter().map(|(&k, &v)| (k, v)).collect();
    word_items.sort();
    vec![
        format!("{:?}", sorted_map_vals(&map)),
        format!("{word_items:?} {:?}", words.get("ñ")),
        format!("{:?}", HashMap::<i32, i32>::new().iter().next()),
        format!("{:?}", {
            let one = HashMap::from([(i32::MIN, i32::MAX)]);
            one.get(&i32::MIN).copied()
        }),
        format!("{} {}", map.contains_key(&-10), map.contains_key(&1)),
        format!("{:?}", HashMap::from([((), "unit")]).get(&()).copied()),
    ]
}

fn sorted_map_vals(map: &HashMap<i32, &str>) -> Vec<(i32, String)> {
    let mut items: Vec<_> = map.iter().map(|(&k, &v)| (k, v.to_string())).collect();
    items.sort();
    items
}

pub fn lines() -> Vec<String> {
    [
        t_btree_map_build(),
        t_btree_map_lookup(),
        t_btree_map_remove(),
        t_btree_map_iters(),
        t_btree_map_range(),
        t_btree_map_range_mut(),
        t_btree_map_entry_or(),
        t_btree_map_entry_occupied(),
        t_btree_map_entry_vacant(),
        t_btree_map_retain(),
        t_btree_map_extract_if(),
        t_btree_map_append_split(),
        t_btree_set_build(),
        t_btree_set_recover(),
        t_btree_set_range(),
        t_btree_set_ops(),
        t_btree_set_bitops(),
        t_btree_set_retain_extract(),
        t_btree_set_append_split(),
        t_hash_map_build(),
        t_hash_map_lookup(),
        t_hash_map_iters(),
        t_hash_map_drain(),
        t_hash_map_retain_extract(),
        t_hash_map_traits(),
        t_hash_set_build(),
        t_hash_set_recover(),
        t_hash_set_ops(),
        t_hash_set_bitops(),
        t_hash_set_retain_extract(),
        t_hash_set_traits(),
        t_hash_map_edges(),
    ]
    .concat()
}
