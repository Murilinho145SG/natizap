//! Picking a moment of one's own, when none of the times offered suits:
//! to be reminded of a message, or to send what the composer holds.

use chrono::{Local, NaiveDateTime, TimeZone as _};
use gpui::prelude::*;
use gpui::{App, Context, Entity, FontWeight, Pixels, Point, SharedString, Window, div, px, rgb};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Button, ButtonVariant, DateTimePicker, Tr as _, dialog};

use super::ConversationView;

/// What the moment being picked is for.
#[derive(Debug, Clone)]
pub(super) enum Purpose {
    /// Being reminded of message `id`, which `summary` sums up.
    Reminder { id: String, summary: String },
    /// Sending the composer's text.
    SendLater,
}

/// Choosing when something happens later.
#[derive(Debug)]
pub(super) enum Later {
    /// The send button's menu of times, open where it was asked for.
    Menu(Point<Pixels>),
    /// A moment of one's own being picked.
    Picking(TimePick),
}

/// The picker on show, and what it picks for.
pub(super) struct TimePick {
    picker: Entity<DateTimePicker>,
    purpose: Purpose,
}

impl std::fmt::Debug for TimePick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TimePick")
            .field("purpose", &self.purpose)
            .finish_non_exhaustive()
    }
}

impl ConversationView {
    /// Asks for a moment from now on, for `purpose`.
    pub(super) fn pick_time(&mut self, purpose: Purpose, cx: &mut Context<Self>) {
        let now = Local::now().naive_local();
        let picker = cx.new(|_| DateTimePicker::new(now));
        self.later = Some(Later::Picking(TimePick { picker, purpose }));
        cx.notify();
    }

    /// Where the send button's menu of times is open, if it is.
    pub(super) fn later_menu_at(&self) -> Option<Point<Pixels>> {
        match self.later {
            Some(Later::Menu(position)) => Some(position),
            _ => None,
        }
    }

    /// Closes the send button's menu of times; whether it was open.
    pub(super) fn close_later_menu(&mut self) -> bool {
        let open = self.later_menu_at().is_some();
        if open {
            self.later = None;
        }
        open
    }

    /// Gives up the moment being picked; whether one was.
    pub(super) fn drop_time_pick(&mut self) -> bool {
        let picking = matches!(self.later, Some(Later::Picking(_)));
        if picking {
            self.later = None;
        }
        picking
    }

    fn close_time_pick(&mut self, cx: &mut Context<Self>) {
        if self.drop_time_pick() {
            cx.notify();
        }
    }

    /// Does what the moment picked was for, then closes the picker.
    fn confirm_time(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Later::Picking(pick)) = self.later.take() else {
            return;
        };
        cx.notify();
        let Some(at) = timestamp(pick.picker.read(cx).chosen()) else {
            return;
        };
        match pick.purpose {
            Purpose::Reminder { id, summary } => {
                let pane = self.pane;
                self.log
                    .update(cx, |log, cx| log.remind(pane, id, summary, at, cx));
            }
            Purpose::SendLater => self.send_later(at, window, cx),
        }
    }

    /// The picker over the window, while one is asked for.
    pub(super) fn time_pick_dialog(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let Some(Later::Picking(pick)) = self.later.as_ref() else {
            return None;
        };
        let theme = *cx.theme();
        let (title, confirm) = match pick.purpose {
            Purpose::Reminder { .. } => ("Remind me of this message", "Set reminder"),
            Purpose::SendLater => ("Send later", "Schedule message"),
        };
        let view = cx.weak_entity();
        let dismiss = move |_: &mut Window, cx: &mut App| {
            let _ = view.update(cx, Self::close_time_pick);
        };
        let panel = div()
            .id("time-pick")
            .p_5()
            .flex()
            .flex_col()
            .gap_4()
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.panel))
            .map(|surface| theme.glass(surface))
            .occlude()
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.text))
                    .child(SharedString::from(cx.tr(title))),
            )
            .child(pick.picker.clone())
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("time-pick-cancel")
                            .label(cx.tr("Cancel"))
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(|this, _, _, cx| this.close_time_pick(cx))),
                    )
                    .child(
                        Button::new("time-pick-confirm")
                            .label(cx.tr(confirm))
                            .variant(ButtonVariant::Primary)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.confirm_time(window, cx)),
                            ),
                    ),
            );
        Some(dialog(window, panel, dismiss, theme))
    }
}

/// `moment` on this computer's clock, in Unix seconds; the earlier of two
/// when the clocks go back, none when it falls in the hour they skip.
fn timestamp(moment: NaiveDateTime) -> Option<i64> {
    Local
        .from_local_datetime(&moment)
        .earliest()
        .map(|moment| moment.timestamp())
}
