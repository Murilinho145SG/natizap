//! Plans agreed in the open chat, offered for the calendar in a bar over
//! the composer: the app hands them in, and hears which the user takes or
//! turns down.

use gpui::prelude::*;
use gpui::{Context, Div, EventEmitter, SharedString, div, px, rgb, svg};
use natizap_protocol::ChatId;
use natizap_ui::Tr as _;
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Button, ButtonSize, ButtonVariant, Icon};

use super::ConversationView;

/// A plan agreed in a chat, offered for the calendar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanOffer {
    /// What tells it apart, handed back when it is answered.
    pub key: SharedString,
    /// The chat it was agreed in.
    pub chat: ChatId,
    /// What it is: "Reunião", "Lunch".
    pub title: SharedString,
    /// When, as it reads: "Tomorrow · 15:00".
    pub when: SharedString,
}

/// The user asked for the plan `key` to go on the calendar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanTaken(pub SharedString);

/// The user turned the plan `key` down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanDismissed(pub SharedString);

impl EventEmitter<PlanTaken> for ConversationView {}
impl EventEmitter<PlanDismissed> for ConversationView {}

impl ConversationView {
    /// Offers `plans` in their chats, when open.
    pub fn set_plans(&mut self, plans: Vec<PlanOffer>, cx: &mut Context<Self>) {
        if self.plans != plans {
            self.plans = plans;
            cx.notify();
        }
    }

    /// The bar offering the oldest plan agreed in the open chat.
    pub(super) fn plan_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        let addresses = &self.log.read(cx).open_chat(self.pane)?.addresses;
        let plan = self
            .plans
            .iter()
            .find(|plan| addresses.contains(&plan.chat))?
            .clone();
        let theme = *cx.theme();
        let (take, drop) = (plan.key.clone(), plan.key.clone());
        Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(13.0))
                .child(
                    svg()
                        .path(Icon::Calendar.path())
                        .size(px(14.0))
                        .flex_none()
                        .text_color(rgb(theme.accent)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(format!("{} · {}", plan.title, plan.when)),
                )
                .child(
                    Button::new(SharedString::from(format!("plan-take-{}", plan.key)))
                        .label(cx.tr("Add to calendar"))
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Primary)
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(PlanTaken(take.clone())))),
                )
                .child(
                    Button::new(SharedString::from(format!("plan-drop-{}", plan.key)))
                        .icon(Icon::Close)
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .tooltip(cx.tr("Dismiss"))
                        .on_click(
                            cx.listener(move |_, _, _, cx| cx.emit(PlanDismissed(drop.clone()))),
                        ),
                ),
        )
    }
}
