//! Video notes as they are drawn: a picture in a circle, a ring around it
//! showing how far it has played, in their bubble and while recording.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Corners, Div, ImageSource, ObjectFit, PathBuilder, RenderImage, SharedString,
    WeakEntity, canvas, div, img, point, px, rgb, svg,
};
use natizap_ui::theme::Theme;
use natizap_ui::{Icon, PictureSize, pictures};

use crate::items::MediaView;
use crate::view::ConversationView;

/// The side of a video note's circle, as the phone draws it.
pub(crate) const NOTE_SIDE: f32 = 220.0;
/// The width of the ring around a playing note.
const RING: f32 = 3.0;

/// `picture`, a live or decoded video picture, filling a circle `side`
/// wide.
pub(crate) fn round_picture(picture: Arc<RenderImage>, side: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let covered = ObjectFit::Cover.get_bounds(bounds, picture.size(0));
            if let Err(error) = window.paint_image(
                bounds,
                covered,
                Corners::all(px(side / 2.0)),
                Arc::clone(&picture),
                0,
                false,
            ) {
                tracing::debug!(%error, "could not draw a video note");
            }
        },
    )
    .size(px(side))
}

/// A ring `side` wide, drawn clockwise from the top as far as `progress`,
/// from 0 to 1, in `color`.
pub(crate) fn ring(progress: f32, side: f32, color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            if progress <= 0.0 {
                return;
            }
            let radius = (side - RING) / 2.0;
            let center = bounds.center();
            // Short straight steps, too short to see, follow the circle.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a step count between 1 and 120"
            )]
            let steps = ((progress.clamp(0.0, 1.0) * 120.0).ceil() as usize).max(1);
            let at = |step: usize| {
                #[expect(clippy::cast_precision_loss, reason = "at most 120 steps")]
                let angle = progress.clamp(0.0, 1.0) * TAU * step as f32 / steps as f32 - FRAC_PI_2;
                point(
                    center.x + px(radius * angle.cos()),
                    center.y + px(radius * angle.sin()),
                )
            };
            let mut path = PathBuilder::stroke(px(RING));
            path.move_to(at(0));
            for step in 1..=steps {
                path.line_to(at(step));
            }
            match path.build() {
                Ok(path) => window.paint_path(path, rgb(color)),
                Err(error) => tracing::debug!(%error, "could not draw a note's ring"),
            }
        },
    )
    .absolute()
    .inset_0()
    .size(px(side))
}

/// A video note in its bubble: its still in a circle with a play button,
/// and while it plays its pictures and a ring of how far it is. A click
/// plays or pauses it, fetching it first when it is not here yet.
pub(crate) fn video_note(
    media: &MediaView,
    view: &WeakEntity<ConversationView>,
    theme: Theme,
    cx: &App,
) -> AnyElement {
    let id = media.fetch.message_id.clone();
    let shown = view
        .upgrade()
        .and_then(|view| view.read(cx).note_shown(&id));
    let still: Option<ImageSource> = media
        .poster
        .clone()
        .map(Into::into)
        .or_else(|| media.preview.clone().map(Into::into));
    let playing = shown.as_ref().is_some_and(|shown| !shown.paused);
    let progress = shown.as_ref().map_or(0.0, |shown| shown.progress);
    let picture = shown.and_then(|shown| shown.picture);
    let (media, view) = (media.clone(), view.clone());
    div()
        .id(SharedString::from(format!("note-{id}")))
        .relative()
        .size(px(NOTE_SIDE))
        .flex_none()
        .rounded_full()
        .overflow_hidden()
        .bg(rgb(theme.deep))
        .cursor_pointer()
        .map(|circle| match picture {
            Some(picture) => circle.child(round_picture(picture, NOTE_SIDE)),
            None => circle.children(still.map(|still| {
                pictures(PictureSize::Inline).child(
                    img(still)
                        .size(px(NOTE_SIDE))
                        .rounded_full()
                        .object_fit(ObjectFit::Cover),
                )
            })),
        })
        .child(ring(progress, NOTE_SIDE, theme.accent))
        .when(!playing, |circle| circle.child(play_button(theme)))
        .children(media.detail.clone().filter(|_| !playing).map(|duration| {
            div()
                .absolute()
                .bottom(px(18.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .px_1p5()
                        .rounded(theme.capsule())
                        .bg(theme.scrim)
                        .text_size(px(12.0))
                        .text_color(rgb(theme.text))
                        .child(duration),
                )
        }))
        .on_click(move |_, _, cx| {
            let _ = view.update(cx, |view, cx| view.toggle_note(&media, cx));
        })
        .into_any_element()
}

/// The play button in the middle of a note not playing.
fn play_button(theme: Theme) -> Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .size(px(52.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme.scrim)
                .child(
                    svg()
                        .path(Icon::Play.path())
                        .size(px(22.0))
                        .text_color(rgb(theme.text)),
                ),
        )
}
