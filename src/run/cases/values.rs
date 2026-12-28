use std::mem;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Dot { x: i32, tail: [i32; 2] }
#[derive(Clone, Debug, Default)]
struct Node { name: String, kids: Vec<Node> }
#[derive(Debug, Clone, Copy)]
enum Turtle { At { x: i32, y: i32 }, Gone }
impl Turtle { fn go(&mut self, by: i32) { if let Turtle::At { x, y } = self { *x += by; if *x > 5 { *y = by; } if by == 9 { *self = Turtle::Gone; } } } }

fn grow(list: &mut Vec<i32>) { list.push(1); more(list); list.push(3); }
fn more(list: &mut Vec<i32>) { list.push(2); }
fn fill(cells: &mut [i32]) { for (index, it) in cells.iter_mut().enumerate() { *it += index as i32; } }
fn board(cells: &mut [[u8; 3]; 2]) { mark(cells, 1); cells[0][2] = 5; }
fn mark(cells: &mut [[u8; 3]; 2], at: usize) { cells[at][at] = 9; }
fn bump(it: &mut i32) -> &mut i32 { *it += 1; it }
fn largest<'a>(a: &'a mut Dot, b: &'a mut Dot) -> &'a mut Dot { if a.x > b.x { a } else { b } }
fn deepest(node: &mut Node) -> &mut Node { if node.kids.is_empty() { node } else { deepest(node.kids.last_mut().unwrap()) } }
fn consume(mut dot: Dot) -> i32 { dot.x = 99; dot.tail[0] = 50; dot.x + dot.tail[0] }

pub fn lines() -> Vec<String> {
    let mut a = [1, 2, 3];
    let mut b = a; b[0] = 9;
    let mut dot = Dot { x: 1, tail: [2, 3] };
    let mut other = dot; other.x = 5; other.tail[1] = 7;
    let eaten = consume(dot);
    let mut dots = [dot; 2]; dots[0].x = 40; let copied = dots[0]; dots[0].x = 41;
    let mut list = Vec::new(); grow(&mut list);
    let mut cells = vec![10, 10, 10, 10]; fill(&mut cells[1..3]);
    let mut grid = [[0; 3]; 2]; board(&mut grid); let snapshot = grid; grid[0][0] = 1;
    let mut n = 1; *bump(bump(&mut n)) += 10;
    largest(&mut dot, &mut other).x = 100;
    let mut root = Node { name: "r".into(), kids: vec![Node { name: "k".into(), kids: vec![] }] };
    deepest(&mut root).kids.push(Node { name: "deep".into(), ..Default::default() });
    deepest(&mut root).name.push('!');
    let copy = { let mut it = root.clone(); it.kids.clear(); it.name += "2"; it };
    let (mut p, mut q) = (1, 2); mem::swap(&mut p, &mut q); (p, q) = (p * 10, q * 10);
    let (l, r) = cells.split_at_mut(2); l[0] = r[1]; mem::swap(&mut l[1], &mut r[0]);
    let old = mem::replace(&mut cells[3], 77); let taken = mem::take(&mut list);
    let mut turtle = Turtle::At { x: 4, y: 0 }; turtle.go(3); let was = turtle; turtle.go(9);
    let mut word = String::from("ab"); { let w = &mut word; w.push('c'); w.insert(0, '>'); *w += "d"; }
    let mut slot = Some(3); if let Some(it) = &mut slot { *it += 1; } if let Some(it) = slot.as_mut() { *it *= 2; }
    let mut tuple = (1, [0; 2]); tuple.0 += 5; tuple.1[1] = 8; let (ref mut t0, _) = tuple; *t0 += 1;
    let mut nested = vec![vec![1], vec![2]]; for row in &mut nested { row.push(0); for it in row.iter_mut() { *it += 1; } } nested[1][0] = 50;
    let mut pairs = vec![(1, "a"), (2, "b")]; for (n, _) in &mut pairs { *n *= 3; } for pair in pairs.iter_mut() { pair.0 += 1; }
    a.swap(0, 2);
    let c = a.map(|it| it * 2);
    vec![
        format!("{a:?} {b:?} {c:?}"),
        format!("{dot:?} {other:?} {eaten}"),
        format!("{:?} {:?}", dots[0].x, copied.x),
        format!("{taken:?} {list:?}"),
        format!("{cells:?} {old}"),
        format!("{grid:?} {snapshot:?}"),
        format!("{n} {p} {q}"),
        format!("{root:?} {copy:?}"),
        format!("{was:?} {turtle:?}"),
        format!("{word} {slot:?} {tuple:?}"),
        format!("{nested:?} {pairs:?}"),
    ]
}
