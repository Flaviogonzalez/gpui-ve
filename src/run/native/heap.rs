//! `BinaryHeap`, in the same order as the one of Rust, because it can be seen.

use std::{cmp::Ordering, rc::Rc};

use crate::run::{
    eval::{Machine, Result},
    ty::ANY,
    value::{Kind, List, Value, Values, item},
};

impl<'a> Machine<'a> {
    pub fn heap(&mut self, mut all: Values<'a>) -> Result<'a> {
        self.heaped(&mut all)?;
        Ok(Value::of_kind(Kind::Heap, all))
    }

    fn heaped(&mut self, all: &mut [Value<'a>]) -> Result<'a, ()> {
        for at in (0..all.len() / 2).rev() {
            self.goes_down(all, at)?;
        }
        Ok(())
    }

    /// The ones from `start` on are new.
    fn heaped_from(&mut self, all: &mut [Value<'a>], start: usize) -> Result<'a, ()> {
        let (size, more) = (all.len(), all.len() - start);
        if more == 0 {
            return Ok(());
        }
        let is_cheaper = match size {
            _ if start < more => true,
            ..=2048 => 2 * size < more * start.ilog2() as usize,
            _ => 2 * size < more * 11,
        };
        if is_cheaper {
            return self.heaped(all);
        }
        for at in start..size {
            self.goes_up(all, 0, at)?;
        }
        Ok(())
    }

    fn goes_up(&mut self, all: &mut [Value<'a>], start: usize, mut at: usize) -> Result<'a, ()> {
        while at > start {
            let parent = (at - 1) / 2;
            if self.compare(&all[at], &all[parent])? != Some(Ordering::Greater) {
                break;
            }
            all.swap(at, parent);
            at = parent;
        }
        Ok(())
    }

    /// The biggest of the two that are under it.
    fn child(&mut self, all: &[Value<'a>], at: usize) -> Result<'a, Option<usize>> {
        let one = 2 * at + 1;
        Ok(match all.get(one..) {
            None | Some([]) => None,
            Some([_]) => Some(one),
            Some([left, right, ..]) => {
                let is_left = self.compare(left, right)? == Some(Ordering::Greater);
                Some(one + usize::from(!is_left))
            }
        })
    }

    fn goes_down(&mut self, all: &mut [Value<'a>], mut at: usize) -> Result<'a, ()> {
        while let Some(under) = self.child(all, at)? {
            if self.compare(&all[at], &all[under])? != Some(Ordering::Less) {
                break;
            }
            all.swap(at, under);
            at = under;
        }
        Ok(())
    }

    fn first_out(&mut self, all: &mut Values<'a>) -> Result<'a, Option<Value<'a>>> {
        if all.is_empty() {
            return Ok(None);
        }
        let first = all.swap_remove(0);
        // Down to the end and back, because the last one is almost always small.
        let mut at = 0;
        while let Some(under) = self.child(all, at)? {
            all.swap(at, under);
            at = under;
        }
        self.goes_up(all, 0, at)?;
        Ok(Some(first))
    }

    pub fn heap_method(
        &mut self,
        list: &Rc<List<'a>>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let mut all = list.all();
        // The one of a `peek_mut` could have changed.
        if let Some(under) = self.child(&all, 0)?
            && self.compare(&all[0], &all[under])? == Some(Ordering::Less)
        {
            self.goes_down(&mut all, 0)?;
            list.put_all(all.clone());
        }
        let size = all.len();
        let gives = match (name, given) {
            ("peek_mut", []) => {
                return Ok(Some(Value::option((size > 0).then(|| item(list, 0)))));
            }
            ("peek", []) => return Ok(Some(Value::option(all.first().cloned()))),
            ("into_vec", []) => return Ok(Some(Value::list(all))),
            ("into_sorted_vec", []) => {
                for end in (1..size).rev() {
                    all.swap(0, end);
                    self.goes_down(&mut all[..end], 0)?;
                }
                return Ok(Some(Value::list(all)));
            }
            ("push", [value]) => {
                all.push(value.clone());
                self.goes_up(&mut all, 0, size)?;
                Value::Unit
            }
            ("pop", []) => Value::option(self.first_out(&mut all)?),
            ("append", [other]) => {
                if let Value::List(other) = other.read() {
                    let mut more = other.change(std::mem::take);
                    if size < more.len() {
                        std::mem::swap(&mut all, &mut more);
                    }
                    let start = all.len();
                    all.extend(more);
                    self.heaped_from(&mut all, start)?;
                }
                Value::Unit
            }
            ("extend", [more]) => {
                all.extend(self.values(more)?.unwrap_or_default());
                self.heaped_from(&mut all, size)?;
                Value::Unit
            }
            ("retain", [by]) => {
                let mut kept = Vec::new();
                let mut first = None;
                for (index, value) in all.into_iter().enumerate() {
                    if self.call(by, vec![value.clone()], &ANY)?.truth() == Some(true) {
                        kept.push(value);
                    } else {
                        first.get_or_insert(index);
                    }
                }
                let start = first.unwrap_or(kept.len());
                self.heaped_from(&mut kept, start)?;
                all = kept;
                Value::Unit
            }
            _ => return Ok(None),
        };
        list.put_all(all);
        Ok(Some(gives))
    }
}
