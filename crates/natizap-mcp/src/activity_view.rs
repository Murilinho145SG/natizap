//! Agents at work: a quiet badge in the title bar while one is connected,
//! breathing while it works, and under it, when clicked, what the agents
//! did lately. The chats themselves say live which one an agent works in
//! ([`crate::McpServer::at_work`]), as they say who is typing.

use chrono::{Local, TimeZone as _};
use gpui::prelude::*;
use gpui::{
    Anchor, Animation, AnimationExt as _, App, Context, Div, Entity, EventEmitter, FontWeight,
    SharedString, Stateful, Window, anchored, deferred, div, px, rgb, svg,
};
use natizap_protocol::ChatId;
use natizap_ui::motion::{BREATH, swell};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Button, ButtonSize, ButtonVariant, Icon, Tr as _, fill};

use crate::activity::{Activity, Doing, Progress};
use crate::server::McpServer;

/// Entries the card shows.
const SHOWN: usize = 6;
const CARD_WIDTH: f32 = 340.0;

/// The user clicked something an agent did in a chat: open that chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentChatOpened {
    pub chat: ChatId,
    /// What the agent called it, until the chat list names it.
    pub title: String,
}

/// The badge and, when clicked, what agents did lately; emits
/// [`AgentChatOpened`].
#[derive(Debug)]
pub struct AgentActivity {
    server: Entity<McpServer>,
    /// The list of what agents did shows.
    open: bool,
}

impl EventEmitter<AgentChatOpened> for AgentActivity {}

impl AgentActivity {
    /// Shows what `server`'s agents do.
    pub fn new(server: Entity<McpServer>, cx: &mut Context<Self>) -> Self {
        cx.observe(&server, |_, _, cx| cx.notify()).detach();
        Self {
            server,
            open: false,
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        cx.notify();
    }

    fn badge(names: &[&str], working: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = *cx.theme();
        let label = if names.is_empty() {
            cx.tr("Agents").to_owned()
        } else {
            names.join(", ")
        };
        div()
            .id("agent-badge")
            .flex()
            .items_center()
            .gap_1p5()
            .px_2p5()
            .py_1()
            .rounded(theme.capsule())
            .border_1()
            .border_color(rgb(if working { theme.accent } else { theme.line }))
            .text_size(px(12.5))
            .cursor_pointer()
            .hover(|badge| badge.bg(rgb(theme.raised)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.open = !this.open;
                cx.notify();
            }))
            .child(
                svg()
                    .path(Icon::Agent.path())
                    .size(px(12.0))
                    .text_color(rgb(theme.accent)),
            )
            .child(div().max_w(px(180.0)).truncate().child(label))
            .child(state_dot(
                "agent-badge-dot",
                working.then_some(()),
                theme.mint,
                theme,
            ))
    }

    fn card(&self, working: bool, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let entries: Vec<Activity> = self
            .server
            .read(cx)
            .journal()
            .entries()
            .take(SHOWN)
            .cloned()
            .collect();
        let rows: Vec<_> = entries.iter().map(|entry| Self::entry(entry, cx)).collect();
        theme
            .glass(div())
            .w(px(CARD_WIDTH))
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.panel))
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close(cx)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .pt_1()
                    .child(
                        svg()
                            .path(Icon::Agent.path())
                            .size(px(14.0))
                            .text_color(rgb(theme.accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(13.5))
                            .child(cx.tr("Lately")),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgb(theme.muted))
                            .child(cx.tr(if working { "Working…" } else { "Idle" })),
                    )
                    .child(
                        Button::new("agent-card-close")
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Small)
                            .icon(Icon::Close)
                            .on_click(cx.listener(|this, _, _, cx| this.close(cx))),
                    ),
            )
            .when(rows.is_empty(), |card| {
                card.child(
                    div()
                        .px_2()
                        .pb_2()
                        .text_size(px(12.5))
                        .text_color(rgb(theme.muted))
                        .child(cx.tr(
                            "Nothing yet. What an agent reads or sends shows here as it happens.",
                        )),
                )
            })
            .children(rows)
    }

    /// One thing an agent did; clicking it opens the chat it happened in.
    fn entry(activity: &Activity, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = *cx.theme();
        let (verb, object) = headline(&activity.doing, cx);
        let agent = activity.agent.as_str();
        let (note, note_color) = match &activity.progress {
            Progress::Working => (
                fill(cx.tr("{agent} · now"), &[("agent", agent)]),
                theme.muted,
            ),
            Progress::Done(summary) => {
                let summary = fill(
                    cx.tr(summary.words()),
                    &[("count", &summary.count.to_string())],
                );
                (format!("{agent} · {summary}"), theme.muted)
            }
            Progress::Failed(why) => (why.clone(), theme.alert),
        };
        let opens = activity.doing.chat().cloned().map(|chat| AgentChatOpened {
            chat,
            title: object.clone().unwrap_or_default(),
        });
        let sent_text = match &activity.doing {
            Doing::Sending { text, .. } => Some(text.clone()),
            _ => None,
        };
        let working = (activity.progress == Progress::Working).then_some(());
        let settled = if matches!(activity.progress, Progress::Failed(_)) {
            theme.alert
        } else {
            theme.mint
        };
        div()
            .id(("agent-activity", activity.id))
            .flex()
            .items_start()
            .gap_2p5()
            .px_2()
            .py_2()
            .rounded(theme.corner(8.0))
            .when_some(opens, |row, opens| {
                row.cursor_pointer()
                    .hover(|row| row.bg(rgb(theme.raised)))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(opens.clone())))
            })
            .child(div().pt(px(6.0)).child(state_dot(
                SharedString::from(format!("agent-dot-{}", activity.id)),
                working,
                settled,
                theme,
            )))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .truncate()
                            .child(verb)
                            .children(object.map(|object| {
                                div().ml_1().font_weight(FontWeight::SEMIBOLD).child(object)
                            }))
                            .flex(),
                    )
                    .children(sent_text.map(|text| {
                        div()
                            .mt_1()
                            .px_2()
                            .py_1()
                            .rounded(theme.corner(6.0))
                            .border_l_2()
                            .border_color(rgb(theme.accent))
                            .bg(rgb(theme.raised))
                            .text_size(px(12.5))
                            .line_clamp(4)
                            .child(text)
                    }))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgb(note_color))
                            .line_clamp(2)
                            .child(note),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(rgb(theme.muted))
                    .child(clock(activity.at)),
            )
    }
}

/// What an agent does, and on what: "Reading" and the chat's name.
fn headline(doing: &Doing, cx: &App) -> (String, Option<String>) {
    let quoted = |query: &str| fill(cx.tr("“{query}”"), &[("query", query)]);
    match doing {
        Doing::ListingChats { query } => (
            cx.tr("Looking through chats").to_owned(),
            query.as_deref().map(quoted),
        ),
        Doing::ListingContacts { query } => (
            cx.tr("Looking through contacts").to_owned(),
            query.as_deref().map(quoted),
        ),
        Doing::Reading { title, .. } => (cx.tr("Reading").to_owned(), Some(title.clone())),
        Doing::Searching { query, within } => (
            fill(cx.tr("Searching for “{query}”"), &[("query", query)]),
            within
                .as_ref()
                .map(|(_, title)| fill(cx.tr("in {chat}"), &[("chat", title)])),
        ),
        Doing::Sending { title, .. } => (cx.tr("Sending to").to_owned(), Some(title.clone())),
    }
}

/// A dot that breathes in the accent while something is under way, and
/// rests in `settled` once it is not.
fn state_dot(
    id: impl Into<SharedString>,
    working: Option<()>,
    settled: u32,
    theme: Theme,
) -> gpui::AnyElement {
    let dot = div().size(px(7.0)).rounded_full();
    match working {
        Some(()) => dot
            .bg(rgb(theme.accent))
            .with_animation(
                gpui::ElementId::Name(id.into()),
                Animation::new(BREATH).repeat(),
                |dot, delta| dot.opacity(0.35 + 0.65 * swell(delta)),
            )
            .into_any_element(),
        None => dot.bg(rgb(settled)).into_any_element(),
    }
}

/// A Unix second as the clock showed it.
fn clock(unix: i64) -> String {
    Local
        .timestamp_opt(unix, 0)
        .single()
        .map_or_else(String::new, |time| time.format("%H:%M").to_string())
}

impl Render for AgentActivity {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let server = self.server.read(cx);
        let names: Vec<String> = server.connected().map(str::to_owned).collect();
        let working = server.journal().working();
        let shows = !names.is_empty() || working || self.open;
        if !shows {
            return div();
        }
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let card = self.open.then(|| self.card(working, cx));
        div()
            .child(Self::badge(&names, working, cx))
            .children(card.map(|card| {
                deferred(
                    anchored()
                        .anchor(Anchor::TopLeft)
                        .snap_to_window_with_margin(px(8.0))
                        .child(div().mt(px(30.0)).child(card)),
                )
                .with_priority(1)
            }))
    }
}
