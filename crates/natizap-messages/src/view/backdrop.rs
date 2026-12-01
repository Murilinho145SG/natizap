//! What draws behind the messages when the user asks for more than the
//! pane's colour: a faint grid of dots.

use gpui::prelude::*;
use gpui::{Bounds, Pixels, canvas, div, fill, point, px, rgb, size};
use natizap_ui::theme::Theme;

/// Space between dots, and their size.
const STEP: f32 = 22.0;
const DOT: f32 = 2.0;

/// A grid of dots filling the area it is put in, beneath what follows it.
pub(super) fn dot_grid(theme: Theme) -> impl IntoElement {
    div().absolute().inset_0().child(
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window, _| {
                let color = rgb(theme.line);
                let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                let mut y = STEP / 2.0;
                while y < height {
                    let mut x = STEP / 2.0;
                    while x < width {
                        let origin = bounds.origin + point(px(x), px(y));
                        window.paint_quad(
                            fill(Bounds::new(origin, size(px(DOT), px(DOT))), color)
                                .corner_radii(px(DOT / 2.0)),
                        );
                        x += STEP;
                    }
                    y += STEP;
                }
            },
        )
        .size_full(),
    )
}
