//! What a right click on a chat offers without opening it, and the
//! questions its lasting actions ask first.

use std::collections::HashSet;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Pixels, Point, SharedString, WeakEntity, Window};
use natizap_protocol::{ChatAction, ChatId};
use natizap_ui::{AlertDialog, ButtonVariant, Icon, Menu, Tr as _, fill};

use super::{ChatListView, ChatOpenedBeside, ChatOpenedInTab, EarlierRequested, Folder};
use crate::actions::MAX_PINNED;
use crate::list::ChatRow;

/// The chat a menu or question is about, by id, so it shows the chat as it
/// is now.
#[derive(Debug, Clone)]
pub(super) enum ChatPopup {
    /// The right-click menu, where the click happened.
    Menu(ChatId, Point<Pixels>),
    /// The phone's lists, to put the chat in or take it out of, where the
    /// menu was.
    Lists(ChatId, Point<Pixels>),
    /// Asking before something that cannot be taken back.
    Asking(ChatId, Question),
    /// Saying why one more chat cannot be pinned.
    PinLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Question {
    Block,
    Clear,
    Delete,
}

/// The user cleared or deleted a chat from the list: the messages filed
/// under its addresses are to go too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatForgotten {
    /// Every address the chat's messages may be filed under.
    pub addresses: Arc<[ChatId]>,
    /// The chat itself went, starred messages and all; else only its
    /// messages did, starred ones aside.
    pub deleted: bool,
}

/// The user let a chat through Do Not Disturb from its menu, or stopped
/// letting it through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LetThroughToggled {
    /// The chat.
    pub chat: ChatId,
    /// What it is called.
    pub title: SharedString,
    /// Whether it gets through now.
    pub let_through: bool,
}

impl ChatListView {
    /// Every address of the chats let through Do Not Disturb, so their
    /// menus offer to stop.
    pub fn set_let_through(&mut self, chats: HashSet<ChatId>, cx: &mut Context<Self>) {
        if self.let_through != chats {
            self.let_through = chats;
            cx.notify();
        }
    }

    pub(super) fn open_menu(&mut self, chat: ChatId, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.popup = Some(ChatPopup::Menu(chat, at));
        cx.notify();
    }

    fn close_popup(&mut self, cx: &mut Context<Self>) {
        if self.popup.take().is_some() {
            cx.notify();
        }
    }

    /// The open menu or question, if any.
    pub(super) fn popup(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let row = |chat: &ChatId, cx: &App| {
            let list = self.list.read(cx);
            list.rows()
                .iter()
                .chain(list.archived().iter())
                .chain(list.locked().iter())
                .find(|row| row.id == *chat)
                .cloned()
        };
        Some(match self.popup.as_ref()? {
            ChatPopup::Menu(chat, at) => self
                .menu(&row(chat, cx)?, *at, cx)
                .at(*at)
                .into_any_element(),
            ChatPopup::Lists(chat, at) => self
                .lists_menu(&row(chat, cx)?, cx)
                .at(*at)
                .into_any_element(),
            ChatPopup::Asking(chat, question) => {
                ask(*question, row(chat, cx)?, cx).into_any_element()
            }
            ChatPopup::PinLimit => pin_limit(cx).into_any_element(),
        })
    }

    /// Archive, mute, pin and mark read as on the phone, then blocking,
    /// clearing and deleting, which ask first.
    fn menu(&self, row: &ChatRow, at: Point<Pixels>, cx: &mut Context<Self>) -> Menu {
        let can_pin = self.list.read(cx).can_pin();
        let unread = row.unread > 0 || row.marked_unread;
        let (archived, locked) = (
            self.folder == Folder::Archive,
            self.folder == Folder::Locked,
        );
        let view = cx.weak_entity();
        let act = |action: ChatAction| {
            let (view, row) = (view.clone(), row.clone());
            move |_: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |this, cx| {
                    this.close_popup(cx);
                    this.list.read(cx).act(&row, action, cx);
                });
            }
        };

        let mut menu = Menu::new()
            .on_dismiss({
                let view = view.clone();
                move |_, cx| {
                    let _ = view.update(cx, ChatListView::close_popup);
                }
            })
            .action(Icon::Layout, cx.tr("Open beside"), {
                let (view, row) = (view.clone(), row.clone());
                move |_, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.close_popup(cx);
                        cx.emit(ChatOpenedBeside(row.clone()));
                    });
                }
            })
            .action(Icon::Plus, cx.tr("Open in new tab"), {
                let (view, row) = (view.clone(), row.clone());
                move |_, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.close_popup(cx);
                        cx.emit(ChatOpenedInTab(row.clone()));
                    });
                }
            });
        let lock = |locking: bool| {
            let (view, row) = (view.clone(), row.clone());
            move |_: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |this, cx| {
                    this.close_popup(cx);
                    this.list.read(cx).set_locked(&row, locking);
                });
            }
        };
        // A locked chat is only unlocked from its folder: archiving it
        // there would move it nowhere one can see.
        if locked {
            menu = menu.action(Icon::Lock, cx.tr("Unlock chat"), lock(false));
        } else {
            menu = menu.action(
                Icon::Archive,
                cx.tr(if archived {
                    "Unarchive chat"
                } else {
                    "Archive chat"
                }),
                act(ChatAction::Archive(!archived)),
            );
            if self.lock_available {
                menu = menu.action(Icon::Lock, cx.tr("Lock chat"), lock(true));
            }
        }
        menu = self.quiet_items(menu, row, cx);
        // Archived chats cannot be pinned, as on the phone; locked ones
        // are not in the list to be pinned in.
        if !archived && !locked {
            menu = if row.pinned {
                menu.action(Icon::Pin, cx.tr("Unpin chat"), act(ChatAction::Pin(false)))
            } else if can_pin {
                menu.action(Icon::Pin, cx.tr("Pin chat"), act(ChatAction::Pin(true)))
            } else {
                menu.action(
                    Icon::Pin,
                    cx.tr("Pin chat"),
                    show(&view, ChatPopup::PinLimit),
                )
            };
        }
        menu = if unread {
            menu.action(
                Icon::Checks,
                cx.tr("Mark as read"),
                act(ChatAction::MarkRead(true)),
            )
        } else {
            menu.action(
                Icon::Unread,
                cx.tr("Mark as unread"),
                act(ChatAction::MarkRead(false)),
            )
        };
        menu = self.lists_item(menu, row, at, cx);
        let menu = Self::with_earlier(menu, row, cx);
        self.lasting(menu.separator(), row, cx)
    }

    /// Adds what opens the phone's lists, when it has any.
    fn lists_item(&self, menu: Menu, row: &ChatRow, at: Point<Pixels>, cx: &Context<Self>) -> Menu {
        if self.list.read(cx).lists().is_empty() {
            return menu;
        }
        menu.action(
            Icon::List,
            cx.tr("Lists…"),
            show(&cx.weak_entity(), ChatPopup::Lists(row.id.clone(), at)),
        )
    }

    /// The phone's lists, those holding the chat ticked. It stays open as
    /// they are picked, so a chat can go in several.
    fn lists_menu(&self, row: &ChatRow, cx: &mut Context<Self>) -> Menu {
        let view = cx.weak_entity();
        let menu = Menu::new().on_dismiss({
            let view = view.clone();
            move |_, cx| {
                let _ = view.update(cx, ChatListView::close_popup);
            }
        });
        let lists = self.list.read(cx).lists().clone();
        lists.iter().fold(menu, |menu, list| {
            let listed = row.lists.contains(&list.id);
            let (view, row, id) = (view.clone(), row.clone(), list.id.clone());
            menu.action(
                if listed { Icon::Check } else { Icon::Plus },
                list.name.clone(),
                move |_, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.list
                            .update(cx, |list, cx| list.set_in_list(&row, &id, !listed, cx));
                    });
                },
            )
        })
    }

    /// Asking the phone for the chat's messages older than those kept
    /// here.
    fn with_earlier(menu: Menu, row: &ChatRow, cx: &mut Context<Self>) -> Menu {
        let (view, row) = (cx.weak_entity(), row.clone());
        menu.action(Icon::Clock, cx.tr("Load earlier messages"), move |_, cx| {
            let _ = view.update(cx, |this, cx| {
                this.close_popup(cx);
                cx.emit(EarlierRequested(row.clone()));
            });
        })
    }

    /// Muting the chat, and letting it through Do Not Disturb, or no
    /// longer.
    fn quiet_items(&self, menu: Menu, row: &ChatRow, cx: &mut Context<Self>) -> Menu {
        let view = cx.weak_entity();
        let (muting, muted, chat) = (view.clone(), row.muted, row.id.clone());
        let menu = menu.action(
            Icon::Muted,
            cx.tr(if muted {
                "Unmute notifications"
            } else {
                "Mute notifications"
            }),
            move |_, cx| {
                let _ = muting.update(cx, |this, cx| {
                    this.close_popup(cx);
                    this.list.read(cx).set_muted(&chat, !muted, cx);
                });
            },
        );
        let through = self.let_through.contains(&row.id);
        let (chat, title) = (row.id.clone(), row.title.clone());
        menu.action(
            Icon::Moon,
            cx.tr(if through {
                "Stop letting through Do not disturb"
            } else {
                "Let through Do not disturb"
            }),
            move |_, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.close_popup(cx);
                    cx.emit(LetThroughToggled {
                        chat: chat.clone(),
                        title: title.clone(),
                        let_through: !through,
                    });
                });
            },
        )
    }

    /// Blocking, clearing and deleting, which ask first; unblocking does
    /// not.
    fn lasting(&self, mut menu: Menu, row: &ChatRow, cx: &mut Context<Self>) -> Menu {
        let list = self.list.read(cx);
        let (blocked, can_block) = (list.is_blocked(row), list.can_block(row, cx));
        let view = cx.weak_entity();
        let ask = |question| show(&view, ChatPopup::Asking(row.id.clone(), question));
        if can_block {
            menu = if blocked {
                let (unblocking, row) = (view.clone(), row.clone());
                menu.action(Icon::Block, cx.tr("Unblock"), move |_, cx| {
                    let _ = unblocking.update(cx, |this, cx| {
                        this.close_popup(cx);
                        this.list
                            .update(cx, |list, cx| list.set_blocked(&row, false, cx));
                    });
                })
            } else {
                menu.danger(Icon::Block, cx.tr("Block"), ask(Question::Block))
            };
        }
        menu = menu.action(Icon::Clear, cx.tr("Clear chat"), ask(Question::Clear));
        // A group's chat goes only once the user left the group.
        if !row.id.is_group() {
            menu = menu.danger(Icon::Trash, cx.tr("Delete chat"), ask(Question::Delete));
        }
        menu
    }
}

/// Opens `popup` in place of the menu.
fn show(
    view: &WeakEntity<ChatListView>,
    popup: ChatPopup,
) -> impl Fn(&mut Window, &mut App) + use<> {
    let view = view.clone();
    move |_, cx| {
        let _ = view.update(cx, |this, cx| {
            this.popup = Some(popup.clone());
            cx.notify();
        });
    }
}

/// The question `question` asks about `row`, with the answer that goes on.
fn ask(question: Question, row: ChatRow, cx: &mut Context<ChatListView>) -> AlertDialog {
    let view = cx.weak_entity();
    let close = {
        let view = view.clone();
        move |_: &mut Window, cx: &mut App| {
            let _ = view.update(cx, ChatListView::close_popup);
        }
    };
    let (title, description, answer) = match question {
        Question::Block => (
            fill(cx.tr("Block {name}?"), &[("name", &row.title)]),
            "Blocked contacts cannot call you or send you messages. They are not told.",
            "Block",
        ),
        Question::Clear => (
            cx.tr("Clear this chat?").to_owned(),
            "Its messages are removed from this computer and your phone. Starred messages \
             stay.",
            "Clear chat",
        ),
        Question::Delete => (
            fill(
                cx.tr("Delete the chat with {name}?"),
                &[("name", &row.title)],
            ),
            "The chat and its messages are removed from this computer and your phone.",
            "Delete chat",
        ),
    };
    AlertDialog::new(title, close.clone())
        .description(cx.tr(description))
        .action(cx.tr("Cancel"), ButtonVariant::Ghost, close)
        .action(cx.tr(answer), ButtonVariant::Danger, move |_, cx| {
            let _ = view.update(cx, |this, cx| {
                this.close_popup(cx);
                this.answer(question, &row, cx);
            });
        })
}

impl ChatListView {
    fn answer(&mut self, question: Question, row: &ChatRow, cx: &mut Context<Self>) {
        match question {
            Question::Block => {
                self.list
                    .update(cx, |list, cx| list.set_blocked(row, true, cx));
            }
            Question::Clear | Question::Delete => {
                let deleted = question == Question::Delete;
                let action = if deleted {
                    ChatAction::Delete
                } else {
                    ChatAction::Clear
                };
                self.list.read(cx).act(row, action, cx);
                if deleted && self.selected.as_ref() == Some(&row.id) {
                    self.selected = None;
                }
                cx.emit(ChatForgotten {
                    addresses: Arc::clone(&row.addresses),
                    deleted,
                });
            }
        }
    }
}

/// Why one more chat cannot be pinned.
fn pin_limit(cx: &mut Context<ChatListView>) -> AlertDialog {
    let view = cx.weak_entity();
    let close = move |_: &mut Window, cx: &mut App| {
        let _ = view.update(cx, ChatListView::close_popup);
    };
    AlertDialog::new(
        fill(
            cx.tr("You can only pin up to {count} chats"),
            &[("count", &MAX_PINNED.to_string())],
        ),
        close.clone(),
    )
    .description(cx.tr("Unpin another chat to pin this one."))
    .action(cx.tr("OK"), ButtonVariant::Primary, close)
}
