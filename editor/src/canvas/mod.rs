//! Draws the document, and changes it with the mouse.
//!
//! - `look` says from where the canvas is seen, and `chrome` is what is over it.
//! - `draw` turns the body into elements of GPUI.
//! - `track` knows where GPUI put each one.
//! - `tool` creates something new, and `resize` changes the size of a node.
//! - `drag` follows the button of the mouse, and `target` decides where a node would go.
//! - `marks` shows it over the view.

mod chrome;
mod drag;
mod draw;
mod look;
mod marks;
mod resize;
mod target;
mod tool;
mod track;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Context, CursorStyle, Entity, EventEmitter, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point,
    Render, ScrollEvent, Styled, Window, black, canvas, div, px, size, white,
};
use gpui_ve::{Absolute, Component, Place, Screen};

use crate::document::{Document, Path};
use crate::style::REM;
use crate::{screen, theme};
use drag::Press;
use marks::{Marks, can_resize};
use resize::{Resize, Sides};
use tool::Drawn;
use track::Areas;

pub use draw::{Notes, notes};
pub use look::Look;
pub use marks::describe;
pub use target::{Guide, Target};
pub use tool::Tool;
pub use track::Area;

pub struct Canvas {
    document: Entity<Document>,
    areas: Areas,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// Nothing until the size of the canvas is known. Then all of the screen is seen.
    look: Option<Look>,
    screen: Screen,
    gesture: Option<Gesture>,
    tool: Option<Tool>,
    /// The sides of the selected node that the pointer is over.
    over: Option<Sides>,
}

/// What the button of the mouse is doing while it is down.
enum Gesture {
    Press(Press),
    Draw(Drawn),
    Resize(Resize),
    /// Moving the canvas, from where the pointer was.
    Pan(Point<Pixels>),
}

/// The text that was just selected is going to be written.
pub(crate) struct WriteText;

impl EventEmitter<WriteText> for Canvas {}

impl Canvas {
    pub fn new(document: Entity<Document>, cx: &mut Context<Self>) -> Self {
        cx.observe(&document, |canvas, document, cx| {
            let screen = screen::of(document.read(cx).component());
            if screen != canvas.screen {
                canvas.screen = screen;
                canvas.look = None;
            }
            cx.notify();
        })
        .detach();
        Self {
            screen: screen::of(document.read(cx).component()),
            document,
            areas: Areas::default(),
            bounds: Rc::default(),
            look: None,
            gesture: None,
            tool: None,
            over: None,
        }
    }

    /// A node, as it was last drawn.
    pub fn area(&self, path: &[usize]) -> Option<Area> {
        self.areas.get(path)
    }

    /// Where what is being dragged goes if it is dropped now.
    pub fn target(&self) -> Option<&Target> {
        self.pressed()?.target()
    }

    pub fn look(&self) -> Option<Look> {
        self.look
    }

    pub fn look_from(&mut self, look: Look, cx: &mut Context<Self>) {
        self.look = Some(look);
        cx.notify();
    }

    /// Sees all of the screen.
    pub(crate) fn fit(&mut self, cx: &mut Context<Self>) {
        self.look = Some(Look::fit(self.screen, self.bounds.get().size));
        cx.notify();
    }

    /// Nearer or farther, from the middle of the canvas.
    pub(crate) fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        let size = self.bounds.get().size;
        let middle = Point::new(size.width / 2., size.height / 2.);
        if let Some(look) = &mut self.look {
            look.zoom_to(look.zoom * factor, middle);
        }
        cx.notify();
    }

    /// The size a node says when it is as big as it is now.
    pub(crate) fn size(&self, path: &[usize]) -> Option<[f32; 2]> {
        let size = self.area(path)?.bounds.size;
        let zoom = self.look?.zoom;
        Some([size.width, size.height].map(|side| f32::from(side) / zoom))
    }

    /// The absolute place that leaves a node where it is now.
    pub(crate) fn absolute(&self, path: &[usize]) -> Option<Place> {
        let area = self.area(path)?;
        let container = self.area(path.split_last()?.1)?;
        let zoom = self.look?.zoom;
        let sides = target::sides(&Absolute::default(), area.bounds, &container, zoom);
        Some(Place::Absolute(sides))
    }

    pub fn tool(&self) -> Option<Tool> {
        self.tool
    }

    /// What the next click creates. With nothing, it selects.
    pub fn use_tool(&mut self, tool: Option<Tool>, cx: &mut Context<Self>) {
        self.tool = tool;
        cx.notify();
    }

    /// Leaves everything as it was. False when there is nothing to cancel.
    pub fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let had_tool = self.tool.take().is_some();
        self.gesture.take().is_some() || had_tool
    }

    fn pressed(&self) -> Option<&Press> {
        match &self.gesture {
            Some(Gesture::Press(press)) => Some(press),
            _ => None,
        }
    }

    /// The sides of the selected node that are at this point.
    fn side_at(&self, at: Point<Pixels>, cx: &App) -> Option<(Path, Bounds<Pixels>, Sides)> {
        let document = self.document.read(cx);
        let path = document.selected().filter(|_| can_resize(document))?;
        let bounds = self.area(path)?.bounds;
        Some((path.to_vec(), bounds, Sides::at(bounds, at)?))
    }

    /// Whether what is dropped here stays in the canvas, because it is out of every screen.
    fn is_free(&self, at: Point<Pixels>, look: Look, cx: &App) -> bool {
        let components = self.document.read(cx).components().iter().enumerate();
        let mut screens = components.filter_map(|(root, component)| {
            let screen = screen::shown(root, component)?;
            let sides = [screen.width, screen.height].map(|side| px(f32::from(side) * look.zoom));
            let corner = look.point(component.at.unwrap_or_default());
            Some(Bounds::new(
                corner + self.bounds.get().origin,
                size(sides[0], sides[1]),
            ))
        });
        !screens.any(|screen| screen.contains(&at))
    }

    fn select(&mut self, path: Option<Vec<usize>>, cx: &mut Context<Self>) {
        self.document.update(cx, |document, cx| {
            document.select(path);
            cx.notify();
        });
    }

    fn press(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let at = event.position;
        if event.click_count == 2
            && let Some(text) = self.areas.text_at(at)
        {
            self.select(Some(text), cx);
            cx.emit(WriteText);
            return;
        }
        if let Some(tool) = self.tool {
            self.gesture = Some(Gesture::Draw(Drawn::new(tool, at)));
            cx.notify();
            return;
        }
        if let Some((path, bounds, sides)) = self.side_at(at, cx) {
            self.gesture = Some(Gesture::Resize(Resize::new(path, bounds, sides, at)));
            cx.notify();
            return;
        }
        let selected = self.document.read(cx).selected();
        let press = Press::new(at, selected, &self.areas);
        // It is not known yet if this is a click, so what is going to move stays selected.
        if let Some(selected) = press.selects_at_once() {
            self.select(selected, cx);
        }
        self.gesture = Some(if press.is_on_something() {
            Gesture::Press(press)
        } else {
            Gesture::Pan(at)
        });
        cx.notify();
    }

    fn move_to(&mut self, to: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(look) = self.look else {
            return;
        };
        let is_free = self.is_free(to, look, cx);
        let in_window = self.in_window(look);
        match &mut self.gesture {
            Some(Gesture::Press(press)) => {
                let document = self.document.read(cx);
                press.move_to(to, document, &self.areas, in_window, is_free);
            }
            Some(Gesture::Draw(drawn)) => drawn.move_to(to),
            Some(Gesture::Resize(resize)) => resize.move_to(to),
            Some(Gesture::Pan(from)) => {
                self.look = Some(Look {
                    corner: look.corner + to - *from,
                    ..look
                });
                *from = to;
            }
            None => return,
        }
        cx.notify();
    }

    fn release(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.move_to(at, cx);
        let (Some(gesture), Some(look)) = (self.gesture.take(), self.look) else {
            return;
        };
        let zoom = look.zoom;
        let in_window = self.in_window(look);
        let areas = self.areas.clone();
        match gesture {
            Gesture::Press(press) => self.document.update(cx, |document, cx| {
                press.finish(document, &areas, zoom);
                cx.notify();
            }),
            Gesture::Resize(resize) => self.document.update(cx, |document, cx| {
                resize.finish(document, zoom);
                cx.notify();
            }),
            Gesture::Draw(drawn) => {
                self.tool = None;
                let is_text = drawn.tool == Tool::Text;
                let is_free = self.is_free(drawn.from(), look, cx);
                let is_done = self.document.update(cx, |document, cx| {
                    cx.notify();
                    let is_done = drawn.finish(document, &areas, in_window, is_free);
                    // In the canvas it is in an element, and what is written is what it says.
                    if let Some(&[root]) = document.selected()
                        && is_done
                        && is_text
                    {
                        document.select(Some(vec![root, 0]));
                    }
                    is_done
                });
                if is_done && is_text {
                    cx.emit(WriteText);
                }
            }
            Gesture::Pan(_) => {}
        }
        cx.notify();
    }

    /// The areas are where they are in the window, and the look is from the corner of the canvas.
    fn in_window(&self, look: Look) -> Look {
        Look {
            corner: look.corner + self.bounds.get().origin,
            ..look
        }
    }

    /// The wheel moves the canvas, and with Ctrl it is nearer or farther.
    fn scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let Some(look) = &mut self.look else {
            return;
        };
        let delta = event.delta.pixel_delta(px(20.));
        if event.modifiers.secondary(cx) {
            let factor = (f32::from(delta.y) * 0.003).exp();
            look.zoom_to(
                look.zoom * factor,
                event.position - self.bounds.get().origin,
            );
        } else {
            look.corner += delta;
        }
        cx.notify();
    }

    /// Finds out the size of the canvas, and looks at the screen the first time.
    fn measure(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (bounds, entity) = (self.bounds.clone(), cx.weak_entity());
        let is_new = self.look.is_none();
        let measure = canvas(
            move |now, _, cx| {
                bounds.set(now);
                if is_new {
                    // Not now, because it is being drawn.
                    cx.defer(move |cx| {
                        // The canvas can be closed by then.
                        entity.update(cx, |canvas, cx| canvas.fit(cx)).ok();
                    });
                }
            },
            |_, _, _, _| {},
        );
        measure.absolute().inset_0()
    }

    /// The view in its screen, or a component that is around it.
    fn component(
        &self,
        root: usize,
        component: &Component,
        look: Look,
    ) -> impl IntoElement + use<> {
        let press = self.pressed();
        let dragged = press.and_then(Press::dragged);
        let zoom = look.zoom;
        let corner = look.point(component.at.unwrap_or_default());
        let place = div()
            .absolute()
            .left(corner.x)
            .top(corner.y)
            .text_size(px(REM * zoom));
        let place = match screen::shown(root, component) {
            // As the window of an app, which has nothing but the view.
            Some(screen) => place
                .w(px(f32::from(screen.width) * zoom))
                .h(px(f32::from(screen.height) * zoom))
                .overflow_hidden()
                .bg(white())
                .text_color(black()),
            // Over the canvas, which is dark.
            None => place.text_color(theme::text()),
        };
        place.children(draw::draw(
            component,
            root,
            &self.areas,
            zoom,
            press.is_some(),
            dragged,
        ))
    }

    fn marks(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let document = self.document.read(cx);
        let target = self.target();
        let container = if self.pressed().and_then(Press::dragged).is_some() {
            target.map(|target| &target.to.container[..])
        } else {
            document.container()
        };
        let guide = match &self.gesture {
            Some(Gesture::Draw(drawn)) => drawn.guide(),
            Some(Gesture::Resize(resize)) => Some(resize.guide()),
            _ => target.map(|target| target.guide),
        };
        let marks = Marks::new(document, container, guide);
        marks.over(self.areas.clone())
    }
}

impl Render for Canvas {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.areas.clear();
        let is_moving = matches!(self.gesture, Some(Gesture::Pan(_)))
            || self.pressed().and_then(Press::dragged).is_some();
        let sides = match &self.gesture {
            Some(Gesture::Resize(resize)) => Some(resize.sides),
            Some(_) => None,
            None => self.over,
        };
        let cursor = match sides {
            _ if is_moving => CursorStyle::ClosedHand,
            _ if self.tool.is_some() => CursorStyle::Crosshair,
            Some(sides) => sides.cursor(),
            None => CursorStyle::Arrow,
        };
        let stage = div()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(theme::stage())
            .cursor(cursor)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|canvas, event, _, cx| canvas.press(event, cx)),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|canvas, event: &MouseDownEvent, _, cx| {
                    canvas.gesture = Some(Gesture::Pan(event.position));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|canvas, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button.is_some() {
                    canvas.move_to(event.position, cx);
                } else if canvas.gesture.is_some() {
                    // It was released where the window couldn't know.
                    canvas.cancel(cx);
                } else {
                    let over = canvas.side_at(event.position, cx).map(|side| side.2);
                    if over != canvas.over {
                        canvas.over = over;
                        cx.notify();
                    }
                }
            }))
            .on_scroll(cx.listener(|canvas, event, _, cx| canvas.scroll(event, cx)));
        let stage =
            [MouseButton::Left, MouseButton::Middle]
                .into_iter()
                .fold(stage, |stage, button| {
                    stage
                        .on_mouse_up(
                            button,
                            cx.listener(|canvas, event: &MouseUpEvent, _, cx| {
                                canvas.release(event.position, cx);
                            }),
                        )
                        .on_mouse_up_out(
                            button,
                            cx.listener(|canvas, _: &MouseUpEvent, _, cx| {
                                canvas.cancel(cx);
                            }),
                        )
                });
        let stage = stage.child(self.measure(cx));
        match self.look {
            None => stage,
            Some(look) => {
                let mut stage = stage;
                for (root, component) in self.document.read(cx).components().iter().enumerate() {
                    stage = stage
                        .child(self.title(root, component, look, cx))
                        .child(self.component(root, component, look));
                }
                stage.child(self.marks(cx)).child(self.zoom_bar(look, cx))
            }
        }
    }
}
