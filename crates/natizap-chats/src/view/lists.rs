//! The phone's lists from a chat's menu, to put the chat in or take it out
//! of, and the form naming a new one.

use gpui::Focusable as _;
use gpui::prelude::*;
use gpui::{
    Context, Entity, EventEmitter, FontWeight, KeyDownEvent, Pixels, Point, SharedString, Window,
    div, px, rgb,
};
use natizap_ui::theme::{ActiveTheme as _, DISPLAY_FONT};
use natizap_ui::{Button, ButtonVariant, Icon, Menu, Submitted, TextInput, Tr as _, dialog, fill};

use super::ChatListView;
use super::menu::{ChatPopup, show};
use crate::filters::Filter;
use crate::list::{ChatList, ChatRow};

/// How long a list's name may be.
const NAME_LIMIT: usize = 100;

/// The list was made.
struct ListMade(SharedString);
/// The user backed out of making a list.
struct NewListDismissed;

/// Names a new list, over the dimmed window.
#[derive(Debug)]
pub(super) struct NewListForm {
    list: Entity<ChatList>,
    name: Entity<TextInput>,
    creating: bool,
    error: Option<SharedString>,
}

impl EventEmitter<ListMade> for NewListForm {}
impl EventEmitter<NewListDismissed> for NewListForm {}

impl NewListForm {
    fn new(list: Entity<ChatList>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| TextInput::new("List name", cx));
        cx.observe(&name, |form: &mut Self, _, cx| {
            form.error = None;
            cx.notify();
        })
        .detach();
        cx.subscribe(&name, |form, _, Submitted(_), cx| form.create(cx))
            .detach();
        window.focus(&name.focus_handle(cx), cx);
        Self {
            list,
            name,
            creating: false,
            error: None,
        }
    }

    /// The name typed, if it may be a list's.
    fn checked_name(&self, cx: &Context<Self>) -> Option<String> {
        let name = self.name.read(cx).text().trim();
        (!name.is_empty() && name.chars().count() <= NAME_LIMIT).then(|| name.to_owned())
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        let Some(name) = self.checked_name(cx).filter(|_| !self.creating) else {
            return;
        };
        let known = name.to_lowercase();
        if self
            .list
            .read(cx)
            .lists()
            .iter()
            .any(|list| list.name.to_lowercase() == known)
        {
            self.error = Some(cx.tr("You already have a list with that name.").into());
            cx.notify();
            return;
        }
        self.creating = true;
        let making = self.list.update(cx, |list, cx| list.make_list(name, cx));
        cx.spawn(async move |this, cx| {
            let made = making.await;
            let _ = this.update(cx, |form, cx| {
                form.creating = false;
                match made {
                    Ok(id) => cx.emit(ListMade(id)),
                    Err(error) => {
                        tracing::warn!(%error, "could not make a chat list");
                        form.error = Some(
                            fill(
                                cx.tr("Could not make the list: {error}"),
                                &[("error", &error.to_string())],
                            )
                            .into(),
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

impl Render for NewListForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let ready = self.checked_name(cx).is_some() && !self.creating;
        let panel = div()
            .id("new-list")
            .w(px(380.0))
            .p_5()
            .flex()
            .flex_col()
            .gap_4()
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.panel))
            .map(|surface| theme.glass(surface))
            .occlude()
            .text_color(rgb(theme.text))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    cx.emit(NewListDismissed);
                }
            }))
            .child(
                div()
                    .font_family(DISPLAY_FONT)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(18.0))
                    .child(cx.tr("New list")),
            )
            .child(
                div()
                    .px_4()
                    .py_2()
                    .rounded(theme.capsule())
                    .bg(rgb(theme.raised))
                    .child(self.name.clone()),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(rgb(if self.error.is_some() {
                        theme.alert
                    } else {
                        theme.muted
                    }))
                    .child(self.error.clone().unwrap_or_else(|| {
                        cx.tr("It shows on your phone too. Put chats in it from their menu.")
                            .into()
                    })),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("new-list-cancel")
                            .label(cx.tr("Cancel"))
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(NewListDismissed))),
                    )
                    .child(
                        div().when(!ready, |button| button.opacity(0.5)).child(
                            Button::new("new-list-create")
                                .label(cx.tr("Create"))
                                .variant(ButtonVariant::Primary)
                                .on_click(cx.listener(|form, _, _, cx| form.create(cx))),
                        ),
                    ),
            );
        let form = cx.weak_entity();
        dialog(
            window,
            panel,
            move |_, cx| {
                let _ = form.update(cx, |_, cx| cx.emit(NewListDismissed));
            },
            theme,
        )
    }
}

impl ChatListView {
    /// Asks the name of a new list, which `row` then goes in; without one,
    /// the new list shows.
    pub(super) fn name_list(
        &mut self,
        row: Option<ChatRow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let list = self.list.clone();
        let form = cx.new(|cx| NewListForm::new(list, window, cx));
        cx.subscribe(&form, move |view, _, ListMade(id), cx| {
            match &row {
                Some(row) => view
                    .list
                    .update(cx, |list, cx| list.set_in_list(row, id, true, cx)),
                None => view.filter = Filter::List(id.clone()),
            }
            view.close_popup(cx);
        })
        .detach();
        cx.subscribe(&form, |view, _, _: &NewListDismissed, cx| {
            view.close_popup(cx);
        })
        .detach();
        self.popup = Some(ChatPopup::NewList(form));
        cx.notify();
    }

    /// Adds what opens the phone's lists.
    pub(super) fn lists_item(
        menu: Menu,
        row: &ChatRow,
        at: Point<Pixels>,
        cx: &Context<Self>,
    ) -> Menu {
        menu.action(
            Icon::List,
            cx.tr("Add to list…"),
            show(&cx.weak_entity(), ChatPopup::Lists(row.id.clone(), at)),
        )
    }

    /// The phone's lists, those holding the chat ticked, and a new one. It
    /// stays open as they are picked, so a chat can go in several.
    pub(super) fn lists_menu(&self, row: &ChatRow, cx: &mut Context<Self>) -> Menu {
        let view = cx.weak_entity();
        let menu = Menu::new().on_dismiss({
            let view = view.clone();
            move |_, cx| {
                let _ = view.update(cx, ChatListView::close_popup);
            }
        });
        let lists = self.list.read(cx).lists().clone();
        let menu = lists.iter().fold(menu, |menu, list| {
            let listed = row.lists.contains(&list.id);
            let (view, row, id) = (view.clone(), row.clone(), list.id.clone());
            menu.action(
                if listed { Icon::Check } else { Icon::List },
                list.name.clone(),
                move |_, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.list
                            .update(cx, |list, cx| list.set_in_list(&row, &id, !listed, cx));
                    });
                },
            )
        });
        let menu = if lists.is_empty() {
            menu
        } else {
            menu.separator()
        };
        let row = row.clone();
        menu.action(Icon::Plus, cx.tr("New list…"), move |window, cx| {
            let _ = view.update(cx, |this, cx| {
                this.name_list(Some(row.clone()), window, cx);
            });
        })
    }
}
