use std::ops::{Deref, DerefMut};

/// The readers and the writers are of the runner, and these are only parts of a list.
#[derive(Clone, Copy)]
pub struct IoSlice<'a>(&'a [u8]);

pub struct IoSliceMut<'a>(&'a mut [u8]);

impl<'a> IoSlice<'a> {
    pub fn new(bytes: &'a [u8]) -> IoSlice<'a> {
        IoSlice(bytes)
    }

    pub fn advance(&mut self, count: usize) {
        if self.0.len() < count {
            panic!("advancing IoSlice beyond its length");
        }
        self.0 = &self.0[count..];
    }

    pub fn as_slice(self) -> &'a [u8] {
        self.0
    }

    pub fn advance_slices(all: &mut &mut [IoSlice<'a>], count: usize) {
        let mut left = count;
        let mut gone = 0;
        while gone < all.len() && left >= all[gone].len() {
            left -= all[gone].len();
            gone += 1;
        }
        *all = &mut all[gone..];
        if !all.is_empty() {
            all[0].advance(left);
        } else if left > 0 {
            panic!("advancing io slices beyond their length");
        }
    }
}

impl<'a> IoSliceMut<'a> {
    pub fn new(bytes: &'a mut [u8]) -> IoSliceMut<'a> {
        IoSliceMut(bytes)
    }

    pub fn advance(&mut self, count: usize) {
        if self.0.len() < count {
            panic!("advancing IoSliceMut beyond its length");
        }
        self.0 = &mut self.0[count..];
    }

    pub fn into_slice(self) -> &'a mut [u8] {
        self.0
    }

    pub fn advance_slices(all: &mut &mut [IoSliceMut<'a>], count: usize) {
        let mut left = count;
        let mut gone = 0;
        while gone < all.len() && left >= all[gone].len() {
            left -= all[gone].len();
            gone += 1;
        }
        *all = &mut all[gone..];
        if !all.is_empty() {
            all[0].advance(left);
        } else if left > 0 {
            panic!("advancing io slices beyond their length");
        }
    }
}

impl Deref for IoSlice<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.0
    }
}

impl Deref for IoSliceMut<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.0
    }
}

impl DerefMut for IoSliceMut<'_> {
    fn deref_mut(&mut self) -> &mut [u8] {
        self.0
    }
}
