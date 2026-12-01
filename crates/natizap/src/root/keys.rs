//! The window's answers to the app's own shortcuts, and the sheet listing
//! every shortcut.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, KeyDownEvent, Window};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{dialog, shortcuts_sheet};

use super::Root;
use crate::keys::{GoBack, GoForward, OpenSettings, ShowShortcuts};

impl Root {
    /// Makes `root`, the window's outermost element, answer the app's
    /// own shortcuts.
    pub(super) fn answer_keys(root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|root, _: &OpenSettings, _, cx| root.open_settings(cx)))
            .on_action(cx.listener(|root, _: &ShowShortcuts, _, cx| {
                root.shortcuts_shown = !root.shortcuts_shown;
                cx.notify();
            }))
            .on_action(cx.listener(|root, _: &GoBack, _, cx| root.go_back(cx)))
            .on_action(cx.listener(|root, _: &GoForward, _, cx| root.go_forward(cx)))
            // Ahead of the conversation, which would take escape to close
            // what it has open.
            .capture_key_down(cx.listener(|root, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && root.shortcuts_shown {
                    root.shortcuts_shown = false;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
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
        let close = move |_: &mut Window, cx: &mut gpui::App| {
            let _ = root.update(cx, |root, cx| {
                root.shortcuts_shown = false;
                cx.notify();
            });
        };
        Some(dialog(window, shortcuts_sheet(&self.hotkeys, theme), close, theme).into_any_element())
    }
}
