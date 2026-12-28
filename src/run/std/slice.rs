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
        let chunks: Vec<[T; N]> = self[..whole]
            .chunks(N)
            .map(|it| it.try_into().unwrap())
            .collect();
        (chunks, &self[whole..])
    }

    pub fn as_rchunks<const N: usize>(&self) -> (&[T], &[[T; N]]) {
        let rest = self.len() % N;
        let chunks: Vec<[T; N]> = self[rest..]
            .chunks(N)
            .map(|it| it.try_into().unwrap())
            .collect();
        (&self[..rest], chunks)
    }

    pub fn as_chunks_mut<const N: usize>(&mut self) -> (&mut [[T; N]], &mut [T]) {
        let whole = self.len() / N * N;
        let (chunks, rest) = self.split_at_mut(whole);
        let chunks: Vec<&mut [T; N]> = chunks
            .chunks_mut(N)
            .map(|it| it.try_into().unwrap())
            .collect();
        (chunks, rest)
    }

    pub fn as_rchunks_mut<const N: usize>(&mut self) -> (&mut [T], &mut [[T; N]]) {
        let (rest, chunks) = self.split_at_mut(self.len() % N);
        let chunks: Vec<&mut [T; N]> = chunks
            .chunks_mut(N)
            .map(|it| it.try_into().unwrap())
            .collect();
        (rest, chunks)
    }

    pub fn chunks_exact(&self, size: usize) -> ChunksExact<'_, T> {
        let whole = self.len() / size * size;
        ChunksExact {
            parts: self[..whole].chunks(size),
            rest: &self[whole..],
        }
    }

    pub fn chunks_exact_mut(&mut self, size: usize) -> ChunksExact<'_, T> {
        let (whole, rest) = self.split_at_mut(self.len() / size * size);
        ChunksExact {
            parts: whole.chunks_mut(size),
            rest,
        }
    }

    pub fn rchunks_exact(&self, size: usize) -> ChunksExact<'_, T> {
        let (rest, whole) = self.split_at(self.len() % size);
        ChunksExact {
            parts: whole.rchunks(size),
            rest,
        }
    }

    pub fn rchunks_exact_mut(&mut self, size: usize) -> ChunksExact<'_, T> {
        let (rest, whole) = self.split_at_mut(self.len() % size);
        ChunksExact {
            parts: whole.rchunks_mut(size),
            rest,
        }
    }

    pub fn as_flattened(&self) -> &[T] {
        self.iter().flatten().collect::<Vec<_>>()
    }

    pub fn as_flattened_mut(&mut self) -> &mut [T] {
        self.iter_mut()
            .flat_map(|it| it.iter_mut())
            .collect::<Vec<_>>()
    }

    pub fn first_chunk_mut<const N: usize>(&mut self) -> Option<&mut [T; N]> {
        self.split_first_chunk_mut::<N>().map(|it| it.0)
    }

    pub fn last_chunk_mut<const N: usize>(&mut self) -> Option<&mut [T; N]> {
        self.split_last_chunk_mut::<N>().map(|it| it.1)
    }

    pub fn split_first_chunk_mut<const N: usize>(&mut self) -> Option<(&mut [T; N], &mut [T])> {
        if self.len() < N {
            return None;
        }
        let (first, rest) = self.split_at_mut(N);
        Some((first.try_into().unwrap(), rest))
    }

    pub fn split_last_chunk_mut<const N: usize>(&mut self) -> Option<(&mut [T], &mut [T; N])> {
        if self.len() < N {
            return None;
        }
        let (rest, last) = self.split_at_mut(self.len() - N);
        Some((rest, last.try_into().unwrap()))
    }

    pub fn split_once(&self, is_it: impl FnMut(&T) -> bool) -> Option<(&[T], &[T])> {
        let index = self.iter().position(is_it)?;
        Some((&self[..index], &self[index + 1..]))
    }

    pub fn rsplit_once(&self, is_it: impl FnMut(&T) -> bool) -> Option<(&[T], &[T])> {
        let index = self.iter().rposition(is_it)?;
        Some((&self[..index], &self[index + 1..]))
    }

    pub fn strip_prefix(&self, start: &[T]) -> Option<&[T]> {
        self.starts_with(start).then(|| &self[start.len()..])
    }

    pub fn strip_suffix(&self, end: &[T]) -> Option<&[T]> {
        self.ends_with(end).then(|| &self[..self.len() - end.len()])
    }

    pub fn strip_circumfix(&self, start: &[T], end: &[T]) -> Option<&[T]> {
        self.strip_prefix(start)?.strip_suffix(end)
    }

    pub fn trim_prefix(&self, start: &[T]) -> &[T] {
        self.strip_prefix(start).unwrap_or(self)
    }

    pub fn trim_suffix(&self, end: &[T]) -> &[T] {
        self.strip_suffix(end).unwrap_or(self)
    }

    pub fn eq_ignore_ascii_case(&self, other: &[u8]) -> bool {
        self.to_ascii_lowercase() == other.to_ascii_lowercase()
    }

    pub fn escape_ascii(&self) -> std::ascii::EscapeDefault {
        std::ascii::EscapeDefault::of(self)
    }

    pub fn is_ascii(&self) -> bool {
        self.iter().all(|it| it.is_ascii())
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

    pub fn select_nth_unstable_by<F>(
        &mut self,
        index: usize,
        order: F,
    ) -> (&mut [T], &mut T, &mut [T]) {
        self.sort_by(order);
        let (before, rest) = self.split_at_mut(index);
        let (it, after) = rest.split_first_mut().unwrap();
        (before, it, after)
    }

    pub fn select_nth_unstable_by_key<F>(
        &mut self,
        index: usize,
        key: F,
    ) -> (&mut [T], &mut T, &mut [T]) {
        self.sort_by_key(key);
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

/// Parts of the same size, and what is left without its own.
#[derive(Clone)]
pub struct ChunksExact<'a, T> {
    parts: std::slice::Chunks<'a, T>,
    rest: &'a [T],
}

impl<'a, T> ChunksExact<'a, T> {
    pub fn remainder(&self) -> &'a [T] {
        self.rest
    }

    pub fn into_remainder(self) -> &'a [T] {
        self.rest
    }
}

impl<'a, T> Iterator for ChunksExact<'a, T> {
    type Item = &'a [T];

    fn next(&mut self) -> Option<Self::Item> {
        self.parts.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.parts.size_hint()
    }
}

impl<'a, T> DoubleEndedIterator for ChunksExact<'a, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.parts.next_back()
    }
}

impl<T> ExactSizeIterator for ChunksExact<'_, T> {}
