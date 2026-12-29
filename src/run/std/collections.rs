use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, LinkedList, VecDeque},
    ops::{Bound, RangeBounds},
    vec,
};

/// Each key is only looked at when it is asked for, so the rest stay if nobody goes on.
pub struct ExtractIf<'a, M, K, F> {
    from: &'a mut M,
    keys: vec::IntoIter<K>,
    takes: F,
}

impl<K, V> BTreeMap<K, V> {
    pub fn extract_if<F>(
        &mut self,
        range: impl RangeBounds<K>,
        takes: F,
    ) -> ExtractIf<'_, Self, K, F> {
        let keys: Vec<K> = self.range(range).map(|it| it.0.clone()).collect();
        ExtractIf {
            from: self,
            keys: keys.into_iter(),
            takes,
        }
    }
}

impl<K, V> HashMap<K, V> {
    pub fn extract_if<F>(&mut self, takes: F) -> ExtractIf<'_, Self, K, F> {
        let keys: Vec<K> = self.keys().cloned().collect();
        ExtractIf {
            from: self,
            keys: keys.into_iter(),
            takes,
        }
    }
}

impl<K, V, F> Iterator for ExtractIf<'_, BTreeMap<K, V>, K, F> {
    type Item = (K, V);

    fn next(&mut self) -> Option<(K, V)> {
        while let Some(key) = self.keys.next() {
            if (self.takes)(&key, self.from.get_mut(&key).unwrap()) {
                return self.from.remove_entry(&key);
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.keys.len()))
    }
}

/// The same, of a set.
pub struct TakeIf<'a, S, T, F> {
    from: &'a mut S,
    all: vec::IntoIter<T>,
    takes: F,
}

impl<T> BTreeSet<T> {
    pub fn extract_if<F>(
        &mut self,
        range: impl RangeBounds<T>,
        takes: F,
    ) -> TakeIf<'_, Self, T, F> {
        let all: Vec<T> = self.range(range).cloned().collect();
        TakeIf {
            from: self,
            all: all.into_iter(),
            takes,
        }
    }

    pub fn append(&mut self, other: &mut Self) {
        while let Some(it) = other.pop_first() {
            self.insert(it);
        }
    }

    pub fn split_off(&mut self, at: &T) -> Self {
        self.extract_if(at.., |_| true).collect()
    }

    pub fn replace(&mut self, it: T) -> Option<T> {
        let old = self.take(&it);
        self.insert(it);
        old
    }
}

impl<T> HashSet<T> {
    pub fn extract_if<F>(&mut self, takes: F) -> TakeIf<'_, Self, T, F> {
        let all: Vec<T> = self.iter().cloned().collect();
        TakeIf {
            from: self,
            all: all.into_iter(),
            takes,
        }
    }

    pub fn replace(&mut self, it: T) -> Option<T> {
        let old = self.take(&it);
        self.insert(it);
        old
    }
}

impl<S, T, F> Iterator for TakeIf<'_, S, T, F> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        while let Some(it) = self.all.next() {
            if (self.takes)(&it) {
                return self.from.take(&it);
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.all.len()))
    }
}

/// Those of a list go by where they are.
pub struct Extract<'a, L, F> {
    from: &'a mut L,
    at: usize,
    left: usize,
    takes: F,
}

impl<T, L, F> Iterator for Extract<'_, L, F> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        while self.left > 0 {
            self.left -= 1;
            if (self.takes)(&mut self.from[self.at]) {
                return Some(self.from.remove(self.at));
            }
            self.at += 1;
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.left))
    }
}

impl<T> Vec<T> {
    pub fn extract_if<F>(
        &mut self,
        range: impl RangeBounds<usize>,
        takes: F,
    ) -> Extract<'_, Self, F> {
        let start = match range.start_bound() {
            Bound::Included(it) => *it,
            Bound::Excluded(it) => *it + 1,
            Bound::Unbounded => 0,
        };
        let end = match range.end_bound() {
            Bound::Included(it) => *it + 1,
            Bound::Excluded(it) => *it,
            Bound::Unbounded => self.len(),
        };
        Extract {
            from: self,
            at: start,
            left: end - start,
            takes,
        }
    }

    pub fn push_mut(&mut self, it: T) -> &mut T {
        self.push(it);
        self.last_mut().unwrap()
    }

    pub fn insert_mut(&mut self, at: usize, it: T) -> &mut T {
        self.insert(at, it);
        &mut self[at]
    }

    pub fn pop_if(&mut self, is_it: impl FnOnce(&mut T) -> bool) -> Option<T> {
        if is_it(self.last_mut()?) {
            self.pop()
        } else {
            None
        }
    }
}

impl<T> LinkedList<T> {
    pub fn extract_if<F>(&mut self, takes: F) -> Extract<'_, Self, F> {
        Extract {
            at: 0,
            left: self.len(),
            from: self,
            takes,
        }
    }

    pub fn push_front_mut(&mut self, it: T) -> &mut T {
        self.push_front(it);
        self.front_mut().unwrap()
    }

    pub fn push_back_mut(&mut self, it: T) -> &mut T {
        self.push_back(it);
        self.back_mut().unwrap()
    }
}

impl<T> VecDeque<T> {
    pub fn pop_front_if(&mut self, is_it: impl FnOnce(&mut T) -> bool) -> Option<T> {
        if is_it(self.front_mut()?) {
            self.pop_front()
        } else {
            None
        }
    }

    pub fn pop_back_if(&mut self, is_it: impl FnOnce(&mut T) -> bool) -> Option<T> {
        if is_it(self.back_mut()?) {
            self.pop_back()
        } else {
            None
        }
    }

    pub fn push_front_mut(&mut self, it: T) -> &mut T {
        self.push_front(it);
        self.front_mut().unwrap()
    }

    pub fn push_back_mut(&mut self, it: T) -> &mut T {
        self.push_back(it);
        self.back_mut().unwrap()
    }

    pub fn insert_mut(&mut self, at: usize, it: T) -> &mut T {
        self.insert(at, it);
        &mut self[at]
    }

    /// The runner has them all together.
    pub fn as_slices(&self) -> (&[T], &[T]) {
        self.split_at(self.len())
    }

    pub fn as_mut_slices(&mut self) -> (&mut [T], &mut [T]) {
        self.split_at_mut(self.len())
    }

    pub fn retain_back(&mut self, count: usize) {
        self.drain(..self.len().saturating_sub(count));
    }
}
