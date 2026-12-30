//! A post's words, styled, with links that open, and the menu a right
//! click on a post shows.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    App, ClipboardItem, Context, Div, ElementId, EventEmitter, InteractiveText, Pixels, Point,
    SharedString, StyledText, div,
};
use natizap_markup::{Block, Lit, blocks, runs};
use natizap_protocol::{ChatId, ContentKind, Forward, LinkKind, Mark, Marked};
use natizap_ui::theme::Theme;
use natizap_ui::{Icon, Menu, Tr as _, code_block, is_right_to_left};

use super::ChannelFeed;
use crate::store::Post;

/// The user wants to forward a post: the app asks which chats to send it
/// to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostForwardRequested(pub Forward);

/// A phone number in a post was clicked: the app opens the chat with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneRequested(pub ChatId);

impl EventEmitter<PostForwardRequested> for ChannelFeed {}
impl EventEmitter<PhoneRequested> for ChannelFeed {}

/// The link under the pointer: the stretch of text it is in, and where.
pub(super) type HoveredLink = (SharedString, Range<usize>);

/// The menu open on a post, and where.
pub(super) struct PostMenu {
    post: Post,
    at: Point<Pixels>,
}

impl ChannelFeed {
    /// The words of post `server_id`.
    pub(super) fn words(
        &self,
        server_id: u64,
        marked: &Marked,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        div().flex().flex_col().gap_1p5().children(
            blocks(&marked.text, &marked.marks)
                .into_iter()
                .enumerate()
                .map(|(index, block)| match block {
                    Block::Code(code) => code_block(code, theme).into_any_element(),
                    Block::Prose { text, marks, .. } => {
                        let key = format!("post-{server_id}-text-{index}").into();
                        self.prose(key, text, &marks, theme, cx).into_any_element()
                    }
                }),
        )
    }

    fn prose(
        &self,
        key: SharedString,
        text: SharedString,
        marks: &[(Range<usize>, Mark)],
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let lit = Lit {
            hovered: self
                .hovered
                .as_ref()
                .filter(|(hovered, _)| *hovered == key)
                .map(|(_, range)| range.clone()),
            ..Lit::default()
        };
        let runs = runs(text.len(), marks, &lit, theme);
        let (ranges, links): (Vec<_>, Vec<_>) = marks
            .iter()
            .filter_map(|(range, mark)| match mark {
                Mark::Link(kind) => {
                    Some((range.clone(), (*kind, kind.target(&text[range.clone()]))))
                }
                _ => None,
            })
            .unzip();
        let hover_ranges = ranges.clone();
        let (feed, hover_feed, hover_key) = (cx.weak_entity(), cx.weak_entity(), key.clone());
        div()
            .when(is_right_to_left(&text), Styled::text_right)
            .child(
                InteractiveText::new(ElementId::Name(key), StyledText::new(text).with_runs(runs))
                    .on_click(ranges, move |clicked, _, cx| match links.get(clicked) {
                        Some((LinkKind::Web | LinkKind::Email, target)) => cx.open_url(target),
                        Some((LinkKind::TaxId, target)) => {
                            cx.write_to_clipboard(ClipboardItem::new_string(target.clone()));
                        }
                        Some((LinkKind::Phone, target)) => {
                            let person = ChatId::new(&format!("{target}@s.whatsapp.net"));
                            let _ = feed.update(cx, |_, cx| cx.emit(PhoneRequested(person)));
                        }
                        None => {}
                    })
                    .on_hover(move |index, _, _, cx| {
                        let link = index
                            .and_then(|index| {
                                hover_ranges.iter().find(|range| range.contains(&index))
                            })
                            .map(|range| (hover_key.clone(), range.clone()));
                        let _ = hover_feed.update(cx, |feed, cx| {
                            // Another text's link is that text's to put out.
                            let ours = feed
                                .hovered
                                .as_ref()
                                .is_none_or(|(lit, _)| *lit == hover_key);
                            if feed.hovered != link && (link.is_some() || ours) {
                                feed.hovered = link;
                                cx.notify();
                            }
                        });
                    }),
            )
    }

    /// Shows the menu of `post` at `at`, when there is something to do
    /// with it.
    pub(super) fn open_menu(&mut self, post: Post, at: Point<Pixels>, cx: &mut Context<Self>) {
        if post.text.is_some() || forward(&post).is_some() {
            self.menu = Some(PostMenu { post, at });
            cx.notify();
        }
    }

    /// The menu open on a post.
    pub(super) fn menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let PostMenu { post, at } = self.menu.as_ref()?;
        let feed = cx.weak_entity();
        let close = move |cx: &mut App| {
            let _ = feed.update(cx, |feed, cx| {
                feed.menu = None;
                cx.notify();
            });
        };
        let mut menu = Menu::new().on_dismiss({
            let close = close.clone();
            move |_, cx| close(cx)
        });
        let feed = cx.weak_entity();
        if let Some(message) = forward(post) {
            let close = close.clone();
            menu = menu.action(Icon::Forward, cx.tr("Forward"), move |_, cx| {
                close(cx);
                let _ = feed.update(cx, |_, cx| cx.emit(PostForwardRequested(message.clone())));
            });
        }
        if let Some(text) = post.text.clone() {
            menu = menu.action(Icon::Copy, cx.tr("Copy"), move |_, cx| {
                close(cx);
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            });
        }
        Some(menu.at(*at))
    }
}

/// What forwarding `post` sends; `None` for one that was taken back, or
/// holds what cannot be sent on, such as a poll.
fn forward(post: &Post) -> Option<Forward> {
    let kind = post.kind?;
    let sent = if kind == ContentKind::Text {
        post.text.is_some()
    } else {
        post.media.is_some()
    };
    sent.then(|| Forward {
        kind,
        text: post.text.clone(),
        media: post.media.clone(),
        sound: None,
    })
}

#[cfg(test)]
mod tests {
    use natizap_protocol::Media;

    use super::*;

    #[test]
    fn forwards_what_can_be_sent_on() {
        let post = |kind, media| Post {
            kind,
            media,
            text: Some("words".into()),
            ..Post::default()
        };
        assert!(forward(&post(Some(ContentKind::Text), None)).is_some());
        let photo = post(Some(ContentKind::Photo), Some(Media::default()));
        assert_eq!(
            forward(&photo).map(|forward| (forward.text, forward.media)),
            Some((Some("words".into()), Some(Media::default())))
        );
        assert_eq!(forward(&post(Some(ContentKind::Photo), None)), None);
        assert_eq!(forward(&post(Some(ContentKind::Poll), None)), None);
        assert_eq!(forward(&post(None, None)), None);
    }
}
