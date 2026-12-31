//! The open channel: its posts, newest at the bottom as in a chat, each
//! with its picture, words, time and reactions, and its header with the
//! follower count and the mute and unfollow buttons.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::{Local, TimeZone as _};
use gpui::prelude::*;
use gpui::{
    Context, Entity, FontWeight, Image, ImageFormat, ListAlignment, ListState, MouseButton,
    MouseDownEvent, SharedString, Window, div, list, px, rgb,
};
use natizap_protocol::{ChatId, Marked};
use natizap_ui::theme::{ActiveTheme as _, DISPLAY_FONT, Theme};
use natizap_ui::{
    Button, ButtonSize, ButtonVariant, Icon, LinkCard, PictureSize, Tr as _, avatar, pictures,
    verified_seal,
};

use crate::book::ChannelBook;
use crate::files::PostFiles;
use crate::pane::followers;
use crate::store::Post;

mod media;
mod text;

pub use media::ChannelPlayRequested;
use media::Opened;
use text::{HoveredLink, PostMenu};
pub use text::{PhoneRequested, PostForwardRequested};

/// The reactions offered on every post, as on the phone.
const QUICK_REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

/// The posts of the channel open in the `ChannelBook`.
pub struct ChannelFeed {
    book: Entity<ChannelBook>,
    list: ListState,
    files: Entity<PostFiles>,
    /// The channel shown: its posts are numbered on their own.
    channel: Option<ChatId>,
    /// The tiny preview each photo or video came with, by post.
    previews: HashMap<u64, Arc<Image>>,
    /// The card of the page each post links to, by post.
    links: HashMap<u64, LinkCard>,
    /// The words of each post, their markup read, by post.
    texts: HashMap<u64, Marked>,
    /// The link the pointer rests on.
    hovered: Option<HoveredLink>,
    /// The menu open on a post.
    menu: Option<PostMenu>,
    /// The photo or video open over the window.
    opened: Option<Opened>,
    /// The posts the list was last laid out for, oldest first.
    shown: Vec<Post>,
}

impl std::fmt::Debug for ChannelFeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChannelFeed")
            .field("posts", &self.shown.len())
            .finish_non_exhaustive()
    }
}

impl ChannelFeed {
    /// Shows the channel open in `book`.
    pub fn new(book: Entity<ChannelBook>, cx: &mut Context<Self>) -> Self {
        cx.observe(&book, |feed, _, cx| {
            feed.follow(cx);
            cx.notify();
        })
        .detach();
        let files = book.read(cx).files().clone();
        cx.observe(&files, |feed, _, cx| {
            feed.ask_player(cx);
            cx.notify();
        })
        .detach();
        let mut feed = Self {
            book,
            files,
            channel: None,
            list: ListState::new(0, ListAlignment::Bottom, px(400.0)),
            previews: HashMap::new(),
            links: HashMap::new(),
            texts: HashMap::new(),
            hovered: None,
            menu: None,
            opened: None,
            shown: Vec::new(),
        };
        feed.follow(cx);
        feed
    }

    /// Lays the list out again when the posts changed.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let book = self.book.read(cx);
        let mut posts = book.posts().to_vec();
        let channel = book.open_channel().map(|channel| channel.id.clone());
        if channel != self.channel {
            self.channel = channel;
            self.shown.clear();
            self.opened = None;
            self.menu = None;
        }
        posts.reverse();
        if posts == self.shown {
            return;
        }
        self.previews = posts
            .iter()
            .filter_map(|post| {
                Some((
                    post.server_id,
                    preview(post.media.as_ref()?.thumbnail.as_ref()?)?,
                ))
            })
            .collect();
        self.links = posts
            .iter()
            .filter_map(|post| Some((post.server_id, link_card(post)?)))
            .collect();
        self.texts = posts
            .iter()
            .filter_map(|post| Some((post.server_id, Marked::parse(post.text.as_deref()?))))
            .collect();
        // A post fetched again brings a fresh link to its file.
        self.files.update(cx, |files, _| files.forgive());
        let grew_at_end =
            self.shown.last().map(|post| post.server_id) != posts.last().map(|post| post.server_id);
        let same_start = self.shown.first().map(|post| post.server_id)
            == posts.first().map(|post| post.server_id);
        if same_start && !grew_at_end && self.shown.len() == posts.len() {
            // Only counts changed: keep the place and every height.
            self.list.splice(0..posts.len(), posts.len());
        } else {
            let top = self.list.logical_scroll_top();
            let earlier = posts.len().saturating_sub(self.shown.len());
            self.list.reset(posts.len());
            // Earlier posts arrived above: the post at the top stays put.
            if !self.shown.is_empty() && !grew_at_end {
                self.list.scroll_to(gpui::ListOffset {
                    item_ix: top.item_ix + earlier,
                    offset_in_item: top.offset_in_item,
                });
            }
        }
        self.shown = posts;
    }

    fn post(&self, index: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = *cx.theme();
        let Some(post) = self.shown.get(index) else {
            return div().into_any_element();
        };
        let server_id = post.server_id;
        let attachment = self.attachment(post, cx);
        let link = self.links.get(&server_id).filter(|_| attachment.is_none());
        let label = match (&post.text, post.kind) {
            (None, Some(_)) if attachment.is_some() => None,
            (None, Some(kind)) => Some(cx.tr(kind.label())),
            (_, None) => Some(cx.tr("This post was deleted")),
            (Some(_), Some(_)) => None,
        };
        let time = Local
            .timestamp_opt(post.sent_at, 0)
            .single()
            .map_or_else(String::new, |moment| moment.format("%H:%M").to_string());
        let words = self.texts.get(&server_id).map(|marked| {
            self.words(server_id, marked, theme, cx)
                .text_size(px(14.5))
                .line_height(px(21.0))
        });
        let chosen = post.clone();
        let edited = post.edited.then(|| cx.tr("Edited"));
        let card = div()
            .id(("post", server_id))
            .group("post")
            .max_w(px(560.0))
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.raised))
            .map(|card| theme.glass_low(card))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |feed, event: &MouseDownEvent, _, cx| {
                    feed.open_menu(chosen.clone(), event.position, cx);
                }),
            )
            .children(attachment)
            .children(link.map(|link| {
                pictures(PictureSize::Inline).child(link.draw(&format!("post-{server_id}"), theme))
            }))
            .children(label.map(|label| {
                div()
                    .italic()
                    .text_size(px(13.0))
                    .text_color(rgb(theme.muted))
                    .child(label)
            }))
            .children(words)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(11.5))
                    .text_color(rgb(theme.muted))
                    .children(edited)
                    .child(div().flex_1())
                    .child(time),
            )
            .when(!post.reactions.is_empty(), |card| {
                card.child(reactions(&post.reactions, server_id, theme, cx))
            })
            .child(quick_reactions(server_id, theme, cx));
        div()
            .w_full()
            .px_6()
            .py_1p5()
            .flex()
            .justify_center()
            .child(card)
            .into_any_element()
    }

    fn header(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let theme = *cx.theme();
        let channel = self.book.read(cx).open_channel()?.clone();
        let picture = self.book.read(cx).picture(&channel.id);
        let (muting, leaving) = (channel.id.clone(), channel.id.clone());
        let muted = channel.muted;
        Some(
            div()
                .flex_none()
                .h(px(64.0))
                .px_5()
                .flex()
                .items_center()
                .gap_3()
                .bg(rgb(theme.panel))
                .border_b_1()
                .border_color(rgb(theme.line))
                .child(avatar(
                    channel.id.as_str(),
                    &channel.name,
                    picture,
                    px(36.0),
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .truncate()
                                        .font_family(DISPLAY_FONT)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_size(px(16.0))
                                        .child(channel.name.clone()),
                                )
                                .when(channel.verified, |name| {
                                    name.child(verified_seal(16.0, theme))
                                }),
                        )
                        .children(followers(channel.followers, cx).map(|followers| {
                            div()
                                .truncate()
                                .text_size(px(12.5))
                                .text_color(rgb(theme.muted))
                                .child(followers)
                        })),
                )
                .child(
                    Button::new("channel-mute")
                        .icon(Icon::Muted)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .selected(muted)
                        .tooltip(cx.tr(if muted {
                            "Unmute updates"
                        } else {
                            "Mute updates"
                        }))
                        .on_click(cx.listener(move |feed, _, _, cx| {
                            feed.book
                                .update(cx, |book, cx| book.set_muted(&muting, !muted, cx));
                        })),
                )
                .child(
                    Button::new("channel-unfollow")
                        .label(cx.tr("Unfollow"))
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(move |feed, _, _, cx| {
                            feed.book.update(cx, |book, cx| book.unfollow(&leaving, cx));
                        })),
                ),
        )
    }
}

/// The tiny picture `bytes` hold; `None` when there is nothing in them.
fn preview(bytes: &[u8]) -> Option<Arc<Image>> {
    let format = if bytes.starts_with(b"\x89PNG") {
        ImageFormat::Png
    } else {
        ImageFormat::Jpeg
    };
    (!bytes.is_empty()).then(|| Arc::new(Image::from_bytes(format, bytes.to_vec())))
}

/// The card of the page `post` links to.
fn link_card(post: &Post) -> Option<LinkCard> {
    let link = post.link.as_ref()?;
    LinkCard::new(
        link.url.as_deref(),
        link.title.as_deref(),
        link.description.as_deref(),
        link.thumbnail.as_deref().and_then(preview),
    )
}

/// The counted reactions; clicking one adds the account's.
fn reactions(
    counted: &[(String, u64)],
    server_id: u64,
    theme: Theme,
    cx: &mut Context<ChannelFeed>,
) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_wrap()
        .gap_1p5()
        .children(counted.iter().enumerate().map(|(index, (emoji, count))| {
            let chosen = emoji.clone();
            div()
                .id(SharedString::from(format!("reaction-{server_id}-{index}")))
                .px_2()
                .py_0p5()
                .flex()
                .items_center()
                .gap_1()
                .rounded(theme.capsule())
                .bg(rgb(theme.pane))
                .border_1()
                .border_color(rgb(theme.line))
                .text_size(px(12.5))
                .cursor_pointer()
                .hover(|chip| chip.border_color(rgb(theme.accent)))
                .on_click(cx.listener(move |feed, _, _, cx| {
                    feed.book
                        .update(cx, |book, cx| book.react(server_id, &chosen, cx));
                }))
                .child(emoji.clone())
                .child(div().text_color(rgb(theme.muted)).child(count.to_string()))
        }))
}

/// The row of reactions to choose from, shown while the pointer is over
/// the post.
fn quick_reactions(
    server_id: u64,
    theme: Theme,
    cx: &mut Context<ChannelFeed>,
) -> impl IntoElement + use<> {
    div()
        .flex()
        .gap_1()
        .invisible()
        .group_hover("post", Styled::visible)
        .children(QUICK_REACTIONS.iter().map(|&emoji| {
            div()
                .id(SharedString::from(format!("react-{server_id}-{emoji}")))
                .size(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme.capsule())
                .cursor_pointer()
                .hover(|button| button.bg(theme.hover))
                .on_click(cx.listener(move |feed, _, _, cx| {
                    feed.book
                        .update(cx, |book, cx| book.react(server_id, emoji, cx));
                }))
                .child(emoji)
        }))
}

impl Render for ChannelFeed {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let (fetching, reached_start) = {
            let book = self.book.read(cx);
            (book.fetching(), book.reached_start())
        };
        let header = self.header(cx);
        let viewer = self.viewer(window, cx);
        let earlier = (!reached_start && !self.shown.is_empty()).then(|| {
            div().flex().justify_center().py_2().child(
                Button::new("channel-earlier")
                    .label(cx.tr(if fetching {
                        "Loading…"
                    } else {
                        "Earlier posts"
                    }))
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(|feed, _, _, cx| {
                        feed.book.update(cx, ChannelBook::fetch_earlier);
                    })),
            )
        });
        let posts = list(
            self.list.clone(),
            cx.processor(|feed, index, _, cx| feed.post(index, cx)),
        )
        .size_full();
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(theme.pane))
            .text_color(rgb(theme.text))
            .children(header)
            .children(earlier)
            .child(div().flex_1().min_h_0().py_2().child(posts))
            .when(self.shown.is_empty() && fetching, |feed| {
                feed.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(theme.muted))
                        .child(cx.tr("Loading…")),
                )
            })
            .children(self.menu(cx))
            .children(viewer)
    }
}
