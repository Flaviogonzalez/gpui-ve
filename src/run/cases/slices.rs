pub fn lines() -> Vec<String> {
    let list = vec![5, 3, 8, 1, 9, 2];
    let mut v = list.clone(); v.retain(|it| it % 2 == 1); let mut w = list.clone(); w.remove(1); let gone = w.swap_remove(0); w.insert(1, 70);
    let mut d = vec![1, 1, 2, 2, 1]; d.dedup(); let mut e = list.clone(); let cut: Vec<_> = e.drain(1..3).collect(); let tail = e.split_off(2);
    let mut r = [1, 2, 3, 4, 5]; r.rotate_left(2); let mut s = list.clone(); s.sort_unstable_by(|a, b| b.cmp(a)); s.truncate(3); s.extend([0, 0]);
    let mut f = vec![0; 3]; f.fill(4); f.resize(5, 1); f[1..3].copy_from_slice(&[7, 8]); let mut g = vec![1.5, -0.5, 3.0]; g.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut h = vec![1, 2, 3, 4]; for pair in h.chunks_exact_mut(2) { pair.swap(0, 1); } h.reverse(); let mut k = vec![1, 2]; let mut l = vec![3]; k.append(&mut l); k.splice(0..1, [9, 9]);
    let sorted = { let mut it = list.clone(); it.sort(); it };
    let mut part = [1, 2, 3, 4]; for it in &mut part[1..3] { *it *= 10; }
    vec![
        format!("{part:?}"),
        format!("{:?} {:?} {:?} {:?}", &list[1..3], &list[..2], &list[4..], &list[..=1]),
        format!("{:?} {:?} {:?}", list.first(), list.last(), list.get(10)),
        format!("{:?} {:?}", list.get(1..3), list.get(4..9)),
        format!("{:?}", list.windows(2).map(|it| it[1] - it[0]).collect::<Vec<_>>()),
        format!("{:?} {:?}", list.chunks(4).collect::<Vec<_>>(), list.rchunks(4).next()),
        format!("{v:?} {w:?} {gone} {d:?} {e:?} {cut:?} {tail:?}"),
        format!("{r:?} {s:?} {f:?} {g:?} {h:?} {k:?} {l:?}"),
        format!("{:?} {:?} {:?}", sorted.binary_search(&5), sorted.binary_search(&4), sorted.partition_point(|it| *it < 4)),
        format!("{:?} {:?}", list.split_first(), list.split_last().map(|(it, rest)| (*it, rest.len()))),
        format!("{:?} {:?}", list.split_at(2), list.iter().rev().skip_while(|it| **it != 9).collect::<Vec<_>>()),
        format!("{:?}", list.split(|it| *it == 8).collect::<Vec<_>>()),
        format!("{} {} {}", list.contains(&8), list.starts_with(&[5, 3]), list.ends_with(&[1])),
        format!("{:?} {:?}", [1, 2].repeat(2), [vec![1], vec![2, 3]].concat()),
        format!("{:?} {}", [[1, 2], [3, 4]].iter().map(|it| it.iter().sum::<i32>()).collect::<Vec<_>>(), ["a", "b"].join("-")),
        format!("{:?} {}", list.iter().position(|it| *it == 1), [1, 2] < [1, 3]),
        format!("{:?}", { let mut it = vec!["bb", "a", "ccc"]; it.sort_by_key(|it| it.len()); it }),
        format!("{:?}", std::array::from_fn::<usize, 4, _>(|it| it * it)),
        format!("{:?}", list.iter().copied().reduce(i32::max)),
        format!("{:?}", [1, 1, 2].chunk_by(|a, b| a == b).map(|it| it.len()).collect::<Vec<_>>()),
        format!("{:?} {}", <[i32; 2]>::try_from(&list[..2]).unwrap(), list.is_sorted()),
        format!("{:?}", list.iter().rev().step_by(2).collect::<Vec<_>>()),
        format!("{:?}", list.first_chunk::<2>()),
    ]
}
