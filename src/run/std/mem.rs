use std::{
    mem::MaybeUninit,
    ops::{Deref, DerefMut},
};

/// Says what to do with something when it is let go.
pub struct DropGuard<T, F> {
    inside: Option<(T, F)>,
}

impl<T, F: FnOnce(T)> DropGuard<T, F> {
    pub const fn new(inside: T, then: F) -> Self {
        Self {
            inside: Some((inside, then)),
        }
    }

    pub fn dismiss(mut guard: Self) -> T {
        guard.inside.take().unwrap().0
    }
}

impl<T, F: FnOnce(T)> Deref for DropGuard<T, F> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.inside.as_ref().unwrap().0
    }
}

impl<T, F: FnOnce(T)> DerefMut for DropGuard<T, F> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.inside.as_mut().unwrap().0
    }
}

impl<T, F: FnOnce(T)> Drop for DropGuard<T, F> {
    fn drop(&mut self) {
        if let Some((inside, then)) = self.inside.take() {
            then(inside);
        }
    }
}

impl<T> [MaybeUninit<T>] {
    pub fn write_copy_of_slice(&mut self, from: &[T]) -> &mut [T] {
        assert_eq!(self.len(), from.len());
        for (to, it) in self.iter_mut().zip(from) {
            to.write(it.clone());
        }
        self.assume_init_all()
    }

    pub fn write_clone_of_slice(&mut self, from: &[T]) -> &mut [T] {
        self.write_copy_of_slice(from)
    }

    pub fn write_filled(&mut self, it: T) -> &mut [T] {
        for to in self.iter_mut() {
            to.write(it.clone());
        }
        self.assume_init_all()
    }

    /// The runner has each one in its own place.
    fn assume_init_all(&mut self) -> &mut [T] {
        self.iter_mut()
            .map(|it| unsafe { it.assume_init_mut() })
            .into_slice()
    }
}
