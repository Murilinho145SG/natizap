//! The window's answers to the app's own shortcuts, and the sheet listing
//! every shortcut.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{Action, AnyElement, App, Context, Div, Focusable as _, KeyDownEvent, Window};
use natizap_chats::{
    ChatAt, ChatSelected, ChatStep, ChatSwitcher, NewChat, NextChat, NextUnreadChat, PersonChosen,
    PickerDismissed, PreviousChat, SwitchChat,
};
use natizap_notifications::ShowAlertMatches;
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{CommandChosen, CommandPalette, PaletteDismissed, dialog, shortcuts_sheet};
use natizap_update::ShowNews;

use super::{Place, Root};
use crate::keys::{
    CloseWindow, GoBack, GoForward, OpenSettings, ShowCalendar, ShowCalls, ShowChannels, ShowChats,
    ShowCommunities, ShowPalette, ShowShortcuts, ShowStatus,
};

impl Root {
    /// Makes `root`, the window's outermost element, answer the app's
    /// own shortcuts.
    /// The handler showing `place` when action `A` fires.
    fn go_to<A: Action>(
        place: Place,
        cx: &mut Context<Self>,
    ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        cx.listener(move |root, _: &A, window, cx| root.show_place(place, window, cx))
    }

    pub(super) fn answer_keys(root: Div, cx: &mut Context<Self>) -> Div {
        Self::answer_pane_keys(root, cx)
            .on_action(
                cx.listener(|root, _: &OpenSettings, window, cx| root.open_settings(window, cx)),
            )
            .on_action(cx.listener(|root, _: &ShowShortcuts, _, cx| {
                root.shortcuts_shown = !root.shortcuts_shown;
                cx.notify();
            }))
            .on_action(
                cx.listener(|root, _: &ShowPalette, window, cx| root.open_palette(window, cx)),
            )
            .on_action(cx.listener(Self::toggle_full_screen))
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(cx.listener(|root, _: &GoBack, _, cx| root.go_back(cx)))
            .on_action(cx.listener(|root, _: &GoForward, _, cx| root.go_forward(cx)))
            .on_action(cx.listener(Self::lock_now))
            .on_action(cx.listener(Self::toggle_focus))
            .on_action(cx.listener(|root, _: &ShowAlertMatches, window, cx| {
                root.toggle_alert_matches(window, cx);
            }))
            .on_action(cx.listener(|root, _: &ShowNews, window, cx| root.toggle_news(window, cx)))
            .on_action(Self::go_to::<ShowChats>(Place::Chats, cx))
            .on_action(Self::go_to::<ShowStatus>(Place::Status, cx))
            .on_action(Self::go_to::<ShowCalls>(Place::Calls, cx))
            .on_action(Self::go_to::<ShowCommunities>(Place::Communities, cx))
            .on_action(Self::go_to::<ShowChannels>(Place::Channels, cx))
            .on_action(Self::go_to::<ShowCalendar>(Place::Calendar, cx))
            .on_action(cx.listener(|root, _: &SwitchChat, window, cx| {
                root.open_switcher(false, window, cx);
            }))
            .on_action(
                cx.listener(|root, _: &NewChat, window, cx| root.open_switcher(false, window, cx)),
            )
            .on_action(
                cx.listener(|root, _: &natizap_groups::NewGroup, window, cx| {
                    root.start_group(window, cx);
                }),
            )
            .on_action(Self::step_chats::<PreviousChat>(cx))
            .on_action(Self::step_chats::<NextChat>(cx))
            .on_action(Self::step_chats::<NextUnreadChat>(cx))
            .on_action(Self::step_chats::<ChatAt>(cx))
            // Ahead of the conversation, which would take escape to close
            // what it has open beneath the sheet or the settings.
            .capture_key_down(cx.listener(|root, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key != "escape" {
                    return;
                }
                // What lies over everything closes first.
                let closed =
                    std::mem::take(&mut root.shortcuts_shown) || root.settings.take().is_some();
                if closed {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
    }

    /// Moves through the chat list as the action `A` says, showing the
    /// chats first if the side column showed something else (your
    /// profile, the status or the calls).
    fn step_chats<A: Action>(cx: &mut Context<Self>) -> impl Fn(&A, &mut Window, &mut App) + 'static
    where
        for<'a> ChatStep: From<&'a A>,
    {
        cx.listener(|root, action: &A, _, cx| {
            root.close_own_profile(cx);
            root.turn_to(Place::Chats, cx);
            root.chat_list
                .update(cx, |list, cx| list.step(ChatStep::from(action), cx));
        })
    }

    /// Opens the quick switcher, or closes it when it is open, as the
    /// shortcut is pressed again; the chat chosen opens in a new tab when
    /// `in_tab`.
    pub(super) fn open_switcher(
        &mut self,
        in_tab: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.switcher.take().is_some() {
            cx.notify();
            return;
        }
        let (chats, pictures) = (self.chats.clone(), self.pictures.clone());
        let switcher = cx.new(|cx| ChatSwitcher::new(chats, pictures, window, cx));
        // The keyboard goes back to the conversation, as the switcher
        // took it from there.
        cx.subscribe_in(
            &switcher,
            window,
            move |root, _, ChatSelected(row), window, cx| {
                root.switcher = None;
                root.close_own_profile(cx);
                root.turn_to(Place::Chats, cx);
                if in_tab {
                    root.open_in_tab(row, cx);
                } else {
                    root.history.visit(row.id.clone());
                    root.open_chat(row, cx);
                }
                root.restore_focus(window, cx);
                cx.notify();
            },
        )
        .detach();
        cx.subscribe_in(
            &switcher,
            window,
            |root, _, person: &PersonChosen, window, cx| {
                root.switcher = None;
                root.close_own_profile(cx);
                root.turn_to(Place::Chats, cx);
                root.chat_with(&person.address, person.title.clone(), cx);
                root.restore_focus(window, cx);
                cx.notify();
            },
        )
        .detach();
        cx.subscribe_in(
            &switcher,
            window,
            |root, _, _: &PickerDismissed, window, cx| {
                root.switcher = None;
                root.restore_focus(window, cx);
                cx.notify();
            },
        )
        .detach();
        self.switcher = Some(switcher);
        cx.notify();
    }

    /// Gives the keyboard back after a dialog took it: to the conversation
    /// when a chat is open, else to the window itself, so that shortcuts
    /// and actions still have somewhere to land.
    pub(super) fn restore_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .messages
            .read(cx)
            .open_chat(self.focused_pane())
            .is_some()
        {
            window.focus(&self.focused_view().focus_handle(cx), cx);
        } else {
            window.focus(&self.focus, cx);
        }
    }

    /// Opens the command palette, or closes it when it is open.
    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.take().is_some() {
            self.restore_focus(window, cx);
            cx.notify();
            return;
        }
        let groups = Rc::clone(&self.shared.hotkeys);
        let palette = cx.new(|cx| CommandPalette::new(groups, window, cx));
        // The action runs where the keyboard was before the palette took
        // it, so actions of the conversation reach it.
        cx.subscribe_in(
            &palette,
            window,
            |root, _, CommandChosen(action), window, cx| {
                root.palette = None;
                root.restore_focus(window, cx);
                window.dispatch_action(action.boxed_clone(), cx);
                cx.notify();
            },
        )
        .detach();
        cx.subscribe_in(
            &palette,
            window,
            |root, _, _: &PaletteDismissed, window, cx| {
                root.palette = None;
                root.restore_focus(window, cx);
                cx.notify();
            },
        )
        .detach();
        self.palette = Some(palette);
        cx.notify();
    }

    /// The command palette over the window, while open.
    pub(super) fn palette_layer(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let palette = self.palette.clone()?;
        let theme = *cx.theme();
        let root = cx.weak_entity();
        let close = move |window: &mut Window, cx: &mut App| {
            let _ = root.update(cx, |root, cx| {
                root.palette = None;
                root.restore_focus(window, cx);
                cx.notify();
            });
        };
        Some(dialog(window, palette, close, theme).into_any_element())
    }

    /// The shortcuts sheet over the window, while it is asked for.
    pub(super) fn shortcuts_layer(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.shortcuts_shown {
            return None;
        }
        let theme = *cx.theme();
        let root = cx.weak_entity();
        let close = move |_: &mut Window, cx: &mut App| {
            let _ = root.update(cx, |root, cx| {
                root.shortcuts_shown = false;
                cx.notify();
            });
        };
        Some(
            dialog(
                window,
                shortcuts_sheet(&self.shared.hotkeys, theme, cx),
                close,
                theme,
            )
            .into_any_element(),
        )
    }
}
