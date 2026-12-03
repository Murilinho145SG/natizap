//! The app lock in the window: the lock screen over everything while
//! natizap is locked, the password asked before the locked chats show,
//! and the window's comings and goings, after which natizap locks.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, Window, div};
use natizap_chats::{ChatListView, LockedChatsRequested};
use natizap_lock::{AppLock, Guarding, LockNow, LockScreen, UnlockDismissed, Unlocked};
use natizap_messages::Pane;

use super::Root;
use super::side::BESIDE;

/// The lock's screens, while they show.
#[derive(Default)]
pub(super) struct LockViews {
    /// Over the whole window, while natizap is locked.
    screen: Option<Entity<LockScreen>>,
    /// Asking for the password before the locked chats show.
    chats: Option<Entity<LockScreen>>,
}

impl Root {
    /// Follows `lock`: the chat list offers locking chats while it has a
    /// password, and the window locks with it. Returns the lock's screens
    /// as the window opens: locked from the start, if natizap is.
    pub(super) fn follow_lock(
        lock: &Entity<AppLock>,
        chat_list: &Entity<ChatListView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> LockViews {
        let list = chat_list.clone();
        cx.observe_in(lock, window, move |root, lock, window, cx| {
            let (set, locked) = (lock.read(cx).is_set(), lock.read(cx).is_locked());
            list.update(cx, |list, cx| list.set_lock_available(set, cx));
            root.lock_window(locked, window, cx);
        })
        .detach();
        let active = window.is_window_active();
        lock.update(cx, |lock, cx| lock.set_window_active(active, cx));
        let watching = lock.clone();
        cx.observe_window_activation(window, move |_, window, cx| {
            let active = window.is_window_active();
            watching.update(cx, |lock, cx| lock.set_window_active(active, cx));
        })
        .detach();
        cx.subscribe_in(
            chat_list,
            window,
            |root, _, _: &LockedChatsRequested, window, cx| root.ask_for_locked_chats(window, cx),
        )
        .detach();
        let set = lock.read(cx).is_set();
        chat_list.update(cx, |list, cx| list.set_lock_available(set, cx));
        let screen = lock.read(cx).is_locked().then(|| {
            let lock = lock.clone();
            cx.new(|cx| LockScreen::new(lock, Guarding::App, window, cx))
        });
        LockViews {
            screen,
            chats: None,
        }
    }

    fn lock_window(&mut self, locked: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !locked {
            self.locking.screen = None;
            cx.notify();
            return;
        }
        if self.locking.screen.is_some() {
            return;
        }
        // Nothing of what was open stays to be seen behind the lock, nor
        // after it: a locked chat asks for the password again.
        self.chat_list.update(cx, ChatListView::leave_locked);
        let hidden = self.chats.read(cx).locked_addresses();
        let shows = |root: &Self, pane, cx: &App| {
            root.messages
                .read(cx)
                .open_chat(pane)
                .is_some_and(|chat| hidden.contains(&chat.id))
        };
        if shows(self, BESIDE, cx) {
            self.messages.update(cx, |log, cx| log.close(BESIDE, cx));
        }
        if shows(self, Pane::FIRST, cx) {
            self.close_chat(cx);
        }
        self.locking.chats = None;
        self.settings = None;
        self.palette = None;
        self.switcher = None;
        self.picker = None;
        self.shortcuts_shown = false;
        self.status_viewer = None;
        self.status_composer = None;
        let lock = self.shared.lock.clone();
        let screen = cx.new(|cx| LockScreen::new(lock, Guarding::App, window, cx));
        self.locking.screen = Some(screen);
        cx.notify();
    }

    fn ask_for_locked_chats(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lock = self.shared.lock.clone();
        let screen = cx.new(|cx| LockScreen::new(lock, Guarding::LockedChats, window, cx));
        cx.subscribe(&screen, |root, _, _: &Unlocked, cx| {
            root.locking.chats = None;
            root.chat_list.update(cx, ChatListView::show_locked);
            cx.notify();
        })
        .detach();
        cx.subscribe(&screen, |root, _, _: &UnlockDismissed, cx| {
            root.locking.chats = None;
            cx.notify();
        })
        .detach();
        self.locking.chats = Some(screen);
        cx.notify();
    }

    /// The lock screen, while natizap is locked, with a call that rings
    /// meanwhile still showing over its corner.
    pub(super) fn locked_content(&self) -> Option<AnyElement> {
        let screen = self.locking.screen.clone()?;
        Some(
            div()
                .size_full()
                .relative()
                .child(screen)
                .child(self.call_views.card.clone())
                .into_any_element(),
        )
    }

    /// The password asked for the locked chats, over the window.
    pub(super) fn locked_chats_layer(&self) -> Option<Entity<LockScreen>> {
        self.locking.chats.clone()
    }

    /// Locks natizap now, from its shortcut.
    pub(super) fn lock_now(&mut self, _: &LockNow, _: &mut Window, cx: &mut Context<Self>) {
        self.shared.lock.update(cx, AppLock::lock);
    }
}
