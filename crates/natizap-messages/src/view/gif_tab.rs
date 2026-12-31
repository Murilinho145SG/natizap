//! The GIF tab of the composer's tray: a search field over a grid of the
//! GIFs sent and received, favorites first. A GIF plays while the pointer
//! rests on it and goes to the open chat on a click.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, Entity, ImageSource, ObjectFit, SharedString, Stateful, WeakEntity,
    div, img, px, rgb, svg,
};
use natizap_playback::{Retired, VideoLoop};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{EMOJI_PICKER_WIDTH, Icon, Menu, TextInput, Tooltip, Tr as _};
use natizap_ui::{PictureSize, pictures};

use super::ConversationView;
use crate::gifs::{Gif, GifShelf};
use crate::items::{Bubble, MediaView};
use crate::media_view::gif_badge;

/// Space between GIFs, and around the grid.
const GAP: f32 = 6.0;
/// Height of a GIF in the grid; two share a row.
const CELL_HEIGHT: f32 = 104.0;

/// What the GIF tab shows and keeps between openings.
pub(super) struct GifTray {
    shelf: GifShelf,
    search: Entity<TextInput>,
    /// The GIF the pointer rests on, which plays.
    hovered: Option<String>,
    /// Pictures GIFs no longer show, freed at the conversation's draw.
    pub(crate) retired: Retired,
}

impl std::fmt::Debug for GifTray {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GifTray").finish_non_exhaustive()
    }
}

impl GifTray {
    /// An empty tray, its search field following what is typed.
    pub(super) fn new(cx: &mut Context<ConversationView>) -> Self {
        let search = cx.new(|cx| TextInput::new("Search GIFs", cx));
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        Self {
            shelf: GifShelf::default(),
            search,
            hovered: None,
            retired: Retired::default(),
        }
    }

    /// Whether the GIF of message `message_id` is a favorite.
    pub(super) fn is_favorite(&self, message_id: &str) -> bool {
        self.shelf.is_favorite(message_id)
    }
}

impl ConversationView {
    /// Where GIFs drawn in this conversation leave the pictures they no
    /// longer show.
    pub(crate) fn gif_retired(&self) -> Retired {
        self.gif_tray.retired.clone()
    }

    /// Whether the GIF of message `message_id` is a favorite.
    pub(super) fn is_favorite_gif(&self, message_id: &str) -> bool {
        self.gif_tray.is_favorite(message_id)
    }

    /// `menu` with a GIF's own action first: keeping it among the GIF
    /// favorites, or taking it out.
    pub(super) fn with_favorite_gif(
        &self,
        menu: Menu,
        bubble: &Bubble,
        cx: &mut Context<Self>,
    ) -> Menu {
        let Some(media) = bubble.media.clone().filter(|media| media.fetch.media.gif) else {
            return menu;
        };
        let favorite = self.is_favorite_gif(&media.fetch.message_id);
        let view: WeakEntity<Self> = cx.weak_entity();
        menu.action(
            Icon::Gif,
            cx.tr(if favorite {
                "Remove from GIF favorites"
            } else {
                "Add to GIF favorites"
            }),
            move |_, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.close_message_popup(cx);
                    view.toggle_gif_favorite(&media, cx);
                });
            },
        )
    }

    /// Reads the GIFs again, as the tab opens: new ones may have come.
    pub(super) fn load_gifs(&mut self, cx: &mut Context<Self>) {
        let reading = self.log.read(cx).gifs(cx);
        cx.spawn(async move |this, cx| {
            let read = reading.await;
            let _ = this.update(cx, |this, cx| {
                this.gif_tray.shelf = read;
                cx.notify();
            });
        })
        .detach();
    }

    /// Keeps the GIF `media` among favorites, or takes it out.
    pub(super) fn toggle_gif_favorite(&mut self, media: &MediaView, cx: &mut Context<Self>) {
        let id = media.fetch.message_id.clone();
        let favorite = !self.gif_tray.is_favorite(&id);
        self.gif_tray.shelf.set_favorite(&id, favorite);
        self.log.read(cx).set_gif_favorite(id, favorite, cx);
        // A GIF made a favorite from its chat shows at once in the tab.
        if favorite {
            self.load_gifs(cx);
        }
        cx.notify();
    }

    /// Sends the GIF `media` to the open chat and closes the tray.
    fn send_picked_gif(&mut self, media: &MediaView, cx: &mut Context<Self>) {
        let file = media
            .file
            .clone()
            .filter(|file| file.exists())
            .or_else(|| self.log.read(cx).saved_file(&media.fetch));
        let (pane, sent) = (self.pane, media.fetch.media.clone());
        let reply = self.take_reply(cx);
        self.log
            .update(cx, |log, cx| log.send_gif(pane, sent, file, reply, cx));
        self.tray.close();
        cx.notify();
    }

    /// The tab's content: the search field and the grid.
    pub(super) fn gif_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let tray = &self.gif_tray;
        let query = tray.search.read(cx).text().to_owned();
        let shown = tray.shelf.shown(&query);
        let width = (EMOJI_PICKER_WIDTH - 3.0 * GAP) / 2.0;
        let grid: AnyElement = if shown.is_empty() {
            div()
                .px_3()
                .py_4()
                .text_size(px(13.0))
                .text_color(rgb(theme.muted))
                .child(cx.tr(if query.trim().is_empty() {
                    "No GIFs yet. The GIFs sent and received in your chats show here."
                } else {
                    "No GIFs match."
                }))
                .into_any_element()
        } else {
            div()
                .p(px(GAP))
                .flex()
                .flex_wrap()
                .gap(px(GAP))
                .children(
                    shown
                        .into_iter()
                        .enumerate()
                        .map(|(index, gif)| self.gif_cell(index, gif, width, cx)),
                )
                .into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .m(px(GAP))
                    .h(px(34.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(theme.corner(8.0))
                    .bg(rgb(theme.deep))
                    .child(
                        svg()
                            .path(Icon::Search.path())
                            .size(px(14.0))
                            .text_color(rgb(theme.muted)),
                    )
                    .child(div().flex_1().min_w_0().child(tray.search.clone())),
            )
            .child(
                div()
                    .id("gif-grid")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(grid),
            )
            .into_any_element()
    }

    fn gif_cell(
        &self,
        index: usize,
        gif: &Gif,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = *cx.theme();
        let tray = &self.gif_tray;
        let media = gif.media.clone();
        let id = media.fetch.message_id.clone();
        let favorite = tray.is_favorite(&id);
        let playing = tray.hovered.as_deref() == Some(id.as_str());
        let file = media.file.clone().filter(|file| file.exists());
        let shown: AnyElement = match (&file, playing) {
            (Some(file), true) => VideoLoop::new(
                SharedString::from(format!("tray-gif-{id}")),
                file.clone(),
                tray.retired.clone(),
            )
            .into_any_element(),
            _ => still(&media, theme),
        };
        div()
            .id(("gif", index))
            .w(px(width))
            .h(px(CELL_HEIGHT))
            .relative()
            .rounded(theme.corner(8.0))
            .overflow_hidden()
            .bg(rgb(theme.deep))
            .cursor_pointer()
            .child(shown)
            .child(gif_badge(theme))
            .child(star(index, &media, favorite, playing, cx))
            .on_hover(cx.listener({
                let id = id.clone();
                move |this, hovered: &bool, _, cx| {
                    let tray = &mut this.gif_tray;
                    if *hovered {
                        tray.hovered = Some(id.clone());
                    } else if tray.hovered.as_deref() == Some(id.as_str()) {
                        tray.hovered = None;
                    }
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.send_picked_gif(&media, cx)))
    }
}

/// The GIF's still: its video's still, else the preview it came with,
/// else what it is.
fn still(media: &MediaView, theme: Theme) -> AnyElement {
    let source: Option<ImageSource> = media
        .poster
        .clone()
        .filter(|poster| poster.exists())
        .map(Into::into)
        .or_else(|| media.preview.clone().map(Into::into));
    match source {
        Some(source) => pictures(PictureSize::Sticker)
            .size_full()
            .child(img(source).size_full().object_fit(ObjectFit::Cover))
            .into_any_element(),
        None => div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path(Icon::Gif.path())
                    .size(px(28.0))
                    .text_color(rgb(theme.muted)),
            )
            .into_any_element(),
    }
}

/// The star keeping a GIF among favorites: always shown on favorites, on
/// the others while the pointer rests on them.
fn star(
    index: usize,
    media: &MediaView,
    favorite: bool,
    hovered: bool,
    cx: &mut Context<ConversationView>,
) -> impl IntoElement + use<> {
    let theme = *cx.theme();
    let media = media.clone();
    div()
        .id(("gif-star", index))
        .absolute()
        .top_1()
        .right_1()
        .size(px(24.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.capsule())
        .bg(rgb(theme.deep))
        .when(!favorite && !hovered, Styled::invisible)
        .tooltip(Tooltip::text(cx.tr(if favorite {
            "Remove from GIF favorites"
        } else {
            "Add to GIF favorites"
        })))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.toggle_gif_favorite(&media, cx);
        }))
        .child(
            svg()
                .path(Icon::Star.path())
                .size(px(13.0))
                .text_color(rgb(if favorite { theme.text } else { theme.muted })),
        )
}
