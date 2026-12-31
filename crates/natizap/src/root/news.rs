//! What is new, shown over the chats: once after an update, when nothing
//! else asks for the user, and again whenever they ask.

use gpui::{Context, Window};
use natizap_update::{NewsClosed, NewsPlace, NewsPlaceWanted, WhatsNew};

use super::Root;

impl Root {
    /// Shows the news waiting, if any, once the window is the user's to
    /// use: linked, open, unlocked, with no call and nothing else over
    /// the chats.
    pub(super) fn offer_news(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let desk = self.desk.read(cx);
        let busy = self.opening.is_some()
            || self.locking.asking()
            || desk.call(cx).is_some()
            || desk.ringing().is_some()
            || self.dialog.is_some()
            || self.settings.is_some()
            || self.palette.is_some()
            || self.switcher.is_some()
            || self.shortcuts_shown
            || self.status_viewer.is_some()
            || self.status_composer.is_some();
        if !busy && self.shows_chats(cx) && self.shared.news.read(cx).waiting() {
            self.show_news(window, cx);
        }
    }

    /// Shows the news, or closes them when they are open, as the shortcut
    /// is pressed again.
    pub(super) fn toggle_news(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings = None;
        if self
            .dialog
            .take()
            .is_some_and(|open| open.downcast::<WhatsNew>().is_ok())
        {
            self.restore_focus(window, cx);
        } else {
            self.show_news(window, cx);
        }
        cx.notify();
    }

    /// Shows the news, or, while no version so far had highlights, the
    /// page saying what the one running changed.
    fn show_news(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let news = self.shared.news.clone();
        let Some(dialog) = WhatsNew::open(&news, window, cx) else {
            cx.open_url(&news.read(cx).notes());
            return;
        };
        cx.subscribe_in(&dialog, window, |root, _, _: &NewsClosed, window, cx| {
            root.dialog = None;
            root.restore_focus(window, cx);
            cx.notify();
        })
        .detach();
        cx.subscribe_in(
            &dialog,
            window,
            |root, _, NewsPlaceWanted(place), window, cx| {
                root.dialog = None;
                root.restore_focus(window, cx);
                match place {
                    NewsPlace::Appearance => root.open_settings_at("Appearance", window, cx),
                    NewsPlace::Chats => root.open_settings_at("Chats", window, cx),
                    NewsPlace::AlertWords => root.toggle_alert_matches(window, cx),
                }
                cx.notify();
            },
        )
        .detach();
        self.dialog = Some(dialog.into());
    }
}
