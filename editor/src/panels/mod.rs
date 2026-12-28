//! What is around the canvas. Each one is drawn from the document and keeps nothing.

mod catalogs;
mod controls;
mod inspector;
mod side;
mod toolbar;
mod tree;

pub(crate) use catalogs::catalog_dialog;
pub(crate) use inspector::inspector;
pub(crate) use side::side;
pub(crate) use toolbar::toolbar;
