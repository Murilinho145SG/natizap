//! The accounts page of the settings: every account, adding one and
//! removing one.

use gpui::prelude::*;
use gpui::{Context, Div, Entity, SharedString, Window, div, px, rgb};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{BadgeTone, Button, ButtonVariant, Icon, Tr as _, avatar, badge, count_label};

use crate::{AccountBook, AccountCard, AccountId};

/// Lists the accounts in an [`AccountBook`], adds and removes them: the
/// accounts page of the settings window.
#[derive(Debug)]
pub struct AccountSettings {
    book: Entity<AccountBook>,
    /// The account whose removal waits for a second click.
    confirming: Option<AccountId>,
}

impl AccountSettings {
    /// Shows and changes `book`'s accounts.
    pub fn new(book: Entity<AccountBook>, cx: &mut Context<Self>) -> Self {
        cx.observe(&book, |_, _, cx| cx.notify()).detach();
        Self {
            book,
            confirming: None,
        }
    }

    fn row(&self, card: &AccountCard, active: AccountId, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let id = card.id;
        let detail: SharedString = if card.unlinked {
            cx.tr("Not linked yet").into()
        } else {
            card.name
                .as_ref()
                .and(card.phone.clone())
                .unwrap_or_default()
        };
        let title = card.title(cx.tr("Account"));
        let seed = card.phone.clone().unwrap_or_else(|| title.clone());
        div()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .py_2()
            .child(avatar(&seed, &title, card.picture.clone(), px(36.0)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().truncate().child(title))
                    .when(!detail.is_empty(), |text| {
                        text.child(
                            div()
                                .text_size(px(12.5))
                                .text_color(rgb(theme.muted))
                                .child(detail),
                        )
                    }),
            )
            .when(card.unread > 0 && id != active, |row| {
                row.child(badge(count_label(card.unread), BadgeTone::Accent, theme))
            })
            .child(self.action(card, active, theme, cx))
    }

    fn action(
        &self,
        card: &AccountCard,
        active: AccountId,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = card.id;
        let slot = div().flex().items_center().gap_2();
        if id == active {
            return slot.child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child(cx.tr("Shown now")),
            );
        }
        let slot = slot.child(
            Button::new(SharedString::from(format!("account-show-{}", id.number())))
                .label(cx.tr("Show"))
                .variant(ButtonVariant::Secondary)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.book.update(cx, |book, cx| book.choose(id, cx));
                })),
        );
        if id == AccountId::FIRST {
            return slot;
        }
        let confirming = self.confirming == Some(id);
        slot.child(
            Button::new(SharedString::from(format!(
                "account-remove-{}",
                id.number()
            )))
            .icon(Icon::Trash)
            .when(confirming, |button| button.label(cx.tr("Remove for good")))
            .variant(if confirming {
                ButtonVariant::Danger
            } else {
                ButtonVariant::Ghost
            })
            .tooltip(cx.tr("Unlink and delete this account's data here"))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.confirming == Some(id) {
                    this.confirming = None;
                    this.book.update(cx, |book, cx| book.remove(id, cx));
                } else {
                    this.confirming = Some(id);
                }
                cx.notify();
            })),
        )
    }
}

impl Render for AccountSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let (cards, active) = {
            let book = self.book.read(cx);
            (book.cards().to_vec(), book.active())
        };
        div()
            .flex()
            .flex_col()
            .py_2()
            .child(
                div()
                    .px_5()
                    .pb_2()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child(cx.tr(
                        "Every account stays connected and notifies, whichever one the \
                         window shows.",
                    )),
            )
            .children(cards.iter().map(|card| self.row(card, active, cx)))
            .child(
                div().flex().px_5().pt_3().child(
                    Button::new("account-add")
                        .icon(Icon::Plus)
                        .label(cx.tr("Add account"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.book.update(cx, AccountBook::add);
                        })),
                ),
            )
    }
}
