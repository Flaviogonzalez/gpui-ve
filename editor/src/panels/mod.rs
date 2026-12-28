//! What is around the canvas. Each one is drawn from the document and keeps nothing.

mod controls;
mod inspector;
mod toolbar;
mod tree;

pub(crate) use inspector::inspector;
pub(crate) use toolbar::toolbar;
pub(crate) use tree::tree;
