use std::ops::{Bound, ControlFlow};

impl<B, C> ControlFlow<B, C> {
    pub fn map_break<T>(self, by: impl FnOnce(B) -> T) -> ControlFlow<T, C> {
        match self {
            ControlFlow::Break(it) => ControlFlow::Break(by(it)),
            ControlFlow::Continue(it) => ControlFlow::Continue(it),
        }
    }

    pub fn map_continue<T>(self, by: impl FnOnce(C) -> T) -> ControlFlow<B, T> {
        match self {
            ControlFlow::Break(it) => ControlFlow::Break(it),
            ControlFlow::Continue(it) => ControlFlow::Continue(by(it)),
        }
    }

    pub fn break_ok(self) -> Result<B, C> {
        match self {
            ControlFlow::Break(it) => Ok(it),
            ControlFlow::Continue(it) => Err(it),
        }
    }

    pub fn continue_ok(self) -> Result<C, B> {
        match self {
            ControlFlow::Break(it) => Err(it),
            ControlFlow::Continue(it) => Ok(it),
        }
    }

    pub fn into_value(self) -> B {
        match self {
            ControlFlow::Break(it) => it,
            ControlFlow::Continue(it) => it,
        }
    }
}

impl<T> Bound<T> {
    pub fn as_ref(&self) -> Bound<&T> {
        match self {
            Bound::Included(it) => Bound::Included(it),
            Bound::Excluded(it) => Bound::Excluded(it),
            Bound::Unbounded => Bound::Unbounded,
        }
    }

    pub fn as_mut(&mut self) -> Bound<&mut T> {
        match self {
            Bound::Included(it) => Bound::Included(it),
            Bound::Excluded(it) => Bound::Excluded(it),
            Bound::Unbounded => Bound::Unbounded,
        }
    }

    pub fn map<U>(self, by: impl FnOnce(T) -> U) -> Bound<U> {
        match self {
            Bound::Included(it) => Bound::Included(by(it)),
            Bound::Excluded(it) => Bound::Excluded(by(it)),
            Bound::Unbounded => Bound::Unbounded,
        }
    }

    pub fn cloned(self) -> Bound<T> {
        self.map(|it| it.clone())
    }

    pub fn copied(self) -> Bound<T> {
        self.map(|it| it.clone())
    }
}
