//! What the user asked to keep of messages their senders edit or delete.

use gpui::{App, AppContext as _, Context, Task};

use super::backlog::read;
use super::{Input, MessageLog, Pane};
use crate::store::{Keeping, Version};

impl MessageLog {
    /// What stays readable of messages edited or deleted for everyone.
    pub(crate) fn keeping(&self) -> Keeping {
        self.prefs.keeping
    }

    /// Keeps what `keeping` says, from now on.
    pub(crate) fn set_keeping(&mut self, keeping: Keeping, cx: &mut Context<Self>) {
        self.prefs.keeping = keeping;
        self.send_input(Input::Keep(keeping));
        self.keep_prefs(cx);
    }

    /// What message `id` of `pane`'s chat said before its edits, oldest
    /// first. Read off the UI thread.
    pub(crate) fn message_versions(&self, pane: Pane, id: &str, cx: &App) -> Task<Vec<Version>> {
        let Some(open) = self.open_chat(pane) else {
            return Task::ready(Vec::new());
        };
        let (path, chats, id) = (
            self.store_path.clone(),
            open.addresses.clone(),
            id.to_owned(),
        );
        cx.background_spawn(async move { read(&path, |store| store.versions(&chats, &id)) })
    }
}
