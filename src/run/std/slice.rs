use std::ops::{Bound, RangeBounds};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GetDisjointMutError {
    IndexOutOfBounds,
    OverlappingIndices,
}

impl<T> [T] {
    pub fn array_windows<const N: usize>(&self) -> impl Iterator<Item = &[T; N]> {
        self.windows(N).map(|it| it.try_into().unwrap())
    }

    pub fn as_chunks<const N: usize>(&self) -> (&[[T; N]], &[T]) {
        let whole = self.len() / N * N;
        let chunks: Vec<[T; N]> = self[..whole].chunks(N).map(|it| it.try_into().unwrap()).collect();
        (chunks, &self[whole..])
    }

    pub fn as_rchunks<const N: usize>(&self) -> (&[T], &[[T; N]]) {
        let rest = self.len() % N;
        let chunks: Vec<[T; N]> = self[rest..].chunks(N).map(|it| it.try_into().unwrap()).collect();
        (&self[..rest], chunks)
    }

    pub fn as_flattened(&self) -> &[T] {
        self.concat()
    }

    pub fn split_first_chunk<const N: usize>(&self) -> Option<(&[T; N], &[T])> {
        if self.len() < N {
            return None;
        }
        let (first, rest) = self.split_at(N);
        Some((first.try_into().unwrap(), rest))
    }

    pub fn split_last_chunk<const N: usize>(&self) -> Option<(&[T], &[T; N])> {
        if self.len() < N {
            return None;
        }
        let (rest, last) = self.split_at(self.len() - N);
        Some((rest, last.try_into().unwrap()))
    }

    pub fn trim_ascii_start(&self) -> &[u8] {
        let start = self.iter().position(|it| !it.is_ascii_whitespace());
        &self[start.unwrap_or(self.len())..]
    }

    pub fn trim_ascii_end(&self) -> &[u8] {
        let end = self.iter().rposition(|it| !it.is_ascii_whitespace());
        &self[..end.map_or(0, |it| it + 1)]
    }

    pub fn trim_ascii(&self) -> &[u8] {
        self.trim_ascii_start().trim_ascii_end()
    }

    pub fn copy_within(&mut self, from: impl RangeBounds<usize>, to: usize) {
        let moved = self[from].to_vec();
        let end = to + moved.len();
        assert!(end <= self.len(), "dest is out of bounds");
        self[to..end].clone_from_slice(&moved);
    }

    pub fn select_nth_unstable(&mut self, index: usize) -> (&mut [T], &mut T, &mut [T]) {
        self.sort();
        let (before, rest) = self.split_at_mut(index);
        let (it, after) = rest.split_first_mut().unwrap();
        (before, it, after)
    }

    pub fn get_disjoint_mut(
        &mut self,
        indices: [usize; N],
    ) -> Result<[&mut T; N], GetDisjointMutError> {
        for (at, index) in indices.iter().enumerate() {
            if *index >= self.len() {
                return Err(GetDisjointMutError::IndexOutOfBounds);
            }
            if indices[..at].contains(index) {
                return Err(GetDisjointMutError::OverlappingIndices);
            }
        }
        Ok(indices.map(|index| &mut self[index]))
    }
}

impl<T> Vec<T> {
    pub fn extract_if<F>(&mut self, range: impl RangeBounds<usize>, mut takes: F) -> std::vec::IntoIter<T> {
        let moved: Vec<T> = self.drain(range.clone()).collect();
        let mut at = match range.start_bound() {
            Bound::Included(it) => *it,
            _ => 0,
        };
        let mut taken = Vec::new();
        for mut it in moved {
            if takes(&mut it) {
                taken.push(it);
            } else {
                self.insert(at, it);
                at += 1;
            }
        }
        taken.into_iter()
    }
}
