//! The photo or video of a post: in the post, and large over the window.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{
    AnyElement, AnyView, Context, EventEmitter, FocusHandle, ImageSource, KeyDownEvent, ObjectFit,
    Window, anchored, deferred, div, img, point, px, rgb, rgba, svg,
};
use natizap_protocol::{ContentKind, Media};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Button, ButtonVariant, Icon, PictureSize, Tr as _, pictures};

use super::ChannelFeed;
use crate::files::{Progress, Wanted, name};
use crate::store::Post;

/// The most a photo or video takes of the post, wide and high.
const MOST: [f32; 2] = [536.0, 420.0];
/// The longest side of a sticker.
const STICKER: f32 = 160.0;

/// A video opened over the window is on disk; the app answers with a
/// player through [`ChannelFeed::show_player`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelPlayRequested {
    /// The post, to hand the player back with.
    pub post: u64,
    pub file: PathBuf,
}

impl EventEmitter<ChannelPlayRequested> for ChannelFeed {}

/// The post whose photo or video is open over the window.
pub(super) struct Opened {
    post: Post,
    /// The video's player, once the app made it.
    player: Option<AnyView>,
    /// The app was asked for a player.
    asked: bool,
    focus: FocusHandle,
    /// What had the keyboard before, to give it back.
    before: Option<FocusHandle>,
}

impl ChannelFeed {
    /// Plays `player`, the app's answer to a [`ChannelPlayRequested`], if
    /// its post is still open.
    pub fn show_player(&mut self, post: u64, player: AnyView, cx: &mut Context<Self>) {
        if let Some(opened) = self.opened.as_mut().filter(|o| o.post.server_id == post) {
            opened.player = Some(player);
            cx.notify();
        }
    }

    /// Closes the photo or video open, for when another place takes the
    /// channel's: a video would play on unseen.
    pub fn close_media(&mut self, cx: &mut Context<Self>) {
        if self.opened.take().is_some() {
            cx.notify();
        }
    }

    /// Where `post`'s photo or video stands, asked for if it was not yet.
    fn file(&self, post: &Post, cx: &mut Context<Self>) -> Option<Progress> {
        let extension = match post.kind? {
            ContentKind::Video => "mp4",
            ContentKind::Sticker => "webp",
            _ => "jpg",
        };
        self.fetched(post, extension, post.kind?, post.media.clone()?, cx)
    }

    /// Where the sharper still of `post`'s video stands, when it has one.
    fn still(&self, post: &Post, cx: &mut Context<Self>) -> Option<Progress> {
        let still = post.media.as_ref()?.hd_thumbnail_download()?;
        self.fetched(post, "still.jpg", ContentKind::Photo, still, cx)
    }

    fn fetched(
        &self,
        post: &Post,
        extension: &str,
        kind: ContentKind,
        media: Media,
        cx: &mut Context<Self>,
    ) -> Option<Progress> {
        let name = name(self.channel.as_ref()?, post.server_id, &media, extension);
        self.files.update(cx, |files, cx| {
            files.want(
                Wanted {
                    name: name.clone(),
                    kind,
                    media,
                },
                cx,
            );
            files.progress(&name).cloned()
        })
    }

    /// The best picture of `post` there is: its photo, a still of its
    /// video, or the tiny preview that came with either.
    fn picture(&self, post: &Post, cx: &mut Context<Self>) -> Option<ImageSource> {
        let file = if post.kind == Some(ContentKind::Video) {
            self.still(post, cx)
        } else {
            self.file(post, cx)
        };
        match file {
            Some(Progress::Here(path)) => Some(path.into()),
            _ => self
                .previews
                .get(&post.server_id)
                .cloned()
                .map(ImageSource::from),
        }
    }

    /// `post`'s photo, video or sticker inside the post, a click opening
    /// it; `None` when it has none.
    pub(super) fn attachment(&self, post: &Post, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = *cx.theme();
        let kind = post.kind?;
        let media = post.media.as_ref()?;
        if media.is_lottie()
            || !matches!(
                kind,
                ContentKind::Photo | ContentKind::Video | ContentKind::Sticker
            )
        {
            return None;
        }
        let sticker = kind == ContentKind::Sticker;
        let most = if sticker { [STICKER, STICKER] } else { MOST };
        let [width, height] = fit(media, most);
        let picture = self.picture(post, cx);
        let empty = picture.is_none();
        let frame = div()
            .id(("post-media", post.server_id))
            .relative()
            .w(px(width))
            .max_w_full()
            .aspect_ratio(width / height)
            .rounded(theme.corner(8.0))
            .overflow_hidden()
            .when(!sticker, |frame| frame.bg(rgb(theme.deep)))
            .children(picture.map(|picture| {
                pictures(PictureSize::Inline)
                    .size_full()
                    .child(img(picture).size_full().object_fit(ObjectFit::Cover))
            }))
            .when(empty && kind == ContentKind::Photo, |frame| {
                frame.child(centred(symbol(Icon::Camera, theme)))
            })
            .when(kind == ContentKind::Video, |frame| {
                frame.child(centred(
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
                                .text_color(gpui::white()),
                        ),
                ))
            });
        if sticker {
            return Some(frame.into_any_element());
        }
        let opened = post.clone();
        Some(
            frame
                .cursor_pointer()
                .on_click(cx.listener(move |feed, _, window, cx| {
                    feed.open(opened.clone(), window, cx);
                }))
                .into_any_element(),
        )
    }

    fn open(&mut self, post: Post, window: &mut Window, cx: &mut Context<Self>) {
        // One that failed is tried again, as a tap does on the phone.
        self.files.update(cx, |files, _| files.forgive());
        let focus = cx.focus_handle();
        let before = window.focused(cx);
        window.focus(&focus, cx);
        self.opened = Some(Opened {
            post,
            player: None,
            asked: false,
            focus,
            before,
        });
        self.ask_player(cx);
        cx.notify();
    }

    /// Asks the app for a player once the video open is on disk.
    pub(super) fn ask_player(&mut self, cx: &mut Context<Self>) {
        let Some(post) = self
            .opened
            .as_ref()
            .filter(|opened| !opened.asked && opened.post.kind == Some(ContentKind::Video))
            .map(|opened| opened.post.clone())
        else {
            return;
        };
        if let Some(Progress::Here(file)) = self.file(&post, cx) {
            if let Some(opened) = &mut self.opened {
                opened.asked = true;
            }
            cx.emit(ChannelPlayRequested {
                post: post.server_id,
                file,
            });
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(before) = self.opened.take().and_then(|opened| opened.before) {
            window.focus(&before, cx);
        }
        cx.notify();
    }

    /// The photo or video open, over the whole window.
    pub(super) fn viewer(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let theme = *cx.theme();
        let opened = self.opened.as_ref()?;
        let post = &opened.post;
        let content = if let Some(player) = &opened.player {
            div().size_full().child(player.clone()).into_any_element()
        } else {
            let picture = self.picture(post, cx);
            let note = match self.file(post, cx) {
                Some(Progress::Here(_)) if post.kind != Some(ContentKind::Video) => None,
                Some(Progress::Failed) => Some(cx.tr("Could not download it")),
                _ => Some(cx.tr("Loading…")),
            };
            div()
                .relative()
                .size_full()
                .children(picture.map(|picture| {
                    pictures(PictureSize::Full)
                        .size_full()
                        .child(img(picture).size_full().object_fit(ObjectFit::Contain))
                }))
                .children(note.map(|note| {
                    centred(
                        div()
                            .px_4()
                            .py_2()
                            .rounded(theme.capsule())
                            .bg(theme.scrim)
                            .text_color(gpui::white())
                            .child(note),
                    )
                }))
                .into_any_element()
        };
        let size = window.viewport_size();
        let layer = div()
            .id("post-viewer")
            .track_focus(&opened.focus)
            .on_key_down(cx.listener(|feed, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    feed.close(window, cx);
                    cx.stop_propagation();
                }
            }))
            .w(size.width)
            .h(size.height)
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .bg(rgba((theme.deep << 8) | 0xf2))
            .text_color(rgb(theme.text))
            .occlude()
            .child(
                div().flex_none().flex().justify_end().child(
                    Button::new("close-post")
                        .icon(Icon::Close)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .tooltip(cx.tr("Close (Esc)"))
                        .on_click(cx.listener(|feed, _, window, cx| feed.close(window, cx))),
                ),
            )
            .child(div().flex_1().min_h_0().child(content));
        Some(deferred(anchored().position(point(px(0.0), px(0.0))).child(layer)).with_priority(2))
    }
}

fn centred(child: impl IntoElement) -> gpui::Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(child)
}

fn symbol(icon: Icon, theme: Theme) -> gpui::Svg {
    svg()
        .path(icon.path())
        .size(px(32.0))
        .text_color(rgb(theme.muted))
}

/// The size `media` is drawn at: its own shape, as large as `most` allows
/// but never so narrow that it cannot be told what it is; a square when it
/// does not say its size.
#[expect(
    clippy::cast_precision_loss,
    reason = "picture sides are far below f32's exact range"
)]
fn fit(media: &Media, most: [f32; 2]) -> [f32; 2] {
    let [widest, highest] = most;
    let ratio = match (media.width, media.height) {
        (Some(width), Some(height)) if width > 0 && height > 0 => width as f32 / height as f32,
        _ => 1.0,
    };
    let ratio = ratio.clamp(0.4, 3.0);
    let width = widest.min(highest * ratio);
    [width, width / ratio]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_keeps_its_shape_within_the_post() {
        let sized = |width, height| {
            let media = Media {
                width,
                height,
                ..Media::default()
            };
            fit(&media, [500.0, 400.0]).map(f32::round)
        };
        assert_eq!(sized(Some(2000), Some(1000)), [500.0, 250.0]);
        assert_eq!(sized(Some(1000), Some(2000)), [200.0, 400.0]);
        assert_eq!(sized(Some(100), Some(90_000)), [160.0, 400.0]);
        assert_eq!(sized(None, None), [400.0, 400.0]);
    }
}
