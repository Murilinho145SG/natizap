//! Photos, videos and voice messages that open only once: once seen,
//! their file goes and they cannot be opened again, as on the phone.

use gpui::{AppContext as _, Context};

use super::{Input, MessageLog};
use crate::media::Fetch;
use crate::message::MessageChange;

impl MessageLog {
    /// Marks the view-once message `fetch` downloaded as opened, and
    /// deletes its file and any still taken of it.
    pub(crate) fn opened_once(&mut self, fetch: Fetch, cx: &mut Context<Self>) {
        let files = [
            fetch.path_in(&self.media_dir),
            fetch.poster_path_in(&self.media_dir),
        ];
        self.send_input(Input::from(MessageChange::OpenedOnce {
            message_id: fetch.message_id,
        }));
        cx.background_spawn(async move {
            for gone in files {
                match std::fs::remove_file(&gone) {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => {
                        tracing::warn!(%error, file = %gone.display(), "could not delete what opened once");
                    }
                }
            }
        })
        .detach();
    }
}
