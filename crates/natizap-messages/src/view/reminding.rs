//! Being reminded of a message: its menu asks when, a bell beside its time
//! says one waits, and the app is told when it rings.

use chrono::Local;
use gpui::{App, Context, WeakEntity};
use natizap_ui::{AlertDialog, ButtonVariant, Icon, Menu, Tr as _, fill};

use super::ConversationView;
use super::message_menu::MessagePopup;
use super::picking_time::Purpose;
use super::scheduling::{later_choices, when};
use crate::items::{Body, Bubble};

impl ConversationView {
    /// Remind me, or Cancel reminder once one waits, at `waiting`.
    pub(super) fn with_reminder(
        menu: Menu,
        bubble: &Bubble,
        waiting: Option<i64>,
        view: &WeakEntity<Self>,
        cx: &App,
    ) -> Menu {
        let view = view.clone();
        let id = bubble.id.clone();
        if let Some(at) = waiting {
            let label = fill(
                cx.tr("Cancel reminder ({when})"),
                &[("when", &when(at, Local::now(), |text| cx.tr(text)))],
            );
            return menu.action(Icon::Bell, label, move |_, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.close_message_popup(cx);
                    view.log.update(cx, |log, cx| log.forget_reminder(&id, cx));
                });
            });
        }
        menu.action(Icon::Bell, cx.tr("Remind me"), move |_, cx| {
            let _ = view.update(cx, |view, cx| {
                view.message_popup = Some(MessagePopup::Reminding(id.clone()));
                cx.notify();
            });
        })
    }

    /// When to be reminded: the times offered to send a message later.
    pub(super) fn remind_dialog(bubble: &Bubble, cx: &mut Context<Self>) -> AlertDialog {
        let view = cx.weak_entity();
        let close = {
            let view = view.clone();
            move |_: &mut gpui::Window, cx: &mut App| {
                let _ = view.update(cx, ConversationView::close_message_popup);
            }
        };
        let summary = summary(bubble, cx);
        let mut dialog = AlertDialog::new(cx.tr("Remind me of this message"), close.clone())
            .description(cx.tr("natizap tells you, even with the window closed."))
            .action(cx.tr("Cancel"), ButtonVariant::Ghost, close);
        let (picking, id) = (view.clone(), bubble.id.to_string());
        let summed = summary.clone();
        dialog = dialog.action(
            cx.tr("Pick date and time…"),
            ButtonVariant::Secondary,
            move |_, cx| {
                let _ = picking.update(cx, |view, cx| {
                    view.close_message_popup(cx);
                    let (id, summary) = (id.clone(), summed.clone());
                    view.pick_time(Purpose::Reminder { id, summary }, cx);
                });
            },
        );
        for (label, at) in later_choices(Local::now()) {
            let (view, id, summary) = (view.clone(), bubble.id.to_string(), summary.clone());
            dialog = dialog.action(cx.tr(label), ButtonVariant::Secondary, move |_, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.close_message_popup(cx);
                    let pane = view.pane;
                    view.log.update(cx, |log, cx| {
                        log.remind(pane, id.clone(), summary.clone(), at, cx);
                    });
                });
            });
        }
        dialog
    }
}

/// What a reminder says of `bubble`: its text, else what it is.
fn summary(bubble: &Bubble, cx: &App) -> String {
    match &bubble.body {
        Body::Content {
            text: Some(text), ..
        } => text.text.to_string(),
        Body::Content {
            media: Some(media), ..
        } => cx.tr(media).to_owned(),
        _ => cx.tr("Message").to_owned(),
    }
}
