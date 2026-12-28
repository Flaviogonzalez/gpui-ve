//! From where the canvas is seen: it has no end, and it can be nearer or farther.

use gpui::{Pixels, Point, Size, point, px};
use gpui_ve::{Absolute, Destination, Length, Place, Screen, Spot};

/// What is left around the screen when all of it is seen.
const MARGIN: f32 = 48.;
const NEAREST: f32 = 4.;
const FARTHEST: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The corner of the screen, from the one of the canvas.
    pub corner: Point<Pixels>,
    pub zoom: f32,
}

impl Look {
    /// All of the screen, in the middle, and never bigger than it is.
    pub(super) fn fit(screen: Screen, canvas: Size<Pixels>) -> Self {
        let (width, height) = (f32::from(screen.width), f32::from(screen.height));
        let (all_width, all_height) = (f32::from(canvas.width), f32::from(canvas.height));
        let zoom = ((all_width - 2. * MARGIN) / width).min((all_height - 2. * MARGIN) / height);
        let zoom = zoom.clamp(FARTHEST, 1.);
        Self {
            corner: point(
                px((all_width - width * zoom) / 2.),
                px((all_height - height * zoom) / 2.),
            ),
            zoom,
        }
    }

    /// Where a point of the view is.
    pub(super) fn point(self, at: Spot) -> Point<Pixels> {
        self.corner + point(px(at.x as f32), px(at.y as f32)) * self.zoom
    }

    /// The place in the canvas of what has its corner here.
    pub(super) fn on_canvas(self, corner: Point<Pixels>) -> Destination {
        let from = corner - self.corner;
        let length = |side: Pixels| Length::Px((f32::from(side) / self.zoom).round().into());
        Destination {
            container: Vec::new(),
            index: 0,
            place: Some(Place::Absolute(Absolute {
                left: Some(length(from.x)),
                top: Some(length(from.y)),
                ..Absolute::default()
            })),
        }
    }

    /// Nearer or farther, without moving what is at this point of the canvas.
    pub(super) fn zoom_to(&mut self, zoom: f32, around: Point<Pixels>) {
        let zoom = zoom.clamp(FARTHEST, NEAREST);
        self.corner = around + (self.corner - around) * (zoom / self.zoom);
        self.zoom = zoom;
    }
}
