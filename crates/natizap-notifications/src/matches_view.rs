//! The list of messages that held an alert word, newest first, each with
//! the word lit up; a click asks for its chat at that message.

use std::ops::Range;

use chrono::{DateTime, Local};
use gpui::prelude::*;
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, HighlightStyle,
    KeyDownEvent, SharedString, StyledText, UniformListScrollHandle, Window, div, px, rgb,
    uniform_list,
};
use natizap_protocol::ChatId;
use natizap_ui::i18n::day_label;
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Button, ButtonVariant, Icon, Tr as _, dialog, empty_state, scrollbar};

use crate::Notifier;
use crate::alert_words::occurrences;

const ROW_HEIGHT: f32 = 60.0;
/// The most rows seen at once; the rest scroll.
const ROWS_SHOWN: usize = 8;
/// How many characters show before the word, so it is seen in a line too
/// long for the list.
const LEAD: usize = 24;

/// A message to list, as the binary finds it among the messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchedMessage {
    /// The chat address it is filed under.
    pub chat: ChatId,
    /// WhatsApp's id for it.
    pub id: SharedString,
    /// What its chat is called.
    pub title: SharedString,
    /// Who wrote it, in groups.
    pub author: Option<SharedString>,
    /// What it says.
    pub text: String,
    /// When it was sent, in Unix seconds.
    pub sent_at: i64,
}

/// The user clicked a message: its chat should open there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertMatchOpened {
    /// The chat address it is filed under.
    pub chat: ChatId,
    /// WhatsApp's id for it.
    pub id: SharedString,
    /// When it was sent, in Unix seconds.
    pub sent_at: i64,
}

/// The user closed the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlertMatchesClosed;

/// The dialog listing the messages that held an alert word. The binary
/// hands it the messages ([`AlertMatches::set_messages`]), leaving out
/// those of locked chats.
#[derive(Debug)]
pub struct AlertMatches {
    notifier: Entity<Notifier>,
    /// `None` until the messages were read.
    rows: Option<Vec<Row>>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
}

impl EventEmitter<AlertMatchOpened> for AlertMatches {}
impl EventEmitter<AlertMatchesClosed> for AlertMatches {}

impl Focusable for AlertMatches {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A message as its row shows it.
#[derive(Debug, Clone)]
struct Row {
    opened: AlertMatchOpened,
    title: SharedString,
    author: Option<SharedString>,
    line: SharedString,
    found: Vec<Range<usize>>,
}

impl AlertMatches {
    /// Lists what `notifier` found, taking the keyboard.
    pub fn new(notifier: Entity<Notifier>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            notifier,
            rows: None,
            scroll: UniformListScrollHandle::new(),
            focus,
        }
    }

    /// The messages to list, in any order; one that held no word is left
    /// out.
    pub fn set_messages(&mut self, messages: Vec<MatchedMessage>, cx: &mut Context<Self>) {
        let matches = self.notifier.read(cx).matches();
        let mut rows: Vec<Row> = messages
            .into_iter()
            .filter_map(|message| {
                let found = matches
                    .iter()
                    .find(|found| found.id.as_str() == message.id.as_ref())?;
                Some(Row::of(message, &found.word))
            })
            .collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row.opened.sent_at));
        self.rows = Some(rows);
        cx.notify();
    }

    fn row(row: &Row, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = *cx.theme();
        let opened = row.opened.clone();
        let highlights: Vec<_> = row
            .found
            .iter()
            .map(|range| {
                (
                    range.clone(),
                    HighlightStyle {
                        color: Some(rgb(theme.accent).into()),
                        font_weight: Some(FontWeight::BOLD),
                        ..HighlightStyle::default()
                    },
                )
            })
            .collect();
        let author = row.author.as_ref();
        div().w_full().px_2().child(
            div()
                .id(SharedString::from(format!("alert-{}", row.opened.id)))
                .h(px(ROW_HEIGHT))
                .px_3()
                .flex()
                .flex_col()
                .justify_center()
                .gap_0p5()
                .rounded(theme.corner(8.0))
                .cursor_pointer()
                .hover(|row| row.bg(theme.hover))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(opened.clone())))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(row.title.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(12.0))
                                .text_color(rgb(theme.muted))
                                .child(when(row.opened.sent_at, cx)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .min_w_0()
                        .text_size(px(13.5))
                        .text_color(rgb(theme.muted))
                        .children(
                            author.map(|author| div().flex_none().child(format!("{author}: "))),
                        )
                        .child(
                            div().min_w_0().truncate().child(
                                StyledText::new(row.line.clone()).with_highlights(highlights),
                            ),
                        ),
                ),
        )
    }
}

impl Row {
    fn of(message: MatchedMessage, word: &str) -> Self {
        let flat = message.text.replace('\n', " ");
        let first = occurrences(word, &flat)
            .first()
            .map_or(0, |range| range.start);
        let start = flat[..first]
            .char_indices()
            .rev()
            .nth(LEAD)
            .map_or(0, |(index, _)| index);
        let line = if start > 0 {
            format!("…{}", &flat[start..])
        } else {
            flat
        };
        Self {
            found: occurrences(word, &line),
            opened: AlertMatchOpened {
                chat: message.chat,
                id: message.id,
                sent_at: message.sent_at,
            },
            title: message.title,
            author: message.author,
            line: line.into(),
        }
    }
}

/// The time of a message sent today, else its day.
fn when(sent_at: i64, cx: &App) -> String {
    let Some(sent) = DateTime::from_timestamp(sent_at, 0) else {
        return String::new();
    };
    let sent = sent.with_timezone(&Local);
    let today = Local::now().date_naive();
    if sent.date_naive() == today {
        sent.format("%H:%M").to_string()
    } else {
        format!(
            "{} · {}",
            day_label(sent.date_naive(), today, cx),
            sent.format("%H:%M")
        )
    }
}

impl Render for AlertMatches {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let heading = div()
            .flex()
            .items_center()
            .px_5()
            .pt_4()
            .pb_2()
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(16.0))
                    .child(cx.tr("Alert word matches")),
            )
            .child(
                Button::new("alert-matches-close")
                    .icon(Icon::Close)
                    .variant(ButtonVariant::Ghost)
                    .tooltip("Close")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AlertMatchesClosed))),
            );
        let rows = self.rows.clone();
        let body = rows.map(|rows| {
            if rows.is_empty() {
                return div()
                    .h(px(260.0))
                    .child(empty_state(
                        Icon::Bell,
                        cx.tr("Nothing yet"),
                        cx.tr("Messages with one of your alert words show here as they arrive."),
                        [],
                        theme,
                    ))
                    .into_any_element();
            }
            let shown = u8::try_from(rows.len().min(ROWS_SHOWN)).unwrap_or(u8::MAX);
            div()
                .relative()
                .flex()
                .flex_col()
                .h(px(ROW_HEIGHT * f32::from(shown)))
                .child(
                    uniform_list(
                        "alert-matches",
                        rows.len(),
                        cx.processor(move |_, range: Range<usize>, _, cx| {
                            rows[range]
                                .iter()
                                .map(|row| Self::row(row, cx))
                                .collect::<Vec<_>>()
                        }),
                    )
                    .track_scroll(&self.scroll)
                    .flex_1(),
                )
                .child(scrollbar(
                    "alert-matches-scrollbar",
                    &self.scroll,
                    window,
                    cx,
                ))
                .into_any_element()
        });
        let panel = div()
            .id("alert-matches-panel")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    cx.emit(AlertMatchesClosed);
                }
            }))
            .occlude()
            .w(px(520.0))
            .pb_2()
            .flex()
            .flex_col()
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.panel))
            .text_color(rgb(theme.text))
            .map(|surface| theme.glass(surface))
            .child(heading)
            .children(body);
        let view = cx.weak_entity();
        let close = move |_: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |_, cx| cx.emit(AlertMatchesClosed));
        };
        dialog(window, panel, close, theme)
    }
}
