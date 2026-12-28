//! The colors of the editor. What is in the canvas has its own.

use gpui::{Rgba, rgb, rgba};

pub fn panel() -> Rgba {
    rgb(0x111111)
}
/// Around the view.
pub fn stage() -> Rgba {
    rgb(0x1a1a1a)
}
pub fn border() -> Rgba {
    rgb(0x242424)
}
pub fn text() -> Rgba {
    rgb(0xf0f0f0)
}
pub fn dim() -> Rgba {
    rgb(0x999999)
}
/// What can be written or chosen.
pub fn control() -> Rgba {
    rgb(0x222222)
}
/// The option that is chosen, or what the pointer is over.
pub fn control_on() -> Rgba {
    rgb(0x3c3c3c)
}
pub fn error() -> Rgba {
    rgb(0xf87171)
}
/// What is selected and where it goes, in the canvas and in the panels.
pub fn selected() -> Rgba {
    rgb(0x0099ff)
}
/// Behind what is in the selected node.
pub fn in_selected() -> Rgba {
    rgba(0x0099ff14)
}
/// What changes with the state of the view.
pub fn by_state() -> Rgba {
    rgb(0xa855f7)
}
/// What decides where the selected node goes.
pub fn container() -> Rgba {
    rgb(0xf97316)
}
