//! Draws the document, and changes it with the mouse.
//!
//! The view has a screen for each of its states, and all of them are the same body.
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
use gpui_ve::{Absolute, Component, Place, Screen, Spot};

use crate::document::{Document, Path, ViewState, Wanted};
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
    /// All the screens of the view.
    size: [f32; 2],
    gesture: Option<Gesture>,
    tool: Option<Tool>,
    /// The sides of the selected node that the pointer is over.
    over: Option<Sides>,
}

/// Between the screens of a view.
const GAP: i32 = 80;

/// Something that is drawn in the canvas: a component that is around the view, or the view in one
/// of its states.
struct Shown<'a> {
    root: usize,
    component: &'a Component,
    /// Only the view has more than one.
    screen: usize,
    state: Option<&'a ViewState>,
    at: Spot,
    /// The one of its window, if it has one.
    size: Option<Screen>,
}

/// In the order in which they are drawn.
fn shown(document: &Document) -> Vec<Shown<'_>> {
    let mut all = Vec::new();
    for (root, component) in document.components().iter().enumerate() {
        let size = screen::shown(root, component);
        let first = Shown {
            root,
            component,
            screen: 0,
            state: None,
            at: component.at.unwrap_or_default(),
            size,
        };
        let states = if root == 0 { document.states() } else { &[] };
        if states.is_empty() {
            all.push(first);
            continue;
        }
        let width = size.map_or(0, |size| i32::from(size.width));
        all.extend(states.iter().enumerate().map(|(screen, state)| Shown {
            screen,
            state: Some(state),
            at: Spot {
                x: first.at.x + (width + GAP) * screen as i32,
                ..first.at
            },
            ..first
        }));
    }
    all
}

/// The size of all the screens of the view.
fn size_of(document: &Document) -> [f32; 2] {
    let screen = screen::of(document.component());
    let count = document.states().len().max(1) as f32;
    let width = f32::from(screen.width);
    [
        width * count + GAP as f32 * (count - 1.),
        f32::from(screen.height),
    ]
}

/// What the button of the mouse is doing while it is down.
enum Gesture {
    Press(Press),
    Draw(Drawn),
    Resize(Resize),
    /// Moving the canvas, from where the pointer was.
    Pan(Point<Pixels>),
}

/// Some components are drawn for the first time, and their code has to say what they look like.
pub(crate) struct AskLooks(pub Vec<Wanted>);

impl EventEmitter<AskLooks> for Canvas {}

/// The text that was just selected is going to be written.
pub(crate) struct WriteText;

impl EventEmitter<WriteText> for Canvas {}

impl Canvas {
    pub fn new(document: Entity<Document>, cx: &mut Context<Self>) -> Self {
        cx.observe(&document, |canvas, document, cx| {
            let size = size_of(document.read(cx));
            if size != canvas.size {
                canvas.size = size;
                canvas.look = None;
            }
            cx.notify();
        })
        .detach();
        Self {
            size: size_of(document.read(cx)),
            document,
            areas: Areas::default(),
            bounds: Rc::default(),
            look: None,
            gesture: None,
            tool: None,
            over: None,
        }
    }

    /// A node, as it was last drawn in the state that is being changed.
    pub fn area(&self, path: &[usize], cx: &App) -> Option<Area> {
        self.areas(cx).get(path)
    }

    /// The same in another of the screens of the view.
    pub fn area_in(&self, screen: usize, path: &[usize]) -> Option<Area> {
        self.areas.on(screen).get(path)
    }

    /// The ones of the state that is being changed.
    fn areas(&self, cx: &App) -> Areas {
        self.areas.on(self.document.read(cx).screen())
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

    /// Sees all of the screens.
    pub(crate) fn fit(&mut self, cx: &mut Context<Self>) {
        self.look = Some(Look::fit(self.size, self.bounds.get().size));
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
    pub(crate) fn size(&self, path: &[usize], cx: &App) -> Option<[f32; 2]> {
        let size = self.area(path, cx)?.bounds.size;
        let zoom = self.look?.zoom;
        Some([size.width, size.height].map(|side| f32::from(side) / zoom))
    }

    /// Under all that there is in the canvas.
    pub(crate) fn free_spot(&self, cx: &App) -> Spot {
        let document = self.document.read(cx);
        let bottoms = shown(document).into_iter().map(|shown| {
            let height = match shown.size {
                Some(screen) => f32::from(screen.height),
                None => self.size(&[shown.root], cx).map_or(0., |size| size[1]),
            };
            shown.at.y + height.ceil() as i32
        });
        Spot {
            x: document.component().at.unwrap_or_default().x,
            // Its name is over it, and it doesn't get smaller with the zoom.
            y: bottoms.max().unwrap_or_default() + 2 * GAP,
        }
    }

    /// Moves the canvas when a node can't be seen, so that it is in the middle.
    pub(crate) fn reveal(&mut self, path: &[usize], cx: &mut Context<Self>) {
        let canvas = self.bounds.get();
        if let Some(area) = self.area(path, cx)
            && let Some(look) = &mut self.look
            && !area.bounds.intersects(&canvas)
        {
            look.corner += canvas.center() - area.bounds.center();
        }
        cx.notify();
    }

    /// The absolute place that leaves a node where it is now.
    pub(crate) fn absolute(&self, path: &[usize], cx: &App) -> Option<Place> {
        let area = self.area(path, cx)?;
        let container = self.area(path.split_last()?.1, cx)?;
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
        let bounds = self.area(path, cx)?.bounds;
        Some((path.to_vec(), bounds, Sides::at(bounds, at)?))
    }

    /// Whether what is dropped here stays in the canvas, because it is out of every screen.
    fn is_free(&self, at: Point<Pixels>, look: Look, cx: &App) -> bool {
        let shown = shown(self.document.read(cx));
        let mut screens = shown.iter().filter_map(|shown| {
            let screen = shown.size?;
            let sides = [screen.width, screen.height].map(|side| px(f32::from(side) * look.zoom));
            let corner = look.point(shown.at);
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

    fn show_screen(&mut self, screen: usize, cx: &mut Context<Self>) {
        self.document.update(cx, |document, cx| {
            document.show_screen(screen);
            cx.notify();
        });
    }

    fn press(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let at = event.position;
        let side = self.side_at(at, cx).filter(|_| self.tool.is_none());
        // What is changed from now on is the state of the screen that was pressed.
        if side.is_none()
            && let Some(screen) = self.areas.at(at).and_then(|area| area.screen)
        {
            self.show_screen(screen, cx);
        }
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
        if let Some((path, bounds, sides)) = side {
            self.gesture = Some(Gesture::Resize(Resize::new(path, bounds, sides, at)));
            cx.notify();
            return;
        }
        let selected = self.document.read(cx).selected();
        let press = Press::new(at, selected, &self.areas(cx));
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
        let areas = self.areas(cx);
        match &mut self.gesture {
            Some(Gesture::Press(press)) => {
                let document = self.document.read(cx);
                press.move_to(to, document, &areas, in_window, is_free);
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
        let areas = self.areas(cx);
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
        document: &Document,
        shown: &Shown,
        lost: &[(Path, String)],
        look: Look,
    ) -> impl IntoElement + use<> {
        let press = self.pressed();
        let dragged = press.and_then(Press::dragged);
        let zoom = look.zoom;
        let corner = look.point(shown.at);
        let place = div()
            .absolute()
            .left(corner.x)
            .top(corner.y)
            .text_size(px(REM * zoom));
        let place = match shown.size {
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
            document,
            shown,
            lost,
            &self.areas.on(shown.screen),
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
        let screen = target.and_then(|target| target.screen);
        let screen = screen.unwrap_or(document.screen());
        let marks = Marks::new(document, container, screen, guide);
        marks.over(self.areas(cx))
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
                let document = self.document.read(cx);
                let lost = document.lost_data();
                for shown in shown(document) {
                    stage = stage
                        .child(self.title(&shown, look, cx))
                        .child(self.component(document, &shown, &lost, look));
                }
                let wanted = document.catalogs().wanted();
                if !wanted.is_empty() {
                    cx.emit(AskLooks(wanted));
                }
                stage.child(self.marks(cx)).child(self.zoom_bar(look, cx))
            }
        }
    }
}
