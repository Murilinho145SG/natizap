//! What a right click on a chat offers without opening it, and the
//! questions its lasting actions ask first.

use std::collections::HashSet;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, Pixels, Point, SharedString, WeakEntity, Window};
use natizap_protocol::{ChatAction, ChatId};
use natizap_ui::{AlertDialog, ButtonVariant, Icon, Menu, Tr as _, fill};

use super::lists::NewListForm;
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
    /// Naming a new list.
    NewList(Entity<NewListForm>),
    /// Asking before something that cannot be taken back.
    Asking(ChatId, Question),
    /// Saying why one more chat cannot be pinned.
    PinLimit,
    /// Saying why a group could not be left.
    NotLeft(SharedString),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Question {
    Block,
    Clear,
    Delete,
    Leave,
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

/// The user wants to see who or what a chat is with, from its menu.
#[derive(Debug, Clone)]
pub struct InfoRequested(pub ChatRow);

/// The user wants to lock a chat, but natizap has no password to lock it
/// behind yet: the app shows where one is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockWanted;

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

    pub(super) fn close_popup(&mut self, cx: &mut Context<Self>) {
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
            ChatPopup::NewList(form) => form.clone().into_any_element(),
            ChatPopup::NotLeft(error) => not_left(error, cx).into_any_element(),
            ChatPopup::PinLimit => pin_limit(cx).into_any_element(),
        })
    }

    /// Archive, mute, pin and mark read as on the phone, then blocking,
    /// clearing and deleting, which ask first.
    fn menu(&self, row: &ChatRow, at: Point<Pixels>, cx: &mut Context<Self>) -> Menu {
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
        menu = Self::info_item(menu, row, cx);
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
            menu = if self.lock_available {
                menu.action(Icon::Lock, cx.tr("Lock chat"), lock(true))
            } else {
                // Chats are locked behind natizap's password: it is set
                // first.
                let view = view.clone();
                menu.action(Icon::Lock, cx.tr("Lock chat"), move |_, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.close_popup(cx);
                        cx.emit(LockWanted);
                    });
                })
            };
        }
        menu = self.quiet_items(menu, row, cx);
        // Archived chats cannot be pinned, as on the phone; locked ones
        // are not in the list to be pinned in.
        if !archived && !locked {
            menu = self.pin_item(menu, row, cx);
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
        menu = Self::lists_item(menu, row, at, cx);
        let menu = Self::with_earlier(menu, row, cx);
        self.lasting(menu.separator(), row, cx)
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

    /// Pinning the chat, or no longer; the phone pins only so many.
    fn pin_item(&self, menu: Menu, row: &ChatRow, cx: &mut Context<Self>) -> Menu {
        let view = cx.weak_entity();
        if !row.pinned && !self.list.read(cx).can_pin() {
            return menu.action(
                Icon::Pin,
                cx.tr("Pin chat"),
                show(&view, ChatPopup::PinLimit),
            );
        }
        let (row, pin) = (row.clone(), !row.pinned);
        let label = if pin { "Pin chat" } else { "Unpin chat" };
        menu.action(Icon::Pin, cx.tr(label), move |_, cx| {
            let _ = view.update(cx, |this, cx| {
                this.close_popup(cx);
                this.list.read(cx).act(&row, ChatAction::Pin(pin), cx);
            });
        })
    }

    /// Showing who or what the chat is with, without opening it.
    fn info_item(menu: Menu, row: &ChatRow, cx: &mut Context<Self>) -> Menu {
        let (view, about) = (cx.weak_entity(), row.clone());
        let label = if row.id.is_group() {
            "Group info"
        } else {
            "Contact info"
        };
        menu.action(Icon::Contact, cx.tr(label), move |_, cx| {
            let _ = view.update(cx, |this, cx| {
                this.close_popup(cx);
                cx.emit(InfoRequested(about.clone()));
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
        if row.id.is_group() {
            menu.danger(Icon::Leave, cx.tr("Leave group"), ask(Question::Leave))
        } else {
            menu.danger(Icon::Trash, cx.tr("Delete chat"), ask(Question::Delete))
        }
    }
}

/// Opens `popup` in place of the menu.
pub(super) fn show(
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
        Question::Leave => (
            fill(cx.tr("Leave {name}?"), &[("name", &row.title)]),
            "You will stop getting its messages. An admin can add you again.",
            "Leave group",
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
            Question::Leave => {
                let leaving = self.list.read(cx).leave(row, cx);
                cx.spawn(async move |this, cx| {
                    if let Err(error) = leaving.await {
                        tracing::warn!(%error, "could not leave a group");
                        let _ = this.update(cx, |view, cx| {
                            view.popup = Some(ChatPopup::NotLeft(error.to_string().into()));
                            cx.notify();
                        });
                    }
                })
                .detach();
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

/// Why a group could not be left.
fn not_left(error: &str, cx: &mut Context<ChatListView>) -> AlertDialog {
    let view = cx.weak_entity();
    let close = move |_: &mut Window, cx: &mut App| {
        let _ = view.update(cx, ChatListView::close_popup);
    };
    AlertDialog::new(
        fill(
            cx.tr("Could not leave the group: {error}"),
            &[("error", error)],
        ),
        close.clone(),
    )
    .action(cx.tr("OK"), ButtonVariant::Primary, close)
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
