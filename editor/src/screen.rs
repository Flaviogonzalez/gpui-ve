//! The sizes a view can be made for.

use gpui_ve::{Component, Screen};

const fn screen(width: u16, height: u16) -> Screen {
    Screen { width, height }
}

pub(crate) const TEMPLATES: [(&str, Screen); 6] = [
    ("Window", screen(1280, 800)),
    ("Small window", screen(800, 600)),
    ("Laptop", screen(1440, 900)),
    ("Full HD", screen(1920, 1080)),
    ("Tablet", screen(820, 1180)),
    ("Phone", screen(390, 844)),
];

/// The one of a view, or the first template when it doesn't say it.
pub(crate) fn of(component: &Component) -> Screen {
    component.screen.unwrap_or(TEMPLATES[0].1)
}

/// The one of a component of the canvas. The view always has one, and the rest is as big as what
/// is in it.
pub(crate) fn shown(root: usize, component: &Component) -> Option<Screen> {
    component.screen.or((root == 0).then(|| of(component)))
}

/// The name of the template with this size.
pub(crate) fn name(screen: Screen) -> &'static str {
    let mut templates = TEMPLATES.iter();
    let template = templates.find(|template| template.1 == screen);
    template.map_or("Custom", |template| template.0)
}
