//! The Calendar place: what is coming up, day by day, the plans agreed in
//! chats waiting for an answer on top, and a field to add an event the
//! way it would be said ("Dentista sexta 14h").

use chrono::{Local, NaiveDate};
use gpui::prelude::*;
use gpui::{
    App, Context, Div, Entity, EventEmitter, FontWeight, SharedString, Window, div, px, rgb, svg,
};
use natizap_protocol::ChatId;
use natizap_ui::i18n::day_label;
use natizap_ui::motion::rise_in;
use natizap_ui::theme::{ActiveTheme as _, DISPLAY_FONT, Theme};
use natizap_ui::{
    Button, ButtonSize, ButtonVariant, Icon, Submitted, TextInput, Tr as _, day_title, fill,
    list_empty, place_title,
};

use crate::calendar::Calendar;
use crate::detect::Suggestion;
use crate::store::{Event, NewEvent};
use crate::when::{When, quick};

/// The user picked an event or a plan: the app opens the chat it came
/// from, or the chat with the person it is with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarChatRequested(pub ChatId);

/// The calendar, in place of the chat list.
pub struct CalendarPane {
    calendar: Entity<Calendar>,
    adding: Entity<TextInput>,
}

impl std::fmt::Debug for CalendarPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CalendarPane").finish_non_exhaustive()
    }
}

impl EventEmitter<CalendarChatRequested> for CalendarPane {}

impl CalendarPane {
    /// Shows `calendar` in `window`.
    pub fn new(calendar: Entity<Calendar>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&calendar, |_, _, cx| cx.notify()).detach();
        let adding = cx.new(|cx| TextInput::new("Add an event: “Dentist Friday 2pm”", cx));
        // The day it would land on shows as it is typed.
        cx.observe(&adding, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&adding, window, Self::submit).detach();
        Self { calendar, adding }
    }

    fn submit(
        &mut self,
        _: &Entity<TextInput>,
        Submitted(text): &Submitted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((title, when)) = quick(text, Local::now().naive_local()) else {
            return;
        };
        self.calendar.read(cx).add(NewEvent {
            title,
            when,
            chat: None,
            people: Vec::new(),
            proposal: None,
        });
        self.adding.update(cx, |input, cx| input.clear(window, cx));
    }

    fn add_field(&self, theme: Theme, cx: &App) -> Div {
        let typed = self.adding.read(cx).text().trim().to_owned();
        let landing = (!typed.is_empty()).then(|| quick(&typed, Local::now().naive_local()));
        div()
            .px_3()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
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
                            .path(Icon::Plus.path())
                            .size(px(15.0))
                            .flex_none()
                            .text_color(rgb(theme.muted)),
                    )
                    .child(div().flex_1().min_w_0().child(self.adding.clone())),
            )
            .children(landing.map(|landing| {
                let (note, color) = match landing {
                    Some((title, when)) => (
                        fill(
                            cx.tr("{title} · {when} · Enter to add"),
                            &[("title", &title), ("when", &when_label(&when, cx))],
                        ),
                        theme.mint,
                    ),
                    None => (cx.tr("Say when: a day or a time").to_owned(), theme.muted),
                };
                div()
                    .px_3()
                    .text_size(px(12.0))
                    .text_color(rgb(color))
                    .truncate()
                    .child(note)
            }))
    }

    fn suggestion(
        &self,
        suggestion: &Suggestion,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = *cx.theme();
        let calendar = self.calendar.read(cx);
        let chat = calendar.name(&suggestion.chat);
        let people = names(&suggestion.people, calendar, cx);
        let (keep, drop, open) = (
            suggestion.clone(),
            suggestion.clone(),
            suggestion.chat.clone(),
        );
        let id = SharedString::from(format!("plan-{}", suggestion.proposal));
        let card = div()
            .id(id.clone())
            .mx_3()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.raised))
            .border_1()
            .border_color(rgb(theme.accent))
            .cursor_pointer()
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(CalendarChatRequested(open.clone()))))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(12.0))
                    .text_color(rgb(theme.accent))
                    .child(
                        svg()
                            .path(Icon::Calendar.path())
                            .size(px(14.0))
                            .text_color(rgb(theme.accent)),
                    )
                    .child(fill(cx.tr("Agreed in {chat}"), &[("chat", &chat)])),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(suggestion.title.clone()),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child(match people {
                        Some(people) => fill(
                            cx.tr("{when} · with {people}"),
                            &[
                                ("when", &when_label(&suggestion.when, cx)),
                                ("people", &people),
                            ],
                        ),
                        None => when_label(&suggestion.when, cx),
                    }),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new(SharedString::from(format!("{id}-add")))
                            .label(cx.tr("Add to calendar"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Primary)
                            .on_click(cx.listener(move |pane, _, _, cx| {
                                cx.stop_propagation();
                                pane.calendar.read(cx).accept(&keep, keep.title.clone());
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id}-drop")))
                            .label(cx.tr("Dismiss"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(move |pane, _, _, cx| {
                                cx.stop_propagation();
                                pane.calendar.read(cx).dismiss(&drop);
                            })),
                    ),
            );
        rise_in(id, card, 6.0)
    }

    fn event(&self, event: &Event, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = *cx.theme();
        let calendar = self.calendar.read(cx);
        let people = names(&event.people, calendar, cx);
        let chat = event.chat.clone().or_else(|| event.people.first().cloned());
        let gone = event.id;
        let time = event.when.time.map_or_else(
            || cx.tr("All day").to_owned(),
            |time| time.format("%H:%M").to_string(),
        );
        let id = SharedString::from(format!("event-{}", event.id));
        let row = div()
            .id(id.clone())
            .group("event")
            .mx_2()
            .px_3()
            .py_2()
            .flex()
            .items_center()
            .gap_3()
            .rounded(theme.corner(8.0))
            .hover(|row| row.bg(theme.hover))
            .when_some(chat, |row, chat| {
                row.cursor_pointer().on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(CalendarChatRequested(chat.clone()))),
                )
            })
            .child(day_tile(event.when.date, theme))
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
                            .child(event.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_size(px(12.5))
                            .text_color(rgb(theme.muted))
                            .child(
                                svg()
                                    .path(Icon::Clock.path())
                                    .size(px(13.0))
                                    .flex_none()
                                    .text_color(rgb(theme.muted)),
                            )
                            .child(div().min_w_0().truncate().child(match people {
                                Some(people) => fill(
                                    cx.tr("{when} · with {people}"),
                                    &[("when", &time), ("people", &people)],
                                ),
                                None => time,
                            })),
                    ),
            )
            .child(
                div()
                    .invisible()
                    .group_hover("event", Styled::visible)
                    .child(
                        Button::new(SharedString::from(format!("{id}-remove")))
                            .icon(Icon::Trash)
                            .variant(ButtonVariant::Ghost)
                            .round()
                            .tooltip(cx.tr("Remove"))
                            .on_click(cx.listener(move |pane, _, _, cx| {
                                cx.stop_propagation();
                                pane.calendar.read(cx).remove(gone);
                            })),
                    ),
            );
        rise_in(id, row, 4.0)
    }
}

/// When something happens, in one line, as seen today.
fn when_label(when: &When, cx: &App) -> String {
    when.label(Local::now().date_naive(), cx)
}

/// `people` by name, "Ana, Bia and Caio"; `None` with nobody.
fn names(people: &[ChatId], calendar: &Calendar, cx: &App) -> Option<String> {
    let names: Vec<SharedString> = people.iter().map(|person| calendar.name(person)).collect();
    match names.as_slice() {
        [] => None,
        [one] => Some(one.to_string()),
        [rest @ .., last] => Some(fill(
            cx.tr("{some} and {last}"),
            &[
                (
                    "some",
                    &rest
                        .iter()
                        .map(SharedString::as_ref)
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                ("last", last),
            ],
        )),
    }
}

/// The day of the month on a tile, as a calendar's page shows it.
fn day_tile(date: NaiveDate, theme: Theme) -> Div {
    div()
        .size(px(40.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.corner(12.0))
        .bg(rgb(theme.raised))
        .font_family(DISPLAY_FONT)
        .text_size(px(17.0))
        .font_weight(FontWeight::BOLD)
        .child(date.format("%-d").to_string())
}

fn day_heading(date: NaiveDate, today: NaiveDate, theme: Theme, cx: &App) -> Div {
    day_title(day_label(date, today, cx), theme)
        .px_5()
        .pt_3()
        .pb_1()
        .when(date == today, |heading| {
            heading.text_color(rgb(theme.accent))
        })
}

impl Render for CalendarPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let today = Local::now().date_naive();
        let (suggestions, events) = {
            let calendar = self.calendar.read(cx);
            (calendar.suggestions().to_vec(), calendar.events().to_vec())
        };
        let mut list = div()
            .id("calendar-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .pb_3();
        if !suggestions.is_empty() {
            list = list.child(
                div().pt_3().flex().flex_col().gap_2().children(
                    suggestions
                        .iter()
                        .map(|suggestion| self.suggestion(suggestion, cx)),
                ),
            );
        }
        let mut day = None;
        for event in &events {
            if day != Some(event.when.date) {
                day = Some(event.when.date);
                list = list.child(day_heading(event.when.date, today, theme, cx));
            }
            list = list.child(self.event(event, cx));
        }
        if events.is_empty() && suggestions.is_empty() {
            list = list.child(list_empty(
                Icon::Calendar,
                cx.tr("Nothing planned"),
                cx.tr("Plans agreed in your chats show up here to add."),
                theme,
            ));
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .text_color(rgb(theme.text))
            .child(place_title(cx.tr("Calendar")).mb_0())
            .child(self.add_field(theme, cx))
            .child(list)
    }
}
