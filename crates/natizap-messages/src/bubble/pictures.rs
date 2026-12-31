//! Bubbles that are mostly a picture: photos and videos filling their
//! bubble, albums of them in a grid, and stickers with no bubble at all.

use gpui::prelude::*;
use gpui::{App, Corners, Div, Edges, FontWeight, Pixels, WeakEntity, div, px, rgb, svg};
use natizap_ui::Icon;
use natizap_ui::theme::{ActiveTheme as _, DISPLAY_FONT, Theme};

use super::mosaic::{self, Tile};
use super::{Attachments, BUBBLE_CORNER, SHARP_CORNER, author, frame, jump_to_quoted, mark};
use crate::items::{Body, Bubble, MediaView, Text};
use crate::log::Download;
use crate::media_view::{CAPSULE_INSET, PICTURE_CORNER, capsule, render_media};
use crate::rich_text::{TextFocus, rich_text};
use crate::selection::selectable;
use crate::view::ConversationView;

/// A sticker, as the phone shows it: no bubble, just the sticker, with
/// its author's name above it in groups and its time on a capsule over
/// its corner.
pub(super) fn sticker_bubble(
    bubble: &Bubble,
    media: &MediaView,
    meta: Div,
    view: &WeakEntity<ConversationView>,
    downloading: Option<Download>,
    theme: Theme,
    cx: &App,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .when(bubble.from_me, Styled::items_end)
        .children(author(bubble, view, theme, cx).map(Styled::px_1))
        .children(mark(bubble, theme, cx).map(Styled::px_1))
        .children(
            bubble
                .quote
                .as_ref()
                .map(|quote| jump_to_quoted(quote, view, theme, cx)),
        )
        .child(
            div()
                .relative()
                .child(render_media(
                    media,
                    view,
                    downloading,
                    Corners::all(theme.corner(PICTURE_CORNER)),
                    theme,
                    cx,
                ))
                // Says it has a sound, which opening it plays.
                .when(media.sound.is_some(), |sticker| {
                    sticker.child(
                        capsule(theme).absolute().top_0().right_0().child(
                            svg()
                                .path(Icon::Waveform.path())
                                .size(px(14.0))
                                .text_color(rgb(theme.text)),
                        ),
                    )
                })
                .child(time_capsule(meta, theme).bottom_0().right_0()),
        )
}

/// The time over a picture: a small capsule of dark glass, readable on
/// any picture.
fn time_capsule(meta: Div, theme: Theme) -> Div {
    capsule(theme)
        .absolute()
        .child(meta.text_color(rgb(theme.text)))
}

/// How round a bubble's corners are inside its rim, where a picture
/// filling it meets them.
const INNER_CORNER: f32 = BUBBLE_CORNER - 1.0;

/// A photo or video filling its bubble to the rim: the time sits on the
/// picture, or beside the caption if any.
pub(super) fn picture_bubble(
    bubble: &Bubble,
    media: &MediaView,
    meta: Div,
    view: &WeakEntity<ConversationView>,
    focus: &TextFocus,
    downloading: Option<Download>,
    cx: &App,
) -> Div {
    let theme = *cx.theme();
    let fill = Fill::of(bubble);
    let picture = div().relative().child(render_media(
        media,
        view,
        downloading,
        fill.corners(Edges::all(true), theme),
        theme,
        cx,
    ));
    framed(bubble, picture, media.size.0, meta, view, focus, cx)
}

/// Photos and videos sent together, as the phone shows them: a mosaic
/// shaped by how many there are, the last picture saying how many more
/// there are. Each opens its own picture in the carousel, which goes on to
/// the others.
pub(super) fn album_bubble(
    bubble: &Bubble,
    first: &MediaView,
    meta: Div,
    view: &WeakEntity<ConversationView>,
    focus: &TextFocus,
    shown: &Attachments,
    cx: &App,
) -> Div {
    let theme = shown.theme;
    let fill = Fill::of(bubble);
    let pictures: Vec<&MediaView> = std::iter::once(first).chain(&bubble.album).collect();
    let more = pictures.len().saturating_sub(mosaic::SHOWN);
    let (height, tiles) = mosaic::mosaic(pictures.len());
    let last = tiles.len() - 1;
    let tile = |index: usize, place: Tile, media: &MediaView| {
        let cut = MediaView {
            size: (place.width, place.height),
            ..media.clone()
        };
        // Only the album's own corners follow the bubble's.
        let corners = fill.corners(
            Edges {
                top: place.top(),
                right: place.right(),
                bottom: place.bottom(height),
                left: place.left(),
            },
            theme,
        );
        div()
            .id(("album-tile", index))
            .absolute()
            .left(px(place.x))
            .top(px(place.y))
            .w(px(place.width))
            .h(px(place.height))
            .child(render_media(
                &cut,
                view,
                shown.download(media),
                corners,
                theme,
                cx,
            ))
            .when(index == last && more > 0, |tile| {
                // Over the picture, which still takes the click.
                tile.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_tl(corners.top_left)
                        .rounded_tr(corners.top_right)
                        .rounded_bl(corners.bottom_left)
                        .rounded_br(corners.bottom_right)
                        .bg(theme.scrim)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(26.0))
                        .font_family(DISPLAY_FONT)
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(theme.text))
                        .child(format!("+{more}")),
                )
            })
    };
    let album = div()
        .relative()
        .w(px(mosaic::WIDTH))
        .max_w_full()
        .h(px(height))
        .children(
            tiles
                .iter()
                .zip(&pictures)
                .enumerate()
                .map(|(index, (place, media))| tile(index, *place, media)),
        );
    framed(bubble, album, mosaic::WIDTH, meta, view, focus, cx)
}

/// Which of a bubble's edges a picture filling it touches, and so which
/// of its corners follow the bubble's round ones.
#[derive(Clone, Copy)]
struct Fill {
    /// Nothing above the picture: no name, forward line or quote.
    top: bool,
    /// Nothing under it: no caption.
    bottom: bool,
    /// The corner pointing at the sender, sharp on a burst's first bubble.
    sharp: Option<Side>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

impl Fill {
    fn of(bubble: &Bubble) -> Self {
        let above = bubble.author.is_some()
            || bubble.forwarding.is_some()
            || bubble.kept.revoked
            || bubble.quote.is_some();
        Self {
            top: !above,
            bottom: caption(bubble).is_none(),
            sharp: bubble.starts_burst.then_some(if bubble.from_me {
                Side::Right
            } else {
                Side::Left
            }),
        }
    }

    /// The corners of a picture reaching the bubble's sides `reach` names;
    /// a corner follows the bubble's only where both its sides reach it.
    fn corners(self, reach: Edges<bool>, theme: Theme) -> Corners<Pixels> {
        let Edges {
            top,
            right,
            bottom,
            left,
        } = reach;
        let corner = |reaches: bool, side: Side, top: bool| {
            if !reaches {
                px(0.0)
            } else if top && self.sharp == Some(side) {
                theme.corner(SHARP_CORNER - 1.0)
            } else {
                theme.corner(INNER_CORNER)
            }
        };
        Corners {
            top_left: corner(self.top && top && left, Side::Left, true),
            top_right: corner(self.top && top && right, Side::Right, true),
            bottom_left: corner(self.bottom && bottom && left, Side::Left, false),
            bottom_right: corner(self.bottom && bottom && right, Side::Right, false),
        }
    }
}

/// The caption under a picture, if it has one.
fn caption(bubble: &Bubble) -> Option<&Text> {
    match &bubble.body {
        Body::Content {
            text: Some(text), ..
        } => Some(text),
        _ => None,
    }
}

/// `picture`, `width` wide, filling its bubble with the author, the quote
/// and the caption around it; the time sits on the picture, or beside the
/// caption.
fn framed(
    bubble: &Bubble,
    picture: Div,
    width: f32,
    meta: Div,
    view: &WeakEntity<ConversationView>,
    focus: &TextFocus,
    cx: &App,
) -> Div {
    let theme = *cx.theme();
    let (picture, caption) = match caption(bubble) {
        Some(text) => {
            let (shown, hits) = rich_text(&bubble.id, text, view, focus, theme);
            // As wide as the bubble, which is as wide as the picture, so
            // long captions wrap under it instead of spilling past it.
            let caption = div()
                .w_full()
                .px(px(12.0))
                .pt(px(6.0))
                .pb(px(7.0))
                .flex()
                .flex_wrap()
                .items_end()
                .gap_x_2()
                // Text measures itself at its longest line; held to the
                // caption's width, it wraps there instead of running past
                // the bubble, and a short caption still leaves the time room
                // beside it.
                .child(div().max_w_full().min_w_0().child(shown))
                .child(meta.ml_auto().pb(px(1.0)));
            let caption = if focus.choosing {
                caption
            } else {
                selectable(caption, hits, view)
            };
            (picture, Some(caption))
        }
        None => (
            picture.child(
                time_capsule(meta, theme)
                    .bottom(px(CAPSULE_INSET))
                    .right(px(CAPSULE_INSET)),
            ),
            None,
        ),
    };
    let above = div()
        .flex()
        .flex_col()
        .gap_1()
        .px(px(4.0))
        .pt(px(4.0))
        .pb(px(4.0))
        .children(author(bubble, view, theme, cx).map(|name| name.px(px(8.0)).pt(px(2.0))))
        .children(mark(bubble, theme, cx).map(|line| line.px(px(8.0))))
        .children(
            bubble
                .quote
                .as_ref()
                .map(|quote| jump_to_quoted(quote, view, theme, cx)),
        );
    // A width of its own, the picture's and the rim's, narrowing with the
    // window: a caption measured against anything wider wraps into more
    // lines than were laid out and spills out of the bubble.
    frame(bubble, theme)
        .w(px(width + 2.0))
        .max_w_full()
        .when(!Fill::of(bubble).top, |frame| frame.child(above))
        .child(picture)
        .children(caption)
}
