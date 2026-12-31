//! The Channels place: the channels followed, and a field to follow one by
//! its link.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{Context, Entity, FontWeight, SharedString, Window, div, px, rgb, svg};
use natizap_protocol::Channel;
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{
    Icon, Submitted, TextInput, Tr as _, avatar, fill, list_empty, place_title, verified_seal,
};

use crate::book::{ChannelBook, FollowError};

/// The channels followed, in place of the chat list.
pub struct ChannelsPane {
    book: Entity<ChannelBook>,
    following: Entity<TextInput>,
    /// Why the last link could not be followed.
    problem: Option<FollowError>,
}

impl std::fmt::Debug for ChannelsPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChannelsPane").finish_non_exhaustive()
    }
}

impl ChannelsPane {
    /// Shows `book`'s channels in `window`.
    pub fn new(book: Entity<ChannelBook>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&book, |_, _, cx| cx.notify()).detach();
        let following = cx.new(|cx| TextInput::new("Follow a channel: paste its link", cx));
        cx.subscribe_in(&following, window, Self::follow).detach();
        // The latest list, each time the place opens.
        book.update(cx, ChannelBook::refresh);
        Self {
            book,
            following,
            problem: None,
        }
    }

    fn follow(
        &mut self,
        _: &Entity<TextInput>,
        Submitted(link): &Submitted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let following = self.book.update(cx, |book, cx| book.follow(link, cx));
        self.following
            .update(cx, |input, cx| input.clear(window, cx));
        self.problem = None;
        cx.spawn(async move |this, cx| {
            let problem = following.await.err();
            let _ = this.update(cx, |pane, cx| {
                pane.problem = problem;
                cx.notify();
            });
        })
        .detach();
    }

    fn row(
        channel: &Channel,
        picture: Option<PathBuf>,
        open: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = *cx.theme();
        let id = channel.id.clone();
        let followers = followers(channel.followers, cx);
        div()
            .id(SharedString::from(format!(
                "channel-{}",
                channel.id.as_str()
            )))
            .mx_2()
            .px_3()
            .py_2()
            .flex()
            .items_center()
            .gap_3()
            .rounded(theme.corner(8.0))
            .cursor_pointer()
            .when(open, |row| row.bg(rgb(theme.raised)))
            .hover(|row| row.bg(theme.hover))
            .on_click(cx.listener(move |pane, _, _, cx| {
                pane.book.update(cx, |book, cx| book.open(id.clone(), cx));
            }))
            .child(avatar(
                channel.id.as_str(),
                &channel.name,
                picture,
                px(44.0),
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
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(channel.name.clone()),
                            )
                            .when(channel.verified, |name| {
                                name.child(verified_seal(15.0, theme))
                            }),
                    )
                    .children(followers.map(|followers| {
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_size(px(12.5))
                            .text_color(rgb(theme.muted))
                            .child(
                                svg()
                                    .path(Icon::Community.path())
                                    .size(px(14.0))
                                    .flex_none()
                                    .text_color(rgb(theme.muted)),
                            )
                            .child(div().min_w_0().truncate().child(followers))
                    })),
            )
            .when(channel.muted, |row| {
                row.child(
                    svg()
                        .path(Icon::Muted.path())
                        .size(px(14.0))
                        .flex_none()
                        .text_color(rgb(theme.muted)),
                )
            })
    }
}

/// "12,4 mil seguidores" style counts, as WhatsApp shortens them; `None`
/// while the count is not known.
pub(crate) fn followers(count: u64, cx: &gpui::App) -> Option<String> {
    if count == 0 {
        return None;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "a follower count shown to one decimal place"
    )]
    let (number, template) = match count {
        0..1_000 => (count.to_string(), cx.tr("{count} followers")),
        1_000..1_000_000 => (
            format!("{:.1}", count as f64 / 1_000.0),
            cx.tr("{count}K followers"),
        ),
        _ => (
            format!("{:.1}", count as f64 / 1_000_000.0),
            cx.tr("{count}M followers"),
        ),
    };
    let number = number.trim_end_matches(".0");
    // Portuguese writes the decimal point as a comma.
    let number = match cx.language() {
        natizap_ui::Language::Portuguese => number.replace('.', ","),
        natizap_ui::Language::English => number.to_owned(),
    };
    Some(fill(template, &[("count", &number)]))
}

fn problem_line(problem: &FollowError, theme: Theme, cx: &gpui::App) -> impl IntoElement + use<> {
    div()
        .px_5()
        .text_size(px(12.0))
        .text_color(rgb(theme.alert))
        .child(match problem {
            FollowError::NotALink => cx.tr("That is not a channel link."),
            FollowError::Refused => cx.tr("No channel could be followed with that link."),
        })
}

impl Render for ChannelsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let (channels, open) = {
            let book = self.book.read(cx);
            (
                book.channels().to_vec(),
                book.open_channel().map(|channel| channel.id.clone()),
            )
        };
        let rows: Vec<_> = channels
            .iter()
            .map(|channel| {
                let is_open = open.as_ref() == Some(&channel.id);
                let picture = self.book.read(cx).picture(&channel.id);
                Self::row(channel, picture, is_open, cx).into_any_element()
            })
            .collect();
        let empty = rows.is_empty();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .text_color(rgb(theme.text))
            .child(place_title(cx.tr("Channels")).mb_0())
            .child(
                div()
                    .mx_3()
                    .px_3()
                    .h(px(36.0))
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(theme.capsule())
                    .bg(rgb(theme.raised))
                    .text_size(px(14.0))
                    .child(
                        svg()
                            .path(Icon::Link.path())
                            .size(px(15.0))
                            .flex_none()
                            .text_color(rgb(theme.muted)),
                    )
                    .child(div().flex_1().min_w_0().child(self.following.clone())),
            )
            .children(
                self.problem
                    .as_ref()
                    .map(|problem| problem_line(problem, theme, cx)),
            )
            .child(
                div()
                    .id("channel-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pb_3()
                    .children(rows)
                    .when(empty, |list| {
                        list.child(list_empty(
                            Icon::Channel,
                            cx.tr("No channels yet"),
                            cx.tr("Paste a channel's link above to follow it."),
                            theme,
                        ))
                    }),
            )
    }
}
