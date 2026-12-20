//! Fetching the sounds of stickers.

use std::path::PathBuf;

use gpui::{AppContext as _, Context, Task};

use super::MessageLog;
use super::downloads::save;
use crate::media::Fetch;

impl MessageLog {
    /// Downloads a sticker's sound, giving its file, or why it could not.
    /// It is part of its sticker, not an attachment: no progress shows, and
    /// it is neither filed as the message's file nor copied out with those.
    pub(crate) fn fetch_sound(
        &self,
        sound: Fetch,
        cx: &Context<Self>,
    ) -> Task<Result<PathBuf, String>> {
        let path = sound.path_in(&self.media_dir);
        let downloading = self.protocol.read(cx).download(sound.kind, sound.media, cx);
        cx.background_spawn(async move {
            let bytes = downloading.await.map_err(|error| error.to_string())?;
            save(&path, &bytes)?;
            Ok(path)
        })
    }
}
