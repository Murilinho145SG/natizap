//! The Calls place: the call history, newest first, missed calls in the
//! alert colour, back-to-back calls with the same person as one row.

use std::collections::HashSet;

use chrono::{Local, TimeZone as _};
use gpui::prelude::*;
use gpui::{
    App, Context, Entity, EventEmitter, FontWeight, SharedString, Window, div, px, rgb, svg,
};
use natizap_profiles::ProfilePictures;
use natizap_protocol::{CallOutcome, CallRecord, ChatId};
use natizap_ui::i18n::day_label;
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{
    Button, ButtonVariant, Icon, Tr as _, avatar, call_length, day_title, list_empty, place_title,
};

use crate::group::CallGroup;
use crate::log::CallLog;

const AVATAR: f32 = 44.0;

/// The user picked a call: the app opens its chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallChatRequested(pub ChatId);

/// The user asked to call someone back from the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallBackRequested {
    /// Who to call.
    pub peer: ChatId,
    /// With the camera on, as the call being returned was.
    pub video: bool,
}

/// The call history, in place of the chat list.
pub struct CallsPane {
    log: Entity<CallLog>,
    pictures: Entity<ProfilePictures>,
    /// Rows opened to show each call, by their newest call's id.
    open: HashSet<String>,
    /// Only the calls nobody answered here show.
    missed_only: bool,
}

impl std::fmt::Debug for CallsPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CallsPane").finish_non_exhaustive()
    }
}

impl EventEmitter<CallChatRequested> for CallsPane {}
impl EventEmitter<CallBackRequested> for CallsPane {}

impl CallsPane {
    /// Shows `log`'s calls.
    pub fn new(
        log: Entity<CallLog>,
        pictures: Entity<ProfilePictures>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&log, |_, _, cx| cx.notify()).detach();
        cx.observe(&pictures, |_, _, cx| cx.notify()).detach();
        Self {
            log,
            pictures,
            open: HashSet::new(),
            missed_only: false,
        }
    }

    fn row(&self, group: &CallGroup, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = *cx.theme();
        let call = group.latest().clone();
        let chat = call.group.clone().unwrap_or_else(|| call.peer.clone());
        let title = self.log.read(cx).title(&chat);
        let picture = self
            .pictures
            .update(cx, |pictures, cx| pictures.picture(&chat, cx));
        let count = group.calls.len();
        let opened = self.open.contains(&call.id);
        let missed = call.outcome == CallOutcome::Missed;
        let name = if count > 1 {
            format!("{title} ({count})")
        } else {
            title.to_string()
        };
        let (key, opening) = (call.id.clone(), chat.clone());
        let back = call_back(&call, cx);
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .id(SharedString::from(format!("call-{}", call.id)))
                    .mx_2()
                    .px_3()
                    .py_2()
                    .flex()
                    .items_center()
                    .gap_3()
                    .rounded(theme.corner(8.0))
                    .cursor_pointer()
                    .hover(|row| row.bg(theme.hover))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(CallChatRequested(opening.clone()));
                    }))
                    .child(avatar(chat.as_str(), &title, picture, px(AVATAR)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .when(missed && call.incoming, |name| {
                                        name.text_color(rgb(theme.alert))
                                    })
                                    .child(name),
                            )
                            .child(summary(&call, cx)),
                    )
                    .children(back)
                    .when(count > 1, |row| {
                        row.child(
                            Button::new(SharedString::from(format!("call-more-{}", call.id)))
                                .icon(if opened {
                                    Icon::ChevronUp
                                } else {
                                    Icon::ChevronDown
                                })
                                .variant(ButtonVariant::Ghost)
                                .round()
                                .tooltip(cx.tr(if opened {
                                    "Show less"
                                } else {
                                    "Show each call"
                                }))
                                .on_click(cx.listener(move |pane, _, _, cx| {
                                    cx.stop_propagation();
                                    if !pane.open.remove(&key) {
                                        pane.open.insert(key.clone());
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .when(opened, |row| {
                row.children(group.calls.iter().map(|call| {
                    div()
                        .pl(px(AVATAR + 40.0))
                        .pr_5()
                        .pb_1()
                        .child(summary(call, cx))
                }))
            })
    }
}

/// The button that calls `call`'s person back, the way they called; none
/// for a group call, which is answered on the phone for now.
fn call_back(call: &CallRecord, cx: &mut Context<CallsPane>) -> Option<Button> {
    if call.group.is_some() {
        return None;
    }
    let (peer, video) = (call.peer.clone(), call.video);
    Some(
        Button::new(SharedString::from(format!("call-back-{}", call.id)))
            .icon(if video { Icon::Video } else { Icon::Call })
            .variant(ButtonVariant::Ghost)
            .round()
            .tooltip(cx.tr(if video { "Video call" } else { "Voice call" }))
            .on_click(cx.listener(move |_, _, _, cx| {
                // The row behind opens the chat.
                cx.stop_propagation();
                cx.emit(CallBackRequested {
                    peer: peer.clone(),
                    video,
                });
            })),
    )
}

impl Render for CallsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let groups = self.log.read(cx).groups();
        let today = Local::now().date_naive();
        let mut rows = Vec::new();
        let mut day = None;
        for group in &groups {
            let call = group.latest();
            if self.missed_only && !(call.incoming && call.outcome == CallOutcome::Missed) {
                continue;
            }
            let rang = Local
                .timestamp_opt(call.at, 0)
                .single()
                .map(|rang| rang.date_naive());
            if let Some(date) = rang.filter(|_| day != rang) {
                day = rang;
                rows.push(
                    day_title(day_label(date, today, cx), theme)
                        .px_5()
                        .pt_3()
                        .pb_1()
                        .into_any_element(),
                );
            }
            rows.push(self.row(group, cx).into_any_element());
        }
        let empty = rows.is_empty();
        div()
            .size_full()
            .flex()
            .flex_col()
            .text_color(rgb(theme.text))
            .child(
                place_title(cx.tr("Calls")).child(
                    Button::new("missed-calls")
                        .icon(Icon::CallMissed)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .selected(self.missed_only)
                        .tooltip(cx.tr(if self.missed_only {
                            "Show every call"
                        } else {
                            "Show missed calls"
                        }))
                        .on_click(cx.listener(|pane, _, _, cx| {
                            pane.missed_only = !pane.missed_only;
                            cx.notify();
                        })),
                ),
            )
            .child(
                div()
                    .id("call-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pb_3()
                    .children(rows)
                    .when(empty, |list| {
                        list.child(if self.missed_only {
                            list_empty(
                                Icon::CallMissed,
                                cx.tr("No missed calls"),
                                cx.tr("Calls you could not answer show up here."),
                                theme,
                            )
                        } else {
                            list_empty(
                                Icon::Call,
                                cx.tr("No calls yet"),
                                cx.tr("Calls you make or receive show up here."),
                                theme,
                            )
                        })
                    }),
            )
    }
}

/// One call's line: which way it went, voice or video, when, and how long.
fn summary(call: &CallRecord, cx: &App) -> impl IntoElement + use<> {
    let theme = *cx.theme();
    let missed = call.outcome == CallOutcome::Missed;
    let (icon, word) = match (call.incoming, call.outcome) {
        (true, CallOutcome::Missed) => (Icon::CallMissed, "Missed"),
        (true, CallOutcome::Declined) => (Icon::CallMissed, "Declined"),
        (true, CallOutcome::Answered) => (Icon::CallIncoming, "Incoming"),
        (true, CallOutcome::AnsweredElsewhere) => (Icon::CallIncoming, "Answered elsewhere"),
        (false, CallOutcome::Missed) => (Icon::CallOutgoing, "Not answered"),
        (false, CallOutcome::Declined) => (Icon::CallOutgoing, "Declined"),
        (false, CallOutcome::Answered | CallOutcome::AnsweredElsewhere) => {
            (Icon::CallOutgoing, "Outgoing")
        }
    };
    let kind = cx.tr(if call.video { "Video" } else { "Voice" });
    let word = cx.tr(word);
    let length = call
        .seconds
        .map(|seconds| format!(" · {}", call_length(seconds)));
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .text_size(px(12.5))
        .text_color(rgb(theme.muted))
        .child(
            svg()
                .path(match (call.video, call.incoming) {
                    (true, true) => Icon::VideoIncoming.path(),
                    (true, false) => Icon::VideoOutgoing.path(),
                    (false, _) => icon.path(),
                })
                .size(px(14.0))
                .flex_none()
                .text_color(rgb(if missed && call.incoming {
                    theme.alert
                } else {
                    theme.muted
                })),
        )
        .child(div().min_w_0().truncate().child(format!(
            "{kind} · {word} · {}{}",
            when(call.at),
            length.unwrap_or_default()
        )))
}

/// The time a call rang; the heading over it says the day.
fn when(at: i64) -> String {
    let Some(rang) = Local.timestamp_opt(at, 0).single() else {
        return String::new();
    };
    rang.format("%H:%M").to_string()
}
