//! The visual editor.
//!
//! - [`Document`] is what is being edited: the view, its file and what is selected.
//! - [`Canvas`] draws it and lets it be changed with the mouse.
//! - [`Project`] is the package that has it, with the catalogs it takes components from.
//! - `panels` show the rest of it around the canvas, and [`Editor`] puts all together.
//!
//! The canvas and the panels don't know each other. They read the document and change it.

mod canvas;
mod data;
mod document;
mod editor;
mod panels;
mod project;
mod property;
mod screen;
mod style;
mod theme;
mod ui;

pub use canvas::{Area, Canvas, Guide, Look, Notes, Target, Tool, describe, notes};
pub use document::{Document, Path, ViewState};
pub use editor::{Editor, Tab};
pub use project::{Failure, Item, Project, Shelf, Source};
pub use property::Property;
