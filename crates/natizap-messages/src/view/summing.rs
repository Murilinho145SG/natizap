//! "What you missed": a card over the open chat's messages summing up
//! what others wrote while the user was away, each message it names a
//! click away.

use chrono::{Local, TimeZone as _};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, FontWeight, SharedString, Stateful, Task, WeakEntity, div, px,
    rgb, svg,
};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Button, ButtonSize, ButtonVariant, Icon, Tr as _, fill};

use super::ConversationView;
use crate::summary::{Digest, Pick, Shared, Why};

/// Unread messages from which the band offers a summary; fewer in groups,
/// where many people talk past each other.
const OFFERED_FROM: u32 = 20;
const OFFERED_FROM_IN_GROUPS: u32 = 5;

/// People named one by one among the most active; the rest are counted.
const PEOPLE_NAMED: usize = 3;

/// The summary card, while it shows.
#[derive(Debug)]
pub(super) enum Summing {
    /// The chat is being read.
    Reading(#[expect(dead_code, reason = "held so the reading is not dropped")] Task<()>),
    /// What the user missed.
    Ready(Box<Digest>),
    /// Nobody else wrote anything to sum up.
    Nothing,
}

impl ConversationView {
    /// Sums up what the user missed in the open chat in a card over its
    /// messages; asked again, closes the card.
    pub(super) fn sum_up(&mut self, cx: &mut Context<Self>) {
        if self.summing.take().is_some() {
            cx.notify();
            return;
        }
        let you = cx.tr("You").to_owned();
        let unread = self.unread.count();
        let Some(reading) = self.log.read(cx).sum_up(self.pane, unread, you, cx) else {
            return;
        };
        let task = cx.spawn(async move |this, cx| {
            let digest = reading.await;
            let _ = this.update(cx, |this, cx| {
                if matches!(this.summing, Some(Summing::Reading(_))) {
                    this.summing = Some(
                        digest.map_or(Summing::Nothing, |digest| Summing::Ready(Box::new(digest))),
                    );
                    cx.notify();
                }
            });
        });
        self.summing = Some(Summing::Reading(task));
        cx.notify();
    }

    /// Whether the unread band offers to sum up `count` unread messages:
    /// many of them, fewer in a group.
    pub(super) fn offers_summary(count: u32, group: bool) -> bool {
        count
            >= if group {
                OFFERED_FROM_IN_GROUPS
            } else {
                OFFERED_FROM
            }
    }

    /// Goes to the message `pick` names, in the open chat.
    fn go_to_pick(&mut self, pick: &Pick, cx: &mut Context<Self>) {
        let Some(chats) = self
            .log
            .read(cx)
            .open_chat(self.pane)
            .map(|chat| chat.addresses.clone())
        else {
            return;
        };
        self.go_to(pick.id.clone().into(), pick.sent_at, chats, cx);
    }

    /// The card, when asked for.
    pub(super) fn summary_card(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let summing = self.summing.as_ref()?;
        let theme = *cx.theme();
        let card = div()
            .id("summary")
            .mx_4()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .max_h(px(360.0))
            .overflow_y_scroll()
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.raised))
            .text_size(px(13.0))
            .text_color(rgb(theme.text));
        let card = theme.glass_low(card);
        let (subtitle, body) = match summing {
            Summing::Reading(_) => (cx.tr("Reading the chat…").to_owned(), Vec::new()),
            Summing::Nothing => (
                cx.tr("Nobody else wrote since your last message.")
                    .to_owned(),
                Vec::new(),
            ),
            Summing::Ready(digest) => (span_line(digest, cx), Self::digest_body(digest, theme, cx)),
        };
        Some(
            card.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        svg()
                            .path(Icon::Summary.path())
                            .size(px(16.0))
                            .flex_none()
                            .text_color(rgb(theme.accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(cx.tr("What you missed").to_owned()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(theme.muted))
                                    .truncate()
                                    .child(subtitle),
                            ),
                    )
                    .child(
                        Button::new("summary-close")
                            .icon(Icon::Close)
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .round()
                            .tooltip(cx.tr("Close"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.summing = None;
                                cx.notify();
                            })),
                    ),
            )
            .children(body),
        )
    }

    fn digest_body(digest: &Digest, theme: Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut body: Vec<AnyElement> = Vec::new();
        let muted = |text: String| {
            div()
                .text_size(px(12.0))
                .text_color(rgb(theme.muted))
                .child(text)
                .into_any_element()
        };
        if digest.people.len() > 1 {
            body.push(muted(people_line(digest, cx)));
        }
        if !digest.topics.is_empty() {
            body.push(muted(fill(
                cx.tr("Talked about: {topics}"),
                &[("topics", &digest.topics.join(", "))],
            )));
        }
        for (heading, picks) in [
            ("For you", &digest.involving),
            ("Highlights", &digest.standouts),
        ] {
            if picks.is_empty() {
                continue;
            }
            body.push(heading_row(cx.tr(heading), theme));
            for (index, pick) in picks.iter().enumerate() {
                body.push(Self::pick_row(heading, index, pick, theme, cx));
            }
        }
        let shared: Vec<(&'static str, &Shared)> = [
            ("{count} links", digest.links.as_ref()),
            ("{count} photos and videos", digest.media.as_ref()),
            ("{count} documents", digest.documents.as_ref()),
        ]
        .into_iter()
        .filter_map(|(label, shared)| Some((label, shared?)))
        .collect();
        if !shared.is_empty() {
            body.push(heading_row(cx.tr("Shared"), theme));
            let mut chips = div().flex().flex_wrap().gap_2();
            for (label, shared) in shared {
                let first = shared.first.clone();
                chips = chips.child(
                    Button::new(SharedString::from(format!("summary-shared-{label}")))
                        .label(fill(cx.tr(label), &[("count", &shared.count.to_string())]))
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(move |this, _, _, cx| this.go_to_pick(&first, cx))),
                );
            }
            body.push(chips.into_any_element());
        }
        body
    }

    fn pick_row(
        section: &str,
        index: usize,
        pick: &Pick,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mark: AnyElement = match pick.why {
            Why::Mention => mark_text("@", theme).into_any_element(),
            Why::Question => mark_text("?", theme).into_any_element(),
            Why::Reply => mark_icon(Icon::Reply, theme).into_any_element(),
            Why::Standout => mark_icon(Icon::Star, theme).into_any_element(),
        };
        let text = pick
            .text
            .clone()
            .unwrap_or_else(|| cx.tr(pick.kind.label()).to_owned());
        let gone_to = pick.clone();
        div()
            .id(SharedString::from(format!("summary-{section}-{index}")))
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(theme.corner(6.0))
            .cursor_pointer()
            .hover(|row| row.bg(rgb(theme.pane)))
            .on_click(cx.listener(move |this, _, _, cx| this.go_to_pick(&gone_to, cx)))
            .child(mark)
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM)
                    .child(pick.who.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(theme.muted))
                    .child(text.replace('\n', " ")),
            )
            .into_any_element()
    }
}

/// The unread band's offer to sum up what the user missed.
pub(super) fn sum_up_button(view: &WeakEntity<ConversationView>, cx: &App) -> AnyElement {
    let view = view.clone();
    Button::new("summary-offer")
        .icon(Icon::Summary)
        .label(cx.tr("Sum up"))
        .size(ButtonSize::Small)
        .variant(ButtonVariant::Secondary)
        .on_click(move |_, _, cx| {
            let _ = view.update(cx, |this, cx| {
                if this.summing.is_none() {
                    this.sum_up(cx);
                }
            });
        })
        .into_any_element()
}

/// "12 messages from 4 people · since 14:32".
fn span_line(digest: &Digest, cx: &App) -> String {
    let since = Local
        .timestamp_opt(digest.span.0, 0)
        .single()
        .map_or_else(String::new, |sent| {
            if sent.date_naive() == Local::now().date_naive() {
                sent.format("%H:%M").to_string()
            } else {
                sent.format("%d/%m %H:%M").to_string()
            }
        });
    let count = digest.messages.to_string();
    let people = digest.people.len().to_string();
    let line = match (digest.messages, digest.people.len()) {
        (1, _) => cx.tr("1 message"),
        (_, 1) => cx.tr("{count} messages"),
        _ => cx.tr("{count} messages from {people} people"),
    };
    let line = fill(line, &[("count", &count), ("people", &people)]);
    fill(
        cx.tr("{line} · since {time}"),
        &[("line", &line), ("time", &since)],
    )
}

/// "Most active: Bia (4), Caio (3), Ana (2) and 3 others".
fn people_line(digest: &Digest, cx: &App) -> String {
    let named: Vec<String> = digest
        .people
        .iter()
        .take(PEOPLE_NAMED)
        .map(|(name, count)| format!("{name} ({count})"))
        .collect();
    let named = named.join(", ");
    let named = match digest.people.len().saturating_sub(PEOPLE_NAMED) {
        0 => named,
        1 => fill(cx.tr("{named} and 1 other"), &[("named", &named)]),
        others => fill(
            cx.tr("{named} and {others} others"),
            &[("named", &named), ("others", &others.to_string())],
        ),
    };
    fill(cx.tr("Most active: {people}"), &[("people", &named)])
}

fn heading_row(text: &str, theme: Theme) -> AnyElement {
    div()
        .pt_1()
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme.muted))
        .child(text.to_uppercase())
        .into_any_element()
}

fn mark_text(text: &'static str, theme: Theme) -> Div {
    div()
        .w(px(14.0))
        .flex_none()
        .text_center()
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(theme.accent))
        .child(text)
}

fn mark_icon(icon: Icon, theme: Theme) -> Div {
    div().w(px(14.0)).flex_none().child(
        svg()
            .path(icon.path())
            .size(px(13.0))
            .text_color(rgb(theme.accent)),
    )
}
